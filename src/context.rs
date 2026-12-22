//! The project's context (`docs/api.md`, 「The context」): its own words, kept with every version written.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, lines, now_ms};
use crate::projects::{AccountQuery, Page, limit_of, open};
use crate::store::Store;

/// The context as it stands.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Context {
  pub text: String,
  /// 0 where none was ever written.
  pub version: i64,
  pub written_by: Option<String>,
  pub written_at: Option<i64>,
}

impl Store {
  pub fn context_versions(
    &self,
    project: &str,
    before: Option<i64>,
    limit: usize,
  ) -> Result<Vec<Context>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT text, version, written_by, written_at FROM context_versions
         WHERE project = ?1 AND version < ?2 ORDER BY version DESC LIMIT ?3",
      )?;
      let rows =
        statement.query_map(params![project, before.unwrap_or(i64::MAX), limit as i64], |row| {
          Ok(Context {
            text: row.get(0)?,
            version: row.get(1)?,
            written_by: row.get(2)?,
            written_at: row.get(3)?,
          })
        })?;
      rows.collect()
    })
  }

  pub fn context(&self, project: &str) -> Result<Context, ApiError> {
    Ok(self.context_versions(project, None, 1)?.into_iter().next().unwrap_or(Context {
      text: String::new(),
      version: 0,
      written_by: None,
      written_at: None,
    }))
  }
}

fn conflict(what: &str, current: i64) -> ApiError {
  ApiError::of(
    "version-conflict",
    format!("The {what} was written since: it stands at version {current}."),
  )
  .next("Read it again and write from the version that stands.")
}

#[derive(Debug, Default, Deserialize)]
pub struct VersionsQuery {
  pub account: Option<String>,
  pub after: Option<i64>,
  pub limit: Option<usize>,
}

/// `GET /projects/{projectId}/context`.
pub async fn context(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Context>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(app.store.context(&id)?))
}

#[derive(Debug, Deserialize)]
pub struct ContextWrite {
  pub text: String,
  pub version: i64,
}

/// `PUT /projects/{projectId}/context`: written from the version that stands, else 409.
pub async fn write_context(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<ContextWrite>,
) -> Answer<Json<Context>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let text = lines(&body.text, "context", app.settings.project.max_context_chars)?;
  let current = app.store.context(&id)?;
  if body.version != current.version {
    return Err(conflict("context", current.version));
  }
  app.store.with(|db| {
    db.execute(
      "INSERT INTO context_versions (project, version, text, written_by, written_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![id, current.version + 1, text, opened.caller.actor(), now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.context", &id, None);
  crate::room::hand_brief(&app, &id).await;
  Ok(Json(app.store.context(&id)?))
}

/// `GET /projects/{projectId}/context/versions`: the earlier ones, newest first, past `after` (a version).
pub async fn context_versions(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<VersionsQuery>,
) -> Answer<Json<Page<Context>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let limit = limit_of(query.limit);
  let current = app.store.context(&id)?.version;
  let before = query.after.unwrap_or(current).min(current);
  let mut items = app.store.context_versions(&id, Some(before), limit + 1)?;
  let more = items.len() > limit;
  items.truncate(limit);
  Ok(Json(Page { items, more }))
}
