//! What each reader marks on a project for themselves, pinned or hidden (`docs/api.md`, 「Projects」).

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::{Answer, caller};
use crate::app::App;
use crate::error::ApiError;
use crate::projects::{AccountQuery, Page, open};

/// One reader's marks on one project.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mark {
  pub project: String,
  pub pinned: bool,
  pub hidden: bool,
}

impl crate::store::Store {
  /// The marks `account` holds, by project.
  pub fn reader_marks(&self, account: &str) -> Result<Vec<Mark>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT project, pinned, hidden FROM reader_marks WHERE account = ?1 ORDER BY project",
      )?;
      let rows = statement.query_map([account], |row| {
        Ok(Mark {
          project: row.get(0)?,
          pinned: row.get(1)?,
          hidden: row.get(2)?,
        })
      })?;
      rows.collect()
    })
  }

  /// The projects `account` hid from their own list.
  pub fn hidden_projects(&self, account: &str) -> Result<HashSet<String>, ApiError> {
    Ok(
      self
        .reader_marks(account)?
        .into_iter()
        .filter(|mark| mark.hidden)
        .map(|mark| mark.project)
        .collect(),
    )
  }

  /// Keeps `mark` as `account`'s; one that marks nothing is not kept.
  pub fn set_reader_mark(&self, account: &str, mark: &Mark) -> Result<(), ApiError> {
    self.with(|db| {
      if mark.pinned || mark.hidden {
        db.execute(
          "INSERT INTO reader_marks (project, account, pinned, hidden) VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT (project, account) DO UPDATE SET pinned = excluded.pinned, hidden = excluded.hidden",
          params![mark.project, account, mark.pinned, mark.hidden],
        )
      } else {
        db.execute("DELETE FROM reader_marks WHERE project = ?1 AND account = ?2", [&mark.project, account])
      }
      .map(drop)
    })
  }
}

/// `GET /projects/marks`: the caller's own marks.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Mark>>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let mut items = app.store.reader_marks(&caller.account)?;
  if let Some(room) = &caller.bound_room {
    let reached = app.store.projects_in(None, false, Some(room), None)?;
    items.retain(|mark| reached.iter().any(|project| project.id == mark.project));
  }
  Ok(Json(Page { items, more: false }))
}

#[derive(Debug, Deserialize)]
pub struct Marking {
  pub pinned: bool,
  pub hidden: bool,
}

/// `PUT /projects/{projectId}/marks`: a reader's own, so reading the project is enough, archived or not.
pub async fn set(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Marking>,
) -> Answer<Json<Mark>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let mark = Mark {
    project: id,
    pinned: body.pinned,
    hidden: body.hidden,
  };
  app.store.set_reader_mark(&opened.caller.account, &mark)?;
  Ok(Json(mark))
}
