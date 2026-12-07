//! What waits on a project's people (`docs/api.md`, 「Notices」): the questions its queue's jobs put to a person and
//! still wait on, and the checks a supervisor left on its items whose work is done. Both are bmo-job's and read from
//! it on every call; nothing of them is kept here.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, open, queue_of};
use crate::todos::{item_of, query_text};

/// The label a supervisor leaves a check under on an item whose work is done, the check its value.
pub const OWNER_CHECK: &str = "owner-check";

/// How many checks and questions one read takes: a handful wait at a time.
const READ_MAX: &str = "500";

/// An item's or a question's number as text: bmo-job answers it as a number, and a string is read as it stands.
fn id_text(id: &Value) -> Option<String> {
  match id {
    Value::String(text) => Some(text.clone()),
    Value::Number(number) => Some(number.to_string()),
    _ => None,
  }
}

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

/// `DELETE /projects/{projectId}/notices/checks/{itemId}`: the check marked done, its label taken off the item and
/// every other label left standing.
pub async fn check_done(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let standing = item_of(&app, &id, &item).await?;
  if standing["labels"].get(OWNER_CHECK).is_none() {
    return Err(ApiError::of("not-found", format!("No check stands on TODO item {item}.")));
  }
  // One item's own change replaces its labels whole, so the check is taken off through the relabelling of items,
  // which merges: the check's key given null is taken off, and every other key stands.
  let number: i64 = item
    .parse()
    .map_err(|_| ApiError::of("not-found", format!("No check stands on TODO item {item}.")))?;
  let relabeled = app
    .job
    .send(Method::PATCH, "/items", &json!({ "ids": [number], "labels": { OWNER_CHECK: null } }))
    .await
    .map_err(upstream)?;
  if relabeled["refused"].as_array().is_some_and(|refused| !refused.is_empty()) {
    return Err(ApiError::of(
      "failed",
      format!("bmo-job kept the check on TODO item {item}: {}", relabeled["refused"][0]),
    ));
  }
  Ok(StatusCode::NO_CONTENT.into_response())
}
