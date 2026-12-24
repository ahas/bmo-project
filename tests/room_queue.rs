//! Agency's `room-queue` hook: the registration and what an item filed from a room is answered (`docs/api.md`,
//! 「The room-queue hook」).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::room_queue::register;
use bmo_project::upstream::Upstream;
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::keys::{KEY_AGENCY, KEY_WEB, served};
use crate::standin::Standin;
use crate::support::{CONSOLE, TOKEN, answered, done};
use crate::world::{KEY, World};

/// The bound on a wait for what is due at once.
const BOUND: Duration = Duration::from_secs(10);

fn filing(world: &World, room: i64, account: Value, repositories: Value) -> reqwest::RequestBuilder {
  let ask = json!({ "room": room, "account": account, "repository": null, "repositories": repositories });
  world
    .ran
    .call("POST", "/hooks/room-queue", TOKEN)
    .json(&json!({ "point": "room-queue", "ask": ask }))
}

async fn answer_to(request: reqwest::RequestBuilder) -> Value {
  let (status, body) = answered(request).await;
  assert_eq!(status, StatusCode::OK, "{body}");
  body["answer"].clone()
}

#[tokio::test]
async fn the_service_registers_its_route_at_agency_as_it_starts() {
  let world = World::start("room-queue-registered").await;

  let registered = timeout(BOUND, async {
    loop {
      if let Some(call) = world.agency.calls_to("PUT", "/hooks/room-queue").pop() {
        break call;
      }
      sleep(Duration::from_millis(5)).await;
    }
  })
  .await
  .expect("the registration is made");

  assert_eq!(registered.token, KEY);
  let url = format!("{}/hooks/room-queue", world.ran.address);
  assert_eq!(registered.body, json!({ "url": url, "token": TOKEN }));
}

#[tokio::test]
async fn the_registration_is_asked_again_until_agency_takes_it() {
  let agency = Standin::start().await;
  let asked = AtomicUsize::new(0);
  agency.on(move |_| {
    let status = match asked.fetch_add(1, Ordering::Relaxed) {
      0 => StatusCode::NOT_FOUND,
      1 => StatusCode::SERVICE_UNAVAILABLE,
      _ => StatusCode::OK,
    };
    Some((status, json!({})))
  });
  let upstream = Upstream::at("agency", &agency.address, "a").expect("a client");

  let registering = register(&upstream, "http://127.0.0.1:1", TOKEN, Duration::from_millis(1));
  timeout(BOUND, registering).await.expect("agency takes it");

  assert_eq!(agency.calls_to("PUT", "/hooks/room-queue").len(), 3);
}

#[tokio::test]
async fn the_registration_goes_under_the_units_key_and_once_more_under_the_token_where_that_is_refused() {
  let agency = Standin::start().await;
  agency.on(|call| {
    let status = if call.token == "key-project" { StatusCode::UNAUTHORIZED } else { StatusCode::OK };
    Some((status, json!({})))
  });
  let upstream = Upstream::at("agency", &agency.address, "a")
    .expect("a client")
    .under(Some("key-project".to_owned()));

  let registering = register(&upstream, "http://127.0.0.1:1", TOKEN, Duration::from_millis(1));
  timeout(BOUND, registering).await.expect("agency takes it");

  let sent: Vec<String> =
    agency.calls_to("PUT", "/hooks/room-queue").into_iter().map(|call| call.token).collect();
  assert_eq!(sent, ["key-project", "a"]);
}

#[tokio::test]
async fn a_live_projects_room_is_answered_the_projects_queue_and_scope() {
  let world = World::start("room-queue-placed").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  done(world.as_person("PUT", &format!("/projects/{id}/repositories/app"), "4")).await;

  let placed = answer_to(filing(&world, 77, json!(4), json!(["app"]))).await;

  assert_eq!(
    placed,
    json!({ "queueName": format!("project-{id}"), "scope": format!("project:{id}") })
  );
}

#[tokio::test]
async fn a_room_of_no_live_project_is_answered_null() {
  let world = World::start("room-queue-nowhere").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;

  assert_eq!(answer_to(filing(&world, 5, json!(4), json!([]))).await, Value::Null);

  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(answer_to(filing(&world, 77, json!(4), json!([]))).await, Value::Null);
}

