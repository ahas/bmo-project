//! The supervisors a project alone holds (`docs/api.md`, 「A project's own supervisors」): made in agency for the
//! project's room, read, changed and removed by the people who manage the project, rested with it and gone with it.
//! Agency keeps each one and judges what it may be given; this unit keeps which project each is of.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, now_ms};
use crate::owned::handed_on;
use crate::projects::{AccountQuery, Opened, open};
use crate::store::Store;
use crate::supervisor_settings::REFUSALS;
use crate::supervisors::{every_bound_and_not, names_in, room_needed};

/// The beat's step that seats a supervisor just made in its project's room, its subject the supervisor.
pub(crate) const BRING: &str = "own-supervisor-bring";
/// The beat's step that removes a supervisor, its memory with it, its subject the supervisor.
pub(crate) const REMOVE: &str = "own-supervisor-remove";
/// The beat's step that rests or wakes a project's own supervisors as the project and its members stand.
pub(crate) const SETTLE: &str = "own-supervisors";

/// A supervisor of one project as the store keeps it.
#[derive(Clone, Debug)]
pub struct OwnSupervisor {
  pub supervisor: String,
  /// The account that made it, which owns it in agency.
  pub account: String,
  /// Whether it was turned off in the room because its maker left the project.
  pub resting: bool,
}

impl Store {
  pub fn own_supervisors_of(&self, project: &str) -> Result<Vec<OwnSupervisor>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT supervisor, account, resting FROM own_supervisors WHERE project = ?1 ORDER BY supervisor",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(OwnSupervisor {
          supervisor: row.get(0)?,
          account: row.get(1)?,
          resting: row.get(2)?,
        })
      })?;
      rows.collect()
    })
  }

  fn holds_own_supervisor(&self, project: &str, supervisor: &str) -> Result<bool, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT 1 FROM own_supervisors WHERE project = ?1 AND supervisor = ?2",
        [project, supervisor],
        |_| Ok(()),
      )
      .optional()
      .map(|found| found.is_some())
    })
  }

  fn set_own_supervisor_resting(&self, supervisor: &str, resting: bool) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute(
          "UPDATE own_supervisors SET resting = ?2 WHERE supervisor = ?1",
          params![supervisor, resting],
        )
      })
      .map(drop)
  }

  fn drop_own_supervisor(&self, supervisor: &str) -> Result<(), ApiError> {
    self
      .with(|db| db.execute("DELETE FROM own_supervisors WHERE supervisor = ?1", [supervisor]))
      .map(drop)
  }
}

/// Refused unless a person who manages the live project asks. An agent is refused: agency would take the account it
/// acts for as the person asking.
async fn managed(app: &App, headers: &HeaderMap, query: &AccountQuery, id: &str) -> Answer<Opened> {
  let opened = open(app, headers, query.account.as_deref(), id).await?;
  opened.writes(Permission::Manage)?;
  if opened.caller.holder.is_some() {
    return Err(
      ApiError::of("forbidden", "An agent does not make or change a project's own supervisors.")
        .who_may("a person who manages the project")
        .next("Ask the person to do it on the project's screen."),
    );
  }
  Ok(opened)
}

/// `managed`, for a supervisor the project holds, else 404.
async fn held(
  app: &App,
  headers: &HeaderMap,
  query: &AccountQuery,
  id: &str,
  name: &str,
) -> Answer<Opened> {
  let opened = managed(app, headers, query, id).await?;
  if !app.store.holds_own_supervisor(id, name)? {
    return Err(ApiError::of("not-found", format!("The project holds no supervisor {name} of its own.")));
  }
  Ok(opened)
}

/// Calls agency at `path` in the name of the person who asks.
async fn asked(app: &App, opened: &Opened, method: Method, path: &str, body: &Value) -> Answer<Value> {
  let owner = [("Owner-Key", opened.caller.account.as_str())];
  app
    .agency
    .call_with_body(method, path, body, &owner)
    .await
    .map_err(|failed| handed_on(failed, REFUSALS))
}

