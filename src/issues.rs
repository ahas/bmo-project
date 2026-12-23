//! The project's issues (`docs/api.md`, 「Issues」): its own records of the problems, risks and open questions it
//! tracks, their comment threads, the items they link and the TODO items raised from them.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, fresh_id, given, line, lines, now_ms};
use crate::projects::{AccountQuery, Opened, Page, limit_of, open};

const STATES: [&str; 4] = ["open", "in-progress", "resolved", "closed"];
const SEVERITIES: [&str; 4] = ["low", "normal", "high", "critical"];

/// One comment of an issue's thread.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Comment {
  pub id: String,
  pub body: String,
  pub by: String,
  pub at: i64,
}

/// An issue as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
  pub id: String,
  pub number: i64,
  pub title: String,
  pub body: String,
  pub state: String,
  pub severity: String,
  pub labels: Vec<String>,
  pub raised_by: String,
  pub raised_at: i64,
  pub assignee: Option<String>,
  pub goal: Option<String>,
  /// The project items it links.
  pub items: Vec<String>,
  /// The ids of the tags on it.
  pub tags: Vec<String>,
  /// The TODO items raised from it, as bmo-job holds them.
  pub todos: Vec<Value>,
  /// Its thread, where one issue is read alone.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub comments: Option<Vec<Comment>>,
}

const COLUMNS: &str = "i.id, i.number, i.title, i.body, i.state, i.severity, i.labels, i.raised_by, i.raised_at, \
                       i.assignee, i.goal, (SELECT json_group_array(item) FROM issue_items WHERE issue = i.id), \
                       (SELECT json_group_array(tag) FROM tag_marks WHERE kind = 'issue' AND ref = i.id)";

fn issue_of(row: &rusqlite::Row) -> rusqlite::Result<Issue> {
  Ok(Issue {
    id: row.get(0)?,
    number: row.get(1)?,
    title: row.get(2)?,
    body: row.get(3)?,
    state: row.get(4)?,
    severity: row.get(5)?,
    labels: crate::store::json_column(row, 6, "issues.labels")?,
    raised_by: row.get(7)?,
    raised_at: row.get(8)?,
    assignee: row.get(9)?,
    goal: row.get(10)?,
    items: crate::store::json_column(row, 11, "issues.items")?,
    tags: crate::store::json_column(row, 12, "issues.tags")?,
    todos: Vec::new(),
    comments: None,
  })
}

/// The filters a list reads.
#[derive(Debug, Default, Deserialize)]
pub struct IssuesQuery {
  pub account: Option<String>,
  pub state: Option<String>,
  pub severity: Option<String>,
  pub label: Option<String>,
  pub q: Option<String>,
  /// The number of the last issue read, in the list's order.
  pub after: Option<usize>,
  pub limit: Option<usize>,
}

