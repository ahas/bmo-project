//! What waits on a project's people (`docs/api.md`, 「Notices」): the questions its queue's jobs put to a person and
//! still wait on, and the checks a supervisor left on its items whose work is done. Both are bmo-job's and read from
//! it on every call; nothing of them is kept here.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::directory::id_text;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, open, queue_of};
use crate::upstream::query_text;

/// The label a supervisor leaves a check under on an item whose work is done, the check its value.
pub const OWNER_CHECK: &str = "owner-check";

/// How many checks and questions one read takes: a handful wait at a time.
const READ_MAX: &str = "500";

/// The checks left on the project's items, newest item first: each `itemId`, `title` and `check`.
async fn checks(app: &App, project: &str) -> Answer<Vec<Value>> {
  let path = format!(
    "/items{}",
    query_text(&[("queueName", &queue_of(project)), ("label", OWNER_CHECK), ("limit", READ_MAX)])
  );
  let page = app.job.get(&path).await.map_err(upstream)?;
  let mut found: Vec<Value> = page["items"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|item| {
      let check = item["labels"][OWNER_CHECK].as_str().map(str::trim).filter(|check| !check.is_empty())?;
      Some(json!({ "itemId": id_text(&item["id"])?, "title": item["title"], "check": check }))
    })
    .collect();
  found.reverse();
  Ok(found)
}

/// The questions put to a person and still waiting whose item stands in the project's queue, oldest first: each
/// `id`, `itemId`, `title` (its item's), `text`, `choices`, `recommendation`, `state` and `dueAt`.
async fn questions(app: &App, project: &str) -> Answer<Vec<Value>> {
  let path = format!(
    "/questions{}",
    query_text(&[("addressee", "person"), ("state", "open,paused"), ("limit", READ_MAX)])
  );
  let page = app.job.get(&path).await.map_err(upstream)?;
  let asked: Vec<(String, &Value)> = page["items"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|one| Some((id_text(&one["itemId"])?, one)))
    .collect();
  if asked.is_empty() {
    return Ok(Vec::new());
  }
  let ids: Vec<&str> = asked
    .iter()
    .map(|(item, _)| item.as_str())
    .collect::<HashSet<_>>()
    .into_iter()
    .collect();
  let ours = format!(
    "/items{}",
    query_text(&[("queueName", &queue_of(project)), ("ids", &ids.join(",")), ("limit", READ_MAX)])
  );
  let items = app.job.get(&ours).await.map_err(upstream)?;
  let titles: Vec<(String, &Value)> = items["items"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|item| Some((id_text(&item["id"])?, &item["title"])))
    .collect();
  Ok(
    asked
      .into_iter()
      .filter_map(|(item, one)| {
        let (_, title) = titles.iter().find(|(id, _)| *id == item)?;
        Some(json!({
          "id": id_text(&one["id"])?,
          "itemId": item,
          "title": title,
          "text": one["text"],
          "choices": one["choices"],
          "recommendation": one["recommendation"],
          "state": one["state"],
          "dueAt": one["dueAt"],
        }))
      })
      .collect(),
  )
}

/// `GET /projects/{projectId}/notices`: what waits on the project's people, `{questions, checks}`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let (questions, checks) = tokio::try_join!(questions(&app, &id), checks(&app, &id))?;
  Ok(Json(json!({ "questions": questions, "checks": checks })))
}

/// How many checks one call marks done.
const CHECKS_MAX: usize = 200;

#[derive(Debug, Deserialize)]
pub struct Checks {
  pub items: Vec<String>,
}

/// `POST /projects/{projectId}/notices/checks`: the checks on the items named marked done, their label taken off
/// and every other label left standing. An item named that is not in the project's queue or carries no check is
/// passed over.
pub async fn checks_done(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(named): Json<Checks>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  if named.items.is_empty() || named.items.len() > CHECKS_MAX {
    return Err(ApiError::of("bad-request", format!("A call takes 1 to {CHECKS_MAX} items.")));
  }
  let numbers: BTreeSet<i64> = named.items.iter().filter_map(|item| item.parse().ok()).collect();
  if numbers.is_empty() {
    return Ok(Json(json!({ "cleared": 0 })));
  }
  let ids = numbers.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
  let path = format!(
    "/items{}",
    query_text(&[("queueName", &queue_of(&id)), ("ids", &ids), ("limit", READ_MAX)])
  );
  let page = app.job.get(&path).await.map_err(upstream)?;
  let checked: Vec<i64> = page["items"]
    .as_array()
    .into_iter()
    .flatten()
    .filter(|item| item["labels"].get(OWNER_CHECK).is_some())
    .filter_map(|item| id_text(&item["id"])?.parse().ok())
    .collect();
  if checked.is_empty() {
    return Ok(Json(json!({ "cleared": 0 })));
  }
  // One item's own change replaces its labels whole, so the check is taken off through the relabelling of items,
  // which merges: the check's key given null is taken off, and every other key stands.
  let relabeled = app
    .job
    .send(Method::PATCH, "/items", &json!({ "ids": checked, "labels": { OWNER_CHECK: null } }))
    .await
    .map_err(upstream)?;
  let cleared = relabeled["changed"].as_array().map_or(0, Vec::len);
  Ok(Json(json!({ "cleared": cleared })))
}
