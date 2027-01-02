//! The projects themselves (`docs/api.md`, 「Projects」): their rows, the guard every project route opens with,
//! the routes that make, read, change, archive, hand over and delete them.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::{OptionalExtension, Row as SqlRow, params};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::access::{
  Answer, Caller, caller, held_by, outsiders_words, permission, short_of, unread, upstream,
};
use crate::app::App;
use crate::directory::Directory;
use crate::error::ApiError;
use crate::linked_rooms::project_room;
use crate::model::{Permission, fresh_id, line, now_ms};
use crate::store::Store;
use crate::talks;

/// The most rows one page holds.
pub const PAGE_MAX: usize = 200;
/// The rows a page holds where the call names no limit.
pub const PAGE_DEFAULT: usize = 50;
/// The colours a project's face stands in, the names of the console's eight face tones.
pub const COLORS: [&str; 8] = ["red", "orange", "amber", "emerald", "teal", "sky", "violet", "pink"];

/// The colour a new project takes, spread over `COLORS` by its fresh id.
fn color_for(id: &str) -> &'static str {
  COLORS[id.bytes().map(usize::from).sum::<usize>() % COLORS.len()]
}

/// One project as the store keeps it.
#[derive(Clone, Debug)]
pub struct Row {
  pub id: String,
  pub name: String,
  pub description: String,
  pub icon: String,
  pub owner_account: Option<String>,
  pub owner_unit: Option<String>,
  pub company: String,
  pub made_by: String,
  pub room: Option<String>,
  pub created_at: i64,
  pub changed_at: i64,
  pub archived_at: Option<i64>,
  pub picture_at: Option<i64>,
  pub color: String,
}

const COLUMNS: &str = "id, name, description, icon, owner_account, owner_unit, company, made_by, room, \
                       created_at, changed_at, archived_at, picture_at, color";

fn row_of(row: &SqlRow) -> rusqlite::Result<Row> {
  Ok(Row {
    id: row.get(0)?,
    name: row.get(1)?,
    description: row.get(2)?,
    icon: row.get(3)?,
    owner_account: row.get(4)?,
    owner_unit: row.get(5)?,
    company: row.get(6)?,
    made_by: row.get(7)?,
    room: row.get(8)?,
    created_at: row.get(9)?,
    changed_at: row.get(10)?,
    archived_at: row.get(11)?,
    picture_at: row.get(12)?,
    color: row.get(13)?,
  })
}

/// A unit joined to a project, with the permission it gives.
#[derive(Clone, Debug)]
pub struct Joined {
  pub unit: String,
  pub permission: String,
}

impl Store {
  pub fn project(&self, id: &str) -> Result<Option<Row>, ApiError> {
    self.with(|db| {
      db.query_row(&format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"), [id], row_of)
        .optional()
    })
  }

  /// The projects of `company`, every company's where none is named, live or archived as `archived` says, newest
  /// changed first, from past `after` (a changed moment and an id).
  pub fn projects_in(
    &self,
    company: Option<&str>,
    archived: bool,
    room: Option<&str>,
    after: Option<(i64, String)>,
  ) -> Result<Vec<Row>, ApiError> {
    self.with(|db| {
      let (after_at, after_id) = after.unwrap_or((i64::MAX, String::new()));
      let mut statement = db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM projects
         WHERE (?1 IS NULL OR company = ?1) AND ((archived_at IS NOT NULL) = ?2) AND (?3 IS NULL OR room = ?3)
           AND (changed_at < ?4 OR (changed_at = ?4 AND (?5 = '' OR id < ?5)))
         ORDER BY changed_at DESC, id DESC"
      ))?;
      let rows = statement.query_map(params![company, archived, room, after_at, after_id], row_of)?;
      rows.collect()
    })
  }

  /// The live projects including any of `repositories`, newest changed first.
  pub fn projects_holding(&self, repositories: &[&str]) -> Result<Vec<Row>, ApiError> {
    let repositories = json!(repositories).to_string();
    self.with(|db| {
      let mut statement = db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM projects
         WHERE archived_at IS NULL AND EXISTS (SELECT 1 FROM repositories
           WHERE project = projects.id AND repository IN (SELECT value FROM json_each(?1)))
         ORDER BY changed_at DESC, id DESC"
      ))?;
      let rows = statement.query_map([repositories], row_of)?;
      rows.collect()
    })
  }

  /// The permission set for `account` on `project` alone, `none` among them, where one is set.
  pub fn own_permission(&self, project: &str, account: &str) -> Result<Option<String>, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT permission FROM members WHERE project = ?1 AND account = ?2",
        [project, account],
        |row| row.get(0),
      )
      .optional()
    })
  }

  pub fn joined_units(&self, project: &str) -> Result<Vec<Joined>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT unit, permission FROM joined_units WHERE project = ?1 ORDER BY unit")?;
      let rows = statement.query_map([project], |row| {
        Ok(Joined {
          unit: row.get(0)?,
          permission: row.get(1)?,
        })
      })?;
      rows.collect()
    })
  }

  /// Marks the project changed now.
  pub fn touch(&self, project: &str) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute("UPDATE projects SET changed_at = ?2 WHERE id = ?1", params![project, now_ms()])
      })
      .map(drop)
  }
}

