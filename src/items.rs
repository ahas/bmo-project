//! The project's links and the sections they stand in (`docs/api.md`, 「Items and sections」): each item names a
//! thing another unit owns by its source, kind and ref, and carries nothing of the thing.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, fresh_id, given, line, now_ms};
use crate::projects::{AccountQuery, Opened, Page, limit_of, open};

pub(crate) fn missing_item(item: &str) -> ApiError {
  ApiError::of("not-found", format!("No item {item} stands in the project."))
}

fn missing_section(section: &str) -> ApiError {
  ApiError::of("not-found", format!("No section {section} stands in the project."))
}

/// One link.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
  pub id: String,
  pub source: String,
  pub kind: String,
  #[serde(rename = "ref")]
  pub reference: String,
  pub why: String,
  pub section: Option<String>,
  pub position: f64,
  pub added_by: String,
  pub added_at: i64,
}

/// One section.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Section {
  pub id: String,
  pub name: String,
  pub position: f64,
}

const COLUMNS: &str = "i.id, i.source, i.kind, i.ref, i.why, i.section, i.position, i.added_by, i.added_at";

fn item_of(row: &rusqlite::Row) -> rusqlite::Result<Item> {
  Ok(Item {
    id: row.get(0)?,
    source: row.get(1)?,
    kind: row.get(2)?,
    reference: row.get(3)?,
    why: row.get(4)?,
    section: row.get(5)?,
    position: row.get(6)?,
    added_by: row.get(7)?,
    added_at: row.get(8)?,
  })
}

#[derive(Debug, Default, Deserialize)]
pub struct ItemsQuery {
  pub account: Option<String>,
  pub section: Option<String>,
  pub source: Option<String>,
  pub kind: Option<String>,
  /// The id of the last item read.
  pub after: Option<String>,
  pub limit: Option<usize>,
}

impl crate::store::Store {
  /// The project's items in their sections' order, those in none last, and their own order within.
  pub fn items(&self, project: &str, query: &ItemsQuery) -> Result<Vec<Item>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(&format!(
        "SELECT {COLUMNS} FROM items i LEFT JOIN sections s ON s.id = i.section
         WHERE i.project = ?1 AND (?2 IS NULL OR i.section = ?2 OR (?2 = '' AND i.section IS NULL))
           AND (?3 IS NULL OR i.source = ?3) AND (?4 IS NULL OR i.kind = ?4)
         ORDER BY s.position IS NULL, s.position, i.position, i.id"
      ))?;
      let rows = statement.query_map(params![project, query.section, query.source, query.kind], item_of)?;
      rows.collect()
    })
  }

  /// The projects that link the thing `source`, `kind` and `reference` name.
  pub fn projects_linking(
    &self,
    source: &str,
    kind: &str,
    reference: &str,
  ) -> Result<HashSet<String>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT project FROM items WHERE source = ?1 AND kind = ?2 AND ref = ?3")?;
      let rows = statement.query_map([source, kind, reference], |row| row.get(0))?;
      rows.collect()
    })
  }

  pub fn item(&self, project: &str, item: &str) -> Result<Option<Item>, ApiError> {
    self.with(|db| {
      db.query_row(
        &format!("SELECT {COLUMNS} FROM items i WHERE i.project = ?1 AND i.id = ?2"),
        [project, item],
        item_of,
      )
      .optional()
    })
  }

  pub fn item_in(&self, project: &str, item: &str) -> Result<bool, ApiError> {
    Ok(self.item(project, item)?.is_some())
  }

  pub fn sections(&self, project: &str) -> Result<Vec<Section>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT id, name, position FROM sections WHERE project = ?1 ORDER BY position, id",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(Section {
          id: row.get(0)?,
          name: row.get(1)?,
          position: row.get(2)?,
        })
      })?;
      rows.collect()
    })
  }

  fn section_in(&self, project: &str, section: &str) -> Result<bool, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT EXISTS (SELECT 1 FROM sections WHERE project = ?1 AND id = ?2)",
        [project, section],
        |row| row.get(0),
      )
    })
  }
}

