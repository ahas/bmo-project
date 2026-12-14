//! The repositories a project includes (`docs/api.md`, 「Repositories」): each one agency's store holds, named here
//! by its key alone.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, now_ms};
use crate::projects::{AccountQuery, Page, open};

/// One repository the project includes, with what the deployment's `repository` source answers of it for the
/// reader where one is named.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Included {
  pub repository: String,
  pub added_by: String,
  pub added_at: i64,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub resolved: Option<serde_json::Value>,
}

/// The name of the source a repository is resolved through, as the deployment names it.
pub const SOURCE: &str = "repository";

impl crate::store::Store {
  pub fn repositories(&self, project: &str) -> Result<Vec<Included>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT repository, added_by, added_at FROM repositories WHERE project = ?1 ORDER BY repository",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(Included {
          repository: row.get(0)?,
          added_by: row.get(1)?,
          added_at: row.get(2)?,
          resolved: None,
        })
      })?;
      rows.collect()
    })
  }

  /// The keys of the repositories the project includes.
  pub fn repositories_of(&self, project: &str) -> Result<Vec<String>, ApiError> {
    Ok(self.repositories(project)?.into_iter().map(|included| included.repository).collect())
  }
}

/// The refusal of work that names a repository the project does not include.
pub fn not_in_project(repository: &str) -> ApiError {
  ApiError::of("not-in-project", format!("The repository {repository} is not one of the project's."))
    .next("Include it in the project with bmo/project_repository, then file again.")
}

/// `GET /projects/{projectId}/repositories`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Included>>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let mut items = app.store.repositories(&id)?;
  if let Some(source) = app.sources.get(SOURCE) {
    let refs: Vec<&str> = items.iter().map(|included| included.repository.as_str()).collect();
    let answered = source
      .call_with_body(
        reqwest::Method::POST,
        "/resolve",
        &serde_json::json!({ "refs": refs }),
        &[("Owner-Key", &opened.caller.account)],
      )
      .await;
    if let Ok(answered) = answered {
      for entry in answered["items"].as_array().into_iter().flatten() {
        if let Some(found) =
          items.iter_mut().find(|included| entry["ref"].as_str() == Some(&included.repository))
        {
          found.resolved = Some(entry.clone());
        }
      }
    }
  }
  Ok(Json(Page { items, more: false }))
}

/// `PUT /projects/{projectId}/repositories/{repository}`: one agency's store holds.
pub async fn include(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, repository)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Included>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  match app.agency.get(&format!("/repositories/{repository}")).await {
    Ok(_) => {}
    Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {
      return Err(
        ApiError::of("unknown-repository", format!("Agency's store holds no repository {repository}."))
          .next("Register it with `bmo repository add`, then include it with bmo/project_repository."),
      );
    }
    Err(failed) => return Err(upstream(failed)),
  }
  app.store.with(|db| {
    db.execute(
      "INSERT OR IGNORE INTO repositories (project, repository, added_by, added_at) VALUES (?1, ?2, ?3, ?4)",
      params![id, repository, opened.caller.actor(), now_ms()],
    )
  })?;
  app.store.touch(&id)?;
  app.events.publish("project.repositories", &id, Some(&repository));
  let included = app
    .store
    .repositories(&id)?
    .into_iter()
    .find(|included| included.repository == repository);
  included.map(Json).ok_or_else(|| ApiError::failed("The repository included is gone."))
}

/// `DELETE /projects/{projectId}/repositories/{repository}`.
pub async fn leave_out(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, repository)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Manage)?;
  let gone = app.store.with(|db| {
    db.execute("DELETE FROM repositories WHERE project = ?1 AND repository = ?2", [&id, &repository])
  })?;
  if gone == 0 {
    return Err(ApiError::of("not-found", format!("The project includes no repository {repository}.")));
  }
  // A repository that leaves the project leaves every goal's choice with it (docs/design.md, 「Goals」).
  app.store.repository_leaves_goals(&id, &repository)?;
  app.store.touch(&id)?;
  app.events.publish("project.repositories", &id, Some(&repository));
  Ok(StatusCode::NO_CONTENT)
}
