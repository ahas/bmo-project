//! Where the units this one calls stand (`docs/api.md`, 「Settings」): the address and token the settings name for
//! each, else what the unit's own files under the data root say of it, as the other units find their peers. Nothing
//! read here is printed or kept past the service's start.

use std::collections::BTreeMap;
use std::path::Path;

use crate::settings::{Settings, Unit};

/// Agency's control port where its env file names none.
const AGENCY_PORT: &str = "3220";

/// An address as a caller reaches it: a bare `host:port` takes `http://`, and an unspecified host the loopback.
pub fn address(listen: &str) -> String {
  let listen = listen.trim().trim_end_matches('/');
  if listen.contains("://") {
    listen.to_owned()
  } else if let Some(port) = listen.strip_prefix("0.0.0.0:") {
    format!("http://127.0.0.1:{port}")
  } else {
    format!("http://{listen}")
  }
}

/// Where a peer is named by no setting and no file of its own: no address, no token, so it is not called.
pub(crate) fn unnamed() -> (String, String) {
  (String::new(), String::new())
}

/// The file's text, or none where no file stands there; why not, where one stands and cannot be read.
fn read_file(path: &Path) -> Result<Option<String>, String> {
  match std::fs::read_to_string(path) {
    Ok(text) => Ok(Some(text)),
    Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(why) => Err(format!("{} could not be read: {why}", path.display())),
  }
}

/// A `KEY=VALUE` file's values, each line's key before its first `=` and its value verbatim after it; none where no
/// file stands there.
fn env_file(path: &Path) -> Result<Option<BTreeMap<String, String>>, String> {
  Ok(read_file(path)?.map(|text| {
    text
      .lines()
      .filter_map(|line| line.split_once('='))
      .map(|(key, value)| (key.trim().to_owned(), value.trim_end_matches('\r').to_owned()))
      .collect()
  }))
}

/// A TOML file's table; none where no file stands there.
pub(crate) fn toml_file(path: &Path) -> Result<Option<toml::Table>, String> {
  read_file(path)?
    .map(|text| text.parse().map_err(|why| format!("{} does not read as TOML: {why}", path.display())))
    .transpose()
}

/// The string at `key` of the file's table, or of its `section`; why not, where the file holds none or an empty one.
fn text(table: &toml::Table, section: Option<&str>, key: &str, path: &Path) -> Result<String, String> {
  let shown = section.map_or_else(|| key.to_owned(), |section| format!("[{section}] {key}"));
  let table = match section {
    Some(section) => table.get(section).and_then(toml::Value::as_table),
    None => Some(table),
  };
  table
    .and_then(|table| table.get(key))
    .and_then(toml::Value::as_str)
    .map(str::trim)
    .filter(|value| !value.is_empty())
    .map(str::to_owned)
    .ok_or_else(|| format!("{shown} is not set in {}", path.display()))
}

/// The token a file holds; why not, where it cannot be read or holds none.
pub(crate) fn read_token(path: &Path) -> Result<String, String> {
  let text = std::fs::read_to_string(path)
    .map_err(|why| format!("the token file {} could not be read: {why}", path.display()))?;
  match text.trim() {
    "" => Err(format!("the token file {} is empty", path.display())),
    token => Ok(token.to_owned()),
  }
}

/// A unit's address and token as the settings name them; the token read from its file. None where the settings
/// name no address.
pub(crate) fn named(settings: &Settings, unit: &Unit) -> Result<Option<(String, String)>, String> {
  if unit.address.is_empty() {
    return Ok(None);
  }
  Ok(Some((address(&unit.address), read_token(&settings.token_path(unit))?)))
}

/// The path a source's three reads stand under on its own API (`docs/design.md`, 「Sources」).
const CONTRACT_PATH: &str = "/project-source";

/// A source: the base and token file the settings name, else the base its own settings file's `[server]` table
/// gives with the contract's path on it. A source named by its address is called at exactly that base. A source
/// named by neither is not named; one whose file holds no listening address or token is refused.
pub fn source(settings: &Settings, source: &crate::settings::Source) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &source.unit())? {
    return Ok(named);
  }
  if source.settings.as_os_str().is_empty() {
    return Ok(unnamed());
  }
  let path = if source.settings.is_absolute() {
    source.settings.clone()
  } else {
    settings.data_root().join("env").join(&source.settings)
  };
  let Some(file) = toml_file(&path)? else {
    return Ok(unnamed());
  };
  Ok((
    format!("{}{CONTRACT_PATH}", address(&text(&file, Some("server"), "listen", &path)?)),
    text(&file, Some("server"), "token", &path)?,
  ))
}