/// A project opened for one call: who calls, the project and what they hold on it, and bmo-web as the call reads it.
pub struct Opened {
  pub caller: Caller,
  pub project: Row,
  pub held: Permission,
  /// Whether the caller holds it as one of the project's, not by the administrator's reading of every project
  /// alone, which changes nothing (`docs/design.md`, 「Who owns a project」).
  pub member: bool,
  pub directory: Directory,
}

impl Opened {
  /// Refused where the caller holds less than `need`.
  pub fn needs(&self, need: Permission) -> Answer<()> {
    if self.held >= need { Ok(()) } else { Err(self.short(need)) }
  }

  fn short(&self, need: Permission) -> ApiError {
    if self.caller.held_to_speakers(&self.project) {
      outsiders_words()
    } else {
      short_of(need)
    }
  }

  /// Refused where the project is archived: every write but a restore.
  pub fn live(&self) -> Answer<()> {
    if self.project.archived_at.is_some() {
      return Err(
        ApiError::of("archived", format!("The project {} is archived.", self.project.id))
          .who_may("a member who manages the project, by restoring it")
          .next("Restore the project, then make the change."),
      );
    }
    Ok(())
  }

  /// Refused unless the caller holds `need` as one of the project's and the project is live: what every write
  /// opens with.
  pub fn writes(&self, need: Permission) -> Answer<()> {
    if !self.member {
      return Err(self.short(need));
    }
    self.needs(need)?;
    self.live()
  }
}

/// The `account` query a unit's call names the account it acts for with.
#[derive(Debug, Default, Deserialize)]
pub struct AccountQuery {
  pub account: Option<String>,
}

/// Opens `id` for the call: 404 where the caller does not read it.
pub async fn open(app: &App, headers: &HeaderMap, account: Option<&str>, id: &str) -> Answer<Opened> {
  let caller = caller(app, headers, account).await?;
  opened(app, caller, id).await
}

/// As `open`, for raising a TODO item: judged on the caller's account alone, whoever else its round's words are of.
pub async fn open_to_raise(
  app: &App,
  headers: &HeaderMap,
  account: Option<&str>,
  id: &str,
) -> Answer<Opened> {
  let mut caller = caller(app, headers, account).await?;
  caller.shared = None;
  opened(app, caller, id).await
}

async fn opened(app: &App, caller: Caller, id: &str) -> Answer<Opened> {
  let project = app.store.project(id)?.ok_or_else(|| unread(id))?;
  let directory = app.directory();
  let Some(held) = permission(app, &directory, &caller, &project).await? else {
    let own =
      caller.held_to_speakers(&project) && held_by(app, &directory, &caller, &project).await?.is_some();
    return Err(if own { outsiders_words() } else { unread(id) });
  };
  let member = if caller.administrator {
    let as_person = Caller {
      administrator: false,
      ..caller.clone()
    };
    permission(app, &directory, &as_person, &project).await?.is_some()
  } else {
    true
  };
  Ok(Opened {
    caller,
    project,
    held,
    member,
    directory,
  })
}

/// Who owns a project, as the wire carries it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Owner {
  #[serde(rename = "person")]
  Person { account: String },
  #[serde(rename = "unit")]
  Unit { unit: String },
}

