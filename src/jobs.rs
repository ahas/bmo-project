//! The jobs working the project's TODO items (`docs/api.md`, 「Jobs」): read from agency at each answer, nothing of
//! them kept here but the tags on them.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use serde::{Deserialize, Serialize};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, Page, open};
use crate::todos::QueueItem;

/// Agency's two reads: every job at work, and its newest page, which holds the ones lately ended.
const READS: [&str; 2] = ["/jobs?running=true&limit=500", "/jobs?limit=500"];

/// A job as the routes answer it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
  pub id: String,
  pub item_id: String,
  /// Its item's.
  pub title: String,
  /// Its item's goal, none where the item names none the project holds.
  pub goal: Option<String>,
  pub state: String,
  pub role_name: Option<String>,
  pub started_at: i64,
  pub ended_at: Option<i64>,
  pub tags: Vec<String>,
}

/// What this unit reads of one of agency's jobs.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Launched {
  id: i64,
  item_id: i64,
  state: String,
  role_name: Option<String>,
  started_at: i64,
  ended_at: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct LaunchedPage {
  items: Vec<Launched>,
}

/// The jobs of the items in the project's queue, newest first.
async fn of(app: &App, project: &str) -> Answer<Vec<Job>> {
  let queued = crate::todos::queue_items(app, project).await?;
  let items: BTreeMap<&str, &QueueItem> = queued.iter().map(|item| (item.item.as_str(), item)).collect();
  let held = crate::goals::held(app, project, false).await?;
  let goals: HashSet<String> = held.into_iter().map(|goal| goal.id).collect();
  let mut tags = app.store.job_tags(project)?;
  let mut found = BTreeMap::new();
  for read in READS {
    let page = app.agency.get(read).await.map_err(upstream)?;
    let page: LaunchedPage = serde_json::from_value(page)
      .map_err(|why| ApiError::of("unreachable", format!("agency's jobs do not read: {why}")))?;
    found.extend(page.items.into_iter().map(|job| (job.id, job)));
  }
  Ok(
    found
      .into_values()
      .rev()
      .filter_map(|job| {
        let item = items.get(job.item_id.to_string().as_str())?;
        let id = job.id.to_string();
        Some(Job {
          tags: tags.remove(&id).unwrap_or_default(),
          id,
          item_id: item.item.clone(),
          title: item.title.clone(),
          goal: item.goal.clone().filter(|goal| goals.contains(goal)),
          state: job.state,
          role_name: job.role_name,
          started_at: job.started_at,
          ended_at: job.ended_at,
        })
      })
      .collect(),
  )
}

/// `GET /projects/{projectId}/jobs`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Job>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(Page {
    items: of(&app, &id).await?,
    more: false,
  }))
}

#[derive(Debug, Deserialize)]
pub struct JobTags {
  pub tags: Vec<String>,
}

/// `PUT /projects/{projectId}/jobs/{jobId}/tags`.
pub async fn set_tags(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, job)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<JobTags>,
) -> Answer<Json<Job>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let tags = app.store.chosen_tags(&id, &body.tags)?;
  let mut found = of(&app, &id)
    .await?
    .into_iter()
    .find(|held| held.id == job)
    .ok_or_else(|| ApiError::of("not-found", format!("No job {job} stands in the project.")))?;
  app.store.set_job_tags(&job, &tags)?;
  app.store.touch(&id)?;
  app.events.publish("project.tags", &id, Some(&job));
  found.tags = tags;
  Ok(Json(found))
}
