//! The items standing under no goal (`docs/api.md`, 「Items standing unsorted」): a follow-up takes the goal of the
//! item it was raised from, and the project's room is told once of each one left.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::directory::id_text;
use crate::error::ApiError;
use crate::projects::{AccountQuery, Page, Row, open};
use crate::todos::{ENDED, MOVE_MAX, NO_GOAL, every_item, filed_to, may_stand_under, placed_by_person};

/// How many of the items a notice names, the newest to it.
const NAMED_MAX: usize = 20;
/// The `kind` of the notice, which replaces one still waiting in the room.
const NOTICE: &str = "project-unsorted";

/// The items of `queued` that should stand under a goal and do not: those naming none or a deleted one, and those
/// not ended that were raised under a goal after it was done. An item dropped, merged, found to fit no goal, or placed
/// by a person is none of them.
fn unsorted<'a>(app: &App, project: &str, queued: &'a [Value]) -> Answer<Vec<&'a Value>> {
  let held: HashSet<String> = app.store.goals(project, None)?.into_iter().map(|goal| goal.id).collect();
  let done = app.store.goals_done_at(project)?;
  let mut found = Vec::new();
  for item in queued {
    let state = item["state"].as_str().unwrap_or_default();
    let label = item["labels"]["goal"].as_str();
    if matches!(state, "dropped" | "merged")
      || label == Some(NO_GOAL)
      || placed_by_person(app, project, item)?
    {
      continue;
    }
    let stands = match label.filter(|goal| held.contains(*goal)) {
      Some(goal) => done.get(goal).is_none_or(|done_at| {
        ENDED.contains(&state) || item["createdAt"].as_i64().is_none_or(|raised| raised <= *done_at)
      }),
      None => false,
    };
    if !stands {
      found.push(item);
    }
  }
  Ok(found)
}

/// The goal `item` takes from the item it was raised from: one not done that concerns its repositories.
fn inherited<'a>(app: &App, project: &str, queued: &'a [Value], item: &Value) -> Answer<Option<&'a str>> {
  let Some(raised_by) = id_text(&item["raisedBy"]) else {
    return Ok(None);
  };
  let source = queued.iter().find(|one| id_text(&one["id"]).as_deref() == Some(raised_by.as_str()));
  let Some(goal) = source.and_then(|source| source["labels"]["goal"].as_str()) else {
    return Ok(None);
  };
  match may_stand_under(app, project, goal, &filed_to(item), false) {
    Ok(()) => Ok(Some(goal)),
    Err(failed) if failed.status >= 500 => Err(failed),
    Err(_) => Ok(None),
  }
}

/// Moves each of `found` that has a goal to inherit, answering those still unsorted.
async fn inherit<'a>(
  app: &App,
  project: &str,
  queued: &[Value],
  found: Vec<&'a Value>,
) -> Answer<Vec<&'a Value>> {
  let mut moving: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
  for item in &found {
    let number = id_text(&item["id"]).and_then(|id| id.parse::<i64>().ok());
    if let (Some(number), Some(goal)) = (number, inherited(app, project, queued, item)?) {
      moving.entry(goal).or_default().push(number);
    }
  }
  let mut moved = HashSet::new();
  for (goal, ids) in moving {
    for ids in ids.chunks(MOVE_MAX) {
      let body = json!({ "ids": ids, "labels": { "goal": goal, "goal-by": null } });
      let answer = app.job.send(Method::PATCH, "/items", &body).await.map_err(upstream)?;
      let changed = answer["changed"].as_array().into_iter().flatten();
      moved.extend(changed.filter_map(|item| id_text(&item["id"])));
    }
  }
  Ok(
    found
      .into_iter()
      .filter(|item| id_text(&item["id"]).is_none_or(|id| !moved.contains(&id)))
      .collect(),
  )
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
async fn tell(app: &App, project: &Row, left: &[&Value]) -> Result<(), String> {
  let left: Vec<(String, &Value)> =
    left.iter().filter_map(|item| Some((id_text(&item["id"])?, *item))).collect();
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

/// One sorting pass over the project's queue.
pub async fn pass(app: &App, project: &Row) -> Result<(), String> {
  let id = project.id.as_str();
  let queued = every_item(app, id).await?;
  let found = unsorted(app, id, &queued)?;
  let left = inherit(app, id, &queued, found).await?;
  tell(app, project, &left).await
}

/// `GET /projects/{projectId}/unsorted`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Value>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let queued = every_item(&app, &id).await.map_err(|why| ApiError::of("unreachable", why))?;
  let items = unsorted(&app, &id, &queued)?
    .into_iter()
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

impl crate::store::Store {
  /// When each goal of `project` standing `done` was last changed, which is when it was done unless edited since.
  fn goals_done_at(&self, project: &str) -> Result<HashMap<String, i64>, ApiError> {
    self.with(|db| {
      let mut statement =
        db.prepare_cached("SELECT id, changed_at FROM goals WHERE project = ?1 AND state = 'done'")?;
      let rows = statement.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
      rows.collect()
    })
  }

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
