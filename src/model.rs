//! The words every part shares: the moment, a fresh id, the permissions in their order, and the checks a text
//! of the project's own takes before it is kept.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::ApiError;

/// The moment, in epoch milliseconds.
pub fn now_ms() -> i64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|since| since.as_millis() as i64)
    .unwrap_or(0)
}

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A fresh id: the moment's seconds, then bits no other id of this or another process is likely to share.
pub fn fresh_id() -> String {
  let seconds = (now_ms() / 1000) as u32;
  let mut hasher = RandomState::new().build_hasher();
  hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
  hasher.write_i64(now_ms());
  format!("{seconds:08x}{:012x}", hasher.finish() & 0xffff_ffff_ffff)
}

/// What a person holds on a project, least first (`docs/design.md`, 「Who owns a project」).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
  Read,
  Edit,
  Manage,
  Owner,
}

impl Permission {
  pub fn word(self) -> &'static str {
    match self {
      Permission::Read => "read",
      Permission::Edit => "edit",
      Permission::Manage => "manage",
      Permission::Owner => "owner",
    }
  }

  pub fn read(word: &str) -> Option<Self> {
    match word {
      "read" => Some(Permission::Read),
      "edit" => Some(Permission::Edit),
      "manage" => Some(Permission::Manage),
      "owner" => Some(Permission::Owner),
      _ => None,
    }
  }
}

/// A one-line text as it is kept: trimmed, its runs of white space one space, between `min` and `max`
/// characters; `what` names it in the refusal.
pub fn line(text: &str, what: &str, min: usize, max: usize) -> Result<String, ApiError> {
  if text.chars().any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r')) {
    return Err(ApiError::of("bad-request", format!("The {what} holds control characters.")));
  }
  let kept = text.split_whitespace().collect::<Vec<_>>().join(" ");
  let count = kept.chars().count();
  if count < min {
    return Err(ApiError::of("bad-request", format!("The {what} is empty.")));
  }
  if count > max {
    return Err(ApiError::of("bad-request", format!("The {what} is over {max} characters.")));
  }
  Ok(kept)
}

/// A text of lines as it is kept: its line ends made `\n`, its outer blank lines trimmed, at most `max`
/// characters, else `too-large`; `what` names it in the refusal.
pub fn lines(text: &str, what: &str, max: usize) -> Result<String, ApiError> {
  if text.chars().any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r')) {
    return Err(ApiError::of("bad-request", format!("The {what} holds control characters.")));
  }
  let kept = text.replace("\r\n", "\n").replace('\r', "\n");
  let kept = kept.trim_matches('\n').trim_end().to_owned();
  if kept.chars().count() > max {
    return Err(ApiError::of("too-large", format!("The {what} is over {max} characters.")));
  }
  Ok(kept)
}

/// What a change does to a field that may stand empty: none where it keeps it, else the value it leaves, none for
/// cleared.
pub fn given<T>(patch: &bmo_app_service::Patch<T>) -> Option<Option<&T>> {
  match patch {
    bmo_app_service::Patch::Keep => None,
    bmo_app_service::Patch::Clear => Some(None),
    bmo_app_service::Patch::Set(value) => Some(Some(value)),
  }
}
