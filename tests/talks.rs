//! The newest message of each project's room, and `project.talked` as the receiver's events bring it
//! (`docs/api.md`, 「Projects」, 「Events」).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::talks::follow;
use bmo_project::upstream::Upstream;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::TryRecvError;
use tokio::time::timeout;

use crate::standin::{Feed, Standin};
use crate::support::{answered, done};
use crate::world::World;

/// The bound on a wait for what is due at once.
const BOUND: Duration = Duration::from_secs(10);

async fn room_of(world: &World, account: &str, project: &str) -> i64 {
  let (_, shown) = answered(world.as_person("GET", &format!("/projects/{project}"), account)).await;
  shown["room"].as_str().expect("the room is made").parse().expect("a room's number")
}

fn talked(world: &World, moments: &[(i64, i64)]) {
  let moments = moments.iter().map(|(room, at)| (room.to_string(), *at));
  world.talked.lock().unwrap().extend(moments);
}

fn said(feed: &Feed, kind: &str, room: i64) {
  let data = json!({ "type": kind, "chatId": room, "messageId": 1 });
  feed.send(format!("event: bot\ndata: {data}\n\n")).expect("the stream is read");
}

// The items of an answer by their project's id, the order of the projects being the screen's to make.
fn by_project(answer: &Value) -> HashMap<String, Value> {
  let items = answer["items"].as_array().expect("items");
  items
    .iter()
    .map(|item| (item["project"].as_str().unwrap().to_owned(), item.clone()))
    .collect()
}

#[tokio::test]
async fn each_reader_is_answered_their_own_projects_talks_in_their_own_name() {
  let world = World::start("talks").await;
  let archived = world.project("4", json!({ "name": "Archived" })).await;
  let hidden = world.project("4", json!({ "name": "Hidden" })).await;
  let quiet = world.project("4", json!({ "name": "Quiet" })).await;
  let other = world.project("9", json!({ "name": "Other" })).await;
  let rooms = [
    room_of(&world, "4", &archived).await,
    room_of(&world, "4", &hidden).await,
    room_of(&world, "9", &other).await,
  ];
  talked(&world, &[(rooms[0], 1_000), (rooms[1], 2_000), (rooms[2], 3_000)]);
  done(world.as_person("POST", &format!("/projects/{archived}/archive"), "4")).await;
  let marking = json!({ "pinned": false, "hidden": true });
  done(world.as_person("PUT", &format!("/projects/{hidden}/marks"), "4").json(&marking)).await;

  let (status, mine) = answered(world.as_person("GET", "/projects/talks", "4")).await;

  assert_eq!(status, StatusCode::OK, "{mine}");
  let mine = by_project(&mine);
  assert_eq!(mine.len(), 2, "{mine:?}");
  assert_eq!(mine[&archived]["at"], 1_000);
  assert_eq!(mine[&hidden]["message"]["words"], format!("said in {}", rooms[1]));
  assert!(!mine.contains_key(&quiet));
  let asked = world.receiver.calls_to("GET", "/last-messages").pop().expect("the receiver is asked");
  assert!(asked.path.ends_with("&account=4"), "{}", asked.path);

  let one = format!("/projects/talks?project={hidden}");
  let (_, alone) = answered(world.as_person("GET", &one, "4")).await;
  assert_eq!(by_project(&alone).into_keys().collect::<Vec<_>>(), [hidden]);
  let (status, unread) = answered(world.as_person("GET", &one, "9")).await;
  assert_eq!((status, unread), (StatusCode::OK, json!({ "items": [], "more": false })));
  let (_, theirs) = answered(world.as_person("GET", "/projects/talks", "9")).await;
  assert_eq!(by_project(&theirs).into_keys().collect::<Vec<_>>(), [other]);
}

