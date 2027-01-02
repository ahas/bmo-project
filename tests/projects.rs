//! Projects, who is in them and what stands up with them (`docs/api.md`, 「Projects」, 「Members and units」).

use axum::body::Body;
use axum::extract::{FromRequest, Multipart, Request};
use axum::http::StatusCode;
use bmo_project::store::STEPS;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::standin::Call;
use crate::support::{BOUND, Scratch, answered};
use crate::world::{KEY, World, seat};

#[tokio::test]
async fn a_person_makes_a_project_and_its_room_stands_up_with_them_in_it() {
  let world = World::start("make").await;

  let (status, made) = answered(
    world
      .as_person("POST", "/projects", "4")
      .json(&json!({ "name": "Launch", "description": "Ship it" })),
  )
  .await;

  assert_eq!(status, StatusCode::CREATED, "{made}");
  assert_eq!(made["owner"], json!({ "kind": "person", "account": "4" }));
  assert_eq!(made["access"], "owner");
  assert_eq!(made["room"], "77");
  assert_eq!(made["standing"], json!({ "room": "ready", "queue": "ready", "members": "ready" }));
  let id = made["id"].as_str().unwrap();
  assert_eq!(made["queue"], format!("project-{id}"));
  let color = made["color"].as_str().expect("the project holds a colour");
  assert!(bmo_project::projects::COLORS.contains(&color), "{color}");
  let renamed = world
    .as_person("PATCH", &format!("/projects/{id}"), "4")
    .json(&json!({ "name": "Renamed" }));
  assert_eq!(answered(renamed).await.1["color"], color, "a new name leaves the colour");
  let rooms = world.receiver.calls_to("POST", "/rooms");
  assert_eq!(rooms.len(), 1);
  assert_eq!(rooms[0].body["title"], "Launch");
  assert_eq!(rooms[0].body["supervisors"], json!(["u4"]));
  assert_eq!(rooms[0].body["openedBy"], 4);
  assert_eq!(rooms[0].body["listed"], false);
  assert_eq!(rooms[0].token, KEY);
  let unlisted = world.receiver.calls_to("PUT", "/rooms/77/listed");
  assert_eq!(unlisted.len(), 1);
  assert_eq!(unlisted[0].body, json!({ "listed": false }));
  let held = world.receiver.calls_to("PUT", "/rooms/77/holder");
  assert_eq!(held.len(), 1);
  assert_eq!(held[0].body, json!({ "holder": "project" }));
  assert!(world.web.calls().iter().all(|call| call.token == "web.token-value"));
}

#[tokio::test]
async fn a_project_s_scope_is_bound_to_its_room_and_the_beat_binds_one_bmo_job_did_not_take() {
  let world = World::start("scope-room").await;
  world.job.on(|call| {
    call
      .path
      .starts_with("/scopes/")
      .then_some((StatusCode::NOT_FOUND, serde_json::Value::Null))
  });

  let id = world.project("4", json!({ "name": "Launch" })).await;
  let path = format!("/scopes/project:{id}/room");
  assert!(world.pending_steps(&id).contains(&"scope-room".to_owned()));
  world.job.forget_last();
  let before = world.job.calls_to("PUT", &path).len();
  world.beat().await;

  let bound = world.job.calls_to("PUT", &path);
  assert_eq!(bound.len(), before + 1);
  assert_eq!(bound.last().unwrap().body, json!({ "roomId": 77 }));
  assert!(!world.pending_steps(&id).contains(&"scope-room".to_owned()));
}

#[tokio::test]
async fn a_room_the_receiver_does_not_make_stands_pending() {
  let world = World::start("pending-room").await;
  world.receiver.answer("POST", "/rooms", 503, json!({}));

  let (status, made) =
    answered(world.as_person("POST", "/projects", "4").json(&json!({ "name": "Launch" }))).await;

  assert_eq!(status, StatusCode::CREATED);
  assert!(made["room"].is_null());
  assert_eq!(made["standing"]["room"], "pending");

  world.receiver.forget_last();
  world.beat().await;
  let id = made["id"].as_str().unwrap();
  let (_, after) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  assert_eq!(after["room"], "77");
  assert_eq!(after["standing"]["room"], "ready");
}

#[tokio::test]
async fn a_room_the_receiver_does_not_unlist_stands_ready_and_the_beat_unlists_it() {
  let world = World::start("unlisted-room").await;
  world.receiver.answer("PUT", "/rooms/77/listed", 404, json!({ "code": "no-route" }));

  let (status, made) =
    answered(world.as_person("POST", "/projects", "4").json(&json!({ "name": "Launch" }))).await;

  assert_eq!(status, StatusCode::CREATED, "{made}");
  assert_eq!(made["standing"]["room"], "ready");

  world.receiver.forget_last();
  world.beat().await;
  world.beat().await;
  let unlisted = world.receiver.calls_to("PUT", "/rooms/77/listed");
  assert_eq!(unlisted.len(), 2, "the beat tries again until the receiver takes it, then stops");
}

#[tokio::test]
async fn a_project_is_not_told_to_one_outside_it() {
  let world = World::start("outside").await;
  let id = world.project("4", json!({ "name": "Private" })).await;

  let (inside, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  let (colleague, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "3")).await;
  let (stranger, body) = answered(world.as_person("GET", &format!("/projects/{id}"), "9")).await;

  assert_eq!(inside, StatusCode::OK);
  assert_eq!(colleague, StatusCode::NOT_FOUND);
  assert_eq!(stranger, StatusCode::NOT_FOUND);
  assert_eq!(body["code"], "not-found");
}

