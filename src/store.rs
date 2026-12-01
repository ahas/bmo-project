//! The store: one SQLite file holding the projects (`docs/design.md`, 「What a project is」). Its schema is
//! brought up by the steps below, each run once in order and counted in the file's own version.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::error::ApiError;

/// The schema's steps, in order; the store's version is how many of them it has taken.
const STEPS: [&str; 1] = [
  // The projects: their own words, who owns them, who else is in them, what they link and track, and the
  // keys of what stands up with them in other units.
  "CREATE TABLE projects (
     id TEXT PRIMARY KEY,
     name TEXT NOT NULL,
     description TEXT NOT NULL DEFAULT '',
     icon TEXT NOT NULL DEFAULT '',
     owner_account TEXT,
     owner_unit TEXT,
     company TEXT NOT NULL,
     made_by TEXT NOT NULL,
     room TEXT,
     goal_reached_at INTEGER,
     issue_count INTEGER NOT NULL DEFAULT 0,
     created_at INTEGER NOT NULL,
     changed_at INTEGER NOT NULL,
     archived_at INTEGER,
     CHECK ((owner_account IS NULL) <> (owner_unit IS NULL))
   );
   CREATE INDEX projects_changed ON projects (changed_at DESC, id DESC);
   CREATE INDEX projects_owner_account ON projects (owner_account);
   CREATE INDEX projects_owner_unit ON projects (owner_unit);

   CREATE TABLE members (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     account TEXT NOT NULL,
     permission TEXT NOT NULL CHECK (permission IN ('none', 'read', 'edit', 'manage', 'owner')),
     set_at INTEGER NOT NULL,
     PRIMARY KEY (project, account)
   );
   CREATE INDEX members_account ON members (account);

   CREATE TABLE joined_units (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     unit TEXT NOT NULL,
     permission TEXT NOT NULL CHECK (permission IN ('read', 'edit', 'manage')),
     joined_at INTEGER NOT NULL,
     PRIMARY KEY (project, unit)
   );
   CREATE INDEX joined_units_unit ON joined_units (unit);

   CREATE TABLE room_members (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     account TEXT NOT NULL,
     PRIMARY KEY (project, account)
   );

   CREATE TABLE context_versions (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     version INTEGER NOT NULL,
     text TEXT NOT NULL,
     written_by TEXT NOT NULL,
     written_at INTEGER NOT NULL,
     PRIMARY KEY (project, version)
   );

   CREATE TABLE goal_versions (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     version INTEGER NOT NULL,
     statement TEXT NOT NULL,
     conditions TEXT NOT NULL,
     written_by TEXT NOT NULL,
     written_at INTEGER NOT NULL,
     PRIMARY KEY (project, version)
   );

   CREATE TABLE short_goals (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     title TEXT NOT NULL,
     why TEXT NOT NULL DEFAULT '',
     due_at INTEGER,
     state TEXT NOT NULL CHECK (state IN ('active', 'reached', 'dropped')),
     position REAL NOT NULL,
     set_by TEXT NOT NULL,
     set_at INTEGER NOT NULL,
     changed_at INTEGER NOT NULL
   );
   CREATE INDEX short_goals_project ON short_goals (project, position);

   CREATE TABLE issues (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     number INTEGER NOT NULL,
     title TEXT NOT NULL,
     body TEXT NOT NULL DEFAULT '',
     state TEXT NOT NULL CHECK (state IN ('open', 'in-progress', 'resolved', 'closed')),
     severity TEXT NOT NULL CHECK (severity IN ('low', 'normal', 'high', 'critical')),
     labels TEXT NOT NULL DEFAULT '[]',
     raised_by TEXT NOT NULL,
     raised_at INTEGER NOT NULL,
     assignee TEXT,
     goal TEXT REFERENCES short_goals (id) ON DELETE SET NULL,
     changed_at INTEGER NOT NULL,
     UNIQUE (project, number)
   );

   CREATE TABLE comments (
     id TEXT PRIMARY KEY,
     issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
     body TEXT NOT NULL,
     by TEXT NOT NULL,
     at INTEGER NOT NULL
   );
   CREATE INDEX comments_issue ON comments (issue, at);

   CREATE TABLE sections (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     name TEXT NOT NULL,
     position REAL NOT NULL
   );
   CREATE INDEX sections_project ON sections (project, position);

   CREATE TABLE items (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     source TEXT NOT NULL,
     kind TEXT NOT NULL,
     ref TEXT NOT NULL,
     why TEXT NOT NULL DEFAULT '',
     section TEXT REFERENCES sections (id) ON DELETE SET NULL,
     position REAL NOT NULL,
     added_by TEXT NOT NULL,
     added_at INTEGER NOT NULL,
     UNIQUE (project, source, kind, ref)
   );

   CREATE TABLE issue_items (
     issue TEXT NOT NULL REFERENCES issues (id) ON DELETE CASCADE,
     item TEXT NOT NULL REFERENCES items (id) ON DELETE CASCADE,
     PRIMARY KEY (issue, item)
   );

   CREATE TABLE repositories (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     repository TEXT NOT NULL,
     added_by TEXT NOT NULL,
     added_at INTEGER NOT NULL,
     PRIMARY KEY (project, repository)
   );

   CREATE TABLE workers (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     agent TEXT NOT NULL,
     role TEXT NOT NULL,
     account TEXT NOT NULL,
     declared_at INTEGER NOT NULL,
     PRIMARY KEY (agent)
   );
   CREATE INDEX workers_project ON workers (project, account, role);

   -- What a request left for the beat to finish: one step, what it acts on, and when it is next tried. A
   -- step outlives its project where it removes what the project stood up elsewhere.
   CREATE TABLE pending (
     id INTEGER PRIMARY KEY,
     project TEXT NOT NULL,
     step TEXT NOT NULL,
     subject TEXT NOT NULL DEFAULT '',
     tries INTEGER NOT NULL DEFAULT 0,
     next_at INTEGER NOT NULL,
     last_error TEXT,
     UNIQUE (project, step, subject)
   );",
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
    self.with(version).map_err(|failed| failed.error)
  }

  /// Runs `work` on the store's one connection; a failure of the store is `failed`.
  pub fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, ApiError> {
    let connection =
      self.connection.lock().map_err(|_| ApiError::failed("The store's lock is poisoned."))?;
    work(&connection).map_err(|why| ApiError::failed(format!("The store failed: {why}")))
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
