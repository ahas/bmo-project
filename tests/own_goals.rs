//! The goals and tags of a person's own list in the global queue (`docs/api.md`, 「Goals of the global queue」): who is
//! refused them, and what bmo-job is told of the person a call is for.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

/// Every call bmo-job was given about goals.
fn goal_calls(world: &World) -> usize {
  let about_goals = |path: &str| {
    ["/goals", "/goal-moves", "/unsorted-items", "/tags"]
      .iter()
      .any(|at| path.starts_with(at))
  };
  world.job.calls().iter().filter(|call| about_goals(&call.path)).count()
}

fn routes() -> [(&'static str, &'static str, Value); 7] {
  [
    ("GET", "/goals", Value::Null),
    ("GET", "/tags", Value::Null),
    ("POST", "/goals", json!({ "title": "Ship" })),
    ("PATCH", "/goals/g1", json!({ "title": "Ship" })),
    ("DELETE", "/goals/g1", Value::Null),
    ("GET", "/unsorted", Value::Null),
    ("PATCH", "/todos", json!({ "items": ["1"], "goal": null })),
  ]
}

async fn refused_everywhere(world: &World, round: Option<&str>) {
  for (method, path, body) in routes() {
    let mut request = world.as_agent(method, path, "u4");
    if let Some(room) = round {
      request = request.header("Round-Room", room);
    }
    if !body.is_null() {
      request = request.json(&body);
    }
    let (status, said) = answered(request).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{method} {path} {said}");
  }
  assert_eq!(goal_calls(world), 0);
}

#[tokio::test]
async fn a_supervisor_of_one_room_reaches_no_list_of_the_global_queue() {
  let world = World::start("own-goals-bound").await;
  let row = json!({ "name": "u4", "label": "Own", "ownerAccount": 4, "boundRoom": 77 });
  world.agency.answer("GET", "/supervisors/u4", 200, row);

  refused_everywhere(&world, None).await;
}

#[tokio::test]
async fn a_round_holding_anothers_words_reaches_no_list_and_one_holding_the_persons_alone_does() {
  let world = World::start("own-goals-shared").await;
  world
    .receiver
    .answer("GET", "/rooms/5/program-room", 200, json!({ "programRoom": 77, "shared": true }));
  let spoken = json!({ "accounts": [4, 9], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, spoken);

  refused_everywhere(&world, Some("5")).await;

  let alone = json!({ "accounts": [4], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, alone);
  let (status, said) = answered(world.as_agent("GET", "/goals", "u4").header("Round-Room", "5")).await;
  assert_eq!(status, StatusCode::OK, "{said}");
}

#[tokio::test]
async fn bmo_job_is_asked_as_the_account_the_call_is_for() {
  let world = World::start("own-goals-account").await;
  world
    .job
    .answer("GET", "/tags", 200, json!({ "items": [{ "id": "t1" }], "more": false }));

  let (status, made) =
    answered(world.as_agent("POST", "/goals", "u4").json(&json!({ "title": "Ship" }))).await;
  assert_eq!(status, StatusCode::CREATED, "{made}");
  answered(world.as_agent("GET", "/unsorted", "u4")).await;
  let (_, tags) = answered(world.as_agent("GET", "/tags", "u4")).await;
  answered(world.as_agent("PATCH", "/todos", "u4").json(&json!({ "items": ["1"], "goal": null }))).await;
  answered(world.as_person("PATCH", "/todos", "4").json(&json!({ "items": ["1"], "goal": null }))).await;

  let set = &world.job.calls_to("POST", "/goals")[0];
  assert_eq!(
    (set.acting.as_str(), &set.body["account"], &set.body["setBy"]),
    ("4", &json!(4), &json!("u4"))
  );
  assert_eq!(set.body.get("scope"), None);
  let listed = &world.job.calls_to("GET", "/goals")[0];
  assert_eq!(listed.acting, "4");
  assert!(listed.path.contains("account=4"), "{}", listed.path);
  let read = &world.job.calls_to("GET", "/tags")[0];
  assert_eq!((read.acting.as_str(), read.path.as_str()), ("4", "/tags?account=4"));
  assert_eq!(tags["items"][0]["id"], "t1");
  let unsorted = &world.job.calls_to("GET", "/unsorted-items")[0];
  assert_eq!(unsorted.acting, "4");
  assert_eq!(unsorted.path, "/unsorted-items?account=4&state=draft%2Copen%2Cleased%2Cheld");
  let moves = world.job.calls_to("POST", "/goal-moves");
  let decided: Vec<(&str, &Value, &Value)> = moves
    .iter()
    .map(|call| (call.acting.as_str(), &call.body["goal"], &call.body["byPerson"]))
    .collect();
  assert_eq!(decided, [("4", &json!("none"), &json!(false)), ("4", &Value::Null, &json!(true))]);
}

#[tokio::test]
async fn a_goal_outside_the_accounts_own_list_is_not_found_and_nothing_is_written() {
  let world = World::start("own-goals-outside").await;
  world.goals.lock().unwrap().push(json!({
    "id": "p", "scope": "project:x", "title": "Theirs", "why": "", "dueAt": null, "state": "planned", "position": 1,
    "setBy": "4", "setAt": 1, "changedAt": 1, "repositories": [], "progress": { "done": 0, "total": 0 },
  }));

  for (method, body) in
    [("GET", Value::Null), ("PATCH", json!({ "title": "Mine" })), ("DELETE", Value::Null)]
  {
    let (status, said) = world.call(method, "/goals/p", "4", body).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{method} {said}");
  }

  assert!(world.job.calls_to("PATCH", "/goals/p").is_empty());
  assert!(world.job.calls_to("DELETE", "/goals/p").is_empty());
}