#[tokio::test]
async fn a_joined_unit_reaches_its_members_and_those_below_it() {
  let world = World::start("joined").await;
  let id = world.project("4", json!({ "name": "Shared" })).await;

  let (status, _) = answered(
    world
      .as_person("PUT", &format!("/projects/{id}/units/10"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  assert_eq!(status, StatusCode::OK);

  let (below, read) = answered(world.as_person("GET", &format!("/projects/{id}"), "3")).await;
  let (post, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "5")).await;
  assert_eq!(below, StatusCode::OK);
  assert_eq!(read["access"], "read");
  assert_eq!(post, StatusCode::OK);

  let (_, members) = answered(world.as_person("GET", &format!("/projects/{id}/members"), "4")).await;
  let accounts: Vec<&str> = members["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|m| m["account"].as_str().unwrap())
    .collect();
  assert_eq!(accounts, vec!["2", "3", "4", "5"]);
  let added = world.receiver.calls_to("POST", "/rooms/77/accounts");
  assert!(!added.is_empty());
  assert_eq!(added.last().unwrap().body["by"], 4);
}

#[tokio::test]
async fn a_permission_set_for_one_person_stands_over_their_unit() {
  let world = World::start("own-over-unit").await;
  let id = world.project("4", json!({ "name": "Shared" })).await;
  answered(
    world
      .as_person("PUT", &format!("/projects/{id}/units/10"), "4")
      .json(&json!({ "permission": "edit" })),
  )
  .await;

  world.member(&id, "4", "3", "none").await;
  world.member(&id, "4", "2", "manage").await;

  let (out, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "3")).await;
  let (_, raised) = answered(world.as_person("GET", &format!("/projects/{id}"), "2")).await;
  assert_eq!(out, StatusCode::NOT_FOUND);
  assert_eq!(raised["access"], "manage");
  let taken_out = world.receiver.calls_to("DELETE", "/rooms/77/accounts/3");
  assert_eq!(taken_out.len(), 1);
}

#[tokio::test]
async fn the_owner_of_a_persons_project_keeps_owner_and_outsiders_are_refused() {
  let world = World::start("owner-kept").await;
  let id = world.project("4", json!({ "name": "Mine" })).await;

  let (lowered, body) = answered(
    world
      .as_person("PUT", &format!("/projects/{id}/members/4"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  let (outsider, other) = answered(
    world
      .as_person("PUT", &format!("/projects/{id}/members/9"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  let (unit, _) = answered(
    world
      .as_person("PUT", &format!("/projects/{id}/units/20"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;

  assert_eq!(lowered, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "owner");
  assert_eq!(outsider, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(other["code"], "other-company");
  assert_eq!(unit, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_units_project_is_owned_by_the_heads_above_and_its_unit_stays_in() {
  let world = World::start("unit-project").await;
  let id = world.project("3", json!({ "name": "Platform work", "unit": "11" })).await;

  let (_, made) = answered(world.as_person("GET", &format!("/projects/{id}"), "3")).await;
  let (_, head) = answered(world.as_person("GET", &format!("/projects/{id}"), "2")).await;
  let (stranger, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  let (out, body) = answered(world.as_person("DELETE", &format!("/projects/{id}/units/11"), "2")).await;

  assert_eq!(made["owner"], json!({ "kind": "unit", "unit": "11" }));
  assert_eq!(made["access"], "edit");
  assert_eq!(head["access"], "owner");
  assert_eq!(stranger, StatusCode::NOT_FOUND);
  assert_eq!(out, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "owning-unit");
}

#[tokio::test]
async fn only_a_member_of_a_unit_makes_its_project() {
  let world = World::start("unit-maker").await;

  let (refused, body) = answered(
    world
      .as_person("POST", "/projects", "4")
      .json(&json!({ "name": "Not mine", "unit": "11" })),
  )
  .await;
  let (elsewhere, _) =
    answered(world.as_person("POST", "/projects", "4").json(&json!({ "name": "Far", "unit": "20" }))).await;

  assert_eq!(refused, StatusCode::FORBIDDEN, "{body}");
  assert_eq!(elsewhere, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_reader_cannot_rename_and_says_who_may() {
  let world = World::start("rename").await;
  let id = world.project("4", json!({ "name": "Old" })).await;
  world.member(&id, "4", "2", "read").await;

  let (refused, body) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}"), "2")
      .json(&json!({ "name": "New" })),
  )
  .await;
  let (renamed, changed) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}"), "4")
      .json(&json!({ "name": "New" })),
  )
  .await;

  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert!(body["whoMay"].as_str().unwrap().contains("manage"));
  assert_eq!(renamed, StatusCode::OK);
  assert_eq!(changed["name"], "New");
  assert_eq!(world.receiver.calls_to("PUT", "/rooms/77/title")[0].body["title"], "New");
}

#[tokio::test]
async fn archiving_rests_the_room_queue_and_workers_and_refuses_writes() {
  let world = World::start("archive").await;
  let id = world.project("4", json!({ "name": "Done soon" })).await;
  answered(
    world
      .as_person("POST", &format!("/projects/{id}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;

  let (status, archived) = answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  let (refused, body) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}"), "4")
      .json(&json!({ "name": "Again" })),
  )
  .await;

  assert_eq!(status, StatusCode::OK);
  assert!(archived["archivedAt"].is_number());
  let archived_room = &world.receiver.calls_to("PUT", "/rooms/77/archive")[0];
  assert_eq!(archived_room.body["archived"], true);
  assert!(archived_room.path.ends_with("?by=4"), "{}", archived_room.path);
  assert_eq!(world.job.calls_to("PATCH", &format!("/queues/project-{id}"))[0].body["state"], "paused");
  assert_eq!(world.agency.calls_to("PATCH", "/role-agents/coder-4-new")[0].body["enabled"], false);
  assert_eq!(refused, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "archived");

  let (restored, _) = answered(world.as_person("POST", &format!("/projects/{id}/restore"), "4")).await;
  assert_eq!(restored, StatusCode::OK);
  assert_eq!(world.agency.calls_to("PATCH", "/role-agents/coder-4-new")[1].body["enabled"], true);
}

/// A restore switches on every worker but passes over a copy whose source's place use has gone off (agency refuses
/// it 409 `place-use-off`), leaving that copy off and switching the rest on, with `workers-on` holding (docs/api.md,
/// 「Workers」).
#[tokio::test]
async fn restoring_leaves_a_copy_whose_source_s_place_use_is_off_off_and_switches_the_rest_on() {
  let world = World::start("restore-place-use").await;
  // The source seat is named first so its copy sorts before the declared worker, and the loop must reach past it.
  world.agents.lock().unwrap().push(seat("aaa-u4", "coder", 4));
  let id = world.project("4", json!({ "name": "Restore" })).await;
  world.beat().await;
  answered(
    world
      .as_person("POST", &format!("/projects/{id}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;
  let copy = format!("aaa-u4-project-{id}");

  answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;

  // The member turns their seat's place use off; agency had switched the existing copy off with it.
  {
    let mut held = world.agents.lock().unwrap();
    for agent in held.iter_mut() {
      if agent["name"] == "aaa-u4" {
        agent["placeUse"] = json!(false);
      }
      if agent["name"] == copy {
        agent["enabled"] = json!(false);
      }
    }
  }

  let (restored, _) = answered(world.as_person("POST", &format!("/projects/{id}/restore"), "4")).await;
  assert_eq!(restored, StatusCode::OK);

  let held = world.agents.lock().unwrap();
  let enabled_of =
    |name: &str| held.iter().find(|agent| agent["name"] == name).map(|agent| agent["enabled"].clone());
  assert_eq!(
    enabled_of(&copy),
    Some(json!(false)),
    "the copy whose source's place use is off stays off"
  );
  assert_eq!(enabled_of("coder-4-new"), Some(json!(true)), "and the worker after it is switched on");
  drop(held);
  assert!(
    !world.pending_steps(&id).contains(&"workers-on".to_owned()),
    "the refusal is a skip, not a failure: {:?}",
    world.pending_steps(&id)
  );
}

#[tokio::test]
async fn a_project_is_deleted_whatever_it_holds_and_its_jobs_items_and_room_end_with_it() {
  let world = World::start("delete").await;
  let id = world.project("4", json!({ "name": "Full" })).await;
  let item = json!({ "source": "note", "kind": "note", "ref": "n1" });
  let (linked, _) =
    answered(world.as_person("POST", &format!("/projects/{id}/items"), "4").json(&item)).await;
  assert_eq!(linked, StatusCode::CREATED);
  let todo = json!({ "title": "Fix it", "goalText": "The leak.", "role": "coder" });
  let (raised, _) =
    answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&todo)).await;
  assert_eq!(raised, StatusCode::CREATED);
  world.jobs.lock().unwrap().extend([
    json!({ "id": 9, "itemId": 501, "state": "running" }),
    json!({ "id": 10, "itemId": 999, "state": "running" }),
  ]);

  let (deleted, body) = answered(world.as_person("DELETE", &format!("/projects/{id}"), "4")).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT, "{body}");
  let (gone, _) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  assert_eq!(gone, StatusCode::NOT_FOUND);
  let stopped = world.agency.calls_to("PATCH", "/jobs/9");
  assert_eq!(stopped.len(), 1);
  assert_eq!(stopped[0].body["state"], "stopped");
  assert!(world.agency.calls_to("PATCH", "/jobs/10").is_empty(), "another queue's job runs on");
  assert_eq!(world.items.lock().unwrap()[0]["state"], "dropped");
  let removed = world.receiver.calls_to("DELETE", "/rooms/77");
  assert_eq!(removed.len(), 1);
  assert_eq!(removed[0].path, "/rooms/77?holder=project");
  assert_eq!(world.pipeline.calls_to("DELETE", &format!("/owned-pipelines/project:{id}")).len(), 1);
  assert_eq!(world.web.calls_to("DELETE", &format!("/owners/project:{id}")).len(), 1);
  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}

#[tokio::test]
async fn what_a_project_owns_elsewhere_outlives_its_archive_and_handover_and_goes_with_it_alone() {
  let world = World::start("owned-removal").await;
  let id = world.project("4", json!({ "name": "Kept" })).await;
  let pipelines = format!("/owned-pipelines/project:{id}");
  let record = format!("/owners/project:{id}");
  let member = format!("/projects/{id}/members/3");
  answered(world.as_person("PUT", &member, "4").json(&json!({ "permission": "manage" }))).await;
  let at = |tail: &str| format!("/projects/{id}/{tail}");
  let (handed, said) =
    answered(world.as_person("POST", &at("handover"), "4").json(&json!({ "to": "3" }))).await;
  assert!(handed.is_success(), "{said}");
  answered(world.as_person("POST", &at("archive"), "3")).await;
  let removals = || {
    (
      world.pipeline.calls_to("DELETE", &pipelines).len(),
      world.web.calls_to("DELETE", &record).len(),
    )
  };
  assert_eq!(removals(), (0, 0));

  // A pipeline a job still runs stays, and the step is taken again.
  world.pipeline.answer("DELETE", &pipelines, 409, json!({ "code": "pipeline-in-use" }));
  let (deleted, _) = answered(world.as_person("DELETE", &format!("/projects/{id}"), "3")).await;
  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(world.pending_steps(&id), vec!["pipelines-remove".to_owned()]);

  world.pipeline.forget_last();
  answered(world.ran.call("POST", "/beats", crate::support::TOKEN)).await;

  assert_eq!(removals(), (2, 1));
  assert!(world.pending_steps(&id).is_empty());
}

#[tokio::test]
async fn a_room_the_receiver_does_not_remove_is_removed_by_the_beat() {
  let world = World::start("unremoved-room").await;
  let id = world.project("4", json!({ "name": "Gone" })).await;
  world.receiver.answer("DELETE", "/rooms/77", 409, json!({ "code": "room-busy" }));
  let (deleted, _) = answered(world.as_person("DELETE", &format!("/projects/{id}"), "4")).await;
  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(world.pending_steps(&id), vec!["room-remove".to_owned()]);

  world.receiver.forget_last();
  world.beat().await;

  assert_eq!(world.receiver.calls_to("DELETE", "/rooms/77").len(), 2);
  assert!(world.pending_steps(&id).is_empty());
}

#[tokio::test]
async fn a_deleted_projects_goals_are_deleted_in_bmo_job() {
  let world = World::start("goals-gone").await;
  let id = world.project("4", json!({ "name": "Gone" })).await;
  let kept = world.project("4", json!({ "name": "Kept" })).await;
  for project in [&id, &kept] {
    let goals = format!("/projects/{project}/goals");
    answered(world.as_person("POST", &goals, "4").json(&json!({ "title": "Ship" }))).await;
  }

  let (deleted, _) = answered(world.as_person("DELETE", &format!("/projects/{id}"), "4")).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT);
  let left = world.goals.lock().unwrap();
  assert_eq!(left.len(), 1);
  assert_eq!(left[0]["scope"], format!("project:{kept}"));
}

#[tokio::test]
async fn a_deleted_projects_room_settings_are_removed_by_the_beat_where_agency_first_fails() {
  let world = World::start("unremoved-settings").await;
  let id = world.project("4", json!({ "name": "Gone" })).await;
  world.agency.answer("DELETE", "/own-room-settings/77", 503, json!({}));

  let (deleted, _) = answered(world.as_person("DELETE", &format!("/projects/{id}"), "4")).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(world.pending_steps(&id), vec!["room-settings-remove".to_owned()]);
  world.agency.forget_last();
  world.beat().await;
  assert_eq!(world.agency.calls_to("DELETE", "/own-room-settings/77").len(), 2);
  assert!(world.pending_steps(&id).is_empty());
}

#[tokio::test]
async fn the_sidebar_count_names_the_rooms_of_the_readers_live_projects() {
  let world = World::start("rooms").await;
  let own = world.project("4", json!({ "name": "Own" })).await;
  let gone = world.project("4", json!({ "name": "Gone" })).await;
  world.project("2", json!({ "name": "Hidden" })).await;
  let put_away = world.project("4", json!({ "name": "Put away" })).await;
  let marking = json!({ "pinned": false, "hidden": true });
  world.call("PUT", &format!("/projects/{put_away}/marks"), "4", marking).await;
  answered(world.as_person("POST", &format!("/projects/{gone}/archive"), "4")).await;
  let (_, held) = answered(world.as_person("GET", &format!("/projects/{own}"), "4")).await;

  let (status, counted) = answered(world.as_person("GET", "/projects/rooms", "4")).await;

  assert_eq!(status, StatusCode::OK, "{counted}");
  assert_eq!(counted, json!({ "unread": 0, "rooms": [held["room"]] }));
  let (_, all) = answered(world.as_person("GET", "/projects", "4")).await;
  assert!(
    all["items"]
      .as_array()
      .unwrap()
      .iter()
      .any(|project| project["id"] == put_away.as_str())
  );
}

#[tokio::test]
async fn a_projects_own_room_names_its_screen_to_its_readers_alone() {
  let world = World::start("room-place").await;
  let shown = world.project("4", json!({ "name": "Shown" })).await;
  let hidden = world.project("4", json!({ "name": "Hidden" })).await;
  let archived = world.project("4", json!({ "name": "Archived" })).await;
  let theirs = world.project("2", json!({ "name": "Theirs" })).await;
  let marking = json!({ "pinned": false, "hidden": true });
  world.call("PUT", &format!("/projects/{hidden}/marks"), "4", marking).await;
  let mut rooms = Vec::new();
  for (id, owner) in [(&shown, "4"), (&hidden, "4"), (&archived, "4"), (&theirs, "2")] {
    let (_, held) = answered(world.as_person("GET", &format!("/projects/{id}"), owner)).await;
    rooms.push(held["room"].as_str().unwrap().to_owned());
  }
  answered(world.as_person("POST", &format!("/projects/{archived}/archive"), "4")).await;
  let asked = [
    (&rooms[0], json!(format!("/project/{shown}"))),
    (&rooms[1], json!(format!("/project/{hidden}"))),
    (&rooms[2], json!(format!("/project/{archived}"))),
    (&rooms[3], Value::Null),
    (&"404".to_owned(), Value::Null),
  ];

  for (room, place) in asked {
    let (status, answer) =
      answered(world.as_person("GET", &format!("/projects/rooms?room={room}"), "4")).await;

    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer, json!({ "place": place }), "room {room}");
  }
}

#[tokio::test]
async fn a_readers_marks_are_their_own_and_change_nothing_of_the_project() {
  let world = World::start("marks").await;
  let id = world.project("4", json!({ "name": "Shop" })).await;
  world.member(&id, "4", "2", "read").await;
  let path = format!("/projects/{id}/marks");
  let (_, before) = world.call("GET", &format!("/projects/{id}"), "4", Value::Null).await;
  let marking = json!({ "pinned": true, "hidden": false });
  let mine = json!({ "project": id, "pinned": true, "hidden": false, "position": 1.0 });

  let (status, marked) = world.call("PUT", &path, "2", marking.clone()).await;

  assert_eq!((status, &marked), (StatusCode::OK, &mine));
  let (_, held) = world.call("GET", "/projects/marks", "2", Value::Null).await;
  assert_eq!(held, json!({ "items": [mine], "more": false }));
  let (_, others) = world.call("GET", "/projects/marks", "4", Value::Null).await;
  assert_eq!(others["items"], json!([]));
  let (_, after) = world.call("GET", &format!("/projects/{id}"), "4", Value::Null).await;
  assert_eq!(after["changedAt"], before["changedAt"]);
  let (outsider, _) = world.call("PUT", &path, "9", marking.clone()).await;
  assert_eq!(outsider, StatusCode::NOT_FOUND);

  world.call("POST", &format!("/projects/{id}/archive"), "4", Value::Null).await;
  let (archived, body) = world.call("PUT", &path, "2", marking).await;
  assert_eq!(archived, StatusCode::OK, "{body}");
  world.call("PUT", &path, "2", json!({ "pinned": false, "hidden": false })).await;
  let (_, cleared) = world.call("GET", "/projects/marks", "2", Value::Null).await;
  assert_eq!(cleared["items"], json!([]));
}

#[tokio::test]
async fn a_readers_pins_keep_the_order_the_reader_gave_them() {
  let world = World::start("pin-order").await;
  let mut ids = Vec::new();
  for name in ["A", "B", "C"] {
    let id = world.project("4", json!({ "name": name })).await;
    world.member(&id, "4", "2", "read").await;
    ids.push(id);
  }
  let mark = async |account: &str, id: &str, marking: Value| {
    let (status, marked) = world.call("PUT", &format!("/projects/{id}/marks"), account, marking).await;
    assert_eq!(status, StatusCode::OK, "{marked}");
    marked["position"].clone()
  };
  let pin = json!({ "pinned": true, "hidden": false });

  assert_eq!(mark("4", &ids[2], pin.clone()).await, json!(1.0));
  assert_eq!(mark("2", &ids[0], pin.clone()).await, json!(1.0));
  assert_eq!(mark("2", &ids[1], pin.clone()).await, json!(2.0));
  let moved = json!({ "pinned": true, "hidden": false, "position": 0.5 });
  assert_eq!(mark("2", &ids[1], moved).await, json!(0.5));
  assert_eq!(mark("2", &ids[1], json!({ "pinned": true, "hidden": true })).await, json!(0.5));
  let (_, held) = world.call("GET", "/projects/marks", "2", Value::Null).await;
  let kept = held["items"].as_array().unwrap().iter().find(|mark| mark["project"] == ids[1].as_str());
  assert_eq!(kept.unwrap()["position"], json!(0.5));
  let (_, others) = world.call("GET", "/projects/marks", "4", Value::Null).await;
  assert_eq!(others["items"][0]["position"], json!(1.0));

  let unpinned = json!({ "pinned": false, "hidden": true, "position": 7.0 });
  assert_eq!(mark("2", &ids[1], unpinned).await, Value::Null);
  assert_eq!(mark("2", &ids[1], pin).await, json!(2.0));
}

#[tokio::test]
async fn the_list_holds_what_the_reader_reads_by_group() {
  let world = World::start("list").await;
  world.project("4", json!({ "name": "Own" })).await;
  let other = world.project("2", json!({ "name": "Theirs" })).await;
  world.member(&other, "2", "4", "edit").await;
  world.project("2", json!({ "name": "Hidden" })).await;

  let (_, all) = answered(world.as_person("GET", "/projects", "4")).await;
  let (_, mine) = answered(world.as_person("GET", "/projects?group=own", "4")).await;
  let (_, member) = answered(world.as_person("GET", "/projects?group=member", "4")).await;

  let names = |page: &serde_json::Value| -> Vec<String> {
    page["items"]
      .as_array()
      .unwrap()
      .iter()
      .map(|p| p["name"].as_str().unwrap().to_owned())
      .collect()
  };
  assert_eq!(names(&all), vec!["Theirs", "Own"]);
  assert_eq!(names(&mine), vec!["Own"]);
  assert_eq!(names(&member), vec!["Theirs"]);
}

#[tokio::test]
async fn an_agent_acts_for_the_account_its_holder_is_filed_under() {
  let world = World::start("holder").await;
  let id = world.project("4", json!({ "name": "Agent's" })).await;

  let (status, read) = answered(world.as_agent("GET", &format!("/projects/{id}"), "u4")).await;
  let (other, _) = answered(world.as_agent("GET", &format!("/projects/{id}"), "u3")).await;
  let (unknown, body) = answered(world.as_agent("GET", &format!("/projects/{id}"), "nobody")).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(read["access"], "owner");
  assert_eq!(other, StatusCode::NOT_FOUND);
  assert_eq!(unknown, StatusCode::FORBIDDEN, "{body}");
}

#[tokio::test]
async fn the_room_finds_its_project() {
  let world = World::start("room-find").await;
  let id = world.project("4", json!({ "name": "Roomed" })).await;

  let (_, found) = answered(world.as_person("GET", "/projects?room=77", "4")).await;

  assert_eq!(found["items"][0]["id"], id);
}

#[tokio::test]
async fn the_administrator_reads_every_project_and_changes_none_of_anothers() {
  let world = World::start("administrator").await;
  let id = world.project("4", json!({ "name": "Someone's" })).await;
  let admin = |method: &str, path: &str| {
    world
      .ran
      .call(method, path, crate::support::CONSOLE)
      .header("Owner-Key", "9")
      .header("Owner-Role", "administrator")
  };

  let (read, body) = answered(admin("GET", &format!("/projects/{id}"))).await;
  let (brought, _) = answered(
    admin("POST", &format!("/projects/{id}/room/supervisors")).json(&json!({ "supervisor": "u9" })),
  )
  .await;
  let (rename, _) =
    answered(admin("PATCH", &format!("/projects/{id}")).json(&json!({ "name": "Mine now" }))).await;

  assert_eq!(read, StatusCode::OK);
  assert_eq!(body["access"], "read");
  assert_eq!(brought, StatusCode::FORBIDDEN);
  assert_eq!(rename, StatusCode::FORBIDDEN);
  assert!(world.receiver.calls_to("POST", "/rooms/77/supervisors").is_empty());
}

#[tokio::test]
async fn an_answer_of_bmo_web_it_cannot_read_takes_nobody_out() {
  let world = World::start("unreadable-web").await;
  let id = world.project("4", json!({ "name": "Shared" })).await;
  answered(
    world
      .as_person("PUT", &format!("/projects/{id}/units/10"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  world.web.answer("GET", "/units/10", 200, json!({ "id": 10 }));
  world.web.answer("GET", "/units/11", 200, json!({ "id": 11 }));

  world.beat().await;

  assert!(
    world.receiver.calls().iter().all(|call| call.method != "DELETE"),
    "a member was taken out"
  );
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n a picture";

/// A call putting `bytes` as the picture of `id`.
fn put_picture(world: &World, id: &str, account: &str, bytes: Vec<u8>) -> reqwest::RequestBuilder {
  world.as_person("PUT", &format!("/projects/{id}/picture"), account).body(bytes)
}

#[tokio::test]
async fn a_put_picture_is_answered_as_it_was_read_and_is_taken_away_again() {
  let world = World::start("picture").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  let path = format!("/projects/{id}/picture");

  for (bytes, kind) in [
    (PNG, "image/png"),
    (b"\xff\xd8\xff\xe0 a picture".as_slice(), "image/jpeg"),
    (b"GIF89a a picture".as_slice(), "image/gif"),
    (b"RIFF\x10\0\0\0WEBPVP8 a picture".as_slice(), "image/webp"),
  ] {
    let (status, put) = answered(put_picture(&world, &id, "4", bytes.to_vec())).await;
    assert_eq!(status, StatusCode::OK, "{put}");
    assert!(put["pictureAt"].is_number());

    let got = world.as_person("GET", &path, "4").send().await.expect("the service answered");
    assert_eq!(got.status(), StatusCode::OK);
    assert_eq!(got.headers()["content-type"], kind);
    assert_eq!(got.headers()["x-content-type-options"], "nosniff");
    assert_eq!(got.headers()["cache-control"], "private, max-age=31536000, immutable");
    assert_eq!(got.bytes().await.expect("the picture reads"), bytes);
  }

  let (status, dropped) = answered(world.as_person("DELETE", &path, "4")).await;
  let (gone, body) = answered(world.as_person("GET", &path, "4")).await;

  assert_eq!(status, StatusCode::OK, "{dropped}");
  assert!(dropped["pictureAt"].is_null());
  assert_eq!(gone, StatusCode::NOT_FOUND);
  assert_eq!(body["code"], "not-found");
}

/// The `picture` field of the form a call carried, with its media type, read as the receiver reads it.
async fn form_picture(call: &Call) -> (String, Vec<u8>) {
  let request = Request::builder()
    .header("content-type", &call.content_type)
    .body(Body::from(call.raw.clone()))
    .expect("the request is made");
  let mut form = Multipart::from_request(request, &()).await.expect("the body is a form");
  let field = form.next_field().await.expect("the form reads").expect("the form holds a field");
  assert_eq!(field.name(), Some("picture"));
  let kind = field.content_type().expect("the field names its type").to_owned();
  (kind, field.bytes().await.expect("the field reads").to_vec())
}

#[tokio::test]
async fn a_project_s_picture_is_its_room_s_as_it_is_put_replaced_and_taken_away() {
  let world = World::start("room-picture").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  // The first boundary tried stands inside the picture, so another is taken.
  let replaced = b"\xff\xd8\xff\xe0 a picture\r\n--bmo-project-picture-0--\r\n".to_vec();

  answered(put_picture(&world, &id, "4", PNG.to_vec())).await;
  answered(put_picture(&world, &id, "4", replaced.clone())).await;
  answered(world.as_person("DELETE", &format!("/projects/{id}/picture"), "4")).await;

  let put = world.receiver.calls_to("PUT", "/avatars/room/77");
  assert_eq!(put.len(), 2);
  assert_eq!(form_picture(&put[0]).await, ("image/png".to_owned(), PNG.to_vec()));
  assert_eq!(form_picture(&put[1]).await, ("image/jpeg".to_owned(), replaced));
  let dropped = world.receiver.calls_to("DELETE", "/avatars/room/77");
  assert_eq!(dropped.len(), 1);
  for call in put.iter().chain(&dropped) {
    assert_eq!(
      (call.path.as_str(), call.token.as_str(), call.owner.as_str()),
      ("/avatars/room/77", KEY, "")
    );
  }
  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}

#[tokio::test]
async fn a_picture_the_receiver_does_not_take_is_kept_and_sent_by_the_beat() {
  let world = World::start("room-picture-later").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  world.receiver.answer("PUT", "/avatars/room/77", 503, json!({}));

  let (status, put) = answered(put_picture(&world, &id, "4", PNG.to_vec())).await;

  assert_eq!(status, StatusCode::OK, "{put}");
  assert_eq!(world.pending_steps(&id), ["room-picture"]);
  world.receiver.forget_last();
  world.beat().await;
  let sent = world.receiver.calls_to("PUT", "/avatars/room/77");
  assert_eq!(sent.len(), 2);
  assert_eq!(form_picture(&sent[1]).await.1, PNG);
  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}

#[tokio::test]
async fn a_room_made_late_is_handed_the_picture_put_before_it() {
  let world = World::start("room-picture-late-room").await;
  world.receiver.answer("POST", "/rooms", 503, json!({}));
  let id = world.project("4", json!({ "name": "Faced" })).await;
  answered(put_picture(&world, &id, "4", PNG.to_vec())).await;
  assert!(world.receiver.calls_to("PUT", "/avatars/room/77").is_empty());
  // Without the step the put itself left, as for a project that held a picture and no room before its room was
  // handed one: making the room alone must send it.
  world.drop_step(&id, "room-picture");

  world.receiver.forget_last();
  world.beat().await;
  world.beat().await;

  let sent = world.receiver.calls_to("PUT", "/avatars/room/77");
  assert_eq!(form_picture(sent.last().expect("the picture is sent")).await.1, PNG);
  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}

#[tokio::test]
async fn a_picture_the_receiver_cannot_read_leaves_the_room_without_one() {
  let world = World::start("room-picture-unread").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  world
    .receiver
    .answer("PUT", "/avatars/room/77", 400, json!({ "code": "not-a-picture" }));

  answered(put_picture(&world, &id, "4", PNG.to_vec())).await;

  assert_eq!(world.receiver.calls_to("DELETE", "/avatars/room/77").len(), 1);
  assert_eq!(world.pending_steps(&id), Vec::<String>::new());
}

#[tokio::test]
async fn a_reader_sees_a_picture_and_cannot_change_it() {
  let world = World::start("picture-reader").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  let path = format!("/projects/{id}/picture");
  world.member(&id, "4", "2", "read").await;
  answered(put_picture(&world, &id, "4", PNG.to_vec())).await;

  let seen = world.as_person("GET", &path, "2").send().await.expect("the service answered");
  let (put, body) = answered(put_picture(&world, &id, "2", PNG.to_vec())).await;
  let (dropped, _) = answered(world.as_person("DELETE", &path, "2")).await;

  assert_eq!(seen.status(), StatusCode::OK);
  assert_eq!(put, StatusCode::FORBIDDEN);
  assert!(body["whoMay"].as_str().unwrap().contains("manage"));
  assert_eq!(dropped, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_body_that_is_no_picture_or_is_past_the_limit_is_refused() {
  let world = World::start("picture-refused").await;
  let id = world.project("4", json!({ "name": "Faced" })).await;
  let mut largest = PNG.to_vec();
  largest.resize(5 * 1024 * 1024, 0);
  let mut past = largest.clone();
  past.push(0);

  for bytes in [b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(), b"words".to_vec()] {
    let (status, body) = answered(put_picture(&world, &id, "4", bytes)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
  }
  let (over, body) = answered(put_picture(&world, &id, "4", past)).await;
  let (_, untouched) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  let (at_limit, _) = answered(put_picture(&world, &id, "4", largest)).await;

  assert_eq!(over, StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(body["code"], "too-large");
  assert!(untouched["pictureAt"].is_null());
  assert_eq!(at_limit, StatusCode::OK);
}

#[tokio::test]
async fn an_archived_project_keeps_its_picture_as_it_is() {
  let world = World::start("picture-archived").await;
  let id = world.project("4", json!({ "name": "Done" })).await;
  answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;

  let (put, body) = answered(put_picture(&world, &id, "4", PNG.to_vec())).await;
  let (dropped, _) = answered(world.as_person("DELETE", &format!("/projects/{id}/picture"), "4")).await;

  assert_eq!(put, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "archived");
  assert_eq!(dropped, StatusCode::UNPROCESSABLE_ENTITY);
}

fn copy_state(world: &World, name: &str) -> (serde_json::Value, serde_json::Value) {
  let held = world.agents.lock().unwrap();
  let copy = held.iter().find(|agent| agent["name"] == name).expect("the copy stands");
  (copy["enabled"].clone(), copy["overrides"].clone())
}

/// A restore hands a copy back to following its source, so archiving does not leave its switch set by hand; one the
/// project set off stays off (docs/api.md, 「Workers」).
#[tokio::test]
async fn restoring_makes_a_copy_follow_again_and_leaves_one_set_off_off() {
  let world = World::start("restore-follow").await;
  world
    .agents
    .lock()
    .unwrap()
    .extend([seat("aaa-u4", "coder", 4), seat("bbb-u4", "coder", 4)]);
  let id = world.project("4", json!({ "name": "Follow" })).await;
  world.beat().await;
  let followed = format!("aaa-u4-project-{id}");
  let set_off = format!("bbb-u4-project-{id}");
  {
    let mut held = world.agents.lock().unwrap();
    let copy = held.iter_mut().find(|agent| agent["name"] == set_off.as_str()).unwrap();
    copy["enabled"] = json!(false);
    copy["overrides"] = json!(["enabled"]);
  }

  answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(copy_state(&world, &followed).0, json!(false));

  let (restored, _) = answered(world.as_person("POST", &format!("/projects/{id}/restore"), "4")).await;

  assert_eq!(restored, StatusCode::OK);
  assert_eq!(copy_state(&world, &followed), (json!(true), json!([])));
  assert_eq!(copy_state(&world, &set_off), (json!(false), json!(["enabled"])));
  let followed_calls = world.agency.calls_to("PATCH", &format!("/role-agents/{followed}"));
  assert_eq!(followed_calls.last().unwrap().body["follow"], json!(["enabled"]));
}

/// Switching the source while the project is archived leaves its copies off, one already off by following its source
/// among them, and a restore hands them back to following it.
#[tokio::test]
async fn a_copy_stays_off_while_archived_whatever_its_source_does() {
  let world = World::start("archived-source").await;
  world
    .agents
    .lock()
    .unwrap()
    .extend([seat("aaa-u4", "coder", 4), seat("bbb-u4", "coder", 4)]);
  let id = world.project("4", json!({ "name": "Archived" })).await;
  world.beat().await;
  let already_off = format!("aaa-u4-project-{id}");
  let on = format!("bbb-u4-project-{id}");
  {
    // The source is switched off, and its copy follows it off.
    let mut held = world.agents.lock().unwrap();
    for agent in held
      .iter_mut()
      .filter(|agent| agent["name"] == "aaa-u4" || agent["name"] == already_off.as_str())
    {
      agent["enabled"] = json!(false);
    }
  }

  answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  {
    // Agency carries a source's switch to the copies that do not hold their own.
    let mut held = world.agents.lock().unwrap();
    for source in ["aaa-u4", "bbb-u4"] {
      let enabled =
        !held.iter().find(|agent| agent["name"] == source).unwrap()["enabled"].as_bool().unwrap();
      for agent in held.iter_mut() {
        if agent["name"] == source || agent["copiedFrom"] == source {
          let own = agent["overrides"].as_array().is_some_and(|set| set.contains(&json!("enabled")));
          if agent["name"] == source || !own {
            agent["enabled"] = json!(enabled);
          }
        }
      }
    }
  }

  assert_eq!(copy_state(&world, &already_off).0, json!(false));
  assert_eq!(copy_state(&world, &on).0, json!(false));

  let (restored, _) = answered(world.as_person("POST", &format!("/projects/{id}/restore"), "4")).await;
  assert_eq!(restored, StatusCode::OK);
  assert_eq!(copy_state(&world, &already_off), (json!(true), json!([])));
  assert_eq!(copy_state(&world, &on), (json!(false), json!([])));
}

/// An archive never switches a copy on: every request it sends to a copy carries `enabled` false with `own`, and a
/// copy of a source whose place use is off, which is then switched on while the project is archived, stays off.
#[tokio::test]
async fn archiving_never_switches_a_copy_on_and_a_source_switched_on_later_leaves_its_copy_off() {
  let world = World::start("archive-own").await;
  world
    .agents
    .lock()
    .unwrap()
    .extend([seat("aaa-u4", "coder", 4), seat("bbb-u4", "coder", 4)]);
  let id = world.project("4", json!({ "name": "Own" })).await;
  world.beat().await;
  let off_source = format!("aaa-u4-project-{id}");
  let on_source = format!("bbb-u4-project-{id}");
  {
    // The source's place use is off, and its copy was switched off with it by following.
    let mut held = world.agents.lock().unwrap();
    for agent in held.iter_mut() {
      if agent["name"] == "aaa-u4" {
        agent["placeUse"] = json!(false);
      }
      if agent["name"] == off_source.as_str() {
        agent["enabled"] = json!(false);
      }
    }
  }

  answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;

  for copy in [&off_source, &on_source] {
    let calls = world.agency.calls_to("PATCH", &format!("/role-agents/{copy}"));

    assert!(!calls.is_empty());
    assert!(
      calls.iter().all(|call| call.body["enabled"] == json!(false)),
      "{copy} is never switched on"
    );
    assert!(
      calls.iter().all(|call| call.body["own"] == json!(["enabled"])),
      "{copy} is marked as the copy's own"
    );
  }

  {
    // The member switches the source's place use on again and agency carries it to the copies that follow.
    let mut held = world.agents.lock().unwrap();
    for agent in held.iter_mut() {
      if agent["name"] == "aaa-u4" {
        agent["placeUse"] = json!(true);
      }
      let own = agent["overrides"].as_array().is_some_and(|set| set.contains(&json!("enabled")));
      if agent["copiedFrom"] == "aaa-u4" && !own {
        agent["enabled"] = json!(true);
      }
    }
  }

  assert_eq!(copy_state(&world, &off_source), (json!(false), json!(["enabled"])));
  assert_eq!(copy_state(&world, &on_source), (json!(false), json!(["enabled"])));
}

/// A copy whose source is gone is archived without an error and the workers after it are switched off.
#[tokio::test]
async fn archiving_passes_a_copy_whose_source_is_gone_and_switches_the_rest_off() {
  let world = World::start("archive-gone").await;
  world
    .agents
    .lock()
    .unwrap()
    .extend([seat("aaa-u4", "coder", 4), seat("bbb-u4", "coder", 4)]);
  let id = world.project("4", json!({ "name": "Gone" })).await;
  world.beat().await;
  let orphan = format!("aaa-u4-project-{id}");
  let after = format!("bbb-u4-project-{id}");
  world.agents.lock().unwrap().retain(|agent| agent["name"] != "aaa-u4");

  let (archived, body) = answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;

  assert_eq!(archived, StatusCode::OK, "{body}");
  assert_eq!(copy_state(&world, &orphan), (json!(false), json!(["enabled"])));
  assert_eq!(copy_state(&world, &after), (json!(false), json!(["enabled"])));
  assert!(
    !world.pending_steps(&id).contains(&"workers-off".to_owned()),
    "{:?}",
    world.pending_steps(&id)
  );
}

#[tokio::test]
async fn a_project_answers_pipelines_that_are_not_installed_as_such() {
  let world = World::start_without("without-pipeline", &["pipeline"]).await;
  let id = world.project("4", json!({ "name": "Launch" })).await;

  let (_, shown) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
  assert_eq!(shown["offers"], json!({ "pipelines": false }));

  let (status, refused) = answered(world.as_person("GET", &format!("/projects/{id}/pipelines"), "4")).await;
  assert_eq!((status.as_u16(), refused["code"].as_str()), (404, Some("not-installed")));
}

#[tokio::test]
async fn a_project_s_record_follows_its_name_people_archive_and_handover_within_the_request() {
  let world = World::start("record").await;
  let id = world.project("4", json!({ "name": "Launch" })).await;
  let person = |account: i64, access: &str| json!({ "account": account, "access": access });
  assert_eq!(
    world.record(&id).unwrap(),
    json!({ "name": "Launch", "room": "77", "archived": false, "people": [person(4, "owner")] })
  );

  world.member(&id, "4", "3", "manage").await;
  world.member(&id, "4", "2", "read").await;
  assert_eq!(
    world.record(&id).unwrap()["people"],
    json!([person(2, "read"), person(3, "manage"), person(4, "owner")])
  );
  world.call("DELETE", &format!("/projects/{id}/members/2"), "4", Value::Null).await;
  assert_eq!(world.record(&id).unwrap()["people"], json!([person(3, "manage"), person(4, "owner")]));
  world.call("PATCH", &format!("/projects/{id}"), "4", json!({ "name": "Landing" })).await;
  assert_eq!(world.record(&id).unwrap()["name"], "Landing");
  world.call("POST", &format!("/projects/{id}/handover"), "4", json!({ "to": "3" })).await;
  assert_eq!(world.record(&id).unwrap()["people"], json!([person(3, "owner"), person(4, "manage")]));
  world.call("POST", &format!("/projects/{id}/archive"), "3", Value::Null).await;
  assert_eq!(world.record(&id).unwrap()["archived"], true);
  world.call("POST", &format!("/projects/{id}/restore"), "3", Value::Null).await;
  assert_eq!(world.record(&id).unwrap()["archived"], false);
}

#[tokio::test]
async fn a_record_bmo_web_did_not_take_is_sent_by_the_beat_and_a_deleted_one_is_left_alone() {
  let world = World::start("record-later").await;
  let id = world.project("4", json!({ "name": "Later" })).await;
  world.member(&id, "4", "3", "edit").await;
  world.web.on(|call| {
    (call.method == "PUT" && call.path.starts_with("/owners/"))
      .then_some((StatusCode::INTERNAL_SERVER_ERROR, Value::Null))
  });
  world.call("DELETE", &format!("/projects/{id}/members/3"), "4", Value::Null).await;
  assert!(world.pending_steps(&id).contains(&"owner-record".to_owned()));

  world.web.forget_last();
  world.beat().await;

  assert!(!world.pending_steps(&id).contains(&"owner-record".to_owned()));
  assert_eq!(world.record(&id).unwrap()["people"], json!([{ "account": 4, "access": "owner" }]));

  // A record bmo-web already holds as deleted is not sent again.
  world.web.on(|call| {
    (call.method == "PUT" && call.path.starts_with("/owners/")).then_some((StatusCode::GONE, Value::Null))
  });
  world.call("PATCH", &format!("/projects/{id}"), "4", json!({ "name": "Gone" })).await;
  assert!(!world.pending_steps(&id).contains(&"owner-record".to_owned()));
}

/// A project written into a store before the service starts over it, then beaten until `told` answers.
async fn started_over(name: &str, schema: usize, rows: &str, told: impl Fn(&World) -> bool) -> World {
  let scratch = Scratch::make(name);
  let connection = rusqlite::Connection::open(scratch.join("project.db")).expect("the store opens");
  for step in &STEPS[..schema] {
    connection.execute_batch(step).expect("the step is taken");
  }
  connection.pragma_update(None, "user_version", schema).expect("the version is kept");
  connection.execute_batch(rows).expect("the rows are written");
  drop(connection);
  let world = World::start_over(scratch).await;
  timeout(BOUND, async {
    while !told(&world) {
      world.beat().await;
    }
  })
  .await
  .expect("what stood before the start is told");
  world
}

#[tokio::test]
async fn the_pins_standing_before_places_were_kept_start_newest_changed_first() {
  let rows = "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at)
                VALUES ('a', 'A', '1', '4', '4', 1, 1), ('c', 'C', '1', '4', '4', 1, 5),
                       ('b', 'B', '1', '4', '4', 1, 5), ('d', 'D', '1', '4', '4', 1, 9);
              INSERT INTO reader_marks (project, account, pinned, hidden)
                VALUES ('a', '4', 1, 0), ('c', '4', 1, 0), ('b', '4', 1, 1), ('d', '4', 0, 1),
                       ('a', '2', 1, 0), ('d', '2', 1, 0);";

  let world = started_over("pin-places", 14, rows, |_| true).await;

  let places = async |account: &str| {
    let (_, held) = world.call("GET", "/projects/marks", account, Value::Null).await;
    let items = held["items"].as_array().unwrap().clone();
    items
      .iter()
      .map(|mark| (mark["project"].clone(), mark["position"].clone()))
      .collect::<Vec<_>>()
  };
  let place = |id: &str, position: Option<f64>| (json!(id), json!(position));
  assert_eq!(
    places("4").await,
    [place("a", Some(3.0)), place("b", Some(1.0)), place("c", Some(2.0)), place("d", None)]
  );
  assert_eq!(places("2").await, [place("a", Some(2.0)), place("d", Some(1.0))]);
}

#[tokio::test]
async fn a_project_standing_as_the_service_starts_is_stated_with_no_room_and_archived_alike() {
  let rows =
    "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at, archived_at)
                VALUES ('old', 'A', '1', '4', '4', 1, 1, 2);";
  let world =
    started_over("record-standing", STEPS.len(), rows, |world| world.record("old").is_some()).await;

  assert_eq!(
    world.record("old").unwrap(),
    json!({ "name": "A", "room": null, "archived": true, "people": [{ "account": 4, "access": "owner" }] })
  );
}

#[tokio::test]
async fn a_room_standing_as_the_service_starts_is_handed_its_brief() {
  let rows =
    "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at, room)
                VALUES ('old', 'A', '1', '4', '4', 1, 1, '77');";
  let told = |world: &World| !world.receiver.calls_to("PUT", "/rooms/77/brief").is_empty();

  let world = started_over("brief-standing", STEPS.len(), rows, told).await;

  let brief = &world.receiver.calls_to("PUT", "/rooms/77/brief")[0].body["brief"];
  assert!(brief.as_str().unwrap().starts_with("Goals of the project A (old):"), "{brief}");
}

#[tokio::test]
async fn a_removal_of_presets_left_waiting_before_the_upgrade_becomes_the_record_s_deletion() {
  let rows =
    "INSERT INTO pending (project, step, subject, next_at) VALUES ('gone', 'presets-remove', '', 0);
              INSERT INTO pending (project, step, subject, next_at) VALUES ('gone', 'preset-room', '', 0);";
  // The step holds only once bmo-web has answered, so the wait is for nothing left pending.
  let settled = |world: &World| world.pending_steps("gone").is_empty();
  let world = started_over("record-upgrade", 10, rows, settled).await;

  assert!(!world.web.calls_to("DELETE", "/owners/project:gone").is_empty());
}

/// The items raised from entries left by the store's earlier kinds, by their `moved-from` label.
fn moved(world: &World, from: &str) -> Vec<Value> {
  let items = world.items.lock().unwrap();
  items.iter().filter(|item| item["labels"]["moved-from"] == from).cloned().collect()
}

#[tokio::test]
async fn what_stood_in_the_checklist_and_the_issues_becomes_one_job_each() {
  let rows = "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at, archived_at)
                VALUES ('live', 'A', '1', '4', '4', 1, 1, NULL), ('shelved', 'B', '1', '4', '4', 1, 1, 2);
              INSERT INTO goals (id, project, title, state, position, set_by, set_at, changed_at)
                VALUES ('g1', 'live', 'Open the shop', 'active', 1, '4', 1, 1);
              INSERT INTO tags (id, project, name, color, position) VALUES ('t1', 'live', 'Bug', 'sky', 1);
              INSERT INTO checklist (id, project, text, done, goal, position, made_by, made_at, changed_at)
                VALUES ('c1', 'live', 'Write the sign', 0, 'g1', 1, 'helper', 1, 1),
                       ('c2', 'shelved', 'Order shelves', 1, NULL, 1, '3', 1, 1);
              INSERT INTO issues (id, project, number, title, state, severity, raised_by, raised_at, changed_at)
                VALUES ('i1', 'live', 1, 'Door sticks', 'resolved', 'high', '4', 1, 1);
              INSERT INTO comments (id, issue, body, by, at) VALUES ('m1', 'i1', 'Oiled it.', '4', 1);
              INSERT INTO tag_marks (tag, kind, ref) VALUES ('t1', 'issue', 'i1');";
  let raised = |world: &World| {
    ["live", "shelved"]
      .iter()
      .all(|id| !world.pending_steps(id).contains(&"raise-left".to_owned()))
  };

  let world = started_over("moved", 15, rows, raised).await;
  world.beat().await;

  assert_eq!(world.job.calls_to("POST", "/items").len(), 3);
  let (line, shelved, issue) =
    (moved(&world, "checklist:c1"), moved(&world, "checklist:c2"), moved(&world, "issue:i1"));
  assert_eq!([line.len(), shelved.len(), issue.len()], [1, 1, 1]);
  assert_eq!(line[0]["queueName"], "project-live");
  assert_eq!(line[0]["title"], "Write the sign");
  assert_eq!(line[0]["state"], "draft", "nothing gives it an approval");
  assert_eq!(line[0]["labels"]["goal"], "g1");
  assert_eq!(line[0]["labels"]["account"], "4", "an agent's line stands for the project's maker");
  assert_eq!(line[0]["requesterName"], "u4");
  assert_eq!(shelved[0]["labels"]["account"], "3");
  assert_eq!(shelved[0]["state"], "dropped");
  assert_eq!(issue[0]["state"], "dropped");
  assert_eq!(issue[0]["labels"]["tags"], "t1");
  assert!(
    issue[0]["background"].as_str().unwrap().contains("Oiled it."),
    "{}",
    issue[0]["background"]
  );

  // A try that raised the item and failed before dropping it finds the item and only drops it.
  for item in world.items.lock().unwrap().iter_mut() {
    item["state"] = json!("draft");
  }
  let store = bmo_project::store::Store::open(&world.store_path()).expect("the store opens");
  let again = json!({ "from": "checklist:c2", "title": "Order shelves", "goal": null, "ended": true,
    "by": "3", "tags": [], "background": "" });
  store.wait("shelved", "raise-left", &again.to_string()).expect("the step is left");
  world.beat().await;

  assert_eq!(world.job.calls_to("POST", "/items").len(), 3);
  assert_eq!(moved(&world, "checklist:c2")[0]["state"], "dropped");
}

#[tokio::test]
async fn the_list_asked_for_a_linked_thing_answers_the_readable_projects_linking_it_alone() {
  let world = World::start("linking").await;
  let linked = world.project("4", json!({ "name": "Linked" })).await;
  let theirs = world.project("3", json!({ "name": "Theirs" })).await;

  world.project("4", json!({ "name": "Bare" })).await;

  let item = json!({ "source": "note", "kind": "note", "ref": "7" });

  for (project, account) in [(&linked, "4"), (&theirs, "3")] {
    let (status, made) =
      world.call("POST", &format!("/projects/{project}/items"), account, item.clone()).await;

    assert_eq!(status, StatusCode::CREATED, "{made}");
  }

  let (status, listed) = world.call("GET", "/projects?source=note&kind=note&ref=7", "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK, "{listed}");

  let ids: Vec<&Value> = listed["items"].as_array().expect("items").iter().map(|one| &one["id"]).collect();

  assert_eq!(ids, [&json!(linked)], "{listed}");

  let (status, refused) = world.call("GET", "/projects?source=note&ref=7", "4", Value::Null).await;

  assert_eq!((status, refused["code"].clone()), (StatusCode::BAD_REQUEST, json!("bad-request")));
}