/// Whether one of the four things stands up or waits.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
  Ready,
  Pending,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Standings {
  pub room: Standing,
  pub queue: Standing,
  pub members: Standing,
}

/// Which of the units that keep a project's own things are installed here.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Offers {
  pub pipelines: bool,
}

/// A project as a route answers it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Project {
  pub id: String,
  pub name: String,
  pub description: String,
  pub icon: String,
  pub owner: Owner,
  pub access: Permission,
  pub room: Option<String>,
  pub queue: String,
  pub standing: Standings,
  pub created_at: i64,
  pub changed_at: i64,
  pub archived_at: Option<i64>,
  /// When the picture was last put, none where the project has none.
  pub picture_at: Option<i64>,
  /// The colour of the project's face, one of `COLORS`.
  pub color: String,
  pub offers: Offers,
}

/// The queue in bmo-job a project's TODO items stand in.
pub fn queue_of(project: &str) -> String {
  format!("project-{project}")
}

/// The scope every TODO item of a project carries.
pub fn scope_of(project: &str) -> String {
  format!("project:{project}")
}

/// `row` as `held` reads it.
pub fn answer(app: &App, row: &Row, held: Permission) -> Answer<Project> {
  let waiting = app.store.pending_steps(&row.id)?;
  let pending = |prefix: &str| {
    if waiting.iter().any(|step| step.starts_with(prefix)) {
      Standing::Pending
    } else {
      Standing::Ready
    }
  };
  Ok(Project {
    id: row.id.clone(),
    name: row.name.clone(),
    description: row.description.clone(),
    icon: row.icon.clone(),
    owner: match (&row.owner_account, &row.owner_unit) {
      (Some(account), _) => Owner::Person {
        account: account.clone(),
      },
      (None, unit) => Owner::Unit {
        unit: unit.clone().unwrap_or_default(),
      },
    },
    access: held,
    room: row.room.clone(),
    queue: queue_of(&row.id),
    standing: Standings {
      room: if row.room.is_none() { Standing::Pending } else { pending("room") },
      queue: pending("queue"),
      members: pending("members"),
    },
    created_at: row.created_at,
    changed_at: row.changed_at,
    archived_at: row.archived_at,
    picture_at: row.picture_at,
    color: row.color.clone(),
    offers: Offers {
      pipelines: app.pipeline.named(),
    },
  })
}

/// A list's page as every list route answers it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Page<T> {
  pub items: Vec<T>,
  pub more: bool,
}

/// A page's limit as the call names it: the default where none is named, never past the most.
pub fn limit_of(limit: Option<usize>) -> usize {
  limit.unwrap_or(PAGE_DEFAULT).clamp(1, PAGE_MAX)
}

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
  pub account: Option<String>,
  pub group: Option<String>,
  pub archived: Option<bool>,
  pub room: Option<String>,
  pub after: Option<String>,
  pub limit: Option<usize>,
  pub source: Option<String>,
  pub kind: Option<String>,
  #[serde(rename = "ref")]
  pub reference: Option<String>,
}

/// The projects linking the thing the query names, none where it names no thing; a part of a name alone is refused.
fn linking(app: &App, query: &ListQuery) -> Answer<Option<HashSet<String>>> {
  match (&query.source, &query.kind, &query.reference) {
    (None, None, None) => Ok(None),
    (Some(source), Some(kind), Some(reference)) => {
      Ok(Some(app.store.projects_linking(source, kind, reference)?))
    }
    _ => Err(ApiError::of("bad-request", "A linked thing is named by source, kind and ref together.")),
  }
}

/// The group a project stands in for its reader: their own, one they are a member of, or one of their units'.
fn group_of(app: &App, caller: &Caller, row: &Row, held: Permission) -> Answer<&'static str> {
  if held == Permission::Owner {
    return Ok("own");
  }
  let own = app.store.own_permission(&row.id, &caller.account)?;
  Ok(if own.is_some_and(|own| own != "none") { "member" } else { "unit" })
}

