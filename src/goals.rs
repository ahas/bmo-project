//! The project's own words that are kept with their versions (`docs/api.md`, 「The context」, 「Goals」): the context,
//! the project goal, and the short-term goals in their members' order.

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
use crate::projects::{AccountQuery, Page, limit_of, open};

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

/// The project goal as it stands.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
  pub statement: String,
  pub conditions: Vec<String>,
  pub reached_at: Option<i64>,
  pub version: i64,
  pub written_by: Option<String>,
  pub written_at: Option<i64>,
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

  pub fn goal_versions(
    &self,
    project: &str,
    before: Option<i64>,
    limit: usize,
  ) -> Result<Vec<Goal>, ApiError> {
    let reached: Option<i64> = self.with(|db| {
      db.query_row("SELECT goal_reached_at FROM projects WHERE id = ?1", [project], |row| row.get(0))
        .optional()
        .map(Option::flatten)
    })?;
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT statement, conditions, version, written_by, written_at FROM goal_versions
         WHERE project = ?1 AND version < ?2 ORDER BY version DESC LIMIT ?3",
      )?;
      let rows =
        statement.query_map(params![project, before.unwrap_or(i64::MAX), limit as i64], |row| {
          let conditions: String = row.get(1)?;
          Ok(Goal {
            statement: row.get(0)?,
            conditions: serde_json::from_str(&conditions).unwrap_or_default(),
            reached_at: reached,
            version: row.get(2)?,
            written_by: row.get(3)?,
            written_at: row.get(4)?,
          })
        })?;
      rows.collect()
    })
  }

  pub fn goal(&self, project: &str) -> Result<Goal, ApiError> {
    let reached = self.project(project)?.and_then(|row| row.goal_reached_at);
    Ok(self.goal_versions(project, None, 1)?.into_iter().next().unwrap_or(Goal {
      statement: String::new(),
      conditions: Vec::new(),
      reached_at: reached,
      version: 0,
      written_by: None,
      written_at: None,
    }))
  }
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

/// `GET /projects/{projectId}/goal`.
pub async fn goal(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Goal>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(app.store.goal(&id)?))
}

#[derive(Debug, Deserialize)]
pub struct GoalWrite {
  pub statement: String,
  #[serde(default)]
  pub conditions: Vec<String>,
  pub version: i64,
}

/// `PUT /projects/{projectId}/goal`.
pub async fn write_goal(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<GoalWrite>,
) -> Answer<Json<Goal>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let statement = lines(&body.statement, "goal", 2000)?;
  let conditions = body
    .conditions
    .iter()
    .map(|condition| line(condition, "condition", 1, 500))
    .collect::<Result<Vec<_>, _>>()?;
  let current = app.store.goal(&id)?;
  if body.version != current.version {
    return Err(conflict("goal", current.version));
  }
  let conditions = serde_json::to_string(&conditions).unwrap_or_else(|_| "[]".into());
  app.store.with(|db| {
    db.execute(
      "INSERT INTO goal_versions (project, version, statement, conditions, written_by, written_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![id, current.version + 1, statement, conditions, opened.caller.actor(), now_ms()],
    )
  })?;
  app
    .store
    .with(|db| db.execute("UPDATE projects SET goal_reached_at = NULL WHERE id = ?1", [&id]))?;
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, None);
  Ok(Json(app.store.goal(&id)?))
}

/// `GET /projects/{projectId}/goal/versions`.
pub async fn goal_versions(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<VersionsQuery>,
) -> Answer<Json<Page<Goal>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = limit_of(query.limit);
  let current = app.store.goal(&id)?.version;
  let before = query.after.unwrap_or(current).min(current);
  let mut items = app.store.goal_versions(&id, Some(before), limit + 1)?;
  let more = items.len() > limit;
  items.truncate(limit);
  Ok(Json(Page { items, more }))
}

