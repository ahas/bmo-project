//! The project's checklist (`docs/api.md`, 「Checklist」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

async fn call(world: &World, method: &str, path: &str, account: &str, body: Value) -> (StatusCode, Value) {
  let request = world.as_person(method, path, account);
  let request = if body.is_null() { request } else { request.json(&body) };
  answered(request).await
}

#[tokio::test]
async fn an_editor_keeps_a_checklist_that_raises_nothing_in_the_queue() {
  let world = World::start("checklist").await;
  let id = world.project("4", json!({ "name": "Checklist" })).await;
  for (account, permission) in [("3", "edit"), ("2", "read")] {
    let member = format!("/projects/{id}/members/{account}");
    call(&world, "PUT", &member, "4", json!({ "permission": permission })).await;
  }
  let (_, goal) =
    call(&world, "POST", &format!("/projects/{id}/goals"), "4", json!({ "title": "Ship" })).await;
  let path = format!("/projects/{id}/checklist");

  let (made, first) =
    call(&world, "POST", &path, "3", json!({ "text": "Write", "goal": goal["id"] })).await;
  let (_, second) = call(&world, "POST", &path, "3", json!({ "text": "Read" })).await;
  let entry = |line: &Value| format!("{path}/{}", line["id"].as_str().expect("the line names its id"));

  assert_eq!(made, StatusCode::CREATED, "{first}");
  assert_eq!(first["done"], false);
  assert_eq!(first["goal"], goal["id"]);
  assert_eq!(second["goal"], Value::Null);

  let (refused, _) = call(&world, "POST", &path, "2", json!({ "text": "Mine" })).await;
  let (unchanged, _) = call(&world, "PATCH", &entry(&first), "2", json!({ "done": true })).await;
  let (undeleted, _) = call(&world, "DELETE", &entry(&first), "2", Value::Null).await;
  let (read, listed) = call(&world, "GET", &path, "2", Value::Null).await;

  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert_eq!(unchanged, StatusCode::FORBIDDEN);
  assert_eq!(undeleted, StatusCode::FORBIDDEN);
  assert_eq!(read, StatusCode::OK);
  assert_eq!(listed["items"], json!([first, second]));

  let (unknown, body) = call(&world, "POST", &path, "3", json!({ "text": "Lost", "goal": "none" })).await;
  let (moved_onto, patched) = call(&world, "PATCH", &entry(&second), "3", json!({ "goal": "none" })).await;

  assert_eq!(unknown, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "unknown-goal");
  assert_eq!(moved_onto, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(patched["code"], "unknown-goal");

  let (checked, ticked) =
    call(&world, "PATCH", &entry(&second), "3", json!({ "done": true, "position": 0.5 })).await;
  let (_, reordered) = call(&world, "GET", &path, "3", Value::Null).await;

  assert_eq!(checked, StatusCode::OK, "{ticked}");
  assert_eq!(ticked["done"], true);
  assert_eq!(ticked["text"], "Read");
  assert_eq!(reordered["items"][0]["id"], second["id"]);
  assert_eq!(reordered["items"][1]["id"], first["id"]);

  let goal_path = format!("/projects/{id}/goals/{}", goal["id"].as_str().expect("the goal names its id"));
  let (gone, _) = call(&world, "DELETE", &goal_path, "4", Value::Null).await;
  let (_, unfiled) = call(&world, "GET", &path, "3", Value::Null).await;

  assert_eq!(gone, StatusCode::NO_CONTENT);
  assert_eq!(unfiled["items"][1]["id"], first["id"]);
  assert_eq!(unfiled["items"][1]["goal"], Value::Null);

  let (deleted, _) = call(&world, "DELETE", &entry(&first), "3", Value::Null).await;
  let (again, _) = call(&world, "DELETE", &entry(&first), "3", Value::Null).await;
  let (_, left) = call(&world, "GET", &path, "3", Value::Null).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(again, StatusCode::NOT_FOUND);
  assert_eq!(left["items"], json!([ticked]));
  assert!(world.job.calls_to("POST", "/items").is_empty());
}
