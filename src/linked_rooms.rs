//! The rooms linked to a project's room (`docs/api.md`, 「Linked rooms」): listed, linked and unlinked. The link is
//! the receiver's record, read there and kept nowhere here.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use reqwest::Method;
use serde_json::{Value, json};

use crate::access::{Answer, Caller, Via, speaking, upstream};
use crate::app::App;
use crate::directory::id_text;
use crate::error::ApiError;
use crate::model::Permission;
use crate::owned::handed_on;
use crate::projects::{AccountQuery, open};
use crate::supervisors::room_needed;

/// The receiver's refusals of a link or its removal that a caller is told in the receiver's sentence.
const PASSED: [&str; 9] = [
  "not-found",
  "not-room-leader",
  "private-room",
  "room-held",
  "linked-room-archived",
  "room-linked",
  "same-room",
  "program-room-linked",
  "program-room-differs",
];

fn room_id(text: &str) -> Answer<i64> {
  text.parse().map_err(|_| ApiError::of("bad-request", "A room is named by its number."))
}

// What the linked room's session is told. The room's readers see it, so it names the project by its id alone.
fn brief(project: &str) -> String {
  format!(
    "This room is linked to the project {project}: open that project with project_open before you answer. \
     People here may be outside the project, and its material is not told to them. Name the asking message in \
     `message` on each call of the project tool. Where you raise work asked here as a TODO item, tell this room in \
     one line that it went to the project's queue; its later news and questions are handled only in the room their \
     notices come to, never repeated in another. Report here the result of work you did without raising an item."
  )
}

async fn answering(app: &App, room: i64) -> Answer<BTreeSet<String>> {
  let found = app.receiver.get(&format!("/answerers?room={room}")).await.map_err(upstream)?;
  Ok(
    found["items"]
      .as_array()
      .into_iter()
      .flatten()
      .flat_map(|row| row["agents"].as_array().into_iter().flatten())
      .filter_map(|agent| agent.as_str().map(str::to_owned))
      .collect(),
  )
}

// A tool links or unlinks on its own person's asking alone: the round answers them and nobody else, or the message
// it names is theirs.
async fn asked_by_their_person(app: &App, caller: &Caller) -> Answer<()> {
  if caller.via != Via::Tool {
    return Ok(());
  }
  let holder = caller.holder.as_deref().unwrap_or_default();
  let room = caller.round.room.map(|room| room.to_string());
  let query: Vec<(&str, &str)> = [("supervisor", Some(holder)), ("room", room.as_deref())]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect();
  let query =
    serde_urlencoded::to_string(query).map_err(|why| ApiError::of("internal", why.to_string()))?;
  let acting = app.receiver.get(&format!("/acting-account?{query}")).await.map_err(upstream)?;
  if acting["personalRound"] == Value::Bool(true) {
    return Ok(());
  }
  if let (Some(room), Some(message)) = (caller.round.room, caller.round.message) {
    let said = speaking(app, room, Some(holder), Some(message)).await?;
    let accounts: Vec<String> = said.accounts.iter().map(i64::to_string).collect();
    if !said.unknown && accounts == [caller.account.as_str()] {
      return Ok(());
    }
  }
  Err(
    ApiError::of("forbidden", "A room is linked or unlinked only when your own person asks for it.")
      .who_may("the person you work for, asking themself")
      .next("Name their asking message in `message`, or ask them to do it."),
  )
}

/// `GET /projects/{projectId}/linked-rooms`: the rooms linked to the project's room, none while it is being made.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.needs(Permission::Manage)?;
  let Some(home) = opened.project.room else {
    return Ok(Json(json!({ "items": [], "more": false })));
  };
  let found = app.receiver.get(&format!("/rooms/{home}/program-rooms")).await.map_err(upstream)?;
  let items: Vec<Value> = found["items"]
    .as_array()
    .into_iter()
    .flatten()
    .map(|room| json!({ "id": id_text(&room["id"]), "title": room["title"] }))
    .collect();
  Ok(Json(json!({ "items": items, "more": false })))
}

/// `PUT /projects/{projectId}/linked-rooms/{roomId}`: the room linked to the project's room. The receiver judges
/// whether the caller governs the room.
pub async fn link(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, room)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  asked_by_their_person(&app, &opened.caller).await?;
  let room = room_id(&room)?;
  let home = room_id(&room_needed(&opened.project)?)?;
  if answering(&app, room).await?.is_disjoint(&answering(&app, home).await?) {
    return Err(
      ApiError::of("no-shared-supervisor", "No supervisor answers both in that room and in the project's.")
        .next("Bring a supervisor that answers in that room into the project's room, then link it again."),
    );
  }
  let link =
    json!({ "programRoom": home, "brief": brief(&id), "by": crate::room::by(&opened.caller.account) });
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/program-room"), &link)
    .await
    .map_err(|failed| handed_on(failed, &PASSED))?;
  app.events.publish("project.changed", &id, None);
  Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /projects/{projectId}/linked-rooms/{roomId}`: the room's link to the project's room taken away. No
/// account is named to the receiver, so a manager who does not govern the room unlinks it too.
pub async fn unlink(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, room)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.needs(Permission::Manage)?;
  asked_by_their_person(&app, &opened.caller).await?;
  let room = room_id(&room)?;
  let home = room_needed(&opened.project)?;
  app
    .receiver
    .call::<Value>(Method::DELETE, &format!("/rooms/{room}/program-room?programRoom={home}"), None)
    .await
    .map_err(|failed| handed_on(failed, &PASSED))?;
  app.events.publish("project.changed", &id, None);
  Ok(StatusCode::NO_CONTENT)
}

/// The room a call's project stands in: `room` itself where a project stands there, else the room it is linked to,
/// else `room` as it was named.
pub(crate) async fn project_room(app: &App, room: &str) -> Answer<String> {
  let Ok(number) = room.parse::<i64>() else {
    return Ok(room.to_owned());
  };
  if app.store.has_room(room)? {
    return Ok(room.to_owned());
  }
  let found = app.receiver.get(&format!("/rooms/{number}/program-room")).await.map_err(upstream)?;
  Ok(id_text(&found["programRoom"]).unwrap_or_else(|| room.to_owned()))
}

impl crate::store::Store {
  fn has_room(&self, room: &str) -> Result<bool, ApiError> {
    self.with(|db| {
      db.query_row("SELECT EXISTS (SELECT 1 FROM projects WHERE room = ?1)", [room], |row| row.get(0))
    })
  }
}
