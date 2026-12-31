//! The project's room in the receiver (`docs/design.md`, 「What a project carries」, 「Keeping them in step」): made
//! with the project, titled with its name, holding its members, archived with it and removed with it, a program
//! of its own apart from its supervisors' other rooms, and the project's goal guide as its brief. Every call that needs one names as
//! `by` the account that made the project, whose supervisor the room names; the room's hold and removal are this
//! unit's own and name no account.

use std::collections::BTreeSet;

use reqwest::Method;
use rusqlite::params;
use serde_json::{Value, json};

use crate::app::App;
use crate::error::ApiError;
use crate::projects::{Row, scope_of};

/// The name the receiver keeps this unit's hold on a room under.
const HOLDER: &str = "project";

/// The supervisor agency files under `account`, where one is.
pub async fn supervisor_of(app: &App, account: &str) -> Result<Option<String>, String> {
  let found = app.agency.get(&format!("/supervisors?ownerAccount={account}")).await?;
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
  app.store.project(id)?.ok_or_else(|| format!("the project {id} is gone"))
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
  let room = app
    .receiver
    .send(
      Method::POST,
      "/rooms",
      &json!({ "title": row.name, "supervisors": supervisors, "openedBy": by(&row.made_by), "listed": false }),
    )
    .await?;
  let room = crate::directory::id_text(&room["id"]).ok_or("the receiver answered no room id")?;
  app.store.with(|db| {
    db.execute("UPDATE projects SET room = ?2 WHERE id = ?1 AND room IS NULL", params![id, room])
  })?;
  app.store.add_room_member(id, &row.made_by)?;
  app.store.wait(id, "members", "")?;
  app.store.wait(id, "scope-room", "")?;
  app.store.wait(id, "owner-record", "")?;
  app.store.wait(id, "unlist-room", "")?;
  app.store.wait(id, "hold-room", "")?;
  app.store.wait(id, "routing-spread", "")?;
  keep_own_program(app, &room).await;
  hand_brief(app, id).await;
  if row.archived_at.is_some() {
    app.store.wait(id, "room-archive", "")?;
  }
  if row.picture_at.is_some() {
    app.store.wait(id, "room-picture", "")?;
  }
  Ok(())
}

/// Puts the project's picture on its room, or takes the room's away where the project has none; one the receiver
/// cannot read leaves the room without. Sent again while the picture changed during the send, so calls crossing
/// each other leave no old one.
pub async fn picture(app: &App, id: &str) -> Result<(), String> {
  let mut row = project(app, id)?;
  loop {
    let path = format!("/avatars/room/{}", room_of(&row)?);
    let worn = match app.store.picture(id)? {
      Some((kind, bytes)) => match app.receiver.put_picture(&path, &kind, &bytes).await {
        Ok(_) => true,
        Err(failed) if failed.code() == Some("not-a-picture") => {
          eprintln!(
            "bmo-project: the receiver cannot read the picture of {id}; its room is left without one"
          );
          false
        }
        Err(failed) => return Err(failed.to_string()),
      },
      None => false,
    };
    if !worn {
      app.receiver.call::<Value>(Method::DELETE, &path, None).await?;
    }
    let now = project(app, id)?;
    if now.picture_at == row.picture_at {
      return Ok(());
    }
    row = now;
  }
}

/// Tells bmo-job the project's scope belongs to its room, so what concerns its items is told there.
pub async fn bind_scope(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  let room: i64 = room.parse().map_err(|why| format!("the room id {room} is no number: {why}"))?;
  app
    .job
    .send(Method::PUT, &format!("/scopes/{}/room", scope_of(id)), &json!({ "roomId": room }))
    .await?;
  Ok(())
}

/// Titles the room with the project's name.
pub async fn title(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/title"), &json!({ "title": row.name }))
    .await?;
  Ok(())
}

/// An account as the receiver takes it: a number where it reads as one.
pub(crate) fn by(account: &str) -> Value {
  account.parse::<i64>().map(Value::from).unwrap_or(Value::from(account))
}

/// Keeps the room out of the console's room list: it is opened from the project's screen, where it stands beside the
/// project, and a removal from that list would take the project's room with it.
pub async fn unlist(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/listed"), &json!({ "listed": false }))
    .await?;
  Ok(())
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
    .await?;
  Ok(())
}

/// Archives the room or brings it back, as the project stands.
pub async fn archive(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let room = room_of(&row)?;
  app
    .receiver
    .send(
      Method::PUT,
      &format!("/rooms/{room}/archive?by={}", row.owner_account.as_ref().unwrap_or(&row.made_by)),
      &json!({ "archived": row.archived_at.is_some() }),
    )
    .await?;
  Ok(())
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
    .await?
    .into_iter()
    .map(|member| member.account)
    .collect();
  // The receiver refuses a change made by a deleted account, which the maker may be.
  let acting = match &row.owner_account {
    Some(owner) => owner,
    None => wanted.get(&row.made_by).or_else(|| wanted.first()).unwrap_or(&row.made_by),
  };
  let standing: BTreeSet<String> = app.store.room_members(id)?.into_iter().collect();
  let coming: Vec<Value> = wanted.difference(&standing).map(|account| by(account)).collect();
  if !coming.is_empty() {
    app
      .receiver
      .send(
        Method::POST,
        &format!("/rooms/{room}/accounts"),
        &json!({ "accounts": coming, "by": by(acting) }),
      )
      .await?;
    for account in wanted.difference(&standing) {
      app.store.add_room_member(id, account)?;
    }
  }
  for account in standing.difference(&wanted) {
    let taken = app
      .receiver
      .call(
        Method::DELETE,
        &format!("/rooms/{room}/accounts/{account}"),
        Some(&json!({ "by": by(acting) })),
      )
      .await;
    match taken {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {}
      Err(failed) => return Err(failed.to_string()),
    }
    app.store.with(|db| {
      db.execute("DELETE FROM room_members WHERE project = ?1 AND account = ?2", [id, account])
    })?;
  }
  for worker in app.store.workers_of(id)? {
    if !wanted.contains(&worker.account) {
      app.store.wait(id, "worker-remove", &worker.agent)?;
    }
  }
  if !app.store.own_supervisors_of(id)?.is_empty() {
    app.store.wait(id, crate::own_supervisors::SETTLE, "")?;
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
pub(crate) async fn keep_own_program(app: &App, room: &str) {
  let set = app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/own-program"), &json!({ "ownProgram": true }))
    .await;
  if let Err(failed) = set {
    eprintln!("bmo-project: the room {room} was not given a program of its own: {failed}");
  }
}

/// Sets the project's goal guide, as it stands now, as its room's brief, where the room is made.
pub async fn send_brief(app: &App, id: &str) -> Result<(), String> {
  let row = project(app, id)?;
  let Some(room) = row.room.as_deref() else {
    return Ok(());
  };
  let text = crate::brief::goal_guide(app, &row).await?;
  app
    .receiver
    .send(Method::PUT, &format!("/rooms/{room}/brief"), &json!({ "brief": text }))
    .await?;
  Ok(())
}

/// What the goal guide is built from calls this after each change. A failure is logged and fails nothing.
pub async fn hand_brief(app: &App, id: &str) {
  if let Err(why) = send_brief(app, id).await {
    eprintln!("bmo-project: the brief of {id} was not handed to its room: {why}");
  }
}