/// `GET /projects/{projectId}/items`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<ItemsQuery>,
) -> Answer<Json<Page<Item>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = limit_of(query.limit);
  let all = app.store.items(&id, &query)?;
  let start = match &query.after {
    Some(after) => all.iter().position(|item| &item.id == after).map_or(all.len(), |at| at + 1),
    None => 0,
  };
  let more = all.len() > start + limit;
  let items = all.into_iter().skip(start).take(limit).collect();
  Ok(Json(Page { items, more }))
}

/// A thing to link.
#[derive(Debug, Deserialize)]
pub struct NewItem {
  pub source: String,
  pub kind: String,
  #[serde(rename = "ref")]
  pub reference: String,
  #[serde(default)]
  pub why: String,
  pub section: Option<String>,
}

fn key(text: &str, what: &str) -> Answer<String> {
  let kept = text.trim();
  if kept.is_empty() || kept.chars().count() > 200 || kept.chars().any(char::is_control) {
    return Err(ApiError::of("bad-request", format!("The {what} is 1 to 200 characters of one line.")));
  }
  Ok(kept.to_owned())
}

/// Refuses a source that is not attached, or a kind it does not offer.
async fn offered(app: &App, source: &str, kind: &str) -> Answer<()> {
  let attached = crate::attached::list(app).await?;
  let kinds = |links: &[bmo_app_attach::LinkKind]| {
    links.iter().map(|link| link.kind.as_str()).collect::<Vec<_>>().join(", ")
  };
  let refusal = match attached.iter().find(|one| one.service == source) {
    Some(one) if one.links.iter().any(|link| link.kind == kind) => return Ok(()),
    Some(one) => {
      format!("The source {source} offers no kind {kind}; its kinds are: {}.", kinds(&one.links))
    }
    None => {
      let named: Vec<String> =
        attached.iter().map(|one| format!("{} ({})", one.service, kinds(&one.links))).collect();
      format!(
        "No service {source} is attached here to link from; those attached and their kinds are: {}.",
        named.join("; ")
      )
    }
  };
  Err(ApiError::of("bad-request", refusal))
}

/// Links `body` in the project for the caller: the item and whether it was linked now (false where it stood).
pub async fn link(app: &App, opened: &Opened, body: NewItem) -> Answer<(Item, bool)> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  let source = key(&body.source, "source")?;
  let kind = key(&body.kind, "kind")?;
  let reference = key(&body.reference, "ref")?;
  offered(app, &source, &kind).await?;
  let why = line(&body.why, "why", 0, 500)?;
  if let Some(section) = &body.section
    && !app.store.section_in(id, section)?
  {
    return Err(missing_section(section));
  }
  let standing: Option<String> = app.store.with(|db| {
    db.query_row(
      "SELECT id FROM items WHERE project = ?1 AND source = ?2 AND kind = ?3 AND ref = ?4",
      [id, &source, &kind, &reference],
      |row| row.get(0),
    )
    .optional()
  })?;
  if let Some(standing) = standing {
    let item = app
      .store
      .item(id, &standing)?
      .ok_or_else(|| ApiError::failed("The item linked is gone."))?;
    return Ok((item, false));
  }
  let item = fresh_id();
  let position = app.store.next_position("items", id)?;
  app.store.with(|db| {
    db.execute(
      "INSERT INTO items (id, project, source, kind, ref, why, section, position, added_by, added_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
      params![
        item,
        id,
        source,
        kind,
        reference,
        why,
        body.section,
        position,
        opened.caller.actor(),
        now_ms()
      ],
    )
  })?;
  app.store.touch(id)?;
  app.events.publish("project.item", id, Some(&item));
  let made = app.store.item(id, &item)?.ok_or_else(|| ApiError::failed("The item linked is gone."))?;
  Ok((made, true))
}

/// `POST /projects/{projectId}/items`: 201 for a new link, 200 with the first where the thing stood linked.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewItem>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let (item, made) = link(&app, &opened, body).await?;
  let status = if made { StatusCode::CREATED } else { StatusCode::OK };
  Ok((status, Json(item)).into_response())
}

