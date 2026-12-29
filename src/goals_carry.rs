//! The goals a project kept in this store, carried to bmo-job (`docs/api.md`, 「The beat」): each one written there
//! whole under its own id and read back. The rows stay where they are, and nothing reads them once carried.

use reqwest::Method;
use serde::{Deserialize, Serialize};

use crate::access::Answer;
use crate::app::App;
use crate::error::ApiError;
use crate::projects::scope_of;
use crate::store::Store;

/// The step a project holding goals is left under until bmo-job holds them all.
pub const STEP: &str = "goals-carry";

/// A goal whole, as bmo-job is sent it and as it is read back.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Whole {
  scope: String,
  title: String,
  why: String,
  due_at: Option<i64>,
  state: String,
  position: f64,
  repositories: Vec<String>,
  set_by: String,
  set_at: i64,
  changed_at: i64,
}

impl Store {
  /// The goals of `project` as this store last held them, each with its id.
  fn goals_to_carry(&self, project: &str) -> Result<Vec<(String, Whole)>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT g.id, g.title, g.why, g.due_at, g.state, g.position, g.set_by, g.set_at, g.changed_at,
           (SELECT json_group_array(repository) FROM
             (SELECT repository FROM goal_repositories WHERE goal = g.id ORDER BY repository))
         FROM goals g WHERE g.project = ?1 ORDER BY g.position, g.id",
      )?;
      let rows = statement.query_map([project], |row| {
        let goal = Whole {
          scope: scope_of(project),
          title: row.get(1)?,
          why: row.get(2)?,
          due_at: row.get(3)?,
          state: row.get(4)?,
          position: row.get(5)?,
          set_by: row.get(6)?,
          set_at: row.get(7)?,
          changed_at: row.get(8)?,
          repositories: crate::store::json_column(row, 9, "goal_repositories.repository")?,
        };
        Ok((row.get(0)?, goal))
      })?;
      rows.collect()
    })
  }

  fn carry_waits(&self, project: &str) -> Result<bool, ApiError> {
    Ok(self.pending_steps(project)?.iter().any(|step| step == STEP))
  }
}

/// Carries the goals of `project` where they still wait; done only once every one reads back as it was sent.
pub async fn carry(app: &App, project: &str) -> Result<(), String> {
  if !app.store.carry_waits(project)? {
    return Ok(());
  }
  // One carry at a time, asked again inside: a late one would write old words over an edit made since.
  let _one_at_a_time = app.carrying.lock().await;
  if !app.store.carry_waits(project)? {
    return Ok(());
  }
  for (id, goal) in app.store.goals_to_carry(project)? {
    let path = format!("/goals/{id}");
    app.job.send(Method::PUT, &path, &goal).await?;
    let back: Whole = serde_json::from_value(app.job.get(&path).await?)
      .map_err(|why| format!("bmo-job's goal {id} does not read: {why}"))?;
    if back != goal {
      return Err(format!("bmo-job holds the goal {id} otherwise than it was sent"));
    }
  }
  Ok(app.store.done(project, STEP, "")?)
}

/// As `carry`, for a request about to read or write the project's goals, which is refused until they are carried.
pub(crate) async fn ensure(app: &App, project: &str) -> Answer<()> {
  carry(app, project).await.map_err(|why| ApiError::of("unreachable", why))
}
