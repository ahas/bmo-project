//! What a project's screen offers to choose from (`docs/api.md`, 「Choices」): people, units, roles, models,
//! repositories and agents, each read for the caller from the unit that keeps them, and nothing of them kept.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Answer, Caller, caller};
use crate::app::App;
use crate::error::ApiError;

/// How many choices one answer holds where the call names no limit, and at most.
const DEFAULT_LIMIT: usize = 50;
const MOST: usize = 200;

/// `GET /choices/{kind}`'s query.
#[derive(Debug, Default, Deserialize)]
pub struct ChoicesQuery {
  pub q: Option<String>,
  pub role: Option<String>,
  pub limit: Option<usize>,
  pub account: Option<String>,
}

/// One choice: the word handed on, what a person reads, and a line under it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
  pub value: String,
  pub label: String,
  pub description: Option<String>,
}

impl Choice {
  fn new(value: impl Into<String>, label: impl Into<String>, description: Option<String>) -> Self {
    Self {
      value: value.into(),
      label: label.into(),
      description: description.filter(|line| !line.is_empty()),
    }
  }

  // Whether every word typed stands in what a person reads of it, case set aside.
  fn matches(&self, words: &[String]) -> bool {
    let read =
      format!("{} {} {}", self.label, self.value, self.description.as_deref().unwrap_or("")).to_lowercase();
    words.iter().all(|word| read.contains(word))
  }
}

/// `GET /choices/{kind}`: what the caller may choose of `kind`, matching `q`.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(kind): Path<String>,
  Query(query): Query<ChoicesQuery>,
) -> Answer<Json<Value>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let q = query.q.as_deref().map(str::trim).unwrap_or_default();
  let role = query.role.as_deref().map(str::trim).filter(|role| !role.is_empty());
  let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MOST);
  let choices = match kind.as_str() {
    "people" => people(&app, &caller, q, limit).await?,
    "units" => units(&app, &caller).await?,
    "roles" => roles(&app).await?,
    "models" => models(&app, &caller, role).await?,
    "repositories" => repositories(&app, &caller).await?,
    "agents" => agents(&app, &caller, role).await?,
    _ => return Err(ApiError::of("not-found", format!("No choices of kind {kind} are kept."))),
  };
  let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
  let mut matched: Vec<Choice> = choices.into_iter().filter(|choice| choice.matches(&words)).collect();
  let more = matched.len() > limit;
  matched.truncate(limit);
  Ok(Json(json!({ "items": matched, "more": more })))
}

// The headers a call made as the caller carries, so the unit judges what they reach.
fn as_caller(caller: &Caller) -> [(&'static str, &str); 2] {
  let role = if caller.administrator { "administrator" } else { "member" };
  [("Owner-Key", caller.account.as_str()), ("Owner-Role", role)]
}

fn query_path(path: &str, pairs: &[(&str, &str)]) -> String {
  let mut url = reqwest::Url::parse("http://query.invalid/").expect("a fixed address parses");
  for (key, value) in pairs.iter().filter(|(_, value)| !value.is_empty()) {
    url.query_pairs_mut().append_pair(key, value);
  }
  match url.query() {
    Some(query) => format!("{path}?{query}"),
    None => path.to_owned(),
  }
}

fn text(value: &Value, key: &str) -> String {
  value[key].as_str().unwrap_or_default().to_owned()
}

fn listed<'a>(answer: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
  answer[key].as_array().into_iter().flatten()
}

async fn people(app: &App, caller: &Caller, q: &str, limit: usize) -> Answer<Vec<Choice>> {
  let path = query_path("/users/search", &[("q", q), ("limit", &limit.to_string())]);
  let answer = app
    .web
    .call_with(Method::GET, &path, &as_caller(caller))
    .await
    .map_err(crate::access::upstream)?;
  Ok(
    listed(&answer, "people")
      .map(|person| {
        let line = [text(person, "organization"), text(person, "jobTitle")]
          .into_iter()
          .filter(|part| !part.is_empty())
          .collect::<Vec<_>>()
          .join(" · ");
        Choice::new(text(person, "user"), text(person, "name"), Some(line))
      })
      .filter(|choice| !choice.value.is_empty())
      .collect(),
  )
}

