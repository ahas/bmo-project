//! The project's TODO queue in bmo-job (`docs/api.md`, 「The TODO queue」): this unit stands in front of the queue,
//! judges the project's permissions over it and raises, reads and changes its items under its own key, else its caller token.
//! Nothing of an item is kept here but the id of one whose approval is still to be given, or whose room has been
//! told it stands unsorted.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::task::JoinSet;

use crate::access::{Answer, Caller, Via, upstream};
use crate::app::App;
use crate::asked::{ASKED_FROM, ASKED_MESSAGES};
use crate::error::ApiError;
use crate::goals::List;
use crate::model::{Permission, given};
use crate::projects::{AccountQuery, Opened, Row, open, open_to_raise, queue_of, scope_of};
use crate::repositories::not_in_project;
use crate::upstream::query_text;
use bmo_app_service::Patch;

/// The project's TODO items that carry `label`, `key=value`, as bmo-job holds them: each `itemId`, `title`, `state`.
pub async fn labelled(app: &App, project: &str, label: &str) -> Answer<Vec<Value>> {
  let path = format!(
    "/items{}",
    query_text(&[("queueName", &queue_of(project)), ("label", label), ("limit", "500")])
  );
  let page = app.job.get(&path).await.map_err(upstream)?;
  Ok(
    page["items"]
      .as_array()
      .into_iter()
      .flatten()
      .map(|item| json!({ "itemId": item["id"], "title": item["title"], "state": item["state"] }))
      .collect(),
  )
}

/// One item of the project's queue as this unit reads it for its own grouping.
#[derive(Clone, Debug)]
pub struct QueueItem {
  pub item: String,
  pub title: String,
  pub state: String,
  /// The goal its `goal` label names, whether or not the project still holds one of that id.
  pub goal: Option<String>,
}

/// How much of one queue one read takes.
const WHOLE_QUEUE: &str = "500";

/// The project's whole queue, each item with the goal its label names.
pub async fn queue_items(app: &App, project: &str) -> Answer<Vec<QueueItem>> {
  let path = format!("/items{}", query_text(&[("queueName", &queue_of(project)), ("limit", WHOLE_QUEUE)]));
  let page = app.job.get(&path).await.map_err(upstream)?;
  Ok(
    page["items"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|item| {
        let id = crate::directory::id_text(&item["id"])?;
        Some(QueueItem {
          item: id,
          title: item["title"].as_str().unwrap_or_default().to_owned(),
          state: item["state"].as_str().unwrap_or_default().to_owned(),
          goal: item["labels"]["goal"]
            .as_str()
            .filter(|goal| !goal.is_empty() && *goal != NO_GOAL)
            .map(str::to_owned),
        })
      })
      .collect(),
  )
}

/// Pauses or opens the project's queue; a queue that does not stand yet, holding no item, needs neither.
pub async fn queue(app: &App, project: &str, state: &str) -> Result<(), String> {
  match app
    .job
    .send(Method::PATCH, &format!("/queues/{}", queue_of(project)), &json!({ "state": state }))
    .await
  {
    Ok(_) => Ok(()),
    Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => Ok(()),
    Err(failed) => Err(failed.to_string()),
  }
}

/// The states an item stays in for good.
pub(crate) const ENDED: [&str; 3] = ["done", "dropped", "merged"];

/// Every item of the project's queue bmo-job holds, page after page.
pub(crate) async fn every_item(app: &App, project: &str) -> Result<Vec<Value>, String> {
  let queue = queue_of(project);
  let mut items: Vec<Value> = Vec::new();
  let mut after = String::new();
  loop {
    let query = query_text(&[("queueName", &queue), ("after", &after), ("limit", WHOLE_QUEUE)]);
    let page = app.job.get(&format!("/items{query}")).await?;
    let listed = page["items"].as_array().cloned().unwrap_or_default();
    let last = listed.last().and_then(|item| crate::directory::id_text(&item["id"]));
    items.extend(listed);
    match last {
      Some(last) if page["more"] == json!(true) => after = last,
      _ => return Ok(items),
    }
  }
}

