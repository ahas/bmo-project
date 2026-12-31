//! The service as it runs: its settings, its store, the units it calls and the events it publishes, shared by
//! every route and the beat.

use std::collections::HashSet;
use std::sync::{Arc, PoisonError};

use bmo_app_attach::Account;
use tokio::sync::Mutex;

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
  /// The account service for what attaches; none where no account service is named.
  pub account: Option<Account>,
  /// The unit's own key, empty where the data root holds none.
  pub key: String,
  /// Held while a project's owner record is read and sent.
  pub stating: Mutex<()>,
  /// Held while an entry left to be raised is looked for in the queue and raised.
  pub raising: Mutex<()>,
  /// Held while a project's goals are carried to bmo-job, and while a deleted project's are removed there.
  pub carrying: Mutex<()>,
  /// The lines already said of what stands until someone changes it.
  said: std::sync::Mutex<HashSet<String>>,
}

impl App {
  /// The service over its settings and store; why not, where a unit the settings name cannot be found or called.
  pub fn new(settings: Settings, store: Store) -> Result<Arc<Self>, String> {
    let reached = |name: &'static str, found: Result<(String, String), String>| {
      let (address, token) = found?;
      Upstream::at(name, &address, &token)
    };
    let key = crate::declared::own_key(&settings).ok();
    let (web_address, web_token) = crate::peers::web(&settings)?;
    let account = (!web_address.is_empty())
      .then(|| Account::new(&web_address, &web_token, key.as_deref().unwrap_or_default()));
    let web = Upstream::at("bmo-web", &web_address, &web_token)?.beside(key.clone());
    let receiver = reached("the receiver", crate::peers::receiver(&settings))?.under(key.clone());
    let agency = reached("agency", crate::peers::agency(&settings))?.under(key.clone());
    let job = reached("bmo-job", crate::peers::job(&settings))?.under(key.clone());
    let brain = reached("the brain", crate::peers::brain(&settings))?;
    let pipeline = reached("bmo-pipeline", crate::peers::pipeline(&settings))?.under(key.clone());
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
      account,
      key: key.unwrap_or_default(),
      stating: Mutex::new(()),
      raising: Mutex::new(()),
      carrying: Mutex::new(()),
      said: std::sync::Mutex::default(),
    }))
  }

  /// Logs `line` the first time it is said while this process runs.
  pub fn say_once(&self, line: String) {
    let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
    if !said.contains(&line) {
      eprintln!("bmo-project: {line}");
      said.insert(line);
    }
  }

  /// bmo-web as one request reads it.
  pub fn directory(&self) -> Directory {
    Directory::new(self.web.clone())
  }
}
