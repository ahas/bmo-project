//! A stand-in for a unit the service calls: it records every call it is given and answers each from the rule a
//! test sets for its method and path, a 404 where none is set.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// One call the stand-in was given.
#[derive(Clone, Debug)]
pub struct Call {
  pub method: Method,
  /// The path with its query.
  pub path: String,
  pub token: String,
  /// The account the call names in `Owner-Key`, empty where it names none.
  pub owner: String,
  /// The unit's key the call names in `Caller-Key`, empty where it names none.
  pub caller_key: String,
  /// The account the call names in `Acting-Account`, empty where it names none.
  pub acting: String,
  pub body: Value,
  /// The body's media type and its bytes as they arrived.
  pub content_type: String,
  pub raw: Bytes,
}

/// What a rule answers a call with: its status and its body.
pub type Answer = (StatusCode, Value);

/// One open event stream: what is sent here is read off it, and dropping it ends it.
pub type Feed = UnboundedSender<String>;

type Rule = Box<dyn Fn(&Call) -> Option<Answer> + Send + Sync>;

#[derive(Default)]
struct Held {
  calls: Vec<Call>,
  rules: Vec<Rule>,
  streams: Vec<(String, UnboundedSender<Feed>)>,
}

/// A stand-in unit answering on a loopback port of its own until it is dropped.
#[derive(Clone)]
pub struct Standin {
  pub address: String,
  held: Arc<Mutex<Held>>,
  _task: Arc<AbortOnDrop>,
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
  fn drop(&mut self) {
    self.0.abort();
  }
}

impl Standin {
  pub async fn start() -> Self {
    let held = Arc::new(Mutex::new(Held::default()));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
    let address = format!("http://{}", listener.local_addr().expect("the listener names its address"));
    let app = Router::new().fallback(answer).with_state(Arc::clone(&held));
    let task = tokio::spawn(async move {
      let _ = axum::serve(listener, app).await;
    });
    Self {
      address,
      held,
      _task: Arc::new(AbortOnDrop(task)),
    }
  }

  /// Answers every call `rule` returns an answer for; a rule set later is asked first.
  pub fn on(&self, rule: impl Fn(&Call) -> Option<Answer> + Send + Sync + 'static) -> &Self {
    self.held.lock().expect("the stand-in's lock").rules.insert(0, Box::new(rule));
    self
  }

  /// Answers `method` at exactly `path` (its query left out) with `status` and `body`.
  pub fn answer(&self, method: &str, path: &str, status: u16, body: Value) -> &Self {
    let method: Method = method.parse().expect("the method reads");
    let path = path.to_owned();
    self.on(move |call| {
      let bare = call.path.split('?').next().unwrap_or_default();
      (call.method == method && bare == path)
        .then(|| (StatusCode::from_u16(status).expect("a status"), body.clone()))
    })
  }

  /// Answers each `GET` of `path` with an event stream, handing each one's feed to the receiver returned.
  pub fn streaming(&self, path: &str) -> UnboundedReceiver<Feed> {
    let (opened, streams) = unbounded_channel();
    self.held.lock().expect("the stand-in's lock").streams.push((path.to_owned(), opened));
    streams
  }

  /// Takes back the rule set last.
  pub fn forget_last(&self) {
    let mut held = self.held.lock().expect("the stand-in's lock");
    if !held.rules.is_empty() {
      drop(held.rules.remove(0));
    }
  }

  /// Every call given so far.
  pub fn calls(&self) -> Vec<Call> {
    self.held.lock().expect("the stand-in's lock").calls.clone()
  }

  /// The calls of `method` whose path, its query left out, is `path`.
  pub fn calls_to(&self, method: &str, path: &str) -> Vec<Call> {
    self
      .calls()
      .into_iter()
      .filter(|call| call.method.as_str() == method && call.path.split('?').next() == Some(path))
      .collect()
  }
}

async fn answer(State(held): State<Arc<Mutex<Held>>>, request: Request) -> Response {
  let (parts, body) = request.into_parts();
  let bytes: Bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap_or_default();
  let call = Call {
    method: parts.method,
    path: parts.uri.path_and_query().map(|whole| whole.as_str().to_owned()).unwrap_or_default(),
    token: parts
      .headers
      .get("authorization")
      .and_then(|value| value.to_str().ok())
      .and_then(|value| value.strip_prefix("Bearer "))
      .unwrap_or_default()
      .to_owned(),
    owner: parts
      .headers
      .get("owner-key")
      .and_then(|value| value.to_str().ok())
      .unwrap_or_default()
      .to_owned(),
    caller_key: parts
      .headers
      .get("caller-key")
      .and_then(|value| value.to_str().ok())
      .unwrap_or_default()
      .to_owned(),
    acting: parts
      .headers
      .get("acting-account")
      .and_then(|value| value.to_str().ok())
      .unwrap_or_default()
      .to_owned(),
    body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    content_type: parts
      .headers
      .get("content-type")
      .and_then(|value| value.to_str().ok())
      .unwrap_or_default()
      .to_owned(),
    raw: bytes,
  };
  let mut held = held.lock().expect("the stand-in's lock");
  let bare = call.path.split('?').next().unwrap_or_default();
  let opened = held
    .streams
    .iter()
    .find(|(path, _)| call.method == Method::GET && path == bare)
    .map(|(_, opened)| opened.clone());
  if let Some(opened) = opened {
    held.calls.push(call);
    let (feed, mut sent) = unbounded_channel::<String>();
    let _ = opened.send(feed);
    let frames = futures_util::stream::poll_fn(move |context| sent.poll_recv(context));
    let body = Body::from_stream(frames.map(Ok::<_, Infallible>));
    return ([("content-type", "text/event-stream")], body).into_response();
  }
  let answered = held.rules.iter().find_map(|rule| rule(&call));
  held.calls.push(call);
  match answered {
    Some((status, body)) if body.is_null() => status.into_response(),
    Some((status, body)) => (status, axum::Json(body)).into_response(),
    None => (
      StatusCode::NOT_FOUND,
      axum::Json(serde_json::json!({"code": "not-found", "error": "no rule"})),
    )
      .into_response(),
  }
}