#[tokio::test]
async fn a_round_shared_with_others_is_answered_no_words() {
  let world = World::start("talks-shared").await;
  let id = world.project("4", json!({ "name": "Shared" })).await;
  talked(&world, &[(room_of(&world, "4", &id).await, 1_000)]);
  world.receiver.answer(
    "GET",
    "/rooms/77/program-room",
    200,
    json!({ "programRoom": null, "shared": true }),
  );
  let spoken = json!({ "accounts": [4], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/77/speaking", 200, spoken);

  let asked = world.as_agent("GET", "/projects/talks", "u4").header("Round-Room", 77);
  let (status, talks) = answered(asked).await;

  assert_eq!(status, StatusCode::OK, "{talks}");
  assert_eq!(talks["items"], json!([{ "project": id, "at": 1_000, "message": null }]));
}

#[tokio::test]
async fn a_receiver_that_fails_fails_the_talks_and_not_the_list() {
  let world = World::start("talks-failed").await;
  world.project("4", json!({ "name": "Shop" })).await;
  world.receiver.answer("GET", "/last-messages", 500, json!({ "code": "failed" }));

  let (status, failed) = answered(world.as_person("GET", "/projects/talks", "4")).await;

  assert_eq!((status, &failed["code"]), (StatusCode::BAD_GATEWAY, &json!("unreachable")), "{failed}");
  let (status, listed) = answered(world.as_person("GET", "/projects", "4")).await;
  assert_eq!(status, StatusCode::OK, "{listed}");
  assert_eq!(listed["items"].as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn one_unreadable_room_leaves_the_others_answered() {
  let world = World::start("talks-unread").await;
  let broken = world.project("4", json!({ "name": "Broken" })).await;
  let whole = world.project("4", json!({ "name": "Whole" })).await;
  let items = json!([
    { "room": room_of(&world, "4", &broken).await, "at": "soon", "message": null },
    { "room": room_of(&world, "4", &whole).await, "at": 2_000, "message": null },
  ]);
  world
    .receiver
    .answer("GET", "/last-messages", 200, json!({ "items": items, "more": false }));

  let (status, talks) = answered(world.as_person("GET", "/projects/talks", "4")).await;

  assert_eq!(status, StatusCode::OK, "{talks}");
  assert_eq!(talks["items"], json!([{ "project": whole, "at": 2_000, "message": null }]));
}

// The projects the next `project.talked` events of an account's own stream name, read until `last` is named.
async fn heard_until(stream: reqwest::Response, last: &str) -> Vec<String> {
  let mut bytes = stream.bytes_stream();
  let mut text = String::new();
  timeout(BOUND, async {
    loop {
      let chunk = bytes.next().await.expect("the stream stands").expect("the stream reads");
      text.push_str(&String::from_utf8_lossy(&chunk));
      let whole = &text[..text.rfind('\n').map_or(0, |end| end + 1)];
      let heard: Vec<String> = whole
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.strip_prefix("data:")?).ok())
        .filter(|event| event["type"] == "project.talked")
        .map(|event| event["projectId"].as_str().unwrap().to_owned())
        .collect();
      if heard.iter().any(|project| project == last) {
        break heard;
      }
    }
  })
  .await
  .expect("the event arrives")
}

#[tokio::test]
async fn what_is_said_in_a_projects_room_reaches_its_readers_alone() {
  let mut world = World::start("talks-followed").await;
  let feed = world.stream().await;
  let mine = world.project("4", json!({ "name": "Mine" })).await;
  let theirs = world.project("9", json!({ "name": "Theirs" })).await;
  let last = world.project("4", json!({ "name": "Last" })).await;
  let my_room = room_of(&world, "4", &mine).await;
  let their_room = room_of(&world, "9", &theirs).await;
  let last_room = room_of(&world, "4", &last).await;
  let reader = world.as_person("GET", "/events", "4").send().await.expect("a stream");
  let outsider = world.as_person("GET", "/events", "9").send().await.expect("a stream");

  feed.send("event: bot\ndata: not json\n\n".to_owned()).expect("the stream is read");
  said(&feed, "typing", their_room);
  said(&feed, "message", 5_000);
  for kind in ["message", "message-changed", "room-cleared"] {
    said(&feed, kind, my_room);
  }
  said(&feed, "message", last_room);
  said(&feed, "message", their_room);

  assert_eq!(heard_until(outsider, &theirs).await, std::slice::from_ref(&theirs));
  let heard = heard_until(reader, &last).await;
  assert_eq!(heard, vec![mine.clone(), mine.clone(), mine, last.clone()]);
}

#[tokio::test]
async fn a_stream_opened_again_publishes_every_project_with_a_room() {
  let mut world = World::start("talks-reopened").await;
  let _own = world.stream().await;
  let id = world.project("4", json!({ "name": "Shop" })).await;
  let room = room_of(&world, "4", &id).await;
  let app = world.app();
  let mut events = app.events.subscribe();
  let following = tokio::spawn(follow(Arc::clone(&app), Duration::from_millis(5)));

  let feed = world.stream().await;
  said(&feed, "message", room);
  let first = timeout(BOUND, events.recv()).await.expect("an event").expect("the events stand");
  assert_eq!((first.kind, first.project_id), ("project.talked", id.clone()));
  assert_eq!(events.try_recv().map(|event| event.kind), Err(TryRecvError::Empty));

  drop(feed);
  let _again = world.stream().await;
  let missed = timeout(BOUND, events.recv()).await.expect("an event").expect("the events stand");
  assert_eq!((missed.kind, missed.project_id), ("project.talked", id));
  following.abort();
}

#[tokio::test]
async fn an_answer_that_is_no_event_stream_is_a_failure() {
  let receiver = Standin::start().await;
  receiver.answer("GET", "/events", 200, json!({}));
  let upstream = Upstream::at("the receiver", &receiver.address, "token").expect("a client");

  assert!(upstream.open_stream("/events").await.is_err());
}
