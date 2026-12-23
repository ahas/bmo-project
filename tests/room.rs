//! The supervisors of a project's room (`docs/api.md`, 「What stands up with a project」): any supervisor brought in by
//! name by a member who may edit, the room's list and the choices read, a supervisor taken out by its owner or a
//! manager, and the room's own program and brief carried to the receiver beside them.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::{KEY, World};

/// A project of account 4 with account 3 a member who edits and account 2, unit 10's head, one who reads.
async fn shared(world: &World) -> String {
  let id = world.project("4", json!({ "name": "Launch" })).await;
  for (account, permission) in [("3", "edit"), ("2", "read")] {
    world.member(&id, "4", account, permission).await;
  }
  id
}

async fn bring(world: &World, id: &str, account: &str, supervisor: &str) -> (StatusCode, Value) {
  answered(
    world
      .as_person("POST", &format!("/projects/{id}/room/supervisors"), account)
      .json(&json!({ "supervisor": supervisor })),
  )
  .await
}

#[tokio::test]
async fn a_member_who_edits_brings_any_supervisor_and_one_who_reads_is_refused() {
  let world = World::start("room-bring").await;
  let id = shared(&world).await;

  let (status, body) = bring(&world, &id, "3", "u9").await;
  let (refused, _) = bring(&world, &id, "2", "team10").await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["supervisors"], json!(["u4", "u9"]));
  assert_eq!(refused, StatusCode::FORBIDDEN);
  let brought: Vec<Value> = world
    .receiver
    .calls_to("POST", "/rooms/77/supervisors")
    .into_iter()
    .map(|call| call.body)
    .collect();
  assert_eq!(brought, vec![json!({ "supervisor": "u9" })]);
}

#[tokio::test]
async fn a_name_the_receiver_does_not_know_is_not_found() {
  let world = World::start("room-unknown").await;
  let id = shared(&world).await;
  world
    .receiver
    .answer("POST", "/rooms/77/supervisors", 404, json!({ "code": "unknown-supervisor" }));

  let (status, body) = bring(&world, &id, "3", "nobody").await;

  assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
  assert_eq!(body["code"], "not-found");
}

#[tokio::test]
async fn the_room_keeps_its_own_program_and_is_handed_the_brief_as_it_is_made_and_as_a_supervisor_comes() {
  let world = World::start("room-program").await;
  let id = shared(&world).await;
  let programs = || world.receiver.calls_to("PUT", "/rooms/77/own-program");
  let briefs = || world.receiver.calls_to("PUT", "/rooms/77/brief");
  let made = (programs().len(), briefs().len());

  bring(&world, &id, "3", "u9").await;

  assert_eq!(made, (1, 1));
  assert_eq!(programs().len(), 2);
  assert!(programs().iter().all(|call| call.body == json!({ "ownProgram": true })));
  assert!(programs().iter().all(|call| call.token == KEY));
  let brief = &briefs()[1].body["brief"];
  assert!(
    brief.as_str().unwrap().starts_with(&format!("Goals of the project Launch ({id}):")),
    "{brief}"
  );
}

#[tokio::test]
async fn the_room_is_handed_anew_what_its_brief_is_built_from_and_nothing_else_sends_it() {
  let world = World::start("room-brief").await;
  let id = shared(&world).await;
  let briefs = || world.receiver.calls_to("PUT", "/rooms/77/brief");
  let changes = [
    (
      "PATCH",
      "",
      "4",
      json!({ "name": "Launch day" }),
      Some("Goals of the project Launch day"),
    ),
    ("POST", "/goals", "3", json!({ "title": "Open the doors" }), Some("Open the doors")),
    ("PUT", "/context", "3", json!({ "text": "We ship the shop.", "version": 0 }), None),
    ("POST", "/issues", "3", json!({ "title": "Checkout breaks" }), None),
    (
      "POST",
      "/todos",
      "3",
      json!({ "title": "T", "goalText": "B", "role": "coder", "model": "m" }),
      None,
    ),
  ];

  for (method, tail, account, body, carried) in changes {
    let before = briefs().len();
    let (status, answer) =
      answered(world.as_person(method, &format!("/projects/{id}{tail}"), account).json(&body)).await;
    assert!(status.is_success(), "{method} {tail}: {answer}");
    let handed = briefs();
    assert_eq!(handed.len(), before + usize::from(carried.is_some()), "{method} {tail}");
    if let Some(carried) = carried {
      let brief = handed.last().unwrap().body["brief"].as_str().unwrap().to_owned();
      assert!(brief.contains(carried), "{method} {tail}: {brief}");
    }
  }
}