/// Refused where `label` is the name, or a word that calls, another supervisor of the project's room: words naming
/// it would call both.
async fn name_free(app: &App, opened: &Opened, label: &str, except: Option<&str>) -> Answer<()> {
  let wanted = label.trim().to_lowercase();
  let mut others: BTreeSet<String> =
    names_in(app, &room_needed(&opened.project)?).await?.into_iter().collect();
  others.extend(app.store.own_supervisors_of(&opened.project.id)?.into_iter().map(|own| own.supervisor));
  if let Some(except) = except {
    others.remove(except);
  }
  if wanted.is_empty() || others.is_empty() {
    return Ok(());
  }
  let taken = every_bound_and_not(app).await?.iter().any(|row| {
    let name = row["name"].as_str().unwrap_or_default();
    let aliases = row["aliases"].as_str().unwrap_or_default().split(',');
    others.contains(name)
      && [Some(name), row["label"].as_str()]
        .into_iter()
        .flatten()
        .chain(aliases)
        .any(|word| word.trim().to_lowercase() == wanted)
  });
  if taken {
    return Err(
      ApiError::of("name-taken", format!("A supervisor in the project's room is already called {label}."))
        .next("Give it another name."),
    );
  }
  Ok(())
}

/// `GET /projects/{projectId}/own-supervisors/choices`: what the caller may choose for one.
pub async fn choices(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = managed(&app, &headers, &query, &id).await?;
  Ok(Json(
    asked(&app, &opened, Method::GET, "/room-supervisors/choices", &Value::Null).await?,
  ))
}

/// `POST /projects/{projectId}/own-supervisors`: a supervisor made for the project's room, the caller its owner,
/// and seated there by the beat where the receiver does not take it at once.
pub async fn make(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(mut body): Json<Map<String, Value>>,
) -> Answer<Response> {
  let opened = managed(&app, &headers, &query, &id).await?;
  let room = room_needed(&opened.project)?;
  let room: i64 = room
    .parse()
    .map_err(|why| ApiError::failed(format!("The room id {room} is no number: {why}")))?;
  if let Some(label) = body.get("label").and_then(Value::as_str) {
    name_free(&app, &opened, label, None).await?;
  }
  // The room is the project's, whatever the body names.
  body.insert("room".into(), json!(room));
  let made = asked(&app, &opened, Method::POST, "/room-supervisors", &Value::Object(body)).await?;
  let name = made["supervisor"]["name"]
    .as_str()
    .ok_or_else(|| ApiError::of("unreachable", "Agency answered the supervisor with no name."))?;
  let kept = app.store.with(|db| {
    db.execute(
      "INSERT INTO own_supervisors (supervisor, project, account, made_at) VALUES (?1, ?2, ?3, ?4)",
      params![name, id, opened.caller.account, now_ms()],
    )
  });
  if let Err(failed) = kept {
    // One no project keeps is nobody's to remove later.
    app.store.wait(&id, REMOVE, name)?;
    crate::steps::run_project(&app, &id).await;
    return Err(failed);
  }
  app.store.wait(&id, BRING, name)?;
  crate::steps::run_project(&app, &id).await;
  app.events.publish("project.changed", &id, None);
  Ok((StatusCode::CREATED, Json(made)).into_response())
}

fn path(name: &str) -> String {
  format!("/room-supervisors/{name}")
}

/// `GET /projects/{projectId}/own-supervisors/{supervisorName}`
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = held(&app, &headers, &query, &id, &name).await?;
  Ok(Json(asked(&app, &opened, Method::GET, &path(&name), &Value::Null).await?))
}

/// `PATCH /projects/{projectId}/own-supervisors/{supervisorName}`: the body goes to agency as it is, so a field
/// named null stays apart from one not named.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Value>,
) -> Answer<Json<Value>> {
  let opened = held(&app, &headers, &query, &id, &name).await?;
  if let Some(label) = body["label"].as_str() {
    name_free(&app, &opened, label, Some(&name)).await?;
  }
  let changed = asked(&app, &opened, Method::PATCH, &path(&name), &body).await?;
  app.events.publish("project.changed", &id, None);
  Ok(Json(changed))
}