/// `POST /projects/{projectId}/goal/reached`: by the owner alone.
pub async fn reached(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Goal>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Owner)?;
  app.store.with(|db| {
    db.execute(
      "UPDATE projects SET goal_reached_at = COALESCE(goal_reached_at, ?2) WHERE id = ?1",
      params![id, now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, None);
  Ok(Json(app.store.goal(&id)?))
}

/// A short-term goal as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShortGoal {
  pub id: String,
  pub title: String,
  pub why: String,
  pub due_at: Option<i64>,
  pub state: String,
  pub position: f64,
  pub set_by: String,
  pub set_at: i64,
  /// The issues that serve it.
  pub issues: Vec<String>,
  /// The TODO items naming it, as bmo-job holds them.
  pub todos: Vec<Value>,
}

impl crate::store::Store {
  pub fn short_goals(&self, project: &str, state: Option<&str>) -> Result<Vec<ShortGoal>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT g.id, g.title, g.why, g.due_at, g.state, g.position, g.set_by, g.set_at,
           (SELECT json_group_array(i.id) FROM issues i WHERE i.goal = g.id)
         FROM short_goals g WHERE g.project = ?1 AND (?2 IS NULL OR g.state = ?2) ORDER BY g.position, g.id",
      )?;
      let rows = statement.query_map(params![project, state], |row| {
        let issues: String = row.get(8)?;
        Ok(ShortGoal {
          id: row.get(0)?,
          title: row.get(1)?,
          why: row.get(2)?,
          due_at: row.get(3)?,
          state: row.get(4)?,
          position: row.get(5)?,
          set_by: row.get(6)?,
          set_at: row.get(7)?,
          issues: serde_json::from_str(&issues).unwrap_or_default(),
          todos: Vec::new(),
        })
      })?;
      rows.collect()
    })
  }

  pub fn short_goal_in(&self, project: &str, goal: &str) -> Result<bool, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT EXISTS (SELECT 1 FROM short_goals WHERE project = ?1 AND id = ?2)",
        [project, goal],
        |row| row.get(0),
      )
    })
  }

  fn last_position(&self, table: &str, project: &str) -> Result<f64, ApiError> {
    self.with(|db| {
      db.query_row(
        &format!("SELECT COALESCE(MAX(position), 0) FROM {table} WHERE project = ?1"),
        [project],
        |row| row.get(0),
      )
    })
  }

  /// The position after every row of `table` in `project`.
  pub fn next_position(&self, table: &str, project: &str) -> Result<f64, ApiError> {
    Ok(self.last_position(table, project)? + 1.0)
  }
}

/// The goal with its TODO items read from bmo-job; a bmo-job that does not answer leaves them out.
async fn with_todos(app: &App, project: &str, mut goal: ShortGoal) -> ShortGoal {
  goal.todos = crate::todos::labelled(app, project, &format!("goal={}", goal.id))
    .await
    .unwrap_or_default();
  goal
}

#[derive(Debug, Default, Deserialize)]
pub struct ShortGoalsQuery {
  pub account: Option<String>,
  pub state: Option<String>,
}

/// `GET /projects/{projectId}/short-goals`: the active ones where no state is named.
pub async fn short_goals(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<ShortGoalsQuery>,
) -> Answer<Json<Page<ShortGoal>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let state = query.state.as_deref().unwrap_or("active");
  let mut items = Vec::new();
  for goal in app.store.short_goals(&id, Some(state))? {
    items.push(with_todos(&app, &id, goal).await);
  }
  Ok(Json(Page { items, more: false }))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewShortGoal {
  pub title: String,
  #[serde(default)]
  pub why: String,
  pub due_at: Option<i64>,
  pub position: Option<f64>,
}

/// `POST /projects/{projectId}/short-goals`.
pub async fn set_short_goal(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewShortGoal>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let title = line(&body.title, "title", 1, 200)?;
  let why = line(&body.why, "why", 0, 1000)?;
  let position = match body.position {
    Some(position) => position,
    None => app.store.next_position("short_goals", &id)?,
  };
  let goal = fresh_id();
  let now = now_ms();
  app.store.with(|db| {
    db.execute(
      "INSERT INTO short_goals (id, project, title, why, due_at, state, position, set_by, set_at, changed_at)
       VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7, ?8, ?8)",
      params![goal, id, title, why, body.due_at, position, opened.caller.actor(), now],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, Some(&goal));
  let made = app.store.short_goals(&id, None)?.into_iter().find(|made| made.id == goal);
  Ok((StatusCode::CREATED, Json(made)).into_response())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortGoalPatch {
  pub title: Option<String>,
  pub why: Option<String>,
  #[serde(default)]
  pub due_at: bmo_app_service::Patch<i64>,
  pub position: Option<f64>,
  pub state: Option<String>,
}

/// `PATCH /projects/{projectId}/short-goals/{goalId}`.
pub async fn change_short_goal(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<ShortGoalPatch>,
) -> Answer<Json<ShortGoal>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  if !app.store.short_goal_in(&id, &goal)? {
    return Err(ApiError::of("not-found", format!("No short-term goal {goal} stands in the project.")));
  }
  let title = patch.title.as_deref().map(|title| line(title, "title", 1, 200)).transpose()?;
  let why = patch.why.as_deref().map(|why| line(why, "why", 0, 1000)).transpose()?;
  if let Some(state) = &patch.state
    && !["active", "reached", "dropped"].contains(&state.as_str())
  {
    return Err(ApiError::of("bad-request", "A short-term goal's state is active, reached or dropped."));
  }
  let due = given(&patch.due_at);
  app.store.with(|db| {
    db.execute(
      "UPDATE short_goals SET title = COALESCE(?3, title), why = COALESCE(?4, why),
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
  app.store.touch(&id)?;
  app.events.publish("project.goals", &id, Some(&goal));
  let changed = app
    .store
    .short_goals(&id, None)?
    .into_iter()
    .find(|changed| changed.id == goal)
    .ok_or_else(|| ApiError::failed("The goal changed is gone."))?;
  Ok(Json(with_todos(&app, &id, changed).await))
}
