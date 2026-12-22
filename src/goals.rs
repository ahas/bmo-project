//! The project's own words: the context, kept with its versions (`docs/api.md`, 「The context」), and its goals in
//! their members' order, each with the repositories it concerns and the TODO items that name it (「Goals」).

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, fresh_id, given, line, lines, now_ms};
use crate::projects::{AccountQuery, Page, limit_of, open};
use crate::todos::QueueItem;
use bmo_app_service::Patch;

/// The context as it stands.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Context {
  pub text: String,
  /// 0 where none was ever written.
  pub version: i64,
  pub written_by: Option<String>,
  pub written_at: Option<i64>,
}

/// The states a goal stands in, in the order a screen groups them by (`docs/design.md`, 「Goals」).
pub const STATES: [&str; 3] = ["planned", "active", "done"];

/// A goal as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
  pub id: String,
  pub title: String,
  pub why: String,
  pub due_at: Option<i64>,
  pub state: String,
  pub position: f64,
  pub set_by: String,
  pub set_at: i64,
  /// The project's repositories it concerns; none means all of them.
  pub repositories: Vec<String>,
  /// The issues that bear on it.
  pub issues: Vec<String>,
  /// The TODO items naming it, as bmo-job holds them.
  pub todos: Vec<Value>,
  pub progress: Progress,
}

/// How far a goal's items have gone, read off bmo-job's states: its items done, over the items that stand.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
  pub done: usize,
  pub total: usize,
}

/// Whether bmo-job still counts an item towards a goal's progress.
pub fn stands(state: &str) -> bool {
  state != "dropped" && state != "merged"
}

/// What every reading of a goal takes out of the goals table, in this order, its two lists as JSON arrays.
const GOAL_COLUMNS: &str = "g.id, g.title, g.why, g.due_at, g.state, g.position, g.set_by, g.set_at, \
   COALESCE((SELECT json_group_array(r.repository) FROM goal_repositories r WHERE r.goal = g.id), '[]'), \
   COALESCE((SELECT json_group_array(i.id) FROM issues i WHERE i.goal = g.id), '[]')";

/// One goal as `GOAL_COLUMNS` answers it, with no items read from bmo-job yet.
fn goal_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Goal> {
  Ok(Goal {
    id: row.get(0)?,
    title: row.get(1)?,
    why: row.get(2)?,
    due_at: row.get(3)?,
    state: row.get(4)?,
    position: row.get(5)?,
    set_by: row.get(6)?,
    set_at: row.get(7)?,
    repositories: crate::store::json_column(row, 8, "goals.repositories")?,
    issues: crate::store::json_column(row, 9, "goals.issues")?,
    todos: Vec::new(),
    progress: Progress::default(),
  })
}

impl crate::store::Store {
  pub fn context_versions(
    &self,
    project: &str,
    before: Option<i64>,
    limit: usize,
  ) -> Result<Vec<Context>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT text, version, written_by, written_at FROM context_versions
         WHERE project = ?1 AND version < ?2 ORDER BY version DESC LIMIT ?3",
      )?;
      let rows =
        statement.query_map(params![project, before.unwrap_or(i64::MAX), limit as i64], |row| {
          Ok(Context {
            text: row.get(0)?,
            version: row.get(1)?,
            written_by: row.get(2)?,
            written_at: row.get(3)?,
          })
        })?;
      rows.collect()
    })
  }

  pub fn context(&self, project: &str) -> Result<Context, ApiError> {
    Ok(self.context_versions(project, None, 1)?.into_iter().next().unwrap_or(Context {
      text: String::new(),
      version: 0,
      written_by: None,
      written_at: None,
    }))
  }

  /// The goals of `project` in their order, with no items read from bmo-job yet.
  pub fn goals(&self, project: &str, state: Option<&str>) -> Result<Vec<Goal>, ApiError> {
    self.read_goals(
      "g.project = ?1 AND (?2 IS NULL OR g.state = ?2) ORDER BY g.position, g.id",
      params![project, state],
    )
  }

  /// The one goal of `project` by its id, or nothing where it is none of the project's.
  pub fn goal_row_of(&self, project: &str, goal: &str) -> Result<Option<Goal>, ApiError> {
    let mut found = self.read_goals("g.project = ?1 AND g.id = ?2", params![project, goal])?;
    Ok(found.pop())
  }

  /// The goals `where_` picks out, in the order its tail asks for them.
  fn read_goals(&self, where_: &str, values: &[&dyn rusqlite::ToSql]) -> Result<Vec<Goal>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached(&format!("SELECT {GOAL_COLUMNS} FROM goals g WHERE {where_}"))?;
      let rows = statement.query_map(values, goal_row)?;
      rows.collect()
    })
  }

  pub fn goal_in(&self, project: &str, goal: &str) -> Result<bool, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT EXISTS (SELECT 1 FROM goals WHERE project = ?1 AND id = ?2)",
        [project, goal],
        |row| row.get(0),
      )
    })
  }

  /// The repositories a goal chose, in their order; none where it concerns all of the project's.
  pub fn goal_repositories(&self, goal: &str) -> Result<Vec<String>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT repository FROM goal_repositories WHERE goal = ?1 ORDER BY repository")?;
      let rows = statement.query_map([goal], |row| row.get(0))?;
      rows.collect()
    })
  }

  /// Lays `repositories` as the whole choice of a goal; an empty list means it concerns them all.
  pub fn set_goal_repositories(&self, goal: &str, repositories: &[String]) -> Result<(), ApiError> {
    self.with(|db| {
      db.execute("DELETE FROM goal_repositories WHERE goal = ?1", [goal])?;
      for repository in repositories {
        db.execute(
          "INSERT OR IGNORE INTO goal_repositories (goal, repository) VALUES (?1, ?2)",
          params![goal, repository],
        )?;
      }
      Ok(())
    })
  }

  /// Takes `repository` out of every goal's choice, which is what its leaving the project does.
  pub fn repository_leaves_goals(&self, project: &str, repository: &str) -> Result<(), ApiError> {
    self.with(|db| {
      db.execute(
        "DELETE FROM goal_repositories WHERE repository = ?2
         AND goal IN (SELECT id FROM goals WHERE project = ?1)",
        params![project, repository],
      )?;
      Ok(())
    })
  }
}