/// Stops every job at work on one of `items`, all at once, since agency answers a stop only once the job's send has
/// ended; a job ended meanwhile needs no stop.
async fn stop_jobs(app: &App, items: &[Value]) -> Result<(), String> {
  let queued: HashSet<String> =
    items.iter().filter_map(|item| crate::directory::id_text(&item["id"])).collect();
  let page = app.agency.get("/jobs?running=true&limit=500").await?;
  let mut stops = JoinSet::new();
  for job in page["items"].as_array().into_iter().flatten() {
    let Some(id) = crate::directory::id_text(&job["id"]) else {
      continue;
    };
    if !crate::directory::id_text(&job["itemId"]).is_some_and(|item| queued.contains(&item)) {
      continue;
    }
    let agency = app.agency.clone();
    stops.spawn(async move {
      let body = json!({ "state": "stopped", "report": "The job's project was deleted." });
      agency.send(Method::PATCH, &format!("/jobs/{id}"), &body).await
    });
  }
  for stopped in stops.join_all().await {
    match stopped {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::CONFLICT) => {}
      Err(failed) => return Err(failed.to_string()),
    }
  }
  Ok(())
}

/// Ends what a deleted project's queue still has at work: the queue paused so no job starts, its jobs stopped, and
/// every item not ended dropped. One step, so a failed part is taken again before the parts after it.
pub async fn clear(app: &App, project: &str) -> Result<(), String> {
  queue(app, project, "paused").await?;
  let items = every_item(app, project).await?;
  stop_jobs(app, &items).await?;
  crate::goals::remove_all(app, project).await?;
  let unfinished = items
    .iter()
    .filter(|item| !item["state"].as_str().is_some_and(|state| ENDED.contains(&state)));
  for id in unfinished.filter_map(|item| crate::directory::id_text(&item["id"])) {
    match app
      .job
      .send(Method::PATCH, &format!("/items/{id}"), &json!({ "state": "dropped" }))
      .await
    {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::CONFLICT) => {}
      Err(failed) => return Err(failed.to_string()),
    }
  }
  Ok(())
}

/// Gives a screen-raised item its approval; one no longer a draft needs none.
pub async fn approve(app: &App, item: &str) -> Result<(), String> {
  let standing = app.job.get(&format!("/items/{item}")).await?;
  if standing["state"].as_str() != Some("draft") {
    return Ok(());
  }
  // An item still a draft after this is one bmo-job took a recommendation for, its settings marking this unit no
  // approver; it waits for its supervisor (docs/api.md, 「The TODO queue」), and asking again would only pile up
  // recommendations, so the step holds once bmo-job has answered.
  app
    .job
    .send(Method::PATCH, &format!("/items/{item}"), &json!({ "approval": {} }))
    .await?;
  Ok(())
}

/// An entry of a kind this unit no longer keeps, as the schema step that dropped its table left it.
#[derive(Debug, Deserialize)]
struct Left {
  /// The entry's kind and id, which the item raised from it carries as its `moved-from` label.
  from: String,
  title: String,
  goal: Option<String>,
  ended: bool,
  by: String,
  tags: Vec<String>,
  background: String,
}

const MOVED_FROM: &str = "moved-from";

