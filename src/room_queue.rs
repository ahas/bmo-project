//! Where an item filed in a turn goes (`docs/api.md`, 「The room-queue hook」): this unit registers at agency's
//! `room-queue` point and answers there the queue and scope of the project of the room it was asked in, else of the
//! project chosen or holding the item's repositories.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{
  Answer, Caller, Credential, credential, held_by, outsiders_words, permission, shared_room, short_of,
  speaking, unread,
};
use crate::app::App;
use crate::directory::Directory;
use crate::error::ApiError;
use crate::linked_rooms::project_room;
use crate::model::Permission;
use crate::projects::{Row, queue_of, scope_of};
use crate::repositories::not_in_project;
use crate::upstream::Upstream;

/// The point's path, the same on agency, where it is registered at, and here, where it is asked.
pub const PATH: &str = "/hooks/room-queue";

/// The first wait before agency is asked again to take the registration; each next one is twice the last.
pub const FIRST_WAIT: Duration = Duration::from_secs(1);

const LONGEST_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize)]
pub struct Posted {
  ask: Filing,
}

/// An item being filed, as agency asks about it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Filing {
  /// The room the item was asked in, none where no room asked for it.
  room: Option<i64>,
  /// The room of the turn that files.
  turn_room: Option<i64>,
  account: Option<i64>,
  repository: Option<String>,
  repositories: Vec<String>,
  /// Whether the filer takes a place chosen by the repositories, from a room that is no project's.
  #[serde(default)]
  by_repository: bool,
  /// The project the filer chose by its id, or `none` for no project's.
  project: Option<String>,
  /// The one room the filing supervisor is bound to.
  bound_room: Option<i64>,
  /// The messages the filing answers, whose speakers asked for the work.
  #[serde(default)]
  messages: Vec<i64>,
}

impl Filing {
  /// The repositories the item names, each once, in the order named.
  fn named(&self) -> Vec<&str> {
    let mut named: Vec<&str> = Vec::new();
    for repository in self.repository.iter().chain(&self.repositories) {
      if !named.contains(&repository.as_str()) {
        named.push(repository);
      }
    }
    named
  }
}

/// `POST /hooks/room-queue`, for agency under its key (judged before the route, `callers::admit`) or on the
/// service token: the queue and scope of the project that takes the filing, the refusal of one that does not, or
/// null where no project's queue is the item's. A failure to judge is the call's own, so agency files nothing.
pub async fn ask(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(posted): Json<Posted>,
) -> Answer<Json<Value>> {
  if credential(&app, &headers)? == Credential::Console || headers.contains_key("holder-name") {
    return Err(
      ApiError::of("forbidden", "A hook is asked by agency alone, naming no holder.")
        .who_may("agency")
        .next("File the item through agency or the project's own routes."),
    );
  }
  let filing = posted.ask;
  let own = match filing.room {
    Some(room) => {
      let standing = project_room(&app, &room.to_string()).await?;
      let project = app.store.projects_in(None, false, Some(&standing), None)?.into_iter().next();
      project.map(|project| (room, project))
    }
    None => None,
  };
  let answer = match own {
    Some((room, project)) => Some(from_its_room(&app, room, &project, &filing).await?),
    None if filing.by_repository => from_elsewhere(&app, &filing).await?,
    None => None,
  };
  Ok(Json(json!({ "answer": answer })))
}

fn place(project: &Row) -> Value {
  json!({ "queueName": queue_of(&project.id), "scope": scope_of(&project.id) })
}

/// The place of an item asked outside the project's rooms, with the sentence that tells the filer of it.
async fn placed_from_elsewhere(app: &App, project: &Row, filing: &Filing) -> Answer<Value> {
  if let Some(refused) = refused_in_turn(app, project, filing).await? {
    return Ok(refused);
  }
  let told_where_asked = unseen_by_an_asker(app, project, filing).await?;
  // The turn's room hears of the item only where it is the one asked in; a filer from before names no turn's room.
  let asked_here = filing.room.is_some() && filing.turn_room.is_none_or(|turn| filing.room == Some(turn));
  let (tell, news) = match (asked_here, told_where_asked) {
    (true, true) => (": tell this room so in one line", "Its later news comes to this room."),
    (true, false) => (
      ": tell this room so in one line",
      "Its later news comes in the project's room, not here.",
    ),
    (false, true) => ("", "Its later news comes to the room it was asked in."),
    (false, false) if project.room.is_some() => ("", "Its later news comes in the project's room."),
    (false, false) => (
      "",
      "The project's room is not made yet: its later news comes to the account's own room.",
    ),
  };
  let mut answer = place(project);
  answer["placed"] = json!(format!(
    "The item went to the TODO queue of the project \"{}\" ({}){tell}. {news}",
    project.name, project.id
  ));
  answer["toldWhereAsked"] = json!(told_where_asked);
  Ok(answer)
}

