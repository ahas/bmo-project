//! The workers of a project (`docs/api.md`, 「Workers」): role agents of agency's placed in its queue, each one its
//! member declared or a copy of a global seat of theirs, made through agency's own routes as that member, whose keys
//! and owners alone this unit keeps. Taking a declared one off, its member leaving or the project going removes it
//! from agency; archiving switches it off and a restore on.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use reqwest::Method;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Answer, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::model::{Permission, now_ms};
use crate::projects::{AccountQuery, Page, open, queue_of};

/// The place of the seats a person holds outside any project (agency `docs/role-agents.md`, 「The place a seat
/// belongs to」).
const GLOBAL_PLACE: &str = "todo";

/// One worker of a project.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Worker {
  pub agent: String,
  pub role: String,
  pub account: String,
  /// The global seat this one is a copy of, or none where its member declared it.
  #[serde(rename = "copiedFrom")]
  pub copied_from: Option<String>,
}

impl crate::store::Store {
  pub fn workers_of(&self, project: &str) -> Result<Vec<Worker>, ApiError> {
    self.with(|db| {
      let mut statement = db.prepare_cached(
        "SELECT agent, role, account, copied_from FROM workers WHERE project = ?1 ORDER BY account, role, agent",
      )?;
      let rows = statement.query_map([project], |row| {
        Ok(Worker {
          agent: row.get(0)?,
          role: row.get(1)?,
          account: row.get(2)?,
          copied_from: row.get(3)?,
        })
      })?;
      rows.collect()
    })
  }

  /// The worker `account` declared in `project` for `role`, the first by its key where several stand; a copy is
  /// never one.
  pub fn worker_for(&self, project: &str, account: &str, role: &str) -> Result<Option<String>, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT agent FROM workers
         WHERE project = ?1 AND account = ?2 AND role = ?3 AND copied_from IS NULL ORDER BY agent LIMIT 1",
        [project, account, role],
        |row| row.get(0),
      )
      .optional()
    })
  }

  fn worker(&self, agent: &str) -> Result<Option<(String, Worker)>, ApiError> {
    self.with(|db| {
      db.query_row(
        "SELECT project, agent, role, account, copied_from FROM workers WHERE agent = ?1",
        [agent],
        |row| {
          Ok((
            row.get(0)?,
            Worker {
              agent: row.get(1)?,
              role: row.get(2)?,
              account: row.get(3)?,
              copied_from: row.get(4)?,
            },
          ))
        },
      )
      .optional()
    })
  }
}

/// The role agent `name` as agency holds it, or none where it holds none.
async fn agent(app: &App, name: &str) -> Result<Option<Value>, crate::upstream::Failed> {
  let found = app.agency.get("/role-agents").await?;
  Ok(
    found["items"]
      .as_array()
      .into_iter()
      .flatten()
      .find(|agent| agent["name"].as_str() == Some(name))
      .cloned(),
  )
}

#[derive(Debug, Default, Deserialize)]
pub struct WorkersQuery {
  pub account: Option<String>,
  /// The member whose workers alone are read.
  pub member: Option<String>,
}

/// `GET /projects/{projectId}/workers`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<WorkersQuery>,
) -> Answer<Json<Page<ShownWorker>>> {
  let caller = open(&app, &headers, query.account.as_deref(), &id).await?.caller;
  let items = shown(&app, &id)
    .await?
    .into_iter()
    .filter(|one| query.member.as_deref().is_none_or(|member| one.worker.account == member))
    .map(|one| ShownWorker {
      mine: one.worker.account == caller.account,
      ..one
    })
    .collect();
  Ok(Json(Page { items, more: false }))
}

