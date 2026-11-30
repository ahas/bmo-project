//! The routes (`docs/api.md`): who calls, and what each route answers.

use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, header};
use axum::response::Json;
use axum::routing::get;

use crate::app::App;
use crate::error::ApiError;
use crate::wire::Health;

pub(crate) type Answer<T> = Result<T, ApiError>;

/// Every route, the unknown ones answered `no-route`.
pub fn router(app: Arc<App>) -> Router {
  Router::new()
    .route("/health", get(health))
    .fallback(|| async { ApiError::no_route() })
    .with_state(app)
}

/// The bearer token a request carries, where it carries one.
fn bearer(headers: &HeaderMap) -> Option<&str> {
  headers
    .get(header::AUTHORIZATION)?
    .to_str()
    .ok()?
    .strip_prefix("Bearer ")
    .filter(|token| !token.is_empty())
}

/// The call is the service's or the console's, or it is refused `unauthorized`; an empty token in the settings
/// lets nobody in by it (`docs/api.md`, 「The control port」).
fn service_or_console(app: &App, headers: &HeaderMap) -> Answer<()> {
  let given = bearer(headers).ok_or_else(ApiError::unauthorized)?;
  let held = [&app.settings.server.token, &app.settings.console.token];
  if held.iter().any(|token| !token.is_empty() && token.as_str() == given) {
    Ok(())
  } else {
    Err(ApiError::unauthorized())
  }
}

/// Ready once the store answers; the units the service calls are no part of it (`docs/api.md`, 「Health」).
async fn health(State(app): State<Arc<App>>, headers: HeaderMap) -> Answer<Json<Health>> {
  service_or_console(&app, &headers)?;
  let reason = app.store.version().err();
  Ok(Json(Health {
    ready: reason.is_none(),
    reason,
    version: crate::VERSION.to_owned(),
  }))
}
