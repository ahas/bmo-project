//! A call under a unit's own key (`docs/api.md`, 「Who calls」): the account service's word on the key, the person
//! it acts for and what the project unit's own design (`relations.toml`) gives it, over bmo-web's stand-in
//! answering `POST /callers/check` from that design. The tokens stand as they did.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::declared::lines;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::support::{CONSOLE, TOKEN, answered};
use crate::world::World;

pub const KEY_WEB: &str = "key-web";
pub const KEY_AGENCY: &str = "key-agency";
const KEY_TESTBED: &str = "key-testbed";
/// A unit the account service holds `act_for` for and no line of this unit's.
const KEY_ACTING: &str = "key-acting";
const KEY_UNKNOWN: &str = "key-unknown";
const KEY_RECEIVER: &str = "key-receiver";

const OWNER: &str = "2";
/// An account of another company, who reads the project only as an administrator.
const OUTSIDER: &str = "9";

/// Whether a declared line gives `subject` `relation` on `object`, or on its whole kind.
fn gives(subject: &str, relation: &str, object: &str) -> bool {
  let kind = object.split_once(':').map(|(kind, _)| format!("{kind}:*")).unwrap_or_default();

  (subject == "service:acting" && relation == "act_for")
    || lines().expect("relations.toml reads").iter().any(|line| {
      let implied = line.relation == relation || (relation == "viewer" && line.relation == "editor");

      line.subject == subject && implied && (line.object == object || line.object == kind)
    })
}

/// The world with its bmo-web answering caller checks, one project of `OWNER`'s standing, and the switch that
/// fails every check.
pub async fn served(name: &str) -> (World, String, Arc<AtomicBool>) {
  let world = World::start(name).await;
  let failing = Arc::new(AtomicBool::new(false));
  let switch = Arc::clone(&failing);
  world.web.on(move |call| {
    if call.path != "/callers/check" {
      return None;
    }
    if switch.load(Ordering::SeqCst) {
      return Some((StatusCode::INTERNAL_SERVER_ERROR, Value::Null));
    }
    let field = |name: &str| call.body[name].as_str().unwrap_or_default();
    let unit = match field("key") {
      KEY_WEB => "service:web",
      KEY_AGENCY => "service:agency",
      KEY_TESTBED => "service:testbed",
      KEY_ACTING => "service:acting",
      KEY_RECEIVER => "service:receiver",
      _ => return Some((StatusCode::OK, json!({ "caller": null, "holds": false }))),
    };
    let holds = match call.body["for"].as_str() {
      None => gives(unit, field("relation"), field("object")),
      // The account service's own reading of `for`: the unit acts for the person, and the person may.
      Some(person) => {
        let id = person.trim_start_matches("user:");

        gives(unit, "act_for", &format!("project/user:{id}"))
          && gives("user:*", field("relation"), field("object"))
      }
    };

    Some((StatusCode::OK, json!({ "caller": unit, "holds": holds })))
  });
  let id = world.project(OWNER, json!({ "name": "Keys" })).await;

  (world, id, failing)
}

/// A call with `bearer`, naming `owner` as the console names its reader where one is given.
fn call(
  world: &World,
  method: &str,
  path: &str,
  bearer: &str,
  owner: Option<&str>,
) -> reqwest::RequestBuilder {
  let request = world.ran.call(method, path, bearer);
  match owner {
    Some(owner) => request.header("Owner-Key", owner).header("Owner-Role", "member"),
    None => request,
  }
}

async fn status(world: &World, method: &str, path: &str, bearer: &str, owner: Option<&str>) -> u16 {
  answered(call(world, method, path, bearer, owner)).await.0.as_u16()
}

