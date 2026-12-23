//! Who is in a project and with what (`docs/api.md`, 「Members and units」): the people set one by one, the units
//! joined whole, and everyone they come to, as the routes answer them and the room is kept to.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::directory::Directory;
use crate::error::ApiError;
use crate::model::{Permission, now_ms};
use crate::projects::{AccountQuery, Page, Row, open};

/// One person holding a permission on the project.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Member {
  pub account: String,
  /// The permission they hold.
  pub permission: Permission,
  /// The permission set for them alone, `none` taking them out, or null where none is set.
  pub own: Option<String>,
  /// The joined units that reach them.
  pub via: Vec<String>,
}

/// Everyone who holds a permission on `project`, by account; those taken out with `none` are left out.
pub async fn everyone(app: &App, directory: &Directory, project: &Row) -> Answer<Vec<Member>> {
  let mut via: BTreeMap<String, Vec<(String, Permission)>> = BTreeMap::new();
  for joined in app.store.joined_units(&project.id)? {
    let Some(permission) = Permission::read(&joined.permission) else { continue };
    for account in directory.reached(&joined.unit).await.map_err(upstream)? {
      via.entry(account).or_default().push((joined.unit.clone(), permission));
    }
  }
  let own: BTreeMap<String, String> = app.store.own_permissions(&project.id)?.into_iter().collect();
  let mut owners: BTreeSet<String> = project.owner_account.iter().cloned().collect();
  if let Some(unit) = &project.owner_unit
    && let Some(standing) = directory.unit(unit).await.map_err(upstream)?
  {
    let mut line = standing.path.clone();
    line.push(standing.id.clone());
    for step in line {
      if let Some(step) = directory.unit(&step).await.map_err(upstream)? {
        owners.extend(step.heads.iter().cloned());
      }
    }
  }
  let accounts: BTreeSet<String> = via.keys().chain(own.keys()).chain(owners.iter()).cloned().collect();
  let mut members = Vec::new();
  for account in accounts {
    let reached = via.remove(&account).unwrap_or_default();
    let set = own.get(&account).cloned();
    let permission = if owners.contains(&account) {
      Some(Permission::Owner)
    } else {
      match set.as_deref() {
        Some(word) => Permission::read(word),
        None => reached.iter().map(|(_, permission)| *permission).max(),
      }
    };
    if let Some(permission) = permission {
      members.push(Member {
        account,
        permission,
        own: set,
        via: reached.into_iter().map(|(unit, _)| unit).collect(),
      });
    }
  }
  Ok(members)
}

impl crate::store::Store {
  pub fn own_permissions(&self, project: &str) -> Result<Vec<(String, String)>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT account, permission FROM members WHERE project = ?1 ORDER BY account")?;
      let rows = statement.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
      rows.collect()
    })
  }
}

#[derive(Debug, Default, Deserialize)]
pub struct MembersQuery {
  pub account: Option<String>,
  pub after: Option<String>,
  pub limit: Option<usize>,
}

/// `GET /projects/{projectId}/members`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<MembersQuery>,
) -> Answer<Json<Page<Member>>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = crate::projects::limit_of(query.limit);
  let mut items: Vec<Member> = everyone(&app, &opened.directory, &opened.project)
    .await?
    .into_iter()
    .filter(|member| query.after.as_deref().is_none_or(|after| member.account.as_str() > after))
    .collect();
  let more = items.len() > limit;
  items.truncate(limit);
  Ok(Json(Page { items, more }))
}

#[derive(Debug, Deserialize)]
pub struct Setting {
  pub permission: String,
}

/// `PUT /projects/{projectId}/members/{account}`: a person's own permission, `none` taking them out.
pub async fn set(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, account)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Setting>,
) -> Answer<Json<Member>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  if !["read", "edit", "manage", "none"].contains(&body.permission.as_str()) {
    return Err(ApiError::of("bad-request", "The permission is read, edit, manage or none."));
  }
  if opened.project.owner_account.as_deref() == Some(account.as_str()) {
    return Err(
      ApiError::of("owner", "The owner of a person's project holds owner.")
        .next("Hand the project to another member first."),
    );
  }
  let person = opened.directory.person(&account).await.map_err(upstream)?;
  if person.is_none_or(|person| person.company != opened.project.company) {
    return Err(ApiError::of(
      "other-company",
      format!("The account {account} stands outside the project's company."),
    ));
  }
  app.store.with(|db| {
    db.execute(
      "INSERT INTO members (project, account, permission, set_at) VALUES (?1, ?2, ?3, ?4)
       ON CONFLICT (project, account) DO UPDATE SET permission = ?3, set_at = ?4",
      params![id, account, body.permission, now_ms()],
    )
  })?;
  changed(&app, &id).await?;
  let member = everyone(&app, &opened.directory, &opened.project)
    .await?
    .into_iter()
    .find(|member| member.account == account)
    .unwrap_or(Member {
      account,
      permission: Permission::Read,
      own: Some(body.permission),
      via: Vec::new(),
    });
  Ok(Json(member))
}

