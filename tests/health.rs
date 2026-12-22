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

/// The store of the step before the last, with one record of every kind that step moves: a project goal with a
/// condition, three short-term goals in their states, an issue under one of them with a comment, and the context the
/// goal's words join.
fn stood(name: &str) -> (Scratch, rusqlite::Connection) {
  let scratch = Scratch::make(name);
  let connection = rusqlite::Connection::open(scratch.join("project.db")).expect("a store opens");
  connection.pragma_update(None, "foreign_keys", true).expect("the keys are kept");
  connection.execute_batch(bmo_project::store::STEPS[0]).expect("the first step is taken");
  connection
    .pragma_update(None, "user_version", 1)
    .expect("the store stands at the first step");
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, goal_reached_at, created_at, changed_at)
         VALUES ('p','Shop','c','a','a',7,1,1);
       INSERT INTO context_versions (project, version, text, written_by, written_at) VALUES ('p',1,'We build a shop.','a',1);
       INSERT INTO goal_versions (project, version, statement, conditions, written_by, written_at)
         VALUES ('p',1,'It serves the town.','[\"Orders ship\"]','a',2);
       INSERT INTO short_goals (id, project, title, why, due_at, state, position, set_by, set_at, changed_at)
         VALUES ('g1','p','Sign in','first',100,'active',1,'a',1,1),
                ('g2','p','Checkout','next',NULL,'reached',2,'a',1,1),
                ('g3','p','Old plan','',NULL,'dropped',3,'a',1,1);
       INSERT INTO issues (id, project, number, title, state, severity, raised_by, raised_at, goal, changed_at)
         VALUES ('i1','p',1,'Slow sign-in','open','high','a',1,'g1',1);
       INSERT INTO comments (id, issue, body, by, at) VALUES ('c1','i1','On the page.','a',1);",
    )
    .expect("the records of the earlier step are written");
  (scratch, connection)
}

#[test]
fn the_last_step_makes_one_kind_of_goal_without_losing_what_named_it() {
  let (scratch, standing) = stood("goal-step");
  let path = scratch.join("project.db");
  drop(standing);

  let store = Store::open(&path).expect("the store takes the last step");

  let connection = rusqlite::Connection::open(&path).expect("the moved store opens");
  let moved: Vec<(String, String, String)> = connection
    .prepare("SELECT id, title, state FROM goals ORDER BY position")
    .expect("the goals read")
    .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
    .expect("the goals answer")
    .collect::<rusqlite::Result<Vec<_>>>()
    .expect("every goal reads");
  assert_eq!(
    moved,
    vec![
      ("g1".to_owned(), "Sign in".to_owned(), "active".to_owned()),
      ("g2".to_owned(), "Checkout".to_owned(), "done".to_owned())
    ],
    "the goals keep their ids, so the items naming them in bmo-job still name them"
  );

  let issue: Option<String> = connection
    .query_row("SELECT goal FROM issues WHERE id = 'i1'", [], |row| row.get(0))
    .expect("the issue reads");
  assert_eq!(issue.as_deref(), Some("g1"), "and the issue still bears on its goal");
  let comments: i64 = connection
    .query_row("SELECT COUNT(*) FROM comments", [], |row| row.get(0))
    .expect("the comments read");
  assert_eq!(comments, 1, "a goal built again takes an issue's thread with it");

  let context: String = connection
    .query_row("SELECT text FROM context_versions WHERE version = 2", [], |row| row.get(0))
    .expect("the context's new version reads");
  assert_eq!(context, "We build a shop.\n\nIt serves the town.\n- Orders ship");

  let choices: i64 = connection
    .query_row("SELECT COUNT(*) FROM goal_repositories", [], |row| row.get(0))
    .expect("a goal's repositories stand");
  assert_eq!(choices, 0, "no goal has chosen a repository yet");
  for gone in ["short_goals", "goal_versions"] {
    let held: i64 = connection
      .query_row("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1", [gone], |row| {
        row.get(0)
      })
      .expect("the schema reads");
    assert_eq!(held, 0, "{gone} is gone with the kind it held");
  }
  let columns: Vec<String> = connection
    .prepare("SELECT name FROM pragma_table_info('projects')")
    .expect("the projects read")
    .query_map([], |row| row.get(0))
    .expect("the columns answer")
    .collect::<rusqlite::Result<Vec<_>>>()
    .expect("every column reads");
  assert!(!columns.iter().any(|name| name == "goal_reached_at"), "{columns:?}");
  assert_eq!(store.version().expect("the version reads"), bmo_project::store::STEPS.len());
}

