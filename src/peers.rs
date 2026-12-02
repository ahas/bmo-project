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

/// A `KEY=VALUE` file's values, each line's key before its first `=` and its value verbatim after it.
fn env_file(path: &Path) -> BTreeMap<String, String> {
  std::fs::read_to_string(path)
    .map(|text| {
      text
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim().to_owned(), value.trim_end_matches('\r').to_owned()))
        .collect()
    })
    .unwrap_or_default()
}

fn toml_file(path: &Path) -> toml::Table {
  std::fs::read_to_string(path)
    .ok()
    .and_then(|text| text.parse().ok())
    .unwrap_or_default()
}

fn text(table: &toml::Table, section: Option<&str>, key: &str) -> Option<String> {
  let table = match section {
    Some(section) => table.get(section)?.as_table()?,
    None => table,
  };
  table.get(key)?.as_str().map(str::to_owned)
}

fn read_token(path: &Path) -> String {
  std::fs::read_to_string(path).map(|token| token.trim().to_owned()).unwrap_or_default()
}

/// A unit's address and token as the settings name them; the token read from its file.
fn named(settings: &Settings, unit: &Unit) -> Option<(String, String)> {
  (!unit.address.is_empty()).then(|| (address(&unit.address), read_token(&settings.token_path(unit))))
}

/// The path a source's three reads stand under on its own API (`docs/design.md`, 「Sources」).
const CONTRACT_PATH: &str = "/project-source";

/// A source: the base and token file the settings name, else the base its own settings file's `[server]` table
/// gives with the contract's path on it. A source named by its address is called at exactly that base.
pub fn source(settings: &Settings, source: &crate::settings::Source) -> (String, String) {
  if let Some(named) = named(settings, &source.unit()) {
    return named;
  }
  if source.settings.as_os_str().is_empty() {
    return (String::new(), String::new());
  }
  let path = if source.settings.is_absolute() {
    source.settings.clone()
  } else {
    settings.data_root().join("env").join(&source.settings)
  };
  let file = toml_file(&path);
  (
    text(&file, Some("server"), "listen")
      .map(|listen| format!("{}{CONTRACT_PATH}", address(&listen)))
      .unwrap_or_default(),
    text(&file, Some("server"), "token").unwrap_or_default(),
  )
}

/// bmo-web: the settings', else its own `env/web.toml`.
pub fn web(settings: &Settings) -> (String, String) {
  named(settings, &settings.web).unwrap_or_else(|| {
    let file = toml_file(&settings.data_root().join("env/web.toml"));
    (
      text(&file, Some("server"), "listen").map(|listen| address(&listen)).unwrap_or_default(),
      text(&file, Some("server"), "token").unwrap_or_default(),
    )
  })
}

/// The receiver: the settings', else its own `env/receiver.toml` and `env/receiver.token`.
pub fn receiver(settings: &Settings) -> (String, String) {
  named(settings, &settings.receiver).unwrap_or_else(|| {
    let root = settings.data_root();
    let file = toml_file(&root.join("env/receiver.toml"));
    (
      text(&file, None, "listen").map(|listen| address(&listen)).unwrap_or_default(),
      read_token(&root.join("env/receiver.token")),
    )
  })
}

/// Agency: the settings', else its own `env/agency.env`.
pub fn agency(settings: &Settings) -> (String, String) {
  named(settings, &settings.agency).unwrap_or_else(|| {
    let file = env_file(&settings.data_root().join("env/agency.env"));
    let port = file.get("AGENCY_CONTROL_PORT").map(String::as_str).unwrap_or(AGENCY_PORT);
    (
      address(&format!("127.0.0.1:{port}")),
      file.get("AGENCY_CONTROL_TOKEN").cloned().unwrap_or_default(),
    )
  })
}

/// bmo-job: the settings' address, else the one its own `env/bmo-job.toml` listens at; the token is always this
/// unit's own caller token, from the settings' file.
pub fn job(settings: &Settings) -> (String, String) {
  let token = read_token(&settings.token_path(&settings.job));
  if !settings.job.address.is_empty() {
    return (address(&settings.job.address), token);
  }
  let file = toml_file(&settings.data_root().join("env/bmo-job.toml"));
  (
    text(&file, Some("server"), "listen").map(|listen| address(&listen)).unwrap_or_default(),
    token,
  )
}