/// The refusal of a body that names a goal the project does not hold.
pub(crate) fn unknown(goal: &str) -> ApiError {
  ApiError::of("unknown-goal", format!("No goal {goal} stands in the project."))
}

/// The refusal of an address that names one.
fn missing(goal: &str) -> ApiError {
  ApiError::of("not-found", format!("No goal {goal} stands in the project."))
}

fn conflict(what: &str, current: i64) -> ApiError {
  ApiError::of(
    "version-conflict",
    format!("The {what} was written since: it stands at version {current}."),
  )
  .next("Read it again and write from the version that stands.")
}

#[derive(Debug, Default, Deserialize)]
pub struct VersionsQuery {
  pub account: Option<String>,
  pub after: Option<i64>,
  pub limit: Option<usize>,
}

/// `GET /projects/{projectId}/context`.
pub async fn context(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Context>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(app.store.context(&id)?))
}

#[derive(Debug, Deserialize)]
pub struct ContextWrite {
  pub text: String,
  pub version: i64,
}

/// `PUT /projects/{projectId}/context`: written from the version that stands, else 409.
pub async fn write_context(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<ContextWrite>,
) -> Answer<Json<Context>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let text = lines(&body.text, "context", app.settings.project.max_context_chars)?;
  let current = app.store.context(&id)?;
  if body.version != current.version {
    return Err(conflict("context", current.version));
  }
  app.store.with(|db| {
    db.execute(
      "INSERT INTO context_versions (project, version, text, written_by, written_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![id, current.version + 1, text, opened.caller.actor(), now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.context", &id, None);
  crate::room::hand_brief(&app, &id).await;
  Ok(Json(app.store.context(&id)?))
}

/// `GET /projects/{projectId}/context/versions`: the earlier ones, newest first, past `after` (a version).
pub async fn context_versions(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<VersionsQuery>,
) -> Answer<Json<Page<Context>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = limit_of(query.limit);
  let current = app.store.context(&id)?.version;
  let before = query.after.unwrap_or(current).min(current);
  let mut items = app.store.context_versions(&id, Some(before), limit + 1)?;
  let more = items.len() > limit;
  items.truncate(limit);
  Ok(Json(Page { items, more }))
}

/// Lays the items each goal holds over the queue this unit read once, and counts where each has got to.
fn with_items(mut goals: Vec<Goal>, held: &[QueueItem]) -> Vec<Goal> {
  for goal in &mut goals {
    let own: Vec<&QueueItem> =
      held.iter().filter(|item| item.goal.as_deref() == Some(goal.id.as_str())).collect();
    goal.progress = Progress {
      done: own.iter().filter(|item| item.state == "done").count(),
      total: own.iter().filter(|item| stands(&item.state)).count(),
    };
    goal.todos = own
      .iter()
      .map(|item| {
        serde_json::json!({ "itemId": item.item, "title": item.title, "state": item.state, "tags": item.tags })
      })
      .collect();
  }
  goals
}

/// The goals, with their items and progress read from the project's queue as it stands; a bmo-job that does not
/// answer fails the read.
async fn answered(app: &App, project: &str, goals: Vec<Goal>) -> Answer<Vec<Goal>> {
  let held = crate::todos::queue_items(app, project).await?;
  Ok(with_items(goals, &held))
}

#[derive(Debug, Default, Deserialize)]
pub struct GoalsQuery {
  pub account: Option<String>,
  pub state: Option<String>,
}

/// `GET /projects/{projectId}/goals`: every state where `state` names none.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<GoalsQuery>,
) -> Answer<Json<Page<Goal>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let items = answered(&app, &id, app.store.goals(&id, query.state.as_deref())?).await?;
  Ok(Json(Page { items, more: false }))
}

