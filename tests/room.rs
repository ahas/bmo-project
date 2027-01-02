//! The supervisors of a project's room (`docs/api.md`, 「What stands up with a project」): any supervisor brought in by
//! name by a member who may edit, the room's list and the choices read, a supervisor taken out by its owner or a
//! manager, and the room's own program and brief carried to the receiver beside them.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::standin::Call;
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
    (
      "POST",
      "/tags",
      "4",
      json!({ "name": "Storefront", "color": "sky" }),
      Some("Storefront"),
    ),
    ("PUT", "/context", "3", json!({ "text": "We ship the shop.", "version": 0 }), None),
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
async fn the_room_lists_its_supervisors_with_whose_each_is_and_the_choices_hold_only_the_callers_own() {
  let world = World::start("room-lists").await;
  let id = shared(&world).await;
  bring(&world, &id, "3", "team10").await;

  let (status, standing) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisors"), "2")).await;
  let (offered, choices) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisor-choices"), "3")).await;
  let (administered, administrators) = answered(
    world
      .ran
      .call("GET", &format!("/projects/{id}/room/supervisor-choices"), crate::support::CONSOLE)
      .header("Owner-Key", "4")
      .header("Owner-Role", "administrator"),
  )
  .await;
  let (unoffered, _) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisor-choices"), "2")).await;

  assert_eq!(status, StatusCode::OK, "{standing}");
  // The reader heads unit 10, so the unit's supervisor is theirs to take out, and account 4's is not.
  assert_eq!(
    standing["items"],
    json!([
      { "name": "u4", "label": "Helper 4", "icon": "i-material-symbols-face-outline",
        "owner": { "kind": "person", "account": "4" }, "removable": false, "apart": [], "own": false, "resting": false },
      { "name": "team10", "label": "Team helper", "icon": null,
        "owner": { "kind": "unit", "unit": "10", "name": "Development" }, "removable": true, "apart": [], "own": false, "resting": false },
    ])
  );
  assert_eq!(offered, StatusCode::OK, "{choices}");
  assert_eq!(administered, StatusCode::OK, "{administrators}");
  let names = |choices: &Value| -> Vec<String> {
    choices["items"]
      .as_array()
      .unwrap()
      .iter()
      .map(|one| one["name"].as_str().unwrap().to_owned())
      .collect()
  };
  assert_eq!(names(&choices), ["u3"]);
  assert_eq!(names(&administrators), ["u4"]);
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

/// Where agency stands the settings of supervisor `name` in the room of the project made first.
fn kept(name: &str) -> String {
  format!("/own-room-settings/77/{name}")
}

fn settings_of(id: &str, name: &str) -> String {
  format!("/projects/{id}/room/supervisors/{name}/settings")
}

/// The calls agency was given on the room's settings.
fn settings_calls(world: &World) -> Vec<Call> {
  world
    .agency
    .calls()
    .into_iter()
    .filter(|call| call.path.starts_with("/own-room-settings/"))
    .collect()
}

#[tokio::test]
async fn a_rooms_settings_are_reached_by_a_managing_person_for_a_supervisor_standing_there() {
  let world = World::start("room-settings-who").await;
  let id = shared(&world).await;

  let (edits, _) = answered(world.as_person("GET", &settings_of(&id, "u4"), "3")).await;
  let (changes, _) = answered(
    world
      .as_person("PATCH", &settings_of(&id, "u4"), "3")
      .json(&json!({ "instructions": "Be brief." })),
  )
  .await;
  let (agents, _) = answered(world.as_agent("GET", &settings_of(&id, "u4"), "u4")).await;
  let (absent, body) = answered(world.as_person("DELETE", &settings_of(&id, "u9"), "4")).await;

  assert_eq!([edits, changes, agents], [StatusCode::FORBIDDEN; 3]);
  assert_eq!(absent, StatusCode::NOT_FOUND, "{body}");
  assert!(settings_calls(&world).is_empty());
}

#[tokio::test]
async fn a_managers_change_goes_to_the_room_and_supervisor_in_their_name() {
  let world = World::start("room-settings-change").await;
  let id = shared(&world).await;
  world.agency.answer("PATCH", &kept("u4"), 200, json!({ "supervisor": "u4" }));
  let change = json!({ "instructions": "Be brief.", "effort": null });

  let (status, body) = answered(world.as_person("PATCH", &settings_of(&id, "u4"), "4").json(&change)).await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body, json!({ "supervisor": "u4" }));
  let calls = settings_calls(&world);
  assert_eq!(calls.len(), 1);
  assert_eq!((calls[0].path.as_str(), calls[0].owner.as_str()), (kept("u4").as_str(), "4"));
  assert_eq!(calls[0].body, change);
}

#[tokio::test]
async fn a_refusal_of_agencys_is_answered_under_its_own_code() {
  let world = World::start("room-settings-refused").await;
  let id = shared(&world).await;
  world.agency.answer(
    "PATCH",
    &kept("u4"),
    409,
    json!({ "code": "road-not-supplied", "error": "No road." }),
  );

  let (status, body) =
    answered(world.as_person("PATCH", &settings_of(&id, "u4"), "4").json(&json!({ "model": "m" }))).await;

  assert_eq!(status, StatusCode::CONFLICT);
  assert_eq!(
    (body["code"].as_str(), body["error"].as_str()),
    (Some("road-not-supplied"), Some("No road."))
  );
}

#[tokio::test]
async fn a_supervisor_taken_out_loses_the_rooms_settings_by_the_beat_where_agency_first_fails() {
  let world = World::start("room-settings-out").await;
  let id = shared(&world).await;
  world.agency.answer("DELETE", &kept("u4"), 503, json!({}));

  let (status, _) =
    answered(world.as_person("DELETE", &format!("/projects/{id}/room/supervisors/u4"), "4")).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(world.pending_steps(&id), vec!["room-settings-remove".to_owned()]);
  world.agency.forget_last();
  world.beat().await;
  assert_eq!(world.agency.calls_to("DELETE", &kept("u4")).len(), 2);
  assert!(world.pending_steps(&id).is_empty());
}

#[tokio::test]
async fn a_supervisor_coming_in_anew_starts_from_its_own_settings_and_one_standing_keeps_them() {
  let world = World::start("room-settings-in").await;
  let id = shared(&world).await;

  bring(&world, &id, "3", "u4").await;
  bring(&world, &id, "3", "../77").await;
  assert!(settings_calls(&world).is_empty());

  world.agency.answer("DELETE", &kept("u9"), 503, json!({}));
  let (refused, _) = bring(&world, &id, "3", "u9").await;
  assert_eq!(refused, StatusCode::BAD_GATEWAY);
  assert!(
    world
      .receiver
      .calls_to("POST", "/rooms/77/supervisors")
      .iter()
      .all(|call| call.body["supervisor"] != "u9")
  );

  world.agency.forget_last();
  let (status, body) = bring(&world, &id, "3", "u9").await;
  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(world.agency.calls_to("DELETE", &kept("u9")).len(), 2);
}

#[tokio::test]
async fn the_list_says_what_each_supervisor_has_set_apart() {
  let world = World::start("room-settings-apart").await;
  let id = shared(&world).await;
  world.agency.answer(
    "GET",
    "/own-room-settings/77",
    200,
    json!({ "supervisors": [{ "supervisor": "u4", "apart": ["model", "skills"] }] }),
  );

  let (status, body) =
    answered(world.as_person("GET", &format!("/projects/{id}/room/supervisors"), "2")).await;

  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["items"][0]["apart"], json!(["model", "skills"]));
}
