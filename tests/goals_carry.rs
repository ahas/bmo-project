//! The goals a project kept here, carried to bmo-job (`docs/api.md`, 「The beat」).

use axum::http::StatusCode;
use bmo_project::store::{STEPS, Store};
use serde_json::{Value, json};

use crate::support::{Scratch, answered};
use crate::world::World;

/// A service over a store that held two goals before they were bmo-job's, with bmo-job refusing the second.
async fn started_before(name: &str) -> World {
  let scratch = Scratch::make(name);
  let connection = rusqlite::Connection::open(scratch.join("project.db")).expect("the store opens");
  let before = STEPS.len() - 1;
  for step in &STEPS[..before] {
    connection.execute_batch(step).expect("the step is taken");
  }
  connection.pragma_update(None, "user_version", before).expect("the version is kept");
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at, room)
         VALUES ('old', 'A', '1', '4', '4', 1, 1, '77');
       INSERT INTO goals (id, project, title, why, due_at, state, position, set_by, set_at, changed_at)
         VALUES ('a1', 'old', 'Open the shop', 'So it sells', 9, 'active', 1.5, '4', 2, 3),
                ('a2', 'old', 'Paint it', '', NULL, 'done', 2, 'helper', 4, 5);
       INSERT INTO goal_repositories (goal, repository) VALUES ('a1', 'site'), ('a1', 'app');",
    )
    .expect("the rows are written");
  drop(connection);
  let world = World::start_over(scratch).await;
  world.job.answer("PUT", "/goals/a2", 503, json!({}));
  world
}

#[tokio::test]
async fn an_interrupted_carry_is_taken_again_and_no_empty_list_is_answered_meanwhile() {
  let world = started_before("carry").await;
  let goals = "/projects/old/goals";

  let (status, body) = answered(world.as_person("GET", goals, "4")).await;
  world.beat().await;

  assert_eq!(
    (status, body["code"].as_str()),
    (StatusCode::BAD_GATEWAY, Some("unreachable")),
    "{body}"
  );
  assert!(world.pending_steps("old").contains(&"goals-carry".to_owned()));
  assert!(world.job.calls_to("GET", "/unsorted-items").is_empty(), "nothing is told as unsorted");

  world.job.forget_last();
  let (status, listed) = answered(world.as_person("GET", goals, "4")).await;

  assert_eq!(status, StatusCode::OK, "{listed}");
  assert!(!world.pending_steps("old").contains(&"goals-carry".to_owned()));
  let held: Vec<Value> = world.goals.lock().unwrap().clone();
  let carried = |id: &str| {
    let mut goal = held.iter().find(|goal| goal["id"] == id).expect("the goal is carried").clone();
    goal.as_object_mut().unwrap().remove("progress");
    goal
  };
  assert_eq!(
    carried("a1"),
    json!({ "id": "a1", "scope": "project:old", "title": "Open the shop", "why": "So it sells", "dueAt": 9,
      "state": "active", "position": 1.5, "repositories": ["app", "site"], "setBy": "4", "setAt": 2, "changedAt": 3 })
  );
  assert_eq!(
    carried("a2"),
    json!({ "id": "a2", "scope": "project:old", "title": "Paint it", "why": "", "dueAt": null, "state": "done",
      "position": 2.0, "repositories": [], "setBy": "helper", "setAt": 4, "changedAt": 5 })
  );
  let kept: i64 = Store::open(&world.store_path())
    .expect("the store opens")
    .with(|db| db.query_row("SELECT COUNT(*) FROM goals", [], |row| row.get(0)))
    .expect("the old rows read");
  assert_eq!(kept, 2, "the old rows stay");
}

#[tokio::test]
async fn a_carried_goal_is_never_written_over_by_the_old_row() {
  let world = started_before("carry-once").await;
  world.job.forget_last();
  let (edited, body) = answered(
    world
      .as_person("PATCH", "/projects/old/goals/a1", "4")
      .json(&json!({ "title": "Later words" })),
  )
  .await;
  assert_eq!(edited, StatusCode::OK, "{body}");

  world.beat().await;

  assert_eq!(world.job.calls_to("PUT", "/goals/a1").len(), 1);
}
