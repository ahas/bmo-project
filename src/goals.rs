//! The project's goals (`docs/api.md`, 「Goals」), which bmo-job keeps in the list of the project's scope: this unit
//! judges the project's permissions over them and keeps none of them.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, given};
use crate::projects::{AccountQuery, Page, open, scope_of};
use crate::tags::Tag;
use crate::todos::carried;
use crate::upstream::query_text;
use bmo_app_service::Patch;

/// A goal as the routes answer it, read off bmo-job's.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
  pub id: String,
  pub title: String,
  pub why: String,
  pub due_at: Option<i64>,
  pub state: String,
  pub position: f64,
  pub set_by: String,
  pub set_at: i64,
  #[serde(skip_serializing)]
  pub changed_at: i64,
  /// The project's repositories it concerns; none means all of them.
  pub repositories: Vec<String>,
  /// The TODO items naming it, as bmo-job holds them.
  #[serde(default, rename(deserialize = "items"))]
  pub todos: Vec<Value>,
  pub progress: Progress,
}

/// How far a goal's items have gone, as bmo-job counts them.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
  pub done: usize,
  pub total: usize,
}

/// The goals in bmo-job's list of `project`, in their order, with the items naming each where `listed`.
async fn read(app: &App, project: &str, listed: bool) -> Answer<Vec<Goal>> {
  let scope = scope_of(project);
  let items = if listed { "true" } else { "" };
  let path = format!("/goals{}", query_text(&[("scope", &scope), ("items", items)]));
  let mut page = app.job.get(&path).await.map_err(upstream)?;
  serde_json::from_value(page["items"].take())
    .map_err(|why| ApiError::of("unreachable", format!("bmo-job's goals do not read: {why}")))
}

/// The ids the item's `tags` label joins, those of no tag among `held` left out.
fn tags_on(item: &Value, held: &[Tag]) -> Vec<String> {
  item["labels"]["tags"]
    .as_str()
    .unwrap_or_default()
    .split(',')
    .filter(|id| held.iter().any(|tag| tag.id == *id))
    .map(str::to_owned)
    .collect()
}

/// The goals of `project` once those still kept here are in bmo-job. Unless `listed`, each carries no items and no
/// progress.
pub(crate) async fn held(app: &App, project: &str, listed: bool) -> Answer<Vec<Goal>> {
  crate::goals_carry::ensure(app, project).await?;
  let mut goals = read(app, project, listed).await?;
  let tags = if listed { app.store.tags(project)? } else { Vec::new() };
  for goal in &mut goals {
    if !listed {
      goal.progress = Progress::default();
    }
    for todo in &mut goal.todos {
      *todo = json!({
        "itemId": crate::directory::id_text(&todo["id"]), "title": todo["title"], "state": todo["state"],
        "tags": tags_on(todo, &tags),
      });
    }
  }
  Ok(goals)
}

/// Deletes every goal of a deleted project's list; one already gone is none left to delete.
pub(crate) async fn remove_all(app: &App, project: &str) -> Result<(), String> {
  // A carry under way ends first, so nothing it writes outlives the list.
  let _no_carry = app.carrying.lock().await;
  for goal in read(app, project, false).await? {
    match app.job.call::<Value>(Method::DELETE, &format!("/goals/{}", goal.id), None).await {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {}
      Err(failed) => return Err(failed.to_string()),
    }
  }
  Ok(())
}

/// Takes `repository` out of every goal's choice, which is what its leaving the project does.
pub(crate) async fn leave_repository(app: &App, project: &str, repository: &str) -> Answer<()> {
  for goal in held(app, project, false).await? {
    if goal.repositories.iter().any(|chosen| chosen == repository) {
      let left: Vec<&String> = goal.repositories.iter().filter(|chosen| *chosen != repository).collect();
      let body = json!({ "repositories": left });
      app
        .job
        .send(Method::PATCH, &format!("/goals/{}", goal.id), &body)
        .await
        .map_err(carried)?;
    }
  }
  Ok(())
}

/// The refusal of a body that names a goal the project does not hold.
pub(crate) fn unknown(goal: &str) -> ApiError {
  ApiError::of("unknown-goal", format!("No goal {goal} stands in the project."))
}

/// The refusal of an address that names one.
fn missing(goal: &str) -> ApiError {
  ApiError::of("not-found", format!("No goal {goal} stands in the project."))
}

#[derive(Debug, Default, Deserialize)]
pub struct GoalsQuery {
  pub account: Option<String>,
  pub state: Option<String>,
}

