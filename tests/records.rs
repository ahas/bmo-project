//! The project's own records: the context, the goals, the issues, the items and sections, the repositories and the
//! brief (`docs/api.md`).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::standin::Standin;
use crate::support::answered;
use crate::world::{KEY, World, attachment};

#[tokio::test]
async fn the_context_is_written_from_the_version_that_stands() {
  let world = World::start("context").await;
  let id = world.project("4", json!({ "name": "Ctx" })).await;
  let path = format!("/projects/{id}/context");

  let (_, empty) = world.call("GET", &path, "4", Value::Null).await;
  let (first, written) =
    world.call("PUT", &path, "4", json!({ "text": "What it is.", "version": 0 })).await;
  let (stale, conflict) = world.call("PUT", &path, "4", json!({ "text": "Other.", "version": 0 })).await;
  let (large, too) = world.call("PUT", &path, "4", json!({ "text": "x".repeat(8001), "version": 1 })).await;
  let (_, versions) = world.call("GET", &format!("{path}/versions"), "4", Value::Null).await;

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

/// The project's own coder, so an item raised into its queue names a worker of the role.
async fn coder(world: &World, project: &str) {
  world
    .call(
      "POST",
      &format!("/projects/{project}/workers"),
      "4",
      json!({ "role": "coder", "settings": { "model": "model-a" } }),
    )
    .await;
}

/// A TODO item raised into the project's queue by account 4, answered as bmo-job holds it.
async fn raised(world: &World, project: &str, todo: Value) -> Value {
  let mut body = todo.as_object().expect("a TODO item of the project's queue").clone();
  body.entry("goalText").or_insert(json!("Do it."));
  body.entry("role").or_insert(json!("coder"));
  let (status, item) = world.call("POST", &format!("/projects/{project}/todos"), "4", json!(body)).await;
  assert_eq!(status, StatusCode::CREATED, "{item}");
  item
}

/// The id an answer carries, taken out for the calls that name the thing it stands for.
fn key_of(answer: &Value, field: &str) -> String {
  answer[field].as_str().expect("the answer names its key").to_owned()
}

/// bmo-job's own state for one of the project's items, as its worker or a member left it.
fn leave_item_at(world: &World, item: &str, state: &str) {
  let mut held = world.items.lock().unwrap();
  let standing = held
    .iter_mut()
    .find(|held| held["id"].as_str() == Some(item))
    .expect("bmo-job holds the item");
  standing["state"] = json!(state);
}

/// The goals of a project, as its route answers them.
async fn goals_of(world: &World, project: &str, query: &str) -> Value {
  let (status, listed) =
    world.call("GET", &format!("/projects/{project}/goals{query}"), "4", Value::Null).await;
  assert_eq!(status, StatusCode::OK);
  listed
}

#[tokio::test]
async fn a_goal_holds_its_items_and_counts_their_states_as_its_progress() {
  let world = World::start("goals").await;
  let id = world.project("4", json!({ "name": "Goals" })).await;
  coder(&world, &id).await;
  world.member(&id, "4", "3", "read").await;

  let (made, goal) = world
    .call(
      "POST",
      &format!("/projects/{id}/goals"),
      "4",
      json!({ "title": "Release 1.0", "why": "The first cut", "dueAt": 1_800_000_000_000_i64 }),
    )
    .await;
  let goal_id = key_of(&goal, "id");
  assert_eq!(made, StatusCode::CREATED);
  assert_eq!(goal["state"], "planned");
  assert_eq!(goal["dueAt"], 1_800_000_000_000_i64);
  assert_eq!(goal["repositories"].as_array().unwrap().len(), 0);
  assert_eq!(goal["progress"]["total"], 0);

  let (outside, _) = world
    .call("POST", &format!("/projects/{id}/goals"), "3", json!({ "title": "Not yours" }))
    .await;
  assert_eq!(outside, StatusCode::FORBIDDEN);

  let first = raised(&world, &id, json!({ "title": "Sign in", "goal": goal_id })).await;
  let second = raised(&world, &id, json!({ "title": "Checkout", "goal": goal_id })).await;
  leave_item_at(&world, &key_of(&first, "id"), "done");
  leave_item_at(&world, &key_of(&second, "id"), "dropped");

  let listed = goals_of(&world, &id, "").await;
  assert_eq!(listed["items"].as_array().unwrap().len(), 1);
  let standing = &listed["items"][0];
  assert_eq!(standing["title"], "Release 1.0");
  assert_eq!(standing["todos"].as_array().unwrap().len(), 2);
  assert_eq!(standing["progress"]["done"], 1);
  assert_eq!(standing["progress"]["total"], 1);

  let (changed, _) = world
    .call("PATCH", &format!("/projects/{id}/goals/{goal_id}"), "4", json!({ "state": "done" }))
    .await;
  let after = goals_of(&world, &id, "").await;
  assert_eq!(changed, StatusCode::OK);
  assert_eq!(after["items"][0]["state"], "done");
  assert_eq!(after["items"][0]["progress"]["done"], 1);

  assert_eq!(
    goals_of(&world, &id, "?state=done").await["items"].as_array().unwrap().len(),
    1,
    "the goal set done stands among the done"
  );
  assert_eq!(
    goals_of(&world, &id, "?state=planned").await["items"].as_array().unwrap().len(),
    0,
    "and no longer among the planned"
  );

  let (old_state, _) = world
    .call("PATCH", &format!("/projects/{id}/goals/{goal_id}"), "4", json!({ "state": "reached" }))
    .await;
  assert_eq!(old_state, StatusCode::BAD_REQUEST);

  let (absent, _) = world.call("GET", &format!("/projects/{id}/goals/nowhere"), "4", Value::Null).await;
  assert_eq!(absent, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_goal_concerns_the_project_repositories_it_chose() {
  let world = World::start("goal-repositories").await;
  let id = world.project("4", json!({ "name": "Repos" })).await;
  coder(&world, &id).await;
  for repository in ["app", "site"] {
    world
      .call("PUT", &format!("/projects/{id}/repositories/{repository}"), "4", Value::Null)
      .await;
  }

  let (_, goal) = world
    .call(
      "POST",
      &format!("/projects/{id}/goals"),
      "4",
      json!({ "title": "The shop", "repositories": ["app", "site"] }),
    )
    .await;
  let goal_id = key_of(&goal, "id");
  assert_eq!(goal["repositories"], json!(["app", "site"]));

  let (outside, body) = world
    .call(
      "POST",
      &format!("/projects/{id}/goals"),
      "4",
      json!({ "title": "Elsewhere", "repositories": ["nowhere"] }),
    )
    .await;
  assert_eq!(outside, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "not-in-project");

  // The goal narrows what an item under it is filed to; an item of the project as a whole keeps the whole set.
  world
    .call(
      "PATCH",
      &format!("/projects/{id}/goals/{goal_id}"),
      "4",
      json!({ "repositories": ["app"] }),
    )
    .await;
  let (narrowed, body) = world.call("POST",
    &format!("/projects/{id}/todos"),
    "4",
    json!({ "title": "Ledger", "goalText": "Do it.", "role": "coder", "goal": goal_id, "repository": "site" }),
  )
  .await;
  assert_eq!(narrowed, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "not-in-goal");
  let (_, inside) = world.call("POST",
    &format!("/projects/{id}/todos"),
    "4",
    json!({ "title": "Basket", "goalText": "Do it.", "role": "coder", "goal": goal_id, "repository": "app" }),
  )
  .await;
  assert_eq!(inside["labels"]["goal"], goal_id);

  // An item already filed to a repository the goal does not concern is not moved into it.
  let ledger = raised(&world, &id, json!({ "title": "Ledger page", "repository": "site" })).await;
  let (moved, body) = world
    .call(
      "PATCH",
      &format!("/projects/{id}/todos/{}", key_of(&ledger, "id")),
      "4",
      json!({ "goal": goal_id }),
    )
    .await;
  assert_eq!(moved, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "not-in-goal");

  // A repository leaving the project leaves every goal's choice with it, and a goal left with no choice of its
  // own concerns all of the ones the project still holds.
  answered(world.as_person("DELETE", &format!("/projects/{id}/repositories/app"), "4")).await;
  let after = goals_of(&world, &id, "").await;
  assert_eq!(
    after["items"][0]["repositories"],
    json!([]),
    "the goal's choice lost the repository with the project"
  );
  let (_, wide) = world.call("POST",
    &format!("/projects/{id}/todos"),
    "4",
    json!({ "title": "Stock", "goalText": "Do it.", "role": "coder", "goal": goal_id, "repository": "site" }),
  )
  .await;
  assert_eq!(wide["labels"]["goal"], goal_id, "and an item under it is filed to the one left");
}

#[tokio::test]
async fn a_deleted_goal_leaves_its_items_standing_under_no_goal() {
  let world = World::start("goal-removal").await;
  let id = world.project("4", json!({ "name": "Moving" })).await;
  coder(&world, &id).await;

  let (_, ship) = world
    .call("POST", &format!("/projects/{id}/goals"), "4", json!({ "title": "Ship" }))
    .await;
  let (_, next) = world
    .call("POST", &format!("/projects/{id}/goals"), "4", json!({ "title": "Next" }))
    .await;
  let (ship_id, next_id) = (key_of(&ship, "id"), key_of(&next, "id"));

  let first = raised(&world, &id, json!({ "title": "Under Ship", "goal": ship_id })).await;
  let stray = raised(&world, &id, json!({ "title": "No goal" })).await;

  let (_, listed) = world.call("GET", &format!("/projects/{id}/todos?goal=none"), "4", Value::Null).await;
  let names: Vec<&str> = listed["items"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(|item| item["title"].as_str())
    .collect();
  assert_eq!(names, ["No goal"]);

  // The item naming a goal the project no longer holds reads under no goal, which is where deleting one leaves it.
  let (moved, _) = world
    .call(
      "PATCH",
      &format!("/projects/{id}/todos/{}", key_of(&stray, "id")),
      "4",
      json!({ "goal": next_id }),
    )
    .await;
  assert_eq!(moved, StatusCode::OK);
  assert_eq!(goals_of(&world, &id, "").await["items"][1]["todos"].as_array().unwrap().len(), 1);

  let (unknown, body) = world
    .call(
      "PATCH",
      &format!("/projects/{id}/todos/{}", key_of(&first, "id")),
      "4",
      json!({ "goal": "nowhere" }),
    )
    .await;
  assert_eq!(unknown, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "unknown-goal");

  let (taken, _) = world.call("DELETE", &format!("/projects/{id}/goals/{ship_id}"), "4", Value::Null).await;
  assert_eq!(taken, StatusCode::NO_CONTENT);

  let (_, goalless) = world.call("GET", &format!("/projects/{id}/todos?goal=none"), "4", Value::Null).await;
  let names: Vec<&str> = goalless["items"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(|item| item["title"].as_str())
    .collect();
  assert_eq!(names, ["Under Ship"], "the item stands, its goal gone, under no goal");
  assert_eq!(
    goals_of(&world, &id, "").await["items"].as_array().unwrap().len(),
    1,
    "and the queue kept it while the goal went"
  );

  let (again, _) = world.call("DELETE", &format!("/projects/{id}/goals/{ship_id}"), "4", Value::Null).await;
  assert_eq!(again, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn issues_are_numbered_ordered_by_state_and_severity_and_carry_comments() {
  let world = World::start("issues").await;
  let id = world.project("4", json!({ "name": "Issues" })).await;
  let path = format!("/projects/{id}/issues");

  let (made, first) = world.call("POST", &path, "4", json!({ "title": "Slow page" })).await;
  world
    .call(
      "POST",
      &path,
      "4",
      json!({ "title": "Data loss", "severity": "critical", "labels": ["db"] }),
    )
    .await;
  let (_, third) = world.call("POST", &path, "4", json!({ "title": "Old bug", "severity": "high" })).await;
  let third_id = third["id"].as_str().unwrap();
  world
    .call("PATCH", &format!("{path}/{third_id}"), "4", json!({ "state": "closed" }))
    .await;
  let (bad, refused) = world.call("POST", &path, "4", json!({ "title": "X", "assignee": "3" })).await;

  assert_eq!(made, StatusCode::CREATED);
  assert_eq!(first["number"], 1);
  assert_eq!(first["severity"], "normal");
  assert_eq!(bad, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(refused["code"], "not-a-member");

  let (_, listed) = world.call("GET", &path, "4", Value::Null).await;
  let titles: Vec<&str> = listed["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|i| i["title"].as_str().unwrap())
    .collect();
  assert_eq!(titles, vec!["Data loss", "Slow page", "Old bug"]);
  let (_, labelled) = world.call("GET", &format!("{path}?label=db"), "4", Value::Null).await;
  assert_eq!(labelled["items"].as_array().unwrap().len(), 1);

  let first_id = first["id"].as_str().unwrap();
  let (commented, comment) = world
    .call(
      "POST",
      &format!("{path}/{first_id}/comments"),
      "4",
      json!({ "body": "Seen on mobile." }),
    )
    .await;
  let (_, shown) = world.call("GET", &format!("{path}/{first_id}"), "4", Value::Null).await;
  assert_eq!(commented, StatusCode::CREATED);
  assert_eq!(comment["by"], "4");
  assert_eq!(shown["comments"][0]["body"], "Seen on mobile.");
}

#[tokio::test]
async fn an_issue_carries_the_tags_put_on_it_until_they_are_deleted() {
  let world = World::start("issue-tags").await;
  let id = world.project("4", json!({ "name": "Tagged" })).await;
  let other = world.project("4", json!({ "name": "Other" })).await;
  let (bug, idea) = (world.tag("4", &id, "Bug").await, world.tag("4", &id, "Idea").await);
  let foreign = world.tag("4", &other, "Foreign").await;
  let (_, issue) = world
    .call("POST", &format!("/projects/{id}/issues"), "4", json!({ "title": "Slow page" }))
    .await;
  let path = format!("/projects/{id}/issues/{}", key_of(&issue, "id"));

  let (tagged, marked) = world.call("PATCH", &path, "4", json!({ "tags": [idea, bug, idea] })).await;
  let (refused, why) = world.call("PATCH", &path, "4", json!({ "tags": [foreign] })).await;
  let (_, kept) = world.call("PATCH", &path, "4", json!({ "severity": "high" })).await;

  assert_eq!(issue["tags"], json!([]));
  assert_eq!(tagged, StatusCode::OK, "{marked}");
  assert_eq!(marked["tags"], json!([idea, bug]));
  assert_eq!(refused, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(why["code"], "unknown-tag");
  assert_eq!(kept["tags"], json!([idea, bug]));

  world.call("DELETE", &format!("/projects/{id}/tags/{idea}"), "4", Value::Null).await;
  let (_, listed) = world.call("GET", &format!("/projects/{id}/issues"), "4", Value::Null).await;
  let (_, bare) = world.call("PATCH", &path, "4", json!({ "tags": [] })).await;

  assert_eq!(listed["items"][0]["tags"], json!([bug]));
  assert_eq!(bare["tags"], json!([]));
}

#[tokio::test]
async fn a_thing_is_linked_once_and_sections_order_the_items() {
  let world = World::start("items").await;
  let id = world.project("4", json!({ "name": "Items" })).await;

  let (_, section) = world
    .call("POST", &format!("/projects/{id}/sections"), "4", json!({ "name": "Research" }))
    .await;
  let section_id = section["id"].as_str().unwrap().to_owned();
  let link =
    json!({ "source": "note", "kind": "note", "ref": "n1", "why": "The spec", "section": section_id });
  let (made, item) = world.call("POST", &format!("/projects/{id}/items"), "4", link.clone()).await;
  let (again, same) = world.call("POST", &format!("/projects/{id}/items"), "4", link).await;
  world
    .call(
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

  let (_, listed) = world.call("GET", &format!("/projects/{id}/items"), "4", Value::Null).await;
  let refs: Vec<&str> =
    listed["items"].as_array().unwrap().iter().map(|i| i["ref"].as_str().unwrap()).collect();
  assert_eq!(refs, vec!["n1", "f9"]);

  world
    .call("DELETE", &format!("/projects/{id}/sections/{section_id}"), "4", Value::Null)
    .await;
  let item_id = item["id"].as_str().unwrap();
  let (_, after) = world.call("GET", &format!("/projects/{id}/items?source=note"), "4", Value::Null).await;
  assert!(after["items"][0]["section"].is_null());
  let (unlinked, _) =
    world.call("DELETE", &format!("/projects/{id}/items/{item_id}"), "4", Value::Null).await;
  assert_eq!(unlinked, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_link_of_an_undeclared_source_or_kind_is_refused() {
  let world = World::start("undeclared").await;
  let id = world.project("4", json!({ "name": "Declared" })).await;
  let path = format!("/projects/{id}/items");

  let (kind, wrong) = world
    .call("POST", &path, "4", json!({ "source": "note", "kind": "record", "ref": "n1" }))
    .await;
  let (source, unnamed) = world
    .call("POST", &path, "4", json!({ "source": "nowhere", "kind": "note", "ref": "n1" }))
    .await;
  let (_, none) = world.call("GET", &path, "4", Value::Null).await;
  let (held, _) = world
    .call("POST", &path, "4", json!({ "source": "note", "kind": "note", "ref": "n1" }))
    .await;

  assert_eq!(kind, StatusCode::BAD_REQUEST);
  assert_eq!(wrong["code"], "bad-request");
  assert!(wrong["error"].as_str().unwrap().ends_with("its kinds are: note, memo."), "{wrong}");
  assert_eq!(source, StatusCode::BAD_REQUEST);
  assert!(unnamed["error"].as_str().unwrap().contains("note (note, memo)"), "{unnamed}");
  assert!(none["items"].as_array().unwrap().is_empty());
  assert_eq!(held, StatusCode::CREATED);
}

#[tokio::test]
async fn a_repository_agency_does_not_hold_is_refused() {
  let world = World::start("repositories").await;
  let id = world.project("4", json!({ "name": "Code" })).await;

  let (held, included) =
    world.call("PUT", &format!("/projects/{id}/repositories/app"), "4", Value::Null).await;
  let (unknown, body) = world
    .call("PUT", &format!("/projects/{id}/repositories/nowhere"), "4", Value::Null)
    .await;

  assert_eq!(held, StatusCode::OK);
  assert_eq!(included["repository"], "app");
  assert_eq!(unknown, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(body["code"], "unknown-repository");
}

#[tokio::test]
async fn the_brief_lays_out_context_goals_and_open_issues_most_severe_first() {
  let world = World::start("brief").await;
  let id = world.project("4", json!({ "name": "Briefed" })).await;
  world
    .call(
      "PUT",
      &format!("/projects/{id}/context"),
      "4",
      json!({ "text": "We build a shop.", "version": 0 }),
    )
    .await;
  let (_, active) = world
    .call(
      "POST",
      &format!("/projects/{id}/goals"),
      "4",
      json!({ "title": "Checkout", "why": "So carts close" }),
    )
    .await;
  world
    .call(
      "PATCH",
      &format!("/projects/{id}/goals/{}", active["id"].as_str().unwrap()),
      "4",
      json!({ "state": "active" }),
    )
    .await;
  let (_, later) = world
    .call("POST", &format!("/projects/{id}/goals"), "4", json!({ "title": "Planned later" }))
    .await;
  world
    .call(
      "POST",
      &format!("/projects/{id}/issues"),
      "4",
      json!({ "title": "Minor", "severity": "low" }),
    )
    .await;
  world
    .call(
      "POST",
      &format!("/projects/{id}/issues"),
      "4",
      json!({ "title": "Major", "severity": "critical" }),
    )
    .await;

  let (status, brief) = world.call("GET", &format!("/projects/{id}/brief"), "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK);
  let text = brief["text"].as_str().unwrap();
  assert!(text.contains("We build a shop."));
  assert!(text.contains("So carts close"), "an active goal is handed with its why");
  assert!(
    text.find("Checkout").unwrap() < text.find("Planned later").unwrap(),
    "active goals lead: {text}"
  );
  assert!(text.contains("planned"), "each goal is handed with its state");
  assert!(text.find("Major").unwrap() < text.find("Minor").unwrap());
  assert_eq!(brief["issues"][0]["title"], "Major");
  assert_eq!(brief["goal"], Value::Null, "no item's goal stands ahead of the rest");
  assert_eq!(brief["goals"].as_array().unwrap().len(), 2);

  // The goal of the item an agent works goes ahead of the project's other goals, whatever its own state, and a
  // turn reading the project again mid-work is handed it the same way.
  let later_id = later["id"].as_str().unwrap();
  let (_, named) = world
    .call("GET", &format!("/projects/{id}/brief?goal={later_id}"), "4", Value::Null)
    .await;
  let held = named["text"].as_str().unwrap();
  assert_eq!(named["goal"]["title"], "Planned later");
  assert_eq!(
    named["goals"].as_array().unwrap().len(),
    1,
    "and the active goal stays in its own place"
  );
  assert!(held.find("Planned later").unwrap() < held.find("Checkout").unwrap());
  assert!(held.find("## Context").unwrap() < held.find("Planned later").unwrap());

  let (other, _) = world.call("GET", &format!("/projects/{id}/brief?goal=nowhere"), "4", Value::Null).await;
  assert_eq!(other, StatusCode::UNPROCESSABLE_ENTITY);

  // The item is raised with that brief behind the writer's own background, its own goal first.
  let item = raised(
    &world,
    &id,
    json!({ "title": "Finish it", "background": "It stalls.", "goal": later_id, "model": "local-flash" }),
  )
  .await;
  assert_eq!(item["goal"], "Do it.", "the goal is the words as written");
  let carried = item["background"].as_str().unwrap();
  assert!(carried.starts_with("It stalls.\n\n---\n\n# Project: Briefed"), "{carried}");
  assert!(carried.find("Planned later").unwrap() < carried.find("Checkout").unwrap());
}

#[tokio::test]
async fn an_item_is_resolved_and_read_by_its_source_for_the_reader_alone() {
  let world = World::start("sources").await;
  let id = world.project("4", json!({ "name": "Sourced" })).await;
  world.member(&id, "4", "2", "read").await;
  let (_, item) = world
    .call(
      "POST",
      &format!("/projects/{id}/items"),
      "4",
      json!({ "source": "note", "kind": "note", "ref": "n1" }),
    )
    .await;
  world
    .call(
      "POST",
      &format!("/projects/{id}/items"),
      "4",
      json!({ "source": "drive", "kind": "file", "ref": "f1" }),
    )
    .await;
  let item_id = item["id"].as_str().unwrap();

  let (_, owner) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (_, other) = world.call("GET", &format!("/projects/{id}/open"), "2", Value::Null).await;
  let (read, text) = world
    .call("GET", &format!("/projects/{id}/items/{item_id}/text"), "4", Value::Null)
    .await;
  let (refused, _) = world
    .call("GET", &format!("/projects/{id}/items/{item_id}/text"), "2", Value::Null)
    .await;

  assert_eq!(owner["items"][0]["resolved"]["title"], "Spec");
  assert_eq!(owner["items"][1]["resolved"]["state"], "unreachable");
  assert_eq!(other["items"][0]["resolved"]["state"], "refused");
  assert!(other["items"][0]["resolved"].get("title").is_none());
  assert!(owner["brief"]["text"].as_str().unwrap().contains("Sourced"));
  assert_eq!(read, StatusCode::OK);
  assert_eq!(text["text"], "The spec says ship.");
  assert_eq!(refused, StatusCode::FORBIDDEN);
  assert_eq!(world.note.calls_to("POST", "/links/resolve").len(), 2);
}

#[tokio::test]
async fn one_ref_linked_under_two_kinds_is_resolved_for_both() {
  let world = World::start("two-kinds").await;
  let id = world.project("4", json!({ "name": "Twice" })).await;
  for kind in ["note", "memo"] {
    let link = json!({ "source": "note", "kind": kind, "ref": "n1" });
    world.call("POST", &format!("/projects/{id}/items"), "4", link).await;
  }

  let (_, opened) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;

  assert_eq!(opened["items"][0]["resolved"]["title"], "Spec");
  assert_eq!(opened["items"][1]["resolved"]["title"], "Spec");
}

#[tokio::test]
async fn a_service_and_a_kind_never_heard_of_are_linked_once_attached_and_one_not_attached_is_not_called() {
  let world = World::start("attached").await;
  let id = world.project("4", json!({ "name": "Open" })).await;
  let link = json!({ "source": "ledger", "kind": "entry", "ref": "e1" });
  let items = format!("/projects/{id}/items");
  let ledger = Standin::start().await;
  ledger
    .answer("GET", "/links/find", 200, json!({ "items": [{ "ref": "e1", "title": "Rent" }] }))
    .answer(
      "POST",
      "/links/resolve",
      200,
      json!({ "items": [{ "ref": "e1", "state": "ok", "title": "Rent" }] }),
    )
    .answer("GET", "/links/read", 200, json!({ "text": "Paid.", "truncated": false }));

  let (refused, refusal) = world.call("POST", &items, "4", link.clone()).await;
  assert_eq!(refused, StatusCode::BAD_REQUEST, "{refusal}");
  assert!(ledger.calls().is_empty());

  world.web.answer(
    "GET",
    "/attachments",
    200,
    json!({ "attachments": [attachment("ledger", &ledger.address, &["entry"])] }),
  );
  let (_, sources) = world.call("GET", "/sources", "4", Value::Null).await;
  assert_eq!(sources["items"][0]["name"], "ledger");
  assert_eq!(sources["items"][0]["kinds"][0]["kind"], "entry");
  let (found, things) = world.call("GET", "/sources/ledger/find?kind=entry&q=", "4", Value::Null).await;
  assert_eq!((found, &things["items"][0]["title"]), (StatusCode::OK, &json!("Rent")), "{things}");
  let (linked, item) = world.call("POST", &items, "4", link).await;
  assert_eq!(linked, StatusCode::CREATED, "{item}");
  let (_, opened) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  assert_eq!(opened["items"][0]["resolved"]["title"], "Rent");
  assert_eq!(opened["owner"], format!("project:{id}"));
  let text = format!("/projects/{id}/items/{}/text", item["id"].as_str().unwrap());
  let (_, read) = world.call("GET", &text, "4", Value::Null).await;
  assert_eq!(read["text"], "Paid.");
  let asked = ledger.calls();
  assert!(asked.iter().all(|call| call.token == KEY && call.owner == "4"), "{asked:?}");
}

#[tokio::test]
async fn an_absent_source_is_told_apart_from_a_silent_one_and_the_rest_still_answer() {
  let world = World::start("absent").await;
  let id = world.project("4", json!({ "name": "Gaps" })).await;
  let items = format!("/projects/{id}/items");
  for (source, kind) in [("note", "note"), ("drive", "file")] {
    world
      .call("POST", &items, "4", json!({ "source": source, "kind": kind, "ref": "n1" }))
      .await;
  }
  let (_, both) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  assert_eq!(both["items"][0]["resolved"]["state"], "ok");
  assert_eq!(both["items"][1]["resolved"]["state"], "unreachable");

  // The drive is taken off the host.
  world.web.answer(
    "GET",
    "/attachments",
    200,
    json!({ "attachments": [attachment("note", &world.note.address, &["note"])] }),
  );
  let (_, one) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (found, refusal) = world.call("GET", "/sources/drive/find?kind=file&q=", "4", Value::Null).await;

  assert_eq!(one["items"][0]["resolved"]["state"], "ok");
  assert_eq!(one["items"][1]["resolved"]["state"], "absent");
  assert_eq!((found, &refusal["code"]), (StatusCode::NOT_FOUND, &json!("not-installed")));

  // Where the attachments cannot be read, nothing is known to be absent.
  world.web.answer("GET", "/attachments", 500, Value::Null);
  let (_, unknown) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (listed, _) = world.call("GET", "/sources", "4", Value::Null).await;
  assert_eq!(unknown["items"][1]["resolved"]["state"], "unreachable");
  assert_eq!(listed, StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn an_attached_address_s_redirect_is_not_followed() {
  let world = World::start("redirect").await;
  let elsewhere = Standin::start().await;
  let target = format!("{}/links/find", elsewhere.address);
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
  let address = format!("http://{}", listener.local_addr().expect("an address"));
  let redirecting =
    axum::Router::new().fallback(move || async move { axum::response::Redirect::temporary(&target) });
  tokio::spawn(async move {
    let _ = axum::serve(listener, redirecting).await;
  });
  world.web.answer(
    "GET",
    "/attachments",
    200,
    json!({ "attachments": [attachment("note", &address, &["note"])] }),
  );

  let (status, _) = world.call("GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;

  assert!(!status.is_success());
  assert!(elsewhere.calls().is_empty());
}

#[tokio::test]
async fn a_source_that_refuses_is_not_told_as_one_that_did_not_answer() {
  let world = World::start("source-refused").await;
  let id = world.project("4", json!({ "name": "Refused" })).await;
  let (_, linked) = world
    .call(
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
  let (refused, refusal) = world.call("GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, turned_away) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;

  // The source answers nothing usefully: it fails.
  world
    .note
    .on(|_| Some((StatusCode::INTERNAL_SERVER_ERROR, json!({ "code": "failed" }))));
  let (failed, failure) = world.call("GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, silent) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;

  // The source answers the whole read as a road it has not: 404 is its own word on the call, not silence.
  world
    .note
    .on(|_| Some((StatusCode::NOT_FOUND, json!({ "code": "no-route", "error": "no route" }))));
  let (missing, miss) = world.call("GET", "/sources/note/find?kind=note&q=", "4", Value::Null).await;
  let (_, off_road) = world.call("GET", &format!("/projects/{id}/open"), "4", Value::Null).await;
  let (off_road_text, _) = world
    .call("GET", &format!("/projects/{id}/items/{item_id}/text"), "4", Value::Null)
    .await;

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

#[test]
fn a_stored_list_that_does_not_read_fails_the_row_naming_the_column_and_its_value() {
  let scratch = crate::support::Scratch::make("stored-labels");
  let store = bmo_project::store::Store::open(&scratch.join("project.db")).expect("the store opens");
  store
    .with(|db| {
      db.execute(
        "INSERT INTO projects (id, name, owner_account, company, made_by, created_at, changed_at) \
         VALUES ('p', 'P', '4', '1', '4', 1, 1)",
        [],
      )?;
      db.execute(
        "INSERT INTO issues (id, project, number, title, state, severity, labels, raised_by, raised_at, changed_at) \
         VALUES ('i', 'p', 1, 'T', 'open', 'low', 'not json', '4', 1, 1)",
        [],
      )
    })
    .expect("the rows are written");

  let failed = store
    .issues("p", &bmo_project::issues::IssuesQuery::default())
    .expect_err("a list that does not read is no empty list");

  assert!(
    failed.error.contains("issues.labels") && failed.error.contains("not json"),
    "{}",
    failed.error
  );
}
