//! The pipelines a project owns, relayed to bmo-pipeline (`docs/api.md`, 「Pipelines」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

/// Every call of the stand-ins answered as a success.
fn answering(world: &World) {
  world.pipeline.on(|call| Some((StatusCode::OK, json!({ "name": call.body["name"] }))));
}

/// A project of account 4's with account 3 reading it.
async fn read_by_another(world: &World) -> String {
  let id = world.project("4", json!({ "name": "Launch" })).await;
  let path = format!("/projects/{id}/members/3");
  let (status, set) =
    answered(world.as_person("PUT", &path, "4").json(&json!({ "permission": "read" }))).await;
  assert!(status.is_success(), "{set}");
  id
}

async fn refused(request: reqwest::RequestBuilder) -> (u16, String, Value) {
  let (status, body) = answered(request).await;
  let code = body["code"].as_str().unwrap_or_default().to_owned();
  (status.as_u16(), code, body)
}

#[tokio::test]
async fn the_project_s_permission_decides_who_reads_and_who_writes_what_it_owns() {
  let world = World::start("owned-rights").await;
  answering(&world);
  let id = read_by_another(&world).await;
  let writes = [
    ("POST", "pipelines", Some(json!({ "name": "ship", "node": [], "edge": [] }))),
    ("PATCH", "pipelines", Some(json!({ "default": "ship" }))),
    ("PUT", "pipelines/ship", Some(json!({ "node": [], "edge": [] }))),
    ("DELETE", "pipelines/ship", None),
  ];
  let send = |method: &str, tail: &str, body: &Option<Value>, account: &str| {
    let request = world.as_person(method, &format!("/projects/{id}/{tail}"), account);
    match body {
      Some(body) => request.json(body),
      None => request,
    }
  };
  let reached = || world.pipeline.calls().len();

  for tail in ["pipelines", "pipelines/ship"] {
    let (status, _) = answered(send("GET", tail, &None, "3")).await;
    assert_eq!(status, StatusCode::OK, "{tail}");
    let before = reached();
    let (status, code, _) = refused(send("GET", tail, &None, "9")).await;
    assert_eq!((status, code.as_str(), reached()), (404, "not-found", before), "{tail}");
  }
  let before = reached();
  for (method, tail, body) in &writes {
    let (status, code, _) = refused(send(method, tail, body, "3")).await;
    assert_eq!((status, code.as_str()), (403, "forbidden"), "{method} {tail}");
  }
  assert_eq!(reached(), before, "a refused write reaches bmo-pipeline not at all");

  let statuses = [201, 200, 200, 204];
  for ((method, tail, body), expected) in writes.iter().zip(statuses) {
    let (status, said) = answered(send(method, tail, body, "4")).await;
    assert_eq!(status.as_u16(), expected, "{method} {tail} {said}");
  }

  let (status, _) = answered(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert!(status.is_success());
  let before = reached();
  for (method, tail, body) in &writes {
    let (status, code, _) = refused(send(method, tail, body, "4")).await;
    assert_eq!((status, code.as_str()), (422, "archived"), "{method} {tail}");
  }
  assert_eq!(reached(), before);
  assert_eq!(answered(send("GET", "pipelines", &None, "4")).await.0, StatusCode::OK);
}

#[tokio::test]
async fn each_call_reaches_the_project_s_own_under_its_scope_and_no_wider() {
  let world = World::start("owned-paths").await;
  answering(&world);
  let id = world.project("4", json!({ "name": "Launch" })).await;
  let owned = format!("/owned-pipelines/project:{id}");
  let at = |tail: &str| format!("/projects/{id}/{tail}");

  answered(world.as_person("GET", &at("pipelines/a%20b%25%3F%2F?version=2"), "4")).await;
  assert_eq!(world.pipeline.calls().last().unwrap().path, format!("{owned}/a%20b%25%3F%2F?version=2"));

  // A dot segment would be dropped from the URL, leaving the removal of everything the project owns.
  let before = world.pipeline.calls().len();
  for tail in [
    "pipelines/%2E",
    "pipelines/%2E%2E",
    "pipelines/%2E%09",
    "pipelines/%2E%2E%0A",
    "pipelines/%09",
  ] {
    let (status, _) = answered(world.as_person("DELETE", &at(tail), "4")).await;
    assert!(!status.is_success(), "{tail} {status}");
  }
  assert_eq!(world.pipeline.calls().len(), before);
}

#[tokio::test]
async fn a_unit_s_refusal_of_the_thing_is_handed_on_and_one_of_this_unit_is_not() {
  let world = World::start("owned-refusals").await;
  let id = world.project("4", json!({ "name": "Launch" })).await;
  let owned = format!("/owned-pipelines/project:{id}/ship");
  let ask = || world.as_person("DELETE", &format!("/projects/{id}/pipelines/ship"), "4");

  for (status, code, expected) in [
    (409, "pipeline-in-use", (409, "pipeline-in-use")),
    (409, "default-pipeline", (409, "default-pipeline")),
    (404, "no-pipeline", (404, "no-pipeline")),
    (403, "forbidden", (502, "unreachable")),
    (404, "no-route", (502, "unreachable")),
  ] {
    world.pipeline.answer(
      "DELETE",
      &owned,
      status,
      json!({ "code": code, "error": "pipeline ship stays" }),
    );
    let (status, code, body) = refused(ask()).await;
    assert_eq!((status, code.as_str()), expected);
    if expected.0 != 502 {
      assert_eq!(body["error"], "pipeline ship stays");
    }
  }
}

#[tokio::test]
async fn a_node_s_seat_is_one_of_the_project_s_workers_by_key_source_or_label() {
  let world = World::start("owned-seats").await;
  // A seat of account 4's own, which the project copies as it is made.
  world.agents.lock().unwrap().push(json!({
    "name": "own-coder", "label": "Night Coder", "role": "coder", "ownerAccount": 4, "place": "todo",
    "enabled": true, "rest": false,
  }));
  answering(&world);
  let id = world.project("4", json!({ "name": "Launch" })).await;
  let copy = format!("own-coder-project-{id}");
  let path = format!("/projects/{id}/pipelines/ship");
  let defined = |seats: &[&str]| {
    let node: Vec<Value> = seats
      .iter()
      .enumerate()
      .map(|(at, seat)| json!({ "key": format!("n{at}"), "seat": seat }))
      .collect();
    json!({ "node": node, "edge": [] })
  };

  let (status, choices) =
    answered(world.as_person("GET", &format!("/projects/{id}/pipeline-choices"), "4")).await;
  assert_eq!(status, StatusCode::OK, "{choices}");
  assert_eq!(choices["agents"], json!([{ "name": copy, "label": "Night Coder" }]));
  assert_eq!(choices["roles"][0], json!({ "name": "coder", "label": "Coder" }));

  let taken = defined(&[&copy, "own-coder", "night coder"]);
  let (status, said) = answered(world.as_person("PUT", &path, "4").json(&taken)).await;
  assert_eq!(status, StatusCode::OK, "{said}");

  let before = world.pipeline.calls().len();
  let other = defined(&["own-coder", "someone-else"]);
  for request in [
    world.as_person("PUT", &path, "4").json(&other),
    world.as_person("POST", &format!("/projects/{id}/pipelines"), "4").json(&other),
  ] {
    let (status, code, body) = refused(request).await;
    assert_eq!((status, code.as_str()), (422, "unknown-agent"), "{body}");
    assert_eq!(body["nodes"], json!(["n1"]));
  }
  assert_eq!(world.pipeline.calls().len(), before);
}
