//! The deployment a test runs the service in: stand-ins for bmo-web, agency, the receiver, bmo-job and the brain,
//! holding one small company and its people, and the service started over them.
//!
//! Company 1 holds unit 10 (headed by account 2, with account 4 in it) and unit 11 under it (account 3 in it, with a
//! post held by account 5); company 2 holds unit 20 (account 9). Each account's supervisor is `u<account>`, and unit
//! 10 holds the supervisor `team10`. The receiver holds one room, 77, and the supervisors named in it.

use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::app::App;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::standin::{Call, Feed, Standin};
use crate::support::{CONSOLE, Ran, Scratch, TOKEN, answered};

/// The unit's own key in every world.
pub const KEY: &str = "key-project";

/// An attachment as the account service lists it, offering `kinds`.
pub fn attachment(service: &str, address: &str, kinds: &[&str]) -> Value {
  let links: Vec<Value> = kinds
    .iter()
    .map(|kind| json!({ "kind": kind, "name": { "en": kind }, "icon": "i-x", "tab": false }))
    .collect();
  json!({ "service": service, "address": address, "name": { "en": service }, "icon": "i-x", "links": links })
}

/// The stand-ins and the service over them.
pub struct World {
  pub ran: Ran,
  pub web: Standin,
  pub agency: Standin,
  pub receiver: Standin,
  pub job: Standin,
  pub brain: Standin,
  pub pipeline: Standin,
  /// The attached source `note`; `drive` is attached too, at an address nothing answers.
  pub note: Standin,
  /// The items bmo-job holds.
  pub items: Arc<Mutex<Vec<Value>>>,
  /// The role agents agency holds.
  pub agents: Arc<Mutex<Vec<Value>>>,
  /// The jobs agency holds.
  pub jobs: Arc<Mutex<Vec<Value>>>,
  /// The goals bmo-job holds.
  pub goals: Arc<Mutex<Vec<Value>>>,
  /// The questions bmo-job holds.
  pub questions: Arc<Mutex<Vec<Value>>>,
  /// The moment of each room's newest message, by the room's id, as the receiver answers it.
  pub talked: Arc<Mutex<HashMap<String, i64>>>,
  /// The feed of each event stream opened on the receiver, the service's own first.
  pub streams: UnboundedReceiver<Feed>,
  _scratch: Scratch,
}

/// One unit of the stand-in's tree: its name, parent, company, children, heads, home members and post holders.
struct Shape {
  name: &'static str,
  parent: Option<&'static str>,
  company: &'static str,
  children: Vec<&'static str>,
  heads: Vec<i64>,
  members: Vec<i64>,
  concurrent: Value,
}

fn shape(id: &str) -> Option<Shape> {
  let (name, parent, company, children, heads, members, concurrent) = match id {
    "1" => ("Company", None, "1", vec!["10"], vec![], vec![], json!([])),
    "10" => ("Development", Some("1"), "1", vec!["11"], vec![2], vec![2, 4], json!([])),
    "11" => (
      "Platform",
      Some("10"),
      "1",
      vec![],
      vec![],
      vec![3],
      json!([{ "user": "5", "head": false }]),
    ),
    "2" => ("Other", None, "2", vec!["20"], vec![], vec![], json!([])),
    "20" => ("Elsewhere", Some("2"), "2", vec![], vec![9], vec![9], json!([])),
    _ => return None,
  };
  Some(Shape {
    name,
    parent,
    company,
    children,
    heads,
    members,
    concurrent,
  })
}

fn unit(id: &str) -> Option<Value> {
  let Shape {
    name,
    parent,
    company,
    children,
    heads,
    members,
    concurrent,
  } = shape(id)?;
  let mut path = Vec::new();
  let mut step = Some(id);
  while let Some(at) = step {
    path.insert(0, json!({ "id": at.parse::<i64>().unwrap() }));
    step = shape(at).and_then(|shape| shape.parent);
  }
  Some(json!({
    "id": id.parse::<i64>().unwrap(),
    "name": name,
    "parent": parent.map(|parent| parent.parse::<i64>().unwrap()),
    "company": { "id": company.parse::<i64>().unwrap() },
    "path": path,
    "children": children.iter().map(|child| json!({ "id": child.parse::<i64>().unwrap(), "name": child })).collect::<Vec<_>>(),
    "heads": heads.iter().map(i64::to_string).collect::<Vec<_>>(),
    "members": members.iter().map(i64::to_string).collect::<Vec<_>>(),
    "left": [],
    "concurrent": concurrent,
  }))
}

/// A switched-on seat of `role` that `owner` holds, as agency answers one.
pub fn seat(name: &str, role: &str, owner: i64) -> Value {
  json!({
    "name": name, "role": role, "ownerAccount": owner, "model": "model-a", "label": "Coder", "place": "todo",
    "rest": false, "enabled": true, "declared": false, "placeUse": true,
  })
}