/// `GET /projects`: the projects the caller reads, newest changed first; those linking one thing alone where it is
/// named.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<ListQuery>,
) -> Answer<Json<Page<Project>>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  if let Some(group) = &query.group
    && !["own", "member", "unit"].contains(&group.as_str())
  {
    return Err(ApiError::of("bad-request", "The group is own, member or unit."));
  }
  let linked = linking(&app, &query)?;
  let directory = app.directory();
  let Some(company) = company_read(&directory, &caller).await? else {
    return Ok(Json(Page {
      items: Vec::new(),
      more: false,
    }));
  };
  let after = query.after.as_deref().and_then(|after| {
    let (at, id) = after.split_once(':')?;
    Some((at.parse().ok()?, id.to_owned()))
  });
  let limit = limit_of(query.limit);
  let room = match query.room.as_deref() {
    Some(room) => Some(project_room(&app, room).await?),
    None => None,
  };
  let mut items = Vec::new();
  let mut more = false;
  for row in
    app
      .store
      .projects_in(company.as_deref(), query.archived.unwrap_or(false), room.as_deref(), after)?
  {
    if linked.as_ref().is_some_and(|linked| !linked.contains(&row.id)) {
      continue;
    }
    let Some(held) = permission(&app, &directory, &caller, &row).await? else {
      continue;
    };
    if let Some(group) = &query.group
      && group_of(&app, &caller, &row, held)? != group
    {
      continue;
    }
    if items.len() == limit {
      more = true;
      break;
    }
    items.push(answer(&app, &row, held)?);
  }
  Ok(Json(Page { items, more }))
}

/// The company whose projects the caller reads: `Some(None)` for the administrator, who reads every company's, and
/// `None` for a caller the directory holds no person for, who reads none.
pub(crate) async fn company_read(directory: &Directory, caller: &Caller) -> Answer<Option<Option<String>>> {
  if caller.administrator {
    return Ok(Some(None));
  }
  Ok(
    directory
      .person(&caller.account)
      .await
      .map_err(upstream)?
      .map(|person| Some(person.company)),
  )
}

/// `GET /projects/last-talked`: the live project the caller reads and has not hidden whose room was talked in last,
/// with the moment of its newest message as the receiver gives it; both null where no such room holds a message or
/// the receiver does not answer.
pub async fn last_talked(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<serde_json::Value>> {
  let nothing = || Json(serde_json::json!({ "project": null, "talkedAt": null }));
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let directory = app.directory();
  let Some(company) = company_read(&directory, &caller).await? else {
    return Ok(nothing());
  };
  let hidden = app.store.hidden_projects(&caller.account)?;
  let mut readable = Vec::new();
  for row in app.store.projects_in(company.as_deref(), false, None, None)? {
    if hidden.contains(&row.id) {
      continue;
    }
    let Some(room) = row.room.clone() else {
      continue;
    };
    if let Some(held) = permission(&app, &directory, &caller, &row).await? {
      readable.push((row, held, room));
    }
  }
  let rooms: Vec<&str> = readable.iter().map(|(_, _, room)| room.as_str()).collect();
  let Ok(talks) = talks::of_rooms(&app, &rooms, None).await else {
    return Ok(nothing());
  };
  let newest = readable
    .into_iter()
    .filter_map(|(row, held, room)| talks.get(&room).map(|talk| (row, held, talk.at)))
    .max_by_key(|(_, _, at)| *at);
  match newest {
    Some((row, held, at)) => {
      Ok(Json(serde_json::json!({ "project": answer(&app, &row, held)?, "talkedAt": at })))
    }
    None => Ok(nothing()),
  }
}

#[derive(Debug, Deserialize)]
pub struct RoomsQuery {
  pub account: Option<String>,
  pub room: Option<String>,
}

/// `GET /projects/rooms`: the room of every live project the caller reads and has not hidden whose room is made,
/// for the console's sidebar count; the unit itself counts nothing unread. With `room`, only where in the console
/// that room stands.
pub async fn rooms(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<RoomsQuery>,
) -> Answer<Json<serde_json::Value>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let directory = app.directory();
  if let Some(room) = &query.room {
    let place = room_place(&app, &directory, &caller, room).await?;
    return Ok(Json(serde_json::json!({ "place": place })));
  }
  let mut rooms = Vec::new();
  if let Some(company) = company_read(&directory, &caller).await? {
    let hidden = app.store.hidden_projects(&caller.account)?;
    for row in app.store.projects_in(company.as_deref(), false, None, None)? {
      let Some(room) = &row.room else {
        continue;
      };
      if hidden.contains(&row.id) {
        continue;
      }
      if permission(&app, &directory, &caller, &row).await?.is_some() {
        rooms.push(room.clone());
      }
    }
  }
  Ok(Json(serde_json::json!({ "unread": 0, "rooms": rooms })))
}

