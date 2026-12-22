//! What a project owns in another unit, relayed to it under the project's scope (`docs/api.md`, 「Pipelines and
//! presets」), and the pipelines so owned in bmo-pipeline. This unit judges the project's permission; the other
//! unit judges what it keeps.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use axum::routing::get;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::{AccountQuery, open, scope_of};
use crate::upstream::{Failed, Upstream};

/// The refusals of bmo-pipeline's that are the caller's to read.
const PIPELINE_REFUSALS: &[&str] = &[
  "bad-request",
  "pipeline-invalid",
  "no-pipeline",
  "pipeline-exists",
  "default-pipeline",
  "pipeline-in-use",
];

/// The routes of the pipelines a project owns.
pub fn routes() -> Router<Arc<App>> {
  Router::new()
    .route("/projects/{id}/pipelines", get(list).patch(choose).post(create))
    .route("/projects/{id}/pipelines/{name}", get(read).put(change).delete(remove))
    .route("/projects/{id}/pipeline-choices", get(choices))
}

/// Refused where the unit is not installed: no setting and no file of its own names it.
pub(crate) fn installed(unit: &Upstream, what: &str) -> Answer<()> {
  if unit.named() {
    Ok(())
  } else {
    Err(ApiError::of("not-installed", format!("No {what} service is installed here.")))
  }
}

/// The path of what `project` owns under `base`, or of one thing there by its name.
pub(crate) fn path(base: &str, project: &str, name: Option<&str>) -> Answer<String> {
  // A URL drops dot segments, and drops tabs and newlines before reading one, either of which would leave the path
  // of everything the project owns.
  if name.is_some_and(|name| matches!(name, "" | "." | "..") || name.chars().any(char::is_control)) {
    return Err(ApiError::of("not-found", "Nothing stands under that name."));
  }
  let mut url = reqwest::Url::parse("http://path.invalid/").expect("a fixed address parses");
  url
    .path_segments_mut()
    .expect("an HTTP address has a path")
    .clear()
    .push(base)
    .push(&scope_of(project))
    .extend(name);
  Ok(url.path().to_owned())
}

/// Refused where `name` is no pipeline the project's jobs can run, its own or a shared one.
pub(crate) async fn runnable(app: &App, project: &str, name: &str) -> Answer<()> {
  installed(&app.pipeline, "pipeline")?;
  let unknown = || ApiError::of("unknown-pipeline", format!("No pipeline {name} stands in the project."));
  let path = path("owned-pipelines", project, Some(name)).map_err(|_| unknown())?;
  match app.pipeline.get(&path).await {
    Ok(_) => Ok(()),
    Err(failed) if matches!(failed.code(), Some("no-pipeline" | "bad-request")) => Err(unknown()),
    Err(failed) => Err(upstream(failed)),
  }
}

/// Takes away every pipeline a deleted project owned; where bmo-pipeline is not installed there is none.
pub(crate) async fn remove_all(app: &App, project: &str) -> Result<(), String> {
  if !app.pipeline.named() {
    return Ok(());
  }
  let path = path("owned-pipelines", project, None).map_err(|refused| refused.error)?;
  app
    .pipeline
    .call::<Value>(Method::DELETE, &path, None)
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// A unit's refusal of one of the `passed` codes in its own sentence; any other failure, a refusal of this unit's
/// own credential among them, is `unreachable`.
pub(crate) fn handed_on(failed: Failed, passed: &[&'static str]) -> ApiError {
  match failed.code().and_then(|code| passed.iter().find(|one| **one == code)) {
    Some(code) => ApiError::of(code, failed.said()),
    None => upstream(failed),
  }
}

/// Calls `unit`, handing on a refusal of one of the `passed` codes in the unit's own sentence; any other failure,
/// a refusal of this unit's own credential among them, is `unreachable`.
pub(crate) async fn relay(
  unit: &Upstream,
  method: Method,
  path: &str,
  body: Option<&Value>,
  passed: &[&'static str],
) -> Answer<Value> {
  unit.call(method, path, body).await.map_err(|failed| handed_on(failed, passed))
}

/// The body of a change of what a project runs where nothing is named: a name, or null to take the choice back.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DefaultChange {
  // Read through a function, so a body without the field is refused rather than taking the choice back.
  #[serde(deserialize_with = "Option::deserialize")]
  pub default: Option<String>,
}

async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.needs(Permission::Read)?;
  installed(&app.pipeline, "pipeline")?;
  let path = path("owned-pipelines", &id, None)?;
  Ok(Json(relay(&app.pipeline, Method::GET, &path, None, PIPELINE_REFUSALS).await?))
}

async fn choose(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<DefaultChange>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.pipeline, "pipeline")?;
  let path = path("owned-pipelines", &id, None)?;
  let body = json!({ "default": body.default });
  let listed = relay(&app.pipeline, Method::PATCH, &path, Some(&body), PIPELINE_REFUSALS).await?;
  app.events.publish("project.pipelines", &id, None);
  Ok(Json(listed))
}

