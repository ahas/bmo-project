//! What waits on a project's people, and the project last talked in (`docs/api.md`, 「Notices」, 「Projects」).

use axum::http::StatusCode;
use serde_json::json;

use crate::support::answered;
use crate::world::World;

/// An item of the project's queue as bmo-job holds it, under `labels`.
fn item(world: &World, id: serde_json::Value, project: &str, title: &str, labels: serde_json::Value) {
  world.items.lock().unwrap().push(json!({
    "id": id, "queueName": format!("project-{project}"), "title": title, "state": "open", "labels": labels
  }));
}

#[tokio::test]
async fn the_notices_hold_the_queues_questions_to_a_person_and_its_checks() {
  let world = World::start("notices").await;
  let id = world.project("4", json!({ "name": "Shop" })).await;
  item(&world, json!("601"), &id, "Sign-in", json!({ "owner-check": "Try the new form." }));
  // bmo-job answers its numbers as numbers; the notices carry them as text.
  item(&world, json!(602), &id, "Pay", json!({}));
  item(&world, json!("603"), "elsewhere", "Other", json!({ "owner-check": "Not ours." }));
  world.questions.lock().unwrap().extend([
    json!({ "id": 11, "itemId": 602, "addressee": "person", "state": "open", "text": "Which card?",
            "choices": ["Visa", "Any"], "recommendation": null, "dueAt": 5 }),
    json!({ "id": "q2", "itemId": "602", "addressee": "supervisor", "state": "open", "text": "Not yet his." }),
    json!({ "id": "q3", "itemId": "603", "addressee": "person", "state": "open", "text": "Another project's." }),
    json!({ "id": "q4", "itemId": "602", "addressee": "person", "state": "answered", "text": "Settled." }),
  ]);

  let (status, notices) = answered(world.as_person("GET", &format!("/projects/{id}/notices"), "4")).await;

  assert_eq!(status, StatusCode::OK, "{notices}");
  assert_eq!(
    notices["checks"],
    json!([{ "itemId": "601", "title": "Sign-in", "check": "Try the new form." }])
  );
  let questions = notices["questions"].as_array().unwrap();
  assert_eq!(questions.len(), 1, "{notices}");
  assert_eq!(questions[0]["id"], "11");
  assert_eq!(questions[0]["itemId"], "602");
  assert_eq!(questions[0]["title"], "Pay");
  assert_eq!(questions[0]["choices"], json!(["Visa", "Any"]));
}

#[tokio::test]
async fn a_check_marked_done_takes_its_label_alone_off_the_item() {
  let world = World::start("notice-done").await;
  let id = world.project("4", json!({ "name": "Shop" })).await;
  item(&world, json!("601"), &id, "Sign-in", json!({ "owner-check": "Try it.", "goal": "g1" }));

  let (status, _) =
    answered(world.as_person("DELETE", &format!("/projects/{id}/notices/checks/601"), "4")).await;

  assert_eq!(status, StatusCode::NO_CONTENT);
  // An item's own change would replace its labels whole, so the check goes through the relabelling, which merges.
  assert!(world.job.calls_to("PATCH", "/items/601").is_empty());
  let patched = &world.job.calls_to("PATCH", "/items")[0].body;
  assert_eq!(patched, &json!({ "ids": [601], "labels": { "owner-check": null } }));
  let standing = world.items.lock().unwrap().iter().find(|one| one["id"] == "601").cloned().unwrap();
  assert_eq!(standing["labels"], json!({ "goal": "g1" }));
  let (again, _) =
    answered(world.as_person("DELETE", &format!("/projects/{id}/notices/checks/601"), "4")).await;
  assert_eq!(again, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_reader_outside_the_project_reads_no_notices() {
  let world = World::start("notice-outside").await;
  let id = world.project("4", json!({ "name": "Shop" })).await;

  let (status, _) = answered(world.as_person("GET", &format!("/projects/{id}/notices"), "9")).await;

  assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_last_talked_project_is_the_one_whose_room_holds_the_newest_message() {
  let world = World::start("last-talked").await;
  let (_, none) = answered(world.as_person("GET", "/projects/last-talked", "4")).await;
  assert_eq!(none, json!({ "project": null, "talkedAt": null }));

  let first = world.project("4", json!({ "name": "First" })).await;
  let second = world.project("4", json!({ "name": "Second" })).await;
  let mut rooms = Vec::new();
  for id in [&first, &second] {
    let (_, project) = answered(world.as_person("GET", &format!("/projects/{id}"), "4")).await;
    rooms.push(project["room"].as_str().unwrap().to_owned());
  }
  assert_ne!(rooms[0], rooms[1]);
  world
    .talked
    .lock()
    .unwrap()
    .extend([(rooms[0].clone(), 2_000), (rooms[1].clone(), 1_000)]);

  let (status, talked) = answered(world.as_person("GET", "/projects/last-talked", "4")).await;

  assert_eq!(status, StatusCode::OK, "{talked}");
  assert_eq!(talked["project"]["id"], first.as_str());
  assert_eq!(talked["talkedAt"], 2_000);
  // A project its reader hid is passed over.
  let marking = json!({ "pinned": false, "hidden": true });
  world.call("PUT", &format!("/projects/{first}/marks"), "4", marking).await;
  let (_, shown) = answered(world.as_person("GET", "/projects/last-talked", "4")).await;
  assert_eq!(shown["project"]["id"], second.as_str());
  // A reader of neither project is answered none.
  let (_, other) = answered(world.as_person("GET", "/projects/last-talked", "9")).await;
  assert_eq!(other["project"], serde_json::Value::Null);
}
