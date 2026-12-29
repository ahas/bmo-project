//! Agency's `room-queue` hook: the registration and what an item filed from a room is answered (`docs/api.md`,
//! 「The room-queue hook」).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::room_queue::register;
use bmo_project::upstream::Upstream;
use serde_json::{Value, json};
use tokio::time::{sleep, timeout};

use crate::keys::{KEY_AGENCY, KEY_WEB, served};
use crate::standin::Standin;
use crate::support::{CONSOLE, TOKEN, answered, done};
use crate::world::{KEY, World};

/// The bound on a wait for what is due at once.
const BOUND: Duration = Duration::from_secs(10);

fn filing(world: &World, room: i64, account: Value, repositories: Value) -> reqwest::RequestBuilder {
  let ask = json!({ "room": room, "account": account, "repository": null, "repositories": repositories });
  world
    .ran
    .call("POST", "/hooks/room-queue", TOKEN)
    .json(&json!({ "point": "room-queue", "ask": ask }))
}

async fn answer_to(request: reqwest::RequestBuilder) -> Value {
  let (status, body) = answered(request).await;
  assert_eq!(status, StatusCode::OK, "{body}");
  body["answer"].clone()
}

#[tokio::test]
async fn the_service_registers_its_route_at_agency_as_it_starts() {
  let world = World::start("room-queue-registered").await;

  let registered = timeout(BOUND, async {
    loop {
      if let Some(call) = world.agency.calls_to("PUT", "/hooks/room-queue").pop() {
        break call;
      }
      sleep(Duration::from_millis(5)).await;
    }
  })
  .await
  .expect("the registration is made");

  assert_eq!(registered.token, KEY);
  let url = format!("{}/hooks/room-queue", world.ran.address);
  assert_eq!(registered.body, json!({ "url": url, "token": TOKEN }));
}

#[tokio::test]
async fn the_registration_is_asked_again_until_agency_takes_it() {
  let agency = Standin::start().await;
  let asked = AtomicUsize::new(0);
  agency.on(move |_| {
    let status = match asked.fetch_add(1, Ordering::Relaxed) {
      0 => StatusCode::NOT_FOUND,
      1 => StatusCode::SERVICE_UNAVAILABLE,
      _ => StatusCode::OK,
    };
    Some((status, json!({})))
  });
  let upstream = Upstream::at("agency", &agency.address, "a").expect("a client");

  let registering = register(&upstream, "http://127.0.0.1:1", TOKEN, Duration::from_millis(1));
  timeout(BOUND, registering).await.expect("agency takes it");

  assert_eq!(agency.calls_to("PUT", "/hooks/room-queue").len(), 3);
}

#[tokio::test]
async fn the_registration_goes_under_the_units_key_and_once_more_under_the_token_where_that_is_refused() {
  let agency = Standin::start().await;
  agency.on(|call| {
    let status = if call.token == "key-project" { StatusCode::UNAUTHORIZED } else { StatusCode::OK };
    Some((status, json!({})))
  });
  let upstream = Upstream::at("agency", &agency.address, "a")
    .expect("a client")
    .under(Some("key-project".to_owned()));

  let registering = register(&upstream, "http://127.0.0.1:1", TOKEN, Duration::from_millis(1));
  timeout(BOUND, registering).await.expect("agency takes it");

  let sent: Vec<String> =
    agency.calls_to("PUT", "/hooks/room-queue").into_iter().map(|call| call.token).collect();
  assert_eq!(sent, ["key-project", "a"]);
}

#[tokio::test]
async fn a_live_projects_room_is_answered_the_projects_queue_and_scope() {
  let world = World::start("room-queue-placed").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  done(world.as_person("PUT", &format!("/projects/{id}/repositories/app"), "4")).await;

  let placed = answer_to(filing(&world, 77, json!(4), json!(["app"]))).await;

  assert_eq!(
    placed,
    json!({ "queueName": format!("project-{id}"), "scope": format!("project:{id}") })
  );
}

#[tokio::test]
async fn a_room_of_no_live_project_is_answered_null() {
  let world = World::start("room-queue-nowhere").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;

  assert_eq!(answer_to(filing(&world, 5, json!(4), json!([]))).await, Value::Null);

  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(answer_to(filing(&world, 77, json!(4), json!([]))).await, Value::Null);
}

#[tokio::test]
async fn a_linked_room_is_placed_and_listed_as_the_projects_own_while_it_is_live() {
  let world = World::start("room-queue-linked").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  let link = json!({ "programRoom": 77, "shared": true });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, link);
  let quiet = json!({ "accounts": [], "unknown": false, "carried": false });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, quiet);
  let listed = async || world.call("GET", "/projects?room=5", "4", Value::Null).await.1["items"].clone();

  let placed = answer_to(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
  assert_eq!(listed().await[0]["id"], json!(id));
  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(answer_to(filing(&world, 5, json!(4), json!([]))).await, Value::Null);
}