/// Every worker standing in the project, as agency shows it; `mine` is left false for the reader's own list to set.
pub(crate) async fn shown(app: &App, project: &str) -> Answer<Vec<ShownWorker>> {
  let workers = app.store.workers_of(project)?;
  // The names agency shows the agents by, and whether each rests; a worker stands by its key where agency answers
  // none, and rests as its own seat does (docs/design.md, 「What a project carries」).
  let answer = app.agency.get("/role-agents").await.map_err(upstream)?;
  let mut seats: std::collections::HashMap<String, (Option<String>, bool, Vec<String>)> =
    Default::default();
  for agent in answer["items"].as_array().into_iter().flatten() {
    let Some(name) = agent["name"].as_str() else {
      continue;
    };
    let rest = agent["rest"].as_bool().ok_or_else(|| {
      ApiError::of("unreachable", format!("Agency answered the agent {name} with no `rest`."))
    })?;
    let overrides = agent["overrides"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(|setting| setting.as_str().map(str::to_owned))
      .collect();
    seats.insert(name.to_owned(), (agent["label"].as_str().map(str::to_owned), rest, overrides));
  }
  // A copy agency holds no longer is left out: the beat removes its row (`copies`).
  Ok(
    workers
      .into_iter()
      .filter(|worker| worker.copied_from.is_none() || seats.contains_key(&worker.agent))
      .map(|worker| {
        let (label, rest, overrides) =
          seats.get(&worker.agent).cloned().unwrap_or((None, true, Vec::new()));
        let label = label.unwrap_or_else(|| worker.agent.clone());

        ShownWorker {
          mine: false,
          worker,
          label,
          rest,
          overrides,
        }
      })
      .collect(),
  )
}

/// A worker as the list answers it: its row, the name agency shows its agent by, whether its seat rests — the
/// project's own switch, which stops its asking for work of its own and nothing else — and whether it is the
/// reader's.
#[derive(Clone, Debug, Serialize)]
pub struct ShownWorker {
  #[serde(flatten)]
  pub worker: Worker,
  pub label: String,
  pub rest: bool,
  /// The settings of a copy the project set itself, which the global seat's changes leave alone.
  pub overrides: Vec<String>,
  pub mine: bool,
}

#[derive(Debug, Deserialize)]
pub struct Declaring {
  pub role: String,
  /// What the agent is made with beside its role: agency's own fields, such as `provider`, `model` and `effort`.
  #[serde(default)]
  pub settings: serde_json::Map<String, Value>,
}

/// Makes a role agent of `role` in agency for `account`, acting as that person, and answers its name.
async fn make_agent(
  app: &App,
  account: &str,
  project: &str,
  role: &str,
  settings: &serde_json::Map<String, Value>,
) -> Answer<String> {
  let mut body = settings.clone();
  for owned in ["ownerAccount", "ownerUnit", "name"] {
    body.remove(owned);
  }
  body.insert("role".into(), json!(role));
  // The seat belongs to this project's queue alone, so its work never stands in the way of the global queue's or
  // of another project's, and only this project's items ask for it (docs/design.md, 「What a project carries」).
  body.insert("place".into(), json!(queue_of(project)));
  // Declaring one is the choice to put it to work: unlike a bare seat stood up on the platform's own screen, it
  // names its role and its model here, so it asks for this project's work from once it stands.
  body.insert("rest".into(), json!(false));
  let made = app
    .agency
    .call_with_body(Method::POST, "/role-agents", &Value::Object(body), &[("Owner-Key", account)])
    .await
    .map_err(|failed| match &failed {
      crate::upstream::Failed::Refused(status, said) if status.is_client_error() => ApiError::of(
        "bad-request",
        said["error"].as_str().unwrap_or("Agency refused the agent.").to_owned(),
      ),
      _ => upstream(failed),
    })?;
  made["name"]
    .as_str()
    .map(str::to_owned)
    .ok_or_else(|| ApiError::of("unreachable", "Agency answered the agent with no name."))
}

/// `POST /projects/{projectId}/workers`: a new agent of the caller's, made in agency for this project alone.
pub async fn declare(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Declaring>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let account = opened.caller.account.clone();
  let name = make_agent(&app, &account, &id, &body.role, &body.settings).await?;
  app.store.with(|db| {
    db.execute(
      "INSERT INTO workers (project, agent, role, account, declared_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      params![id, name, body.role, account, now_ms()],
    )
  })?;
  app.events.publish("project.workers", &id, Some(&name));
  let worker = Worker {
    agent: name,
    role: body.role,
    account,
    copied_from: None,
  };
  Ok((StatusCode::CREATED, Json(worker)).into_response())
}

/// Whether agency refused a call because the seat's project use is off: a seat to pass over, not a failure to
/// record (docs/api.md, 「Workers」).
fn project_use_off(failed: &crate::upstream::Failed) -> bool {
  failed.is(reqwest::StatusCode::CONFLICT) && failed.code() == Some("project-use-off")
}

/// Removes the copies agency no longer holds, then copies into the project's queue each switched-on global seat of
/// each member that is no declaration and has no copy standing, through agency's copy route as that member
/// (docs/design.md, 「What a project carries」).
pub async fn copies(app: &App, project: &str) -> Result<(), String> {
  let row = app.store.project(project).map_err(|failed| failed.error)?;
  let Some(row) = row.filter(|row| row.archived_at.is_none()) else {
    return Ok(());
  };
  let members: BTreeSet<String> = crate::members::everyone(app, &app.directory(), &row)
    .await
    .map_err(|failed| failed.error)?
    .into_iter()
    .map(|member| member.account)
    .collect();
  // The project's own rows are read before agency's list: a copy made between the two reads is then not taken for
  // one agency lost.
  let workers = app.store.workers_of(project).map_err(|failed| failed.error)?;
  let found = app.agency.get("/role-agents").await.map_err(|why| why.to_string())?;
  let seats = found["items"].as_array().map(Vec::as_slice).unwrap_or_default();
  let held: BTreeSet<&str> = seats.iter().filter_map(|seat| seat["name"].as_str()).collect();
  let mut failed = None;
  let mut standing = Vec::new();
  for worker in workers {
    if worker.copied_from.is_some() && !held.contains(worker.agent.as_str()) {
      if let Err(why) = remove(app, project, &worker.agent).await {
        failed.get_or_insert(format!("{} was not removed: {why}", worker.agent));
      }
    } else {
      standing.push(worker);
    }
  }
  let queue = queue_of(project);
  let placed: BTreeSet<&str> = seats
    .iter()
    .filter(|seat| seat["place"] == queue.as_str())
    .filter_map(|seat| seat["name"].as_str())
    .collect();
  let copied: BTreeSet<String> = standing
    .into_iter()
    .filter(|worker| placed.contains(worker.agent.as_str()))
    .filter_map(|worker| worker.copied_from)
    .collect();
  for seat in seats {
    if seat["place"] != GLOBAL_PLACE
      || seat["enabled"] != true
      || seat["declared"] == true
      || !seat["copiedFrom"].is_null()
    {
      continue;
    }
    let (Some(source), Some(role), Some(account)) = (
      seat["name"].as_str(),
      seat["role"].as_str(),
      crate::directory::id_text(&seat["ownerAccount"]),
    ) else {
      continue;
    };
    if !members.contains(&account) || copied.contains(source) {
      continue;
    }
    if let Err(why) = copy(app, project, source, role, &account).await {
      failed.get_or_insert(format!("{source} was not copied: {why}"));
    }
  }
  failed.map_or(Ok(()), Err)
}

async fn copy(app: &App, project: &str, source: &str, role: &str, account: &str) -> Result<(), String> {
  let made = match app
    .agency
    .call_with_body(
      Method::POST,
      &format!("/role-agents/{source}/copies"),
      &json!({ "place": queue_of(project) }),
      &[("Owner-Key", account)],
    )
    .await
  {
    Ok(made) => made,
    // A seat whose project use is off is not the project's to place: it is skipped, and the rest go on copying.
    Err(failed) if project_use_off(&failed) => return Ok(()),
    Err(why) => return Err(why.to_string()),
  };
  let name = made["name"].as_str().ok_or("Agency answered the copy with no name.")?;
  app
    .store
    .with(|db| {
      let tx = db.unchecked_transaction()?;
      // A copy agency no longer holds leaves its row behind, which the one made anew replaces.
      tx.execute("DELETE FROM workers WHERE project = ?1 AND copied_from = ?2", [project, source])?;
      tx.execute(
        "INSERT OR REPLACE INTO workers (project, agent, role, account, declared_at, copied_from)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![project, name, role, account, now_ms(), source],
      )?;
      tx.commit()
    })
    .map_err(|failed| failed.error)?;
  app.events.publish("project.workers", project, Some(name));
  Ok(())
}

/// `DELETE /projects/{projectId}/workers/{agent}`: a declared one, by its member or a manager; agency removes it
/// after. A copy stands as long as its member is in the project.
pub async fn take_off(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
) -> Answer<StatusCode> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  let Some((project, worker)) = app.store.worker(&name)?.filter(|(project, _)| *project == id) else {
    return Err(ApiError::of("not-found", format!("No worker {name} stands in the project.")));
  };
  if worker.account != opened.caller.account {
    opened.needs(Permission::Manage)?;
  }
  if worker.copied_from.is_some() {
    return Err(
      ApiError::of(
        "default-worker",
        format!("The worker {name} is the project's copy of its member's own seat."),
      )
      .who_may("nobody while its member is in the project")
      .next("Rest it instead."),
    );
  }
  app.store.wait(&project, "worker-remove", &name)?;
  crate::steps::run_project(&app, &project).await;
  app.events.publish("project.workers", &id, Some(&name));
  Ok(StatusCode::NO_CONTENT)
}