#[tokio::test]
async fn a_linked_room_is_placed_and_listed_as_the_projects_own_while_it_is_live() {
  let world = World::start("room-queue-linked").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  let link = json!({ "programRoom": 77, "shared": true });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, link);
  let quiet = json!({ "accounts": [], "unknown": false, "carried": false });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, quiet);
  let listed = async || world.call("GET", "/projects?room=5", "4", Value::Null).await.1["items"].clone();

  let placed = answer_to(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
  assert_eq!(listed().await[0]["id"], json!(id));
  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(answer_to(filing(&world, 5, json!(4), json!([]))).await, Value::Null);
}

#[tokio::test]
async fn a_filing_whose_link_cannot_be_read_fails_the_call() {
  let world = World::start("room-queue-link-unread").await;
  world.receiver.answer("GET", "/rooms/5/program-room", 503, json!({}));

  let (status, body) = answered(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
}

#[tokio::test]
async fn an_account_without_edit_is_refused() {
  let world = World::start("room-queue-forbidden").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  world.member(&id, "4", "3", "read").await;

  for account in [json!(3), json!(9), Value::Null] {
    let refused = answer_to(filing(&world, 77, account.clone(), json!([]))).await;

    assert_eq!(refused["code"], "forbidden", "{account} {refused}");
    assert!(refused["error"].is_string() && refused["next"].is_string(), "{refused}");
  }
}

#[tokio::test]
async fn a_repository_outside_the_project_is_refused() {
  let world = World::start("room-queue-outside").await;
  world.project("4", json!({ "name": "Platform" })).await;

  let refused = answer_to(filing(&world, 77, json!(4), json!(["site"]))).await;

  assert_eq!(refused["code"], "not-in-project", "{refused}");
  assert_eq!(
    refused["next"],
    "Include it in the project with bmo/project_repository, then file again."
  );
}

#[tokio::test]
async fn a_filing_the_service_cannot_judge_fails_the_call() {
  let world = World::start("room-queue-unjudged").await;
  world.project("4", json!({ "name": "Platform" })).await;
  world.web.answer("GET", "/users/3/unit", 503, json!({}));

  let (status, body) = answered(filing(&world, 77, json!(3), json!([]))).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
}

#[tokio::test]
async fn agencys_key_asks_the_hook_and_no_other_units_does() {
  let (world, id, _) = served("room-queue-keyed").await;
  let ask = json!({ "ask": { "room": 77, "account": 2, "repository": null, "repositories": [] } });
  let asked = |key: &str| world.ran.call("POST", "/hooks/room-queue", key).json(&ask);

  let placed = answer_to(asked(KEY_AGENCY)).await;

  assert_eq!(
    placed,
    json!({ "queueName": format!("project-{id}"), "scope": format!("project:{id}") })
  );
  for request in [asked(KEY_WEB), asked(KEY_AGENCY).header("Holder-Name", "u2")] {
    let (status, body) = answered(request).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  }
}

#[tokio::test]
async fn the_hook_is_refused_to_the_console_and_to_a_holder_on_the_service_token() {
  let world = World::start("room-queue-caller").await;
  let ask = json!({ "ask": { "room": 77, "account": 4, "repository": null, "repositories": [] } });

  for request in [
    world.ran.call("POST", "/hooks/room-queue", CONSOLE),
    world.as_agent("POST", "/hooks/room-queue", "u4"),
  ] {
    let (status, body) = answered(request.json(&ask)).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  }
}

#[tokio::test]
async fn a_filing_from_a_shared_room_with_an_outsider_speaking_is_refused() {
  let world = World::start("room-queue-outsider").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  let link = json!({ "programRoom": 77, "shared": true });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, link);
  let spoken = json!({ "accounts": [4, 9], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, spoken);

  let refused = answer_to(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(refused["code"], "forbidden", "{refused}");
  assert!(refused["next"].as_str().unwrap_or_default().contains("project_todo"), "{refused}");

  // Asked with no round running, the room holds nobody's words.
  let quiet = json!({ "accounts": [], "unknown": false, "carried": false });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, quiet);
  let placed = answer_to(filing(&world, 5, json!(4), json!([]))).await;
  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
}