/// Raises the entry `subject` holds into the project's queue, once: an item already carrying its label is the one.
/// The item of an entry that had ended is dropped. This unit gives it no approval.
pub async fn raise_left(app: &App, project: &str, subject: &str) -> Result<(), String> {
  let left: Left =
    serde_json::from_str(subject).map_err(|why| format!("the entry left does not read: {why}"))?;
  if app.store.project(project)?.is_none() {
    return Ok(());
  }
  let under = match &left.goal {
    Some(goal) if app.store.project(project)?.is_some() => {
      crate::goals::held(app, project, false).await?.into_iter().find(|held| &held.id == goal)
    }
    _ => None,
  };
  // bmo-job puts no item still to end under a done goal: an ended entry goes under it once dropped.
  let (done, open) = match under {
    Some(goal) if goal.state == "done" => (Some(goal.id), None),
    under => (None, under.map(|goal| goal.id)),
  };
  let _one_at_a_time = app.raising.lock().await;
  let raised = labelled(app, project, &format!("{MOVED_FROM}={}", left.from)).await?.pop();
  let (item, state) = match raised {
    Some(raised) => (raised["itemId"].clone(), raised["state"].clone()),
    None => {
      let made = post_left(app, project, &left, open.as_deref()).await?;
      (made["id"].clone(), made["state"].clone())
    }
  };
  if !left.ended {
    return Ok(());
  }
  let item = crate::directory::id_text(&item).ok_or("bmo-job answered no item id")?;
  if !state.as_str().is_some_and(|state| ENDED.contains(&state)) {
    app
      .job
      .send(Method::PATCH, &format!("/items/{item}"), &json!({ "state": "dropped" }))
      .await?;
  }
  if let Some(goal) = done {
    let number: i64 = item.parse().map_err(|why| format!("the item id {item} is no number: {why}"))?;
    let (_, refused) = relocated(app, List::Project(project), &[number], Some(&goal), false).await?;
    if let Some(refused) = refused.first() {
      return Err(format!("the item {item} was not put under its goal: {refused}"));
    }
  }
  Ok(())
}

async fn post_left(app: &App, project: &str, left: &Left, goal: Option<&str>) -> Result<Value, String> {
  let row = app.store.project(project)?.ok_or("the project is gone")?;
  // An agent's name is no account: what an agent wrote stands for the project's maker.
  let account = if left.by.bytes().all(|byte| byte.is_ascii_digit()) { &left.by } else { &row.made_by };
  let mut labels = Map::new();
  labels.insert("account".into(), json!(account));
  labels.insert(MOVED_FROM.into(), json!(left.from));
  if let Some(goal) = goal {
    labels.insert("goal".into(), json!(goal));
  }
  let held = app.store.tags(project)?;
  let tags: Vec<&str> = left
    .tags
    .iter()
    .map(String::as_str)
    .filter(|id| held.iter().any(|tag| tag.id == *id))
    .collect();
  if !tags.is_empty() {
    labels.insert("tags".into(), json!(tags.join(",")));
  }
  let title: String = left.title.chars().take(200).collect();
  let mut body = json!({
    "title": title,
    "goal": left.title,
    "background": left.background,
    "queueName": queue_of(project),
    "scope": scope_of(project),
    "labels": labels,
  });
  if let Some(requester) = crate::room::supervisor_of(app, account).await? {
    body["requesterName"] = json!(requester);
  }
  Ok(app.job.send(Method::POST, "/items", &body).await?)
}

/// The item `item` where it stands in the project's queue, else 404.
pub(crate) async fn item_of(app: &App, project: &str, item: &str) -> Answer<Value> {
  let refused = || ApiError::of("not-found", format!("No TODO item {item} stands in the project."));
  match app.job.get(&format!("/items/{item}")).await {
    Ok(found) if found["queueName"].as_str() == Some(queue_of(project).as_str()) => Ok(found),
    Ok(_) => Err(refused()),
    Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => Err(refused()),
    Err(failed) => Err(upstream(failed)),
  }
}

/// A refusal of bmo-job's goal rules under its own code and sentence, its next step naming this unit's tools.
fn goal_refusal(body: &Value) -> Option<ApiError> {
  let codes = ["unknown-goal", "not-in-goal", "goal-done", "placed-by-person"];
  let code = codes.into_iter().find(|code| body["code"] == *code)?;
  let why = ApiError::of(code, body["error"].as_str().unwrap_or("bmo-job refused the change."));
  Some(match code {
    "goal-done" => {
      why.next("Where its work starts again, set it `active` with project_goal, then send this again.")
    }
    "placed-by-person" => why
      .who_may("a person, or an agent a person asked")
      .next("Leave it there. Where a person asked you to move it, send the change with `asked` true."),
    _ => match body["next"].as_str() {
      Some(next) => why.next(next),
      None => why,
    },
  })
}

