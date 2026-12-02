//! A unit this one calls (`docs/api.md`, 「Calls it makes」): its address and the token read from its file, and
//! one JSON call at a time. A unit not named, a call that does not arrive and an answer of 5xx are `unreachable`;
//! a refusal of 4xx comes back with its status and its body for the caller to read.

use std::time::Duration;

use reqwest::{Client, Method, StatusCode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::settings::{Settings, Unit};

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
  /// The unit `name` as the settings give it; its token is read from its file now, and an unreadable one leaves
  /// it called with none, which the unit refuses.
  pub fn of(name: &'static str, settings: &Settings, unit: &Unit) -> Self {
    let token = std::fs::read_to_string(settings.token_path(unit))
      .map(|read| read.trim().to_owned())
      .unwrap_or_default();
    Self::at(name, &unit.address, &token)
  }

  /// The unit `name` at `address`, called with `token`. The call travels the road the base gives that
  /// address: the unit's socket beside its port where one answers on this machine, its address everywhere
  /// else, so one client stands per unit and the URL the calls carry does not change.
  pub fn at(name: &'static str, address: &str, token: &str) -> Self {
    let client = bmo_app_transport::apply(Client::builder().no_proxy().timeout(CALL_TIMEOUT), address)
      .build()
      .unwrap_or_default();
    Self {
      name,
      address: address.trim_end_matches('/').to_owned(),
      token: token.to_owned(),
      client,
    }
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
    let status = response.status();
    let bytes = response
      .bytes()
      .await
      .map_err(|why| Failed::Unreachable(format!("{}'s answer could not be read: {why}", self.name)))?;
    let value = if bytes.is_empty() {
      Value::Null
    } else {
      serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    if status.is_success() {
      Ok(value)
    } else if status.is_server_error() {
      Err(Failed::Unreachable(format!("{} failed with {status}", self.name)))
    } else {
      Err(Failed::Refused(status, value))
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
    let status = response.status();
    let value = response.json::<Value>().await.unwrap_or(Value::Null);
    if status.is_success() {
      Ok(value)
    } else if status.is_server_error() {
      Err(Failed::Unreachable(format!("{} failed with {status}", self.name)))
    } else {
      Err(Failed::Refused(status, value))
    }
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
