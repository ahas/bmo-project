//! A project whose account bmo-web says is deleted passes to a head of the company, unless it was that account's
//! alone.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

/// bmo-web with company 1 headed by 4 and then 2, and the account 4 answered with `status` and `body`.
fn answering(world: &World, status: u16, body: Value) {
  world.web.answer(
    "GET",
    "/units/1",
    200,
    json!({
      "id": 1, "name": "Company", "company": { "id": 1 }, "path": [{ "id": 1 }], "children": [{ "id": 10 }],
      "heads": ["4", "2"], "members": [], "left": [], "concurrent": [],
    }),
  );
  world.web.answer("GET", "/users/4/unit", status, body);
}

fn gone(world: &World) {
  answering(world, 404, json!({ "code": "no-such-user" }));
}

fn people(world: &World, id: &str) -> Value {
  world.record(id).expect("the project is stated")["people"].clone()
}

fn person(account: i64, access: &str) -> Value {
  json!({ "account": account, "access": access })
}

#[tokio::test]
async fn a_deleted_account_s_shared_project_passes_to_a_head_who_can_delete_it() {
  let world = World::start("departed").await;
  let shared = world.project("4", json!({ "name": "Shared" })).await;
  world.member(&shared, "4", "3", "edit").await;
  let joined = world.project("4", json!({ "name": "Joined" })).await;
  world
    .call("PUT", &format!("/projects/{joined}/units/11"), "4", json!({ "permission": "read" }))
    .await;
  let kept = world.project("2", json!({ "name": "Kept" })).await;
  world.member(&kept, "2", "4", "edit").await;

  gone(&world);
  // The receiver takes no change of a room's accounts made by a deleted account.
  world.receiver.on(|call| {
    (call.path.starts_with("/rooms/77/accounts") && call.body["by"] == 4)
      .then_some((StatusCode::FORBIDDEN, json!({ "code": "private-room" })))
  });
  world.beat().await;

  assert!(!world.pending_steps(&shared).contains(&"members".to_owned()));
  assert_eq!(people(&world, &shared), json!([person(2, "owner"), person(3, "edit")]));
  assert_eq!(people(&world, &joined)[0], person(2, "owner"));
  assert_eq!(people(&world, &kept), json!([person(2, "owner")]));
  let added = world.receiver.calls_to("POST", "/rooms/77/accounts");
  assert!(added.iter().any(|call| call.body["accounts"] == json!([2])), "{added:?}");
  let (deleted, said) = answered(world.as_person("DELETE", &format!("/projects/{shared}"), "2")).await;
  assert_eq!(deleted, StatusCode::NO_CONTENT, "{said}");
}

#[tokio::test]
async fn a_project_that_was_the_deleted_account_s_alone_is_opened_to_nobody() {
  let world = World::start("departed-alone").await;
  let alone = world.project("4", json!({ "name": "Alone" })).await;
  world.member(&alone, "4", "3", "edit").await;

  gone(&world);
  world.web.answer("GET", "/users/3/unit", 404, json!({ "code": "no-such-user" }));
  // Nothing can be asked of the room in a deleted account's name.
  world.receiver.on(|call| {
    (call.path.starts_with("/rooms/77/accounts") && call.body["by"] == 4)
      .then_some((StatusCode::FORBIDDEN, json!({ "code": "private-room" })))
  });
  world.beat().await;
  assert!(!world.pending_steps(&alone).contains(&"members".to_owned()));

  let (status, _) = answered(world.as_person("GET", &format!("/projects/{alone}"), "2")).await;
  assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_account_bmo_web_has_not_called_gone_keeps_its_project_until_it_does() {
  let world = World::start("departed-unknown").await;
  let id = world.project("4", json!({ "name": "Waits" })).await;
  world.member(&id, "4", "3", "edit").await;
  let before = people(&world, &id);
  // Company 1 has no head here, so there is nobody to take it.
  world.web.answer("GET", "/users/4/unit", 404, json!({ "code": "no-such-user" }));
  world.beat().await;
  assert_eq!(people(&world, &id), before);

  for (status, body) in [(404, json!({ "code": "not-found" })), (500, Value::Null)] {
    answering(&world, status, body);
    world.beat().await;
    assert_eq!(people(&world, &id), before, "{status}");
  }

  gone(&world);
  world.beat().await;
  assert_eq!(people(&world, &id), json!([person(2, "owner"), person(3, "edit")]));
}