/// Whether someone who asked for the work does not see the project's room, one who cannot be named counting as
/// such. A filing that names no message is its account's own, which was judged to edit the project, and one asked
/// in no room has nowhere else to be told.
async fn unseen_by_an_asker(app: &App, project: &Row, filing: &Filing) -> Answer<bool> {
  let Some(room) = filing.room else {
    return Ok(false);
  };
  if project.room.is_none() {
    return Ok(true);
  }
  let directory = app.directory();
  for &message in &filing.messages {
    let said = speaking(app, room, None, Some(message)).await?;
    if said.unknown {
      return Ok(true);
    }
    for account in said.accounts {
      let asker = Caller::unit(account.to_string());
      if held_by(app, &directory, &asker, project).await?.is_none() {
        return Ok(true);
      }
    }
  }
  Ok(false)
}

fn declined(refused: ApiError) -> Value {
  json!({ "code": refused.code, "error": refused.error, "next": refused.next })
}

/// The answer in a project's own room or one linked to it, held to what raising a TODO item on the project's routes
/// is held to.
async fn from_its_room(app: &App, room: i64, project: &Row, filing: &Filing) -> Answer<Value> {
  if filing.project.as_ref().is_some_and(|chosen| *chosen != project.id) {
    return Ok(declined(
      ApiError::of("room-of-project", "A project's room files its own project's work alone.")
        .next("Leave `project` out, or file from a room outside the project."),
    ));
  }
  if held(app, &app.directory(), filing.account, None, project).await? < Some(Permission::Edit) {
    return Ok(declined(short_of(Permission::Edit)));
  }
  if let Some(refused) = refused_beside_outsiders(app, filing.account, room, project).await? {
    return Ok(refused);
  }
  if let Some(refused) = refused_in_turn(app, project, filing).await? {
    return Ok(refused);
  }
  Ok(match outside(app, project, filing)?.first() {
    Some(repository) => declined(not_in_project(repository)),
    None => place(project),
  })
}

/// The refusal of a filing into `project` where `room`'s program serves several rooms and someone speaking there may
/// not edit it. A filing is asked by its rooms alone, so every speaker is judged.
async fn refused_beside_outsiders(
  app: &App,
  account: Option<i64>,
  room: i64,
  project: &Row,
) -> Answer<Option<Value>> {
  let (Some(account), Some(shared)) = (account, shared_room(app, room, None, None).await?) else {
    return Ok(None);
  };
  let mut caller = Caller::unit(account.to_string());
  caller.shared = Some(shared);
  if permission(app, &app.directory(), &caller, project).await? >= Some(Permission::Edit) {
    return Ok(None);
  }
  Ok(Some(declined(
    outsiders_words().next("File it with project_todo, naming the asking member's message in `message`."),
  )))
}

/// As `refused_beside_outsiders`, for a turn that works in a room of `project` other than the one asked in, so that
/// naming another room or none does not pass the speakers of the turn by.
async fn refused_in_turn(app: &App, project: &Row, filing: &Filing) -> Answer<Option<Value>> {
  let Some(turn) = filing.turn_room.filter(|turn| filing.room != Some(*turn)) else {
    return Ok(None);
  };
  if project.room != Some(project_room(app, &turn.to_string()).await?) {
    return Ok(None);
  }
  refused_beside_outsiders(app, filing.account, turn, project).await
}

/// The answer for a filing asked in no project's room: the project chosen, else the one that holds the repositories.
async fn from_elsewhere(app: &App, filing: &Filing) -> Answer<Option<Value>> {
  match filing.project.as_deref() {
    Some("none") => Ok(None),
    Some(id) => chosen(app, id, filing).await.map(Some),
    None => by_repositories(app, filing).await,
  }
}

