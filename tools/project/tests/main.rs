//! The tool's manifest and its entries, each called against a stand-in project service that records what it was
//! asked.

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{RawQuery, State};
use axum::http::{HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::any;
use project_tool::{ENTRIES, Handed, Service, Session, answer};
use serde_json::{Value, json};

const DIR: &str = env!("CARGO_MANIFEST_DIR");

/// One request the stand-in was asked: method, path as it came on the wire, query, body and the holder it named.
type Asked = (String, String, String, Value, String);

/// The round's room, message and messages a request named.
type RoundHeaders = (Option<String>, Option<String>, Option<String>);

#[derive(Clone, Default)]
struct Stand {
  asked: Arc<Mutex<Vec<Asked>>>,
  /// The `Authorization` of every request, those refused included.
  bearers: Arc<Mutex<Vec<String>>>,
  /// The round headers of every request, those refused included.
  rounds: Arc<Mutex<Vec<RoundHeaders>>>,
}

async fn record(
  State(stand): State<Stand>,
  method: Method,
  headers: HeaderMap,
  uri: Uri,
  RawQuery(query): RawQuery,
  body: Bytes,
) -> Response {
  let bearer = headers.get("authorization").and_then(|value| value.to_str().ok()).unwrap_or_default();
  stand.bearers.lock().unwrap().push(bearer.to_owned());
  let round = |name: &str| headers.get(name).and_then(|value| value.to_str().ok()).map(str::to_owned);
  stand
    .rounds
    .lock()
    .unwrap()
    .push((round("round-room"), round("round-message"), round("round-messages")));
  if bearer == "Bearer unknown-key" {
    return (StatusCode::UNAUTHORIZED, Json(json!({ "code": "unauthorized", "error": "no" })))
      .into_response();
  }
  let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
  let holder = headers
    .get("holder-name")
    .and_then(|value| value.to_str().ok())
    .unwrap_or_default()
    .to_owned();
  stand.asked.lock().unwrap().push((
    method.to_string(),
    uri.path().to_owned(),
    query.unwrap_or_default(),
    body,
    holder,
  ));
  if uri.path() == "/projects/hidden/open" {
    let refusal = json!({
      "code": "forbidden",
      "error": "This asks the edit permission on the project.",
      "whoMay": "a member holding edit or more",
      "next": "Ask a member who manages the project.",
    });
    return (StatusCode::FORBIDDEN, Json(refusal)).into_response();
  }
  Json(json!({ "id": "answered" })).into_response()
}

async fn stand() -> (Stand, Service) {
  let stand = Stand::default();
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let url = format!("http://{}", listener.local_addr().unwrap());
  let router = Router::new().route("/{*rest}", any(record)).with_state(stand.clone());
  tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
  (
    stand,
    Service {
      url,
      token: "token".into(),
      key: None,
    },
  )
}

fn handed(entry: &str, arguments: Value) -> Handed {
  Handed {
    protocol: 1,
    entry: format!("bmo/{entry}"),
    arguments,
    session: Session {
      holder_name: "agent-a".into(),
      ..Session::default()
    },
  }
}

/// The number of requests the stand-in was asked so far.
fn asked(stand: &Stand) -> usize {
  stand.asked.lock().unwrap().len()
}

#[test]
fn the_manifest_declares_exactly_the_entries_the_executable_answers() {
  let manifest: toml::Table = std::fs::read_to_string(format!("{DIR}/tool.toml")).unwrap().parse().unwrap();
  let declared: Vec<&str> = manifest["entry"]
    .as_array()
    .unwrap()
    .iter()
    .map(|entry| entry["name"].as_str().unwrap())
    .collect();
  let answered: Vec<&str> = ENTRIES.iter().map(|entry| entry.name).collect();
  assert_eq!(declared, answered);
  for entry in manifest["entry"].as_array().unwrap() {
    let input = entry["input"].as_str().unwrap();
    let schema: Value =
      serde_json::from_str(&std::fs::read_to_string(format!("{DIR}/{input}")).unwrap()).unwrap();
    assert_eq!(schema["type"], "object", "{input}");
  }
}

/// Each call as a session makes it, with the method, path and query it reaches the service as.
fn route_cases() -> Vec<(&'static str, Value, &'static str, &'static str, &'static str)> {
  vec![
    ("project_list", json!({ "room": "77" }), "GET", "/projects", "room=77"),
    ("project_open", json!({ "project": "p1" }), "GET", "/projects/p1/open", ""),
    (
      "project_read",
      json!({ "project": "p1", "item": "i1" }),
      "GET",
      "/projects/p1/items/i1/text",
      "",
    ),
    (
      "project_link",
      json!({ "project": "p1", "source": "note", "kind": "note", "ref": "n1", "why": "The spec" }),
      "POST",
      "/projects/p1/items",
      "",
    ),
    (
      "project_link",
      json!({ "project": "p1", "item": "i1", "unlink": true }),
      "DELETE",
      "/projects/p1/items/i1",
      "",
    ),
    (
      "project_link",
      json!({ "project": "p1", "item": "i1", "why": "Its spec" }),
      "PATCH",
      "/projects/p1/items/i1",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "title": "T", "goalText": "B", "role": "coder", "model": "m" }),
      "POST",
      "/projects/p1/todos",
      "",
    ),
    ("project_repository", json!({ "project": "p1" }), "GET", "/projects/p1/repositories", ""),
    (
      "project_repository",
      json!({ "project": "p1", "repository": "app" }),
      "PUT",
      "/projects/p1/repositories/app",
      "",
    ),
    ("project_goal", json!({ "project": "p1" }), "GET", "/projects/p1/goals", ""),
    (
      "project_goal",
      json!({ "project": "p1", "state": "active" }),
      "GET",
      "/projects/p1/goals",
      "state=active",
    ),
    (
      "project_goal",
      json!({ "project": "p1", "title": "Ship", "repositories": ["app"] }),
      "POST",
      "/projects/p1/goals",
      "",
    ),
    (
      "project_goal",
      json!({ "project": "p1", "goal": "g1", "state": "done" }),
      "PATCH",
      "/projects/p1/goals/g1",
      "",
    ),
    (
      "project_goal",
      json!({ "project": "p1", "goal": "g1", "delete": true }),
      "DELETE",
      "/projects/p1/goals/g1",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "item": "9", "goal": "g2" }),
      "PATCH",
      "/projects/p1/todos/9",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "item": "9", "ungoal": true }),
      "PATCH",
      "/projects/p1/todos/9",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "item": "9", "goalText": "G", "background": "W" }),
      "PATCH",
      "/projects/p1/todos/9",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "unsorted": true }),
      "GET",
      "/projects/p1/unsorted",
      "",
    ),
    (
      "project_todo",
      json!({ "project": "p1", "items": ["9", "10"], "ungoal": true, "asked": true }),
      "PATCH",
      "/projects/p1/todos",
      "",
    ),
    ("project_tag", json!({ "project": "p1" }), "GET", "/projects/p1/tags", ""),
    ("project_context", json!({ "project": "p1" }), "GET", "/projects/p1/context", ""),
    (
      "project_context",
      json!({ "project": "p1", "text": "What", "version": 0 }),
      "PUT",
      "/projects/p1/context",
      "",
    ),
    ("project_pipeline", json!({ "project": "p1" }), "GET", "/projects/p1/pipelines", ""),
    (
      "project_todo",
      json!({ "project": "p1", "title": "T", "goalText": "B", "role": "coder", "pipeline": "ship" }),
      "POST",
      "/projects/p1/todos",
      "",
    ),
  ]
}