/// `GET /projects/{projectId}/goals/{goalId}`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Goal>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let standing = standing_of(&app, &id, &goal).await?;
  Ok(Json(standing))
}

/// The one goal of `project`, with its items, or 404.
async fn standing_of(app: &App, project: &str, goal: &str) -> Answer<Goal> {
  let stored = app.store.goal_row_of(project, goal)?.ok_or_else(|| missing(goal))?;
  Ok(answered(app, project, vec![stored]).await?.remove(0))
}

/// The repositories a goal may choose: each one it names must be one of the project's.
fn checked_choice(app: &App, project: &str, repositories: &[String]) -> Result<Vec<String>, ApiError> {
  let held: HashSet<String> = app.store.repositories_of(project)?.into_iter().collect();
  let mut chosen = Vec::new();
  for repository in repositories {
    if !held.contains(repository.as_str()) {
      return Err(
        ApiError::of("not-in-project", format!("The repository {repository} is not one of the project's."))
          .next(
            "Include it in the project with bmo/project_repository, or choose among the ones that stand.",
          ),
      );
    }
    if !chosen.contains(repository) {
      chosen.push(repository.clone());
    }
  }
  Ok(chosen)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGoal {
  pub title: String,
  #[serde(default)]
  pub why: String,
  pub due_at: Option<i64>,
  pub position: Option<f64>,
  #[serde(default)]
  pub repositories: Vec<String>,
}

/// `POST /projects/{projectId}/goals`: a new goal stands `planned`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewGoal>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let title = line(&body.title, "title", 1, 200)?;
  let why = line(&body.why, "why", 0, 1000)?;
  let repositories = checked_choice(&app, &id, &body.repositories)?;
  let position = match body.position {
    Some(position) => position,
    None => app.store.next_position("goals", &id)?,
  };
  let goal = fresh_id();
  let now = now_ms();
  app.store.with(|db| {
    db.execute(
      "INSERT INTO goals (id, project, title, why, due_at, state, position, set_by, set_at, changed_at)
       VALUES (?1, ?2, ?3, ?4, ?5, 'planned', ?6, ?7, ?8, ?8)",
      params![goal, id, title, why, body.due_at, position, opened.caller.actor(), now],
    )
  })?;
  app.store.set_goal_repositories(&goal, &repositories)?;
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, Some(&goal));
  crate::room::hand_brief(&app, &id).await;
  let made = standing_of(&app, &id, &goal).await?;
  Ok((StatusCode::CREATED, Json(made)).into_response())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalPatch {
  pub title: Option<String>,
  pub why: Option<String>,
  #[serde(default)]
  pub due_at: Patch<i64>,
  pub position: Option<f64>,
  pub state: Option<String>,
  /// The whole new choice; given nowhere it leaves the choice as it stands.
  #[serde(default)]
  pub repositories: Patch<Vec<String>>,
}

/// `PATCH /projects/{projectId}/goals/{goalId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<GoalPatch>,
) -> Answer<Json<Goal>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  if !app.store.goal_in(&id, &goal)? {
    return Err(missing(&goal));
  }
  let title = patch.title.as_deref().map(|title| line(title, "title", 1, 200)).transpose()?;
  let why = patch.why.as_deref().map(|why| line(why, "why", 0, 1000)).transpose()?;
  if let Some(state) = &patch.state
    && !STATES.contains(&state.as_str())
  {
    return Err(ApiError::of("bad-request", "A goal's state is planned, active or done."));
  }
  let repositories = match &patch.repositories {
    Patch::Keep => None,
    Patch::Clear => Some(Vec::new()),
    Patch::Set(chosen) => Some(checked_choice(&app, &id, chosen)?),
  };
  let due = given(&patch.due_at);
  app.store.with(|db| {
    db.execute(
      "UPDATE goals SET title = COALESCE(?3, title), why = COALESCE(?4, why),
         due_at = CASE WHEN ?5 THEN ?6 ELSE due_at END, position = COALESCE(?7, position),
         state = COALESCE(?8, state), changed_at = ?9
       WHERE project = ?1 AND id = ?2",
      params![
        id,
        goal,
        title,
        why,
        due.is_some(),
        due.flatten().copied(),
        patch.position,
        patch.state,
        now_ms()
      ],
    )
  })?;
  if let Some(repositories) = repositories {
    app.store.set_goal_repositories(&goal, &repositories)?;
  }
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, Some(&goal));
  crate::room::hand_brief(&app, &id).await;
  let changed = standing_of(&app, &id, &goal).await?;
  Ok(Json(changed))
}

/// `DELETE /projects/{projectId}/goals/{goalId}`: the items that named it go to no goal, and stand on their own.
pub async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let gone = app
    .store
    .with(|db| db.execute("DELETE FROM goals WHERE project = ?1 AND id = ?2", [&id, &goal]))?;
  if gone == 0 {
    return Err(missing(&goal));
  }
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, Some(&goal));
  crate::room::hand_brief(&app, &id).await;
  Ok(StatusCode::NO_CONTENT)
}