async fn chosen(app: &App, id: &str, filing: &Filing) -> Answer<Value> {
  let live = app.store.project(id)?.filter(|project| project.archived_at.is_none());
  let Some(project) = live else {
    return Ok(declined(unread(id)));
  };
  let held = held(app, &app.directory(), filing.account, filing.bound_room, &project).await?;
  if held.is_none() {
    return Ok(declined(unread(id)));
  }
  if held < Some(Permission::Edit) {
    return Ok(declined(short_of(Permission::Edit)));
  }
  Ok(match outside(app, &project, filing)?.first() {
    Some(repository) => declined(not_in_project(repository)),
    None => placed_from_elsewhere(app, &project, filing).await?,
  })
}

/// Only the projects the account may edit are counted or named, so no other shows through the answer.
async fn by_repositories(app: &App, filing: &Filing) -> Answer<Option<Value>> {
  let directory = app.directory();
  let mut editable = Vec::new();
  for project in app.store.projects_holding(&filing.named())? {
    let held = held(app, &directory, filing.account, filing.bound_room, &project).await?;
    if held >= Some(Permission::Edit) {
      let lacking = outside(app, &project, filing)?;
      editable.push((project, lacking));
    }
  }
  Ok(match editable.as_slice() {
    [] => None,
    [(project, lacking)] if lacking.is_empty() => Some(placed_from_elsewhere(app, project, filing).await?),
    [(project, lacking)] => Some(declined(partly_held(project, lacking))),
    several => Some(declined(ambiguous(several))),
  })
}

fn partly_held(project: &Row, lacking: &[String]) -> ApiError {
  ApiError::of(
    "not-in-project",
    format!("The project \"{}\" ({}) lacks {}.", project.name, project.id, lacking.join(", ")),
  )
  .next(
    "Add each with bmo/project_repository, then file again; or file with `project` `none` where the work is no \
     project's.",
  )
}

fn ambiguous(projects: &[(Row, Vec<String>)]) -> ApiError {
  let named: Vec<String> = projects
    .iter()
    .map(|(project, lacking)| {
      let mut named = format!("\"{}\" ({})", project.name, project.id);
      if !lacking.is_empty() {
        named = format!("{named}, which lacks {}", lacking.join(", "));
      }
      named
    })
    .collect();
  ApiError::of("project-ambiguous", format!("Several projects hold the work: {}.", named.join("; "))).next(
    "File again with one project's id in `project`, after adding what it lacks with bmo/project_repository; or \
     with `project` `none` where the work is no project's.",
  )
}

/// What the filing's account holds on `project`, a supervisor bound to one room holding that room's project alone.
async fn held(
  app: &App,
  directory: &Directory,
  account: Option<i64>,
  bound_room: Option<i64>,
  project: &Row,
) -> Answer<Option<Permission>> {
  let Some(account) = account else {
    return Ok(None);
  };
  let mut caller = Caller::unit(account.to_string());
  caller.bound_room = bound_room.map(|room| room.to_string());
  permission(app, directory, &caller, project).await
}

/// The repositories the filing names that the project does not include.
fn outside(app: &App, project: &Row, filing: &Filing) -> Answer<Vec<String>> {
  let included = app.store.repositories_of(&project.id)?;
  Ok(
    filing
      .named()
      .into_iter()
      .filter(|named| !included.iter().any(|held| held == named))
      .map(str::to_owned)
      .collect(),
  )
}

/// Registers `base`'s route at agency's point under `token`, asking again until agency takes it, so the two units
/// are deployed in either order. The registration hands agency the service token to call back under where its key
/// is refused, so nothing is registered without one.
pub async fn register(agency: &Upstream, base: &str, token: &str, first_wait: Duration) {
  if !agency.named() || token.is_empty() {
    eprintln!("bmo-project: the room-queue hook is not registered: agency or the service token is not set");
    return;
  }
  let registration = json!({ "url": format!("{base}{PATH}"), "token": token });
  let mut wait = first_wait;
  while let Err(why) = agency.send(Method::PUT, PATH, &registration).await {
    eprintln!("bmo-project: agency did not take the room-queue hook and is asked again: {why}");
    tokio::time::sleep(wait).await;
    wait = (wait * 2).min(LONGEST_WAIT);
  }
}
