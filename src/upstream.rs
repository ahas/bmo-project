//! A unit this one calls (`docs/api.md`, 「Calls it makes」): its address and the token read from its file, the
//! unit's own key sent ahead of the token, and one JSON call at a time. A unit not named, a call that does not arrive and an answer of 5xx are `unreachable`;
//! a refusal of 4xx comes back with its status and its body for the caller to read.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, redirect};
use serde::Serialize;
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

  // A 403 about the account the call names is the unit's answer on the call, which the token would only hide.
  fn refuses_credential(&self) -> bool {
    self.is(StatusCode::UNAUTHORIZED)
      || self.is(StatusCode::FORBIDDEN) && !matches!(self.code(), Some("not-room-leader" | "private-room"))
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

impl From<Failed> for String {
  fn from(failed: Failed) -> Self {
    failed.to_string()
  }
}

/// The query of an address, `?` and all, over the pairs that hold a value; empty where none does.
pub(crate) fn query_text(pairs: &[(&str, &str)]) -> String {
  let mut url = reqwest::Url::parse("http://query.invalid/").expect("a fixed address parses");
  url.query_pairs_mut().extend_pairs(pairs.iter().filter(|(_, value)| !value.is_empty()));
  url
    .query()
    .filter(|query| !query.is_empty())
    .map(|query| format!("?{query}"))
    .unwrap_or_default()
}

/// One unit as this one calls it.
#[derive(Clone)]
pub struct Upstream {
  name: &'static str,
  address: String,
  token: String,
  key: Option<Key>,
  client: Client,
}

/// Where the project unit's own key rides on a call.
#[derive(Clone)]
enum Key {
  /// As the bearer, in the token's place.
  Bearer(String),
  /// In `Caller-Key` beside the token, as the account service takes it.
  Beside(String),
}

impl Upstream {
  /// The unit `name` at `address`, called with `token`. The call travels the road the base gives that
  /// address: the unit's socket beside its port where one answers on this machine, its address everywhere
  /// else, so one client stands per unit and the URL the calls carry does not change.
  pub fn at(name: &'static str, address: &str, token: &str) -> Result<Self, String> {
    // No redirect is followed: a call carries this unit's credential.
    let builder = Client::builder().no_proxy().timeout(CALL_TIMEOUT).redirect(redirect::Policy::none());
    let client = bmo_app_transport::apply(builder, address)
      .build()
      .map_err(|why| format!("no HTTP client for {name}: {why}"))?;
    Ok(Self {
      name,
      address: address.trim_end_matches('/').to_owned(),
      token: token.to_owned(),
      key: None,
      client,
    })
  }

  /// The unit called under `key` first, where there is one.
  pub fn under(mut self, key: Option<String>) -> Self {
    self.key = key.map(Key::Bearer);
    self
  }

  /// The account service called with `key` beside the token, where there is one.
  pub fn beside(mut self, key: Option<String>) -> Self {
    self.key = key.map(Key::Beside);
    self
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
    let mut request = self.request(method, path)?;
    if let Some(body) = body {
      request = request.json(body);
    }
    self.made(path, request).await
  }

  fn request(&self, method: Method, path: &str) -> Result<RequestBuilder, Failed> {
    if !self.named() {
      return Err(Failed::Unreachable(format!("no address is set for {}", self.name)));
    }
    Ok(self.client.request(method, format!("{}{path}", self.address)))
  }

  /// `request` sent under the unit's key where it holds one, and under the token alone where it holds none or the
  /// unit refuses the key.
  async fn made(&self, path: &str, request: RequestBuilder) -> Result<Value, Failed> {
    let keyed = match &self.key {
      Some(Key::Bearer(key)) => request.try_clone().map(|request| request.bearer_auth(key)),
      Some(Key::Beside(key)) => request
        .try_clone()
        .map(|request| request.bearer_auth(&self.token).header("Caller-Key", key)),
      None => None,
    };
    if let Some(keyed) = keyed {
      let response = self.sent(keyed).await?;
      match self.answered(path, response).await {
        Err(failed) if failed.refuses_credential() => self.say_refused(),
        ended => return ended,
      }
    }
    let response = self.sent(request.bearer_auth(&self.token)).await?;
    self.answered(path, response).await
  }

  async fn sent(&self, request: RequestBuilder) -> Result<Response, Failed> {
    request
      .send()
      .await
      .map_err(|why| Failed::Unreachable(format!("{} did not answer: {why}", self.name)))
  }

  /// Says once for each address that it refused the unit's key.
  fn say_refused(&self) {
    static SAID: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

    if SAID.lock().is_ok_and(|mut said| said.insert(self.address.clone())) {
      eprintln!(
        "bmo-project: {} at {} refused the unit's key; asked under the token",
        self.name, self.address
      );
    }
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

  /// A call without a body, carrying `headers` beside the credential.
  pub async fn call_with(
    &self,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
  ) -> Result<Value, Failed> {
    self.call_with_body(method, path, &Value::Null, headers).await
  }

  /// A call with `body` where it is not null, carrying `headers` beside the credential.
  pub async fn call_with_body(
    &self,
    method: Method,
    path: &str,
    body: &Value,
    headers: &[(&str, &str)],
  ) -> Result<Value, Failed> {
    let mut request = self.request(method, path)?;
    for (name, value) in headers {
      request = request.header(*name, *value);
    }
    if !body.is_null() {
      request = request.json(body);
    }
    self.made(path, request).await
  }

  pub async fn get(&self, path: &str) -> Result<Value, Failed> {
    self.call::<Value>(Method::GET, path, None).await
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
