//! A unit this one calls (`docs/api.md`, 「Calls it makes」): its address and the token read from its file, and
//! one JSON call at a time. A unit not named, a call that does not arrive and an answer of 5xx are `unreachable`;
//! a refusal of 4xx comes back with its status and its body for the caller to read.

use std::time::Duration;

use reqwest::{Client, Method, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// How long one call may take before it counts as unanswered.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// How a call to another unit ended where it did not succeed.
#[derive(Clone, Debug, PartialEq)]
pub enum Failed {
  /// The unit is not named, did not answer, or failed; the sentence says which.
  Unreachable(String),
  /// The unit refused the call: its status and its body.
  Refused(StatusCode, Value),
}

impl Failed {
  /// The refusal's code, where the unit answered one.
  pub fn code(&self) -> Option<&str> {
    match self {
      Failed::Refused(_, body) => body["code"].as_str(),
      Failed::Unreachable(_) => None,
    }
  }

  /// Whether the unit refused with `status`.
  pub fn is(&self, status: StatusCode) -> bool {
    matches!(self, Failed::Refused(given, _) if *given == status)
  }

  /// Whether the unit answered the call and refused it of 4xx, which is its word on the call rather than an
  /// absence of one.
  pub fn refused(&self) -> bool {
    matches!(self, Failed::Refused(status, _) if status.is_client_error())
  }

  /// The sentence the unit gave its refusal, empty where it answered none.
  pub fn said(&self) -> String {
    match self {
      Failed::Refused(_, body) => body["error"].as_str().unwrap_or_default().to_owned(),
      Failed::Unreachable(_) => String::new(),
    }
  }
}

impl std::fmt::Display for Failed {
  fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Failed::Unreachable(why) => write!(out, "{why}"),
      Failed::Refused(status, body) => {
        let said = body["error"].as_str().unwrap_or("it gave no sentence");
        write!(out, "refused {status}: {said}")
      }
    }
  }
}

/// One unit as this one calls it.
#[derive(Clone)]
pub struct Upstream {
  name: &'static str,
  address: String,
  token: String,
  client: Client,
}

impl Upstream {
  /// The unit `name` at `address`, called with `token`. The call travels the road the base gives that
  /// address: the unit's socket beside its port where one answers on this machine, its address everywhere
  /// else, so one client stands per unit and the URL the calls carry does not change.
  pub fn at(name: &'static str, address: &str, token: &str) -> Result<Self, String> {
    let client = bmo_app_transport::apply(Client::builder().no_proxy().timeout(CALL_TIMEOUT), address)
      .build()
      .map_err(|why| format!("no HTTP client for {name}: {why}"))?;
    Ok(Self {
      name,
      address: address.trim_end_matches('/').to_owned(),
      token: token.to_owned(),
      client,
    })
  }

  /// Whether the settings name the unit at all.
  pub fn named(&self) -> bool {
    !self.address.is_empty()
  }

  /// Calls `method` at `path` with `body` where one is given, answering the reply's JSON (null for none).
  pub async fn call<B: Serialize + ?Sized>(
    &self,
    method: Method,
    path: &str,
    body: Option<&B>,
  ) -> Result<Value, Failed> {
    self.call_as(method, path, body, &self.token).await
  }

  /// The same call under another bearer token, as a call made for a session reads it.
  pub async fn call_as<B: Serialize + ?Sized>(
    &self,
    method: Method,
    path: &str,
    body: Option<&B>,
    token: &str,
  ) -> Result<Value, Failed> {
    if !self.named() {
      return Err(Failed::Unreachable(format!("no address is set for {}", self.name)));
    }
    let mut request = self.client.request(method, format!("{}{path}", self.address)).bearer_auth(token);
    if let Some(body) = body {
      request = request.json(body);
    }
    let response = request
      .send()
      .await
      .map_err(|why| Failed::Unreachable(format!("{} did not answer: {why}", self.name)))?;
    self.answered(path, response).await
  }

  /// The reply as the call's end: its JSON (null for none) where it succeeded, the failure where it did not. A
  /// success whose body is not JSON is a failure, never an empty answer; a failure's own body is read where it
  /// reads, for the caller to see.
  async fn answered(&self, path: &str, response: reqwest::Response) -> Result<Value, Failed> {
    let status = response.status();
    let bytes = response
      .bytes()
      .await
      .map_err(|why| Failed::Unreachable(format!("{}'s answer could not be read: {why}", self.name)))?;
    let value = if bytes.is_empty() { Ok(Value::Null) } else { serde_json::from_slice(&bytes) };
    if status.is_success() {
      value
        .map_err(|why| Failed::Unreachable(format!("{}'s answer to {path} is not JSON: {why}", self.name)))
    } else if status.is_server_error() {
      Err(Failed::Unreachable(format!("{} failed with {status}", self.name)))
    } else {
      Err(Failed::Refused(status, value.unwrap_or(Value::Null)))
    }
  }

  /// A call without a body, carrying `headers` beside the token.
  pub async fn call_with(
    &self,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
  ) -> Result<Value, Failed> {
    self.call_with_body(method, path, &Value::Null, headers).await
  }

  /// A call with `body` where it is not null, carrying `headers` beside the token.
  pub async fn call_with_body(
    &self,
    method: Method,
    path: &str,
    body: &Value,
    headers: &[(&str, &str)],
  ) -> Result<Value, Failed> {
    if !self.named() {
      return Err(Failed::Unreachable(format!("no address is set for {}", self.name)));
    }
    let mut request =
      self.client.request(method, format!("{}{path}", self.address)).bearer_auth(&self.token);
    for (name, value) in headers {
      request = request.header(*name, *value);
    }
    if !body.is_null() {
      request = request.json(body);
    }
    let response = request
      .send()
      .await
      .map_err(|why| Failed::Unreachable(format!("{} did not answer: {why}", self.name)))?;
    self.answered(path, response).await
  }

  pub async fn get(&self, path: &str) -> Result<Value, Failed> {
    self.call::<Value>(Method::GET, path, None).await
  }

  pub async fn get_as<T: DeserializeOwned>(&self, path: &str) -> Result<T, Failed> {
    let value = self.get(path).await?;
    serde_json::from_value(value).map_err(|why| {
      Failed::Unreachable(format!("{}'s answer to {path} is not the shape read: {why}", self.name))
    })
  }

  pub async fn send<B: Serialize + ?Sized>(
    &self,
    method: Method,
    path: &str,
    body: &B,
  ) -> Result<Value, Failed> {
    self.call(method, path, Some(body)).await
  }
}