async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Value>,
) -> Answer<(StatusCode, Json<Value>)> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.pipeline, "pipeline")?;
  if matches!(body["name"].as_str(), Some("." | "..")) {
    return Err(ApiError::of("pipeline-invalid", "A pipeline cannot be named . or .."));
  }
  seated(&app, &id, &body).await?;
  let path = path("owned-pipelines", &id, None)?;
  let made = relay(&app.pipeline, Method::POST, &path, Some(&body), PIPELINE_REFUSALS).await?;
  app.events.publish("project.pipelines", &id, made["name"].as_str());
  Ok((StatusCode::CREATED, Json(made)))
}

#[derive(Debug, Default, Deserialize)]
struct ReadQuery {
  account: Option<String>,
  version: Option<i64>,
}

async fn read(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<ReadQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.needs(Permission::Read)?;
  installed(&app.pipeline, "pipeline")?;
  let mut path = path("owned-pipelines", &id, Some(&name))?;
  if let Some(version) = query.version {
    path.push_str(&format!("?version={version}"));
  }
  Ok(Json(relay(&app.pipeline, Method::GET, &path, None, PIPELINE_REFUSALS).await?))
}

async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Value>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.pipeline, "pipeline")?;
  let path = path("owned-pipelines", &id, Some(&name))?;
  seated(&app, &id, &body).await?;
  let written = relay(&app.pipeline, Method::PUT, &path, Some(&body), PIPELINE_REFUSALS).await?;
  app.events.publish("project.pipelines", &id, Some(&name));
  Ok(Json(written))
}

async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.pipeline, "pipeline")?;
  let path = path("owned-pipelines", &id, Some(&name))?;
  relay(&app.pipeline, Method::DELETE, &path, None, PIPELINE_REFUSALS).await?;
  app.events.publish("project.pipelines", &id, Some(&name));
  Ok(StatusCode::NO_CONTENT)
}

/// `GET /projects/{projectId}/pipeline-choices`: what a node of the project's pipeline may name, the roles agency
/// holds and the project's workers.
async fn choices(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.needs(Permission::Read)?;
  installed(&app.pipeline, "pipeline")?;
  let roles: Vec<Value> = crate::choices::roles(&app)
    .await?
    .into_iter()
    .map(|role| json!({ "name": role.value, "label": role.label }))
    .collect();
  let agents: Vec<Value> = crate::workers::shown(&app, &id)
    .await?
    .into_iter()
    .map(|one| json!({ "name": one.worker.agent, "label": one.label }))
    .collect();
  Ok(Json(json!({ "roles": roles, "agents": agents })))
}

/// Refused where a node of the definition names a seat that is none of the project's workers: by its key, by the
/// key of the seat it was copied from, which agency reads as the project's copy, or by its label, case aside.
async fn seated(app: &App, project: &str, definition: &Value) -> Answer<()> {
  let seats: Vec<(&str, &str)> = definition["node"]
    .as_array()
    .into_iter()
    .flatten()
    .filter_map(|node| Some((node["key"].as_str().unwrap_or_default(), node["seat"].as_str()?)))
    .filter(|(_, seat)| !seat.trim().is_empty())
    .collect();
  if seats.is_empty() {
    return Ok(());
  }
  let mut keys = BTreeSet::new();
  let mut labels = BTreeSet::new();
  for one in crate::workers::shown(app, project).await? {
    labels.insert(one.label.to_lowercase());
    keys.insert(one.worker.agent);
    keys.extend(one.worker.copied_from);
  }
  let unknown: Vec<(&str, &str)> = seats
    .into_iter()
    .filter(|(_, seat)| !keys.contains(*seat) && !labels.contains(&seat.to_lowercase()))
    .collect();
  let Some((key, seat)) = unknown.first() else {
    return Ok(());
  };
  let mut refused = ApiError::of(
    "unknown-agent",
    format!("Node {key} names the agent {seat}, which is no worker of the project."),
  )
  .next("Name one of the project's workers, or declare one.");
  refused.nodes = unknown.iter().map(|(key, _)| (*key).to_owned()).collect();
  Err(refused)
}
