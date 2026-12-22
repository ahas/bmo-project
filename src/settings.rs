//! The settings (`docs/api.md`, 「Settings」): the defaults built in from `settings.toml`, then the
//! settings folder's `settings.toml` and `settings.local.toml` where they stand, then the environment.

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use config::{Config, Environment, File, FileFormat};
use serde::Deserialize;

/// The defaults, as the repository's own settings file states them.
const DEFAULTS: &str = include_str!("../settings.toml");
/// The settings file a deployment may give.
pub const SETTINGS_FILE: &str = "settings.toml";
/// The file a deployment overrides it with.
pub const LOCAL_SETTINGS_FILE: &str = "settings.local.toml";
/// The environment variable naming the settings folder.
pub const SETTINGS_FOLDER: &str = "BMO_PROJECT_SETTINGS";
/// What every environment variable that sets a key begins with.
pub const ENVIRONMENT_PREFIX: &str = "BMO_PROJECT";

/// Everything the service and its command are started with.
#[derive(Clone, Debug, Deserialize)]
pub struct Settings {
  pub server: Server,
  pub console: Console,
  pub store: Store,
  pub web: Unit,
  pub receiver: Unit,
  pub agency: Unit,
  pub job: Unit,
  pub brain: Unit,
  pub pipeline: Unit,
  pub research: Unit,
  /// The sources this deployment links from, by the name each one's console manifest gives it.
  #[serde(default)]
  pub sources: BTreeMap<String, Source>,
  pub project: Project,
  pub beat: Beat,
}

/// The HTTP server.
#[derive(Clone, Debug, Deserialize)]
pub struct Server {
  /// Where the service answers.
  pub listen: SocketAddr,
  /// The service token, taken beside each unit's own key; an empty one lets no caller in by it.
  pub token: String,
  /// The data root; the deployment's conventional one under the home where empty.
  pub data_root: PathBuf,
}

/// The console bundle and the console's credential.
#[derive(Clone, Debug, Deserialize)]
pub struct Console {
  /// The console's credential; an empty one reaches nothing.
  pub token: String,
  /// The bundle's built folder; a relative one is read from where the process starts.
  pub folder: PathBuf,
}

/// The store of the projects.
#[derive(Clone, Debug, Deserialize)]
pub struct Store {
  /// The SQLite file; a relative one is read under the data root's `project/` folder.
  pub path: PathBuf,
}

/// A unit this one calls: its address, empty leaving it uncalled, and the file holding the token it is called
/// with.
#[derive(Clone, Debug, Deserialize)]
pub struct Unit {
  pub address: String,
  /// A relative one is read under the data root's `env/` folder.
  pub token_file: PathBuf,
}

/// A source this deployment links from: where it answers and the kinds of its things a project links.
#[derive(Clone, Debug, Deserialize)]
pub struct Source {
  #[serde(default)]
  pub address: String,
  #[serde(default)]
  pub token_file: PathBuf,
  /// The source's own settings file, a relative one under the data root's `env/` folder, whose `[server] listen` and
  /// `[server] token` are read where no address is given, as the units' other callers find them. The base is that
  /// listening address with the source contract's path on it, since that is where a source answers the contract.
  #[serde(default)]
  pub settings: PathBuf,
  #[serde(default)]
  pub kinds: Vec<String>,
}

impl Source {
  /// The source as a unit this one calls.
  pub fn unit(&self) -> Unit {
    Unit {
      address: self.address.clone(),
      token_file: self.token_file.clone(),
    }
  }
}

/// The project's own limits.
#[derive(Clone, Debug, Deserialize)]
pub struct Project {
  /// The context's limit, in characters.
  pub max_context_chars: usize,
  /// The brief's limit, in characters.
  pub max_brief_chars: usize,
}

/// The beat's periods, in seconds.
#[derive(Clone, Debug, Deserialize)]
pub struct Beat {
  pub seconds: u64,
  pub members_seconds: u64,
}

impl Settings {
  /// The settings of this process: its settings folder, then its environment.
  pub fn load() -> Result<Self, String> {
    Self::read(&folder()?, None)
  }

  /// The settings read from `dir`, then from `environment` where it is given and from the process's own
  /// environment where it is not.
  pub fn read(dir: &Path, environment: Option<HashMap<String, String>>) -> Result<Self, String> {
    let environment = Environment::with_prefix(ENVIRONMENT_PREFIX)
      .prefix_separator("_")
      .separator("__")
      .try_parsing(true)
      .source(environment);

    let mut settings: Self = Config::builder()
      .add_source(File::from_str(DEFAULTS, FileFormat::Toml))
      .add_source(File::from(dir.join(SETTINGS_FILE)).format(FileFormat::Toml).required(false))
      .add_source(File::from(dir.join(LOCAL_SETTINGS_FILE)).format(FileFormat::Toml).required(false))
      .add_source(environment)
      .build()
      .and_then(Config::try_deserialize)
      .map_err(|why| format!("the settings could not be read: {why}"))?;
    settings.server.data_root = settled_data_root(&settings.server.data_root, std::env::var_os("HOME"))?;
    Ok(settings)
  }

  /// The data root: the settings', else the deployment's conventional one under the home, settled as the settings
  /// were read.
  pub fn data_root(&self) -> PathBuf {
    self.server.data_root.clone()
  }

  /// Where the store stands: the settings' path, a relative one under the data root's `project/` folder.
  pub fn store_path(&self) -> PathBuf {
    if self.store.path.is_absolute() {
      return self.store.path.clone();
    }
    self.data_root().join("project").join(&self.store.path)
  }

  /// Where a called unit's token stands: its file, a relative one under the data root's `env/` folder.
  pub fn token_path(&self, unit: &Unit) -> PathBuf {
    if unit.token_file.is_absolute() {
      return unit.token_file.clone();
    }
    self.data_root().join("env").join(&unit.token_file)
  }

  /// The service's own base address, as a caller on this machine reaches it.
  pub fn base_address(&self) -> String {
    let listen = self.server.listen;
    let host = if listen.ip().is_unspecified() {
      "127.0.0.1".to_owned()
    } else {
      listen.ip().to_string()
    };
    format!("http://{host}:{}", listen.port())
  }
}

/// The data root: the settings' where it names one, else the deployment's conventional one under `home`; why not,
/// where neither is given.
pub fn settled_data_root(configured: &Path, home: Option<std::ffi::OsString>) -> Result<PathBuf, String> {
  if !configured.as_os_str().is_empty() {
    return Ok(configured.to_path_buf());
  }
  match home.filter(|home| !home.is_empty()) {
    Some(home) => Ok(PathBuf::from(home).join(".local/share/bmo/data")),
    None => Err(
      "the data root is set nowhere: [server] data_root (BMO_PROJECT_SERVER__DATA_ROOT) is empty and HOME is not set"
        .to_owned(),
    ),
  }
}

/// The settings folder: the one the environment names, else the folder above the one holding the
/// binary, a deployment's root; why not, where neither is found.
fn folder() -> Result<PathBuf, String> {
  if let Some(named) = std::env::var_os(SETTINGS_FOLDER).filter(|named| !named.is_empty()) {
    return Ok(PathBuf::from(named));
  }
  std::env::current_exe()
    .ok()
    .and_then(|binary| Some(binary.parent()?.parent()?.to_path_buf()))
    .ok_or_else(|| format!("the settings folder is set nowhere: {SETTINGS_FOLDER} is not set and the binary's own folder is unknown"))
}