impl crate::store::Store {
  /// The project's issues in the list's order: open and in progress first, the most severe first among them, then
  /// newest.
  pub fn issues(&self, project: &str, query: &IssuesQuery) -> Result<Vec<Issue>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM issues i
         WHERE i.project = ?1 AND (?2 IS NULL OR i.state = ?2) AND (?3 IS NULL OR i.severity = ?3)
           AND (?4 IS NULL OR EXISTS (SELECT 1 FROM json_each(i.labels) WHERE value = ?4))
           AND (?5 IS NULL OR instr(lower(i.title || ' ' || i.body), lower(?5)) > 0)
         ORDER BY CASE WHEN i.state IN ('open', 'in-progress') THEN 0 ELSE 1 END,
           CASE i.severity WHEN 'critical' THEN 0 WHEN 'high' THEN 1 WHEN 'normal' THEN 2 ELSE 3 END,
           i.raised_at DESC, i.number DESC"
      ))?;
      let rows = statement
        .query_map(params![project, query.state, query.severity, query.label, query.q], issue_of)?;
      rows.collect()
    })
  }

  pub fn issue(&self, project: &str, issue: &str) -> Result<Option<Issue>, ApiError> {
    self.with(|db| {
      db.query_row(
        &format!("SELECT {COLUMNS} FROM issues i WHERE i.project = ?1 AND i.id = ?2"),
        [project, issue],
        issue_of,
      )
      .optional()
    })
  }

  pub fn issue_in(&self, project: &str, issue: &str) -> Result<bool, ApiError> {
    Ok(self.issue(project, issue)?.is_some())
  }

  pub fn comments(&self, issue: &str) -> Result<Vec<Comment>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT id, body, by, at FROM comments WHERE issue = ?1 ORDER BY at, id")?;
      let rows = statement.query_map([issue], |row| {
        Ok(Comment {
          id: row.get(0)?,
          body: row.get(1)?,
          by: row.get(2)?,
          at: row.get(3)?,
        })
      })?;
      rows.collect()
    })
  }

  fn link_items(&self, project: &str, issue: &str, items: &[String]) -> Result<(), ApiError> {
    self.with(|db| {
      let tx = db.unchecked_transaction()?;
      tx.execute("DELETE FROM issue_items WHERE issue = ?1", [issue])?;
      for item in items {
        tx.execute(
          "INSERT OR IGNORE INTO issue_items (issue, item)
           SELECT ?1, id FROM items WHERE project = ?2 AND id = ?3",
          [issue, project, item],
        )?;
      }
      tx.commit()
    })
  }
}

fn checked_labels(labels: &[String]) -> Answer<Vec<String>> {
  let mut kept = Vec::new();
  for label in labels {
    let label = line(label, "label", 1, 40)?;
    if !kept.contains(&label) {
      kept.push(label);
    }
  }
  Ok(kept)
}

async fn assignable(opened: &Opened, app: &App, assignee: &str) -> Answer<()> {
  let caller = crate::access::Caller::unit(assignee.to_owned());
  let held = crate::access::permission(app, &opened.directory, &caller, &opened.project).await?;
  if held.is_none_or(|held| held < Permission::Edit) {
    return Err(ApiError::of(
      "not-a-member",
      format!("The account {assignee} holds no edit on the project."),
    ));
  }
  Ok(())
}

fn check_items(app: &App, project: &str, items: &[String]) -> Answer<()> {
  for item in items {
    if !app.store.item_in(project, item)? {
      return Err(crate::items::missing_item(item));
    }
  }
  Ok(())
}

async fn with_todos(app: &App, project: &str, mut issue: Issue) -> Answer<Issue> {
  issue.todos = crate::todos::labelled(app, project, &format!("issue={}", issue.id)).await?;
  Ok(issue)
}

/// `GET /projects/{projectId}/issues`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<IssuesQuery>,
) -> Answer<Json<Page<Issue>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = limit_of(query.limit);
  let all = app.store.issues(&id, &query)?;
  let start = match query.after {
    Some(after) => all
      .iter()
      .position(|issue| issue.number as usize == after)
      .map_or(all.len(), |at| at + 1),
    None => 0,
  };
  let more = all.len() > start + limit;
  let mut items = Vec::new();
  for issue in all.into_iter().skip(start).take(limit) {
    items.push(with_todos(&app, &id, issue).await?);
  }
  Ok(Json(Page { items, more }))
}

#[derive(Debug, Deserialize)]
pub struct NewIssue {
  pub title: String,
  #[serde(default)]
  pub body: String,
  pub severity: Option<String>,
  #[serde(default)]
  pub labels: Vec<String>,
  pub assignee: Option<String>,
  pub goal: Option<String>,
  #[serde(default)]
  pub items: Vec<String>,
}