/// `DELETE /projects/{projectId}/own-supervisors/{supervisorName}`: the supervisor, its memory and its settings.
pub async fn delete(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  held(&app, &headers, &query, &id, &name).await?;
  app.store.done(&id, BRING, &name)?;
  app.store.wait(&id, REMOVE, &name)?;
  crate::steps::run_project(&app, &id).await;
  app.events.publish("project.changed", &id, None);
  Ok(StatusCode::NO_CONTENT)
}

/// Seats a supervisor just made in the project's room.
pub(crate) async fn bring(app: &App, project: &str, name: &str) -> Result<(), String> {
  let Some(row) = app.store.project(project)? else {
    return Ok(());
  };
  if !app.store.holds_own_supervisor(project, name)? {
    return Ok(());
  }
  let room = row.room.ok_or("the room is not made yet")?;
  app
    .receiver
    .send(Method::POST, &format!("/rooms/{room}/supervisors"), &json!({ "supervisor": name }))
    .await?;
  crate::room::keep_own_program(app, &room).await;
  crate::room::hand_brief(app, project).await;
  app.events.publish("project.changed", project, None);
  Ok(())
}

/// Removes a supervisor with its brain, a run of its own ended with it. The row goes only once it is gone, since a
/// project's deletion reads the rows to know what it has to remove.
pub(crate) async fn remove(app: &App, name: &str) -> Result<(), String> {
  let path = format!("/supervisors/{name}?forgetBrain=true&force=true");
  match app.receiver.call::<Value>(Method::DELETE, &path, None).await {
    Ok(_) => {}
    Err(failed) if failed.code() == Some("unknown-supervisor") => {}
    Err(failed) => return Err(failed.to_string()),
  }
  app.store.drop_own_supervisor(name)?;
  Ok(())
}

/// Brings each of the project's own supervisors to what it should be now: resting while the project is archived or
/// its maker is out of it, and turned off in the room while its maker is out. One agency holds no longer loses its
/// row.
pub(crate) async fn settle(app: &App, project: &str) -> Result<(), String> {
  let Some(row) = app.store.project(project)? else {
    return Ok(());
  };
  let supervisors = app.store.own_supervisors_of(project)?;
  if supervisors.is_empty() {
    return Ok(());
  }
  let members: BTreeSet<String> = crate::members::everyone(app, &app.directory(), &row)
    .await?
    .into_iter()
    .map(|member| member.account)
    .collect();
  let archived = row.archived_at.is_some();
  for own in supervisors {
    let name = own.supervisor.as_str();
    let away = !members.contains(&own.account);
    let standing = match app.agency.get(&path(name)).await {
      Ok(standing) => standing,
      Err(failed) if failed.code() == Some("not-found") => {
        app.store.drop_own_supervisor(name)?;
        app.events.publish("project.changed", project, None);
        continue;
      }
      Err(failed) => return Err(failed.to_string()),
    };
    let resting = archived || away;
    if standing["resting"].as_bool() != Some(resting) {
      app
        .agency
        .send(Method::PUT, &format!("{}/rest", path(name)), &json!({ "resting": resting }))
        .await?;
    }
    // An archived room wakes nobody, so what the room keeps is left until it is restored. Only what this turned off
    // is turned on again.
    if !archived && away != own.resting {
      let room = row.room.as_deref().ok_or("the room is not made yet")?;
      app
        .receiver
        .send(
          Method::PUT,
          &format!("/rooms/{room}/supervisors/{name}/answering"),
          &json!({ "on": !away }),
        )
        .await?;
      app.store.set_own_supervisor_resting(name, away)?;
      app.events.publish("project.changed", project, None);
    }
  }
  Ok(())
}

/// Refused where `name` is a supervisor the project holds as its own, which is removed and never only taken out.
pub(crate) fn refuse_own(app: &App, project: &str, name: &str) -> Answer<()> {
  if app.store.holds_own_supervisor(project, name)? {
    return Err(
      ApiError::of("own-supervisor", format!("The supervisor {name} is this project's alone."))
        .next("Delete it instead; its memory and settings go with it."),
    );
  }
  Ok(())
}

/// An upstream refusal of seating a supervisor of another room, in the receiver's sentence.
pub(crate) fn seating_refused(failed: crate::upstream::Failed) -> ApiError {
  if failed.code() == Some("room-bound") {
    handed_on(failed, &["room-bound"])
  } else {
    upstream(failed)
  }
}