/// A refusal of bmo-job's, carried as it answered it where it is the caller's to mend.
pub(crate) fn carried(failed: crate::upstream::Failed) -> ApiError {
  match &failed {
    crate::upstream::Failed::Refused(status, body) if status.is_client_error() => goal_refusal(body)
      .unwrap_or_else(|| {
        let code = match status.as_u16() {
          403 => "forbidden",
          409 => "version-conflict",
          404 => "not-found",
          _ => "bad-request",
        };
        ApiError::of(code, body["error"].as_str().unwrap_or("bmo-job refused the change.").to_owned())
      }),
    _ => upstream(failed),
  }
}

#[derive(Debug, Default, Deserialize)]
pub struct TodosQuery {
  pub account: Option<String>,
  pub state: Option<String>,
  pub goal: Option<String>,
  pub after: Option<String>,
  pub limit: Option<usize>,
}

/// The `goal` a caller writes, or an item's label holds, for no goal of the project (`docs/api.md`, 「The TODO
/// queue」).
pub const NO_GOAL: &str = "none";

/// The label that says a person decided where the item stands, and its one value.
const PLACED_BY: &str = "goal-by";
const PERSON: &str = "person";

/// The label naming the room an item placed from elsewhere was asked in.
const ASKED_IN: &str = "asked-in";

/// The label naming the room an item's news goes to in place of its project's.
const TOLD_IN: &str = "told-in";

/// `item` as an answer of this unit hands it on: a member of the project may not know the room it was asked or is told in.
fn shown(mut item: Value) -> Value {
  if let Some(labels) = item.get_mut("labels").and_then(Value::as_object_mut) {
    labels.remove(ASKED_IN);
    labels.remove(TOLD_IN);
    labels.remove(ASKED_MESSAGES);
    labels.remove(ASKED_FROM);
  }
  item
}

/// Whether the item belongs to no goal of this project: its label names none, or one this unit no longer holds.
fn names_nothing_held(item: &Value, held: &[String]) -> bool {
  match item["labels"]["goal"].as_str() {
    None => true,
    Some(goal) => !held.iter().any(|standing| standing == goal),
  }
}

/// `GET /projects/{projectId}/todos`: the queue's items as bmo-job answers them.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<TodosQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let goalless = query.goal.as_deref() == Some(NO_GOAL);
  let label = match &query.goal {
    Some(goal) if !goalless => format!("goal={goal}"),
    _ => String::new(),
  };
  let limit = crate::projects::limit_of(query.limit).to_string();
  let path = format!(
    "/items{}",
    query_text(&[
      ("queueName", &queue_of(&id)),
      ("state", query.state.as_deref().unwrap_or_default()),
      ("label", &label),
      ("after", query.after.as_deref().unwrap_or_default()),
      ("limit", &limit),
    ])
  );
  let page = app.job.get(&path).await.map_err(upstream)?;
  // bmo-job filters the items of a goal that stands; the items naming none are picked out of its page here, which
  // leaves the page as short as the queue's own order makes it.
  let items = if goalless {
    let held: Vec<String> =
      crate::goals::held(&app, &id, false).await?.into_iter().map(|goal| goal.id).collect();
    Value::Array(
      page["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| names_nothing_held(item, &held))
        .cloned()
        .collect(),
    )
  } else {
    page["items"].clone()
  };
  let items: Vec<Value> = items.as_array().into_iter().flatten().cloned().map(shown).collect();
  Ok(Json(json!({ "items": items, "more": page["more"].as_bool().unwrap_or(false) })))
}

/// The words of what an item is to reach, as bmo-job takes them: trimmed and never blank.
fn goal_words(text: &str) -> Answer<&str> {
  Some(text.trim())
    .filter(|text| !text.is_empty())
    .ok_or_else(|| ApiError::of("bad-request", "The goalText is empty."))
}

/// An item's background: the writer's own words ahead of the project's brief, where its goal stands first.
async fn background_of(
  app: &App,
  project: &Row,
  goal: Option<&str>,
  written: Option<&str>,
) -> Answer<String> {
  let brief = crate::brief::of(app, project, goal).await?.text;
  Ok(match written.map(str::trim).filter(|written| !written.is_empty()) {
    Some(written) => format!("{written}\n\n---\n\n{brief}"),
    None => brief,
  })
}