/// Raises `body` in the project for the caller; answers it as it stands.
pub async fn raise(app: &App, opened: &Opened, body: NewIssue) -> Answer<Issue> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  let title = line(&body.title, "title", 1, 200)?;
  let text = lines(&body.body, "body", 20_000)?;
  let severity = body.severity.unwrap_or_else(|| "normal".into());
  if !SEVERITIES.contains(&severity.as_str()) {
    return Err(ApiError::of("bad-request", "The severity is low, normal, high or critical."));
  }
  let labels = serde_json::to_string(&checked_labels(&body.labels)?).unwrap_or_else(|_| "[]".into());
  if let Some(assignee) = &body.assignee {
    assignable(opened, app, assignee).await?;
  }
  if let Some(goal) = &body.goal
    && !app.store.goal_in(id, goal)?
  {
    return Err(crate::goals::unknown(goal));
  }
  check_items(app, id, &body.items)?;
  let issue = fresh_id();
  let now = now_ms();
  app.store.with(|db| {
    let tx = db.unchecked_transaction()?;
    let number: i64 =
      tx.query_row("UPDATE projects SET issue_count = issue_count + 1 WHERE id = ?1 RETURNING issue_count", [id], |row| {
        row.get(0)
      })?;
    tx.execute(
      "INSERT INTO issues (id, project, number, title, body, state, severity, labels, raised_by, raised_at, assignee,
         goal, changed_at)
       VALUES (?1, ?2, ?3, ?4, ?5, 'open', ?6, ?7, ?8, ?9, ?10, ?11, ?9)",
      params![issue, id, number, title, text, severity, labels, opened.caller.actor(), now, body.assignee, body.goal],
    )?;
    tx.commit()
  })?;
  app.store.link_items(id, &issue, &body.items)?;
  app.store.touch(id)?;
  app.events.publish("project.issue", id, Some(&issue));
  crate::room::hand_brief(app, id).await;
  app
    .store
    .issue(id, &issue)?
    .ok_or_else(|| ApiError::failed("The issue raised is gone."))
}

/// `POST /projects/{projectId}/issues`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewIssue>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let issue = raise(&app, &opened, body).await?;
  Ok((StatusCode::CREATED, Json(issue)).into_response())
}

/// The refusal of a body that names an issue the project does not hold.
pub(crate) fn unknown(issue: &str) -> ApiError {
  ApiError::of("unknown-issue", format!("No issue {issue} stands in the project."))
}

fn missing(issue: &str) -> ApiError {
  ApiError::of("not-found", format!("No issue {issue} stands in the project."))
}

/// `GET /projects/{projectId}/issues/{issueId}`: with its comments.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, issue)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Issue>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let mut found = app.store.issue(&id, &issue)?.ok_or_else(|| missing(&issue))?;
  found.comments = Some(app.store.comments(&issue)?);
  Ok(Json(with_todos(&app, &id, found).await?))
}

#[derive(Debug, Default, Deserialize)]
pub struct IssuePatch {
  pub title: Option<String>,
  pub body: Option<String>,
  pub state: Option<String>,
  pub severity: Option<String>,
  pub labels: Option<Vec<String>>,
  #[serde(default)]
  pub assignee: bmo_app_service::Patch<String>,
  #[serde(default)]
  pub goal: bmo_app_service::Patch<String>,
  pub items: Option<Vec<String>>,
  pub tags: Option<Vec<String>>,
}

