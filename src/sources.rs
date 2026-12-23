//! The sources a project's items name (`docs/api.md`, 「The source contract」): the attached services that offer
//! links, asked by this unit for the account a call acts for and no one else, what each item is as its source
//! answers it and its content as text. Nothing a source answers is kept.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::Serialize;
use serde_json::{Value, json};

use crate::access::Answer;
use crate::app::App;
use crate::brief::Brief;
use crate::error::ApiError;
use crate::items::{Item, ItemsQuery, Section};
use crate::projects::{AccountQuery, open, scope_of};
use crate::upstream::{Failed, Upstream, query_text};

/// An item with what its source answers of it for the reader: `state` `ok` with the source's fields, `gone`,
/// `refused`, `absent` where the source is not attached, or `unreachable` where it does not answer.
#[derive(Clone, Debug, Serialize)]
pub struct Resolved {
  #[serde(flatten)]
  pub item: Item,
  pub resolved: Value,
}

/// Resolves `items` for `account`, one call a source.
pub async fn resolve(app: &App, account: &str, items: Vec<Item>) -> Vec<Resolved> {
  let mut by_source: BTreeMap<String, Vec<String>> = BTreeMap::new();
  for item in &items {
    by_source.entry(item.source.clone()).or_default().push(item.reference.clone());
  }
  let mut answers: BTreeMap<(String, String), Value> = BTreeMap::new();
  // Where a source's whole read failed, the state every item of it stands as: one that answered and refused the
  // reader is `refused`, which is the reader's standing there, and one that never answered is `unreachable`.
  let mut fallen: BTreeMap<String, Value> = BTreeMap::new();
  // With nothing linked there is nothing to read the attachments for; where they cannot be read, no source is known
  // to be absent, so every item stands `unreachable`.
  let attached = if by_source.is_empty() { None } else { crate::attached::list(app).await.ok() };
  for (source, refs) in by_source {
    let Some(attached) = &attached else { break };
    let Some(one) = attached.iter().find(|one| one.service == source) else {
      fallen.insert(source, json!({ "state": "absent" }));
      continue;
    };
    let Ok(upstream) = crate::attached::reads(app, one) else { continue };
    match upstream
      .call_with_body(Method::POST, "/resolve", &json!({ "refs": refs }), &[("Owner-Key", account)])
      .await
    {
      Ok(answered) => {
        for entry in answered["items"].as_array().into_iter().flatten() {
          if let Some(reference) = entry["ref"].as_str() {
            answers.insert((source.clone(), reference.to_owned()), entry.clone());
          }
        }
      }
      Err(failed) if failed.refused() => {
        fallen.insert(source, json!({ "state": "refused" }));
      }
      Err(_) => {}
    }
  }
  items
    .into_iter()
    .map(|item| {
      let resolved = answers
        .get(&(item.source.clone(), item.reference.clone()))
        .or_else(|| fallen.get(&item.source))
        .cloned()
        .unwrap_or_else(|| json!({ "state": "unreachable" }));
      Resolved { item, resolved }
    })
    .collect()
}

/// The reads of the attached source `name`, or why it cannot be asked.
async fn source(app: &App, name: &str) -> Answer<Upstream> {
  let attached = crate::attached::list(app).await?;
  let one = attached.iter().find(|one| one.service == name).ok_or_else(|| {
    ApiError::of("not-installed", format!("No service {name} is attached here to link from."))
  })?;
  crate::attached::reads(app, one)
}

/// A source's failure as this unit answers it. A refusal of 4xx is the source's own word on the call — the reader
/// it acts for may not have that road, or the road may stand wrong — and is carried as this unit's refusal of the
/// same standing with the source named; only a source that does not answer or fails is
/// `unreachable` (`docs/design.md`, 「Sources」).
fn carried(source: &str, failed: Failed) -> ApiError {
  match &failed {
    Failed::Refused(status, _) if status.is_client_error() => {
      // A source that will not take the reader's credential refuses them as much as one that turns them away,
      // and a 401 here would read to the console as its own login running out.
      let code = match status.as_u16() {
        401 | 403 => "forbidden",
        404 => "not-found",
        409 => "version-conflict",
        413 => "too-large",
        _ => "bad-request",
      };
      let said = failed.said();
      ApiError::of(
        code,
        format!(
          "The source {source} refused the call: {}",
          if said.is_empty() { "it gave no sentence" } else { &said }
        ),
      )
    }
    _ => crate::access::upstream(failed),
  }
}