/// A TODO item to raise.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTodo {
  pub title: String,
  pub goal_text: String,
  pub background: Option<String>,
  pub role: String,
  pub model: Option<String>,
  pub repository: Option<String>,
  #[serde(default)]
  pub repositories: Vec<String>,
  pub goal: Option<String>,
  /// The project's tags on the item.
  #[serde(default)]
  pub tags: Vec<String>,
  /// The pipeline the item's job runs; left out, the project's default.
  pub pipeline: Option<String>,
  pub priority: Option<i64>,
}

/// Raises `todo` into the project's queue for the caller (「The TODO queue」); answers the item as bmo-job holds it.
pub async fn raise(app: &App, opened: &Opened, todo: NewTodo) -> Answer<Value> {
  opened.writes(Permission::Edit)?;
  let id = opened.project.id.as_str();
  let title = crate::model::line(&todo.title, "title", 1, 200)?;
  let role = crate::model::line(&todo.role, "role", 1, 64)?;
  let goal_text = goal_words(&todo.goal_text)?;
  let held = app.store.repositories_of(id)?;
  for repository in todo.repository.iter().chain(&todo.repositories) {
    if !held.contains(repository) {
      return Err(not_in_project(repository));
    }
  }
  let tags = app.store.chosen_tags(id, &todo.tags)?;
  let by_person = opened.caller.via == Via::Console;
  let goal = todo.goal.as_deref().filter(|goal| *goal != NO_GOAL);
  if todo.goal.is_none() && !by_person {
    return Err(
      ApiError::of("goal-needed", "An agent raises a TODO item under a goal, or with a `goal` of `none`.")
        .next(crate::brief::goal_guide(app, &opened.project).await?),
    );
  }
  if let Some(pipeline) = &todo.pipeline {
    crate::owned::runnable(app, id, pipeline).await?;
  }
  let account = opened.caller.account.as_str();
  let mut labels = Map::new();
  labels.insert("account".into(), json!(account));
  labels.insert("role".into(), json!(role));
  match app.store.worker_for(id, account, &role)? {
    Some(agent) => {
      labels.insert("agent".into(), json!(agent));
    }
    None => {
      if let Some(model) = todo.model.as_deref().map(str::trim).filter(|model| !model.is_empty()) {
        labels.insert("model".into(), json!(model));
      }
    }
  }
  if !todo.repositories.is_empty() {
    labels.insert("repositories".into(), json!(todo.repositories.join(",")));
  }
  if !tags.is_empty() {
    labels.insert("tags".into(), json!(tags.join(",")));
  }
  if let Some(chosen) = &todo.goal {
    labels.insert("goal".into(), json!(chosen));
    if by_person {
      labels.insert(PLACED_BY.into(), json!(PERSON));
    }
  }
  if let Some(pipeline) = &todo.pipeline {
    labels.insert("pipeline".into(), json!(pipeline));
  }
  // A supervisor of one room orders what it files itself; any other caller's item is their supervisor's.
  let requester = match (&opened.caller.holder, &opened.caller.bound_room) {
    (Some(holder), Some(_)) => Some(holder.clone()),
    _ => crate::room::supervisor_of(app, account)
      .await
      .map_err(|why| ApiError::of("unreachable", why))?,
  };
  // The job service gives a job its orderer, and so its account, from this label.
  if let Some(requester) = &requester {
    labels.insert("ordered-by".into(), json!(requester));
  }
  crate::asked::record(app, &opened.caller.round, &mut labels).await?;
  let background = background_of(app, &opened.project, goal, todo.background.as_deref()).await?;
  let mut body = json!({
    "title": title,
    "goal": goal_text,
    "background": background,
    "queueName": queue_of(id),
    "scope": scope_of(id),
    "labels": labels,
  });
  if let Some(requester) = requester {
    body["requesterName"] = json!(requester);
  }
  if let Some(repository) = &todo.repository {
    body["assigneeName"] = json!(repository);
  }
  if let Some(priority) = todo.priority {
    body["priority"] = json!(priority);
  }
  let mut item = app.job.send(Method::POST, "/items", &body).await.map_err(carried)?;
  if by_person
    && item["state"].as_str() == Some("draft")
    && let Some(item_id) = crate::directory::id_text(&item["id"])
  {
    match approve(app, &item_id).await {
      Ok(()) => {
        if let Ok(now) = app.job.get(&format!("/items/{item_id}")).await {
          item = now;
        }
      }
      Err(_) => app.store.wait(id, "approve", &item_id)?,
    }
  }
  Ok(shown(item))
}