/// Changes `issue` as `patch` says; answers it as it stands.
pub async fn amend(app: &App, opened: &Opened, issue: &str, patch: IssuePatch) -> Answer<Issue> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  app.store.issue(id, issue)?.ok_or_else(|| missing(issue))?;
  let title = patch.title.as_deref().map(|title| line(title, "title", 1, 200)).transpose()?;
  let body = patch.body.as_deref().map(|body| lines(body, "body", 20_000)).transpose()?;
  if let Some(state) = &patch.state
    && !STATES.contains(&state.as_str())
  {
    return Err(ApiError::of(
      "bad-request",
      "An issue's state is open, in-progress, resolved or closed.",
    ));
  }
  if let Some(severity) = &patch.severity
    && !SEVERITIES.contains(&severity.as_str())
  {
    return Err(ApiError::of("bad-request", "The severity is low, normal, high or critical."));
  }
  let labels = patch
    .labels
    .as_deref()
    .map(checked_labels)
    .transpose()?
    .map(|labels| serde_json::to_string(&labels).unwrap_or_else(|_| "[]".into()));
  let assignee = given(&patch.assignee);
  if let Some(Some(assignee)) = assignee {
    assignable(opened, app, assignee).await?;
  }
  let goal = given(&patch.goal);
  if let Some(Some(goal)) = goal
    && !app.store.goal_in(id, goal)?
  {
    return Err(crate::goals::unknown(goal));
  }
  if let Some(items) = &patch.items {
    check_items(app, id, items)?;
  }
  let tags = patch.tags.as_deref().map(|tags| app.store.chosen_tags(id, tags)).transpose()?;
  app.store.with(|db| {
    db.execute(
      "UPDATE issues SET title = COALESCE(?3, title), body = COALESCE(?4, body), state = COALESCE(?5, state),
         severity = COALESCE(?6, severity), labels = COALESCE(?7, labels),
         assignee = CASE WHEN ?8 THEN ?9 ELSE assignee END, goal = CASE WHEN ?10 THEN ?11 ELSE goal END,
         changed_at = ?12
       WHERE project = ?1 AND id = ?2",
      params![
        id,
        issue,
        title,
        body,
        patch.state,
        patch.severity,
        labels,
        assignee.is_some(),
        assignee.flatten(),
        goal.is_some(),
        goal.flatten(),
        now_ms()
      ],
    )
  })?;
  if let Some(items) = &patch.items {
    app.store.link_items(id, issue, items)?;
  }
  if let Some(tags) = &tags {
    app.store.set_marks("issue", issue, tags)?;
  }
  app.store.touch(id)?;
  app.events.publish("project.issue", id, Some(issue));
  crate::room::hand_brief(app, id).await;
  app.store.issue(id, issue)?.ok_or_else(|| missing(issue))
}

/// `PATCH /projects/{projectId}/issues/{issueId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, issue)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<IssuePatch>,
) -> Answer<Json<Issue>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let changed = amend(&app, &opened, &issue, patch).await?;
  Ok(Json(with_todos(&app, &id, changed).await?))
}

#[derive(Debug, Deserialize)]
pub struct NewComment {
  pub body: String,
}

/// Adds a comment to `issue` for the caller.
pub async fn add_comment(app: &App, opened: &Opened, issue: &str, body: &str) -> Answer<Comment> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  app.store.issue(id, issue)?.ok_or_else(|| missing(issue))?;
  let text = lines(body, "comment", 20_000)?;
  if text.is_empty() {
    return Err(ApiError::of("bad-request", "The comment is empty."));
  }
  let comment = Comment {
    id: fresh_id(),
    body: text,
    by: opened.caller.actor(),
    at: now_ms(),
  };
  app.store.with(|db| {
    db.execute(
      "INSERT INTO comments (id, issue, body, by, at) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![comment.id, issue, comment.body, comment.by, comment.at],
    )
  })?;
  app
    .store
    .with(|db| db.execute("UPDATE issues SET changed_at = ?2 WHERE id = ?1", params![issue, comment.at]))?;
  app.store.touch(id)?;
  app.events.publish("project.issue", id, Some(issue));
  Ok(comment)
}

/// `POST /projects/{projectId}/issues/{issueId}/comments`.
pub async fn comment(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, issue)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewComment>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let comment = add_comment(&app, &opened, &issue, &body.body).await?;
  Ok((StatusCode::CREATED, Json(comment)).into_response())
}

/// `POST /projects/{projectId}/issues/{issueId}/todos`: a TODO item raised from the issue.
pub async fn todo(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, issue)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(mut todo): Json<crate::todos::NewTodo>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let found = app.store.issue(&id, &issue)?.ok_or_else(|| missing(&issue))?;
  todo.issue = Some(issue);
  if todo.goal.is_none() {
    todo.goal = found.goal;
    todo.goal_inherited = true;
  }
  let item = crate::todos::raise(&app, &opened, todo).await?;
  Ok((StatusCode::CREATED, Json(item)).into_response())
}