/// What an agent opening a project is handed.
#[derive(Clone, Debug, Serialize)]
pub struct Opening {
  /// The label of the project's owner record, which another service's tool takes to work on what the project owns
  /// there.
  pub owner: String,
  pub brief: Brief,
  pub sections: Vec<Section>,
  pub items: Vec<Resolved>,
}

/// `GET /projects/{projectId}/open`: the brief, the sections and every item resolved for the caller. Its `goal` is
/// the goal of the item the caller works, held ahead of the project's other goals in the brief.
pub async fn opening(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<crate::brief::BriefQuery>,
) -> Answer<Json<Opening>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let brief = crate::brief::of(&app, &opened.project, query.goal.as_deref()).await?;
  let sections = app.store.sections(&id)?;
  let items = app.store.items(&id, &ItemsQuery::default())?;
  let items = resolve(&app, &opened.caller.account, items).await;
  Ok(Json(Opening {
    owner: scope_of(&id),
    brief,
    sections,
    items,
  }))
}

/// `GET /projects/{projectId}/items/{itemId}/text`: the item's thing as plain text, as its source reads it for
/// the caller.
pub async fn text(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, item)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let item = app.store.item(&id, &item)?.ok_or_else(|| crate::items::missing_item(&item))?;
  let source = source(&app, &item.source).await?;
  let path = format!("/read{}", query_text(&[("ref", &item.reference)]));
  match source.call_with(Method::GET, &path, &[("Owner-Key", &opened.caller.account)]).await {
    Ok(read) => Ok(Json(
      json!({ "text": read["text"], "truncated": read["truncated"].as_bool().unwrap_or(false) }),
    )),
    Err(failed) => Err(match failed.code() {
      Some("no-text") => ApiError::of("no-text", "The source holds no text for this thing."),
      _ if failed.is(reqwest::StatusCode::FORBIDDEN) || failed.is(reqwest::StatusCode::NOT_FOUND) => {
        ApiError::of("forbidden", "The source does not open this thing to you.")
          .who_may("a reader the source opens it to")
          .next("Ask the thing's owner to share it with you in its own service.")
      }
      _ => carried(&item.source, failed),
    }),
  }
}

/// `GET /sources`: the attached services a project links from, each by the `name` its items carry, with its `label`
/// and `icon` and the `kinds` its things are linked as.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  crate::access::caller(&app, &headers, query.account.as_deref()).await?;
  let items: Vec<Value> = crate::attached::list(&app)
    .await?
    .into_iter()
    .map(|one| json!({ "name": one.service, "label": one.name, "icon": one.icon, "kinds": one.links }))
    .collect();
  Ok(Json(json!({ "items": items, "more": false })))
}

#[derive(Debug, Default, serde::Deserialize)]
pub struct FindQuery {
  pub account: Option<String>,
  pub kind: String,
  #[serde(default)]
  pub q: String,
  pub limit: Option<usize>,
}

/// `GET /sources/{source}/find`: the caller's things of a kind matching the words, as the source finds them.
pub async fn find(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(name): Path<String>,
  Query(query): Query<FindQuery>,
) -> Answer<Json<Value>> {
  let caller = crate::access::caller(&app, &headers, query.account.as_deref()).await?;
  let source = source(&app, &name).await?;
  let mut url = reqwest::Url::parse("http://query.invalid/find").expect("a fixed address parses");
  url
    .query_pairs_mut()
    .append_pair("kind", &query.kind)
    .append_pair("q", &query.q)
    .append_pair("limit", &crate::projects::limit_of(query.limit).min(50).to_string());
  let path = format!("/find?{}", url.query().unwrap_or_default());
  let found = source
    .call_with(Method::GET, &path, &[("Owner-Key", &caller.account)])
    .await
    .map_err(|failed| carried(&name, failed))?;
  Ok(Json(json!({ "items": found["items"].as_array().cloned().unwrap_or_default() })))
}
