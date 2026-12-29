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

/// A store that has taken the first `steps` of the schema, as an earlier build left it.
fn taken(name: &str, steps: usize) -> (Scratch, rusqlite::Connection) {
  let scratch = Scratch::make(name);
  let connection = rusqlite::Connection::open(scratch.join("project.db")).expect("a store opens");
  connection.pragma_update(None, "foreign_keys", true).expect("the keys are kept");
  for step in &bmo_project::store::STEPS[..steps] {
    connection.execute_batch(step).expect("an earlier step is taken");
  }
  connection
    .pragma_update(None, "user_version", steps as i64)
    .expect("the store stands at that step");
  (scratch, connection)
}

/// The store before goals became one kind, with one record of every kind that step moves: a project goal with a
/// condition, three short-term goals in their states, an issue under one of them with a comment, and the context the
/// goal's words join.
fn stood(name: &str) -> (Scratch, rusqlite::Connection) {
  let (scratch, connection) = taken(name, 1);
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
fn making_one_kind_of_goal_loses_nothing_that_named_one() {
  let (scratch, standing) = stood("goal-step");
  let path = scratch.join("project.db");
  drop(standing);

  let store = Store::open(&path).expect("the store takes the goal step");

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

  let left: String = connection
    .query_row("SELECT subject FROM pending WHERE step = 'raise-left'", [], |row| row.get(0))
    .expect("the issue is left to be raised");
  let left: serde_json::Value = serde_json::from_str(&left).expect("it reads");
  assert_eq!(left["goal"], "g1", "and the issue still bears on its goal");
  assert!(
    left["background"].as_str().unwrap().contains("On the page."),
    "a goal built again takes an issue's thread with it: {left}"
  );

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

/// The names of the store's tables.
fn tables(store: &Store) -> Vec<String> {
  store
    .with(|db| {
      let mut statement = db.prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?;
      let rows = statement.query_map([], |row| row.get(0))?;
      rows.collect()
    })
    .expect("the schema reads")
}

#[test]
fn dropping_the_checklist_and_the_issues_keeps_the_tags_of_the_jobs() {
  let (scratch, connection) = taken("drop-kinds", 15);
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, created_at, changed_at)
         VALUES ('p','Shop','c','4','4',1,1);
       INSERT INTO tags (id, project, name, color, position) VALUES ('t1','p','Bug','sky',1), ('t2','p','Idea','red',2);
       INSERT INTO tag_marks (tag, kind, ref) VALUES ('t2','job','9'), ('t1','job','9'), ('t1','issue','i1');
       INSERT INTO issues (id, project, number, title, state, severity, raised_by, raised_at, changed_at)
         VALUES ('i1','p',1,'Bare','open','low','4',1,1);",
    )
    .expect("the records of the earlier step are written");
  drop(connection);
  let (empty, connection) = taken("drop-kinds-empty", 15);
  drop(connection);

  let store = Store::open(&scratch.join("project.db")).expect("the store takes the step");
  let bare = Store::open(&empty.join("project.db")).expect("an empty store takes the step");

  assert_eq!(store.job_tags("p").expect("the tags read")["9"], ["t2", "t1"]);
  for gone in ["issues", "comments", "issue_items", "checklist", "tag_marks"] {
    assert!(!tables(&store).iter().any(|name| name == gone), "{gone}");
    assert!(!tables(&bare).iter().any(|name| name == gone), "{gone}");
  }
  assert_eq!(store.pending_steps("p").expect("the steps read"), ["raise-left"]);
  // An issue with no body, goal, assignee or comment still says what it was.
  let subject: String = store
    .with(|db| db.query_row("SELECT subject FROM pending", [], |row| row.get(0)))
    .expect("the entry left reads");
  assert!(subject.contains("Severity: low"), "{subject}");
}

#[test]
fn a_project_made_before_it_held_a_colour_takes_the_tone_its_room_stood_in() {
  let (scratch, connection) = taken("colour-step", 4);
  let path = scratch.join("project.db");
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
  let (scratch, connection) = taken("scope-room-step", 9);
  let path = scratch.join("project.db");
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
  assert_eq!(waiting("live"), ["scope-room", "room-picture"]);
  assert_eq!(waiting("shelved"), ["scope-room", "room-picture"]);
  assert!(waiting("roomless").is_empty());
}

#[test]
fn every_room_standing_is_left_to_be_handed_its_project_s_picture() {
  let (scratch, connection) = taken("room-picture-step", 16);
  let path = scratch.join("project.db");
  connection
    .execute_batch(
      "INSERT INTO projects (id, name, company, made_by, owner_account, room, created_at, changed_at, archived_at)
         VALUES ('live','A','c','a','a','15',1,1,NULL),
                ('shelved','B','c','a','a','16',1,1,2),
                ('roomless','C','c','a','a',NULL,1,1,NULL);",
    )
    .expect("the records of the earlier step are written");
  drop(connection);

  let store = Store::open(&path).expect("the store takes the picture step");

  let waiting = |id: &str| store.pending_steps(id).expect("the steps read");
  assert_eq!(waiting("live"), ["room-picture"]);
  assert_eq!(waiting("shelved"), ["room-picture"]);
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

#[test]
fn the_pipeline_is_found_by_the_files_it_keeps_and_is_not_installed_without_them() {
  let scratch = crate::support::Scratch::make("owning-peers");
  let folder = scratch.join("conf");
  std::fs::create_dir_all(scratch.join("env")).expect("the env folder is made");
  std::fs::create_dir_all(&folder).unwrap();
  std::fs::write(
    folder.join("settings.local.toml"),
    format!("[server]\ndata_root = \"{}\"\n", scratch.path.display()),
  )
  .unwrap();
  let settings =
    bmo_project::settings::Settings::read(&folder, Some(std::collections::HashMap::new())).unwrap();
  use bmo_project::peers;
  let none = (String::new(), String::new());

  assert_eq!(peers::pipeline(&settings).unwrap(), none);

  std::fs::write(scratch.join("env/pipeline.env"), "AGENCY_PIPELINE_PORT=4007\n").unwrap();
  std::fs::write(scratch.join("env/agency.env"), "AGENCY_CONTROL_TOKEN=a\n").unwrap();

  assert_eq!(
    peers::pipeline(&settings).unwrap(),
    ("http://127.0.0.1:4007".to_owned(), "a".to_owned())
  );
}
