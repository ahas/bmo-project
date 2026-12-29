//! The store: one SQLite file holding the projects (`docs/design.md`, 「What a project is」). Its schema is
//! brought up by the steps below, each run once in order and counted in the file's own version.

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::error::ApiError;

/// The schema's steps, in order; the store's version is how many of them it has taken. A test of what a step moves
/// brings a store up to the step before it and writes the records that step meets.
pub const STEPS: [&str; 18] = [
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

  // One kind of goal (docs/design.md, 「Goals」): the short-term goal becomes it and keeps its ids, so the TODO
  // items that name it in bmo-job still name it here. The project goal's words go into the context it worked
  // towards, and its own record and reached mark go with it.
  //
  // Renaming the goal table first lets the issue that names a goal follow it by its own name; the table is then
  // built again for its states, and the issue links are laid back from a copy, since dropping a parent takes the
  // links with it.
  "ALTER TABLE short_goals RENAME TO goals;
   CREATE TABLE issue_goal_backup AS SELECT id, goal FROM issues WHERE goal IS NOT NULL;

   CREATE TABLE goals_new (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     title TEXT NOT NULL,
     why TEXT NOT NULL DEFAULT '',
     due_at INTEGER,
     state TEXT NOT NULL CHECK (state IN ('planned', 'active', 'done')),
     position REAL NOT NULL,
     set_by TEXT NOT NULL,
     set_at INTEGER NOT NULL,
     changed_at INTEGER NOT NULL
   );
   INSERT INTO goals_new (id, project, title, why, due_at, state, position, set_by, set_at, changed_at)
     SELECT id, project, title, why, due_at,
            CASE state WHEN 'reached' THEN 'done' ELSE 'active' END,
            position, set_by, set_at, changed_at
       FROM goals WHERE state <> 'dropped';
   DROP TABLE goals;
   ALTER TABLE goals_new RENAME TO goals;
   CREATE INDEX goals_project ON goals (project, position);

   CREATE TABLE goal_repositories (
     goal TEXT NOT NULL REFERENCES goals (id) ON DELETE CASCADE,
     repository TEXT NOT NULL,
     PRIMARY KEY (goal, repository)
   );

   UPDATE issues
      SET goal = (SELECT b.goal FROM issue_goal_backup b WHERE b.id = issues.id)
    WHERE EXISTS (SELECT 1 FROM issue_goal_backup b
                    JOIN goals g ON g.id = b.goal
                   WHERE b.id = issues.id);
   DROP TABLE issue_goal_backup;

   -- The last words of each project goal, with its conditions under them, stand at the end of the project's
   -- context from the version this step writes.
   INSERT INTO context_versions (project, version, text, written_by, written_at)
     SELECT standing.project,
            COALESCE((SELECT MAX(c.version) FROM context_versions c WHERE c.project = standing.project), 0) + 1,
            TRIM(
              COALESCE((SELECT c.text FROM context_versions c
                         WHERE c.project = standing.project ORDER BY c.version DESC LIMIT 1), '')
              || char(10, 10) || standing.statement
              || COALESCE((SELECT char(10) || group_concat('- ' || line.value, char(10))
                             FROM json_each(standing.conditions) AS line), ''),
              char(10, 32)),
            standing.written_by,
            standing.written_at
       FROM (SELECT project, statement, conditions, written_by, written_at
               FROM goal_versions
              WHERE version IN (SELECT MAX(version) FROM goal_versions GROUP BY project)) standing
      WHERE standing.statement <> '';
   DROP TABLE goal_versions;
   ALTER TABLE projects DROP COLUMN goal_reached_at;",

  // The projects each account's standing routing set names (docs/design.md, 「Routing rules」). A row outlives its
  // project, so the set of a deleted one is still written anew.
  "CREATE TABLE routed (
     account TEXT NOT NULL,
     project TEXT NOT NULL,
     PRIMARY KEY (account, project)
   );
   CREATE INDEX routed_project ON routed (project);",

  // A project's picture, apart from its row so no list reads the bytes; the row keeps when it was last put.
  "ALTER TABLE projects ADD COLUMN picture_at INTEGER;
   CREATE TABLE project_pictures (
     project TEXT PRIMARY KEY REFERENCES projects (id) ON DELETE CASCADE,
     kind TEXT NOT NULL,
     bytes BLOB NOT NULL
   );",

  // A project's face colour. A project made before takes the tone the console draws its room's face in, the room's
  // number over the eight tones, so no room's head changes colour; one with no room yet takes any.
  "ALTER TABLE projects ADD COLUMN color TEXT NOT NULL DEFAULT '';
   UPDATE projects SET color =
     CASE abs(COALESCE(CAST(room AS INTEGER), random()) % 8)
       WHEN 0 THEN 'red' WHEN 1 THEN 'orange' WHEN 2 THEN 'amber' WHEN 3 THEN 'emerald'
       WHEN 4 THEN 'teal' WHEN 5 THEN 'sky' WHEN 6 THEN 'violet' ELSE 'pink' END;",

  // The project's tags (docs/design.md, 「Tags」), and the marks they leave on what keeps no tag of its own.
  "CREATE TABLE tags (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     name TEXT NOT NULL,
     description TEXT NOT NULL DEFAULT '',
     color TEXT NOT NULL,
     position REAL NOT NULL
   );
   CREATE INDEX tags_project ON tags (project, position);

   CREATE TABLE tag_marks (
     tag TEXT NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
     kind TEXT NOT NULL CHECK (kind IN ('issue', 'job')),
     ref TEXT NOT NULL,
     PRIMARY KEY (tag, kind, ref)
   );
   CREATE INDEX tag_marks_ref ON tag_marks (kind, ref);",

  // The global seat a worker is a copy of, none where its member declared it.
  "ALTER TABLE workers ADD COLUMN copied_from TEXT;",

  // The project's checklist (docs/design.md, 「What a project is」).
  "CREATE TABLE checklist (
     id TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     text TEXT NOT NULL,
     done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
     goal TEXT REFERENCES goals (id) ON DELETE SET NULL,
     position REAL NOT NULL,
     made_by TEXT NOT NULL,
     made_at INTEGER NOT NULL,
     changed_at INTEGER NOT NULL
   );
   CREATE INDEX checklist_project ON checklist (project, position);",

  // What a copy's switch stood at before its project was archived: `follow`, `on` or `off`, empty while the project
  // is not archived (docs/design.md, 「What a project carries」).
  "ALTER TABLE workers ADD COLUMN before_archive TEXT;",

  // Every room made before its project's scope was bound to it in bmo-job is left for the beat to bind.
  "INSERT OR IGNORE INTO pending (project, step, subject, next_at)
     SELECT id, 'scope-room', '', 0 FROM projects WHERE room IS NOT NULL;",

  // A project's presets are no longer this unit's to pair or remove: whoever keeps them follows the owner records,
  // so a removal still waiting becomes the deletion of the project's record.
  "INSERT OR IGNORE INTO pending (project, step, subject, next_at)
     SELECT project, 'owner-gone', '', 0 FROM pending WHERE step = 'presets-remove';
   DELETE FROM pending WHERE step IN ('preset-room', 'presets-remove');",

  // The TODO items a project's room has been told stand under no goal, by number alone (docs/api.md, 「Items
  // standing unsorted」).
  "CREATE TABLE sorting_told (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     item TEXT NOT NULL,
     PRIMARY KEY (project, item)
   );",

  // What each reader marks on a project for themselves (docs/api.md, 「Projects」).
  "CREATE TABLE reader_marks (
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     account TEXT NOT NULL,
     pinned INTEGER NOT NULL,
     hidden INTEGER NOT NULL,
     PRIMARY KEY (project, account)
   );
   CREATE INDEX reader_marks_account ON reader_marks (account);",

  // The supervisors a project alone holds, by the names agency keeps them under; `resting` while one is turned off
  // because its maker left the project (docs/design.md, 「What a project carries」).
  "CREATE TABLE own_supervisors (
     supervisor TEXT PRIMARY KEY,
     project TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
     account TEXT NOT NULL,
     made_at INTEGER NOT NULL,
     resting INTEGER NOT NULL DEFAULT 0 CHECK (resting IN (0, 1))
   );
   CREATE INDEX own_supervisors_project ON own_supervisors (project);",

  // The place each reader keeps a pinned project in, smaller standing higher; the pins standing already start
  // newest changed first.
  "ALTER TABLE reader_marks ADD COLUMN position REAL;
   UPDATE reader_marks SET position = ranked.position
     FROM (SELECT reader_marks.project, reader_marks.account,
                  ROW_NUMBER() OVER (PARTITION BY reader_marks.account
                                     ORDER BY projects.changed_at DESC, projects.id) AS position
             FROM reader_marks JOIN projects ON projects.id = reader_marks.project
            WHERE reader_marks.pinned) AS ranked
    WHERE reader_marks.project = ranked.project AND reader_marks.account = ranked.account;",

  // The checklist and the issues are no longer kinds of their own: each entry is left for the beat to raise as a
  // TODO item (docs/api.md, 「The beat」), all it held in the step's subject, and their tables go with them. Only
  // agency's jobs keep their tags here.
  "INSERT INTO pending (project, step, subject, next_at)
     SELECT project, 'raise-left', json_object(
              'from', 'checklist:' || id,
              'title', text,
              'goal', goal,
              'ended', json(CASE WHEN done THEN 'true' ELSE 'false' END),
              'by', made_by,
              'tags', json('[]'),
              'background', 'Moved from the project''s checklist.' || char(10, 10) || text), 0
       FROM checklist ORDER BY project, position, id;

   INSERT INTO pending (project, step, subject, next_at)
     SELECT i.project, 'raise-left', json_object(
              'from', 'issue:' || i.id,
              'title', i.title,
              'goal', i.goal,
              'ended', json(CASE WHEN i.state IN ('resolved', 'closed') THEN 'true' ELSE 'false' END),
              'by', i.raised_by,
              'tags', json((SELECT json_group_array(tag) FROM
                             (SELECT tag FROM tag_marks WHERE kind = 'issue' AND ref = i.id ORDER BY rowid))),
              'background', 'Moved from issue #' || i.number || ' of the project.' || char(10, 10)
                || '- State: ' || i.state || char(10) || '- Severity: ' || i.severity
                || COALESCE(char(10) || '- Labels: ' || (SELECT group_concat(value, ', ') FROM json_each(i.labels)), '')
                || COALESCE(char(10) || '- Assignee: ' || i.assignee, '')
                || COALESCE(char(10) || '- Linked items: ' ||
                     (SELECT group_concat(t.source || ' ' || t.kind || ' ' || t.ref, ', ')
                        FROM issue_items l JOIN items t ON t.id = l.item WHERE l.issue = i.id), '')
                || COALESCE(char(10, 10) || NULLIF(i.body, ''), '')
                || COALESCE(char(10, 10) || 'Comments:' || char(10) ||
                     (SELECT group_concat('- ' || c.by || ' (' || c.at || '): ' || c.body, char(10))
                        FROM (SELECT by, at, body FROM comments WHERE issue = i.id ORDER BY at, id) AS c), '')), 0
       FROM issues i ORDER BY i.project, i.number;

   CREATE TABLE job_tags (
     tag TEXT NOT NULL REFERENCES tags (id) ON DELETE CASCADE,
     job TEXT NOT NULL,
     PRIMARY KEY (tag, job)
   );
   CREATE INDEX job_tags_job ON job_tags (job);
   INSERT INTO job_tags (tag, job) SELECT tag, ref FROM tag_marks WHERE kind = 'job' ORDER BY rowid;

   DROP TABLE tag_marks;
   DROP TABLE issue_items;
   DROP TABLE comments;
   DROP TABLE issues;
   DROP TABLE checklist;
   ALTER TABLE projects DROP COLUMN issue_count;",

  // Every room made before a project's picture was its room's is left for the beat to hand it, or to be left
  // without one.
  "INSERT OR IGNORE INTO pending (project, step, subject, next_at)
     SELECT id, 'room-picture', '', 0 FROM projects WHERE room IS NOT NULL;",
  // The goals are bmo-job's from here: each project holding any is left for the beat to carry them there
  // (docs/api.md, 「The beat」). Their rows stay as they were.
  "INSERT OR IGNORE INTO pending (project, step, subject, next_at)
     SELECT DISTINCT project, 'goals-carry', '', 0 FROM goals;",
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

  /// The position after every row of `table` in `project`, where a fresh row of it stands. `table` is one of this
  /// store's own tables, named whole by its caller and never by a word a request brought.
  pub fn next_position(&self, table: &str, project: &str) -> Result<f64, ApiError> {
    self
      .with(|db| {
        db.query_row(
          &format!("SELECT COALESCE(MAX(position), 0) FROM {table} WHERE project = ?1"),
          [project],
          |row| row.get::<_, f64>(0),
        )
      })
      .map(|last| last + 1.0)
  }

  /// How many projects name the room.
  pub fn room_held(&self, room: i64) -> Result<i64, ApiError> {
    self.with(|connection| {
      connection.query_row(
        "SELECT COUNT(*) FROM projects WHERE CAST(room AS TEXT) = ?1",
        [room.to_string()],
        |row| row.get(0),
      )
    })
  }

  /// Runs `work` on the store's one connection; a failure of the store is `failed`.
  pub fn with<T>(&self, work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, ApiError> {
    let connection =
      self.connection.lock().map_err(|_| ApiError::failed("The store's lock is poisoned."))?;
    work(&connection).map_err(|why| ApiError::failed(format!("The store failed: {why}")))
  }
}

/// The JSON the column at `index` holds, read as `T`; a value that does not read fails the row, naming the column and
/// the value.
pub fn json_column<T: serde::de::DeserializeOwned>(
  row: &rusqlite::Row<'_>,
  index: usize,
  column: &str,
) -> rusqlite::Result<T> {
  let text: String = row.get(index)?;
  serde_json::from_str(&text).map_err(|why| {
    rusqlite::Error::FromSqlConversionFailure(
      index,
      rusqlite::types::Type::Text,
      format!("{column} holds {text:?}, which does not read: {why}").into(),
    )
  })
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