/// bmo-web: the settings', else its own `env/web.toml`.
pub fn web(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &settings.web)? {
    return Ok(named);
  }
  let path = settings.data_root().join("env/web.toml");
  let Some(file) = toml_file(&path)? else {
    return Ok(unnamed());
  };
  Ok((
    address(&text(&file, Some("server"), "listen", &path)?),
    text(&file, Some("server"), "token", &path)?,
  ))
}

/// The receiver: the settings', else its own `env/receiver.toml` and `env/receiver.token`.
pub fn receiver(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &settings.receiver)? {
    return Ok(named);
  }
  let root = settings.data_root();
  let path = root.join("env/receiver.toml");
  let Some(file) = toml_file(&path)? else {
    return Ok(unnamed());
  };
  Ok((
    address(&text(&file, None, "listen", &path)?),
    read_token(&root.join("env/receiver.token"))?,
  ))
}

/// Agency: the settings', else its own `env/agency.env`.
pub fn agency(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &settings.agency)? {
    return Ok(named);
  }
  let path = settings.data_root().join("env/agency.env");
  let Some(file) = env_file(&path)? else {
    return Ok(unnamed());
  };
  let port = file.get("AGENCY_CONTROL_PORT").map(String::as_str).unwrap_or(AGENCY_PORT);
  let token = file
    .get("AGENCY_CONTROL_TOKEN")
    .filter(|token| !token.is_empty())
    .ok_or_else(|| format!("AGENCY_CONTROL_TOKEN is not set in {}", path.display()))?;
  Ok((address(&format!("127.0.0.1:{port}")), token.clone()))
}

/// bmo-pipeline: the settings', else the port its own `env/pipeline.env` names, called with the control token of
/// agency's `env/agency.env`, or with none where that file does not stand.
pub fn pipeline(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &settings.pipeline)? {
    return Ok(named);
  }
  let root = settings.data_root();
  let path = root.join("env/pipeline.env");
  let Some(file) = env_file(&path)? else {
    return Ok(unnamed());
  };
  let port = file
    .get("AGENCY_PIPELINE_PORT")
    .filter(|port| !port.is_empty())
    .ok_or_else(|| format!("AGENCY_PIPELINE_PORT is not set in {}", path.display()))?;
  let agency = root.join("env/agency.env");
  let token = match env_file(&agency)? {
    Some(file) => file
      .get("AGENCY_CONTROL_TOKEN")
      .filter(|token| !token.is_empty())
      .cloned()
      .ok_or_else(|| format!("AGENCY_CONTROL_TOKEN is not set in {}", agency.display()))?,
    None => String::new(),
  };
  Ok((address(&format!("127.0.0.1:{port}")), token))
}

/// The brain: the settings', else its own `env/brain.env`.
pub fn brain(settings: &Settings) -> Result<(String, String), String> {
  if let Some(named) = named(settings, &settings.brain)? {
    return Ok(named);
  }
  let path = settings.data_root().join("env/brain.env");
  let Some(file) = env_file(&path)? else {
    return Ok(unnamed());
  };
  let value = |key: &str| {
    file
      .get(key)
      .filter(|value| !value.is_empty())
      .ok_or_else(|| format!("{key} is not set in {}", path.display()))
  };
  Ok((address(value("BRAIN_ADDRESS")?), value("BRAIN_TOKEN")?.clone()))
}

/// bmo-job: the settings' address, else the one its own `env/bmo-job.toml` listens at; the token is always this
/// unit's own caller token, from the settings' file.
pub fn job(settings: &Settings) -> Result<(String, String), String> {
  let token = settings.token_path(&settings.job);
  if !settings.job.address.is_empty() {
    return Ok((address(&settings.job.address), read_token(&token)?));
  }
  let path = settings.data_root().join("env/bmo-job.toml");
  let Some(file) = toml_file(&path)? else {
    return Ok(unnamed());
  };
  Ok((address(&text(&file, Some("server"), "listen", &path)?), read_token(&token)?))
}
