//! The service as it runs: its settings and its store, shared by every route.

use std::sync::Arc;

use crate::settings::Settings;
use crate::store::Store;

/// The service's state, shared by every route.
pub struct App {
  pub settings: Settings,
  pub store: Store,
}

impl App {
  pub fn new(settings: Settings, store: Store) -> Arc<Self> {
    Arc::new(Self { settings, store })
  }
}