/// `DELETE /projects/{projectId}/members/{account}`: what was set for the person alone, by a manager or themself.
pub async fn unset(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, account)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  if opened.caller.account != account {
    opened.needs(Permission::Manage)?;
  }
  opened.live()?;
  if opened.project.owner_account.as_deref() == Some(account.as_str()) {
    return Err(
      ApiError::of("owner", "The owner of a person's project holds owner.")
        .next("Hand the project to another member first."),
    );
  }
  app
    .store
    .with(|db| db.execute("DELETE FROM members WHERE project = ?1 AND account = ?2", [&id, &account]))?;
  changed(&app, &id).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// A joined unit as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct JoinedUnit {
  pub unit: String,
  pub name: String,
  pub permission: String,
}

/// `GET /projects/{projectId}/units`.
pub async fn units(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<JoinedUnit>>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let mut items = Vec::new();
  for joined in app.store.joined_units(&id)? {
    let name = opened.directory.unit(&joined.unit).await.map_err(upstream)?.map(|unit| unit.name);
    items.push(JoinedUnit {
      unit: joined.unit,
      name: name.unwrap_or_default(),
      permission: joined.permission,
    });
  }
  Ok(Json(Page { items, more: false }))
}

/// `PUT /projects/{projectId}/units/{unit}`: joins a unit or changes what it gives.
pub async fn join(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, unit)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Setting>,
) -> Answer<Json<JoinedUnit>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  if !["read", "edit", "manage"].contains(&body.permission.as_str()) {
    return Err(ApiError::of("bad-request", "A unit gives read, edit or manage."));
  }
  let standing = opened.directory.unit(&unit).await.map_err(upstream)?;
  let Some(standing) = standing.filter(|standing| standing.company == opened.project.company) else {
    return Err(ApiError::of(
      "other-company",
      format!("The unit {unit} stands outside the project's company."),
    ));
  };
  app.store.with(|db| {
    db.execute(
      "INSERT INTO joined_units (project, unit, permission, joined_at) VALUES (?1, ?2, ?3, ?4)
       ON CONFLICT (project, unit) DO UPDATE SET permission = ?3",
      params![id, standing.id, body.permission, now_ms()],
    )
  })?;
  changed(&app, &id).await?;
  Ok(Json(JoinedUnit {
    unit: standing.id,
    name: standing.name,
    permission: body.permission,
  }))
}

/// `DELETE /projects/{projectId}/units/{unit}`: by a manager, or a head of that unit; never the owning unit.
pub async fn leave(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, unit)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.live()?;
  if opened.held < Permission::Manage
    && !opened.directory.heads_over(&opened.caller.account, &unit).await.map_err(upstream)?
  {
    return Err(crate::access::short_of(Permission::Manage));
  }
  if opened.project.owner_unit.as_deref() == Some(unit.as_str()) {
    return Err(ApiError::of("owning-unit", "The unit that owns the project cannot be taken out of it."));
  }
  app
    .store
    .with(|db| db.execute("DELETE FROM joined_units WHERE project = ?1 AND unit = ?2", [&id, &unit]))?;
  changed(&app, &id).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// What every change of who is in the project does after its write: its record stated, the room's members carried, the routing lines
/// written anew, the members' seats copied, the change told.
async fn changed(app: &App, id: &str) -> Answer<()> {
  app.store.touch(id)?;
  app.store.wait(id, "owner-record", "")?;
  app.store.wait(id, "members", "")?;
  app.store.wait(id, "routing-spread", "")?;
  app.store.wait(id, "worker-copies", "")?;
  crate::steps::run_project(app, id).await;
  app.events.publish("project.members", id, None);
  Ok(())
}
