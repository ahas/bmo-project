//! A project's own supervisors (`docs/api.md`, 「A project's own supervisors」): who makes one, what rests and wakes
//! it, what removes it with its memory, and what its own calls reach.

use std::sync::{Arc, Mutex};

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

const OWN: &str = "room-1";

/// Agency holding one supervisor of room 77, made by `maker`, and whether it rests.
fn holding(world: &World, maker: i64) -> Arc<Mutex<bool>> {
  let resting = Arc::new(Mutex::new(false));
  let kept = Arc::clone(&resting);
  let row = json!({ "name": OWN, "label": "Own", "ownerAccount": maker, "boundRoom": 77 });
  world.agency.on(move |call| {
    let (path, query) = call.path.split_once('?').unwrap_or((&call.path, ""));
    let standing = |resting: bool| (StatusCode::OK, json!({ "name": OWN, "resting": resting }));
    match (call.method.as_str(), path) {
      ("POST", "/room-supervisors") => {
        Some((StatusCode::CREATED, json!({ "supervisor": { "name": OWN }, "brain": "made" })))
      }
      ("GET", "/room-supervisors/room-1") => Some(standing(*kept.lock().unwrap())),
      ("PUT", "/room-supervisors/room-1/rest") => {
        let mut resting = kept.lock().unwrap();
        *resting = call.body["resting"] == json!(true);
        Some(standing(*resting))
      }
      ("GET", "/supervisors/room-1") => Some((StatusCode::OK, row.clone())),
      ("GET", "/supervisors") if query == "bound=all" => {
        let other = json!({ "name": "u4", "label": "Helper 4", "ownerAccount": 4 });
        Some((StatusCode::OK, json!({ "items": [other, row] })))
      }
      _ => None,
    }
  });
  resting
}

/// A project of account 4 with account 3 managing it, and the supervisor `maker` made for it.
async fn made(world: &World, maker: &str) -> (String, Arc<Mutex<bool>>) {
  let id = world.project("4", json!({ "name": "Launch" })).await;
  world.member(&id, "4", "3", "manage").await;
  let resting = holding(world, maker.parse().unwrap());
  let path = format!("/projects/{id}/own-supervisors");
  let body = json!({ "label": "Own", "room": 5, "provider": "p", "model": "m" });
  let (status, answer) = world.call("POST", &path, maker, body).await;
  assert_eq!(status, StatusCode::CREATED, "{answer}");
  (id, resting)
}

fn turned(world: &World) -> Vec<Value> {
  world
    .receiver
    .calls_to("PUT", "/rooms/77/supervisors/room-1/answering")
    .into_iter()
    .map(|call| call.body["on"].clone())
    .collect()
}

#[tokio::test]
async fn a_managing_person_alone_makes_one_and_it_is_seated_in_the_project_s_room() {
  let world = World::start("own-make").await;
  let (id, _) = made(&world, "4").await;
  world.member(&id, "4", "2", "edit").await;
  let path = format!("/projects/{id}/own-supervisors");

  let (editor, _) = world.call("POST", &path, "2", json!({ "label": "More" })).await;
  let (agent, _) = answered(world.as_agent("POST", &path, "u4").json(&json!({ "label": "More" }))).await;
  let (taken, why) = world.call("POST", &path, "4", json!({ "label": "helper 4" })).await;

  assert_eq!((editor, agent), (StatusCode::FORBIDDEN, StatusCode::FORBIDDEN));
  assert_eq!((taken, &why["code"]), (StatusCode::CONFLICT, &json!("name-taken")));
  let asked = world.agency.calls_to("POST", "/room-supervisors");
  assert_eq!(asked.len(), 1);
  assert_eq!((asked[0].owner.as_str(), &asked[0].body["room"]), ("4", &json!(77)));
  let brought = world.receiver.calls_to("POST", "/rooms/77/supervisors");
  assert_eq!(brought.last().unwrap().body, json!({ "supervisor": OWN }));
}

