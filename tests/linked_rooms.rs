//! The rooms linked to a project's room (`docs/api.md`, 「Linked rooms」): who links and unlinks, what the receiver
//! is asked and which of its refusals are handed on.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{answered, done};
use crate::world::{KEY, World};

const ROOM: i64 = -100;

// A project of account 4, whose room is 77, and the supervisors answering each of the two rooms.
async fn linkable(name: &str, there: &'static str) -> (World, String) {
  let world = World::start(name).await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  world.receiver.on(move |call| {
    let room = call.path.strip_prefix("/answerers?room=")?.parse::<i64>().ok()?;
    let agent = if room == ROOM { there } else { "u4" };
    Some((StatusCode::OK, json!({ "items": [{ "room": room, "agents": [agent] }], "more": false })))
  });
  (world, id)
}

fn path(project: &str) -> String {
  format!("/projects/{project}/linked-rooms/{ROOM}")
}

#[tokio::test]
async fn a_manager_links_a_room_as_themself_and_the_brief_names_no_project() {
  let (world, id) = linkable("linked-rooms-link", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  world.member(&id, "4", "2", "manage").await;
  let link = format!("/rooms/{ROOM}/program-room");

  let (status, body) = world.call("PUT", &path(&id), "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert!(world.receiver.calls_to("PUT", &link).is_empty());

  done(world.as_person("PUT", &path(&id), "2")).await;

  let asked = world.receiver.calls_to("PUT", &link).pop().expect("the receiver is asked");
  assert_eq!((&asked.body["programRoom"], &asked.body["by"]), (&json!(77), &json!(2)));
  let brief = asked.body["brief"].as_str().unwrap_or_default();
  assert!(brief.contains(&id) && !brief.contains("Platform"), "{brief}");
}

#[tokio::test]
async fn a_room_no_supervisor_of_the_projects_answers_is_not_linked() {
  let (world, id) = linkable("linked-rooms-apart", "u9").await;

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;

  assert_eq!(
    (status, &body["code"]),
    (StatusCode::UNPROCESSABLE_ENTITY, &json!("no-shared-supervisor"))
  );
  assert!(world.receiver.calls_to("PUT", &format!("/rooms/{ROOM}/program-room")).is_empty());
}

#[tokio::test]
async fn the_receivers_refusal_under_the_units_key_is_the_one_the_caller_is_told() {
  let (world, id) = linkable("linked-rooms-refused", "u4").await;
  world.receiver.on(|call| {
    let code = if call.token == KEY { "not-room-leader" } else { "forbidden" };
    (call.method == "PUT" && call.path.ends_with("/program-room"))
      .then(|| (StatusCode::FORBIDDEN, json!({ "code": code, "error": "Only its leader links it." })))
  });

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;

  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert_eq!(
    (&body["code"], &body["error"]),
    (&json!("not-room-leader"), &json!("Only its leader links it."))
  );
}

#[tokio::test]
async fn an_archived_project_links_nothing_and_still_unlinks_naming_no_account() {
  let (world, id) = linkable("linked-rooms-unlink", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  let unlink = format!("/rooms/{ROOM}/program-room");

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;
  assert_eq!(body["code"], "archived", "{status} {body}");
  let (status, body) = world.call("DELETE", &path(&id), "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert!(world.receiver.calls_to("DELETE", &unlink).is_empty());

  done(world.as_person("DELETE", &path(&id), "4")).await;

  let asked = world.receiver.calls_to("DELETE", &unlink).pop().expect("the receiver is asked");
  assert_eq!((asked.path, asked.owner), (format!("{unlink}?programRoom=77"), String::new()));
}

#[tokio::test]
async fn a_manager_reads_the_linked_rooms_and_a_member_below_does_not() {
  let (world, id) = linkable("linked-rooms-list", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  let rooms = json!({ "items": [{ "id": ROOM, "title": "A group" }], "more": false });
  world.receiver.answer("GET", "/rooms/77/program-rooms", 200, rooms);
  let list = format!("/projects/{id}/linked-rooms");

  let (status, body) = world.call("GET", &list, "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

  let (status, body) = answered(world.as_person("GET", &list, "4")).await;
  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["items"], json!([{ "id": ROOM.to_string(), "title": "A group" }]));
}

#[tokio::test]
async fn the_rooms_to_choose_are_those_the_receiver_offers_the_caller() {
  let world = World::start("linked-rooms-choices").await;
  let offered = json!({ "items": [{ "id": ROOM, "title": "A group" }, { "id": 5, "title": null }] });
  world.receiver.answer("GET", "/program-rooms", 200, offered);

  let (status, body) = world.call("GET", "/choices/rooms", "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK, "{body}");
  let labels: Vec<(&Value, &Value)> = body["items"]
    .as_array()
    .into_iter()
    .flatten()
    .map(|one| (&one["value"], &one["label"]))
    .collect();
  assert_eq!(labels, [(&json!("-100"), &json!("A group")), (&json!("5"), &json!("5"))]);
  let asked = world.receiver.calls_to("GET", "/program-rooms").pop().expect("the receiver is asked");
  assert_eq!((asked.path.as_str(), asked.owner.as_str()), ("/program-rooms?by=4", "4"));
}
