//! The service as it runs: its settings, its store, the units it calls and the events it publishes, shared by
//! every route and the beat.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::directory::Directory;
use crate::events::Events;
use crate::settings::Settings;
use crate::store::Store;
use crate::upstream::Upstream;

/// The service's state, shared by every route.
pub struct App {
  pub settings: Settings,
  pub store: Store,
  pub events: Events,
  pub web: Upstream,
  pub receiver: Upstream,
  pub agency: Upstream,
  pub job: Upstream,
  /// The sources this deployment links from, by name.
  pub sources: BTreeMap<String, Upstream>,
}

impl App {
  pub fn new(settings: Settings, store: Store) -> Arc<Self> {
    let reached =
      |name: &'static str, (address, token): (String, String)| Upstream::at(name, &address, &token);
    let web = reached("bmo-web", crate::peers::web(&settings));
    let receiver = reached("the receiver", crate::peers::receiver(&settings));
    let agency = reached("agency", crate::peers::agency(&settings));
    let job = reached("bmo-job", crate::peers::job(&settings));
    let sources = settings
      .sources
      .iter()
      .map(|(name, source)| {
        let (address, token) = crate::peers::source(&settings, source);
        (name.clone(), Upstream::at("a source", &address, &token))
      })
      .collect();
    Arc::new(Self {
      settings,
      store,
      events: Events::new(),
      web,
      receiver,
      agency,
      job,
      sources,
    })
  }

  /// A stream of the changes published from now on.
  pub fn subscribe_events(&self) -> tokio::sync::broadcast::Receiver<crate::events::Event> {
    self.events.subscribe()
  }

  /// bmo-web as one request reads it.
  pub fn directory(&self) -> Directory {
    Directory::new(self.web.clone())
  }
}
