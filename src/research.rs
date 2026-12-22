//! Everything this unit knows of bmo-research: where it stands, and the presets a project owns there
//! (`docs/api.md`, 「Pipelines and presets」).

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Json;
use axum::routing::{get, post};
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::model::Permission;
use crate::owned::{DefaultChange, handed_on, installed, path, relay};
use crate::peers;
use crate::projects::{AccountQuery, open};
use crate::settings::Settings;

/// The port bmo-research listens on where its settings name none.
const LISTEN: &str = "127.0.0.1:3238";
/// The token file of its own where its settings name none.
const TOKEN_FILE: &str = "research.token";
/// The refusals of bmo-research's that are the caller's to read.
const REFUSALS: &[&str] = &["bad-request", "not-found", "conflict"];
/// How long a research may take to be taken: bmo-research has the question put into English before it answers.
const ASK_WAIT: Duration = Duration::from_secs(120);
/// The word bmo-research's own route takes where a preset's name would stand.
const TAKEN: &str = "research-runs";

/// bmo-research: the settings', else its own `research/settings.toml` under the data root. The daemon writes its
/// token file at its first start, so one that does not stand yet leaves the call to this unit's key.
pub fn found(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = peers::named(settings, &settings.research)? {
    return Ok(named);
  }
  let root = settings.data_root();
  let Some(file) = peers::toml_file(&root.join("research/settings.toml"))? else {
    return Ok(peers::unnamed());
  };
  let value = |key: &str, default: &'static str| {
    file
      .get(key)
      .and_then(toml::Value::as_str)
      .filter(|value| !value.is_empty())
      .unwrap_or(default)
      .to_owned()
  };
  let token = root.join("env").join(value("token_file", TOKEN_FILE));
  let token = if token.exists() { peers::read_token(&token)? } else { String::new() };
  Ok((peers::address(&value("listen", LISTEN)), token))
}

/// Tells bmo-research the project's room is the project's, so a research asked there is mapped by its presets;
/// where bmo-research is not installed there is nothing to tell.
pub(crate) async fn pair_room(app: &App, project: &str) -> Result<(), String> {
  if !app.research.named() {
    return Ok(());
  }
  let row = app
    .store
    .project(project)
    .map_err(|failed| failed.error)?
    .ok_or_else(|| format!("the project {project} is gone"))?;
  let room = row.room.ok_or("the room is not made yet")?;
  let room: i64 = room.parse().map_err(|why| format!("the room id {room} is no number: {why}"))?;
  let path = path("owned-presets", project, None).map_err(|refused| refused.error)?;
  app
    .research
    .send(Method::PATCH, &path, &json!({ "rooms": [room] }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// Takes away everything bmo-research keeps for a deleted project; where it is not installed it keeps nothing.
pub(crate) async fn remove_all(app: &App, project: &str) -> Result<(), String> {
  if !app.research.named() {
    return Ok(());
  }
  let path = path("owned-presets", project, None).map_err(|refused| refused.error)?;
  app
    .research
    .call::<Value>(Method::DELETE, &path, None)
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}

/// The routes of the presets a project owns.
pub fn routes() -> Router<Arc<App>> {
  Router::new()
    .route("/projects/{id}/presets", get(list).patch(choose))
    .route("/projects/{id}/presets/{name}", get(read).put(put).delete(remove))
    .route("/projects/{id}/research-runs", post(ask))
}

/// A research to ask with the project's presets.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewResearch {
  query: String,
  language: String,
  preset: Option<String>,
  options: Option<Value>,
  room_id: Option<i64>,
}

/// `POST /projects/{projectId}/research-runs`: a search asked for the caller with the project's presets, its
/// result told in the room named, else in the project's.
async fn ask(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(research): Json<NewResearch>,
) -> Answer<(StatusCode, Json<Value>)> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  installed(&app.research, "research")?;
  let room = research
    .room_id
    .or_else(|| opened.project.room.as_deref().and_then(|room| room.parse().ok()));
  let mut body = json!({ "key": "search", "query": research.query, "language": research.language });
  let optional = [
    ("preset", research.preset.map(Value::from)),
    ("options", research.options),
    ("roomId", room.map(Value::from)),
    ("askedBy", opened.caller.holder.clone().map(Value::from)),
  ];
  for (name, value) in optional {
    if let Some(value) = value {
      body[name] = value;
    }
  }
  let path = path("owned-presets", &id, Some(TAKEN))?;
  let asked = app
    .research
    .call_within(Method::POST, &path, &body, &[("Owner-Key", &opened.caller.account)], ASK_WAIT)
    .await
    .map_err(|failed| handed_on(failed, REFUSALS))?;
  Ok((StatusCode::ACCEPTED, Json(asked)))
}

/// The path of the project's preset `name`.
fn preset_path(project: &str, name: &str) -> Answer<String> {
  if name == TAKEN {
    return Err(ApiError::of("bad-request", format!("A preset cannot be named {TAKEN}.")));
  }
  path("owned-presets", project, Some(name))
}

async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.needs(Permission::Read)?;
  installed(&app.research, "research")?;
  let path = path("owned-presets", &id, None)?;
  Ok(Json(relay(&app.research, Method::GET, &path, None, REFUSALS).await?))
}

async fn choose(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<DefaultChange>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.research, "research")?;
  let path = path("owned-presets", &id, None)?;
  let body = json!({ "default": body.default });
  let listed = relay(&app.research, Method::PATCH, &path, Some(&body), REFUSALS).await?;
  app.events.publish("project.presets", &id, None);
  Ok(Json(listed))
}

async fn read(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.needs(Permission::Read)?;
  installed(&app.research, "research")?;
  let path = preset_path(&id, &name)?;
  Ok(Json(relay(&app.research, Method::GET, &path, None, REFUSALS).await?))
}

async fn put(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Value>,
) -> Answer<Json<Value>> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.research, "research")?;
  let path = preset_path(&id, &name)?;
  let kept = relay(&app.research, Method::PUT, &path, Some(&body), REFUSALS).await?;
  app.events.publish("project.presets", &id, Some(&name));
  Ok(Json(kept))
}

async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  open(&app, &headers, query.account.as_deref(), &id).await?.writes(Permission::Edit)?;
  installed(&app.research, "research")?;
  let path = preset_path(&id, &name)?;
  relay(&app.research, Method::DELETE, &path, None, REFUSALS).await?;
  app.events.publish("project.presets", &id, Some(&name));
  Ok(StatusCode::NO_CONTENT)
}
