//! The project's room in the receiver (`docs/design.md`, 「What a project carries」, 「Keeping them in step」): made
//! with the project, titled with its name, holding its members, archived with it, and the supervisors its members
//! designate there. Every call names as `by` the account that made the project, whose supervisor the room names.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use rusqlite::params;
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, Row, open};

/// The supervisor agency files under `account`, where one is.
pub async fn supervisor_of(app: &App, account: &str) -> Result<Option<String>, String> {
  let found = app
    .agency
    .get(&format!("/supervisors?ownerAccount={account}"))
    .await
    .map_err(|why| why.to_string())?;
  Ok(
    found["items"]
      .as_array()
      .into_iter()
      .flatten()
      .find(|supervisor| crate::directory::id_text(&supervisor["ownerAccount"]).as_deref() == Some(account))
      .and_then(|supervisor| supervisor["name"].as_str())
      .map(str::to_owned),
  )
}

fn project(app: &App, id: &str) -> Result<Row, String> {
  app
    .store
    .project(id)
    .map_err(|failed| failed.error)?
    .ok_or_else(|| format!("the project {id} is gone"))
}

fn room_of(row: &Row) -> Result<&str, String> {
  row.room.as_deref().ok_or_else(|| "the room is not made yet".to_owned())
}

/// Makes the room where it is not made, with its maker's supervisor and the maker its first member.
pub async fn make(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  if row.room.is_some() {
    return Ok(());
  }
  let supervisors: Vec<String> = supervisor_of(app, &row.made_by).await?.into_iter().collect();
  let opened_by: Value =
    row.made_by.parse::<i64>().map(Value::from).unwrap_or(Value::from(row.made_by.clone()));
  let room = app
    .receiver
    .send(
      Method::POST,
      "/rooms",
      &json!({ "title": row.name, "supervisors": supervisors, "openedBy": opened_by }),
    )
    .await
    .map_err(|why| why.to_string())?;
  let room = crate::directory::id_text(&room["id"]).ok_or("the receiver answered no room id")?;
  app
    .store
    .with(|db| {
      db.execute("UPDATE projects SET room = ?2 WHERE id = ?1 AND room IS NULL", params![id, room])
    })
    .map_err(|failed| failed.error)?;
  app.store.add_room_member(id, &row.made_by).map_err(|failed| failed.error)?;
  app.store.wait(id, "members", "").map_err(|failed| failed.error)?;
  if row.archived_at.is_some() {
    app.store.wait(id, "room-archive", "").map_err(|failed| failed.error)?;
  }
  Ok(())
}

/// What a request that made a project does: makes its room and carries its members now, where the receiver answers.
pub async fn stand(app: &App, id: &str) {
  crate::steps::run_project(app, id).await;
}

/// What a rename does: carries the title now, where the receiver answers.
pub async fn carry(app: &App, id: &str) {
  crate::steps::run_project(app, id).await;
}