/// `PATCH /projects/{projectId}/workers/{agent}`: rests the worker, or lets it ask for this project's work of its
/// own again, and hands the settings named in `follow` back to the global seat's values, which only the agent's
/// owner may. Resting stops its asking alone: a job named for it is still launched on it (docs/api.md, 「Workers」).
pub async fn rest(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path((id, name)): Path<(String, String)>,
  Query(query): Query<AccountQuery>,
  Json(body): Json<Resting>,
) -> Answer<Response> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  opened.writes(Permission::Edit)?;
  let Some((project, worker)) = app.store.worker(&name)? else {
    return Err(ApiError::of("not-found", format!("No worker {name} stands in the project.")));
  };

  if project != id {
    return Err(ApiError::of("not-found", format!("No worker {name} stands in the project.")));
  }
  if body.rest.is_none() && body.follow.is_none() {
    return Err(ApiError::of("bad-request", "Name `rest` or `follow`."));
  }
  if body.follow.is_some() && worker.account != opened.caller.account {
    return Err(
      ApiError::of("forbidden", format!("The worker {name} is another member's."))
        .who_may("the member whose agent it is")
        .next("Ask its member to follow the global values again."),
    );
  }

  if let Some(rest) = body.rest {
    app
      .agency
      .send(Method::PATCH, &format!("/role-agents/{name}"), &json!({ "rest": rest }))
      .await
      .map_err(upstream)?;
  }
  if let Some(follow) = &body.follow {
    app
      .agency
      .call_with_body(
        Method::PATCH,
        &format!("/role-agents/{name}"),
        &json!({ "follow": follow }),
        &[("Owner-Key", &worker.account)],
      )
      .await
      .map_err(upstream)?;
  }
  app.events.publish("project.workers", &id, Some(&name));

  Ok(StatusCode::NO_CONTENT.into_response())
}