/// The `goal` label a move to `goal` leaves: a person takes it off, an agent says it found none.
fn moved_label(by_person: bool, goal: Option<&str>) -> Option<&str> {
  goal.filter(|goal| *goal != NO_GOAL).or((!by_person).then_some(NO_GOAL))
}

/// Moves `items` to the goal label `label` by bmo-job's rules: those moved, and those it refused. `by_person` says
/// a person decided the move.
async fn relocated(
  app: &App,
  list: List<'_>,
  items: &[i64],
  label: Option<&str>,
  by_person: bool,
) -> Answer<(Vec<Value>, Vec<Value>)> {
  let body = json!({ "ids": items, "goal": label, "byPerson": by_person });
  let mut answer = list.ask(app, Method::POST, "/goal-moves", &body).await.map_err(carried)?;
  let mut listed = |field: &str| answer[field].take().as_array().cloned().unwrap_or_default();
  Ok((listed("changed"), listed("refused")))
}

/// Why bmo-job refused one item's move, as this unit answers it.
fn move_refusal(refused: &Value) -> ApiError {
  goal_refusal(refused).unwrap_or_else(|| {
    let code = match refused["code"].as_str() {
      Some("item-frozen") => "version-conflict",
      Some("not-found") => "not-found",
      _ => "bad-request",
    };
    ApiError::of(code, refused["error"].as_str().unwrap_or("bmo-job refused the move."))
  })
}

/// `POST /projects/{projectId}/todos`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(todo): Json<NewTodo>,
) -> Answer<Response> {
  let opened = open_to_raise(&app, &headers, query.account.as_deref(), &id).await?;
  let item = raise(&app, &opened, todo).await?;
  Ok((StatusCode::CREATED, Json(item)).into_response())
}

/// A change of a TODO item.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoPatch {
  pub title: Option<String>,
  pub goal_text: Option<String>,
  pub background: Option<String>,
  pub priority: Option<i64>,
  pub position: Option<Value>,
  /// A goal's id, or null to take the item off every goal.
  #[serde(default)]
  pub goal: Patch<String>,
  /// A person asked the agent to move an item a person placed.
  #[serde(default)]
  pub asked: bool,
  /// A pipeline's name, or null to give the item back to the default.
  #[serde(default)]
  pub pipeline: Patch<String>,
  /// The whole set of the project's tags on the item.
  pub tags: Option<Vec<String>>,
  /// True holds it, false releases it.
  pub held: Option<bool>,
  pub reason: Option<String>,
}

