//! The bodies the routes answer and take, in the platform's wire format (`docs/api.md`).

use serde::{Deserialize, Serialize};

/// How many of the unit's records name a room (`docs/api.md`, 「Rooms named」).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomHeld {
  pub rows: i64,
}

/// The health answer (`docs/api.md`, 「Health」).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Health {
  pub ready: bool,
  /// Null when ready.
  pub reason: Option<String>,
  pub version: String,
}
