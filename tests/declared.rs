//! What the project unit declares to the account service: its own `relations.toml` read, the lines held to the
//! unit's own namespace and to the subjects a declaration may name, the declaration made under its key, asked
//! again while the account service fails and given up where it refuses (`docs/api.md`, 「Who calls」).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::declared::{declare, lines};
use bmo_project::settings::Settings;
use serde_json::json;

use crate::standin::Standin;
use crate::support::{Scratch, keep_key, settings};

#[test]
fn every_line_stands_in_the_units_own_namespace_with_a_subject_a_declaration_may_name() {
  let lines = lines().expect("relations.toml reads");

  assert!(!lines.is_empty());

  for line in &lines {
    // What it asks on another's object the account service judges (bmo-app-sdk's docs/attach.md).
    if !line.object.starts_with("project/") {
      assert_eq!(line.subject, "service:project", "{}", line.object);
      continue;
    }
    let (namespace, rest) = line.object.split_once('/').expect("an object is <namespace>/<kind>:<id>");
    let (_, id) = rest.split_once(':').expect("an object is <namespace>/<kind>:<id>");
    let subject = line.subject.as_str();
    let service = subject.strip_prefix("service:").is_some_and(|name| !name.is_empty());

    assert_eq!(namespace, "project", "{}", line.object);
    assert!(!line.why.trim().is_empty(), "{} has no why", line.object);
    assert!(service || ["public:anyone", "user:*", "system:root"].contains(&subject), "{subject}");

    if id == "*" {
      assert!(
        ["viewer", "editor", "member", "act_for"].contains(&line.relation.as_str()),
        "{}",
        line.object
      );
    }
    if line.relation == "act_for" {
      assert!(service && line.object == "project/user:*", "{subject} {}", line.object);
    }
  }
}

/// The settings of a unit over the account service `web`.
fn over(scratch: &Scratch, web: &Standin) -> Settings {
  let token = scratch.join("web.token");
  std::fs::write(&token, "web-token").expect("the token is written");
  let mut settings = settings(scratch, "127.0.0.1:0".parse().expect("an address"));
  settings.web.address = web.address.clone();
  settings.web.token_file = token;

  settings
}

/// An account service answering each declaration with the next of `statuses`, and 200 past them.
async fn accounts(statuses: Vec<u16>) -> Standin {
  let web = Standin::start().await;
  let statuses = Arc::new(Mutex::new(statuses.into_iter()));
  web.on(move |call| {
    (call.path == "/relations/designed").then(|| {
      let status = statuses.lock().expect("the statuses").next().unwrap_or(200);
      (StatusCode::from_u16(status).expect("a status"), json!({}))
    })
  });

  web
}

#[tokio::test]
async fn the_unit_declares_its_lines_under_its_key_asking_again_while_the_account_service_fails() {
  let scratch = Scratch::make("declare");
  let web = accounts(vec![503, 500]).await;
  let settings = over(&scratch, &web);
  keep_key(&settings.data_root(), "project", "key-project");

  declare(&settings, Duration::ZERO).await.expect("the third ask is taken");

  let calls = web.calls_to("PUT", "/relations/designed");
  assert_eq!(calls.len(), 3);
  assert_eq!((calls[2].caller_key.as_str(), calls[2].token.as_str()), ("key-project", "web-token"));
  assert_eq!(calls[2].body["relations"].as_array().map(Vec::len), Some(lines().unwrap().len()));
}

#[tokio::test]
async fn a_refused_declaration_and_a_unit_with_no_key_ask_no_further() {
  let scratch = Scratch::make("refused");
  let web = accounts(vec![400]).await;
  let settings = over(&scratch, &web);

  assert!(declare(&settings, Duration::ZERO).await.is_err_and(|why| why.contains("key")));
  assert!(web.calls().is_empty());

  keep_key(&settings.data_root(), "project", "key-project");

  assert!(declare(&settings, Duration::ZERO).await.is_err_and(|why| why.contains("400")));
  assert_eq!(web.calls().len(), 1);
}

#[test]
fn the_rights_asked_on_the_receiver_are_those_its_calls_need() {
  let mut asked: Vec<(String, String)> = lines()
    .expect("relations.toml reads")
    .iter()
    .filter(|line| line.object.starts_with("receiver/"))
    .map(|line| (line.relation.clone(), line.object.clone()))
    .collect();
  asked.sort();

  let needed = [
    ("act_for", "receiver/user:*"),
    ("editor", "receiver/instruction:*"),
    ("editor", "receiver/program-room:*"),
    ("editor", "receiver/room:*"),
    ("editor", "receiver/supervisor-removal:*"),
    ("viewer", "receiver/event:*"),
    ("viewer", "receiver/person:*"),
  ]
  .map(|(relation, object)| (relation.to_owned(), object.to_owned()));

  assert_eq!(asked, needed);
}