/// `PATCH /projects/{projectId}/todos/{itemId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<TodoPatch>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let standing = item_of(&app, &id, &item).await?;
  let goal_text = patch.goal_text.as_deref().map(goal_words).transpose()?;
  let rewrites = goal_text.is_some() || patch.background.is_some();
  if rewrites && standing["state"].as_str().is_some_and(|state| ENDED.contains(&state)) {
    return Err(ApiError::of("version-conflict", "The words of an ended item are not changed."));
  }
  let mut body = Map::new();
  if let Some(title) = &patch.title {
    body.insert("title".into(), json!(crate::model::line(title, "title", 1, 200)?));
  }
  if let Some(priority) = patch.priority {
    body.insert("priority".into(), json!(priority));
  }
  if let Some(position) = &patch.position {
    body.insert("position".into(), position.clone());
  }
  let mut labels = Map::new();
  if let Some(pipeline) = given(&patch.pipeline) {
    if let Some(pipeline) = pipeline {
      crate::owned::runnable(&app, &id, pipeline).await?;
    }
    labels.insert("pipeline".into(), json!(pipeline));
  }
  if let Some(tags) = &patch.tags {
    let tags = app.store.chosen_tags(&id, tags)?;
    let joined = (!tags.is_empty()).then(|| tags.join(","));
    labels.insert("tags".into(), json!(joined));
  }
  let mut words = Map::new();
  if let Some(goal_text) = goal_text {
    words.insert("goal".into(), json!(goal_text));
  }
  if let Some(written) = &patch.background {
    let goal = match given(&patch.goal) {
      Some(goal) => goal.map(String::as_str).filter(|goal| *goal != NO_GOAL),
      // A label may name a goal since deleted, which a brief refuses.
      None => match standing["labels"]["goal"].as_str() {
        Some(goal) if crate::goals::held(&app, &id, false).await?.iter().any(|held| held.id == goal) => {
          Some(goal)
        }
        _ => None,
      },
    };
    let background = background_of(&app, &opened.project, goal, Some(written)).await?;
    words.insert("background".into(), json!(background));
  }
  // The move goes ahead of the change, which replaces the labels whole and so starts from the moved item's.
  let mut standing = standing;
  if let Some(goal) = given(&patch.goal) {
    crate::goals_carry::ensure(&app, &id).await?;
    let number: i64 =
      item.parse().map_err(|_| ApiError::of("not-found", format!("No TODO item {item}.")))?;
    let by_console = opened.caller.via == Via::Console;
    let label = moved_label(by_console, goal.map(String::as_str));
    let (moved, refused) =
      relocated(&app, List::Project(&id), &[number], label, by_console || patch.asked).await?;
    if let Some(refused) = refused.first() {
      return Err(move_refusal(refused));
    }
    if let Some(moved) = moved.into_iter().next() {
      standing = moved;
    }
  }
  if !labels.is_empty() {
    let mut merged = standing["labels"].as_object().cloned().unwrap_or_default();
    for (key, value) in labels {
      if value.is_null() {
        merged.remove(&key);
      } else {
        merged.insert(key, value);
      }
    }
    body.insert("labels".into(), Value::Object(merged));
  }
  match patch.held {
    Some(true) => {
      body.insert("state".into(), json!("held"));
      body.insert(
        "reason".into(),
        json!(patch.reason.clone().unwrap_or_else(|| "Held from the project.".into())),
      );
    }
    Some(false) if standing["state"].as_str() == Some("held") => {
      body.insert("state".into(), json!("open"));
    }
    _ => {}
  }
  let mut changed = standing;
  if !body.is_empty() {
    changed = app
      .job
      .send(Method::PATCH, &format!("/items/{item}"), &Value::Object(body))
      .await
      .map_err(carried)?;
  }
  if rewrites {
    words.insert("actorName".into(), json!(opened.caller.actor()));
    changed = app
      .job
      .send(Method::POST, &format!("/items/{item}/rewrites"), &Value::Object(words))
      .await
      .map_err(carried)?;
  }
  Ok(Json(shown(changed)))
}

/// How many items one move takes.
pub(crate) const MOVE_MAX: usize = 200;

/// A move of several TODO items to one goal.
#[derive(Debug, Deserialize)]
pub struct Moves {
  pub items: Vec<String>,
  /// A goal's id, or null to take the items off every goal.
  #[serde(default)]
  pub goal: Patch<String>,
  #[serde(default)]
  pub asked: bool,
}

/// One item a move left where it was, and why, in the shape bmo-job refuses one in.
pub(crate) fn refusal(item: &str, why: ApiError) -> Value {
  let mut refused = json!({ "itemId": item, "code": why.code, "error": why.error });
  if let Some(who) = why.who_may {
    refused["whoMay"] = json!(who);
  }
  if let Some(next) = why.next {
    refused["next"] = json!(next);
  }
  refused
}

