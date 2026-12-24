//! What a project's room lays over its supervisors' settings (`docs/api.md`, 「A supervisor's settings in a
//! project」). Agency keeps it and judges what a person and a supervisor may use; this unit judges who manages the
//! project and which supervisors stand in its room.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use reqwest::Method;
use serde_json::Value;

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::owned::handed_on;
use crate::projects::{AccountQuery, Opened, open};
use crate::supervisors::{names_in, room_needed};

/// The beat's step that takes away what agency keeps of a room, its subject `{room}` or `{room}/{supervisor}`.
pub(crate) const REMOVAL: &str = "room-settings-remove";

/// The refusals of agency's that are the caller's to read.
pub(crate) const REFUSALS: &[&str] = &[
  "bad-request",
  "forbidden",
  "not-found",
  "bad-effort",
  "bad-instructions",
  "road-not-supplied",
  "instructions-withheld",
  "agent-extensions-withheld",
  "app-refused",
  "changed-meanwhile",
];

/// The path of what agency keeps of `subject`.
fn path(subject: &str) -> String {
  format!("/own-room-settings/{subject}")
}

/// Takes away what agency keeps of `subject`.
pub(crate) async fn remove(app: &App, subject: &str) -> Result<(), String> {
  app
    .agency
    .call::<Value>(Method::DELETE, &path(subject), None)
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// The names of what each supervisor of the room has set apart, as agency answers them.
pub(crate) async fn apart(app: &App, room: &str) -> Result<Vec<Value>, crate::upstream::Failed> {
  let kept = app.agency.get(&path(room)).await?;
  Ok(kept["supervisors"].as_array().cloned().unwrap_or_default())
}

/// A project opened on one supervisor of its room.
struct Seat {
  opened: Opened,
  subject: String,
}

/// Refused unless a person who manages the project asks of a supervisor standing in its room. An agent is refused:
/// agency would take the account it acts for as the person asking.
async fn seat(app: &App, headers: &HeaderMap, query: &AccountQuery, id: &str, name: &str) -> Answer<Seat> {
  let opened = open(app, headers, query.account.as_deref(), id).await?;
  opened.writes(Permission::Manage)?;
  if opened.caller.holder.is_some() {
    return Err(
      ApiError::of("forbidden", "An agent does not reach the settings of a room's supervisors.")
        .who_may("a person who manages the project")
        .next("Ask the person to do it on the project's screen."),
    );
  }
  let room = room_needed(&opened.project)?;
  if !names_in(app, &room).await?.iter().any(|standing| standing == name) {
    return Err(ApiError::of("not-found", format!("No supervisor {name} stands in the project's room.")));
  }
  Ok(Seat {
    subject: format!("{room}/{name}"),
    opened,
  })
}

/// Calls agency at `path` in the name of the person who asks.
async fn asked(app: &App, seat: &Seat, method: Method, path: &str, body: &Value) -> Answer<Value> {
  let owner = [("Owner-Key", seat.opened.caller.account.as_str())];
  app
    .agency
    .call_with_body(method, path, body, &owner)
    .await
    .map_err(|failed| handed_on(failed, REFUSALS))
}

/// `GET /projects/{projectId}/room/supervisors/{supervisorName}/settings`
pub async fn read(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let seat = seat(&app, &headers, &query, &id, &name).await?;
  Ok(Json(asked(&app, &seat, Method::GET, &path(&seat.subject), &Value::Null).await?))
}

/// `GET /projects/{projectId}/room/supervisors/{supervisorName}/settings/models`
pub async fn models(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let seat = seat(&app, &headers, &query, &id, &name).await?;
  let path = format!("{}/models", path(&seat.subject));
  Ok(Json(asked(&app, &seat, Method::GET, &path, &Value::Null).await?))
}

/// `PATCH /projects/{projectId}/room/supervisors/{supervisorName}/settings`: the body goes to agency as it is, so
/// a field named null stays apart from one not named.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Value>,
) -> Answer<Json<Value>> {
  let seat = seat(&app, &headers, &query, &id, &name).await?;
  let changed = asked(&app, &seat, Method::PATCH, &path(&seat.subject), &body).await?;
  app.events.publish("project.changed", &id, None);
  Ok(Json(changed))
}

/// `DELETE /projects/{projectId}/room/supervisors/{supervisorName}/settings`
pub async fn forget(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let seat = seat(&app, &headers, &query, &id, &name).await?;
  asked(&app, &seat, Method::DELETE, &path(&seat.subject), &Value::Null).await?;
  app.events.publish("project.changed", &id, None);
  Ok(StatusCode::NO_CONTENT)
}