#[derive(Debug, Default, Deserialize)]
pub struct ItemPatch {
  pub why: Option<String>,
  #[serde(default)]
  pub section: bmo_app_service::Patch<String>,
  pub position: Option<f64>,
}

/// `PATCH /projects/{projectId}/items/{itemId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<ItemPatch>,
) -> Answer<Json<Item>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  if !app.store.item_in(&id, &item)? {
    return Err(missing_item(&item));
  }
  let why = patch.why.as_deref().map(|why| line(why, "why", 0, 500)).transpose()?;
  let section = given(&patch.section);
  if let Some(Some(section)) = section
    && !app.store.section_in(&id, section)?
  {
    return Err(missing_section(section));
  }
  app.store.with(|db| {
    db.execute(
      "UPDATE items SET why = COALESCE(?3, why), section = CASE WHEN ?4 THEN ?5 ELSE section END,
         position = COALESCE(?6, position)
       WHERE project = ?1 AND id = ?2",
      params![id, item, why, section.is_some(), section.flatten(), patch.position],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.item", &id, Some(&item));
  Ok(Json(
    app
      .store
      .item(&id, &item)?
      .ok_or_else(|| ApiError::failed("The item changed is gone."))?,
  ))
}

/// Unlinks `item` for the caller.
pub async fn unlink(app: &App, opened: &Opened, item: &str) -> Answer<()> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  let gone = app
    .store
    .with(|db| db.execute("DELETE FROM items WHERE project = ?1 AND id = ?2", [id, item]))?;
  if gone == 0 {
    return Err(missing_item(item));
  }
  app.store.touch(id)?;
  app.events.publish("project.item", id, Some(item));
  Ok(())
}

/// `DELETE /projects/{projectId}/items/{itemId}`.
pub async fn delete(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  unlink(&app, &opened, &item).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// `GET /projects/{projectId}/sections`.
pub async fn sections(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Section>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(Page {
    items: app.store.sections(&id)?,
    more: false,
  }))
}

#[derive(Debug, Deserialize)]
pub struct SectionWrite {
  pub name: Option<String>,
  pub position: Option<f64>,
}

/// `POST /projects/{projectId}/sections`.
pub async fn add_section(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<SectionWrite>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let name = line(body.name.as_deref().unwrap_or_default(), "name", 1, 80)?;
  let position = match body.position {
    Some(position) => position,
    None => app.store.next_position("sections", &id)?,
  };
  let section = Section {
    id: fresh_id(),
    name,
    position,
  };
  app.store.with(|db| {
    db.execute(
      "INSERT INTO sections (id, project, name, position) VALUES (?1, ?2, ?3, ?4)",
      params![section.id, id, section.name, section.position],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.item", &id, Some(&section.id));
  Ok((StatusCode::CREATED, Json(section)).into_response())
}

/// `PATCH /projects/{projectId}/sections/{sectionId}`: renames or moves it.
pub async fn change_section(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, section)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<SectionWrite>,
) -> Answer<Json<Section>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let name = body.name.as_deref().map(|name| line(name, "name", 1, 80)).transpose()?;
  let changed = app.store.with(|db| {
    db.execute(
      "UPDATE sections SET name = COALESCE(?3, name), position = COALESCE(?4, position) WHERE project = ?1 AND id = ?2",
      params![id, section, name, body.position],
    )
  })?;
  if changed == 0 {
    return Err(missing_section(&section));
  }
  app.store.touch(&id)?;
  app.events.publish("project.item", &id, Some(&section));
  let found = app.store.sections(&id)?.into_iter().find(|found| found.id == section);
  found.map(Json).ok_or_else(|| ApiError::failed("The section changed is gone."))
}

/// `DELETE /projects/{projectId}/sections/{sectionId}`: its items stand in none after.
pub async fn delete_section(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, section)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let gone = app
    .store
    .with(|db| db.execute("DELETE FROM sections WHERE project = ?1 AND id = ?2", [&id, &section]))?;
  if gone == 0 {
    return Err(missing_section(&section));
  }
  app.store.touch(&id)?;
  app.events.publish("project.item", &id, Some(&section));
  Ok(StatusCode::NO_CONTENT)
}