#[tokio::test]
async fn a_filing_whose_link_cannot_be_read_fails_the_call() {
  let world = World::start("room-queue-link-unread").await;
  world.receiver.answer("GET", "/rooms/5/program-room", 503, json!({}));

  let (status, body) = answered(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
}

#[tokio::test]
async fn an_account_without_edit_is_refused() {
  let world = World::start("room-queue-forbidden").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  world.member(&id, "4", "3", "read").await;

  for account in [json!(3), json!(9), Value::Null] {
    let refused = answer_to(filing(&world, 77, account.clone(), json!([]))).await;

    assert_eq!(refused["code"], "forbidden", "{account} {refused}");
    assert!(refused["error"].is_string() && refused["next"].is_string(), "{refused}");
  }
}

#[tokio::test]
async fn a_repository_outside_the_project_is_refused() {
  let world = World::start("room-queue-outside").await;
  world.project("4", json!({ "name": "Platform" })).await;

  let refused = answer_to(filing(&world, 77, json!(4), json!(["site"]))).await;

  assert_eq!(refused["code"], "not-in-project", "{refused}");
  assert_eq!(
    refused["next"],
    "Include it in the project with bmo/project_repository, then file again."
  );
}

#[tokio::test]
async fn a_filing_the_service_cannot_judge_fails_the_call() {
  let world = World::start("room-queue-unjudged").await;
  world.project("4", json!({ "name": "Platform" })).await;
  world.web.answer("GET", "/users/3/unit", 503, json!({}));

  let (status, body) = answered(filing(&world, 77, json!(3), json!([]))).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
}

#[tokio::test]
async fn agencys_key_asks_the_hook_and_no_other_units_does() {
  let (world, id, _) = served("room-queue-keyed").await;
  let ask = json!({ "ask": { "room": 77, "account": 2, "repository": null, "repositories": [] } });
  let asked = |key: &str| world.ran.call("POST", "/hooks/room-queue", key).json(&ask);

  let placed = answer_to(asked(KEY_AGENCY)).await;

  assert_eq!(
    placed,
    json!({ "queueName": format!("project-{id}"), "scope": format!("project:{id}") })
  );
  for request in [asked(KEY_WEB), asked(KEY_AGENCY).header("Holder-Name", "u2")] {
    let (status, body) = answered(request).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  }
}

#[tokio::test]
async fn the_hook_is_refused_to_the_console_and_to_a_holder_on_the_service_token() {
  let world = World::start("room-queue-caller").await;
  let ask = json!({ "ask": { "room": 77, "account": 4, "repository": null, "repositories": [] } });

  for request in [
    world.ran.call("POST", "/hooks/room-queue", CONSOLE),
    world.as_agent("POST", "/hooks/room-queue", "u4"),
  ] {
    let (status, body) = answered(request.json(&ask)).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  }
}

#[tokio::test]
async fn a_filing_from_a_shared_room_with_an_outsider_speaking_is_refused() {
  let world = World::start("room-queue-outsider").await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  let link = json!({ "programRoom": 77, "shared": true });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, link);
  let spoken = json!({ "accounts": [4, 9], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, spoken);

  let refused = answer_to(filing(&world, 5, json!(4), json!([]))).await;

  assert_eq!(refused["code"], "forbidden", "{refused}");
  assert!(refused["next"].as_str().unwrap_or_default().contains("project_todo"), "{refused}");

  // Asked with no round running, the room holds nobody's words.
  let quiet = json!({ "accounts": [], "unknown": false, "carried": false });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, quiet);
  let placed = answer_to(filing(&world, 5, json!(4), json!([]))).await;
  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
}

/// A filing from room 5, which is no project's, naming `repositories` and choosing `project`.
async fn elsewhere(world: &World, account: i64, repositories: Value, project: Value) -> Value {
  answering(world, account, repositories, project, json!([])).await
}

/// As `elsewhere`, the filing answering `messages`.
async fn answering(
  world: &World,
  account: i64,
  repositories: Value,
  project: Value,
  messages: Value,
) -> Value {
  let ask = json!({
    "room": 5, "account": account, "repository": null, "repositories": repositories,
    "byRepository": true, "project": project, "boundRoom": null, "messages": messages,
  });
  let request = world.ran.call("POST", "/hooks/room-queue", TOKEN);
  answer_to(request.json(&json!({ "point": "room-queue", "ask": ask }))).await
}

async fn holding(world: &World, owner: &str, name: &str, repositories: &[&str]) -> String {
  let id = world.project(owner, json!({ "name": name })).await;
  for repository in repositories {
    let path = format!("/projects/{id}/repositories/{repository}");
    done(world.as_person("PUT", &path, owner)).await;
  }
  id
}

