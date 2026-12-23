//! The project service's calls of other units under its own key (`docs/api.md`, 「Calls it makes」): the key as the
//! bearer, or beside the token at bmo-web, and each call a unit refuses with it made once more under the token.

use axum::http::StatusCode;

use crate::world::{KEY, World};

#[tokio::test]
async fn every_unit_is_asked_under_the_key_first_and_once_more_under_the_token_where_it_refuses() {
  let world = World::start("retry-key").await;
  world.project("4", serde_json::json!({ "name": "Keyed" })).await;

  // The stand-ins take whatever they are sent, so the key alone goes.
  let web = world.web.calls();
  assert!(!web.is_empty());
  assert!(
    web.iter().all(|call| call.caller_key == KEY && call.token == "web.token-value"),
    "{web:?}"
  );
  for (unit, calls) in [("agency", world.agency.calls()), ("receiver", world.receiver.calls())] {
    assert!(!calls.is_empty(), "{unit}");
    assert!(calls.iter().all(|call| call.token == KEY), "{unit}: {calls:?}");
  }

  // Each refuses the key from here on.
  world.web.on(|call| {
    (call.caller_key == KEY && call.path != "/attachments")
      .then_some((StatusCode::FORBIDDEN, serde_json::Value::Null))
  });
  let before = world.web.calls().len();
  let (status, listed) = crate::support::answered(world.as_person("GET", "/projects", "4")).await;
  assert_eq!(status, StatusCode::OK, "{listed}");
  let asked = world.web.calls().split_off(before);
  assert!(!asked.is_empty());
  for pair in asked.chunks(2) {
    let sent: Vec<&str> = pair.iter().map(|call| call.caller_key.as_str()).collect();
    assert_eq!(sent, [KEY, ""], "{pair:?}");
  }

  let (status, found) =
    crate::support::answered(world.as_person("GET", "/sources/note/find?kind=note", "4")).await;
  assert_eq!(status, StatusCode::OK, "{found}");
  // A source is asked under the key alone: a refusal of it is not asked again.
  world.note.on(|_| Some((StatusCode::UNAUTHORIZED, serde_json::Value::Null)));
  let before = world.note.calls().len();
  crate::support::answered(world.as_person("GET", "/sources/note/find?kind=note", "4")).await;
  let sent: Vec<String> = world.note.calls().split_off(before).into_iter().map(|call| call.token).collect();
  assert_eq!(sent, [KEY]);
}