/// The screen of the project whose own room `room` is, live or archived, hidden or not, where the caller reads it.
/// A room only linked to a project stays a room of its own.
async fn room_place(
  app: &App,
  directory: &Directory,
  caller: &Caller,
  room: &str,
) -> Answer<Option<String>> {
  let Some(company) = company_read(directory, caller).await? else {
    return Ok(None);
  };
  for archived in [false, true] {
    for row in app.store.projects_in(company.as_deref(), archived, Some(room), None)? {
      if permission(app, directory, caller, &row).await?.is_some() {
        return Ok(Some(format!("/project/{}", row.id)));
      }
    }
  }
  Ok(None)
}

#[derive(Debug, Deserialize)]
pub struct NewProject {
  pub name: String,
  #[serde(default)]
  pub description: String,
  #[serde(default)]
  pub icon: String,
  pub unit: Option<String>,
}

fn clean_description(text: &str) -> Answer<String> {
  crate::model::lines(text, "description", 1000)
    .map_err(|refused| ApiError::of("bad-request", refused.error))
}

fn clean_icon(icon: &str) -> Answer<String> {
  let icon = icon.trim();
  if icon.chars().count() > 16 || icon.chars().any(char::is_control) {
    return Err(ApiError::of("bad-request", "The icon is at most 16 characters."));
  }
  Ok(icon.to_owned())
}

/// `POST /projects`: makes a person's project, or a unit's where the body names the unit.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewProject>,
) -> Answer<Response> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  if caller.bound_room.is_some() {
    return Err(
      ApiError::of("forbidden", "A supervisor of one room makes no project.")
        .who_may("a person, or an agent of no one room")
        .next("Ask the person to make it on the projects screen."),
    );
  }
  let name = line(&body.name, "name", 1, 120)?;
  let description = clean_description(&body.description)?;
  let icon = clean_icon(&body.icon)?;
  let directory = app.directory();
  let person = directory.person(&caller.account).await.map_err(upstream)?.ok_or_else(|| {
    ApiError::of("forbidden", "The account stands in no company.")
      .who_may("a person of a company")
      .next("Ask the administrator to place the account in a unit.")
  })?;
  let unit = match &body.unit {
    None => None,
    Some(unit) => {
      let standing = directory.unit(unit).await.map_err(upstream)?;
      let Some(standing) = standing.filter(|standing| standing.company == person.company) else {
        return Err(ApiError::of("not-found", format!("No unit {unit} stands in the caller's company.")));
      };
      if !person.reached_by.contains(&standing.id) {
        return Err(
          ApiError::of(
            "forbidden",
            format!("Only a member of the unit {} makes its project.", standing.name),
          )
          .who_may("a member of the unit")
          .next("Make it as your own project and join the unit to it, or ask one of its members."),
        );
      }
      Some(standing.id)
    }
  };
  let id = fresh_id();
  let now = now_ms();
  app.store.with(|db| {
    let tx = db.unchecked_transaction()?;
    tx.execute(
      "INSERT INTO projects (id, name, description, icon, owner_account, owner_unit, company, made_by, created_at,
         changed_at, color)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10)",
      params![
        id,
        name,
        description,
        icon,
        unit.is_none().then_some(&caller.account),
        unit,
        person.company,
        caller.account,
        now,
        color_for(&id)
      ],
    )?;
    match &unit {
      None => tx.execute(
        "INSERT INTO members (project, account, permission, set_at) VALUES (?1, ?2, 'owner', ?3)",
        params![id, caller.account, now],
      )?,
      Some(unit) => tx.execute(
        "INSERT INTO joined_units (project, unit, permission, joined_at) VALUES (?1, ?2, 'edit', ?3)",
        params![id, unit, now],
      )?,
    };
    tx.commit()
  })?;
  app.store.wait(&id, "room", "")?;
  // After the room's, so the first record names it.
  app.store.wait(&id, "owner-record", "")?;
  app.store.wait(&id, "routing-spread", "")?;
  app.store.wait(&id, "worker-copies", "")?;
  crate::steps::run_project(&app, &id).await;
  app.events.publish("project.changed", &id, None);
  let row = app.store.project(&id)?.ok_or_else(|| ApiError::failed("The project made is gone."))?;
  let held = permission(&app, &directory, &caller, &row).await?.unwrap_or(Permission::Read);
  Ok((StatusCode::CREATED, Json(answer(&app, &row, held)?)).into_response())
}