#[tokio::test]
async fn work_asked_elsewhere_goes_to_the_one_project_that_holds_its_repositories() {
  let world = World::start("room-queue-by-repository").await;
  let id = holding(&world, "4", "Harbor", &["app"]).await;

  let placed = elsewhere(&world, 4, json!(["app"]), Value::Null).await;

  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
  assert_eq!(placed["scope"], format!("project:{id}"), "{placed}");
  assert!(placed["placed"].as_str().unwrap().contains("Harbor"), "{placed}");
  for (repositories, project) in [(json!(["app"]), json!("none")), (json!([]), Value::Null)] {
    assert_eq!(elsewhere(&world, 4, repositories, project).await, Value::Null);
  }
  // A filer that does not ask for it, as one from before, is answered as a room of no project.
  assert_eq!(answer_to(filing(&world, 5, json!(4), json!(["app"]))).await, Value::Null);

  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  assert_eq!(elsewhere(&world, 4, json!(["app"]), Value::Null).await, Value::Null);
  let gone = elsewhere(&world, 4, json!(["app"]), json!(id)).await;
  assert_eq!(gone["code"], "not-found", "{gone}");
}

#[tokio::test]
async fn work_no_single_project_wholly_holds_is_not_guessed_at() {
  let world = World::start("room-queue-unsettled").await;
  let harbor = holding(&world, "4", "Harbor", &["app"]).await;

  let partly = elsewhere(&world, 4, json!(["app", "site"]), Value::Null).await;

  assert_eq!(partly["code"], "not-in-project", "{partly}");
  assert!(partly["error"].as_str().unwrap().contains("site"), "{partly}");
  let next = partly["next"].as_str().unwrap();
  assert!(next.contains("bmo/project_repository") && next.contains("none"), "{partly}");

  let depot = holding(&world, "4", "Depot", &["app", "site"]).await;
  let several = elsewhere(&world, 4, json!(["app", "site"]), Value::Null).await;

  assert_eq!(several["code"], "project-ambiguous", "{several}");
  let error = several["error"].as_str().unwrap();
  for named in ["Harbor", "Depot", harbor.as_str(), depot.as_str(), "lacks site"] {
    assert!(error.contains(named), "{several}");
  }

  let chosen = elsewhere(&world, 4, json!(["app", "site"]), json!(depot)).await;
  assert_eq!(chosen["queueName"], format!("project-{depot}"), "{chosen}");
  assert!(chosen["placed"].is_string(), "{chosen}");
  let lacking = elsewhere(&world, 4, json!(["site"]), json!(harbor)).await;
  assert_eq!(lacking["code"], "not-in-project", "{lacking}");
}

#[tokio::test]
async fn a_project_the_account_may_not_edit_shows_in_no_answer() {
  let world = World::start("room-queue-hidden").await;
  let unheld = elsewhere(&world, 3, json!(["app"]), Value::Null).await;
  let hidden = holding(&world, "4", "Hidden", &["app", "site"]).await;
  let read = holding(&world, "4", "Readable", &["app"]).await;
  world.member(&read, "4", "3", "read").await;

  assert_eq!(elsewhere(&world, 3, json!(["app"]), Value::Null).await, unheld);
  let unseen = elsewhere(&world, 3, json!(["app"]), json!(hidden)).await;
  let absent = elsewhere(&world, 3, json!(["app"]), json!("absent")).await;
  assert_eq!(unseen["code"], "not-found", "{unseen}");
  assert_eq!(unseen["error"].as_str().unwrap().replace(&hidden, "absent"), absent["error"]);
  assert_eq!(elsewhere(&world, 3, json!(["app"]), json!(read)).await["code"], "forbidden");

  holding(&world, "3", "Mine", &["app"]).await;
  let partly = elsewhere(&world, 3, json!(["app", "site"]), Value::Null).await;
  let said = partly.to_string();
  assert_eq!(partly["code"], "not-in-project", "{said}");
  assert!(said.contains("Mine"), "{said}");
  assert!(
    ![hidden.as_str(), read.as_str(), "Hidden", "Readable"]
      .iter()
      .any(|name| said.contains(name))
  );

  holding(&world, "3", "Also mine", &["app"]).await;
  let several = elsewhere(&world, 3, json!(["app", "site"]), Value::Null).await;
  let said = several.to_string();
  assert_eq!(several["code"], "project-ambiguous", "{said}");
  assert!(
    ![hidden.as_str(), read.as_str(), "Hidden", "Readable"]
      .iter()
      .any(|name| said.contains(name))
  );
}

