//! The supervisors of the project's room (`docs/design.md`, 「What a project carries」): who stands in it, who may
//! be brought in, and the routes that bring one in and take one out.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::directory::{Directory, id_text};
use crate::error::ApiError;
use crate::model::Permission;
use crate::own_supervisors::{refuse_own, seating_refused};
use crate::projects::{AccountQuery, Row, open};
use crate::room::{hand_brief, keep_own_program};
use crate::supervisor_settings;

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
  /// The names of what the project sets apart from the supervisor's own settings in its room.
  pub apart: Vec<String>,
  /// Whether it is this project's alone.
  pub own: bool,
  /// Whether it rests here because its maker left the project.
  pub resting: bool,
}

async fn listed(app: &App, path: &str) -> Answer<Vec<Value>> {
  let found = app.agency.get(path).await.map_err(upstream)?;
  Ok(found["items"].as_array().cloned().unwrap_or_default())
}

/// Every supervisor agency holds that may be brought into any room, read on the deployment's own call, which
/// reaches every row.
async fn every_supervisor(app: &App) -> Answer<Vec<Value>> {
  listed(app, "/supervisors").await
}

/// Every supervisor agency holds, those of one room among them.
pub(crate) async fn every_bound_and_not(app: &App) -> Answer<Vec<Value>> {
  listed(app, "/supervisors?bound=all").await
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

/// The names of the supervisors standing in `room`, as the receiver answers them.
pub(crate) async fn names_in(app: &App, room: &str) -> Answer<Vec<String>> {
  let held = app.receiver.get(&format!("/rooms/{room}")).await.map_err(upstream)?;
  Ok(
    held["supervisors"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|name| name.as_str().map(str::to_owned))
      .collect(),
  )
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
  let names = names_in(&app, &room).await?;
  // A supervisor agency holds no row of stands by its name alone; agency not answering fails the read.
  let every = if names.is_empty() { vec![] } else { every_bound_and_not(&app).await? };
  let own = app.store.own_supervisors_of(&id)?;
  let set_apart = match names.is_empty() {
    true => vec![],
    false => supervisor_settings::apart(&app, &room).await.map_err(upstream)?,
  };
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
    let kept = own.iter().find(|one| one.supervisor == supervisor.name);
    let removable = kept.is_none()
      && opened.live().is_ok()
      && (manages || owns(&opened.directory, &opened.caller.account, &supervisor).await.unwrap_or(false));
    let apart = set_apart
      .iter()
      .find(|row| row["supervisor"].as_str() == Some(supervisor.name.as_str()))
      .and_then(|row| row["apart"].as_array())
      .into_iter()
      .flatten()
      .filter_map(|field| field.as_str().map(str::to_owned))
      .collect();
    items.push(Standing {
      own: kept.is_some(),
      resting: kept.is_some_and(|one| one.resting),
      supervisor,
      removable,
      apart,
    });
  }
  Ok(Json(json!({ "items": items, "more": false })))
}

/// `GET /projects/{projectId}/room/supervisor-choices`: the supervisors the caller owns, whatever their role, for
/// one who may bring one into the room.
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
      let supervisor = shown(&opened.directory, &row).await;
      // One whose owner bmo-web cannot judge now is left out.
      if owns(&opened.directory, &opened.caller.account, &supervisor).await.unwrap_or(false) {
        items.push(supervisor);
      }
    }
  }
  Ok(Json(json!({ "items": items, "more": false })))
}

/// The supervisor `POST /projects/{projectId}/room/supervisors` brings in.
#[derive(Debug, Deserialize)]
pub struct Bringing {
  pub supervisor: String,
}

/// Takes away what the room kept of a supervisor coming into it anew, so it starts from its own settings however
/// it left. The name is matched against agency's every supervisor before it stands in a path.
async fn start_afresh(app: &App, id: &str, room: &str, supervisor: &str) -> Answer<()> {
  if names_in(app, room).await?.iter().any(|standing| standing == supervisor)
    || !every_supervisor(app).await?.iter().any(|row| row["name"].as_str() == Some(supervisor))
  {
    return Ok(());
  }
  let subject = format!("{room}/{supervisor}");
  supervisor_settings::remove(app, &subject)
    .await
    .map_err(|why| ApiError::of("unreachable", why))?;
  // A removal still waiting would take what is set from here on.
  app.store.done(id, supervisor_settings::REMOVAL, &subject)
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
  start_afresh(&app, &id, &room, supervisor).await?;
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
        seating_refused(failed)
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
  refuse_own(&app, &id, &name)?;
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
  // One agency holds no row of keeps no settings.
  if row.is_some_and(|row| row["name"].as_str() == Some(name.as_str())) {
    app.store.wait(&id, supervisor_settings::REMOVAL, &format!("{room}/{name}"))?;
    crate::steps::run_project(&app, &id).await;
  }
  app.events.publish("project.changed", &id, None);
  Ok(Json(json!({ "supervisors": answered["supervisors"] })))
}

pub(crate) fn room_needed(row: &Row) -> Answer<String> {
  row.room.clone().ok_or_else(|| {
    ApiError::of("unreachable", "The project's room is still being made.").next("Try again in a moment.")
  })
}
