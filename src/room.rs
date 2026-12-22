//! The project's room in the receiver (`docs/design.md`, 「What a project carries」, 「Keeping them in step」): made
//! with the project, titled with its name, holding its members, archived with it and removed with it, the
//! supervisors brought into it, a program of its own apart from its supervisors' other rooms, and the project's
//! brief. Every call that needs one names as `by` the account that made the project, whose supervisor the room
//! names; the room's hold and removal are this unit's own and name no account.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::directory::{Directory, id_text};
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, Row, open, scope_of};

/// The name the receiver keeps this unit's hold on a room under.
const HOLDER: &str = "project";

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
      &json!({ "title": row.name, "supervisors": supervisors, "openedBy": opened_by, "listed": false }),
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
  app.store.wait(id, "scope-room", "").map_err(|failed| failed.error)?;
  app.store.wait(id, "preset-room", "").map_err(|failed| failed.error)?;
  app.store.wait(id, "unlist-room", "").map_err(|failed| failed.error)?;
  app.store.wait(id, "hold-room", "").map_err(|failed| failed.error)?;
  app.store.wait(id, "routing-spread", "").map_err(|failed| failed.error)?;
  keep_own_program(app, &room).await;
  hand_brief(app, id).await;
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

/// Tells bmo-job the project's scope belongs to its room, so what concerns its items is told there.
pub async fn bind_scope(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  let room: i64 = room.parse().map_err(|why| format!("the room id {room} is no number: {why}"))?;
  app
    .job
    .send(Method::PUT, &format!("/scopes/{}/room", scope_of(id)), &json!({ "roomId": room }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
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

/// Keeps the room out of the console's room list: it is opened from the project's screen, where it stands beside the
/// project, and a removal from that list would take the project's room with it.
pub async fn unlist(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/listed"), &json!({ "listed": false }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Marks the room as this unit's, so no person removes it apart from its project.
pub async fn hold(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  mark_held(app, room_of(&row)?).await
}

async fn mark_held(app: &App, room: &str) -> Result<(), String> {
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/holder"), &json!({ "holder": HOLDER }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Archives the room or brings it back, as the project stands.
pub async fn archive(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(
      Method::PUT,
      &format!("/rooms/{room}/archive?by={}", row.made_by),
      &json!({ "archived": row.archived_at.is_some() }),
    )
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Removes the room of a project deleted since, named by the step's subject. The hold is set first: the receiver
/// takes this removal from a room's holder alone, and the project may have gone before its hold was.
pub async fn remove_gone(app: &App, room: &str) -> Result<(), String> {
  mark_held(app, room).await?;
  match app
    .receiver
    .call::<Value>(Method::DELETE, &format!("/rooms/{room}?holder={HOLDER}"), None)
    .await
  {
    Ok(_) => Ok(()),
    Err(failed) if failed.code() == Some("not-found") => Ok(()),
    Err(failed) => Err(failed.to_string()),
  }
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

/// Sets the room to keep a program of its own, so its turns run apart from the program its supervisors answer
/// their other rooms in. A failure is logged and changes nothing else: the room still works, on the shared program.
async fn keep_own_program(app: &App, room: &str) {
  let set = app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/own-program"), &json!({ "ownProgram": true }))
    .await;
  if let Err(failed) = set {
    eprintln!("bmo-project: the room {room} was not given a program of its own: {failed}");
  }
}

/// Hands the project's brief, as `brief::of` lays it out now, to its room, where the room is made. What the
/// project's brief is built from calls this after each change. A failure is logged and fails nothing.
pub async fn hand_brief(app: &App, id: &str) {
  let Ok(Some(row)) = app.store.project(id) else {
    return;
  };
  let Some(room) = row.room.clone() else {
    return;
  };
  let text = match crate::brief::of(app, &row, None).await {
    Ok(brief) => brief.text,
    Err(failed) => {
      eprintln!("bmo-project: the brief of {id} could not be read for its room: {}", failed.error);
      return;
    }
  };
  let handed = app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/brief"), &json!({ "brief": text }))
    .await;
  if let Err(failed) = handed {
    eprintln!("bmo-project: the brief of {id} was not handed to its room {room}: {failed}");
  }
}

fn room_needed(row: &Row) -> Answer<String> {
  row.room.clone().ok_or_else(|| {
    ApiError::of("unreachable", "The project's room is still being made.").next("Try again in a moment.")
  })
}

/// Whose a supervisor is, as agency files it: a person's account, or an organisation unit with its name.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Owner {
  Person { account: String },
  Unit { unit: String, name: String },
}

/// A supervisor as the screens show it: its name, the label it is shown by, its icon and whose it is.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Supervisor {
  pub name: String,
  pub label: String,
  pub icon: Option<String>,
  /// Null where agency answers no owner, or no such supervisor.
  pub owner: Option<Owner>,
}

/// A supervisor standing in the room, and whether the reader may take it out.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
  #[serde(flatten)]
  pub supervisor: Supervisor,
  pub removable: bool,
}

/// Every supervisor agency holds, read on the deployment's own call, which reaches every row.
async fn every_supervisor(app: &App) -> Answer<Vec<Value>> {
  let found = app.agency.get("/supervisors").await.map_err(upstream)?;
  Ok(found["items"].as_array().cloned().unwrap_or_default())
}

async fn shown(directory: &Directory, row: &Value) -> Supervisor {
  let name = row["name"].as_str().unwrap_or_default().to_owned();
  let owner = match (id_text(&row["ownerAccount"]), id_text(&row["ownerUnit"])) {
    (Some(account), _) => Some(Owner::Person { account }),
    (None, Some(unit)) => {
      // A unit bmo-web does not answer stands by its id.
      let named = directory.unit(&unit).await.ok().flatten().map(|held| held.name);
      Some(Owner::Unit {
        name: named.unwrap_or_else(|| unit.clone()),
        unit,
      })
    }
    (None, None) => None,
  };
  Supervisor {
    label: row["label"].as_str().filter(|label| !label.is_empty()).unwrap_or(&name).to_owned(),
    icon: row["icon"].as_str().filter(|icon| !icon.is_empty()).map(str::to_owned),
    owner,
    name,
  }
}

/// Whether `account` owns the supervisor: it is filed under their account, or under a unit they head.
async fn owns(directory: &Directory, account: &str, supervisor: &Supervisor) -> Answer<bool> {
  match &supervisor.owner {
    Some(Owner::Person { account: owner }) => Ok(owner == account),
    Some(Owner::Unit { unit, .. }) => directory.heads_over(account, unit).await.map_err(upstream),
    None => Ok(false),
  }
}

/// `GET /projects/{projectId}/room/supervisors`: the supervisors standing in the room, none while it is being made.
pub async fn standing(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let Some(room) = opened.project.room.clone() else {
    return Ok(Json(json!({ "items": [], "more": false })));
  };
  let held = app.receiver.get(&format!("/rooms/{room}")).await.map_err(upstream)?;
  let names: Vec<String> = held["supervisors"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|name| name.as_str().map(str::to_owned))
    .collect();
  // A supervisor agency holds no row of stands by its name alone; agency not answering fails the read.
  let every = if names.is_empty() { vec![] } else { every_supervisor(&app).await? };
  let manages = opened.member && opened.held >= Permission::Manage && opened.live().is_ok();
  let mut items = Vec::new();
  for name in names {
    let supervisor = match every.iter().find(|row| row["name"].as_str() == Some(name.as_str())) {
      Some(row) => shown(&opened.directory, row).await,
      None => Supervisor {
        label: name.clone(),
        name,
        icon: None,
        owner: None,
      },
    };
    // An owner bmo-web cannot judge now is offered no removal; the route judges again when it is asked.
    let removable = opened.live().is_ok()
      && (manages || owns(&opened.directory, &opened.caller.account, &supervisor).await.unwrap_or(false));
    items.push(Standing {
      supervisor,
      removable,
    });
  }
  Ok(Json(json!({ "items": items, "more": false })))
}

/// `GET /projects/{projectId}/room/supervisor-choices`: every supervisor agency holds, whoever's it is, for one who
/// may bring one into the room.
pub async fn choices(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let mut items = Vec::new();
  for row in every_supervisor(&app).await? {
    if row["name"].as_str().is_some_and(|name| !name.is_empty()) {
      items.push(shown(&opened.directory, &row).await);
    }
  }
  Ok(Json(json!({ "items": items, "more": false })))
}

/// The supervisor `POST /projects/{projectId}/room/supervisors` brings in.
#[derive(Debug, Deserialize)]
pub struct Bringing {
  pub supervisor: String,
}

/// `POST /projects/{projectId}/room/supervisors`: any supervisor, by its name, brought into the room; the room is
/// set to its own program and handed the brief beside it.
pub async fn bring(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Bringing>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let supervisor = body.supervisor.trim();
  if supervisor.is_empty() {
    return Err(ApiError::of("bad-request", "Name the supervisor to bring into the room."));
  }
  let room = room_needed(&opened.project)?;
  let answered = app
    .receiver
    .send(
      Method::POST,
      &format!("/rooms/{room}/supervisors"),
      &json!({ "supervisor": supervisor }),
    )
    .await
    .map_err(|failed| {
      if failed.is(reqwest::StatusCode::NOT_FOUND) {
        ApiError::of("not-found", format!("No supervisor {supervisor} is registered."))
      } else {
        upstream(failed)
      }
    })?;
  keep_own_program(&app, &room).await;
  hand_brief(&app, &id).await;
  app.events.publish("project.changed", &id, None);
  Ok(Json(json!({ "supervisors": answered["supervisors"] })))
}

/// `DELETE /projects/{projectId}/room/supervisors/{supervisorName}`: by its owner, or a manager.
pub async fn take_out(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.live()?;
  let row = match app.agency.get(&format!("/supervisors/{name}")).await {
    Ok(row) => Some(row),
    Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => None,
    Err(failed) => return Err(upstream(failed)),
  };
  let own = match &row {
    Some(row) => {
      owns(&opened.directory, &opened.caller.account, &shown(&opened.directory, row).await).await?
    }
    None => false,
  };
  if !own {
    opened.writes(Permission::Manage)?;
  }
  let room = room_needed(&opened.project)?;
  let answered = app
    .receiver
    .call::<Value>(Method::DELETE, &format!("/rooms/{room}/supervisors/{name}"), None)
    .await
    .map_err(upstream)?;
  app.events.publish("project.changed", &id, None);
  Ok(Json(json!({ "supervisors": answered["supervisors"] })))
}
