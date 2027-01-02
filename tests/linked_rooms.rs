//! The rooms linked to a project's room (`docs/api.md`, 「Linked rooms」): who links and unlinks, what the receiver
//! is asked and which of its refusals are handed on.

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{answered, done};
use crate::world::{KEY, World};

const ROOM: i64 = -100;

// A project of account 4, whose room is 77, and the supervisors answering each of the two rooms.
async fn linkable(name: &str, there: &'static str) -> (World, String) {
  let world = World::start(name).await;
  let id = world.project("4", json!({ "name": "Platform" })).await;
  world.receiver.on(move |call| {
    let room = call.path.strip_prefix("/answerers?room=")?.parse::<i64>().ok()?;
    let agent = if room == ROOM { there } else { "u4" };
    Some((StatusCode::OK, json!({ "items": [{ "room": room, "agents": [agent] }], "more": false })))
  });
  (world, id)
}

fn path(project: &str) -> String {
  format!("/projects/{project}/linked-rooms/{ROOM}")
}

#[tokio::test]
async fn a_manager_links_a_room_as_themself_and_the_brief_names_no_project() {
  let (world, id) = linkable("linked-rooms-link", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  world.member(&id, "4", "2", "manage").await;
  let link = format!("/rooms/{ROOM}/program-room");

  let (status, body) = world.call("PUT", &path(&id), "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert!(world.receiver.calls_to("PUT", &link).is_empty());

  done(world.as_person("PUT", &path(&id), "2")).await;

  let asked = world.receiver.calls_to("PUT", &link).pop().expect("the receiver is asked");
  assert_eq!((&asked.body["programRoom"], &asked.body["by"]), (&json!(77), &json!(2)));
  let brief = asked.body["brief"].as_str().unwrap_or_default();
  assert!(brief.contains(&id) && !brief.contains("Platform"), "{brief}");
}

#[tokio::test]
async fn a_room_no_supervisor_of_the_projects_answers_is_not_linked() {
  let (world, id) = linkable("linked-rooms-apart", "u9").await;

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;

  assert_eq!(
    (status, &body["code"]),
    (StatusCode::UNPROCESSABLE_ENTITY, &json!("no-shared-supervisor"))
  );
  assert!(world.receiver.calls_to("PUT", &format!("/rooms/{ROOM}/program-room")).is_empty());
}

#[tokio::test]
async fn the_receivers_refusal_under_the_units_key_is_the_one_the_caller_is_told() {
  let (world, id) = linkable("linked-rooms-refused", "u4").await;
  world.receiver.on(|call| {
    let code = if call.token == KEY { "not-room-leader" } else { "forbidden" };
    (call.method == "PUT" && call.path.ends_with("/program-room"))
      .then(|| (StatusCode::FORBIDDEN, json!({ "code": code, "error": "Only its leader links it." })))
  });

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;

  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert_eq!(
    (&body["code"], &body["error"]),
    (&json!("not-room-leader"), &json!("Only its leader links it."))
  );
}

#[tokio::test]
async fn an_archived_project_links_nothing_and_still_unlinks_naming_no_account() {
  let (world, id) = linkable("linked-rooms-unlink", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  done(world.as_person("POST", &format!("/projects/{id}/archive"), "4")).await;
  let unlink = format!("/rooms/{ROOM}/program-room");

  let (status, body) = world.call("PUT", &path(&id), "4", Value::Null).await;
  assert_eq!(body["code"], "archived", "{status} {body}");
  let (status, body) = world.call("DELETE", &path(&id), "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert!(world.receiver.calls_to("DELETE", &unlink).is_empty());

  done(world.as_person("DELETE", &path(&id), "4")).await;

  let asked = world.receiver.calls_to("DELETE", &unlink).pop().expect("the receiver is asked");
  assert_eq!((asked.path, asked.owner), (format!("{unlink}?programRoom=77"), String::new()));
}

#[tokio::test]
async fn a_manager_reads_the_linked_rooms_and_a_member_below_does_not() {
  let (world, id) = linkable("linked-rooms-list", "u4").await;
  world.member(&id, "4", "3", "edit").await;
  let rooms = json!({ "items": [{ "id": ROOM, "title": "A group" }], "more": false });
  world.receiver.answer("GET", "/rooms/77/program-rooms", 200, rooms);
  let list = format!("/projects/{id}/linked-rooms");

  let (status, body) = world.call("GET", &list, "3", Value::Null).await;
  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");

  let (status, body) = answered(world.as_person("GET", &list, "4")).await;
  assert_eq!(status, StatusCode::OK, "{body}");
  assert_eq!(body["items"], json!([{ "id": ROOM.to_string(), "title": "A group" }]));
}

#[tokio::test]
async fn the_rooms_to_choose_are_those_the_receiver_offers_the_caller() {
  let world = World::start("linked-rooms-choices").await;
  let offered = json!({ "items": [{ "id": ROOM, "title": "A group" }, { "id": 5, "title": null }] });
  world.receiver.answer("GET", "/program-rooms", 200, offered);

  let (status, body) = world.call("GET", "/choices/rooms", "4", Value::Null).await;

  assert_eq!(status, StatusCode::OK, "{body}");
  let labels: Vec<(&Value, &Value)> = body["items"]
    .as_array()
    .into_iter()
    .flatten()
    .map(|one| (&one["value"], &one["label"]))
    .collect();
  assert_eq!(labels, [(&json!("-100"), &json!("A group")), (&json!("5"), &json!("5"))]);
  let asked = world.receiver.calls_to("GET", "/program-rooms").pop().expect("the receiver is asked");
  assert_eq!((asked.path.as_str(), asked.owner.as_str()), ("/program-rooms?by=4", "4"));
}

// What the receiver answers of a round: the accounts that spoke, whether one of them is nobody's, and whether a
// round stands at all.
fn round(accounts: &[i64]) -> Value {
  json!({ "accounts": accounts, "unknown": false, "carried": true })
}

// Account 4's project, its room 77 and the room linked to it shared, a round there answered by `spoken` as the
// speaking route's query asks it.
async fn shared(name: &str, spoken: impl Fn(&str) -> Value + Send + Sync + 'static) -> (World, String) {
  let (world, id) = linkable(name, "u4").await;
  world.receiver.answer(
    "GET",
    &format!("/rooms/{ROOM}/program-room"),
    200,
    json!({ "programRoom": 77, "shared": true }),
  );
  world.receiver.answer(
    "GET",
    "/rooms/77/program-room",
    200,
    json!({ "programRoom": null, "shared": true }),
  );
  world
    .receiver
    .on(move |call| call.path.contains("/speaking?").then(|| (StatusCode::OK, spoken(&call.path))));
  (world, id)
}

// A tool call of account 4's supervisor made in the round of `room`, for `message` where one is named.
fn asked_in(
  world: &World,
  method: &str,
  path: &str,
  room: i64,
  message: Option<i64>,
) -> reqwest::RequestBuilder {
  let request = world.as_agent(method, path, "u4").header("Round-Room", room);
  match message {
    Some(message) => request.header("Round-Message", message),
    None => request,
  }
}

async fn read_in(world: &World, project: &str, room: i64, message: Option<i64>) -> (StatusCode, Value) {
  answered(asked_in(world, "GET", &format!("/projects/{project}/context"), room, message)).await
}

#[tokio::test]
async fn an_outsider_in_the_round_has_an_item_raised_and_reads_and_changes_nothing() {
  // The outsider's words beside the owner's, and alone.
  for (name, speakers) in [("linked-rooms-mixed", &[4, 9][..]), ("linked-rooms-alone-said", &[9])] {
    let (world, id) = shared(name, move |_| round(speakers)).await;
    let project = format!("/projects/{id}");

    for room in [ROOM, 77] {
      let todo = json!({ "title": "Do it", "goalText": "Done", "role": "coder", "goal": "none" });
      let filing = asked_in(&world, "POST", &format!("{project}/todos"), room, None).json(&todo);
      let (status, body) = answered(filing).await;
      assert_eq!(status, StatusCode::CREATED, "{body}");

      let refused = [
        ("GET", "context", json!(null)),
        ("PATCH", "todos/1", json!({ "title": "Changed" })),
        ("PUT", "members/9", json!({ "permission": "edit" })),
        ("PATCH", "", json!({ "name": "Renamed" })),
        ("POST", "goals", json!({ "title": "A goal" })),
      ];
      for (method, path, sent) in refused {
        let path = format!("{project}/{path}");
        let request = asked_in(&world, method, path.trim_end_matches('/'), room, None).json(&sent);
        let (status, body) = answered(request).await;
        assert_eq!((status, &body["code"]), (StatusCode::FORBIDDEN, &json!("forbidden")), "{path} {body}");
      }
      let (_, body) = read_in(&world, &id, room, None).await;
      assert!(body["next"].as_str().unwrap_or_default().contains("`message`"), "{body}");
    }
  }
}

#[tokio::test]
async fn the_guard_holds_on_the_shared_rooms_project_and_a_tools_call_alone() {
  let (world, id) = shared("linked-rooms-scope", |_| round(&[4, 9])).await;
  let other = world.project("4", json!({ "name": "Elsewhere" })).await;

  let (status, body) = read_in(&world, &other, ROOM, None).await;
  assert_eq!(status, StatusCode::OK, "{body}");
  let person = world
    .as_person("GET", &format!("/projects/{id}/context"), "4")
    .header("Round-Room", ROOM);
  assert_eq!(answered(person).await.0, StatusCode::OK);
}

#[tokio::test]
async fn an_account_without_edit_raises_nothing_from_a_shared_round() {
  let (world, id) = shared("linked-rooms-reader", |_| round(&[4])).await;
  world.member(&id, "4", "3", "read").await;
  let todo = json!({ "title": "Do it", "goalText": "Done", "role": "coder", "goal": "none" });

  let filing = world
    .as_agent("POST", &format!("/projects/{id}/todos"), "u3")
    .header("Round-Room", ROOM)
    .json(&todo);
  let (status, body) = answered(filing).await;

  assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
  assert!(world.job.calls_to("POST", "/items").is_empty());
}

#[tokio::test]
async fn a_named_message_and_a_round_of_no_persons_words_keep_the_callers_own_rights() {
  let (world, id) = shared("linked-rooms-named", |path| match path {
    _ if path.contains("message=5") => round(&[4]),
    _ if path.contains("message=6") => json!({ "accounts": [], "unknown": true, "carried": true }),
    _ => round(&[9]),
  })
  .await;

  assert_eq!(
    read_in(&world, &id, ROOM, Some(5)).await.0,
    StatusCode::OK,
    "a bystander talks beside it"
  );
  assert_eq!(
    read_in(&world, &id, ROOM, Some(6)).await.0,
    StatusCode::FORBIDDEN,
    "nobody can be named"
  );
  let asked = world.receiver.calls_to("GET", &format!("/rooms/{ROOM}/speaking"));
  assert_eq!(asked[0].path, format!("/rooms/{ROOM}/speaking?supervisor=u4&message=5"));

  let (world, id) = shared("linked-rooms-notice", |_| round(&[])).await;
  assert_eq!(read_in(&world, &id, ROOM, None).await.0, StatusCode::OK, "a notice round");

  let (world, id) = shared(
    "linked-rooms-unrecorded",
    |_| json!({ "accounts": [], "unknown": false, "carried": false }),
  )
  .await;
  assert_eq!(read_in(&world, &id, ROOM, None).await.0, StatusCode::FORBIDDEN, "no round stands");
}

#[tokio::test]
async fn a_room_whose_program_serves_it_alone_is_not_asked_who_speaks() {
  let (world, id) = linkable("linked-rooms-alone", "u4").await;

  assert_eq!(read_in(&world, &id, 77, None).await.0, StatusCode::OK);
  assert!(world.receiver.calls().iter().all(|call| !call.path.contains("/speaking")));
}

#[tokio::test]
async fn a_tool_links_a_room_on_its_own_persons_asking_alone() {
  let (world, id) = linkable("linked-rooms-asked", "u4").await;
  let link = format!("/rooms/{ROOM}/program-room");
  world.receiver.on(|call| {
    let path = call.path.as_str();
    if path.starts_with("/acting-account?") {
      let personal = path.contains("room=5");
      return Some((StatusCode::OK, json!({ "account": 4, "personalRound": personal })));
    }
    let spoken = if path.contains("message=8") { round(&[4]) } else { round(&[9]) };
    path.contains("/speaking?").then_some((StatusCode::OK, spoken))
  });
  let linking = |room: Option<i64>, message: Option<i64>| {
    let request = match room {
      Some(room) => asked_in(&world, "PUT", &path(&id), room, message),
      None => world.as_agent("PUT", &path(&id), "u4"),
    };
    answered(request)
  };

  // Another person's asking, and a call of no round that no typed line stands behind.
  for (room, message) in [(Some(6), None), (Some(6), Some(7)), (None, None)] {
    let (status, body) = linking(room, message).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{room:?} {message:?} {body}");
    let unlinking = world.as_agent("DELETE", &path(&id), "u4");
    assert_eq!(answered(unlinking).await.0, StatusCode::FORBIDDEN);
  }
  assert!(world.receiver.calls_to("PUT", &link).is_empty());
  assert!(world.receiver.calls_to("DELETE", &link).is_empty());

  for (room, message) in [(5, None), (6, Some(8))] {
    let (status, body) = linking(Some(room), message).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{room} {message:?} {body}");
  }
}
