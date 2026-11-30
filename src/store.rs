//! The store: one SQLite file holding the projects (`docs/design.md`, 「What a project is」). Its schema is
//! brought up by the steps below, each run once in order and counted in the file's own version.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

/// The schema's steps, in order; the store's version is how many of them it has taken.
const STEPS: [&str; 1] = [
  // The projects: their own words, who owns them, and what stands up with them in other units.
  "CREATE TABLE projects (
     id TEXT PRIMARY KEY,
     name TEXT NOT NULL,
     description TEXT NOT NULL DEFAULT '',
     icon TEXT NOT NULL DEFAULT '',
     owner_account TEXT,
     owner_unit TEXT,
     company TEXT NOT NULL,
     room TEXT,
     created_at INTEGER NOT NULL,
     changed_at INTEGER NOT NULL,
     archived_at INTEGER,
     CHECK ((owner_account IS NULL) <> (owner_unit IS NULL))
   );
   CREATE INDEX projects_changed ON projects (changed_at DESC, id DESC);",
];

/// The open store, shared by every route.
#[derive(Clone)]
pub struct Store {
  connection: Arc<Mutex<Connection>>,
}

impl Store {
  /// Opens the store at `path`, making its folder and bringing its schema up to the last step.
  pub fn open(path: &Path) -> Result<Self, String> {
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
      std::fs::create_dir_all(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    let mut connection = Connection::open(path).map_err(|why| format!("{}: {why}", path.display()))?;
    connection.pragma_update(None, "journal_mode", "WAL").map_err(|why| why.to_string())?;
    connection.pragma_update(None, "busy_timeout", 5000).map_err(|why| why.to_string())?;
    connection.pragma_update(None, "foreign_keys", true).map_err(|why| why.to_string())?;
    settle(&mut connection).map_err(|why| format!("{}: {why}", path.display()))?;
    Ok(Self {
      connection: Arc::new(Mutex::new(connection)),
    })
  }

  /// The schema step the store stands at.
  pub fn version(&self) -> Result<usize, String> {
    self.with(version)
  }

  fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    let connection = self.connection.lock().map_err(|_| "the store's lock is poisoned".to_owned())?;
    work(&connection).map_err(|why| format!("the store: {why}"))
  }
}

/// The schema step `connection` stands at.
fn version(connection: &Connection) -> rusqlite::Result<usize> {
  connection.pragma_query_value(None, "user_version", |row| row.get(0))
}

/// Takes every schema step the store has not taken, each in a transaction of its own with the version it
/// reaches; a store past the last step this build knows is refused.
fn settle(connection: &mut Connection) -> rusqlite::Result<()> {
  let reached = version(connection)?;
  if reached > STEPS.len() {
    return Err(rusqlite::Error::InvalidParameterName(format!(
      "the store stands at schema step {reached}, past the {} this build knows",
      STEPS.len()
    )));
  }
  for (index, step) in STEPS.iter().enumerate().skip(reached) {
    let transaction = connection.transaction()?;
    transaction.execute_batch(step)?;
    transaction.pragma_update(None, "user_version", index + 1)?;
    transaction.commit()?;
  }
  Ok(())
}