fn home_unit(account: &str) -> Option<&'static str> {
  match account {
    "2" | "4" => Some("10"),
    "3" => Some("11"),
    "5" => Some("10"),
    "9" => Some("20"),
    _ => None,
  }
}

fn posts(account: &str) -> Value {
  match account {
    "5" => json!([{ "unit": { "id": 11 } }]),
    _ => json!([]),
  }
}

fn blank(value: &Value) -> bool {
  value.as_str().is_none_or(|text| text.trim().is_empty())
}

fn query(call: &Call, key: &str) -> Option<String> {
  let url = reqwest::Url::parse(&format!("http://x{}", call.path)).ok()?;
  url.query_pairs().find(|(name, _)| name == key).map(|(_, value)| value.into_owned())
}

/// A supervisor as agency answers it: `u<account>` filed under that account, `team10` under unit 10.
fn supervisor(name: &str) -> Value {
  match name.strip_prefix('u') {
    Some(owner) => {
      json!({ "name": name, "label": format!("Helper {owner}"), "ownerAccount": owner.parse::<i64>().ok(), "ownerUnit": null, "icon": "i-material-symbols-face-outline", "boundRoom": null })
    }
    None => {
      json!({ "name": name, "label": "Team helper", "ownerAccount": null, "ownerUnit": 10, "icon": null, "boundRoom": null })
    }
  }
}

/// A call of one of `methods` on all an owner keeps under `base`, taken.
fn owner_call(call: &Call, base: &str, methods: &[&str]) -> Option<(StatusCode, Value)> {
  let parts: Vec<&str> = call.path.split('/').collect();
  let owner = matches!(parts.as_slice(), ["", first, _] if *first == base);
  (owner && methods.contains(&call.method.as_str())).then(|| (StatusCode::OK, json!({})))
}

fn ok(body: Value) -> Option<(StatusCode, Value)> {
  Some((StatusCode::OK, body))
}

/// bmo-job's goal routes as far as this unit reads them: goals kept as written and items relabelled, nothing judged.
fn goal_routes(job: &Standin, goals: Arc<Mutex<Vec<Value>>>, items: Arc<Mutex<Vec<Value>>>) {
  job.on(move |call| {
    let path = call.path.split('?').next().unwrap_or_default().to_owned();
    let parts: Vec<&str> = path.split('/').collect();
    let mut goals = goals.lock().unwrap();
    let listed = |goal: &Value| {
      let mut goal = goal.clone();
      if query(call, "items").is_some() {
        let under: Vec<Value> = items
          .lock()
          .unwrap()
          .iter()
          .filter(|item| item["labels"]["goal"] == goal["id"])
          .cloned()
          .collect();
        goal["items"] = json!(under);
      }
      goal
    };
    match (call.method.as_str(), parts.as_slice()) {
      ("GET", ["", "goals"]) => {
        let (scope, account) = (query(call, "scope"), query(call, "account"));
        let found: Vec<Value> = goals
          .iter()
          .filter(|goal| match &account {
            Some(account) => goal["account"].as_i64() == account.parse().ok(),
            None => goal["scope"] == scope.clone().unwrap_or_default(),
          })
          .map(listed)
          .collect();
        ok(json!({ "items": found, "more": false }))
      }
      ("POST", ["", "goals"]) => {
        let mut goal = call.body.clone();
        let count = goals.len() + 1;
        goal["id"] = json!(format!("g{count}"));
        goal["state"] = json!("planned");
        goal["position"] = json!(count as f64);
        goal["setAt"] = json!(count);
        goal["changedAt"] = json!(count);
        goal["progress"] = json!({ "done": 0, "total": 0 });
        goals.push(goal.clone());
        Some((StatusCode::CREATED, goal))
      }
      ("PUT", ["", "goals", id]) => {
        let mut goal = call.body.clone();
        goal["id"] = json!(id);
        goal["progress"] = json!({ "done": 0, "total": 0 });
        goals.retain(|held| held["id"] != *id);
        goals.push(goal.clone());
        ok(goal)
      }
      (method, ["", "goals", id]) => {
        let Some(at) = goals.iter().position(|goal| goal["id"] == *id) else {
          return Some((StatusCode::NOT_FOUND, json!({"code": "not-found"})));
        };
        match method {
          "GET" => ok(listed(&goals[at])),
          "PATCH" => {
            for (key, value) in call.body.as_object().unwrap() {
              goals[at][key] = value.clone();
            }
            ok(goals[at].clone())
          }
          "DELETE" => {
            goals.remove(at);
            Some((StatusCode::NO_CONTENT, Value::Null))
          }
          _ => None,
        }
      }
      ("POST", ["", "goal-moves"]) => {
        let ids = call.body["ids"].as_array().cloned().unwrap_or_default();
        let named = |id: &Value| id.as_str().map(str::to_owned).unwrap_or_else(|| id.to_string());
        let mut changed = Vec::new();
        for item in items.lock().unwrap().iter_mut() {
          if !ids.iter().any(|id| named(id) == named(&item["id"])) {
            continue;
          }
          match call.body["goal"].as_str() {
            Some(goal) => item["labels"]["goal"] = json!(goal),
            None => {
              item["labels"].as_object_mut().unwrap().remove("goal");
            }
          }
          changed.push(item.clone());
        }
        ok(json!({ "changed": changed, "refused": [] }))
      }
      ("GET", ["", "unsorted-items"]) => ok(json!({ "items": [], "more": false })),
      _ => None,
    }
  });
}

