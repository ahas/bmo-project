//! A refusal or a failure, answered in the platform's refusal shape (`docs/api.md`, 「Codes」).

use axum::http::StatusCode;
use axum::response::{IntoResponse, Json, Response};
use bmo_app_service::Refusal;
use serde::Serialize;

/// Every code the service answers, with its status, as `docs/api.md` 「Codes」 lists them.
pub const CODES: [(&str, u16); 57] = [
  ("bad-request", 400),
  ("unauthorized", 401),
  ("forbidden", 403),
  ("no-route", 404),
  ("not-found", 404),
  ("not-installed", 404),
  ("no-pipeline", 404),
  ("version-conflict", 409),
  ("default-worker", 409),
  ("pipeline-exists", 409),
  ("default-pipeline", 409),
  ("road-not-supplied", 409),
  ("changed-meanwhile", 409),
  ("name-taken", 409),
  ("room-bound", 409),
  ("own-supervisor", 409),
  ("not-room-leader", 403),
  ("private-room", 403),
  ("room-held", 409),
  ("linked-room-archived", 409),
  ("room-linked", 409),
  ("same-room", 409),
  ("program-room-linked", 409),
  ("program-room-differs", 409),
  ("no-shared-supervisor", 422),
  ("bad-effort", 422),
  ("bad-instructions", 422),
  ("instructions-withheld", 403),
  ("agent-extensions-withheld", 403),
  ("app-refused", 422),
  ("pipeline-in-use", 409),
  ("pipeline-invalid", 400),
  ("unknown-agent", 422),
  ("too-large", 413),
  ("archived", 422),
  ("owner", 422),
  ("owning-unit", 422),
  ("other-company", 422),
  ("not-a-member", 422),
  ("unknown-repository", 422),
  ("not-in-project", 422),
  ("project-ambiguous", 422),
  ("room-of-project", 422),
  ("unknown-goal", 422),
  ("unknown-pipeline", 422),
  ("not-in-goal", 422),
  ("goal-done", 422),
  ("goal-needed", 422),
  ("placed-by-person", 409),
  ("unknown-issue", 422),
  ("unknown-tag", 422),
  ("duplicate-tag", 422),
  ("no-text", 422),
  ("failed", 500),
  ("unreachable", 502),
  ("unavailable", 503),
  ("access-unchecked", 503),
];

/// A refusal or a failure: its status, code and sentence, and for a refusal of what the caller may not do, who
/// may do it and the step the caller takes instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiError {
  pub status: u16,
  pub code: &'static str,
  pub error: String,
  pub who_may: Option<String>,
  pub next: Option<String>,
  /// The keys of a pipeline's nodes at fault, where the refusal is of those.
  pub nodes: Vec<String>,
}

/// A refusal with the nodes it names.
#[derive(Serialize)]
struct AtNodes {
  #[serde(flatten)]
  refusal: Refusal,
  nodes: Vec<String>,
}

impl ApiError {
  /// The refusal of `code`, at the status the code names.
  pub fn of(code: &'static str, error: impl Into<String>) -> Self {
    let status = CODES.iter().find(|(name, _)| *name == code).map(|(_, status)| *status).unwrap_or(500);

    Self {
      status,
      code,
      error: error.into(),
      who_may: None,
      next: None,
      nodes: Vec::new(),
    }
  }

  /// Who may do what was refused.
  pub fn who_may(mut self, who: impl Into<String>) -> Self {
    self.who_may = Some(who.into());
    self
  }

  /// The step the caller takes instead.
  pub fn next(mut self, next: impl Into<String>) -> Self {
    self.next = Some(next.into());
    self
  }

  pub fn unauthorized() -> Self {
    Self::of("unauthorized", "The bearer token is missing or wrong.")
  }

  pub fn no_route() -> Self {
    Self::of("no-route", "No route answers this method and path.")
  }

  pub fn failed(error: impl Into<String>) -> Self {
    Self::of("failed", error)
  }
}

/// The sentence alone, for work that keeps why it failed as words.
impl From<ApiError> for String {
  fn from(failed: ApiError) -> Self {
    failed.error
  }
}

impl IntoResponse for ApiError {
  fn into_response(self) -> Response {
    let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let refusal = Refusal {
      code: self.code.to_owned(),
      error: self.error,
      who_may: self.who_may,
      next: self.next,
    };
    if self.nodes.is_empty() {
      return bmo_app_service::refusal(status, refusal);
    }
    let body = AtNodes {
      refusal,
      nodes: self.nodes,
    };
    (status, Json(body)).into_response()
  }
}
