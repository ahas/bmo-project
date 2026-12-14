//! The project's tags (`docs/api.md`, 「Tags」).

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
async fn a_manager_makes_changes_and_deletes_the_tags_every_member_reads() {
  let world = World::start("tags").await;
  let id = world.project("4", json!({ "name": "Tags" })).await;
  call(
    &world,
    "PUT",
    &format!("/projects/{id}/members/3"),
    "4",
    json!({ "permission": "edit" }),
  )
  .await;
  let path = format!("/projects/{id}/tags");

  let (made, bug) = call(
    &world,
    "POST",
    &path,
    "4",
    json!({ "name": "Bug", "description": "A fault", "color": "red" }),
  )
  .await;
  let (_, idea) = call(&world, "POST", &path, "4", json!({ "name": "Idea", "color": "sky" })).await;
  let bug_path = format!("{path}/{}", bug["id"].as_str().expect("the tag names its id"));

  assert_eq!(made, StatusCode::CREATED, "{bug}");
  assert_eq!(bug["description"], "A fault");
  assert_eq!(idea["description"], "");

  let (refused, _) = call(&world, "POST", &path, "3", json!({ "name": "Mine", "color": "red" })).await;
  let (unchanged, _) = call(&world, "PATCH", &bug_path, "3", json!({ "name": "Mine" })).await;
  let (undeleted, _) = call(&world, "DELETE", &bug_path, "3", Value::Null).await;
  let (read, listed) = call(&world, "GET", &path, "3", Value::Null).await;

  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert_eq!(unchanged, StatusCode::FORBIDDEN);
  assert_eq!(undeleted, StatusCode::FORBIDDEN);
  assert_eq!(read, StatusCode::OK);
  assert_eq!(listed["items"], json!([bug, idea]));

  let (colour, hex) = call(&world, "POST", &path, "4", json!({ "name": "Hex", "color": "#ff0000" })).await;
  let (repeat, twice) = call(&world, "POST", &path, "4", json!({ "name": "BUG", "color": "teal" })).await;
  let (taken, renamed_onto) = call(&world, "PATCH", &bug_path, "4", json!({ "name": "idea" })).await;

  assert_eq!(colour, StatusCode::BAD_REQUEST);
  assert_eq!(hex["code"], "bad-request");
  assert_eq!(repeat, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(twice["code"], "duplicate-tag");
  assert_eq!(taken, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(renamed_onto["code"], "duplicate-tag");

  let (changed, defect) = call(
    &world,
    "PATCH",
    &bug_path,
    "4",
    json!({ "name": "bug", "color": "amber", "position": 9 }),
  )
  .await;

  assert_eq!(changed, StatusCode::OK, "{defect}");
  assert_eq!(defect["name"], "bug");
  assert_eq!(defect["color"], "amber");
  assert_eq!(defect["description"], "A fault");

  let (deleted, _) = call(&world, "DELETE", &bug_path, "4", Value::Null).await;
  let (again, _) = call(&world, "DELETE", &bug_path, "4", Value::Null).await;
  let (_, left) = call(&world, "GET", &path, "4", Value::Null).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(again, StatusCode::NOT_FOUND);
  assert_eq!(left["items"], json!([idea]));
}