#[test]
fn a_project_made_before_it_held_a_colour_takes_the_tone_its_room_stood_in() {
  let scratch = Scratch::make("colour-step");
  let path = scratch.join("project.db");
  let connection = rusqlite::Connection::open(&path).expect("a store opens");
  for step in &bmo_project::store::STEPS[..4] {
    connection.execute_batch(step).expect("an earlier step is taken");
  }
  connection
    .pragma_update(None, "user_version", 4)
    .expect("the store stands before the colour");
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, room, created_at, changed_at)
         VALUES ('low','A','c','a','a','-9000000000129',1,1),
                ('high','B','c','a','a','15',1,1),
                ('roomless','C','c','a','a',NULL,1,1);",
    )
    .expect("the records of the earlier step are written");
  drop(connection);

  let store = Store::open(&path).expect("the store takes the colour step");

  let colour = |id: &str| store.project(id).expect("the project reads").expect("it stands").color;
  assert_eq!(colour("low"), "orange");
  assert_eq!(colour("high"), "pink");
  assert!(bmo_project::projects::COLORS.contains(&colour("roomless").as_str()));
}

#[test]
fn a_room_made_before_its_scope_was_bound_is_left_for_the_beat_to_bind() {
  let scratch = Scratch::make("scope-room-step");
  let path = scratch.join("project.db");
  let connection = rusqlite::Connection::open(&path).expect("a store opens");
  for step in &bmo_project::store::STEPS[..9] {
    connection.execute_batch(step).expect("an earlier step is taken");
  }
  connection
    .pragma_update(None, "user_version", 9)
    .expect("the store stands before the binding");
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, room, created_at, changed_at, archived_at)
         VALUES ('live','A','c','a','a','15',1,1,NULL),
                ('shelved','B','c','a','a','16',1,1,2),
                ('roomless','C','c','a','a',NULL,1,1,NULL);",
    )
    .expect("the records of the earlier step are written");
  drop(connection);

  let store = Store::open(&path).expect("the store takes the binding step");

  let waiting = |id: &str| store.pending_steps(id).expect("the steps read");
  assert_eq!(waiting("live"), ["scope-room"]);
  assert_eq!(waiting("shelved"), ["scope-room"]);
  assert!(waiting("roomless").is_empty());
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

#[test]
fn the_pipeline_and_research_are_found_by_the_files_they_keep_and_are_not_installed_without_them() {
  let scratch = crate::support::Scratch::make("owning-peers");
  let folder = scratch.join("conf");
  std::fs::create_dir_all(scratch.join("env")).expect("the env folder is made");
  std::fs::create_dir_all(scratch.join("research")).expect("the research folder is made");
  std::fs::create_dir_all(&folder).unwrap();
  std::fs::write(
    folder.join("settings.local.toml"),
    format!("[server]\ndata_root = \"{}\"\n", scratch.path.display()),
  )
  .unwrap();
  let settings =
    bmo_project::settings::Settings::read(&folder, Some(std::collections::HashMap::new())).unwrap();
  use bmo_project::{peers, research};
  let none = (String::new(), String::new());

  assert_eq!(peers::pipeline(&settings).unwrap(), none);
  assert_eq!(research::found(&settings).unwrap(), none);

  std::fs::write(scratch.join("env/pipeline.env"), "AGENCY_PIPELINE_PORT=4007\n").unwrap();
  std::fs::write(scratch.join("env/agency.env"), "AGENCY_CONTROL_TOKEN=a\n").unwrap();
  std::fs::write(scratch.join("research/settings.toml"), "store = \"research\"\n").unwrap();

  assert_eq!(
    peers::pipeline(&settings).unwrap(),
    ("http://127.0.0.1:4007".to_owned(), "a".to_owned())
  );
  // Research before its first start: its own port where none is named, and no token file yet.
  assert_eq!(research::found(&settings).unwrap(), ("http://127.0.0.1:3238".to_owned(), String::new()));

  std::fs::write(scratch.join("research/settings.toml"), "listen = \"0.0.0.0:4008\"\n").unwrap();
  std::fs::write(scratch.join("env/research.token"), "r\n").unwrap();

  assert_eq!(
    research::found(&settings).unwrap(),
    ("http://127.0.0.1:4008".to_owned(), "r".to_owned())
  );
}
