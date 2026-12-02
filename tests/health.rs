//! The health route and the store it answers for (`docs/api.md`, 「Health」, 「The control port」).

use axum::http::StatusCode;
use bmo_project::store::Store;

use crate::support::{CONSOLE, Scratch, TOKEN, answered, started};

#[tokio::test]
async fn health_answers_ready_once_the_store_is_open() {
  let (ran, _scratch) = started("health-ready").await;

  let (status, body) = answered(ran.call("GET", "/health", TOKEN)).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["ready"], true);
  assert!(body["reason"].is_null());
  assert_eq!(body["version"], bmo_project::VERSION);
}

#[tokio::test]
async fn health_takes_the_console_credential_too() {
  let (ran, _scratch) = started("health-console").await;

  let (status, body) = answered(ran.call("GET", "/health", CONSOLE)).await;

  assert_eq!(status, StatusCode::OK);
  assert_eq!(body["ready"], true);
}

#[tokio::test]
async fn health_refuses_a_call_with_no_token_or_a_wrong_one() {
  let (ran, _scratch) = started("health-refused").await;

  for token in ["", "not-the-token"] {
    let (status, body) = answered(ran.call("GET", "/health", token)).await;

    assert_eq!(status, StatusCode::UNAUTHORIZED, "token {token:?}");
    assert_eq!(body["code"], "unauthorized");
  }
}

#[tokio::test]
async fn an_unknown_route_answers_no_route() {
  let (ran, _scratch) = started("no-route").await;

  let (status, body) = answered(ran.call("GET", "/nowhere", TOKEN)).await;

  assert_eq!(status, StatusCode::NOT_FOUND);
  assert_eq!(body["code"], "no-route");
}

#[test]
fn the_store_takes_every_schema_step_once() {
  let scratch = Scratch::make("store-steps");
  let path = scratch.join("project.db");

  let first = Store::open(&path).expect("the store opens").version().expect("the version reads");
  let again = Store::open(&path).expect("the store opens again").version().expect("the version reads");

  assert!(first > 0);
  assert_eq!(again, first);
}

#[tokio::test]
async fn a_stop_ends_the_open_event_streams_and_the_service_with_them() {
  let scratch = crate::support::Scratch::make("stop-streams");
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
  let listen = listener.local_addr().expect("the listener names its address");
  let settings = crate::support::settings(&scratch, listen);
  let address = settings.base_address();
  let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
  let served = tokio::spawn(bmo_project::serve_on(settings, listener, async move {
    let _ = stopped.await;
  }));
  let client = reqwest::Client::builder().no_proxy().build().expect("an HTTP client");
  let stream = client
    .get(format!("{address}/events?account=2"))
    .bearer_auth(TOKEN)
    .send()
    .await
    .expect("the stream opens");
  assert_eq!(stream.status(), StatusCode::OK);

  stop.send(()).expect("the stop is sent");
  let ended = tokio::time::timeout(std::time::Duration::from_secs(10), served).await;

  assert!(ended.is_ok(), "the service waited on an open stream past its stop");
  drop(stream);
}

#[tokio::test]
async fn units_named_nowhere_are_found_by_their_own_files_under_the_data_root() {
  let scratch = crate::support::Scratch::make("peers");
  std::fs::create_dir_all(scratch.join("env")).expect("the env folder is made");
  std::fs::write(scratch.join("env/web.toml"), "[server]\nlisten = \"127.0.0.1:4001\"\ntoken = \"w\"\n")
    .unwrap();
  std::fs::write(scratch.join("env/receiver.toml"), "listen = \"0.0.0.0:4002\"\n").unwrap();
  std::fs::write(scratch.join("env/receiver.token"), "r\n").unwrap();
  std::fs::write(scratch.join("env/agency.env"), "AGENCY_CONTROL_PORT=4003\nAGENCY_CONTROL_TOKEN=a\n")
    .unwrap();
  std::fs::write(scratch.join("env/bmo-job.toml"), "[server]\nlisten = \"127.0.0.1:4004\"\n").unwrap();
  std::fs::write(scratch.join("env/job-project.token"), "j\n").unwrap();
  let folder = scratch.join("conf");
  std::fs::create_dir_all(&folder).unwrap();
  std::fs::write(
    folder.join("settings.local.toml"),
    format!("[server]\ndata_root = \"{}\"\n", scratch.path.display()),
  )
  .unwrap();
  let settings =
    bmo_project::settings::Settings::read(&folder, Some(std::collections::HashMap::new())).unwrap();

  std::fs::write(scratch.join("env/note.toml"), "[server]\nlisten = \"127.0.0.1:4005\"\ntoken = \"n\"\n")
    .unwrap();
  let note = bmo_project::settings::Source {
    address: String::new(),
    token_file: std::path::PathBuf::new(),
    settings: "note.toml".into(),
    kinds: vec!["note".to_owned()],
  };
  use bmo_project::peers;
  // A source's own file says where the service listens; its three reads stand under the contract's path there.
  assert_eq!(
    peers::source(&settings, &note),
    ("http://127.0.0.1:4005/project-source".to_owned(), "n".to_owned())
  );
  // A source named by an address is called at exactly the base that address gives, with its own token file.
  std::fs::write(scratch.join("env/source.token"), "s\n").unwrap();
  let named = bmo_project::settings::Source {
    address: "127.0.0.1:4006".to_owned(),
    token_file: "source.token".into(),
    ..note.clone()
  };
  assert_eq!(peers::source(&settings, &named), ("http://127.0.0.1:4006".to_owned(), "s".to_owned()));
  assert_eq!(peers::web(&settings), ("http://127.0.0.1:4001".to_owned(), "w".to_owned()));
  assert_eq!(peers::receiver(&settings), ("http://127.0.0.1:4002".to_owned(), "r".to_owned()));
  assert_eq!(peers::agency(&settings), ("http://127.0.0.1:4003".to_owned(), "a".to_owned()));
  assert_eq!(peers::job(&settings), ("http://127.0.0.1:4004".to_owned(), "j".to_owned()));
}