#[tokio::test]
async fn a_repository_of_no_project_asks_no_permission() {
  let world = World::start("room-queue-unrelated").await;
  holding(&world, "4", "Harbor", &["app"]).await;
  world.web.answer("GET", "/users/3/unit", 503, json!({}));

  assert_eq!(elsewhere(&world, 3, json!(["site"]), Value::Null).await, Value::Null);
}

#[tokio::test]
async fn a_supervisor_bound_to_another_room_is_placed_in_no_project() {
  let world = World::start("room-queue-bound").await;
  holding(&world, "4", "Harbor", &["app"]).await;
  let ask = json!({
    "room": 5, "account": 4, "repository": "app", "repositories": [],
    "byRepository": true, "project": null, "boundRoom": 5,
  });
  let request = world.ran.call("POST", "/hooks/room-queue", TOKEN);

  assert_eq!(answer_to(request.json(&json!({ "ask": ask }))).await, Value::Null);
}

#[tokio::test]
async fn a_projects_room_files_no_other_projects_work() {
  let world = World::start("room-queue-own-room").await;
  let id = holding(&world, "4", "Harbor", &[]).await;
  let chosen = async |project: &str| {
    let ask =
      json!({ "room": 77, "account": 4, "repositories": [], "byRepository": true, "project": project });
    let request = world.ran.call("POST", "/hooks/room-queue", TOKEN);
    answer_to(request.json(&json!({ "ask": ask }))).await
  };

  for other in ["none", "another"] {
    assert_eq!(chosen(other).await["code"], "room-of-project", "{other}");
  }
  let own = chosen(&id).await;
  assert_eq!(own, json!({ "queueName": format!("project-{id}"), "scope": format!("project:{id}") }));
}

#[tokio::test]
async fn an_item_is_told_where_it_was_asked_when_someone_who_asked_does_not_see_the_project() {
  let world = World::start("room-queue-told").await;
  let id = holding(&world, "4", "Harbor", &["app"]).await;
  world.member(&id, "4", "3", "read").await;
  world.receiver.on(|call| {
    let said = match call.path.split_once("message=")?.1 {
      "31" => json!({ "accounts": [3], "unknown": false, "carried": true }),
      "91" => json!({ "accounts": [9], "unknown": false, "carried": true }),
      _ => json!({ "accounts": [], "unknown": true, "carried": true }),
    };
    Some((StatusCode::OK, said))
  });

  for (messages, told) in
    [(json!([]), false), (json!([31]), false), (json!([31, 91]), true), (json!([55]), true)]
  {
    for project in [Value::Null, json!(id)] {
      let placed = answering(&world, 4, json!(["app"]), project, messages.clone()).await;

      assert_eq!(placed["toldWhereAsked"], told, "{messages} {placed}");
    }
  }
}

/// A filing asked in no room, from a turn in `turn_room`, naming the repository `app` and choosing `project`.
async fn roomless(world: &World, turn_room: i64, project: Value) -> Value {
  let ask = json!({
    "room": null, "turnRoom": turn_room, "account": 4, "repository": "app", "repositories": [],
    "byRepository": true, "project": project,
  });
  let request = world.ran.call("POST", "/hooks/room-queue", TOKEN);
  answer_to(request.json(&json!({ "point": "room-queue", "ask": ask }))).await
}

#[tokio::test]
async fn work_no_room_asked_for_is_placed_by_its_repository_and_told_to_no_asker() {
  let world = World::start("room-queue-roomless").await;
  let id = holding(&world, "4", "Harbor", &["app"]).await;

  let placed = roomless(&world, 5, Value::Null).await;

  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
  assert_eq!(placed["toldWhereAsked"], false, "{placed}");
}

#[tokio::test]
async fn an_outsider_in_the_turns_room_is_not_passed_by_naming_no_room_or_another() {
  let world = World::start("room-queue-turn-outsider").await;
  let id = holding(&world, "4", "Harbor", &["app"]).await;
  let link = json!({ "programRoom": 77, "shared": true });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, link);
  let spoken = json!({ "accounts": [4, 9], "unknown": false, "carried": true });
  world.receiver.answer("GET", "/rooms/5/speaking", 200, spoken);

  for project in [Value::Null, json!(id)] {
    let refused = roomless(&world, 5, project).await;

    assert_eq!(refused["code"], "forbidden", "{refused}");
  }
  let ask = json!({
    "room": 8, "turnRoom": 5, "account": 4, "repository": "app", "repositories": [], "byRepository": true,
  });
  let request = world.ran.call("POST", "/hooks/room-queue", TOKEN);
  let refused = answer_to(request.json(&json!({ "ask": ask }))).await;
  assert_eq!(refused["code"], "forbidden", "{refused}");

  // A turn in a room of no project of the item's is not judged.
  let placed = roomless(&world, 6, Value::Null).await;
  assert_eq!(placed["queueName"], format!("project-{id}"), "{placed}");
}
