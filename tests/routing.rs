//! The routing rules the brain is handed (`docs/design.md`, 「Routing rules」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{TOKEN, answered};
use crate::world::World;

/// The lines `account`'s set stands as after the brain's last call about it, the two rules left out; none where the set was
/// last withdrawn or never written.
fn standing(world: &World, account: &str) -> Option<Vec<String>> {
  let holder = format!("project-account-{account}");
  let last = world
    .brain
    .calls()
    .into_iter()
    .rfind(|call| call.body["heldBy"] == holder.as_str() || call.path == format!("/holders/{holder}"))?;
  let rows = last.body["memories"].as_array()?;
  Some(rows[2..].iter().map(|row| row["text"].as_str().unwrap().to_owned()).collect())
}

async fn done(request: reqwest::RequestBuilder) {
  let (status, body) = answered(request).await;
  assert!(status.is_success(), "{status} {body}");
}

#[tokio::test]
async fn a_new_project_declares_the_rules_and_its_line_to_its_makers_agents() {
  let world = World::start("routing-declared").await;
  let description = format!("The platform\nand its services. {}", "x".repeat(200));

  let id = world.project("4", json!({ "name": "Platform", "description": description })).await;

  let declared = world.brain.calls_to("POST", "/declarations").pop().expect("a set is declared");
  assert_eq!(declared.token, "brain.token-value");
  assert_eq!(declared.body["heldBy"], "project-account-4");
  assert_eq!(declared.body["within"], json!({ "accountKey": "4" }));
  let rows = declared.body["memories"].as_array().unwrap();
  let keys: Vec<&Value> = rows.iter().map(|row| &row["key"]).collect();
  assert_eq!(
    keys,
    [
      &json!("project.routing"),
      &json!("project.memory"),
      &json!(format!("project.routing.{id}"))
    ]
  );
  let rule = rows[0]["text"].as_str().unwrap();
  assert!(
    ["bmo/project_todo", "bmo/project_repository", "file_item", "approve", "bmo/say"]
      .iter()
      .all(|step| rule.contains(step)),
    "{rule}"
  );
  let memory = rows[1]["text"].as_str().unwrap();
  assert!(
    ["bmo/brain_learn", "subjects", "\"project\""]
      .iter()
      .all(|named| memory.contains(named)),
    "{memory}"
  );
  assert_ne!(rows[1]["recallCondition"], rows[0]["recallCondition"]);
  let line = rows[2]["text"].as_str().unwrap();
  let start = format!("\"Platform\" is project {id}, room 77: The platform and its services. xxx");
  assert!(line.starts_with(&start) && line.ends_with("x…") && line.len() < 260, "{line}");
}

#[tokio::test]
async fn the_set_follows_a_new_project_a_rename_an_archive_and_a_delete() {
  let world = World::start("routing-follows").await;
  let first = world.project("4", json!({ "name": "First" })).await;
  let second = world.project("4", json!({ "name": "Second" })).await;
  assert_eq!(standing(&world, "4").map(|lines| lines.len()), Some(2));

  let path = format!("/projects/{first}");
  done(world.as_person("PATCH", &path, "4").json(&json!({ "description": "Reports" }))).await;
  let lines = standing(&world, "4").unwrap();
  assert!(lines.iter().any(|line| line.ends_with(": Reports")), "{lines:?}");

  done(world.as_person("PATCH", &path, "4").json(&json!({ "name": "Renamed" }))).await;
  let lines = standing(&world, "4").unwrap();
  assert!(lines.iter().any(|line| line.starts_with("\"Renamed\"")), "{lines:?}");

  done(world.as_person("POST", &format!("/projects/{second}/archive"), "4")).await;
  assert_eq!(standing(&world, "4").map(|lines| lines.len()), Some(1));

  done(world.as_person("POST", &format!("/projects/{second}/restore"), "4")).await;
  assert_eq!(standing(&world, "4").map(|lines| lines.len()), Some(2));

  done(world.as_person("DELETE", &format!("/projects/{second}"), "4")).await;
  done(world.as_person("DELETE", &path, "4")).await;
  assert_eq!(standing(&world, "4"), None);
  assert_eq!(world.brain.calls().pop().unwrap().path, "/holders/project-account-4");
}

