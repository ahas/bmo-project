//! The project's checklist: lines its members write and tick, which nothing runs (`docs/design.md`,
//! 「What a project is」).

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, fresh_id, given, line, now_ms};
use crate::projects::{AccountQuery, Page, open};

/// A line of the checklist as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
  pub id: String,
  pub text: String,
  pub done: bool,
  pub goal: Option<String>,
  pub position: f64,
  pub made_by: String,
  pub made_at: i64,
  pub changed_at: i64,
}

impl crate::store::Store {
  /// The checklist of `project` in its order.
  pub fn checklist(&self, project: &str) -> Result<Vec<Entry>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT id, text, done, goal, position, made_by, made_at, changed_at FROM checklist
         WHERE project = ?1 ORDER BY position, id",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(Entry {
          id: row.get(0)?,
          text: row.get(1)?,
          done: row.get(2)?,
          goal: row.get(3)?,
          position: row.get(4)?,
          made_by: row.get(5)?,
          made_at: row.get(6)?,
          changed_at: row.get(7)?,
        })
      })?;
      rows.collect()
    })
  }
}

fn missing(entry: &str) -> ApiError {
  ApiError::of("not-found", format!("No checklist line {entry} stands in the project."))
}

fn checked_goal(app: &App, project: &str, goal: &str) -> Result<(), ApiError> {
  if !app.store.goal_in(project, goal)? {
    return Err(ApiError::of("unknown-goal", format!("No goal {goal} stands in the project.")));
  }
  Ok(())
}

/// The one line of `project`, or 404.
fn standing_of(app: &App, project: &str, entry: &str) -> Result<Entry, ApiError> {
  app
    .store
    .checklist(project)?
    .into_iter()
    .find(|held| held.id == entry)
    .ok_or_else(|| missing(entry))
}

/// `GET /projects/{projectId}/checklist`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Entry>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(Page {
    items: app.store.checklist(&id)?,
    more: false,
  }))
}

#[derive(Debug, Deserialize)]
pub struct NewEntry {
  pub text: String,
  pub goal: Option<String>,
}

/// `POST /projects/{projectId}/checklist`: the line stands last.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewEntry>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let text = line(&body.text, "text", 1, 500)?;
  if let Some(goal) = &body.goal {
    checked_goal(&app, &id, goal)?;
  }
  let entry = fresh_id();
  let position = app.store.next_position("checklist", &id)?;
  app.store.with(|db| {
    db.execute(
      "INSERT INTO checklist (id, project, text, goal, position, made_by, made_at, changed_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
      params![entry, id, text, body.goal, position, opened.caller.actor(), now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.checklist", &id, Some(&entry));
  Ok((StatusCode::CREATED, Json(standing_of(&app, &id, &entry)?)).into_response())
}

#[derive(Debug, Deserialize)]
pub struct EntryPatch {
  pub text: Option<String>,
  pub done: Option<bool>,
  #[serde(default)]
  pub goal: bmo_app_service::Patch<String>,
  pub position: Option<f64>,
}

/// `PATCH /projects/{projectId}/checklist/{entryId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, entry)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<EntryPatch>,
) -> Answer<Json<Entry>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  standing_of(&app, &id, &entry)?;
  let text = patch.text.as_deref().map(|text| line(text, "text", 1, 500)).transpose()?;
  let goal = given(&patch.goal);
  if let Some(Some(goal)) = goal {
    checked_goal(&app, &id, goal)?;
  }
  app.store.with(|db| {
    db.execute(
      "UPDATE checklist SET text = COALESCE(?3, text), done = COALESCE(?4, done),
         goal = CASE WHEN ?5 THEN ?6 ELSE goal END, position = COALESCE(?7, position), changed_at = ?8
       WHERE project = ?1 AND id = ?2",
      params![id, entry, text, patch.done, goal.is_some(), goal.flatten(), patch.position, now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.checklist", &id, Some(&entry));
  Ok(Json(standing_of(&app, &id, &entry)?))
}

/// `DELETE /projects/{projectId}/checklist/{entryId}`.
pub async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, entry)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let gone = app
    .store
    .with(|db| db.execute("DELETE FROM checklist WHERE project = ?1 AND id = ?2", [&id, &entry]))?;
  if gone == 0 {
    return Err(missing(&entry));
  }
  app.store.touch(&id)?;
  app.events.publish("project.checklist", &id, Some(&entry));
  Ok(StatusCode::NO_CONTENT)
}