impl World {
  pub async fn start(name: &str) -> Self {
    Self::standing(Scratch::make(name), &[]).await
  }

  /// As `start`, but with the units named in `absent`, of `pipeline`, not installed.
  pub async fn start_without(name: &str, absent: &[&str]) -> Self {
    Self::standing(Scratch::make(name), absent).await
  }

  /// As `start`, but over a data root the test has already laid something in.
  pub async fn start_over(scratch: Scratch) -> Self {
    Self::standing(scratch, &[]).await
  }

  async fn standing(scratch: Scratch, absent: &[&str]) -> Self {
    let web = Standin::start().await;
    web.on(|call| {
      let path = call.path.split('?').next().unwrap_or_default();
      let parts: Vec<&str> = path.split('/').collect();
      match parts.as_slice() {
        ["", "owners", _] => ok(json!({})),
        ["", "units", id] => Some(unit(id).map_or((StatusCode::NOT_FOUND, json!({"code": "not-found"})), |unit| (StatusCode::OK, unit))),
        ["", "users", account, "unit"] => {
          let home = home_unit(account)?;
          let unit = unit(home)?;
          ok(json!({ "user": account, "unit": { "id": unit["id"] }, "company": unit["company"], "path": unit["path"] }))
        }
        ["", "users", account, "person"] => ok(json!({ "user": account, "posts": posts(account) })),
        ["", "users", "search"] => {
          // The people of the asker's company alone, as bmo-web's search judges them.
          let people = match home_unit(&call.owner).and_then(unit).map(|unit| unit["company"]["id"].clone()) {
            Some(company) if company == json!(1) => vec![("2", "Ada Head"), ("3", "Bo Builder"), ("4", "Cy Member")],
            Some(_) => vec![("9", "Di Elsewhere")],
            None => vec![],
          };
          let q = query(call, "q").unwrap_or_default().to_lowercase();
          let found: Vec<Value> = people
            .into_iter()
            .filter(|(_, name)| name.to_lowercase().contains(&q))
            .map(|(user, name)| json!({ "user": user, "name": name, "organization": "Development", "jobTitle": "Engineer", "rank": "", "duty": "" }))
            .collect();
          ok(json!({ "people": found }))
        }
        _ => None,
      }
    });

    let agents: Arc<Mutex<Vec<Value>>> = Arc::default();
    let jobs: Arc<Mutex<Vec<Value>>> = Arc::default();
    let agency = Standin::start().await;
    {
      let agents = Arc::clone(&agents);
      let jobs = Arc::clone(&jobs);
      agency.on(move |call| {
        let path = call.path.split('?').next().unwrap_or_default().to_owned();
        let parts: Vec<&str> = path.split('/').collect();
        match (call.method.as_str(), parts.as_slice()) {
          ("PUT", ["", "hooks", "room-queue"]) => ok(json!({ "point": "room-queue" })),
          ("GET", ["", "supervisors"]) => match query(call, "ownerAccount") {
            Some(owner) => {
              ok(json!({ "items": [{ "name": format!("u{owner}"), "ownerAccount": owner.parse::<i64>().ok() }] }))
            }
            // The service's own call with no owner named reaches every supervisor.
            None if call.owner.is_empty() => {
              let mut every: Vec<Value> = ["2", "3", "4", "9"].iter().map(|owner| supervisor(&format!("u{owner}"))).collect();
              every.push(supervisor("team10"));
              ok(json!({ "items": every }))
            }
            None => None,
          },
          ("GET", ["", "supervisors", name]) if *name == "team10" || name.starts_with('u') => ok(supervisor(name)),
          ("GET", ["", "supervisors", _]) => Some((StatusCode::NOT_FOUND, json!({"code": "not-found"}))),
          ("GET" | "DELETE", ["", "own-room-settings", ..]) => ok(json!({ "supervisors": [] })),
          ("GET", ["", "role-agents"]) => {
            // An account reads its own agents; the service's own call reads every one.
            let held = agents.lock().unwrap().clone();
            let reached: Vec<Value> = held
              .into_iter()
              .filter(|agent| call.owner.is_empty() || agent["ownerAccount"].as_i64() == call.owner.parse::<i64>().ok())
              .collect();
            ok(json!({ "items": reached }))
          }
          ("GET", ["", "jobs"]) => {
            let running = query(call, "running").is_some_and(|running| running == "true");
            let listed: Vec<Value> = jobs
              .lock()
              .unwrap()
              .iter()
              .filter(|job| !running || ["starting", "running", "reviewing"].iter().any(|state| job["state"] == *state))
              .cloned()
              .collect();
            ok(json!({ "items": listed, "more": false }))
          }
          ("PATCH", ["", "jobs", id]) => {
            let mut held = jobs.lock().unwrap();
            let job = held.iter_mut().find(|job| job["id"].as_i64() == id.parse().ok())?;
            job["state"] = call.body["state"].clone();
            ok(job.clone())
          }
          ("GET", ["", "roles"]) => ok(json!({ "roles": [
            { "name": "coder", "label": "Coder", "description": "Writes code" },
            { "name": "writer", "label": "Writer", "description": "Writes documents" },
          ] })),
          ("GET", ["", "models"]) => ok(json!({ "items": [{ "name": "local-flash", "label": "Local Flash", "provider": "registered" }], "more": false })),
          ("GET", ["", "repositories"]) => ok(json!({ "items": [{ "name": "app", "label": "App" }, { "name": "site", "label": "site" }], "more": false })),
          ("POST", ["", "role-agents"]) => {
            let owner: i64 = call.owner.parse().ok()?;
            let name = format!("{}-{owner}-new", call.body["role"].as_str()?);
            let made = json!({
              "name": name,
              "role": call.body["role"],
              "ownerAccount": owner,
              "model": call.body["model"],
              "place": call.body["place"],
              "rest": call.body["rest"],
              "enabled": true,
            });
            agents.lock().unwrap().push(made.clone());
            Some((StatusCode::CREATED, made))
          }
          ("POST", ["", "role-agents", source, "copies"]) => {
            let mut held = agents.lock().unwrap();
            let place = call.body["place"].as_str()?;

            // Agency refuses to copy a seat whose place use is off, before it looks for a copy already standing.
            if held.iter().any(|agent| agent["name"] == *source && agent["placeUse"] == json!(false)) {
              return Some(
                (StatusCode::CONFLICT, json!({ "code": "place-use-off", "error": "The seat's place use is off." })),
              );
            }

            if let Some(copy) = held.iter().find(|agent| agent["copiedFrom"] == *source && agent["place"] == place) {
              return ok(copy.clone());
            }

            let mut copy = held.iter().find(|agent| agent["name"] == *source)?.clone();

            if copy["ownerAccount"].as_i64() != call.owner.parse::<i64>().ok() {
              return Some((StatusCode::FORBIDDEN, json!({"code": "forbidden"})));
            }

            copy["name"] = json!(format!("{source}-{place}"));
            copy["place"] = json!(place);
            copy["copiedFrom"] = json!(source);
            held.push(copy.clone());
            Some((StatusCode::CREATED, copy))
          }
          ("PATCH", ["", "role-agents", name]) => {
            // The seat's own fields change; its rest is what the project reads back beside its name.
            let mut held = agents.lock().unwrap();

            // Agency refuses to switch a copy on while its source's place use is off (its `place_use_refused`).
            if call.body["enabled"] == json!(true) {
              let refused = held.iter().find(|agent| agent["name"] == *name).is_some_and(|copy| {
                copy["copiedFrom"].as_str().is_some_and(|source| {
                  held.iter().any(|agent| agent["name"] == source && agent["placeUse"] == json!(false))
                })
              });
              if refused {
                return Some(
                  (StatusCode::CONFLICT, json!({ "code": "place-use-off", "error": "The seat's place use is off." })),
                );
              }
            }

            let source_enabled = held
              .iter()
              .find(|agent| agent["name"] == *name)
              .and_then(|copy| copy["copiedFrom"].as_str())
              .and_then(|source| held.iter().find(|agent| agent["name"] == source))
              .map(|source| (source["enabled"].clone(), source["placeUse"] != json!(false)));

            // A copy handed back to its source's values follows it again; a setting set on a copy is its own.
            if let Some(follow) = call.body["follow"].as_array() {
              let follow: Vec<&str> = follow.iter().filter_map(Value::as_str).collect();
              let Some((enabled, place_use)) = source_enabled else {
                return Some((StatusCode::CONFLICT, json!({ "code": "source-removed", "error": "The source is gone." })));
              };
              if follow.contains(&"enabled") && !place_use {
                return Some(
                  (StatusCode::CONFLICT, json!({ "code": "place-use-off", "error": "The seat's place use is off." })),
                );
              }
              if let Some(one) = held.iter_mut().find(|agent| agent["name"] == *name) {
                if follow.contains(&"enabled") {
                  one["enabled"] = enabled;
                }
                let kept: Vec<Value> = one["overrides"]
                  .as_array()
                  .into_iter()
                  .flatten()
                  .filter(|setting| !setting.as_str().is_some_and(|setting| follow.contains(&setting)))
                  .cloned()
                  .collect();
                one["overrides"] = json!(kept);
              }
            }

            if let Some(one) = held.iter_mut().find(|agent| agent["name"] == *name) {
              for key in ["rest", "enabled"] {
                if let Some(value) = call.body.get(key) {
                  let changed = one[key] != *value;
                  one[key] = value.clone();
                  // Agency marks a setting as the copy's own only where the value changes.
                  if changed && key == "enabled" && one["copiedFrom"].is_string() {
                    let mut set: Vec<Value> = one["overrides"].as_array().cloned().unwrap_or_default();
                    if !set.contains(&json!("enabled")) {
                      set.push(json!("enabled"));
                    }
                    one["overrides"] = json!(set);
                  }
                }
              }
            }

            // `own` marks the named settings as the copy's own at the value they hold now, whatever its source says.
            if let Some(own) = call.body["own"].as_array()
              && let Some(one) = held.iter_mut().find(|agent| agent["name"] == *name)
            {
              let mut set: Vec<Value> = one["overrides"].as_array().cloned().unwrap_or_default();
              for setting in own {
                if !set.contains(setting) {
                  set.push(setting.clone());
                }
              }
              one["overrides"] = json!(set);
            }

            ok(json!({}))
          }
          ("DELETE", ["", "role-agents", name]) => {
            agents.lock().unwrap().retain(|agent| agent["name"] != *name);
            Some((StatusCode::NO_CONTENT, Value::Null))
          }
          ("GET", ["", "repositories", "app"]) | ("GET", ["", "repositories", "site"]) => ok(json!({ "name": parts[2] })),
          ("GET", ["", "repositories", _]) => Some((StatusCode::NOT_FOUND, json!({"code": "unknown-repository"}))),
          _ => None,
        }
      });
    }

    let named: Arc<Mutex<Vec<String>>> = Arc::default();
    let talked: Arc<Mutex<HashMap<String, i64>>> = Arc::default();
    let made = Arc::new(Mutex::new(0_i64));
    let receiver = Standin::start().await;
    let streams;
    {
      let talked = Arc::clone(&talked);
      receiver.on(move |call| {
        let mut named = named.lock().unwrap();
        let path = call.path.split('?').next().unwrap_or_default();
        match (call.method.as_str(), path) {
          ("GET", _) if path.ends_with("/program-room") => {
            return ok(json!({ "programRoom": null, "shared": false }));
          }
          ("POST", "/rooms") => {
            *named = call.body["supervisors"]
              .as_array()
              .into_iter()
              .flatten()
              .filter_map(|name| name.as_str().map(str::to_owned))
              .collect();
            // The first room made is 77, and each after it the next number.
            let mut count = made.lock().unwrap();
            let id = 77 + *count;
            *count += 1;
            return Some((StatusCode::CREATED, json!({ "id": id, "title": call.body["title"] })));
          }
          ("GET", _) if path.strip_prefix("/rooms/").is_some_and(|id| id.parse::<i64>().is_ok()) => {
            let id = path.trim_start_matches("/rooms/");
            return ok(json!({ "id": id.parse::<i64>().unwrap(), "supervisors": *named }));
          }
          ("GET", "/last-messages") => {
            let talked = talked.lock().unwrap();
            let worded = query(call, "account").is_some();
            let items: Vec<Value> = query(call, "rooms")
              .unwrap_or_default()
              .split(',')
              .filter_map(|room| {
                let message =
                  worded.then(|| json!({ "words": format!("said in {room}"), "carried": null }));
                let at = *talked.get(room)?;
                Some(json!({ "room": room.parse::<i64>().unwrap(), "at": at, "message": message }))
              })
              .collect();
            return ok(json!({ "items": items, "more": false }));
          }
          ("POST", "/rooms/77/supervisors") => {
            let name = call.body["supervisor"].as_str()?.to_owned();
            if !named.contains(&name) {
              named.push(name);
            }
          }
          ("DELETE", _) if path.starts_with("/rooms/77/supervisors/") => {
            let name = path.trim_start_matches("/rooms/77/supervisors/");
            named.retain(|standing| standing != name);
          }
          _ => {}
        }
        ok(json!({ "supervisors": *named }))
      });
      streams = receiver.streaming("/events");
    }

    let items: Arc<Mutex<Vec<Value>>> = Arc::default();
    let questions: Arc<Mutex<Vec<Value>>> = Arc::default();
    let goals: Arc<Mutex<Vec<Value>>> = Arc::default();
    let job = Standin::start().await;
    {
      let items = Arc::clone(&items);
      let questions = Arc::clone(&questions);
      job.on(move |call| {
        let path = call.path.split('?').next().unwrap_or_default().to_owned();
        let parts: Vec<&str> = path.split('/').collect();
        let mut held = items.lock().unwrap();
        match (call.method.as_str(), parts.as_slice()) {
          ("POST", ["", "items"]) => {
            if call.body.get("brief").is_some() || blank(&call.body["goal"]) {
              return Some((
                StatusCode::BAD_REQUEST,
                json!({"error": "an item takes a goal and no brief"}),
              ));
            }
            let mut item = call.body.clone();
            item["id"] = json!(format!("{}", 500 + held.len() + 1));
            item["state"] = json!("draft");
            held.push(item.clone());
            Some((StatusCode::CREATED, item))
          }
          ("GET", ["", "questions"]) => {
            let addressee = query(call, "addressee");
            let states = query(call, "state").unwrap_or_default();
            let listed: Vec<Value> = questions
              .lock()
              .unwrap()
              .iter()
              .filter(|one| addressee.as_deref().is_none_or(|addressee| one["addressee"] == addressee))
              .filter(|one| states.is_empty() || states.split(',').any(|state| one["state"] == state))
              .cloned()
              .collect();
            ok(json!({ "items": listed, "more": false }))
          }
          ("GET", ["", "items"]) => {
            let queue = query(call, "queueName");
            let label = query(call, "label");
            let ids = query(call, "ids");
            let listed: Vec<Value> = held
              .iter()
              .filter(|item| queue.as_deref().is_none_or(|queue| item["queueName"] == queue))
              .filter(|item| {
                // bmo-job's numbers are read back as the text a query names them by.
                let held = item["id"].as_str().map(str::to_owned).unwrap_or_else(|| item["id"].to_string());
                ids.as_deref().is_none_or(|ids| ids.split(',').any(|id| held == id))
              })
              .filter(|item| {
                label.as_deref().is_none_or(|label| match label.split_once('=') {
                  Some((key, value)) => item["labels"][key].as_str() == Some(value),
                  None => item["labels"].get(label).is_some(),
                })
              })
              .cloned()
              .collect();
            ok(json!({ "items": listed, "more": false }))
          }
          ("GET", ["", "items", id]) => match held.iter().find(|item| item["id"] == *id) {
            Some(item) => ok(item.clone()),
            None => Some((StatusCode::NOT_FOUND, json!({"code": "not-found"}))),
          },
          ("PATCH", ["", "items", id]) => {
            let item = held.iter_mut().find(|item| item["id"] == *id)?;
            if ["brief", "goal", "background", "conversation"]
              .iter()
              .any(|key| call.body.get(key).is_some())
            {
              return Some((StatusCode::BAD_REQUEST, json!({"error": "only a rewrite changes the words"})));
            }
            if call.body.get("approval").is_some() {
              item["state"] = json!("open");
            }
            for (key, value) in call.body.as_object().unwrap() {
              if key != "approval" {
                item[key] = value.clone();
              }
            }
            ok(item.clone())
          }
          ("PATCH", ["", "items"]) => {
            let ids = call.body["ids"].as_array().cloned().unwrap_or_default();
            // bmo-job names its items by number; an item standing here under its number as text is the same one.
            let named = |id: &Value| id.as_str().map(str::to_owned).unwrap_or_else(|| id.to_string());
            let (mut changed, mut refused) = (Vec::new(), Vec::new());
            for item in held.iter_mut().filter(|item| ids.iter().any(|id| named(id) == named(&item["id"])))
            {
              // A leased item stands here for one bmo-job refuses to relabel.
              if item["state"] == "leased" {
                refused
                  .push(json!({ "itemId": item["id"], "code": "item-frozen", "error": "a job holds it" }));
                continue;
              }
              for (key, value) in call.body["labels"].as_object().unwrap() {
                if value.is_null() {
                  item["labels"].as_object_mut().unwrap().remove(key);
                } else {
                  item["labels"][key] = value.clone();
                }
              }
              changed.push(item.clone());
            }
            ok(json!({ "changed": changed, "refused": refused }))
          }
          ("POST", ["", "items", id, "rewrites"]) => {
            let item = held.iter_mut().find(|item| item["id"] == *id)?;
            let given: Vec<&str> =
              ["goal", "background"].into_iter().filter(|key| call.body.get(key).is_some()).collect();
            if blank(&call.body["actorName"])
              || given.is_empty()
              || given.iter().any(|key| blank(&call.body[key]))
            {
              return Some((
                StatusCode::BAD_REQUEST,
                json!({"error": "a rewrite names its actor and words"}),
              ));
            }
            if ["done", "dropped", "merged"].iter().any(|state| item["state"] == *state) {
              return Some((StatusCode::CONFLICT, json!({"error": "the item has ended"})));
            }
            for key in given {
              item[key] = call.body[key].clone();
            }
            ok(item.clone())
          }
          ("POST", ["", "items", _, "notes"]) => Some((StatusCode::CREATED, json!({}))),
          ("PATCH", ["", "queues", _]) => ok(json!({})),
          ("PUT", ["", "scopes", _, "room"]) => Some((StatusCode::NO_CONTENT, Value::Null)),
          _ => None,
        }
      });
    }
    goal_routes(&job, Arc::clone(&goals), Arc::clone(&items));

    let brain = Standin::start().await;
    brain.on(|call| {
      let path = call.path.split('?').next().unwrap_or_default();
      match call.method.as_str() {
        "POST" if path == "/declarations" => ok(json!({ "heldBy": call.body["heldBy"] })),
        "DELETE" if path.starts_with("/holders/") => {
          ok(json!({ "closed": { "brains": 1, "memories": 1 } }))
        }
        _ => None,
      }
    });

    let note = Standin::start().await;
    note.on(|call| {
      let path = call.path.split('?').next().unwrap_or_default();
      match (call.method.as_str(), path) {
        ("GET", "/links/find") => {
          ok(json!({ "items": [{ "ref": "n1", "title": "Spec", "summary": "What it is for" }] }))
        }
        ("POST", "/links/resolve") => {
          let reader = call.owner.clone();
          let items: Vec<Value> = call.body["refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reference| match (reference.as_str(), reader.as_str()) {
              (Some("n1"), "4") => {
                json!({ "ref": "n1", "state": "ok", "title": "Spec", "path": "/note/n1", "changedAt": 1 })
              }
              (Some(other), _) => json!({ "ref": other, "state": "refused" }),
              _ => json!({}),
            })
            .collect();
          ok(json!({ "items": items }))
        }
        ("GET", "/links/read") if call.owner == "4" => {
          ok(json!({ "text": "The spec says ship.", "truncated": false }))
        }
        ("GET", "/links/read") => Some((StatusCode::FORBIDDEN, json!({ "code": "forbidden" }))),
        _ => None,
      }
    });
    web.answer(
      "GET",
      "/attachments",
      200,
      json!({ "attachments": [
        attachment("note", &note.address, &["note", "memo"]),
        attachment("drive", "http://127.0.0.1:9", &["file"]),
      ] }),
    );
    // Answers what a test sets on it, and what a project's own life sends it, which it takes.
    let pipeline = Standin::start().await;
    pipeline.on(|call| owner_call(call, "owned-pipelines", &["DELETE"]));
    let owning: String = [("pipeline", &pipeline)]
      .into_iter()
      .filter(|(unit, _)| !absent.contains(unit))
      .map(|(unit, standin)| {
        format!("[{unit}]\naddress = \"{}\"\ntoken_file = \"web.token\"\n", standin.address)
      })
      .collect();