#[tokio::test]
async fn only_one_who_may_file_holds_a_line_and_only_the_owner_reads_the_description() {
  let world = World::start("routing-members").await;
  let id = world
    .project("4", json!({ "name": "Shared", "description": "The owner's words" }))
    .await;
  assert!(standing(&world, "4").unwrap()[0].ends_with(": The owner's words"));
  let member = format!("/projects/{id}/members/3");

  done(world.as_person("PUT", &member, "4").json(&json!({ "permission": "read" }))).await;
  assert_eq!(standing(&world, "3"), None);

  done(world.as_person("PUT", &member, "4").json(&json!({ "permission": "edit" }))).await;
  assert_eq!(standing(&world, "3"), Some(vec![format!("\"Shared\" is project {id}, room 77")]));

  done(world.as_person("DELETE", &member, "4")).await;
  assert_eq!(standing(&world, "3"), None);

  let unit = format!("/projects/{id}/units/10");
  done(world.as_person("PUT", &unit, "4").json(&json!({ "permission": "edit" }))).await;
  for account in ["2", "3", "5"] {
    assert_eq!(standing(&world, account).map(|lines| lines.len()), Some(1), "{account}");
  }

  done(world.as_person("DELETE", &unit, "4")).await;
  assert_eq!(standing(&world, "3"), None);
}

#[tokio::test]
async fn a_handover_moves_the_description_to_the_new_owners_line() {
  let world = World::start("routing-handover").await;
  let id = world
    .project("4", json!({ "name": "Handed", "description": "The owner's words" }))
    .await;
  let member = format!("/projects/{id}/members/3");
  done(world.as_person("PUT", &member, "4").json(&json!({ "permission": "edit" }))).await;

  let handover = format!("/projects/{id}/handover");
  done(world.as_person("POST", &handover, "4").json(&json!({ "to": "3" }))).await;

  let bare = format!("\"Handed\" is project {id}, room 77");
  assert_eq!(standing(&world, "4"), Some(vec![bare.clone()]));
  assert_eq!(standing(&world, "3"), Some(vec![format!("{bare}: The owner's words")]));
}

#[tokio::test]
async fn the_beat_takes_the_line_from_one_who_left_a_joined_unit() {
  let world = World::start("routing-unit-left").await;
  let id = world.project("4", json!({ "name": "Shared" })).await;
  let unit = format!("/projects/{id}/units/10");
  done(world.as_person("PUT", &unit, "4").json(&json!({ "permission": "edit" }))).await;
  assert_eq!(standing(&world, "3").map(|lines| lines.len()), Some(1));

  let emptied = json!({ "id": 11, "name": "Team", "company": { "id": 1 }, "path": [{ "id": 1 }, { "id": 10 }, { "id": 11 }],
    "children": [], "heads": [], "members": [], "concurrent": [] });
  world.web.answer("GET", "/units/11", 200, emptied);
  world.web.answer("GET", "/users/3/unit", 404, json!({ "code": "not-found" }));
  done(world.ran.call("POST", "/beats", TOKEN)).await;

  assert_eq!(standing(&world, "3"), None);
  assert_eq!(standing(&world, "4").map(|lines| lines.len()), Some(1));
}

#[tokio::test]
async fn a_set_the_brain_does_not_take_fails_no_request_and_the_beat_writes_it() {
  let world = World::start("routing-beat").await;
  world.brain.answer("POST", "/declarations", 503, json!({}));

  let (status, made) =
    answered(world.as_person("POST", "/projects", "4").json(&json!({ "name": "Launch" }))).await;
  assert_eq!(status, StatusCode::CREATED, "{made}");
  assert_eq!(made["standing"], json!({ "room": "ready", "queue": "ready", "members": "ready" }));

  world.brain.forget_last();
  let refused = world.brain.calls_to("POST", "/declarations").len();
  done(world.ran.call("POST", "/beats", TOKEN)).await;

  assert!(world.brain.calls_to("POST", "/declarations").len() > refused);
  assert_eq!(standing(&world, "4").map(|lines| lines.len()), Some(1));
}