#[tokio::test]
async fn the_console_and_the_tool_hosts_keys_act_for_the_person_they_name() {
  let (world, id, _) = served("keys-acting").await;
  let project = format!("/projects/{id}");

  assert_eq!(status(&world, "GET", &project, KEY_WEB, Some(OWNER)).await, 200);
  let held = world.ran.call("GET", &project, KEY_AGENCY).header("Holder-Name", "u2");
  assert_eq!(answered(held).await.0, StatusCode::OK);
  let filed = world
    .ran
    .call("POST", &format!("{project}/goals"), KEY_AGENCY)
    .header("Holder-Name", "u2");
  let (made, goal) = answered(filed.json(&json!({ "title": "Ship it" }))).await;
  assert_eq!(made, StatusCode::CREATED, "{goal}");

  // The tokens still open the same road.
  assert_eq!(status(&world, "GET", &project, CONSOLE, Some(OWNER)).await, 200);
  let held = world.ran.call("GET", &project, TOKEN).header("Holder-Name", "u2");
  assert_eq!(answered(held).await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_key_holding_no_line_is_refused_even_where_its_unit_acts_for_the_person() {
  let (world, id, _) = served("keys-nothing").await;

  for key in [KEY_ACTING, KEY_UNKNOWN] {
    for path in ["/projects".to_owned(), format!("/projects/{id}"), "/sources".to_owned()] {
      assert_eq!(status(&world, "GET", &path, key, Some(OWNER)).await, 403, "{key} {path}");
    }
    assert_eq!(status(&world, "GET", "/events", key, Some(OWNER)).await, 403, "{key}");
    assert_eq!(status(&world, "GET", "/health", key, None).await, 403, "{key}");
  }
  assert_eq!(status(&world, "GET", "/health", KEY_TESTBED, None).await, 200);
  assert_eq!(status(&world, "GET", "/health", KEY_WEB, None).await, 403);
  assert_eq!(status(&world, "GET", "/projects", KEY_TESTBED, Some(OWNER)).await, 403);
}

#[tokio::test]
async fn a_room_holding_answers_the_projects_naming_the_room_to_the_receiver_alone() {
  let (world, id, _) = served("keys-rooms").await;
  world.name_room(&id, -100);

  for (room, rows) in [("-100", 1), ("6", 0)] {
    let held = world.ran.call("GET", &format!("/room-holdings/{room}"), KEY_RECEIVER);
    assert_eq!(answered(held).await, (StatusCode::OK, json!({ "rows": rows })), "{room}");
  }
  for key in [KEY_WEB, KEY_AGENCY, KEY_UNKNOWN] {
    assert_eq!(status(&world, "GET", "/room-holdings/6", key, None).await, 403, "{key}");
  }
}

#[tokio::test]
async fn a_key_naming_no_person_is_never_the_platform_and_runs_no_beat() {
  let (world, _, _) = served("keys-nobody").await;

  assert_eq!(status(&world, "GET", "/projects", KEY_WEB, None).await, 403);
  assert_eq!(status(&world, "GET", "/projects?account=2", KEY_AGENCY, None).await, 200);
  // The console's key is held to the console's own headers by the face.
  assert_eq!(status(&world, "GET", "/projects?account=2", KEY_WEB, None).await, 403);
  assert_eq!(status(&world, "GET", "/projects", KEY_WEB, Some("someone")).await, 403);
  assert_eq!(status(&world, "POST", "/beats", KEY_WEB, Some(OWNER)).await, 403);
}

const PATIENCE: Duration = Duration::from_secs(10);

/// The service's answer to `request`, whose body is left unread: a stream's never ends.
async fn headed(request: reqwest::RequestBuilder) -> reqwest::Response {
  timeout(PATIENCE, request.send())
    .await
    .expect("answered in time")
    .expect("the service answered")
}

/// The data of the first event `stream` sends.
async fn first_event(stream: &mut reqwest::Response) -> Value {
  assert_eq!(stream.status(), StatusCode::OK);
  let read = async {
    let mut text = String::new();
    loop {
      let chunk = stream.chunk().await.expect("the stream reads").expect("the stream stays open");
      text.push_str(std::str::from_utf8(&chunk).expect("the stream is text"));
      if let Some(data) = text
        .split_inclusive('\n')
        .find_map(|line| line.strip_prefix("data:")?.strip_suffix('\n'))
      {
        return serde_json::from_str(data.trim()).expect("an event's data is JSON");
      }
    }
  };

  timeout(PATIENCE, read).await.expect("an event in time")
}

async fn rename(world: &World, id: &str, account: &str) {
  let path = format!("/projects/{id}");
  let (status, body) = world.call("PATCH", &path, account, json!({ "name": "Renamed" })).await;
  assert_eq!(status, StatusCode::OK, "{body}");
}

#[tokio::test]
async fn the_consoles_key_reads_the_stream_naming_no_one() {
  let (world, id, _) = served("keys-stream").await;
  let mut stream = headed(world.ran.call("GET", "/events", KEY_WEB)).await;

  rename(&world, &id, OWNER).await;

  assert_eq!(first_event(&mut stream).await["projectId"], id.as_str());
}

#[tokio::test]
async fn no_other_call_naming_no_one_reads_the_stream() {
  let (world, _, _) = served("keys-stream-refused").await;

  for bearer in [KEY_AGENCY, KEY_TESTBED, KEY_UNKNOWN, CONSOLE, TOKEN] {
    let answer = headed(world.ran.call("GET", "/events", bearer)).await;
    assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{bearer}");
  }
  for header in ["Owner-Key", "Owner-Role", "Holder-Name"] {
    let answer = headed(world.ran.call("GET", "/events", KEY_WEB).header(header, "")).await;
    assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{header}");
  }
  let answer = headed(world.ran.call("GET", "/events?account=", KEY_WEB)).await;
  assert_eq!(answer.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_person_the_consoles_key_names_is_sent_only_what_they_read() {
  let (world, id, _) = served("keys-stream-named").await;
  let theirs = world.project(OUTSIDER, json!({ "name": "Elsewhere" })).await;
  let mut stream = headed(call(&world, "GET", "/events", KEY_WEB, Some(OUTSIDER))).await;

  rename(&world, &id, OWNER).await;
  rename(&world, &theirs, OUTSIDER).await;

  assert_eq!(first_event(&mut stream).await["projectId"], theirs.as_str());
}

#[tokio::test]
async fn an_administrators_role_is_read_from_the_consoles_key_alone() {
  let (world, id, _) = served("keys-role").await;
  let project = format!("/projects/{id}");

  for (key, expected) in [(KEY_WEB, 200), (KEY_AGENCY, 404)] {
    let request = world
      .ran
      .call("GET", &project, key)
      .header("Owner-Key", OUTSIDER)
      .header("Owner-Role", "administrator");

    assert_eq!(answered(request).await.0.as_u16(), expected, "{key}");
  }
}

#[tokio::test]
async fn a_key_is_refused_where_the_account_service_answers_no_check() {
  let (world, _, failing) = served("keys-unanswered").await;

  failing.store(true, Ordering::SeqCst);

  let (refused, body) = answered(call(&world, "GET", "/projects", KEY_WEB, Some(OWNER))).await;
  assert_eq!((refused.as_u16(), body["code"].as_str()), (503, Some("access-unchecked")), "{body}");
  assert_eq!(status(&world, "GET", "/projects", CONSOLE, Some(OWNER)).await, 200);
}

#[tokio::test]
async fn the_consoles_key_reaches_the_face_and_no_other_units_does() {
  let (world, _, _) = served("keys-face").await;

  assert_eq!(status(&world, "GET", "/console-manifest", KEY_WEB, None).await, 200);
  assert_eq!(status(&world, "GET", "/console-manifest", KEY_AGENCY, None).await, 401);
  assert_eq!(status(&world, "GET", "/console-manifest", CONSOLE, None).await, 200);
}
