//! The project tool (`docs/api.md`, 「Tools」): what the tool host hands a call and what it answers (bmo-pocket's
//! `docs/mcp-host.md`, 「A call」), and each entry as one call of a project route, made under the tool host's key
//! (the data root's `env/identity/agency.token`), else with the service token the deployment writes into
//! `env/project.env`, and the session's holder, which the service answers as the account agency files the holder
//! under.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use bmo_app_tool::route::Answer;
use bmo_app_tool::route::{self, filled_segments, query_value};
pub use bmo_app_tool::{DATA_ROOT_VARIABLE, PROTOCOL};
use serde::Deserialize;
use serde_json::{Map, Value};

/// The env file under the data root the service's address and token are read from.
pub const ENV_FILE: &str = "env/project.env";
/// The tool host's key under the data root, one for every agency process.
pub const IDENTITY_FILE: &str = "env/identity/agency.token";

/// Another route an entry calls where its argument is given (and not false); the first such way of an entry wins.
pub struct Way {
  pub argument: &'static str,
  pub method: &'static str,
  pub path: &'static str,
}

/// One entry: its name, the method and path it calls (the path's `{names}` filled from the arguments), and the
/// other routes it calls where an argument says so.
pub struct Entry {
  pub name: &'static str,
  pub method: &'static str,
  pub path: &'static str,
  pub ways: &'static [Way],
  /// Whether `project` may be left out, which takes it out of the path: the person's own list in the global queue.
  pub own: bool,
}

/// Where a project's routes start, which a call of the person's own list leaves out.
const PROJECT: &str = "/projects/{project}";
/// What a change of the person's own items carries: their goal and nothing else.
const OWN_MOVE: [&str; 3] = ["item", "goal", "asked"];

/// The entries this executable answers, as its manifest declares them.
pub const ENTRIES: [Entry; 11] = [
  Entry {
    name: "project_list",
    method: "GET",
    path: "/projects",
    ways: &[],
    own: false,
  },
  Entry {
    name: "project_open",
    method: "GET",
    path: "/projects/{project}/open",
    ways: &[],
    own: false,
  },
  Entry {
    name: "project_read",
    method: "GET",
    path: "/projects/{project}/items/{item}/text",
    ways: &[],
    own: false,
  },
  Entry {
    name: "project_link",
    method: "POST",
    path: "/projects/{project}/items",
    ways: &[
      Way {
        argument: "unlink",
        method: "DELETE",
        path: "/projects/{project}/items/{item}",
      },
      Way {
        argument: "item",
        method: "PATCH",
        path: "/projects/{project}/items/{item}",
      },
    ],
    own: false,
  },
  Entry {
    name: "project_todo",
    method: "POST",
    path: "/projects/{project}/todos",
    ways: &[
      Way {
        argument: "unsorted",
        method: "GET",
        path: "/projects/{project}/unsorted",
      },
      Way {
        argument: "items",
        method: "PATCH",
        path: "/projects/{project}/todos",
      },
      Way {
        argument: "item",
        method: "PATCH",
        path: "/projects/{project}/todos/{item}",
      },
    ],
    own: true,
  },
  Entry {
    name: "project_repository",
    method: "GET",
    path: "/projects/{project}/repositories",
    ways: &[Way {
      argument: "repository",
      method: "PUT",
      path: "/projects/{project}/repositories/{repository}",
    }],
    own: false,
  },
  Entry {
    name: "project_goal",
    method: "GET",
    path: "/projects/{project}/goals",
    ways: &[
      Way {
        argument: "delete",
        method: "DELETE",
        path: "/projects/{project}/goals/{goal}",
      },
      Way {
        argument: "goal",
        method: "PATCH",
        path: "/projects/{project}/goals/{goal}",
      },
      Way {
        argument: "title",
        method: "POST",
        path: "/projects/{project}/goals",
      },
    ],
    own: true,
  },
  Entry {
    name: "project_tag",
    method: "GET",
    path: "/projects/{project}/tags",
    ways: &[],
    own: true,
  },
  Entry {
    name: "project_context",
    method: "GET",
    path: "/projects/{project}/context",
    ways: &[Way {
      argument: "text",
      method: "PUT",
      path: "/projects/{project}/context",
    }],
    own: false,
  },
  Entry {
    name: "project_pipeline",
    method: "GET",
    path: "/projects/{project}/pipelines",
    ways: &[],
    own: false,
  },
  Entry {
    name: "project_room",
    method: "GET",
    path: "/projects/{project}/linked-rooms",
    ways: &[
      Way {
        argument: "unlink",
        method: "DELETE",
        path: "/projects/{project}/linked-rooms/{room}",
      },
      Way {
        argument: "room",
        method: "PUT",
        path: "/projects/{project}/linked-rooms/{room}",
      },
    ],
    own: false,
  },
];

