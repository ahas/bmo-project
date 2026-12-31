//! What a request leaves for the beat (`docs/api.md`, 「The beat」): each step one row naming its project, what it
//! does and what it acts on, taken now by the request that left it and again by the beat until it holds. Every step
//! is idempotent, so taking one already done changes nothing.

use std::sync::Arc;
use std::time::Duration;

use rusqlite::params;

use crate::app::App;
use crate::error::ApiError;
use crate::model::now_ms;
use crate::store::Store;

/// The longest a failed step waits before it is tried again.
const BACKOFF_MOST_MS: i64 = 10 * 60 * 1000;

/// One step waiting.
#[derive(Clone, Debug)]
pub struct Step {
  pub project: String,
  pub step: String,
  pub subject: String,
  pub tries: i64,
}

impl Store {
  /// Leaves `step` on `subject` of `project` for the beat; one already waiting is due again now.
  pub fn wait(&self, project: &str, step: &str, subject: &str) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute(
          "INSERT INTO pending (project, step, subject, next_at) VALUES (?1, ?2, ?3, ?4)
           ON CONFLICT (project, step, subject) DO UPDATE SET next_at = ?4",
          params![project, step, subject, now_ms()],
        )
      })
      .map(drop)
  }

  /// Takes the step off: it holds.
  pub fn done(&self, project: &str, step: &str, subject: &str) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute(
          "DELETE FROM pending WHERE project = ?1 AND step = ?2 AND subject = ?3",
          params![project, step, subject],
        )
      })
      .map(drop)
  }

  /// Records a failed try and when to try again, later the more it has failed.
  fn failed(&self, step: &Step, why: &str) -> Result<(), ApiError> {
    let wait = (5_000_i64 << step.tries.min(10)).min(BACKOFF_MOST_MS);
    self
      .with(|db| {
        db.execute(
          "UPDATE pending SET tries = tries + 1, last_error = ?4, next_at = ?5
           WHERE project = ?1 AND step = ?2 AND subject = ?3",
          params![step.project, step.step, step.subject, why, now_ms() + wait],
        )
      })
      .map(drop)
  }

  /// The steps of `project` still waiting, by name.
  pub fn pending_steps(&self, project: &str) -> Result<Vec<String>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached("SELECT step FROM pending WHERE project = ?1")?;
      let rows = statement.query_map([project], |row| row.get(0))?;
      rows.collect()
    })
  }

  /// Takes off every step a deleted project left that acts on the project itself.
  pub fn forget_steps(&self, project: &str) -> Result<(), ApiError> {
    self
      .with(|db| db.execute("DELETE FROM pending WHERE project = ?1", [project]))
      .map(drop)
  }

  /// The steps due now, of `project` alone where one is named, oldest first.
  fn due(&self, project: Option<&str>, every: bool) -> Result<Vec<Step>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT project, step, subject, tries FROM pending
         WHERE (?1 IS NULL OR project = ?1) AND (?2 OR next_at <= ?3) ORDER BY id",
      )?;
      let rows = statement.query_map(params![project, every, now_ms()], |row| {
        Ok(Step {
          project: row.get(0)?,
          step: row.get(1)?,
          subject: row.get(2)?,
          tries: row.get(3)?,
        })
      })?;
      rows.collect()
    })
  }
}

/// Takes one step; an error says why it does not hold yet.
async fn take(app: &App, step: &Step) -> Result<(), String> {
  let project = step.project.as_str();
  let subject = step.subject.as_str();
  match step.step.as_str() {
    "room" => crate::room::make(app, project).await,
    "room-title" => crate::room::title(app, project).await,
    "room-archive" => crate::room::archive(app, project).await,
    "room-picture" => crate::room::picture(app, project).await,
    "unlist-room" => crate::room::unlist(app, project).await,
    "hold-room" => crate::room::hold(app, project).await,
    "hand-brief" => crate::room::send_brief(app, project).await,
    "scope-room" => crate::room::bind_scope(app, project).await,
    "pipelines-remove" => crate::owned::remove_all(app, project).await,
    "owner-record" => crate::owners::state(app, project).await,
    "owner-gone" => crate::owners::remove(app, project).await,
    "room-remove" => crate::room::remove_gone(app, subject).await,
    crate::supervisor_settings::REMOVAL => crate::supervisor_settings::remove(app, subject).await,
    "members" => crate::room::members(app, project).await,
    crate::own_supervisors::BRING => crate::own_supervisors::bring(app, project, subject).await,
    crate::own_supervisors::REMOVE => crate::own_supervisors::remove(app, subject).await,
    crate::own_supervisors::SETTLE => crate::own_supervisors::settle(app, project).await,
    "queue-pause" => crate::todos::queue(app, project, "paused").await,
    "queue-open" => crate::todos::queue(app, project, "open").await,
    crate::goals_carry::STEP => crate::goals_carry::carry(app, project).await,
    "queue-clear" => crate::todos::clear(app, project).await,
    "workers-off" => crate::workers::switch(app, project, false).await,
    "workers-on" => crate::workers::switch(app, project, true).await,
    "worker-remove" => crate::workers::remove(app, project, subject).await,
    "worker-copies" => crate::workers::copies(app, project).await,
    "approve" => crate::todos::approve(app, subject).await,
    "raise-left" => crate::todos::raise_left(app, project, subject).await,
    "routing-spread" => crate::routing::spread(app, project).await,
    "routing" => crate::routing::write(app, subject).await,
    other => Err(format!("no step is called {other}")),
  }
}

