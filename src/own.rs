//! The goals and tags of the caller's own list in the global queue (`docs/api.md`, 「Goals of the global queue」):
//! the project routes' with no project, which bmo-job judges for the person named.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use serde_json::Value;

use crate::access::{Answer, Caller, caller, own_list};
use crate::app::App;
use crate::error::ApiError;
use crate::goals::{Goal, GoalPatch, GoalsQuery, List, NewGoal};
use crate::projects::{AccountQuery, Page};
use crate::todos::Moves;

/// The caller and the list of theirs the call reaches.
async fn owner(app: &App, headers: &HeaderMap, account: Option<&str>) -> Answer<(Caller, List<'static>)> {
  let caller = caller(app, headers, account).await?;
  let list = List::Own(own_list(&caller)?);
  Ok((caller, list))
}

/// `GET /goals`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<GoalsQuery>,
) -> Answer<Json<Page<Goal>>> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  crate::goals::page(&app, list, query.state.as_deref()).await
}

/// `GET /tags`: the tags of the account's own list, as bmo-job keeps them.
pub async fn tags(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Value>> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  let (name, value) = list.named();
  let path = format!("/tags?{name}={value}");
  let page = list.ask(&app, Method::GET, &path, &Value::Null).await;
  Ok(Json(page.map_err(|failed| list.unread(failed))?))
}

/// `GET /goals/{goalId}`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(goal): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Goal>> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  Ok(Json(crate::goals::standing_of(&app, list, &goal).await?))
}

/// `POST /goals`.
pub async fn create(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
  Json(body): Json<NewGoal>,
) -> Answer<Response> {
  let (caller, list) = owner(&app, &headers, query.account.as_deref()).await?;
  let goal = crate::goals::set(&app, list, &caller.actor(), body).await?;
  let made = crate::goals::standing_of(&app, list, &goal).await?;
  Ok((StatusCode::CREATED, Json(made)).into_response())
}

/// `PATCH /goals/{goalId}`.
pub async fn change(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(goal): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(patch): Json<GoalPatch>,
) -> Answer<Json<Goal>> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  crate::goals::amend(&app, list, &goal, patch).await?;
  Ok(Json(crate::goals::standing_of(&app, list, &goal).await?))
}

/// `DELETE /goals/{goalId}`.
pub async fn remove(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(goal): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  crate::goals::delete(&app, list, &goal).await?;
  Ok(StatusCode::NO_CONTENT)
}

/// `GET /unsorted`.
pub async fn unsorted(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Page<Value>>> {
  let (_, list) = owner(&app, &headers, query.account.as_deref()).await?;
  crate::sorting::page(&app, list).await
}

/// `PATCH /todos`: items moved to a goal by bmo-job, which judges the person's right on each.
pub async fn move_items(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
  Json(moves): Json<Moves>,
) -> Answer<Json<Value>> {
  let (caller, list) = owner(&app, &headers, query.account.as_deref()).await?;
  let (goal, items) = crate::todos::asked_move(&moves)?;
  let (mut refused, mut moving) = (Vec::new(), Vec::new());
  for item in items {
    match item.parse::<i64>() {
      Ok(number) => moving.push(number),
      Err(_) => {
        let why = ApiError::of("not-found", format!("No TODO item {item}."));
        refused.push(crate::todos::refusal(item, why));
      }
    }
  }
  crate::todos::moved(&app, list, &caller, &moving, goal, moves.asked, refused).await
}