/// Where the session's program stands, as much of the record's labels as the tool reads.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Labels {
  /// A resident program's place, whose `run.json` names the send going now.
  #[serde(default)]
  pub place: Option<PathBuf>,
}

/// One session's record, as much of it as the tool reads.
pub type Session = route::Session<Labels>;

/// One call handed by the host.
pub type Handed = route::Handed<Labels>;

/// The project service as the tool reaches it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
  pub url: String,
  pub token: String,
  /// The tool host's key, sent ahead of the token where the deployment made one.
  pub key: Option<String>,
}

/// The data root: the record's, else this process's, else the deployment's conventional one under the home;
/// why not, where none of the three is given.
pub fn data_root(session: &Session) -> Result<PathBuf, String> {
  if let Some(root) = session.variables.get(DATA_ROOT_VARIABLE) {
    return Ok(PathBuf::from(root));
  }
  if let Ok(root) = std::env::var(DATA_ROOT_VARIABLE) {
    return Ok(PathBuf::from(root));
  }
  match std::env::var_os("HOME").filter(|home| !home.is_empty()) {
    Some(home) => Ok(PathBuf::from(home).join(".local/share/bmo/data")),
    None => Err(format!(
      "the data root is set nowhere: no {DATA_ROOT_VARIABLE} handed or in the environment, and no HOME"
    )),
  }
}

/// The send going now: the room it answers and the numbers of the messages it holds.
struct Send {
  room: String,
  messages: Vec<i64>,
}

/// The send as the session's place records it: none for a session with no place or no send, a person's typed line,
/// or a run naming no room. A record that stands and does not read is refused, since dropping the room would drop
/// what the service holds the call to.
fn round_send(session: &Session) -> Result<Option<Send>, String> {
  let Some(place) = &session.labels.place else { return Ok(None) };
  let unread = |why: String| format!("the round's record could not be read: {why}");
  let text = match std::fs::read_to_string(place.join("run.json")) {
    Ok(text) => text,
    Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
    Err(why) => return Err(unread(why.to_string())),
  };
  let run: Value = serde_json::from_str(&text).map_err(|why| unread(why.to_string()))?;

  if run["person"] == Value::Bool(true) {
    return Ok(None);
  }

  let named = |name: &str| run["env"][name].as_str().map(str::trim).filter(|value| !value.is_empty());
  let Some(room) = named("BMO_RUN_CHAT") else { return Ok(None) };
  let mut messages: Vec<i64> = named("BMO_RUN_MESSAGES")
    .into_iter()
    .flat_map(|held| held.split(','))
    .filter_map(number)
    .collect();

  for message in named("BMO_RUN_NAME").map(|name| pushed(place, name)).unwrap_or_default() {
    if !messages.contains(&message) {
      messages.push(message);
    }
  }

  Ok(Some(Send {
    room: room.to_owned(),
    messages,
  }))
}

fn number(text: &str) -> Option<i64> {
  text.trim().parse().ok()
}

/// The messages noted as pushed into the run `name` since it started; none where the place holds no note of it.
fn pushed(place: &Path, name: &str) -> Vec<i64> {
  let noted = std::fs::read_to_string(place.join("pushed.json"))
    .ok()
    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    .filter(|noted| noted["run"] == name);
  noted
    .and_then(|noted| {
      noted["messages"].as_array().map(|held| held.iter().filter_map(Value::as_i64).collect())
    })
    .unwrap_or_default()
}

