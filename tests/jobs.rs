//! The project's jobs (`docs/api.md`, 「Jobs」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

/// A TODO item raised into the project's queue by account 4, answered by its id.
async fn raised(world: &World, project: &str, title: &str, goal: Option<&str>) -> String {
  let todo = json!({ "title": title, "brief": "B", "role": "coder", "model": "m", "goal": goal });
  let request = world.as_person("POST", &format!("/projects/{project}/todos"), "4");
  let (status, item) = answered(request.json(&todo)).await;
  assert_eq!(status, StatusCode::CREATED, "{item}");
  item["id"].as_str().unwrap().to_owned()
}

/// One of agency's jobs working `item`, whose number agency holds as an integer.
fn job(id: i64, item: &str, state: &str) -> Value {
  let ended = (state == "ended").then_some(id * 10 + 1);
  json!({
    "id": id, "itemId": item.parse::<i64>().unwrap(), "state": state, "roleName": "coder",
    "startedAt": id * 10, "endedAt": ended
  })
}

#[tokio::test]
async fn the_jobs_of_the_projects_items_are_read_from_agency_and_tagged() {
  let world = World::start("jobs").await;
  let id = world.project("4", json!({ "name": "Jobs" })).await;
  let other = world.project("4", json!({ "name": "Other" })).await;
  answered(
    world
      .as_person("PUT", &format!("/projects/{id}/members/3"), "4")
      .json(&json!({ "permission": "read" })),
  )
  .await;
  let (_, goal) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/goals"), "4")
      .json(&json!({ "title": "Ship" })),
  )
  .await;
  let bug = world.tag("4", &id, "Bug").await;
  let under = raised(&world, &id, "Under", goal["id"].as_str()).await;
  let stray = raised(&world, &id, "Stray", None).await;
  let elsewhere = raised(&world, &other, "Elsewhere", None).await;
  *world.jobs.lock().unwrap() =
    vec![job(7, &under, "ended"), job(8, &stray, "running"), job(9, &elsewhere, "running")];
  let path = format!("/projects/{id}/jobs");

  let (read, listed) = answered(world.as_person("GET", &path, "3")).await;

  assert_eq!(read, StatusCode::OK, "{listed}");
  assert_eq!(
    listed["items"],
    json!([
      { "id": "8", "itemId": stray, "title": "Stray", "goal": null, "state": "running",
        "roleName": "coder", "startedAt": 80, "endedAt": null, "tags": [] },
      { "id": "7", "itemId": under, "title": "Under", "goal": goal["id"], "state": "ended",
        "roleName": "coder", "startedAt": 70, "endedAt": 71, "tags": [] },
    ])
  );

  let put = |job: &str, account: &str, tag: &str| {
    let request = world.as_person("PUT", &format!("{path}/{job}/tags"), account);
    answered(request.json(&json!({ "tags": [tag] })))
  };
  let (tagged, marked) = put("8", "4", &bug).await;
  let (reader, _) = put("8", "3", &bug).await;
  let (foreign, missing) = put("9", "4", &bug).await;
  let (unknown, why) = put("8", "4", "nowhere").await;
  let (_, after) = answered(world.as_person("GET", &path, "4")).await;

  assert_eq!(tagged, StatusCode::OK, "{marked}");
  assert_eq!(marked["tags"], json!([bug]));
  assert_eq!(reader, StatusCode::FORBIDDEN);
  assert_eq!(foreign, StatusCode::NOT_FOUND);
  assert_eq!(missing["code"], "not-found");
  assert_eq!(unknown, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(why["code"], "unknown-tag");
  assert_eq!(after["items"][0]["tags"], json!([bug]));

  // A job at work older than the newest page is still answered.
  world.agency.on(|call| {
    (call.path.starts_with("/jobs?") && !call.path.contains("running=true"))
      .then(|| (StatusCode::OK, json!({ "items": [], "more": true })))
  });
  let (_, old) = answered(world.as_person("GET", &path, "4")).await;

  assert_eq!(old["items"].as_array().unwrap().len(), 1);
  assert_eq!(old["items"][0]["id"], "8");
}

#[tokio::test]
async fn an_item_bmo_job_names_by_number_stands_in_the_jobs_and_under_its_goal() {
  let world = World::start("numbered-items").await;
  let id = world.project("4", json!({ "name": "Numbered" })).await;
  let (_, goal) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/goals"), "4")
      .json(&json!({ "title": "Ship" })),
  )
  .await;
  let bug = world.tag("4", &id, "Bug").await;
  world.items.lock().unwrap().push(json!({
    "id": 4991, "queueName": format!("project-{id}"), "title": "Numbered", "state": "open",
    "labels": { "goal": goal["id"], "tags": bug }
  }));
  *world.jobs.lock().unwrap() = vec![job(7, "4991", "running")];

  let (_, jobs) = answered(world.as_person("GET", &format!("/projects/{id}/jobs"), "4")).await;
  let (_, goals) = answered(world.as_person("GET", &format!("/projects/{id}/goals"), "4")).await;

  assert_eq!(
    jobs["items"],
    json!([
      { "id": "7", "itemId": "4991", "title": "Numbered", "goal": goal["id"], "state": "running",
        "roleName": "coder", "startedAt": 70, "endedAt": null, "tags": [] },
    ])
  );
  assert_eq!(
    goals["items"][0]["todos"],
    json!([{ "itemId": "4991", "title": "Numbered", "state": "open", "tags": [bug] }])
  );
}