/// `GET /projects/{projectId}/goals`: every state where `state` names none.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<GoalsQuery>,
) -> Answer<Json<Page<Goal>>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  let mut items = held(&app, &id, true).await?;
  items.retain(|goal| query.state.as_ref().is_none_or(|state| *state == goal.state));
  Ok(Json(Page { items, more: false }))
}

/// `GET /projects/{projectId}/goals/{goalId}`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Goal>> {
  open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(standing_of(&app, &id, &goal).await?))
}

/// The one goal of `project`, with its items, or 404. An id is looked for in the project's own list alone, so no
/// address reaches another list's goal.
async fn standing_of(app: &App, project: &str, goal: &str) -> Answer<Goal> {
  let found = held(app, project, true).await?.into_iter().find(|held| held.id == goal);
  found.ok_or_else(|| missing(goal))
}

/// The repositories a goal may choose: each one it names must be one of the project's.
fn checked_choice(app: &App, project: &str, repositories: &[String]) -> Result<Vec<String>, ApiError> {
  let held: HashSet<String> = app.store.repositories_of(project)?.into_iter().collect();
  let mut chosen = Vec::new();
  for repository in repositories {
    if !held.contains(repository.as_str()) {
      return Err(
        ApiError::of("not-in-project", format!("The repository {repository} is not one of the project's."))
          .next(
            "Include it in the project with bmo/project_repository, or choose among the ones that stand.",
          ),
      );
    }
    if !chosen.contains(repository) {
      chosen.push(repository.clone());
    }
  }
  Ok(chosen)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewGoal {
  pub title: String,
  #[serde(default)]
  pub why: String,
  pub due_at: Option<i64>,
  pub position: Option<f64>,
  #[serde(default)]
  pub repositories: Vec<String>,
}

/// `POST /projects/{projectId}/goals`: a new goal stands `planned`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewGoal>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let repositories = checked_choice(&app, &id, &body.repositories)?;
  crate::goals_carry::ensure(&app, &id).await?;
  let new = json!({
    "scope": scope_of(&id), "title": body.title, "why": body.why, "dueAt": body.due_at, "position": body.position,
    "repositories": repositories, "setBy": opened.caller.actor(),
  });
  let made = app.job.send(Method::POST, "/goals", &new).await.map_err(carried)?;
  let goal = made["id"]
    .as_str()
    .ok_or_else(|| ApiError::of("unreachable", "bmo-job answered no goal id."))?;
  changed(&app, &id, goal).await;
  let made = standing_of(&app, &id, goal).await?;
  Ok((StatusCode::CREATED, Json(made)).into_response())
}

/// Tells the project's readers and its room that a goal was set, changed or deleted.
async fn changed(app: &App, project: &str, goal: &str) {
  if let Err(failed) = app.store.touch(project) {
    eprintln!("bmo-project: the change of {project} was not recorded: {}", failed.error);
  }
  app.events.publish("project.goals", project, Some(goal));
  crate::room::hand_brief(app, project).await;
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalPatch {
  pub title: Option<String>,
  pub why: Option<String>,
  #[serde(default)]
  pub due_at: Patch<i64>,
  pub position: Option<f64>,
  pub state: Option<String>,
  /// The whole new choice; given nowhere it leaves the choice as it stands.
  #[serde(default)]
  pub repositories: Patch<Vec<String>>,
}

/// `PATCH /projects/{projectId}/goals/{goalId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<GoalPatch>,
) -> Answer<Json<Goal>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  standing_of(&app, &id, &goal).await?;
  let mut body = Map::new();
  let fields = [("title", patch.title), ("why", patch.why), ("state", patch.state)];
  for (field, value) in fields {
    if let Some(value) = value {
      body.insert(field.into(), json!(value));
    }
  }
  if let Some(position) = patch.position {
    body.insert("position".into(), json!(position));
  }
  if let Some(due) = given(&patch.due_at) {
    body.insert("dueAt".into(), json!(due));
  }
  if let Some(chosen) = given(&patch.repositories) {
    let chosen = checked_choice(&app, &id, chosen.map(Vec::as_slice).unwrap_or_default())?;
    body.insert("repositories".into(), json!(chosen));
  }
  app.job.send(Method::PATCH, &format!("/goals/{goal}"), &body).await.map_err(carried)?;
  changed(&app, &id, &goal).await;
  Ok(Json(standing_of(&app, &id, &goal).await?))
}

/// `DELETE /projects/{projectId}/goals/{goalId}`: the items that named it go to no goal, and stand on their own.
pub async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, goal)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  standing_of(&app, &id, &goal).await?;
  app
    .job
    .call::<Value>(Method::DELETE, &format!("/goals/{goal}"), None)
    .await
    .map_err(carried)?;
  changed(&app, &id, &goal).await;
  Ok(StatusCode::NO_CONTENT)
}