/// The env file's values: each line's key before its first `=`, its value verbatim after it, trimmed; why not,
/// where the file cannot be read.
fn env_file(path: &Path) -> Result<BTreeMap<String, String>, String> {
  let text = std::fs::read_to_string(path)
    .map_err(|why| format!("the project service's env file {} could not be read: {why}", path.display()))?;
  Ok(
    text
      .lines()
      .filter_map(|line| line.split_once('='))
      .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
      .collect(),
  )
}

/// The service: `PROJECT_ADDRESS` and `PROJECT_TOKEN` of the data root's `env/project.env`.
pub fn service(session: &Session) -> Result<Service, String> {
  let root = data_root(session)?;
  let path = root.join(ENV_FILE);
  let file = env_file(&path)?;
  let key = std::fs::read_to_string(root.join(IDENTITY_FILE))
    .ok()
    .map(|key| key.trim().to_owned())
    .filter(|key| !key.is_empty());
  let variable = |name: &str| file.get(name).filter(|value| !value.is_empty()).cloned();
  match (variable("PROJECT_ADDRESS"), variable("PROJECT_TOKEN")) {
    (Some(url), Some(token)) => Ok(Service {
      url: url.trim_end_matches('/').to_owned(),
      token,
      key,
    }),
    _ => Err(format!(
      "the project service's address or token is set nowhere: no PROJECT_ADDRESS and PROJECT_TOKEN in {}",
      path.display()
    )),
  }
}

/// The last part of a full name, `<namespace>/<name>`.
pub fn entry_name(entry: &str) -> &str {
  entry.rsplit('/').next().unwrap_or(entry)
}

/// The service's address with `segments` appended, each percent-encoded as one path segment.
fn route_url(service: &Service, segments: &[String]) -> Result<reqwest::Url, String> {
  let mut url = reqwest::Url::parse(&service.url)
    .map_err(|why| format!("the project service's address does not read: {why}"))?;
  url
    .path_segments_mut()
    .map_err(|()| "the project service's address takes no path".to_owned())?
    .pop_if_empty()
    .extend(segments);
  Ok(url)
}

/// One call of a route: its answer as JSON, or the service's refusal in words.
async fn call(
  service: &Service,
  holder: &str,
  method: &str,
  segments: &[String],
  arguments: Map<String, Value>,
  round: &[(&str, String)],
) -> Result<Value, String> {
  let method = reqwest::Method::from_bytes(method.as_bytes()).map_err(|why| why.to_string())?;
  // The road is the base's: the service's socket beside its port where one answers on this machine,
  // its address everywhere else. The URL the call carries does not change.
  let client = bmo_app_transport::apply(reqwest::Client::builder().no_proxy(), &service.url)
    .build()
    .map_err(|why| format!("no HTTP client: {why}"))?;
  let url = route_url(service, segments)?;
  let query: Vec<(String, String)> = arguments
    .iter()
    .filter_map(|(name, value)| query_value(value).map(|value| (name.clone(), value)))
    .collect();
  let body = Value::Object(arguments);
  let send = |bearer: &str| {
    let mut request = client
      .request(method.clone(), url.clone())
      .bearer_auth(bearer)
      .header("holder-name", holder);
    for (name, value) in round {
      request = request.header(*name, value);
    }
    let request = if method == reqwest::Method::GET { request.query(&query) } else { request.json(&body) };
    request.send()
  };
  let unreached = |why: reqwest::Error| format!("the project service could not be reached: {why}");
  let mut response = send(service.key.as_deref().unwrap_or(&service.token)).await.map_err(unreached)?;
  if service.key.is_some() && matches!(response.status().as_u16(), 401 | 403) {
    response = send(&service.token).await.map_err(unreached)?;
  }
  let status = response.status();
  let text = response
    .text()
    .await
    .map_err(|why| format!("the project service's answer could not be read: {why}"))?;
  if !status.is_success() {
    let said: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let code = said["code"].as_str().unwrap_or("error");
    let error = said["error"].as_str().unwrap_or(text.as_str());
    let mut words = error.to_owned();
    if let Some(who) = said["whoMay"].as_str() {
      words.push_str(&format!(" Who may: {who}."));
    }
    if let Some(next) = said["next"].as_str() {
      words.push_str(&format!(" Next: {next}"));
    }
    return Err(format!("{words} ({code})"));
  }
  if text.trim().is_empty() {
    return Ok(Value::Null);
  }
  serde_json::from_str(&text).map_err(|why| format!("the project service's answer does not read: {why}"))
}

