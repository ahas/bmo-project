//! The health route and the store it answers for (`docs/api.md`, 「Health」, 「The control port」).

use axum::http::StatusCode;
use bmo_project::store::Store;

use crate::support::{CONSOLE, Scratch, TOKEN, answered, started};

#[tokio::test]
async fn health_answers_ready_once_the_store_is_open() {
  let (ran, _scratch) = started("health-ready").await;

  let (status, body) = answered(ran.call("GET", "/health", TOKEN)).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["ready"], true);
  assert!(body["reason"].is_null());
  assert_eq!(body["version"], bmo_project::VERSION);
}

#[tokio::test]
async fn health_takes_the_console_credential_too() {
  let (ran, _scratch) = started("health-console").await;

  let (status, body) = answered(ran.call("GET", "/health", CONSOLE)).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["ready"], true);
}

#[tokio::test]
async fn health_refuses_a_call_with_no_token_or_a_wrong_one() {
  let (ran, _scratch) = started("health-refused").await;

  for token in ["", "not-the-token"] {
    let (status, body) = answered(ran.call("GET", "/health", token)).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "token {token:?}");
    assert_eq!(body["code"], "unauthorized");
  }
}

#[tokio::test]
async fn an_unknown_route_answers_no_route() {
  let (ran, _scratch) = started("no-route").await;

  let (status, body) = answered(ran.call("GET", "/nowhere", TOKEN)).await;

  assert_eq!(status, StatusCode::NOT_FOUND);
  assert_eq!(body["code"], "no-route");
}

#[test]
fn the_store_takes_every_schema_step_once() {
  let scratch = Scratch::make("store-steps");
  let path = scratch.join("project.db");

  let first = Store::open(&path).expect("the store opens").version().expect("the version reads");
  let again = Store::open(&path).expect("the store opens again").version().expect("the version reads");

  assert!(first > 0);
  assert_eq!(again, first);
}