async fn take_all(app: &App, steps: Vec<Step>) {
  for step in steps {
    let ended = match take(app, &step).await {
      Ok(()) => app.store.done(&step.project, &step.step, &step.subject),
      Err(why) => app.store.failed(&step, &why),
    };
    if let Err(failed) = ended {
      eprintln!("bmo-project: a step of {} could not be recorded: {}", step.project, failed.error);
    }
    if step.step.starts_with("room") || step.step == "members" {
      app.events.publish("project.changed", &step.project, None);
    }
  }
}

/// Takes the account steps due now, which stand under no project: what a spread left, and what failed and is due
/// again.
async fn take_accounts(app: &App) {
  match app.store.due(Some(""), false) {
    Ok(steps) => take_all(app, steps).await,
    Err(failed) => eprintln!("bmo-project: the account steps could not be read: {}", failed.error),
  }
}

/// Takes every step `project` has waiting, whatever its next try said, then the account steps due: what a request
/// does after its write. A step one takes may leave others behind it, which are taken in the same run; a step is
/// tried once a run.
pub async fn run_project(app: &App, project: &str) {
  let mut tried: Vec<(String, String)> = Vec::new();
  loop {
    let steps = match app.store.due(Some(project), true) {
      Ok(steps) => steps,
      Err(failed) => {
        eprintln!("bmo-project: the steps of {project} could not be read: {}", failed.error);
        return;
      }
    };
    let fresh: Vec<Step> = steps
      .into_iter()
      .filter(|step| !tried.contains(&(step.step.clone(), step.subject.clone())))
      .collect();
    if fresh.is_empty() {
      break;
    }
    tried.extend(fresh.iter().map(|step| (step.step.clone(), step.subject.clone())));
    take_all(app, fresh).await;
  }
  take_accounts(app).await;
}

/// One beat: every step due — every step waiting, where `every` is true — and where `members` is true, what deleted
/// accounts left in the projects settled, every live project's record stated and members carried, their seats copied and routing lines written anew; where `sorting`
/// is true, every live project's queue sorted after the steps.
pub async fn beat(app: &App, members: bool, sorting: bool, every: bool) {
  if members {
    crate::departed::pass(app).await;
    match app.store.projects_in(None, false, None, None) {
      Ok(projects) => {
        for project in projects {
          if project.room.is_some() {
            let _ = app.store.wait(&project.id, "members", "");
          }
          let _ = app.store.wait(&project.id, "owner-record", "");
          let _ = app.store.wait(&project.id, "routing-spread", "");
          let _ = app.store.wait(&project.id, "worker-copies", "");
        }
      }
      Err(failed) => eprintln!("bmo-project: the projects could not be read: {}", failed.error),
    }
  }
  match app.store.due(None, every) {
    Ok(steps) => take_all(app, steps).await,
    Err(failed) => eprintln!("bmo-project: the steps could not be read: {}", failed.error),
  }
  take_accounts(app).await;
  if sorting {
    sort(app).await;
  }
}

/// Runs a sorting pass over every live project; one that fails is logged and taken again the next time.
async fn sort(app: &App) {
  match app.store.projects_in(None, false, None, None) {
    Ok(projects) => {
      for project in projects {
        if let Err(why) = crate::sorting::pass(app, &project).await {
          eprintln!("bmo-project: the queue of {} could not be sorted: {why}", project.id);
        }
      }
    }
    Err(failed) => eprintln!("bmo-project: the projects could not be read: {}", failed.error),
  }
}

/// Leaves every project's record to be stated, archived ones and those with no room among them, and every room to be
/// kept out of the console's room list, held by this unit and handed its brief, so what was made before any of these
/// stood as it does now, or what a unit did not take, gets it: each step holds once that unit takes it.
fn mark_standing(app: &App) {
  match app.store.every_project() {
    Ok(projects) => {
      for (project, has_room) in projects {
        let _ = app.store.wait(&project, "owner-record", "");
        if has_room {
          let _ = app.store.wait(&project, "unlist-room", "");
          let _ = app.store.wait(&project, "hold-room", "");
          let _ = app.store.wait(&project, "hand-brief", "");
        }
      }
    }
    Err(failed) => eprintln!("bmo-project: the projects could not be read: {}", failed.error),
  }
}

/// Runs the beat for as long as the service runs, what stands first left to be marked.
pub async fn run(app: Arc<App>) {
  mark_standing(&app);
  let every = Duration::from_secs(app.settings.beat.seconds.max(1));
  let members_every = app.settings.beat.members_seconds.max(1) as i64 * 1000;
  let mut members_at = 0_i64;
  let sorting_every = app.settings.beat.sorting_seconds.max(1) as i64 * 1000;
  let mut sorted_at = 0_i64;
  let mut ticks = tokio::time::interval(every);
  loop {
    ticks.tick().await;
    let now = now_ms();
    let members = now - members_at >= members_every;
    if members {
      members_at = now;
    }
    let sorting = now - sorted_at >= sorting_every;
    if sorting {
      sorted_at = now;
    }
    beat(&app, members, sorting, false).await;
  }
}

impl Store {
  /// Every project, archived ones among them, each with whether it has its room.
  pub fn every_project(&self) -> Result<Vec<(String, bool)>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached("SELECT id, room IS NOT NULL FROM projects")?;
      let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
      rows.collect()
    })
  }
}
