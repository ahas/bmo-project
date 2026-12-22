//! The road the project service's calls to another unit travel: the unit's socket beside its port where
//! one answers on this machine, its address everywhere else (`docs/api.md`, 「Calls it makes」).
//!
//! Every unit is reached through one `Upstream`, which builds its client from the address the settings
//! give it, so the road is checked from that one place: a stand-in unit answers a read with the road it was
//! reached by.

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use bmo_project::peers;
use bmo_project::settings::{Settings, settled_data_root};
use bmo_project::upstream::{Failed, Upstream};
use serde_json::{Value, json};

use crate::support::Scratch;

/// A stand-in unit, answering the route with the road it was reached by.
fn answered_on(road: &'static str) -> Router {
  Router::new().route("/road", get(move || async move { axum::Json(json!({ "by": road })) }))
}

/// The road the stand-in named in its answer.
async fn road_a_call_took(base: &str) -> String {
  let unit = Upstream::at("a unit", base, "unit-token").expect("the client is built");
  let answer: Value = unit.get("/road").await.expect("the unit answered");
  answer["by"].as_str().expect("the answer named its road").to_owned()
}

#[tokio::test]
async fn a_call_to_a_unit_with_a_socket_beside_its_port_is_answered_on_that_socket() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  let sockets = bmo_app_transport::beside(&listener);
  let held = sockets.into_iter().next().expect("the socket beside the port");
  // The road is answered by the listener and the path kept by its standing: the test serves on the
  // one and clears the other once its own assertion has run.
  let (on_socket, standing) = held.into_parts();
  let over_address = tokio::spawn(async move { axum::serve(listener, answered_on("address")).await });
  let over_socket = tokio::spawn(async move { axum::serve(on_socket, answered_on("socket")).await });

  let said = road_a_call_took(&base).await;

  assert_eq!(said, "socket", "the call reached the unit by its socket");
  over_address.abort();
  over_socket.abort();
  drop(standing);
}

#[tokio::test]
async fn a_call_to_a_unit_with_no_socket_beside_its_port_is_answered_on_its_address() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  if let Some(standing) = bmo_app_transport::path_for(&base) {
    let _ = std::fs::remove_file(standing);
  }
  let over_address = tokio::spawn(async move { axum::serve(listener, answered_on("address")).await });

  let said = road_a_call_took(&base).await;

  assert_eq!(said, "address", "with no socket the address carries the call");
  over_address.abort();
}

/// A stand-in unit whose every answer is the status and the text given, which is not JSON.
async fn answering_text(status: StatusCode, text: &'static str) -> String {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  if let Some(standing) = bmo_app_transport::path_for(&base) {
    let _ = std::fs::remove_file(standing);
  }
  let router = Router::new().route("/read", get(move || async move { (status, text) }));
  tokio::spawn(async move { axum::serve(listener, router).await });
  base
}

#[tokio::test]
async fn a_success_whose_body_is_not_json_is_a_failure_naming_the_unit_and_the_route() {
  let base = answering_text(StatusCode::OK, "not json").await;
  let unit = Upstream::at("the stand-in", &base, "unit-token").expect("the client is built");

  let failed = unit.get("/read").await.expect_err("an answer that does not read is no answer");

  match failed {
    Failed::Unreachable(why) => assert!(why.contains("the stand-in") && why.contains("/read"), "{why}"),
    other => panic!("{other:?}"),
  }
}

#[tokio::test]
async fn a_refusal_whose_body_is_not_json_is_still_the_units_refusal() {
  let base = answering_text(StatusCode::FORBIDDEN, "no").await;
  let unit = Upstream::at("the stand-in", &base, "unit-token").expect("the client is built");

  let failed = unit.get("/read").await.expect_err("the unit refused");

  assert!(failed.is(StatusCode::FORBIDDEN), "{failed:?}");
}

/// Settings over a data root of the scratch's own, the files under its `env/` written as `files` give them.
fn settings_over(scratch: &Scratch, config: &str, files: &[(&str, &str)]) -> Settings {
  std::fs::create_dir_all(scratch.join("env")).unwrap();
  for (name, text) in files {
    std::fs::write(scratch.join("env").join(name), text).unwrap();
  }
  let folder = scratch.join("conf");
  std::fs::create_dir_all(&folder).unwrap();
  std::fs::write(
    folder.join("settings.local.toml"),
    format!("[server]\ndata_root = \"{}\"\n{config}", scratch.path.display()),
  )
  .unwrap();
  Settings::read(&folder, Some(std::collections::HashMap::new())).unwrap()
}

#[test]
fn a_unit_no_setting_and_no_file_names_is_not_named() {
  let scratch = Scratch::make("peers-none");
  let settings = settings_over(&scratch, "", &[]);

  assert_eq!(peers::web(&settings).unwrap(), (String::new(), String::new()));
  assert_eq!(peers::agency(&settings).unwrap(), (String::new(), String::new()));
  assert_eq!(peers::job(&settings).unwrap(), (String::new(), String::new()));
  assert_eq!(peers::brain(&settings).unwrap(), (String::new(), String::new()));
}

