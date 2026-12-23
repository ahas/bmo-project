//! The items standing under no goal (`docs/api.md`, 「Items standing unsorted」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

async fn goal(world: &World, id: &str, state: &str) -> String {
  let goals = format!("/projects/{id}/goals");
  let (_, goal) = answered(world.as_person("POST", &goals, "4").json(&json!({ "title": state }))).await;
  let goal = goal["id"].as_str().unwrap().to_owned();
  answered(
    world
      .as_person("PATCH", &format!("{goals}/{goal}"), "4")
      .json(&json!({ "state": state })),
  )
  .await;
  goal
}

/// Lays an item in the project's queue as any road into bmo-job may leave it.
fn filed(world: &World, id: &str, number: i64, state: &str, labels: Value, raised_by: Option<i64>) {
  // Later than any goal of the test was done.
  let created = i64::MAX;
  world.items.lock().unwrap().push(json!({
    "id": number.to_string(), "queueName": format!("project-{id}"), "title": format!("Item {number}"),
    "state": state, "labels": labels, "raisedBy": raised_by, "createdAt": created, "assigneeName": "app",
  }));
}

fn notices(world: &World) -> Vec<Value> {
  world
    .receiver
    .calls_to("POST", "/instructions")
    .into_iter()
    .map(|call| call.body)
    .collect()
}

fn named(notice: &Value) -> Vec<i64> {
  let text = notice["said"]["fact"].as_str().unwrap();
  text
    .lines()
    .filter_map(|line| line.strip_prefix("- #")?.split(' ').next()?.parse().ok())
    .collect()
}

#[tokio::test]
async fn each_unsorted_item_is_told_once_and_a_follow_up_takes_its_source_s_goal() {
  let world = World::start("sorting").await;
  let id = world.project("4", json!({ "name": "Sorted" })).await;
  let (open, done) = (goal(&world, &id, "active").await, goal(&world, &id, "done").await);
  filed(&world, &id, 501, "draft", json!({}), None);
  filed(&world, &id, 502, "done", json!({ "goal": "deleted" }), None);
  filed(&world, &id, 503, "open", json!({ "goal": "none" }), None);
  filed(&world, &id, 504, "open", json!({ "goal-by": "person" }), None);
  filed(&world, &id, 505, "open", json!({ "goal": done }), None);
  filed(&world, &id, 506, "done", json!({ "goal": done }), None);
  filed(&world, &id, 507, "dropped", json!({}), None);
  filed(&world, &id, 508, "open", json!({ "goal": open }), None);
  filed(&world, &id, 509, "draft", json!({}), Some(508));

  world.beat().await;
  world.beat().await;

  let told = notices(&world);
  assert_eq!(told.len(), 1, "{told:?}");
  assert_eq!(named(&told[0]), [501, 502, 505]);
  assert_eq!((&told[0]["room"], &told[0]["agentOnly"]), (&json!(77), &json!(true)));
  assert_eq!(world.items.lock().unwrap()[8]["labels"]["goal"], open);
  let (status, listed) = answered(world.as_person("GET", &format!("/projects/{id}/unsorted"), "4")).await;
  assert_eq!(status, StatusCode::OK, "{listed}");
  assert_eq!(
    listed["items"][0],
    json!({ "itemId": "501", "title": "Item 501", "state": "draft", "repository": "app" })
  );
  assert_eq!(listed["items"].as_array().unwrap().len(), 3);

  filed(&world, &id, 510, "draft", json!({}), None);
  world.beat().await;

  let told = notices(&world);
  assert_eq!(named(&told[1]), [510], "{told:?}");
}

#[tokio::test]
async fn a_notice_the_receiver_does_not_take_is_sent_again() {
  let world = World::start("sorting-refused").await;
  let id = world.project("4", json!({ "name": "Refused" })).await;
  filed(&world, &id, 501, "draft", json!({}), None);
  world.receiver.answer("POST", "/instructions", 503, json!({}));
  world.beat().await;

  world.receiver.forget_last();
  world.beat().await;
  world.beat().await;

  assert_eq!(notices(&world).len(), 2);
}
