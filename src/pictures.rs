//! A project's picture (`docs/api.md`, 「Projects」): the image a member who manages it keeps as its face, and the
//! routes that serve, set and drop it.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use image::ImageFormat;
use rusqlite::{OptionalExtension, params};

use crate::access::{Answer, unread};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, now_ms};
use crate::projects::{AccountQuery, Project, answer, open};
use crate::store::Store;

/// The most bytes a project's picture holds.
pub const PICTURE_MAX: usize = 5 * 1024 * 1024;

impl Store {
  /// The media type and the bytes of the project's picture, where it has one.
  pub fn picture(&self, project: &str) -> Result<Option<(String, Vec<u8>)>, ApiError> {
    self.with(|db| {
      db.query_row("SELECT kind, bytes FROM project_pictures WHERE project = ?1", [project], |row| {
        Ok((row.get(0)?, row.get(1)?))
      })
      .optional()
    })
  }

  /// Keeps `picture`, a media type and its bytes, as the project's, or takes away the one it has where none is
  /// given; either marks the project changed now.
  pub fn set_picture(&self, project: &str, picture: Option<(&str, &[u8])>) -> Result<(), ApiError> {
    let now = now_ms();
    self.with(|db| {
      let tx = db.unchecked_transaction()?;
      match picture {
        Some((kind, bytes)) => tx.execute(
          "INSERT INTO project_pictures (project, kind, bytes) VALUES (?1, ?2, ?3)
           ON CONFLICT (project) DO UPDATE SET kind = ?2, bytes = ?3",
          params![project, kind, bytes],
        )?,
        None => tx.execute("DELETE FROM project_pictures WHERE project = ?1", [project])?,
      };
      tx.execute(
        "UPDATE projects SET picture_at = ?2, changed_at = ?3 WHERE id = ?1",
        params![project, picture.map(|_| now), now],
      )?;
      tx.commit()
    })
  }
}

/// The media type of `bytes`, refused where they do not open as a picture a project takes. SVG is none of them:
/// it can carry script, and a picture is served on the console's own origin.
fn picture_kind(bytes: &[u8]) -> Answer<&'static str> {
  match image::guess_format(bytes) {
    Ok(format @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::WebP)) => {
      Ok(format.to_mime_type())
    }
    _ => Err(ApiError::of("bad-request", "A picture is a PNG, JPEG, GIF or WebP file.")),
  }
}

/// A picture's body that did not read: past the limit the route takes, or cut short.
fn unread_picture(rejected: BytesRejection) -> ApiError {
  if rejected.status() == StatusCode::PAYLOAD_TOO_LARGE {
    ApiError::of("too-large", "A picture is at most 5 MiB.")
  } else {
    ApiError::of("bad-request", rejected.body_text())
  }
}

/// `GET /projects/{projectId}/picture`: its bytes, which a browser keeps under the address that asked for them.
pub async fn picture(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Response> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let (kind, bytes) = app
    .store
    .picture(&id)?
    .ok_or_else(|| ApiError::of("not-found", format!("The project {id} has no picture.")))?;
  let headers = [
    (header::CONTENT_TYPE, kind.as_str()),
    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    (header::CACHE_CONTROL, "private, max-age=31536000, immutable"),
  ];
  Ok((headers, bytes).into_response())
}

/// `PUT /projects/{projectId}/picture`: the body is the image file's own bytes.
pub async fn set_picture(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  body: Result<Bytes, BytesRejection>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  let bytes = body.map_err(unread_picture)?;
  app.store.set_picture(&id, Some((picture_kind(&bytes)?, &bytes)))?;
  repictured(&app, &id, opened.held).await
}

/// `DELETE /projects/{projectId}/picture`.
pub async fn drop_picture(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Project>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  app.store.set_picture(&id, None)?;
  repictured(&app, &id, opened.held).await
}

/// Hands the project's new picture to its room, tells of it and answers the project as it now stands.
async fn repictured(app: &App, id: &str, held: Permission) -> Answer<Json<Project>> {
  app.store.wait(id, "room-picture", "")?;
  crate::steps::run_project(app, id).await;
  app.events.publish("project.changed", id, None);
  let row = app.store.project(id)?.ok_or_else(|| unread(id))?;
  Ok(Json(answer(app, &row, held)?))
}
