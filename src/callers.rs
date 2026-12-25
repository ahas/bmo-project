//! What a unit's own key reaches (`docs/api.md`, 「Who calls」): every call under a key is judged once, before
//! its route, on the relation the account service holds for the unit and, where a person is named, for that
//! person too.

use std::sync::Arc;

use axum::extract::{Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::access::{Answer, Credential, credential, named};
use crate::app::App;
use crate::error::ApiError;
use crate::projects::AccountQuery;
use crate::room_queue;
use crate::upstream::Failed;

const VIEWER: &str = "viewer";
const EDITOR: &str = "editor";
/// Every route of the screens and the tool.
const SCREENS: &str = "project/screen:*";
const HEALTH: &str = "project/health:root";
/// The count of the records that name a room.
const ROOM_HOLDINGS: &str = "project/room-holding:root";
/// The event stream read with no person named.
const STREAM: &str = "project/stream:events";
/// What the console's unit alone holds.
const CONSOLE: &str = "project/console:root";
/// Agency's `room-queue` hook.
const ROOM_QUEUE: &str = "project/hook:room-queue";

pub async fn admit(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
  let (parts, body) = request.into_parts();
  if let Ok(Credential::Key(key)) = credential(&app, &parts.headers)
    && let Err(refused) = judged(&app, &key, &parts).await
  {
    return refused.into_response();
  }

  next.run(Request::from_parts(parts, body)).await
}

async fn judged(app: &App, key: &str, request: &Parts) -> Answer<()> {
  let path = request.uri.path();
  // A beat takes the service token alone, so its route refuses every key itself.
  if path == "/beats" {
    return Ok(());
  }

  let changing = if matches!(request.method, Method::GET | Method::HEAD) { VIEWER } else { EDITOR };
  let query = Query::<AccountQuery>::try_from_uri(&request.uri).ok();
  let account = query.as_ref().and_then(|query| query.account.as_deref());
  let (relation, object, person) = if path == "/health" {
    (VIEWER, HEALTH, None)
  } else if path.starts_with("/room-holdings/") {
    (VIEWER, ROOM_HOLDINGS, None)
  } else if path == room_queue::PATH {
    // The hook's account comes in its body, and the hook judges it on the project.
    (changing, ROOM_QUEUE, None)
  } else if path == "/events" && names_nobody(&request.headers, account) {
    (VIEWER, STREAM, None)
  } else {
    (changing, SCREENS, Some(named(app, &request.headers, account).await?.account))
  };

  if holds(app, key, relation, object, person.as_deref()).await? {
    Ok(())
  } else {
    Err(refused(&format!("{relation} on {object}")))
  }
}

/// Whether a call names no one at all: a header or query that is sent but empty still names.
pub(crate) fn names_nobody(headers: &HeaderMap, account: Option<&str>) -> bool {
  account.is_none()
    && ["owner-key", "owner-role", "holder-name"]
      .iter()
      .all(|name| !headers.contains_key(*name))
}

/// Whether the key's unit is the console, the one unit whose word on a person's role is read.
pub(crate) async fn is_console(app: &App, key: &str) -> bool {
  holds(app, key, EDITOR, CONSOLE, None).await.unwrap_or(false)
}

/// Whether the unit behind `key` holds `relation` on `object`; where a person is named, the unit holds it of its
/// own, acts for them, and they hold it. A service that does not answer is the request's fault, and never a yes.
async fn holds(app: &App, key: &str, relation: &str, object: &str, person: Option<&str>) -> Answer<bool> {
  let held = match person {
    None => asked(app, key, relation, object, None).await,
    // The person's own check never reads the unit's line, so the unit's is asked beside it.
    Some(person) => {
      let person = format!("user:{person}");
      let (own, theirs) = tokio::join!(
        asked(app, key, relation, object, None),
        asked(app, key, relation, object, Some(&person))
      );

      own.and_then(|own| Ok(theirs? && own))
    }
  };

  held.map_err(|why| {
    ApiError::of("access-unchecked", format!("The account service did not answer a caller check: {why}"))
  })
}

/// One `POST /callers/check` of the account service.
async fn asked(
  app: &App,
  key: &str,
  relation: &str,
  object: &str,
  person: Option<&str>,
) -> Result<bool, Failed> {
  let mut body = json!({ "key": key, "relation": relation, "object": object });
  if let Some(person) = person {
    body["for"] = json!(person);
  }
  let answer = app.web.call_with_body(reqwest::Method::POST, "/callers/check", &body, &[]).await?;

  answer["holds"]
    .as_bool()
    .ok_or_else(|| Failed::Unreachable("its answer to a caller check holds no word".to_owned()))
}

pub(crate) fn refused(what: &str) -> ApiError {
  ApiError::of("forbidden", format!("The call's key does not hold {what}."))
    .who_may("a unit whose design gives its key the relation, for a person it acts for")
    .next("Call with a key the account service holds the relation for.")
}