// Every unit of the caller's company, walked down from the company by bmo-web's own reading of each unit, which the
// service's call reads whoever the caller is; each with the units above it.
async fn units(app: &App, caller: &Caller) -> Answer<Vec<Choice>> {
  let directory = app.directory();
  let person = directory.person(&caller.account).await.map_err(crate::access::upstream)?;
  let Some(company) = person.map(|person| person.company).filter(|company| !company.is_empty()) else {
    return Ok(vec![]);
  };
  let mut names: HashMap<String, String> = HashMap::new();
  let mut walked: Vec<(String, Vec<String>)> = vec![];
  let mut next = vec![company];
  while let Some(id) = next.pop() {
    if names.contains_key(&id) || walked.len() >= MOST {
      continue;
    }
    let Some(unit) = directory.unit(&id).await.map_err(crate::access::upstream)? else {
      continue;
    };
    names.insert(unit.id.clone(), unit.name.clone());
    next.extend(unit.children.iter().rev().cloned());
    walked.push((unit.id, unit.path));
  }
  Ok(
    walked
      .into_iter()
      .map(|(id, path)| {
        let above: Vec<String> = path
          .iter()
          .filter(|step| **step != id)
          .filter_map(|step| names.get(step).cloned())
          .collect();
        let name = names.get(&id).cloned().unwrap_or_else(|| id.clone());
        Choice::new(id, name, Some(above.join(" › ")))
      })
      .collect(),
  )
}

pub(crate) async fn roles(app: &App) -> Answer<Vec<Choice>> {
  let answer = app.agency.get("/roles").await.map_err(crate::access::upstream)?;
  Ok(
    listed(&answer, "roles")
      .map(|role| {
        let label = Some(text(role, "label"))
          .filter(|label| !label.is_empty())
          .unwrap_or_else(|| text(role, "name"));
        Choice::new(text(role, "name"), label, Some(text(role, "description")))
      })
      .filter(|choice| !choice.value.is_empty())
      .collect(),
  )
}

// The agents the caller reaches, switched on, of `role` where one is given.
async fn reached_agents(app: &App, caller: &Caller, role: Option<&str>) -> Answer<Vec<Value>> {
  let path = query_path("/role-agents", &[("role", role.unwrap_or_default())]);
  let answer = app
    .agency
    .call_with(Method::GET, &path, &as_caller(caller))
    .await
    .map_err(crate::access::upstream)?;
  let mut reached = vec![];
  for agent in listed(&answer, "items") {
    let enabled = agent["enabled"].as_bool().ok_or_else(|| {
      ApiError::of(
        "unreachable",
        format!("Agency answered the agent {} with no `enabled`.", text(agent, "name")),
      )
    })?;
    if enabled && role.is_none_or(|role| agent["role"].as_str() == Some(role)) {
      reached.push(agent.clone());
    }
  }
  Ok(reached)
}

async fn models(app: &App, caller: &Caller, role: Option<&str>) -> Answer<Vec<Choice>> {
  let mut by_model: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
  for agent in reached_agents(app, caller, role).await? {
    let model = text(&agent, "model");
    if !model.is_empty() {
      by_model.entry(model).or_default().insert(text(&agent, "provider"));
    }
  }
  let mut choices: Vec<Choice> = by_model
    .into_iter()
    .map(|(model, providers)| {
      let line = providers
        .into_iter()
        .filter(|provider| !provider.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
      Choice::new(model.clone(), model, Some(line))
    })
    .collect();
  if role.is_none() {
    let answer = app
      .agency
      .call_with(Method::GET, "/models", &as_caller(caller))
      .await
      .map_err(crate::access::upstream)?;
    for model in listed(&answer, "items") {
      let name = text(model, "name");
      if name.is_empty() || choices.iter().any(|choice| choice.value == name) {
        continue;
      }
      let label = Some(text(model, "label"))
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| name.clone());
      choices.push(Choice::new(name, label, Some(text(model, "provider"))));
    }
  }
  Ok(choices)
}

async fn repositories(app: &App, caller: &Caller) -> Answer<Vec<Choice>> {
  let answer = app
    .agency
    .call_with(Method::GET, "/repositories", &as_caller(caller))
    .await
    .map_err(crate::access::upstream)?;
  Ok(
    listed(&answer, "items")
      .map(|repository| {
        let name = text(repository, "name");
        let label = Some(text(repository, "label"))
          .filter(|label| !label.is_empty())
          .unwrap_or_else(|| name.clone());
        let line = (label != name).then(|| name.clone());
        Choice::new(name, label, line)
      })
      .filter(|choice| !choice.value.is_empty())
      .collect(),
  )
}

async fn agents(app: &App, caller: &Caller, role: Option<&str>) -> Answer<Vec<Choice>> {
  Ok(
    reached_agents(app, caller, role)
      .await?
      .iter()
      .map(|agent| {
        let line = [text(agent, "role"), text(agent, "model")]
          .into_iter()
          .filter(|part| !part.is_empty())
          .collect::<Vec<_>>()
          .join(" · ");
        // An agent is shown by its label, the name its owner gave it, and by its key where it has none.
        let name = text(agent, "name");
        let label = Some(text(agent, "label"))
          .filter(|label| !label.is_empty())
          .unwrap_or_else(|| name.clone());
        Choice::new(name, label, Some(line))
      })
      .filter(|choice| !choice.value.is_empty())
      .collect(),
  )
}
