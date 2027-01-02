//! The project's tags (`docs/api.md`, 「Tags」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::world::World;

#[tokio::test]
async fn a_manager_makes_changes_and_deletes_the_tags_every_member_reads() {
  let world = World::start("tags").await;
  let id = world.project("4", json!({ "name": "Tags" })).await;
  world.member(&id, "4", "3", "edit").await;
  let path = format!("/projects/{id}/tags");

  let (made, bug) = world
    .call("POST", &path, "4", json!({ "name": "Bug", "description": "A fault", "color": "red" }))
    .await;
  let (_, idea) = world.call("POST", &path, "4", json!({ "name": "Idea", "color": "sky" })).await;
  let bug_path = format!("{path}/{}", bug["id"].as_str().expect("the tag names its id"));

  assert_eq!(made, StatusCode::CREATED, "{bug}");
  assert_eq!(bug["description"], "A fault");
  assert_eq!(idea["description"], "");

  let (refused, _) = world.call("POST", &path, "3", json!({ "name": "Mine", "color": "red" })).await;
  let (unchanged, _) = world.call("PATCH", &bug_path, "3", json!({ "name": "Mine" })).await;
  let (undeleted, _) = world.call("DELETE", &bug_path, "3", Value::Null).await;
  let (read, listed) = world.call("GET", &path, "3", Value::Null).await;

  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert_eq!(unchanged, StatusCode::FORBIDDEN);
  assert_eq!(undeleted, StatusCode::FORBIDDEN);
  assert_eq!(read, StatusCode::OK);
  assert_eq!(listed["items"], json!([bug, idea]));

  let (colour, hex) = world.call("POST", &path, "4", json!({ "name": "Hex", "color": "#ff0000" })).await;
  let (repeat, twice) = world.call("POST", &path, "4", json!({ "name": "BUG", "color": "teal" })).await;
  let (taken, renamed_onto) = world.call("PATCH", &bug_path, "4", json!({ "name": "idea" })).await;

  assert_eq!(colour, StatusCode::BAD_REQUEST);
  assert_eq!(hex["code"], "bad-request");
  assert_eq!(repeat, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(twice["code"], "duplicate-tag");
  assert_eq!(taken, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(renamed_onto["code"], "duplicate-tag");

  let (changed, defect) = world
    .call("PATCH", &bug_path, "4", json!({ "name": "bug", "color": "amber", "position": 9 }))
    .await;

  assert_eq!(changed, StatusCode::OK, "{defect}");
  assert_eq!(defect["name"], "bug");
  assert_eq!(defect["color"], "amber");
  assert_eq!(defect["description"], "A fault");

  let (deleted, _) = world.call("DELETE", &bug_path, "4", Value::Null).await;
  let (again, _) = world.call("DELETE", &bug_path, "4", Value::Null).await;
  let (_, left) = world.call("GET", &path, "4", Value::Null).await;

  assert_eq!(deleted, StatusCode::NO_CONTENT);
  assert_eq!(again, StatusCode::NOT_FOUND);
  assert_eq!(left["items"], json!([idea]));
}

#[tokio::test]
async fn the_tags_of_every_readable_project_are_listed_and_an_unreadable_one_gives_neither_name_nor_tags() {
  let world = World::start("every-tags").await;
  let mine = world.project("4", json!({ "name": "Mine" })).await;
  let other = world.project("3", json!({ "name": "Theirs" })).await;
  let bug = world.tag("4", &mine, "Bug").await;

  world.tag("3", &other, "Secret").await;

  let (status, listed) = world.call("GET", "/projects/tags", "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK, "{listed}");

  let items = listed["items"].as_array().expect("items");

  assert_eq!(items.len(), 1, "{listed}");
  assert_eq!((&items[0]["project"], &items[0]["name"]), (&json!(mine), &json!("Mine")));
  assert_eq!(items[0]["tags"][0]["id"], json!(bug));
}