#[tokio::test]
async fn each_entry_calls_its_route_naming_the_holder() {
  let (stand, service) = stand().await;
  for (entry, arguments, method, path, query) in route_cases() {
    let answered = answer(&handed(entry, arguments.clone()), &service).await;
    assert!(!answered.is_error, "{entry}: {}", answered.text());
    let last = stand.asked.lock().unwrap().last().cloned().unwrap();
    assert_eq!((last.0.as_str(), last.1.as_str(), last.2.as_str()), (method, path, query), "{entry}");
    assert_eq!(last.4, "agent-a", "{entry}");
    if method != "GET" {
      for name in ["project", "item", "unlink", "delete", "ungoal", "unsorted"] {
        assert!(last.3.get(name).is_none(), "{entry} sent {name} in its body");
      }
    }
  }
  assert!(
    stand
      .asked
      .lock()
      .unwrap()
      .iter()
      .any(|asked| asked.3 == json!({ "goalText": "G", "background": "W" })),
    "an edit of the words reaches the service"
  );
  assert!(
    stand
      .asked
      .lock()
      .unwrap()
      .iter()
      .any(|asked| asked.3 == json!({ "items": ["9", "10"], "goal": null, "asked": true })),
    "several items are taken off their goals in one call"
  );
  // A missing path argument, and a session naming no holder, are refused before any call.
  let before = asked(&stand);
  let refused = answer(&handed("project_open", json!({})), &service).await;
  assert!(refused.is_error);
  let mut holderless = handed("project_open", json!({ "project": "p1" }));
  holderless.session.holder_name = String::new();
  let refused = answer(&holderless, &service).await;
  assert!(refused.is_error, "{}", refused.text());
  assert_eq!(asked(&stand), before);
}

