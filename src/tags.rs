//! The project's tags: what sort of thing a Job of the project is (`docs/design.md`, 「Tags」).

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::{Answer, caller, permission};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, fresh_id, line};
use crate::projects::{AccountQuery, COLORS, Page, company_read, open};
use crate::talks::every_project;

/// A tag as the routes answer it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
  pub id: String,
  pub name: String,
  pub description: String,
  pub color: String,
  pub position: f64,
}

impl crate::store::Store {
  /// The tags of `project` in their order.
  pub fn tags(&self, project: &str) -> Result<Vec<Tag>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT id, name, description, color, position FROM tags WHERE project = ?1 ORDER BY position, id",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(Tag {
          id: row.get(0)?,
          name: row.get(1)?,
          description: row.get(2)?,
          color: row.get(3)?,
          position: row.get(4)?,
        })
      })?;
      rows.collect()
    })
  }

  /// `wanted`, each id once in the order given; one that is no tag of `project` is refused.
  pub fn chosen_tags(&self, project: &str, wanted: &[String]) -> Result<Vec<String>, ApiError> {
    let held = self.tags(project)?;
    let mut chosen = Vec::new();
    for id in wanted {
      if !held.iter().any(|tag| &tag.id == id) {
        return Err(ApiError::of("unknown-tag", format!("No tag {id} stands in the project.")));
      }
      if !chosen.contains(id) {
        chosen.push(id.clone());
      }
    }
    Ok(chosen)
  }

  /// The project's tags on agency's jobs, by job, each in the order they were put.
  pub fn job_tags(&self, project: &str) -> Result<HashMap<String, Vec<String>>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT m.job, m.tag FROM job_tags m JOIN tags t ON t.id = m.tag WHERE t.project = ?1 ORDER BY m.rowid",
      )?;
      let rows = statement.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
      let mut held: HashMap<String, Vec<String>> = HashMap::new();
      for row in rows {
        let (job, tag): (String, String) = row?;
        held.entry(job).or_default().push(tag);
      }
      Ok(held)
    })
  }

  /// Lays `tags` as the whole set on the job `job`.
  pub fn set_job_tags(&self, job: &str, tags: &[String]) -> Result<(), ApiError> {
    self.with(|db| {
      let tx = db.unchecked_transaction()?;
      tx.execute("DELETE FROM job_tags WHERE job = ?1", [job])?;
      for tag in tags {
        tx.execute("INSERT INTO job_tags (tag, job) VALUES (?1, ?2)", [tag.as_str(), job])?;
      }
      tx.commit()
    })
  }
}

fn missing(tag: &str) -> ApiError {
  ApiError::of("not-found", format!("No tag {tag} stands in the project."))
}

/// Refuses a name another tag of the project holds, whatever its case.
fn free_name(app: &App, project: &str, name: &str, own: Option<&str>) -> Result<(), ApiError> {
  let wanted = name.to_lowercase();
  let taken = app
    .store
    .tags(project)?
    .iter()
    .any(|tag| Some(tag.id.as_str()) != own && tag.name.to_lowercase() == wanted);
  if taken {
    return Err(
      ApiError::of("duplicate-tag", format!("The project already holds a tag named {name}."))
        .next("Use that tag, or choose another name."),
    );
  }
  Ok(())
}

fn checked_color(color: &str) -> Result<(), ApiError> {
  if !COLORS.contains(&color) {
    return Err(ApiError::of("bad-request", format!("A tag's color is one of {}.", COLORS.join(", "))));
  }
  Ok(())
}

/// The one tag of `project`, or 404.
fn standing_of(app: &App, project: &str, tag: &str) -> Result<Tag, ApiError> {
  app
    .store
    .tags(project)?
    .into_iter()
    .find(|held| held.id == tag)
    .ok_or_else(|| missing(tag))
}

/// A project the caller reads, with its tags.
#[derive(Serialize)]
pub struct ProjectTags {
  pub project: String,
  pub name: String,
  pub tags: Vec<Tag>,
}

/// `GET /projects/tags`: the tags of every project the caller reads, live and archived.
pub async fn every(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<ProjectTags>>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let directory = app.directory();
  let mut items = Vec::new();
  if let Some(company) = company_read(&directory, &caller).await? {
    for row in every_project(&app, company.as_deref(), None)? {
      if permission(&app, &directory, &caller, &row).await?.is_some() {
        items.push(ProjectTags {
          tags: app.store.tags(&row.id)?,
          project: row.id,
          name: row.name,
        });
      }
    }
  }
  Ok(Json(Page { items, more: false }))
}

/// `GET /projects/{projectId}/tags`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Tag>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(Page {
    items: app.store.tags(&id)?,
    more: false,
  }))
}

#[derive(Debug, Deserialize)]
pub struct NewTag {
  pub name: String,
  #[serde(default)]
  pub description: String,
  pub color: String,
}

/// `POST /projects/{projectId}/tags`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewTag>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  let name = line(&body.name, "name", 1, 40)?;
  let description = line(&body.description, "description", 0, 500)?;
  checked_color(&body.color)?;
  free_name(&app, &id, &name, None)?;
  let tag = fresh_id();
  let position = app.store.next_position("tags", &id)?;
  app.store.with(|db| {
    db.execute(
      "INSERT INTO tags (id, project, name, description, color, position) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![tag, id, name, description, body.color, position],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.tags", &id, Some(&tag));
  crate::room::hand_brief(&app, &id).await;
  Ok((StatusCode::CREATED, Json(standing_of(&app, &id, &tag)?)).into_response())
}

#[derive(Debug, Deserialize)]
pub struct TagPatch {
  pub name: Option<String>,
  pub description: Option<String>,
  pub color: Option<String>,
  pub position: Option<f64>,
}

/// `PATCH /projects/{projectId}/tags/{tagId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, tag)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<TagPatch>,
) -> Answer<Json<Tag>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  standing_of(&app, &id, &tag)?;
  let name = patch.name.as_deref().map(|name| line(name, "name", 1, 40)).transpose()?;
  let description =
    patch.description.as_deref().map(|text| line(text, "description", 0, 500)).transpose()?;
  if let Some(color) = &patch.color {
    checked_color(color)?;
  }
  if let Some(name) = &name {
    free_name(&app, &id, name, Some(&tag))?;
  }
  app.store.with(|db| {
    db.execute(
      "UPDATE tags SET name = COALESCE(?3, name), description = COALESCE(?4, description),
         color = COALESCE(?5, color), position = COALESCE(?6, position)
       WHERE project = ?1 AND id = ?2",
      params![id, tag, name, description, patch.color, patch.position],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.tags", &id, Some(&tag));
  crate::room::hand_brief(&app, &id).await;
  Ok(Json(standing_of(&app, &id, &tag)?))
}

/// `DELETE /projects/{projectId}/tags/{tagId}`: its marks go with it.
pub async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, tag)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  let gone = app
    .store
    .with(|db| db.execute("DELETE FROM tags WHERE project = ?1 AND id = ?2", [&id, &tag]))?;
  if gone == 0 {
    return Err(missing(&tag));
  }
  app.store.touch(&id)?;
  app.events.publish("project.tags", &id, Some(&tag));
  crate::room::hand_brief(&app, &id).await;
  Ok(StatusCode::NO_CONTENT)
}
