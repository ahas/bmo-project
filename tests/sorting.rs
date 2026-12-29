//! The items standing under no goal (`docs/api.md`, 「Items standing unsorted」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

/// What bmo-job answers as the unsorted items.
fn unsorted(world: &World, numbers: &[i64]) {
  let items: Vec<Value> = numbers
    .iter()
    .map(|number| {
      json!({ "id": number, "title": format!("Item {number}"), "state": "draft", "assigneeName": "app" })
    })
    .collect();
  world
    .job
    .answer("GET", "/unsorted-items", 200, json!({ "items": items, "more": false }));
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
async fn each_unsorted_item_is_told_once() {
  let world = World::start("sorting").await;
  let id = world.project("4", json!({ "name": "Sorted" })).await;
  unsorted(&world, &[501, 502]);

  world.beat().await;
  world.beat().await;

  let told = notices(&world);
  assert_eq!(told.len(), 1, "{told:?}");
  assert_eq!(named(&told[0]), [501, 502]);
  assert_eq!((&told[0]["room"], &told[0]["agentOnly"]), (&json!(77), &json!(true)));
  let asked = world.job.calls_to("GET", "/unsorted-items").pop().unwrap().path;
  assert!(asked.ends_with(&format!("scope=project%3A{id}")), "{asked}");
  let (status, listed) = answered(world.as_person("GET", &format!("/projects/{id}/unsorted"), "4")).await;
  assert_eq!(status, StatusCode::OK, "{listed}");
  assert_eq!(
    listed["items"][0],
    json!({ "itemId": "501", "title": "Item 501", "state": "draft", "repository": "app" })
  );

  unsorted(&world, &[501, 502, 510]);
  world.beat().await;

  let told = notices(&world);
  assert_eq!(named(&told[1]), [510], "{told:?}");
}

#[tokio::test]
async fn a_notice_the_receiver_does_not_take_is_sent_again() {
  let world = World::start("sorting-refused").await;
  world.project("4", json!({ "name": "Refused" })).await;
  unsorted(&world, &[501]);
  world.receiver.answer("POST", "/instructions", 503, json!({}));
  world.beat().await;

  world.receiver.forget_last();
  world.beat().await;
  world.beat().await;

  assert_eq!(notices(&world).len(), 2);
}
