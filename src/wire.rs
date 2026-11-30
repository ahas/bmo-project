//! The bodies the routes answer and take, in the platform's wire format (`docs/api.md`).

use serde::{Deserialize, Serialize};

/// The health answer (`docs/api.md`, 「Health」).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Health {
  pub ready: bool,
  /// Null when ready.
  pub reason: Option<String>,
  pub version: String,
}