#[tokio::test]
async fn it_is_listed_as_the_project_s_own_offered_nowhere_and_never_only_taken_out() {
  let world = World::start("own-listed").await;
  let (id, _) = made(&world, "4").await;
  let room = format!("/projects/{id}/room");

  let (_, standing) = world.call("GET", &format!("{room}/supervisors"), "4", Value::Null).await;
  let (_, choices) = world.call("GET", &format!("{room}/supervisor-choices"), "4", Value::Null).await;
  let (out, why) = world.call("DELETE", &format!("{room}/supervisors/{OWN}"), "4", Value::Null).await;

  let own = standing["items"].as_array().unwrap().iter().find(|one| one["name"] == OWN).unwrap();
  assert_eq!((&own["own"], &own["removable"]), (&json!(true), &json!(false)));
  assert!(choices["items"].as_array().unwrap().iter().all(|one| one["name"] != OWN));
  assert_eq!((out, &why["code"]), (StatusCode::CONFLICT, &json!("own-supervisor")));
}

#[tokio::test]
async fn deleting_the_project_removes_it_with_its_memory_and_tries_again_until_it_does() {
  let world = World::start("own-project-gone").await;
  let (id, _) = made(&world, "4").await;
  world.receiver.answer("DELETE", "/supervisors/room-1", 503, json!({}));

  let (status, _) = world.call("DELETE", &format!("/projects/{id}"), "4", Value::Null).await;
  assert_eq!(status, StatusCode::NO_CONTENT);
  assert!(world.pending_steps(&id).contains(&"own-supervisor-remove".to_owned()));
  world.receiver.forget_last();
  world.beat().await;

  let removed = world.receiver.calls_to("DELETE", "/supervisors/room-1");
  assert_eq!(removed.len(), 2);
  assert!(removed[1].path.ends_with("?forgetBrain=true&force=true"), "{}", removed[1].path);
  assert!(!world.pending_steps(&id).contains(&"own-supervisor-remove".to_owned()));
}

#[tokio::test]
async fn archiving_rests_it_and_a_restore_wakes_it() {
  let world = World::start("own-archive").await;
  let (id, resting) = made(&world, "4").await;

  world.call("POST", &format!("/projects/{id}/archive"), "4", Value::Null).await;
  let archived = *resting.lock().unwrap();
  world.call("POST", &format!("/projects/{id}/restore"), "4", Value::Null).await;

  assert!(archived);
  assert!(!*resting.lock().unwrap());
  assert!(turned(&world).is_empty());
}

#[tokio::test]
async fn it_rests_turned_off_while_its_maker_is_out_of_the_project() {
  let world = World::start("own-maker-gone").await;
  let (id, resting) = made(&world, "3").await;

  world.member(&id, "4", "3", "none").await;
  let away = *resting.lock().unwrap();
  world.member(&id, "4", "3", "manage").await;

  assert!(away);
  assert!(!*resting.lock().unwrap());
  assert_eq!(turned(&world), vec![json!(false), json!(true)]);
  assert!(world.receiver.calls_to("DELETE", "/supervisors/room-1").is_empty());
}

#[tokio::test]
async fn its_own_calls_reach_its_project_alone_and_order_what_it_files() {
  let world = World::start("own-reach").await;
  let (id, _) = made(&world, "4").await;
  let other = world.project("4", json!({ "name": "Elsewhere" })).await;

  let mark = json!({ "pinned": true, "hidden": false });
  world.call("PUT", &format!("/projects/{other}/marks"), "4", mark).await;

  let (_, marks) = answered(world.as_agent("GET", "/projects/marks", OWN)).await;
  let (elsewhere, _) = answered(world.as_agent("GET", &format!("/projects/{other}"), OWN)).await;
  let (_, listed) = answered(world.as_agent("GET", "/projects", OWN)).await;
  let (another, _) =
    answered(world.as_agent("POST", "/projects", OWN).json(&json!({ "name": "Mine" }))).await;
  let todo = json!({ "title": "Tidy", "goalText": "Tidy up.", "role": "coder", "goal": "none" });
  let (filed, item) =
    answered(world.as_agent("POST", &format!("/projects/{id}/todos"), OWN).json(&todo)).await;

  assert_eq!(marks["items"], json!([]));
  assert_eq!(elsewhere, StatusCode::NOT_FOUND);
  let ids: Vec<&Value> = listed["items"].as_array().unwrap().iter().map(|one| &one["id"]).collect();
  assert_eq!(ids, vec![&json!(id)]);
  assert_eq!(another, StatusCode::FORBIDDEN);
  assert_eq!((filed, &item["requesterName"]), (StatusCode::CREATED, &json!(OWN)));
  assert_eq!(world.job.calls_to("POST", "/items")[0].body["labels"]["ordered-by"], OWN);
}