    let bundle = crate::support::bundle_folder(&scratch);
    fs::create_dir_all(scratch.join("env")).unwrap();
    for file in ["web.token", "receiver.token", "agency.token", "job-project.token", "brain.token"] {
      fs::write(scratch.join("env").join(file), format!("{file}-value\n")).unwrap();
    }
    crate::support::keep_key(&scratch.path, "project", KEY);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let listen = listener.local_addr().unwrap();
    let folder = scratch.join("conf");
    fs::create_dir_all(&folder).unwrap();
    let toml = format!(
      "[server]\nlisten = \"{listen}\"\ntoken = \"{TOKEN}\"\ndata_root = \"{root}\"\n\
       [console]\ntoken = \"{CONSOLE}\"\nfolder = \"{bundle}\"\n\
       [store]\npath = \"{root}/project.db\"\n\
       [web]\naddress = \"{web}\"\n[agency]\naddress = \"{agency}\"\n\
       [receiver]\naddress = \"{receiver}\"\n[job]\naddress = \"{job}\"\n[brain]\naddress = \"{brain}\"\n\
       {owning}\
       [beat]\nseconds = 3600\nmembers_seconds = 3600\nsorting_seconds = 3600\n",
      root = scratch.path.display(),
      bundle = bundle.display(),
      web = web.address,
      agency = agency.address,
      receiver = receiver.address,
      job = job.address,
      brain = brain.address,
    );
    fs::write(folder.join("settings.local.toml"), toml).unwrap();
    let settings = bmo_project::settings::Settings::read(&folder, Some(HashMap::new())).unwrap();
    let ran = Ran::start(settings, listener).await;
    Self {
      ran,
      web,
      agency,
      receiver,
      job,
      brain,
      pipeline,
      note,
      items,
      agents,
      jobs,
      goals,
      questions,
      talked,
      streams,
      _scratch: scratch,
    }
  }

  /// The next event stream opened on the receiver.
  pub async fn stream(&mut self) -> Feed {
    tokio::time::timeout(Duration::from_secs(10), self.streams.recv())
      .await
      .expect("a stream is opened")
      .expect("the receiver stands")
  }

  /// A second state over the service's own settings and store, whose events a test reads itself.
  pub fn app(&self) -> Arc<App> {
    let settings =
      bmo_project::settings::Settings::read(&self._scratch.join("conf"), Some(HashMap::new())).unwrap();
    let store = bmo_project::store::Store::open(&self._scratch.join("project.db")).unwrap();
    App::new(settings, store).expect("the state is made")
  }

  /// The record of `project` as bmo-web was last told it, none before the first.
  pub fn record(&self, project: &str) -> Option<Value> {
    self
      .web
      .calls_to("PUT", &format!("/owners/project:{project}"))
      .pop()
      .map(|call| call.body)
  }

  /// A call the console makes for `account`.
  pub fn as_person(&self, method: &str, path: &str, account: &str) -> reqwest::RequestBuilder {
    self
      .ran
      .call(method, path, CONSOLE)
      .header("Owner-Key", account)
      .header("Owner-Role", "member")
  }

  /// A call an agent makes through the tool, as `holder`.
  pub fn as_agent(&self, method: &str, path: &str, holder: &str) -> reqwest::RequestBuilder {
    self.ran.call(method, path, TOKEN).header("Holder-Name", holder)
  }

  /// Makes a project as `account`, its body `body`, answering its id.
  pub async fn project(&self, account: &str, body: Value) -> String {
    let (status, made) = answered(self.as_person("POST", "/projects", account).json(&body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    made["id"].as_str().unwrap().to_owned()
  }

  /// A call `account` makes on the console, with `body` where it is not null.
  pub async fn call(&self, method: &str, path: &str, account: &str, body: Value) -> (StatusCode, Value) {
    let request = self.as_person(method, path, account);
    let request = if body.is_null() { request } else { request.json(&body) };
    answered(request).await
  }

  /// Gives `account` the `permission` on `project`, as `by`.
  pub async fn member(&self, project: &str, by: &str, account: &str, permission: &str) {
    let path = format!("/projects/{project}/members/{account}");
    let (status, body) = self.call("PUT", &path, by, json!({ "permission": permission })).await;
    assert!(status.is_success(), "{status} {body}");
  }

  /// One beat, as the service's own timer asks for it.
  pub async fn beat(&self) {
    let (status, body) = answered(self.ran.call("POST", "/beats", TOKEN)).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
  }

  /// Makes a tag of `project` as `account`, answering its id.
  pub async fn tag(&self, account: &str, project: &str, name: &str) -> String {
    let request = self.as_person("POST", &format!("/projects/{project}/tags"), account);
    let (status, made) = answered(request.json(&json!({ "name": name, "color": "sky" }))).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    made["id"].as_str().unwrap().to_owned()
  }

  /// The file the service keeps its store in.
  pub fn store_path(&self) -> std::path::PathBuf {
    self._scratch.join("project.db")
  }

  /// The agents the project's own store holds a worker row for.
  pub fn worker_rows(&self, project: &str) -> Vec<String> {
    let store =
      bmo_project::store::Store::open(&self._scratch.join("project.db")).expect("the store opens");
    store
      .workers_of(project)
      .expect("the workers read")
      .into_iter()
      .map(|worker| worker.agent)
      .collect()
  }

  /// The room the project's own row names, written beside the service.
  pub fn name_room(&self, project: &str, room: i64) {
    let store =
      bmo_project::store::Store::open(&self._scratch.join("project.db")).expect("the store opens");
    store
      .with(|db| db.execute("UPDATE projects SET room = ?2 WHERE id = ?1", (project, room.to_string())))
      .expect("the room is written");
  }

  /// Takes a waiting step of `project` off, as if nothing had left it.
  pub fn drop_step(&self, project: &str, step: &str) {
    let store =
      bmo_project::store::Store::open(&self._scratch.join("project.db")).expect("the store opens");
    store.done(project, step, "").expect("the step is taken off");
  }

  /// The steps of `project` still waiting, read from the service's store beside it: a step that holds is gone, one
  /// that failed stays.
  pub fn pending_steps(&self, project: &str) -> Vec<String> {
    let store =
      bmo_project::store::Store::open(&self._scratch.join("project.db")).expect("the store opens");
    store.pending_steps(project).expect("the steps read")
  }
}