#[tokio::test]
async fn a_refusal_says_who_may_and_what_next() {
  let (_, service) = stand().await;
  let refused = answer(&handed("project_open", json!({ "project": "hidden" })), &service).await;
  assert!(refused.is_error);
  assert_eq!(
    refused.text(),
    "This asks the edit permission on the project. Who may: a member holding edit or more. Next: Ask a member who manages the project. (forbidden)"
  );
}

/// A data root of its own holding the env file's `text` where one is given, and a session handing it.
fn session_with_env(name: &str, text: Option<&str>) -> (std::path::PathBuf, Session) {
  let root = std::env::temp_dir().join(format!("project-tool-{}-{name}", std::process::id()));
  std::fs::create_dir_all(root.join("env")).unwrap();
  if let Some(text) = text {
    std::fs::write(root.join(project_tool::ENV_FILE), text).unwrap();
  }
  let mut session = Session::default();
  session
    .variables
    .insert(project_tool::DATA_ROOT_VARIABLE.to_owned(), root.display().to_string());
  (root, session)
}

#[test]
fn the_service_is_found_in_the_env_file_of_the_data_root() {
  let (root, session) =
    session_with_env("found", Some("PROJECT_ADDRESS=http://127.0.0.1:1/\nPROJECT_TOKEN=secret\n"));
  let service = project_tool::service(&session).expect("the service is found");
  assert_eq!(service.url, "http://127.0.0.1:1");
  assert_eq!(service.token, "secret");
  std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_env_file_that_cannot_be_read_is_refused_naming_the_file() {
  let (root, session) = session_with_env("unread", None);
  let why = project_tool::service(&session).expect_err("no env file is no service");
  assert!(why.contains(project_tool::ENV_FILE) && why.contains("could not be read"), "{why}");
  std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_env_file_without_the_token_is_refused_naming_the_variables_and_the_file() {
  let (root, session) = session_with_env("untokened", Some("PROJECT_ADDRESS=http://127.0.0.1:1\n"));
  let why = project_tool::service(&session).expect_err("no token is no service");
  assert!(why.contains("PROJECT_TOKEN") && why.contains(project_tool::ENV_FILE), "{why}");
  std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn a_call_goes_under_the_tool_hosts_key_first_and_under_the_token_where_it_is_refused() {
  for (key, sent) in [("agency-key", vec!["agency-key"]), ("unknown-key", vec!["unknown-key", "token"])] {
    let (stand, mut service) = stand().await;
    service.key = Some(key.to_owned());

    let answer = answer(&handed("project_list", json!({})), &service).await;

    assert!(!answer.is_error, "{}", answer.text());
    let sent: Vec<String> = sent.iter().map(|bearer| format!("Bearer {bearer}")).collect();
    assert_eq!(*stand.bearers.lock().unwrap(), sent);
    assert_eq!(asked(&stand), 1);
  }
}

#[test]
fn the_tool_hosts_key_is_read_from_the_data_root_where_one_stands() {
  let (root, session) =
    session_with_env("keyed", Some("PROJECT_ADDRESS=http://127.0.0.1:1\nPROJECT_TOKEN=secret\n"));
  assert_eq!(project_tool::service(&session).expect("the service is found").key, None);
  std::fs::create_dir_all(root.join("env/identity")).unwrap();
  std::fs::write(root.join(project_tool::IDENTITY_FILE), "agency-key\n").unwrap();
  let service = project_tool::service(&session).expect("the service is found");
  assert_eq!(service.key.as_deref(), Some("agency-key"));
  std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn a_call_names_the_rounds_room_and_message_as_the_place_records_them() {
  let (stand, mut service) = stand().await;
  service.key = Some("unknown-key".into());
  let place = std::env::temp_dir().join(format!("project-tool-place-{}", std::process::id()));
  std::fs::create_dir_all(&place).unwrap();
  let called = |arguments: Value| {
    let mut handed = handed("project_context", arguments);
    handed.session.labels.place = Some(place.clone());
    handed
  };
  let written = |run: &str| std::fs::write(place.join("run.json"), run).unwrap();
  let named = (Some("-100".to_owned()), Some("12".to_owned()), None::<String>);
  let last = || stand.rounds.lock().unwrap().last().cloned().unwrap();

  written(r#"{ "person": false, "env": { "BMO_RUN_CHAT": "-100" } }"#);
  answer(&called(json!({ "project": "p1", "message": 12 })), &service).await;
  // The try under the unit's key and the one under the token alike.
  assert_eq!(*stand.rounds.lock().unwrap(), [named.clone(), named.clone()]);
  let (_, _, query, body, _) = stand.asked.lock().unwrap().last().cloned().unwrap();
  assert!(!query.contains("message") && body.get("message").is_none(), "{query} {body}");

  // With no message named, the send's own and those pushed into it since go; another run's note is not this one's.
  written(
    r#"{ "person": false, "env": { "BMO_RUN_CHAT": "-100", "BMO_RUN_NAME": "r1", "BMO_RUN_MESSAGES": "12,14" } }"#,
  );
  let pushed = |run: &str| json!({ "run": run, "messages": [15, 12] }).to_string();
  for (run, messages) in [("r1", "12,14,15"), ("r0", "12,14")] {
    std::fs::write(place.join("pushed.json"), pushed(run)).unwrap();
    answer(&called(json!({ "project": "p1" })), &service).await;
    assert_eq!(last(), (Some("-100".to_owned()), None, Some(messages.to_owned())), "{run}");
  }
  answer(&called(json!({ "project": "p1", "message": 12 })), &service).await;
  assert_eq!(last(), named, "a named message goes alone");

  written(r#"{ "person": true, "env": { "BMO_RUN_CHAT": "-100" } }"#);
  answer(&called(json!({ "project": "p1", "message": 12 })), &service).await;
  assert_eq!(last(), (None, None, None), "a typed line");

  let before = asked(&stand);
  written("{ half");
  let refused = answer(&called(json!({ "project": "p1" })), &service).await;
  assert!(refused.is_error, "{}", refused.text());
  assert_eq!(asked(&stand), before, "nothing is asked without the room");

  std::fs::remove_dir_all(&place).unwrap();
  answer(&called(json!({ "project": "p1" })), &service).await;
  assert_eq!(last(), (None, None, None), "a place with no send");
}

#[tokio::test]
async fn the_room_entry_lists_links_and_unlinks() {
  let (stand, service) = stand().await;

  for (arguments, method, path) in [
    (json!({ "project": "p1" }), "GET", "/projects/p1/linked-rooms"),
    (json!({ "project": "p1", "room": "-100" }), "PUT", "/projects/p1/linked-rooms/-100"),
    (
      json!({ "project": "p1", "room": "-100", "unlink": true }),
      "DELETE",
      "/projects/p1/linked-rooms/-100",
    ),
  ] {
    answer(&handed("project_room", arguments), &service).await;
    let (got_method, got_path, ..) = stand.asked.lock().unwrap().last().cloned().unwrap();
    assert_eq!((got_method.as_str(), got_path.as_str()), (method, path));
  }
}

#[tokio::test]
async fn with_no_project_the_goal_tag_and_todo_entries_reach_the_persons_own_list() {
  let (stand, service) = stand().await;
  let cases = [
    ("project_goal", json!({}), "GET", "/goals"),
    ("project_goal", json!({ "title": "T" }), "POST", "/goals"),
    ("project_goal", json!({ "goal": "g1", "state": "done" }), "PATCH", "/goals/g1"),
    ("project_goal", json!({ "goal": "g1", "delete": true }), "DELETE", "/goals/g1"),
    ("project_todo", json!({ "unsorted": true }), "GET", "/unsorted"),
    ("project_tag", json!({}), "GET", "/tags"),
    ("project_todo", json!({ "items": ["9"], "goal": "g1" }), "PATCH", "/todos"),
    ("project_todo", json!({ "item": "9", "ungoal": true }), "PATCH", "/todos"),
  ];

  for (entry, arguments, method, path) in cases {
    let answered = answer(&handed(entry, arguments.clone()), &service).await;
    assert!(!answered.is_error, "{entry} {arguments}: {}", answered.text());
    let last = stand.asked.lock().unwrap().last().cloned().unwrap();
    assert_eq!((last.0.as_str(), last.1.as_str()), (method, path), "{entry} {arguments}");
  }
  let moved = stand.asked.lock().unwrap().last().cloned().unwrap();
  assert_eq!(moved.3, json!({ "items": ["9"], "goal": null }));
}

#[tokio::test]
async fn with_no_project_nothing_is_raised_and_no_words_of_an_item_change() {
  let (stand, service) = stand().await;
  let refused = [
    json!({ "title": "T", "goalText": "B", "role": "coder" }),
    json!({ "item": "9", "title": "New" }),
    json!({ "item": "9", "goal": "g1", "goalText": "G" }),
  ];

  for arguments in refused {
    let answered = answer(&handed("project_todo", arguments.clone()), &service).await;
    assert!(answered.is_error, "{arguments}");
  }
  let empty = answer(&handed("project_goal", json!({ "project": "" })), &service).await;
  assert!(empty.is_error, "{}", empty.text());
  assert_eq!(asked(&stand), 0);
}