/// `GET /projects/{projectId}`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(answer(&app, &opened.project, opened.held)?))
}

#[derive(Debug, Deserialize)]
pub struct ProjectPatch {
  pub name: Option<String>,
  pub description: Option<String>,
  pub icon: Option<String>,
}

/// `PATCH /projects/{projectId}`: its name, description or icon.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<ProjectPatch>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  let name = patch.name.as_deref().map(|name| line(name, "name", 1, 120)).transpose()?;
  let description = patch.description.as_deref().map(clean_description).transpose()?;
  let icon = patch.icon.as_deref().map(clean_icon).transpose()?;
  app.store.with(|db| {
    db.execute(
      "UPDATE projects SET name = COALESCE(?2, name), description = COALESCE(?3, description),
         icon = COALESCE(?4, icon), changed_at = ?5 WHERE id = ?1",
      params![id, name, description, icon, now_ms()],
    )
  })?;
  if name.is_some() {
    app.store.wait(&id, "owner-record", "")?;
    app.store.wait(&id, "room-title", "")?;
  }
  if name.is_some() || description.is_some() {
    app.store.wait(&id, "routing-spread", "")?;
    crate::steps::run_project(&app, &id).await;
    crate::room::hand_brief(&app, &id).await;
  }
  app.events.publish("project.changed", &id, None);
  let row = app.store.project(&id)?.ok_or_else(|| unread(&id))?;
  Ok(Json(answer(&app, &row, opened.held)?))
}

/// `POST /projects/{projectId}/archive`: rests the project and what it carries.
pub async fn archive(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  set_archived(&app, &id, Some(now_ms())).await?;
  let row = app.store.project(&id)?.ok_or_else(|| unread(&id))?;
  Ok(Json(answer(&app, &row, opened.held)?))
}

/// `POST /projects/{projectId}/restore`: brings it and what it carries back.
pub async fn restore(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.needs(Permission::Manage)?;
  if opened.project.archived_at.is_some() {
    set_archived(&app, &id, None).await?;
  }
  let row = app.store.project(&id)?.ok_or_else(|| unread(&id))?;
  Ok(Json(answer(&app, &row, opened.held)?))
}

async fn set_archived(app: &App, id: &str, at: Option<i64>) -> Answer<()> {
  app.store.with(|db| {
    db.execute(
      "UPDATE projects SET archived_at = ?2, changed_at = ?3 WHERE id = ?1",
      params![id, at, now_ms()],
    )
  })?;
  let resting = at.is_some();
  // A step left by the opposite move is taken back; the beat would otherwise undo this one.
  app.store.done(id, if resting { "queue-open" } else { "queue-pause" }, "")?;
  app.store.done(id, if resting { "workers-on" } else { "workers-off" }, "")?;
  app.store.wait(id, "owner-record", "")?;
  app.store.wait(id, "room-archive", "")?;
  app.store.wait(id, if resting { "queue-pause" } else { "queue-open" }, "")?;
  app.store.wait(id, if resting { "workers-off" } else { "workers-on" }, "")?;
  app.store.wait(id, "routing-spread", "")?;
  app.store.wait(id, crate::own_supervisors::SETTLE, "")?;
  if !resting {
    app.store.wait(id, "worker-copies", "")?;
  }
  crate::steps::run_project(app, id).await;
  app.events.publish("project.changed", id, None);
  Ok(())
}

#[derive(Debug, Deserialize)]
pub struct Handover {
  pub to: String,
}