/// One call answered; a session naming no holder is refused, since the service answers a call as the person its
/// holder's supervisor stands for.
pub async fn answer(handed: &Handed, service: &Service) -> Answer {
  let name = entry_name(&handed.entry);
  let Some(entry) = ENTRIES.iter().find(|entry| entry.name == name) else {
    return Answer::refusal(format!("no entry is called {name}"));
  };
  let holder = handed.session.holder_name.trim();
  if holder.is_empty() {
    return Answer::refusal("the session names no holder, so no person is acted for");
  }
  let mut arguments = match &handed.arguments {
    Value::Object(arguments) => arguments.clone(),
    Value::Null => Map::new(),
    _ => return Answer::refusal("the arguments are no object"),
  };
  arguments.retain(|_, value| !value.is_null());
  // The message the call is made for rides beside the round's room, and no route reads it as an argument.
  let message = arguments.remove("message").as_ref().and_then(query_value);
  let send = match round_send(&handed.session) {
    Ok(send) => send,
    Err(why) => return Answer::refusal(why),
  };
  let mut round = vec![];
  if let Some(send) = send {
    round.push(("round-room", send.room));
    match message {
      Some(message) => round.push(("round-message", message)),
      None if !send.messages.is_empty() => {
        let held = send.messages.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
        round.push(("round-messages", held));
      }
      None => {}
    }
  }
  let (method, path) = entry
    .ways
    .iter()
    .find(|way| arguments.get(way.argument).is_some_and(|value| !matches!(value, Value::Bool(false))))
    .map_or((entry.method, entry.path), |way| (way.method, way.path));
  let own = entry.own && !arguments.contains_key("project");
  arguments.remove("unlink");
  arguments.remove("delete");
  arguments.remove("unsorted");
  // An argument of its own for taking an item off every goal, since a null argument is dropped above and could
  // carry no clearing to the service.
  if arguments.remove("ungoal").is_some_and(|held| held != Value::Bool(false)) {
    arguments.insert("goal".into(), Value::Null);
  }
  let (method, path) = match own {
    true if name == "project_todo" => match own_todo(method, path, &mut arguments) {
      Ok(route) => route,
      Err(why) => return Answer::refusal(why),
    },
    true => (method, path.trim_start_matches(PROJECT)),
    false => (method, path),
  };
  let segments = match filled_segments(path, &mut arguments) {
    Ok(segments) => segments,
    Err(why) => return Answer::refusal(why),
  };
  match call(service, holder, method, &segments, arguments, &round).await {
    Ok(value) => Answer::reading(value),
    Err(why) => Answer::refusal(why),
  }
}

/// The route of a `project_todo` call naming no project. The person's own items are listed unsorted and moved
/// among their goals alone; raising one is `file_item`'s.
fn own_todo(
  method: &'static str,
  path: &'static str,
  arguments: &mut Map<String, Value>,
) -> Result<(&'static str, &'static str), String> {
  let own = path.trim_start_matches(PROJECT);
  if path.ends_with("/todos/{item}") {
    if !arguments.contains_key("goal") || arguments.keys().any(|name| !OWN_MOVE.contains(&name.as_str())) {
      return Err(
        "With no project, an item's change is its goal alone: name `goal`, or `ungoal` true, and nothing else. \
         Its tags are changed with bmo/todo_set, in `labels.tags`."
          .to_owned(),
      );
    }
    let item = arguments.remove("item").unwrap_or_default();
    arguments.insert("items".into(), Value::Array(vec![item]));
    return Ok((method, "/todos"));
  }
  if method == "POST" {
    return Err(
      "With no project, project_todo raises nothing: file the item with file_item, which takes its goal."
        .to_owned(),
    );
  }
  Ok((method, own))
}

/// The executable's whole run: the call read from standard input, answered on standard output.
pub async fn run() -> std::process::ExitCode {
  route::run(|handed: Handed| async move {
    match service(&handed.session) {
      Ok(service) => answer(&handed, &service).await,
      Err(why) => Answer::refusal(why),
    }
  })
  .await
}
