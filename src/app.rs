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
  pub brain: Upstream,
  pub pipeline: Upstream,
  pub research: Upstream,
  /// The sources this deployment links from, by name.
  pub sources: BTreeMap<String, Upstream>,
}

impl App {
  /// The service over its settings and store; why not, where a unit the settings name cannot be found or called.
  pub fn new(settings: Settings, store: Store) -> Result<Arc<Self>, String> {
    let reached = |name: &'static str, found: Result<(String, String), String>| {
      let (address, token) = found?;
      Upstream::at(name, &address, &token)
    };
    let key = crate::declared::own_key(&settings).ok();
    let web = reached("bmo-web", crate::peers::web(&settings))?.beside(key.clone());
    let receiver = reached("the receiver", crate::peers::receiver(&settings))?.under(key.clone());
    let agency = reached("agency", crate::peers::agency(&settings))?.under(key.clone());
    let job = reached("bmo-job", crate::peers::job(&settings))?.under(key.clone());
    let brain = reached("the brain", crate::peers::brain(&settings))?;
    let pipeline = reached("bmo-pipeline", crate::peers::pipeline(&settings))?.under(key.clone());
    let research = reached("bmo-research", crate::research::found(&settings))?.under(key.clone());
    let sources = settings
      .sources
      .iter()
      .map(|(name, source)| {
        let (address, token) =
          crate::peers::source(&settings, source).map_err(|why| format!("the source {name}: {why}"))?;
        Ok((name.clone(), Upstream::at("a source", &address, &token)?.under(key.clone())))
      })
      .collect::<Result<_, String>>()?;
    Ok(Arc::new(Self {
      settings,
      store,
      events: Events::new(),
      web,
      receiver,
      agency,
      job,
      brain,
      pipeline,
      research,
      sources,
    }))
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
