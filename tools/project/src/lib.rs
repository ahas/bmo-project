//! The project tool (`docs/api.md`, 「Tools」): what the tool host hands a call and what it answers (bmo-pocket's
//! `docs/mcp-host.md`, 「A call」), and each entry as one call of a project route, made under the tool host's key
//! (the data root's `env/identity/agency.token`), else with the service token the deployment writes into
//! `env/project.env`, and the session's holder, which the service answers as the account agency files the holder
//! under.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The protocol version every manifest and every handed object names.
pub const PROTOCOL: u32 = 1;

/// The data root handed in the record's variables.
pub const DATA_ROOT_VARIABLE: &str = "BMO_DATA_DIR";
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
}

/// The entries this executable answers, as its manifest declares them.
pub const ENTRIES: [Entry; 11] = [
  Entry {
    name: "project_list",
    method: "GET",
    path: "/projects",
    ways: &[],
  },
  Entry {
    name: "project_open",
    method: "GET",
    path: "/projects/{project}/open",
    ways: &[],
  },
  Entry {
    name: "project_read",
    method: "GET",
    path: "/projects/{project}/items/{item}/text",
    ways: &[],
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
  },
  Entry {
    name: "project_issue",
    method: "POST",
    path: "/projects/{project}/issues",
    ways: &[
      Way {
        argument: "comment",
        method: "POST",
        path: "/projects/{project}/issues/{issue}/comments",
      },
      Way {
        argument: "issue",
        method: "PATCH",
        path: "/projects/{project}/issues/{issue}",
      },
    ],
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
  },
  Entry {
    name: "project_pipeline",
    method: "GET",
    path: "/projects/{project}/pipelines",
    ways: &[],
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
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
  #[serde(default)]
  pub holder_name: String,
  #[serde(default)]
  pub variables: BTreeMap<String, String>,
  #[serde(default)]
  pub labels: Labels,
}

/// One call handed by the host.
#[derive(Clone, Debug, Deserialize)]
pub struct Handed {
  pub protocol: u32,
  #[serde(default)]
  pub entry: String,
  #[serde(default)]
  pub arguments: Value,
  #[serde(default)]
  pub session: Session,
}

/// The host's tool result.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
  pub content: Vec<Value>,
  #[serde(rename = "isError")]
  pub is_error: bool,
  #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
  pub structured: Option<Value>,
}

impl Answer {
  /// The service's answer, as text a person reads and as the value a program reads.
  pub fn reading(value: Value) -> Self {
    let text = if value.is_null() {
      "Done.".to_owned()
    } else {
      serde_json::to_string_pretty(&value).unwrap_or_default()
    };
    Self {
      content: vec![json!({ "type": "text", "text": text })],
      is_error: false,
      structured: (!value.is_null()).then_some(value),
    }
  }

  /// A failure saying why in English.
  pub fn refusal(why: impl Into<String>) -> Self {
    Self {
      content: vec![json!({ "type": "text", "text": why.into() })],
      is_error: true,
      structured: None,
    }
  }

  /// The text the answer carries.
  pub fn text(&self) -> String {
    self
      .content
      .iter()
      .filter_map(|piece| piece["text"].as_str())
      .collect::<Vec<_>>()
      .join("\n")
  }
}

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

/// The room the send going now answers, as the session's place records it: none for a session with no place or no
/// send, a person's typed line, or a run naming no room. A record that stands and does not read is refused, since
/// dropping the room would drop what the service holds the call to.
fn round_room(session: &Session) -> Result<Option<String>, String> {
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

  Ok(
    run["env"]["BMO_RUN_CHAT"]
      .as_str()
      .map(str::trim)
      .filter(|room| !room.is_empty())
      .map(str::to_owned),
  )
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

/// A path's segments, each `{name}` filled from the arguments and taken out of them, one whole segment whatever it
/// holds; why not, where one is missing.
fn filled(path: &str, arguments: &mut Map<String, Value>) -> Result<Vec<String>, String> {
  path
    .split('/')
    .filter(|segment| !segment.is_empty())
    .map(|segment| match segment.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
      Some(name) => match arguments.remove(name) {
        Some(Value::String(text)) if !text.is_empty() => Ok(text),
        Some(Value::Number(number)) => Ok(number.to_string()),
        _ => Err(format!("`{name}` is required")),
      },
      None => Ok(segment.to_owned()),
    })
    .collect()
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

fn query_value(value: &Value) -> Option<String> {
  match value {
    Value::String(text) => Some(text.clone()),
    Value::Number(number) => Some(number.to_string()),
    Value::Bool(flag) => Some(flag.to_string()),
    _ => None,
  }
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
  let room = match round_room(&handed.session) {
    Ok(room) => room,
    Err(why) => return Answer::refusal(why),
  };
  let mut round = vec![];
  if let Some(room) = room {
    round.push(("round-room", room));
    round.extend(message.map(|message| ("round-message", message)));
  }
  let (method, path) = entry
    .ways
    .iter()
    .find(|way| arguments.get(way.argument).is_some_and(|value| !matches!(value, Value::Bool(false))))
    .map_or((entry.method, entry.path), |way| (way.method, way.path));
  arguments.remove("unlink");
  arguments.remove("delete");
  arguments.remove("unsorted");
  // An argument of its own for taking an item off every goal, since a null argument is dropped above and could
  // carry no clearing to the service.
  if arguments.remove("ungoal").is_some_and(|held| held != Value::Bool(false)) {
    arguments.insert("goal".into(), Value::Null);
  }
  if let Some(comment) = arguments.remove("comment") {
    arguments.insert("body".into(), comment);
  }
  let segments = match filled(path, &mut arguments) {
    Ok(segments) => segments,
    Err(why) => return Answer::refusal(why),
  };
  match call(service, holder, method, &segments, arguments, &round).await {
    Ok(value) => Answer::reading(value),
    Err(why) => Answer::refusal(why),
  }
}

/// The executable's whole run: the call read from standard input, answered on standard output.
pub async fn run() -> std::process::ExitCode {
  let mut text = String::new();
  let handed: Result<Handed, String> = std::io::stdin()
    .lock()
    .read_to_string(&mut text)
    .map_err(|why| format!("the call could not be read: {why}"))
    .and_then(|_| serde_json::from_str(&text).map_err(|why| format!("the call does not read: {why}")));
  let answer = match handed {
    Ok(handed) if handed.protocol != PROTOCOL => {
      Answer::refusal(format!("protocol {} is not spoken", handed.protocol))
    }
    Ok(handed) => match service(&handed.session) {
      Ok(service) => answer(&handed, &service).await,
      Err(why) => Answer::refusal(why),
    },
    Err(why) => Answer::refusal(why),
  };
  let text = serde_json::to_string(&answer).unwrap_or_default();
  match std::io::stdout().lock().write_all(text.as_bytes()) {
    Ok(()) => std::process::ExitCode::SUCCESS,
    Err(why) => {
      eprintln!("the answer could not be written: {why}");
      std::process::ExitCode::FAILURE
    }
  }
}