/// Titles the room with the project's name.
pub async fn title(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/title"), &json!({ "title": row.name }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

fn by(row: &Row) -> Value {
  row.made_by.parse::<i64>().map(Value::from).unwrap_or(Value::from(row.made_by.clone()))
}

/// Archives the room or brings it back, as the project stands.
pub async fn archive(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(
      Method::PUT,
      &format!("/rooms/{room}/archive"),
      &json!({ "by": by(&row), "archived": row.archived_at.is_some() }),
    )
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Archives the room of a project deleted since; its maker is read from the room's archive step's subject.
pub async fn archive_gone(app: &App, _id: &str, subject: &str) -> Result<(), String> {
  let (room, maker) = subject.split_once('@').ok_or("the step names no room and maker")?;
  let by = maker.parse::<i64>().map(Value::from).unwrap_or(Value::from(maker));
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/archive"), &json!({ "by": by, "archived": true }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Keeps the room's members to the project's: lets in who holds a permission and takes out who no longer does, and
/// leaves the workers of a person no longer in the project to be removed.
pub async fn members(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?.to_owned();
  let directory = app.directory();
  let wanted: BTreeSet<String> = crate::members::everyone(app, &directory, &row)
    .await
    .map_err(|failed| failed.error)?
    .into_iter()
    .map(|member| member.account)
    .collect();
  let standing: BTreeSet<String> =
    app.store.room_members(id).map_err(|failed| failed.error)?.into_iter().collect();
  let coming: Vec<Value> = wanted
    .difference(&standing)
    .map(|account| account.parse::<i64>().map(Value::from).unwrap_or(Value::from(account.clone())))
    .collect();
  if !coming.is_empty() {
    app
      .receiver
      .send(
        Method::POST,
        &format!("/rooms/{room}/accounts"),
        &json!({ "accounts": coming, "by": by(&row) }),
      )
      .await
      .map_err(|why| why.to_string())?;
    for account in wanted.difference(&standing) {
      app.store.add_room_member(id, account).map_err(|failed| failed.error)?;
    }
  }
  for account in standing.difference(&wanted) {
    let taken = app
      .receiver
      .call(
        Method::DELETE,
        &format!("/rooms/{room}/accounts/{account}"),
        Some(&json!({ "by": by(&row) })),
      )
      .await;
    match taken {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {}
      Err(failed) => return Err(failed.to_string()),
    }
    app
      .store
      .with(|db| db.execute("DELETE FROM room_members WHERE project = ?1 AND account = ?2", [id, account]))
      .map_err(|failed| failed.error)?;
  }
  for worker in app.store.workers_of(id).map_err(|failed| failed.error)? {
    if !wanted.contains(&worker.account) {
      app.store.wait(id, "worker-remove", &worker.agent).map_err(|failed| failed.error)?;
    }
  }
  Ok(())
}

impl crate::store::Store {
  pub fn room_members(&self, project: &str) -> Result<Vec<String>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached("SELECT account FROM room_members WHERE project = ?1")?;
      let rows = statement.query_map([project], |row| row.get(0))?;
      rows.collect()
    })
  }

  pub fn add_room_member(&self, project: &str, account: &str) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute(
          "INSERT OR IGNORE INTO room_members (project, account) VALUES (?1, ?2)",
          [project, account],
        )
      })
      .map(drop)
  }
}

fn room_needed(row: &Row) -> Answer<String> {
  row.room.clone().ok_or_else(|| {
    ApiError::of("unreachable", "The project's room is still being made.").next("Try again in a moment.")
  })
}

/// `POST /projects/{projectId}/room/supervisors`: the caller's own supervisor, designated in the room.
pub async fn designate(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Read)?;
  let room = room_needed(&opened.project)?;
  let supervisor = supervisor_of(&app, &opened.caller.account)
    .await
    .map_err(|why| ApiError::of("unreachable", why))?
    .ok_or_else(|| {
      ApiError::of("not-found", "Agency files no supervisor under the caller's account.")
        .next("Set up your own BMO first.")
    })?;
  let answered = app
    .receiver
    .send(
      Method::POST,
      &format!("/rooms/{room}/supervisors"),
      &json!({ "supervisor": supervisor }),
    )
    .await
    .map_err(upstream)?;
  app.events.publish("project.changed", &id, None);
  Ok(Json(json!({ "supervisors": answered["supervisors"] })))
}

/// `DELETE /projects/{projectId}/room/supervisors/{supervisorName}`: by its owner, or a manager.
pub async fn undesignate(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, supervisor)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.live()?;
  let own = supervisor_of(&app, &opened.caller.account)
    .await
    .map_err(|why| ApiError::of("unreachable", why))?;
  if own.as_deref() != Some(supervisor.as_str()) {
    opened.needs(Permission::Manage)?;
  }
  let room = room_needed(&opened.project)?;
  let answered = app
    .receiver
    .call::<Value>(Method::DELETE, &format!("/rooms/{room}/supervisors/{supervisor}"), None)
    .await
    .map_err(upstream)?;
  app.events.publish("project.changed", &id, None);
  Ok(Json(json!({ "supervisors": answered["supervisors"] })))
}