/// Whether the worker rests, and the settings it follows the global seat in again.
#[derive(Debug, Deserialize)]
pub struct Resting {
  pub rest: Option<bool>,
  pub follow: Option<Vec<String>>,
}

/// Whether agency refused a switch-on because the copy's source is gone.
fn source_removed(failed: &crate::upstream::Failed) -> bool {
  failed.is(reqwest::StatusCode::CONFLICT) && failed.code() == Some("source-removed")
}

impl crate::store::Store {
  fn before_archive(&self, agent: &str) -> Result<Option<String>, ApiError> {
    self.with(|db| {
      db.query_row("SELECT before_archive FROM workers WHERE agent = ?1", [agent], |row| row.get(0))
        .optional()
        .map(Option::flatten)
    })
  }

  fn set_before_archive(&self, agent: &str, state: Option<&str>) -> Result<(), ApiError> {
    self
      .with(|db| {
        db.execute("UPDATE workers SET before_archive = ?2 WHERE agent = ?1", params![agent, state])
      })
      .map(drop)
  }
}

/// Switches every worker of the project off or on in agency. A copy keeps what its own switch stood at: archiving
/// notes it, once, and switches it off as the copy's own in one request, never switching it on; a restore gives it
/// back (it follows its source again, or is set as the project set it) rather than switching it on by hand.
pub async fn switch(app: &App, project: &str, on: bool) -> Result<(), String> {
  for worker in app.store.workers_of(project).map_err(|failed| failed.error)? {
    let path = format!("/role-agents/{}", worker.agent);
    let copy = worker.copied_from.is_some();
    let noted = if copy {
      app.store.before_archive(&worker.agent).map_err(|failed| failed.error)?
    } else {
      None
    };
    if copy && !on && noted.is_none() {
      let Some(standing) = agent(app, &worker.agent).await.map_err(|why| why.to_string())? else {
        continue;
      };
      let own = standing["overrides"].as_array().into_iter().flatten().any(|name| name == "enabled");
      let state = match (own, standing["enabled"].as_bool()) {
        (false, _) => "follow",
        (true, Some(true)) => "on",
        (true, _) => "off",
      };
      app
        .store
        .set_before_archive(&worker.agent, Some(state))
        .map_err(|failed| failed.error)?;
    }
    let sent = if !copy {
      app.agency.send(Method::PATCH, &path, &json!({ "enabled": on })).await
    } else if !on {
      // Marked as the copy's own in the same request, so it stays off whatever its source does while archived.
      app
        .agency
        .send(Method::PATCH, &path, &json!({ "enabled": false, "own": ["enabled"] }))
        .await
    } else {
      match noted.as_deref() {
        Some("off") => Ok(Value::Null),
        Some("on") => app.agency.send(Method::PATCH, &path, &json!({ "enabled": true })).await,
        _ => {
          app
            .agency
            .call_with_body(
              Method::PATCH,
              &path,
              &json!({ "follow": ["enabled"] }),
              &[("Owner-Key", &worker.account)],
            )
            .await
        }
      }
    };
    match sent {
      Ok(_) => {}
      // A seat agency no longer holds, one whose project use is off and a copy whose source is gone are passed
      // over and the rest go on.
      Err(failed)
        if failed.is(reqwest::StatusCode::NOT_FOUND)
          || project_use_off(&failed)
          || source_removed(&failed) => {}
      Err(failed) => return Err(failed.to_string()),
    }
    if copy && on {
      app.store.set_before_archive(&worker.agent, None).map_err(|failed| failed.error)?;
    }
  }
  Ok(())
}