/// Makes `to` the owner of the project `from` owns, `from` keeping `former` in it or, with none, taken out of it.
/// Changes nothing where `from` no longer owns it.
pub(crate) fn change_owner(
  app: &App,
  id: &str,
  from: &str,
  to: &str,
  former: Option<Permission>,
) -> Answer<()> {
  let now = now_ms();
  app.store.with(|db| {
    let tx = db.unchecked_transaction()?;
    let owned = tx.execute(
      "UPDATE projects SET owner_account = ?3, changed_at = ?4 WHERE id = ?1 AND owner_account = ?2",
      params![id, from, to, now],
    )?;
    if owned == 0 {
      return Ok(());
    }
    tx.execute(
      "INSERT INTO members (project, account, permission, set_at) VALUES (?1, ?2, 'owner', ?3)
       ON CONFLICT (project, account) DO UPDATE SET permission = 'owner', set_at = ?3",
      params![id, to, now],
    )?;
    match former {
      Some(kept) => tx.execute(
        "UPDATE members SET permission = ?3, set_at = ?4 WHERE project = ?1 AND account = ?2",
        params![id, from, kept.word(), now],
      )?,
      None => tx.execute("DELETE FROM members WHERE project = ?1 AND account = ?2", params![id, from])?,
    };
    tx.commit()
  })
}

/// `POST /projects/{projectId}/handover`: hands a person's project to another member.
pub async fn handover(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Handover>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Owner)?;
  let Some(from) = opened.project.owner_account.clone() else {
    return Err(
      ApiError::of("bad-request", "A unit's project is not handed over; its unit owns it.")
        .next("Join another unit to it instead."),
    );
  };
  if body.to == from {
    return Ok(Json(answer(&app, &opened.project, opened.held)?));
  }
  let new_owner = Caller::unit(body.to.clone());
  let reaches = permission(&app, &opened.directory, &new_owner, &opened.project).await?;
  if reaches.is_none() {
    return Err(
      ApiError::of("not-a-member", format!("The account {} is no member of the project.", body.to))
        .next("Invite the person first, then hand the project to them."),
    );
  }
  change_owner(&app, &id, &from, &body.to, Some(Permission::Manage))?;
  app.store.wait(&id, "owner-record", "")?;
  app.store.wait(&id, "routing-spread", "")?;
  crate::steps::run_project(&app, &id).await;
  app.events.publish("project.changed", &id, None);
  let row = app.store.project(&id)?.ok_or_else(|| unread(&id))?;
  let held = if opened.caller.account == body.to { Permission::Owner } else { Permission::Manage };
  Ok(Json(answer(&app, &row, held)?))
}

/// `DELETE /projects/{projectId}`: by its owner, whatever it holds. Its items go with its row; what it
/// stood up elsewhere is ended after: its jobs stopped, its TODO items dropped, its pipelines, room and
/// workers, its own supervisors with their memory and the room's settings removed and its owner record marked
/// deleted.
pub async fn delete(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.needs(Permission::Owner)?;
  let workers = app.store.workers_of(&id)?;
  let own_supervisors = app.store.own_supervisors_of(&id)?;
  let room = opened.project.room.clone();
  app.store.with(|db| db.execute("DELETE FROM projects WHERE id = ?1", [&id]))?;
  app.store.forget_steps(&id)?;
  app.store.wait(&id, "routing-spread", "")?;
  app.store.wait(&id, "queue-clear", "")?;
  // After the queue's: bmo-pipeline keeps a pipeline a job still runs, and the step is taken again.
  app.store.wait(&id, "pipelines-remove", "")?;
  app.store.wait(&id, "owner-gone", "")?;
  // Before the room's: the receiver takes a supervisor out of the rooms it stands in as it removes it.
  for own in own_supervisors {
    app.store.wait(&id, crate::own_supervisors::REMOVE, &own.supervisor)?;
  }
  if let Some(room) = room {
    app.store.wait(&id, "room-remove", &room)?;
    app.store.wait(&id, crate::supervisor_settings::REMOVAL, &room)?;
  }
  for worker in workers {
    app.store.wait(&id, "worker-remove", &worker.agent)?;
  }
  crate::steps::run_project(&app, &id).await;
  app.events.publish("project.deleted", &id, None);
  Ok(StatusCode::NO_CONTENT)
}
