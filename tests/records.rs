//! The project's own records: the context, the goals, the issues, the items and sections, the repositories and the
//! brief (`docs/api.md`).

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
async fn the_context_is_written_from_the_version_that_stands() {
  let world = World::start("context").await;
  let id = world.project("4", json!({ "name": "Ctx" })).await;
  let path = format!("/projects/{id}/context");

  let (_, empty) = call(&world, "GET", &path, "4", Value::Null).await;
  let (first, written) =
    call(&world, "PUT", &path, "4", json!({ "text": "What it is.", "version": 0 })).await;
  let (stale, conflict) = call(&world, "PUT", &path, "4", json!({ "text": "Other.", "version": 0 })).await;
  let (large, too) =
    call(&world, "PUT", &path, "4", json!({ "text": "x".repeat(8001), "version": 1 })).await;
  let (_, versions) = call(&world, "GET", &format!("{path}/versions"), "4", Value::Null).await;

  assert_eq!(empty["version"], 0);
  assert_eq!(first, StatusCode::OK);
  assert_eq!(written["version"], 1);
  assert_eq!(written["writtenBy"], "4");
  assert_eq!(stale, StatusCode::CONFLICT);
  assert_eq!(conflict["code"], "version-conflict");
  assert_eq!(large, StatusCode::PAYLOAD_TOO_LARGE);
  assert_eq!(too["code"], "too-large");
  assert_eq!(versions["items"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn the_goal_is_reached_by_the_owner_and_short_goals_list_their_todos() {
  let world = World::start("goals").await;
  let id = world.project("4", json!({ "name": "Goals" })).await;
  answered(
    world
      .as_person("PUT", &format!("/projects/{id}/members/2"), "4")
      .json(&json!({ "permission": "edit" })),
  )
  .await;

  let (written, goal) = call(
    &world,
    "PUT",
    &format!("/projects/{id}/goal"),
    "2",
    json!({ "statement": "It ships.", "conditions": ["Users sign in"], "version": 0 }),
  )
  .await;
  let (not_owner, _) =
    call(&world, "POST", &format!("/projects/{id}/goal/reached"), "2", Value::Null).await;
  let (reached, done) =
    call(&world, "POST", &format!("/projects/{id}/goal/reached"), "4", Value::Null).await;
  assert_eq!(written, StatusCode::OK);
  assert_eq!(goal["conditions"], json!(["Users sign in"]));
  assert_eq!(not_owner, StatusCode::FORBIDDEN);
  assert_eq!(reached, StatusCode::OK);
  assert!(done["reachedAt"].is_number());

  let (made, short) = call(
    &world,
    "POST",
    &format!("/projects/{id}/short-goals"),
    "4",
    json!({ "title": "Sign-in", "why": "First" }),
  )
  .await;
  assert_eq!(made, StatusCode::CREATED);
  let goal_id = short["id"].as_str().unwrap().to_owned();
  call(
    &world,
    "POST",
    &format!("/projects/{id}/workers"),
    "4",
    json!({ "role": "coder", "settings": { "model": "model-a" } }),
  )
  .await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/todos"),
    "4",
    json!({ "title": "Build sign-in", "brief": "Do it", "role": "coder", "goal": goal_id }),
  )
  .await;

  let (_, goals) = call(&world, "GET", &format!("/projects/{id}/short-goals"), "4", Value::Null).await;
  assert_eq!(goals["items"][0]["todos"][0]["title"], "Build sign-in");

  let (_, changed) = call(
    &world,
    "PATCH",
    &format!("/projects/{id}/short-goals/{goal_id}"),
    "4",
    json!({ "state": "reached" }),
  )
  .await;
  let (_, active) = call(&world, "GET", &format!("/projects/{id}/short-goals"), "4", Value::Null).await;
  assert_eq!(changed["state"], "reached");
  assert_eq!(active["items"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn issues_are_numbered_ordered_by_state_and_severity_and_carry_comments() {
  let world = World::start("issues").await;
  let id = world.project("4", json!({ "name": "Issues" })).await;
  let path = format!("/projects/{id}/issues");

  let (made, first) = call(&world, "POST", &path, "4", json!({ "title": "Slow page" })).await;
  call(
    &world,
    "POST",
    &path,
    "4",
    json!({ "title": "Data loss", "severity": "critical", "labels": ["db"] }),
  )
  .await;
  let (_, third) =
    call(&world, "POST", &path, "4", json!({ "title": "Old bug", "severity": "high" })).await;
  let third_id = third["id"].as_str().unwrap();
  call(&world, "PATCH", &format!("{path}/{third_id}"), "4", json!({ "state": "closed" })).await;
  let (bad, refused) = call(&world, "POST", &path, "4", json!({ "title": "X", "assignee": "3" })).await;

  assert_eq!(made, StatusCode::CREATED);
  assert_eq!(first["number"], 1);
  assert_eq!(first["severity"], "normal");
  assert_eq!(bad, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(refused["code"], "not-a-member");

  let (_, listed) = call(&world, "GET", &path, "4", Value::Null).await;
  let titles: Vec<&str> = listed["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|i| i["title"].as_str().unwrap())
    .collect();
  assert_eq!(titles, vec!["Data loss", "Slow page", "Old bug"]);
  let (_, labelled) = call(&world, "GET", &format!("{path}?label=db"), "4", Value::Null).await;
  assert_eq!(labelled["items"].as_array().unwrap().len(), 1);

  let first_id = first["id"].as_str().unwrap();
  let (commented, comment) = call(
    &world,
    "POST",
    &format!("{path}/{first_id}/comments"),
    "4",
    json!({ "body": "Seen on mobile." }),
  )
  .await;
  let (_, shown) = call(&world, "GET", &format!("{path}/{first_id}"), "4", Value::Null).await;
  assert_eq!(commented, StatusCode::CREATED);
  assert_eq!(comment["by"], "4");
  assert_eq!(shown["comments"][0]["body"], "Seen on mobile.");
}

#[tokio::test]
async fn a_thing_is_linked_once_and_sections_order_the_items() {
  let world = World::start("items").await;
  let id = world.project("4", json!({ "name": "Items" })).await;

  let (_, section) =
    call(&world, "POST", &format!("/projects/{id}/sections"), "4", json!({ "name": "Research" })).await;
  let section_id = section["id"].as_str().unwrap().to_owned();
  let link =
    json!({ "source": "note", "kind": "note", "ref": "n1", "why": "The spec", "section": section_id });
  let (made, item) = call(&world, "POST", &format!("/projects/{id}/items"), "4", link.clone()).await;
  let (again, same) = call(&world, "POST", &format!("/projects/{id}/items"), "4", link).await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/items"),
    "4",
    json!({ "source": "drive", "kind": "file", "ref": "f9" }),
  )
  .await;

  assert_eq!(made, StatusCode::CREATED);
  assert_eq!(item["ref"], "n1");
  assert_eq!(item["addedBy"], "4");
  assert_eq!(again, StatusCode::OK);
  assert_eq!(same["id"], item["id"]);

  let (_, listed) = call(&world, "GET", &format!("/projects/{id}/items"), "4", Value::Null).await;
  let refs: Vec<&str> =
    listed["items"].as_array().unwrap().iter().map(|i| i["ref"].as_str().unwrap()).collect();
  assert_eq!(refs, vec!["n1", "f9"]);

  call(&world, "DELETE", &format!("/projects/{id}/sections/{section_id}"), "4", Value::Null).await;
  let item_id = item["id"].as_str().unwrap();
  let (_, after) =
    call(&world, "GET", &format!("/projects/{id}/items?source=note"), "4", Value::Null).await;
  assert!(after["items"][0]["section"].is_null());
  let (unlinked, _) =
    call(&world, "DELETE", &format!("/projects/{id}/items/{item_id}"), "4", Value::Null).await;
  assert_eq!(unlinked, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_repository_agency_does_not_hold_is_refused() {
  let world = World::start("repositories").await;
  let id = world.project("4", json!({ "name": "Code" })).await;

  let (held, included) =
    call(&world, "PUT", &format!("/projects/{id}/repositories/app"), "4", Value::Null).await;
  let (unknown, body) =
    call(&world, "PUT", &format!("/projects/{id}/repositories/nowhere"), "4", Value::Null).await;

  assert_eq!(held, StatusCode::OK);
  assert_eq!(included["repository"], "app");
  assert_eq!(unknown, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "unknown-repository");
}

#[tokio::test]
async fn the_brief_lays_out_context_goals_and_open_issues_most_severe_first() {
  let world = World::start("brief").await;
  let id = world.project("4", json!({ "name": "Briefed" })).await;
  call(
    &world,
    "PUT",
    &format!("/projects/{id}/context"),
    "4",
    json!({ "text": "We build a shop.", "version": 0 }),
  )
  .await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/short-goals"),
    "4",
    json!({ "title": "Checkout" }),
  )
  .await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/issues"),
    "4",
    json!({ "title": "Minor", "severity": "low" }),
  )
  .await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/issues"),
    "4",
    json!({ "title": "Major", "severity": "critical" }),
  )
  .await;

  let (status, brief) = call(&world, "GET", &format!("/projects/{id}/brief"), "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK);
  let text = brief["text"].as_str().unwrap();
  assert!(text.contains("We build a shop."));
  assert!(text.contains("Checkout"));
  assert!(text.find("Major").unwrap() < text.find("Minor").unwrap());
  assert_eq!(brief["issues"][0]["title"], "Major");
}

#[tokio::test]
async fn an_item_is_resolved_and_read_by_its_source_for_the_reader_alone() {
  let world = World::start("sources").await;
  let id = world.project("4", json!({ "name": "Sourced" })).await;
  answered(
    world
      .as_person("PUT", &format!("/projects/{id}/members/2"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  let (_, item) = call(
    &world,
    "POST",
    &format!("/projects/{id}/items"),
    "4",
    json!({ "source": "note", "kind": "note", "ref": "n1" }),
  )
  .await;
  call(
    &world,
    "POST",
    &format!("/projects/{id}/items"),
    "4",
    json!({ "source": "drive", "kind": "file", "ref": "f1" }),
  )
  .await;
  let item_id = item["id"].as_str().unwrap();

  let (_, owner) = call(&world, "GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (_, other) = call(&world, "GET", &format!("/projects/{id}/open"), "2", Value::Null).await;
  let (read, text) =
    call(&world, "GET", &format!("/projects/{id}/items/{item_id}/text"), "4", Value::Null).await;
  let (refused, _) =
    call(&world, "GET", &format!("/projects/{id}/items/{item_id}/text"), "2", Value::Null).await;

  assert_eq!(owner["items"][0]["resolved"]["title"], "Spec");
  assert_eq!(owner["items"][1]["resolved"]["state"], "unreachable");
  assert_eq!(other["items"][0]["resolved"]["state"], "refused");
  assert!(other["items"][0]["resolved"].get("title").is_none());
  assert!(owner["brief"]["text"].as_str().unwrap().contains("Sourced"));
  assert_eq!(read, StatusCode::OK);
  assert_eq!(text["text"], "The spec says ship.");
  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert_eq!(world.note.calls_to("POST", "/resolve").len(), 2);
}

#[tokio::test]
async fn a_source_named_by_its_own_settings_file_is_read_under_the_contracts_path() {
  let world = World::start_over_own_settings("source-road").await;
  let id = world.project("4", json!({ "name": "Road" })).await;
  let (_, item) = call(
    &world,
    "POST",
    &format!("/projects/{id}/items"),
    "4",
    json!({ "source": "note", "kind": "note", "ref": "n1" }),
  )
  .await;
  let item_id = item["id"].as_str().unwrap();

  let (found, things) = call(&world, "GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, opened) = call(&world, "GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (read, content) =
    call(&world, "GET", &format!("/projects/{id}/items/{item_id}/text"), "4", Value::Null).await;

  assert_eq!(found, StatusCode::OK, "{things}");
  assert_eq!(things["items"][0]["title"], "Spec");
  assert_eq!(opened["items"][0]["resolved"]["title"], "Spec");
  assert_eq!(read, StatusCode::OK);
  assert_eq!(content["text"], "The spec says ship.");
  // Every read went where the contract stands, with the token that file keeps. The bare reads, which this source
  // answers nowhere, were never asked: a deployment that names its sources by their own settings files reaches the
  // contract through its path, never through the listening address alone.
  for (method, path) in [
    ("GET", "/project-source/find"),
    ("POST", "/project-source/resolve"),
    ("GET", "/project-source/read"),
  ] {
    let asked = world.note.calls_to(method, path);
    assert_eq!(asked.len(), 1, "{method} {path}");
    assert_eq!(asked[0].token, "note-token");
  }
  assert!(world.note.calls_to("POST", "/resolve").is_empty());
}

#[tokio::test]
async fn a_source_that_refuses_is_not_told_as_one_that_did_not_answer() {
  let world = World::start("source-refused").await;
  let id = world.project("4", json!({ "name": "Refused" })).await;
  let (_, linked) = call(
    &world,
    "POST",
    &format!("/projects/{id}/items"),
    "4",
    json!({ "source": "note", "kind": "note", "ref": "n1" }),
  )
  .await;
  let item_id = linked["id"].as_str().unwrap();

  // The source answers every read, and turns the reader away.
  world
    .note
    .on(|_| Some((StatusCode::FORBIDDEN, json!({ "code": "forbidden", "error": "not for you" }))));
  let (refused, refusal) = call(&world, "GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, turned_away) = call(&world, "GET", &format!("/projects/{id}/open"), "4", Value::Null).await;

  // The source answers nothing usefully: it fails.
  world
    .note
    .on(|_| Some((StatusCode::INTERNAL_SERVER_ERROR, json!({ "code": "failed" }))));
  let (failed, failure) = call(&world, "GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, silent) = call(&world, "GET", &format!("/projects/{id}/open"), "4", Value::Null).await;

  // The source answers the whole read as a road it has not: 404 is its own word on the call, not silence.
  world
    .note
    .on(|_| Some((StatusCode::NOT_FOUND, json!({ "code": "no-route", "error": "no route" }))));
  let (missing, miss) = call(&world, "GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, off_road) = call(&world, "GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (off_road_text, _) =
    call(&world, "GET", &format!("/projects/{id}/items/{item_id}/text"), "4", Value::Null).await;

  assert_eq!(refused, StatusCode::FORBIDDEN, "{refusal}");
  assert_eq!(refusal["code"], "forbidden");
  assert_eq!(turned_away["items"][0]["resolved"]["state"], "refused");
  assert_eq!(failed, StatusCode::BAD_GATEWAY, "{failure}");
  assert_eq!(failure["code"], "unreachable");
  assert_eq!(silent["items"][0]["resolved"]["state"], "unreachable");
  assert_eq!(missing, StatusCode::NOT_FOUND, "{miss}");
  assert_eq!(miss["code"], "not-found");
  assert_eq!(off_road["items"][0]["resolved"]["state"], "refused");
  assert_eq!(off_road_text, StatusCode::FORBIDDEN);
}