#[tokio::test]
async fn a_receiver_that_refuses_the_program_and_the_brief_fails_no_supervisor_brought_in() {
  let world = World::start("room-refused").await;
  let id = shared(&world).await;
  world
    .receiver
    .answer("PUT", "/rooms/77/own-program", 404, json!({ "code": "no-route" }));
  world.receiver.answer("PUT", "/rooms/77/brief", 503, json!({}));

  let (status, body) = bring(&world, &id, "3", "u3").await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["supervisors"], json!(["u4", "u3"]));
}

#[tokio::test]
async fn the_room_lists_its_supervisors_with_whose_each_is_and_the_choices_hold_every_one() {
  let world = World::start("room-lists").await;
  let id = shared(&world).await;
  bring(&world, &id, "3", "team10").await;

  let (status, standing) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisors"), "2")).await;
  let (offered, choices) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisor-choices"), "3")).await;
  let (unoffered, _) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisor-choices"), "2")).await;

  assert_eq!(status, StatusCode::OK, "{standing}");
  // The reader heads unit 10, so the unit's supervisor is theirs to take out, and account 4's is not.
  assert_eq!(
    standing["items"],
    json!([
      { "name": "u4", "label": "Helper 4", "icon": "i-material-symbols-face-outline",
        "owner": { "kind": "person", "account": "4" }, "removable": false },
      { "name": "team10", "label": "Team helper", "icon": null,
        "owner": { "kind": "unit", "unit": "10", "name": "Development" }, "removable": true },
    ])
  );
  assert_eq!(offered, StatusCode::OK, "{choices}");
  let names: Vec<&str> = choices["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|one| one["name"].as_str().unwrap())
    .collect();
  assert_eq!(names, ["u2", "u3", "u4", "u9", "team10"]);
  assert_eq!(unoffered, StatusCode::FORBIDDEN);
  assert!(world.agency.calls_to("GET", "/supervisors").iter().all(|call| call.owner.is_empty()));
}

#[tokio::test]
async fn a_supervisor_is_taken_out_by_its_owner_or_a_manager_and_by_nobody_else() {
  let world = World::start("room-take-out").await;
  let id = shared(&world).await;
  bring(&world, &id, "3", "u3").await;
  bring(&world, &id, "3", "team10").await;
  bring(&world, &id, "3", "u9").await;
  let take_out = |name: &str, account: &str| {
    world.as_person("DELETE", &format!("/projects/{id}/room/supervisors/{name}"), account)
  };

  let (others, _) = answered(take_out("u4", "3")).await;
  let (own, _) = answered(take_out("u3", "3")).await;
  let (headed, _) = answered(take_out("team10", "2")).await;
  let (managed, body) = answered(take_out("u9", "4")).await;

  assert_eq!(others, StatusCode::FORBIDDEN);
  assert_eq!(own, StatusCode::OK);
  assert_eq!(headed, StatusCode::OK);
  assert_eq!(managed, StatusCode::OK, "{body}");
  assert_eq!(body["supervisors"], json!(["u4"]));
}

#[tokio::test]
async fn the_rooms_supervisors_are_not_listed_by_name_alone_where_agency_does_not_answer() {
  let world = World::start("room-agency-down").await;
  let id = shared(&world).await;
  world.agency.answer("GET", "/supervisors", 503, json!({}));

  let (status, body) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisors"), "2")).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
  assert_eq!(body["code"], "unreachable");
  assert!(body["error"].as_str().unwrap().contains("agency"), "{body}");
}

#[tokio::test]
async fn where_no_other_service_is_installed_a_project_leaves_nothing_for_it() {
  let world = World::start_without("pipeline-absent", &["pipeline"]).await;
  let id = world.project("4", json!({ "name": "Launch" })).await;

  answered(world.as_person("DELETE", &format!("/projects/{id}"), "4")).await;

  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}