/// The goal a move names and the distinct ids it moves.
pub(crate) fn asked_move(moves: &Moves) -> Answer<(Option<&str>, Vec<&str>)> {
  let Some(goal) = given(&moves.goal) else {
    return Err(ApiError::of("bad-request", "A move names its `goal`, or null for none."));
  };
  if moves.items.is_empty() || moves.items.len() > MOVE_MAX {
    return Err(ApiError::of("bad-request", format!("A move takes 1 to {MOVE_MAX} items.")));
  }
  let mut named = HashSet::new();
  let items = moves.items.iter().map(String::as_str).filter(|item| named.insert(*item)).collect();
  Ok((goal.map(String::as_str), items))
}

/// Has bmo-job move `moving` to `goal` for `list`, and answers the move: the items changed, and after those
/// `refused` already, each one bmo-job refused.
pub(crate) async fn moved(
  app: &App,
  list: List<'_>,
  caller: &Caller,
  moving: &[i64],
  goal: Option<&str>,
  asked: bool,
  mut refused: Vec<Value>,
) -> Answer<Json<Value>> {
  let mut changed = Vec::new();
  if !moving.is_empty() {
    let by_console = caller.via == Via::Console;
    let label = moved_label(by_console, goal);
    let (done, left) = relocated(app, list, moving, label, by_console || asked).await?;
    changed = done;
    for one in left {
      let item = crate::directory::id_text(&one["itemId"]).unwrap_or_default();
      refused.push(match goal_refusal(&one) {
        Some(why) => refusal(&item, why),
        None => {
          let mut one = one;
          one["itemId"] = json!(item);
          one
        }
      });
    }
  }
  let changed: Vec<Value> = changed.into_iter().map(shown).collect();
  Ok(Json(json!({ "changed": changed, "refused": refused })))
}

/// `PATCH /projects/{projectId}/todos`: the project's own items among them moved by bmo-job, each judged by itself.
pub async fn move_items(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(moves): Json<Moves>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let (goal, items) = asked_move(&moves)?;
  let numbers: Vec<String> = items
    .iter()
    .filter(|item| item.parse::<i64>().is_ok())
    .map(|item| (*item).to_owned())
    .collect();
  let standing = if numbers.is_empty() {
    Vec::new()
  } else {
    let path = format!(
      "/items{}",
      query_text(&[("queueName", &queue_of(&id)), ("ids", &numbers.join(",")), ("limit", WHOLE_QUEUE)])
    );
    let page = app.job.get(&path).await.map_err(upstream)?;
    page["items"].as_array().cloned().unwrap_or_default()
  };
  let (mut refused, mut moving) = (Vec::new(), Vec::new());
  for item in items {
    let found = standing
      .iter()
      .find(|one| crate::directory::id_text(&one["id"]).as_deref() == Some(item));
    let (Some(_), Ok(number)) = (found, item.parse::<i64>()) else {
      let why = ApiError::of("not-found", format!("No TODO item {item} stands in the project."));
      refused.push(refusal(item, why));
      continue;
    };
    moving.push(number);
  }
  if !moving.is_empty() {
    crate::goals_carry::ensure(&app, &id).await?;
  }
  moved(&app, List::Project(&id), &opened.caller, &moving, goal, moves.asked, refused).await
}

#[derive(Debug, Deserialize)]
pub struct Closing {
  pub reason: String,
}

/// `POST /projects/{projectId}/todos/{itemId}/close`: dropped, its reason left as a note.
pub async fn close(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(closing): Json<Closing>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  item_of(&app, &id, &item).await?;
  let reason = crate::model::line(&closing.reason, "reason", 1, 1000)?;
  let closed = app
    .job
    .send(Method::PATCH, &format!("/items/{item}"), &json!({ "state": "dropped" }))
    .await
    .map_err(carried)?;
  app
    .job
    .send(
      Method::POST,
      &format!("/items/{item}/notes"),
      &json!({ "text": format!("Dropped from the project: {reason}"), "actorName": opened.caller.actor() }),
    )
    .await
    .map_err(upstream)?;
  Ok(Json(shown(closed)))
}