/// Removes a worker: the project's open TODO items naming it are labelled anew first, with another worker its member
/// declared for the role, else its role and the model it ran; agency then removes it, and refuses while it carries a
/// run, which leaves the step for the beat.
pub async fn remove(app: &App, project: &str, name: &str) -> Result<(), String> {
  let declared = app.store.worker(name).map_err(|failed| failed.error)?;
  let standing = agent(app, name).await.map_err(|why| why.to_string())?;
  if let Some((_, worker)) = &declared {
    let other = app.store.workers_of(project).map_err(|failed| failed.error)?.into_iter().find(|other| {
      other.agent != name
        && other.account == worker.account
        && other.role == worker.role
        && other.copied_from.is_none()
    });
    let labels = match &other {
      Some(other) => json!({ "agent": other.agent }),
      None => {
        // An agent that names no road holds a null model, which takes the label off; one agency answers with no
        // `model` field is not an answer to label by.
        let model = match &standing {
          Some(agent) => match agent.get("model") {
            Some(model @ (Value::String(_) | Value::Null)) => model.clone(),
            _ => return Err(format!("Agency answered the agent {name} with no `model` field.")),
          },
          None => Value::Null,
        };
        json!({ "agent": null, "role": worker.role, "model": model })
      }
    };
    relabel(app, project, name, labels).await?;
  }
  if standing.is_some() {
    match app.agency.call::<Value>(Method::DELETE, &format!("/role-agents/{name}"), None).await {
      Ok(_) => {}
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {}
      Err(failed) => return Err(failed.to_string()),
    }
  }
  app
    .store
    .with(|db| db.execute("DELETE FROM workers WHERE agent = ?1", [name]))
    .map_err(|failed| failed.error)?;
  Ok(())
}

async fn relabel(app: &App, project: &str, name: &str, labels: Value) -> Result<(), String> {
  let mut url = reqwest::Url::parse("http://query.invalid/items").expect("a fixed address parses");
  url
    .query_pairs_mut()
    .append_pair("queueName", &queue_of(project))
    .append_pair("label", &format!("agent={name}"))
    .append_pair("open", "1");
  let path = format!("/items?{}", url.query().unwrap_or_default());
  let found = app.job.get(&path).await.map_err(|why| why.to_string())?;
  let ids: Vec<Value> = found["items"]
    .as_array()
    .into_iter()
    .flatten()
    .filter(|item| !matches!(item["state"].as_str(), Some("leased")))
    .map(|item| item["id"].clone())
    .collect();
  if ids.is_empty() {
    return Ok(());
  }
  app
    .job
    .send(Method::PATCH, "/items", &json!({ "ids": ids, "labels": labels }))
    .await
    .map(drop)
    .map_err(|why| why.to_string())
}
