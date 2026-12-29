//! The items standing under no goal (`docs/api.md`, 「Items standing unsorted」), as bmo-job answers them: the
//! project's room is told once of each one.

use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde_json::{Value, json};

use crate::access::Answer;
use crate::app::App;
use crate::directory::id_text;
use crate::error::ApiError;
use crate::goals::List;
use crate::projects::{AccountQuery, Page, Row, open};
use crate::upstream::query_text;

/// How many of the items a notice names, the newest to it.
const NAMED_MAX: usize = 20;
/// The `kind` of the notice, which replaces one still waiting in the room.
const NOTICE: &str = "project-unsorted";

/// The states an item of the global queue may still be sorted in; an ended one is asked for nowhere there.
const UNENDED: &str = "draft,open,leased,held";

/// The items of `list` that stand under no goal, those of a project once its goals are all in bmo-job.
async fn unsorted(app: &App, list: List<'_>) -> Answer<Vec<Value>> {
  if let List::Project(project) = list {
    crate::goals_carry::ensure(app, project).await?;
  }
  let (name, value) = list.named();
  let value = value.as_str().map_or_else(|| value.to_string(), str::to_owned);
  let state = match list {
    List::Project(_) => "",
    List::Own(_) => UNENDED,
  };
  let path = format!("/unsorted-items{}", query_text(&[(name, &value), ("state", state)]));
  let mut page = list
    .ask(app, Method::GET, &path, &Value::Null)
    .await
    .map_err(|failed| list.unread(failed))?;
  Ok(page["items"].take().as_array().cloned().unwrap_or_default())
}

/// The notice of `total` unsorted items, naming those of `fresh`.
fn notice(project: &Row, total: usize, fresh: &[(String, &Value)]) -> String {
  let mut text = format!(
    "Project {} ({}): {total} TODO item(s) stand under no goal. New:\n",
    project.name, project.id
  );
  for (id, item) in fresh.iter().take(NAMED_MAX) {
    let _ = writeln!(text, "- #{id} {}", item["title"].as_str().unwrap_or_default());
  }
  if fresh.len() > NAMED_MAX {
    let _ = writeln!(text, "- … and {} more", fresh.len() - NAMED_MAX);
  }
  text.push_str(
    "project_todo with `unsorted` true lists them all; with `items` (up to 200 ids) and `goal` it moves them at once. \
     Choose the goal as the room's brief says; `goal` `none` is for what fits nowhere.",
  );
  text
}

/// Tells the project's room of the items of `left` it has not been told of, and forgets those told that are sorted
/// since. A notice the receiver does not take is not recorded.
async fn tell(app: &App, project: &Row, left: &[Value]) -> Result<(), String> {
  let left: Vec<(String, &Value)> =
    left.iter().filter_map(|item| Some((id_text(&item["id"])?, item))).collect();
  let ids: HashSet<&str> = left.iter().map(|(id, _)| id.as_str()).collect();
  let told = app.store.sorting_told(&project.id)?;
  for gone in told.iter().filter(|id| !ids.contains(id.as_str())) {
    app.store.forget_sorting_told(&project.id, gone)?;
  }
  let Some(room) = &project.room else {
    return Ok(());
  };
  let fresh: Vec<(String, &Value)> = left.iter().filter(|(id, _)| !told.contains(id)).cloned().collect();
  if fresh.is_empty() {
    return Ok(());
  }
  let room: i64 = room.parse().map_err(|why| format!("the room id {room} is no number: {why}"))?;
  let body = json!({
    "room": room,
    "publisher": "project",
    "kind": NOTICE,
    "sort": "project",
    "said": { "fact": notice(project, left.len(), &fresh) },
    "agentOnly": true,
    "cause": "housekeeping",
  });
  app.receiver.send(Method::POST, "/instructions", &body).await?;
  for (id, _) in &fresh {
    app.store.add_sorting_told(&project.id, id)?;
  }
  Ok(())
}

/// One sorting pass over the project's items.
pub async fn pass(app: &App, project: &Row) -> Result<(), String> {
  let left = unsorted(app, List::Project(&project.id)).await?;
  tell(app, project, &left).await
}

/// The unsorted items of `list` as a route answers them.
pub(crate) async fn page(app: &App, list: List<'_>) -> Answer<Json<Page<Value>>> {
  let items = unsorted(app, list)
    .await?
    .iter()
    .map(|item| {
      json!({
        "itemId": id_text(&item["id"]),
        "title": item["title"],
        "state": item["state"],
        "repository": item["assigneeName"],
      })
    })
    .collect();
  Ok(Json(Page { items, more: false }))
}

/// `GET /projects/{projectId}/unsorted`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Value>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  page(&app, List::Project(&id)).await
}

impl crate::store::Store {
  fn sorting_told(&self, project: &str) -> Result<HashSet<String>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached("SELECT item FROM sorting_told WHERE project = ?1")?;
      let rows = statement.query_map([project], |row| row.get(0))?;
      rows.collect()
    })
  }

  fn add_sorting_told(&self, project: &str, item: &str) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute("INSERT OR IGNORE INTO sorting_told (project, item) VALUES (?1, ?2)", [project, item])
      })
      .map(drop)
  }

  fn forget_sorting_told(&self, project: &str, item: &str) -> Result<(), ApiError> {
    self
      .with(|db| db.execute("DELETE FROM sorting_told WHERE project = ?1 AND item = ?2", [project, item]))
      .map(drop)
  }
}