#[test]
fn a_peer_file_that_does_not_read_is_refused_naming_the_file() {
  let scratch = Scratch::make("peers-unread");
  let settings =
    settings_over(&scratch, "", &[("web.toml", "[server\nlisten ="), ("bmo-job.toml", "[server]\n")]);

  let web = peers::web(&settings).expect_err("a table that does not parse is no address");
  let job = peers::job(&settings).expect_err("a table without its listen is no address");

  assert!(web.contains("web.toml") && web.contains("TOML"), "{web}");
  assert!(job.contains("bmo-job.toml") && job.contains("listen"), "{job}");
}

#[test]
fn a_peer_file_that_names_an_address_and_no_token_is_refused_naming_the_file_and_the_key() {
  let scratch = Scratch::make("peers-untokened");
  let settings = settings_over(
    &scratch,
    "",
    &[
      ("web.toml", "[server]\nlisten = \"127.0.0.1:4001\"\n"),
      ("receiver.toml", "listen = \"127.0.0.1:4002\"\n"),
      ("agency.env", "AGENCY_CONTROL_PORT=4003\n"),
    ],
  );

  let web = peers::web(&settings).expect_err("no token");
  let receiver = peers::receiver(&settings).expect_err("no token file");
  let agency = peers::agency(&settings).expect_err("no token");

  assert!(web.contains("web.toml") && web.contains("token"), "{web}");
  assert!(receiver.contains("receiver.token"), "{receiver}");
  assert!(agency.contains("agency.env") && agency.contains("AGENCY_CONTROL_TOKEN"), "{agency}");
}

#[test]
fn a_unit_named_by_its_address_and_no_token_file_is_refused_naming_the_file() {
  let scratch = Scratch::make("peers-named");
  let settings = settings_over(&scratch, "[web]\naddress = \"127.0.0.1:4001\"\n", &[]);

  let why = peers::web(&settings).expect_err("the token file is not there");

  assert!(why.contains("web.token"), "{why}");
}

#[test]
fn the_agency_port_stands_as_declared_where_its_env_file_names_none() {
  let scratch = Scratch::make("peers-agency-port");
  let settings = settings_over(&scratch, "", &[("agency.env", "AGENCY_CONTROL_TOKEN=a\n")]);

  assert_eq!(peers::agency(&settings).unwrap(), ("http://127.0.0.1:3220".to_owned(), "a".to_owned()));
}

#[test]
fn the_brain_is_found_by_its_env_file() {
  let scratch = Scratch::make("peers-brain");
  let whole =
    settings_over(&scratch, "", &[("brain.env", "BRAIN_ADDRESS=127.0.0.1:4004\nBRAIN_TOKEN=a\n")]);

  assert_eq!(peers::brain(&whole).unwrap(), ("http://127.0.0.1:4004".to_owned(), "a".to_owned()));

  let untokened = settings_over(&scratch, "", &[("brain.env", "BRAIN_ADDRESS=127.0.0.1:4004\n")]);
  let why = peers::brain(&untokened).expect_err("no token");
  assert!(why.contains("brain.env") && why.contains("BRAIN_TOKEN"), "{why}");
}

#[test]
fn a_data_root_no_setting_and_no_home_gives_is_refused_naming_both() {
  let why = settled_data_root(std::path::Path::new(""), None).expect_err("no root");
  let empty =
    settled_data_root(std::path::Path::new(""), Some("".into())).expect_err("an empty home is none");

  assert!(why.contains("data_root") && why.contains("HOME"), "{why}");
  assert!(empty.contains("HOME"), "{empty}");
  assert_eq!(
    settled_data_root(std::path::Path::new(""), Some("/home/x".into())).unwrap(),
    std::path::PathBuf::from("/home/x/.local/share/bmo/data")
  );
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
    peers::source(&settings, &note).unwrap(),
    ("http://127.0.0.1:4005/project-source".to_owned(), "n".to_owned())
  );
  // A source named by an address is called at exactly the base that address gives, with its own token file.
  std::fs::write(scratch.join("env/source.token"), "s\n").unwrap();
  let named = bmo_project::settings::Source {
    address: "127.0.0.1:4006".to_owned(),
    token_file: "source.token".into(),
    ..note.clone()
  };
  assert_eq!(
    peers::source(&settings, &named).unwrap(),
    ("http://127.0.0.1:4006".to_owned(), "s".to_owned())
  );
  assert_eq!(peers::web(&settings).unwrap(), ("http://127.0.0.1:4001".to_owned(), "w".to_owned()));
  assert_eq!(
    peers::receiver(&settings).unwrap(),
    ("http://127.0.0.1:4002".to_owned(), "r".to_owned())
  );
  assert_eq!(peers::agency(&settings).unwrap(), ("http://127.0.0.1:4003".to_owned(), "a".to_owned()));
  assert_eq!(peers::job(&settings).unwrap(), ("http://127.0.0.1:4004".to_owned(), "j".to_owned()));
}
