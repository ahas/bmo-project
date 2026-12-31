//! A unit this one calls (`docs/api.md`, 「Calls it makes」): its address and the token read from its file, the
//! unit's own key sent ahead of the token, and one JSON call at a time. A unit not named, a call that does not arrive and an answer of 5xx are `unreachable`;
//! a refusal of 4xx comes back with its status and its body for the caller to read.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, ClientBuilder, Method, RequestBuilder, Response, StatusCode, redirect};
use serde::Serialize;
use serde_json::Value;

/// The header naming the person a call of bmo-job's is made for, whose rights it judges.
pub(crate) const ACTING: &str = "Acting-Account";

/// How long one call may take before it counts as unanswered.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// How long an open stream may say nothing before it counts as lost; the receiver pings every 15 seconds.
const STREAM_SILENCE: Duration = Duration::from_secs(45);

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

/// A form boundary `bytes` does not hold.
fn boundary_outside(bytes: &[u8]) -> String {
  let mut tried = 0_u64;
  loop {
    let boundary = format!("bmo-project-picture-{tried}");
    if !bytes.windows(boundary.len()).any(|window| window == boundary.as_bytes()) {
      return boundary;
    }
    tried += 1;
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
  /// For a stream, which stays open past what one call may take.
  streams: Client,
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
    let built = |builder: ClientBuilder| {
      let builder = builder.no_proxy().redirect(redirect::Policy::none());
      // Loading the machine's certificates is costly, and a plain address never uses them.
      let builder = if address.starts_with("http://") { builder.tls_certs_only([]) } else { builder };
      bmo_app_transport::apply(builder, address)
        .build()
        .map_err(|why| format!("no HTTP client for {name}: {why}"))
    };
    let client = built(Client::builder().timeout(CALL_TIMEOUT))?;
    let streams = built(Client::builder().connect_timeout(CALL_TIMEOUT).read_timeout(STREAM_SILENCE))?;
    Ok(Self {
      name,
      address: address.trim_end_matches('/').to_owned(),
      token: token.to_owned(),
      key: None,
      client,
      streams,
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

  /// The event stream at `path`, open. An answer that is no event stream is a failure.
  pub async fn open_stream(&self, path: &str) -> Result<Response, Failed> {
    let request = self.request_of(&self.streams, Method::GET, path)?;
    self.credentialed(request, |response| self.streaming(path, response)).await
  }

  async fn streaming(&self, path: &str, response: Response) -> Result<Response, Failed> {
    let status = response.status();
    if !status.is_success() {
      return Err(self.failure(status, response.json().await.unwrap_or(Value::Null)));
    }
    let kind = response.headers().get(CONTENT_TYPE).and_then(|kind| kind.to_str().ok());
    if !kind.is_some_and(|kind| kind.starts_with("text/event-stream")) {
      return Err(Failed::Unreachable(format!("{}'s answer to {path} is no event stream", self.name)));
    }
    Ok(response)
  }

  /// Puts `bytes`, of the media type `kind`, at `path` as a form's one `picture`. The form is written here as
  /// bytes, so the call can be made again under the token: a streamed form cannot, and would skip the unit's key.
  pub async fn put_picture(&self, path: &str, kind: &str, bytes: &[u8]) -> Result<Value, Failed> {
    let boundary = boundary_outside(bytes);
    let head = format!(
      "--{boundary}\r\nContent-Disposition: form-data; name=\"picture\"; filename=\"picture\"\r\n\
       Content-Type: {kind}\r\n\r\n"
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    let request = self
      .request(Method::PUT, path)?
      .header(CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
      .body([head.as_bytes(), bytes, tail.as_bytes()].concat());
    self.made(path, request).await
  }

  fn request(&self, method: Method, path: &str) -> Result<RequestBuilder, Failed> {
    self.request_of(&self.client, method, path)
  }

  fn request_of(&self, client: &Client, method: Method, path: &str) -> Result<RequestBuilder, Failed> {
    if !self.named() {
      return Err(Failed::Unreachable(format!("no address is set for {}", self.name)));
    }
    Ok(client.request(method, format!("{}{path}", self.address)))
  }

  async fn made(&self, path: &str, request: RequestBuilder) -> Result<Value, Failed> {
    self.credentialed(request, |response| self.answered(path, response)).await
  }

  /// `request` sent under the unit's key where it holds one, and under the token alone where it holds none or the
  /// unit refuses the key, its reply ended by `read`.
  async fn credentialed<T, Read>(
    &self,
    request: RequestBuilder,
    read: impl Fn(Response) -> Read,
  ) -> Result<T, Failed>
  where
    Read: Future<Output = Result<T, Failed>>,
  {
    let keyed = match &self.key {
      Some(Key::Bearer(key)) => request.try_clone().map(|request| request.bearer_auth(key)),
      Some(Key::Beside(key)) => request
        .try_clone()
        .map(|request| request.bearer_auth(&self.token).header("Caller-Key", key)),
      None => None,
    };
    if let Some(keyed) = keyed {
      let response = self.sent(keyed).await?;
      match read(response).await {
        Err(failed) if failed.refuses_credential() => self.say_refused(),
        ended => return ended,
      }
    }
    let response = self.sent(request.bearer_auth(&self.token)).await?;
    read(response).await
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
    } else {
      Err(self.failure(status, value.unwrap_or(Value::Null)))
    }
  }

  fn failure(&self, status: StatusCode, body: Value) -> Failed {
    if status.is_server_error() {
      Failed::Unreachable(format!("{} failed with {status}", self.name))
    } else {
      Failed::Refused(status, body)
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
