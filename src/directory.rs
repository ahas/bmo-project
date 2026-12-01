//! What bmo-web says of people and units, read afresh within one request and kept nowhere past it
//! (`docs/api.md`, 「Calls it makes」): a person's company and the units that reach them, a unit's line and the
//! people it reaches with every unit below it, and who heads a unit or one above it.

use std::collections::{BTreeSet, HashMap};

use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Mutex;

use crate::upstream::{Failed, Upstream};

/// An id bmo-web answers, a number or a text, as this unit keeps it: text.
pub fn id_text(value: &Value) -> Option<String> {
  match value {
    Value::Number(number) => Some(number.to_string()),
    Value::String(text) if !text.is_empty() => Some(text.clone()),
    _ => None,
  }
}

fn ids(list: &Value, field: Option<&str>) -> Result<Vec<String>, Failed> {
  let unreadable = || Failed::Unreachable(format!("bmo-web answered a list this unit cannot read: {list}"));
  list
    .as_array()
    .ok_or_else(unreadable)?
    .iter()
    .map(|entry| id_text(field.map_or(entry, |field| &entry[field])).ok_or_else(unreadable))
    .collect()
}

/// A unit reference as bmo-web writes one.
#[derive(Debug, Deserialize)]
struct UnitRef {
  id: Value,
}

/// A post as `GET /units/{unit}` answers it.
#[derive(Debug, Deserialize)]
struct Post {
  user: Value,
  head: bool,
}

/// `GET /units/{unit}` as bmo-web answers it (its `Unit` and `UnitView`), the fields this unit reads held to their
/// shape, so an answer of another shape fails the read rather than reading as a unit nobody stands in.
#[derive(Debug, Deserialize)]
struct UnitAnswer {
  id: Value,
  name: String,
  company: UnitRef,
  path: Vec<UnitRef>,
  children: Vec<UnitRef>,
  heads: Vec<Value>,
  members: Vec<Value>,
  #[serde(default)]
  left: Vec<Value>,
  concurrent: Vec<Post>,
}

/// One unit as bmo-web answers it.
#[derive(Clone, Debug, Default)]
pub struct Unit {
  pub id: String,
  pub name: String,
  pub company: String,
  /// The unit's line from its company down to it, the unit itself last.
  pub path: Vec<String>,
  pub children: Vec<String>,
  /// Who heads it: those granted its head, and those whose post in it carries the head.
  pub heads: BTreeSet<String>,
  /// Who stands in it: those whose home unit it is and who have not left, and those holding a post in it.
  pub people: BTreeSet<String>,
}

impl Unit {
  fn read(value: Value) -> Result<Self, Failed> {
    let unreadable =
      |why: String| Failed::Unreachable(format!("bmo-web answered a unit this unit cannot read: {why}"));
    let answer: UnitAnswer = serde_json::from_value(value).map_err(|why| unreadable(why.to_string()))?;
    let text =
      |value: &Value| id_text(value).ok_or_else(|| unreadable(format!("an id that is none: {value}")));
    let texts = |values: &[Value]| values.iter().map(text).collect::<Result<Vec<_>, _>>();
    let left: BTreeSet<String> = texts(&answer.left)?.into_iter().collect();
    let mut heads: BTreeSet<String> = texts(&answer.heads)?.into_iter().collect();
    let mut people: BTreeSet<String> =
      texts(&answer.members)?.into_iter().filter(|user| !left.contains(user)).collect();
    for post in &answer.concurrent {
      let user = text(&post.user)?;
      if post.head {
        heads.insert(user.clone());
      }
      people.insert(user);
    }
    let refs = |list: &[UnitRef]| list.iter().map(|unit| text(&unit.id)).collect::<Result<Vec<_>, _>>();
    Ok(Self {
      id: text(&answer.id)?,
      name: answer.name,
      company: text(&answer.company.id)?,
      path: refs(&answer.path)?,
      children: refs(&answer.children)?,
      heads,
      people,
    })
  }
}

/// One person as bmo-web places them.
#[derive(Clone, Debug, Default)]
pub struct Person {
  pub account: String,
  pub company: String,
  /// Every unit that reaches them: their home unit, each unit they hold a post in, and every unit above those.
  pub reached_by: BTreeSet<String>,
}

/// bmo-web as one request reads it: each unit and person asked once.
pub struct Directory {
  web: Upstream,
  units: Mutex<HashMap<String, Option<Unit>>>,
  people: Mutex<HashMap<String, Option<Person>>>,
}

impl Directory {
  pub fn new(web: Upstream) -> Self {
    Self {
      web,
      units: Mutex::default(),
      people: Mutex::default(),
    }
  }

  /// The unit `id`, or none where bmo-web holds no such unit.
  pub async fn unit(&self, id: &str) -> Result<Option<Unit>, Failed> {
    if let Some(known) = self.units.lock().await.get(id) {
      return Ok(known.clone());
    }
    let read = match self.web.get(&format!("/units/{id}")).await {
      Ok(value) => Some(Unit::read(value)?),
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => None,
      Err(failed) => return Err(failed),
    };
    self.units.lock().await.insert(id.to_owned(), read.clone());
    Ok(read)
  }

  /// The person `account`, or none where bmo-web holds no such user.
  pub async fn person(&self, account: &str) -> Result<Option<Person>, Failed> {
    if let Some(known) = self.people.lock().await.get(account) {
      return Ok(known.clone());
    }
    let read = self.read_person(account).await?;
    self.people.lock().await.insert(account.to_owned(), read.clone());
    Ok(read)
  }

  async fn read_person(&self, account: &str) -> Result<Option<Person>, Failed> {
    let placed = match self.web.get(&format!("/users/{account}/unit")).await {
      Ok(value) => value,
      Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => return Ok(None),
      Err(failed) => return Err(failed),
    };
    let mut reached_by: BTreeSet<String> = ids(&placed["path"], Some("id"))?.into_iter().collect();
    let unplaced =
      || Failed::Unreachable(format!("bmo-web answered a placing this unit cannot read for {account}"));
    reached_by.insert(id_text(&placed["unit"]["id"]).ok_or_else(unplaced)?);
    let company = id_text(&placed["company"]["id"]).ok_or_else(unplaced)?;
    let posts = self
      .web
      .call_with(reqwest::Method::GET, &format!("/users/{account}/person"), &[("Owner-Key", account)])
      .await;
    if let Ok(person) = posts {
      let posts = person["posts"].as_array().into_iter().flatten();
      for unit in posts
        .map(|post| id_text(&post["unit"]["id"]).ok_or_else(unplaced))
        .collect::<Result<Vec<_>, _>>()?
      {
        if let Some(unit) = self.unit(&unit).await? {
          reached_by.extend(unit.path.iter().cloned());
          reached_by.insert(unit.id);
        }
      }
    }
    Ok(Some(Person {
      account: account.to_owned(),
      company,
      reached_by,
    }))
  }

  /// Whether `account` heads `unit` or a unit above it.
  pub async fn heads_over(&self, account: &str, unit: &str) -> Result<bool, Failed> {
    let Some(standing) = self.unit(unit).await? else {
      return Ok(false);
    };
    let mut line = standing.path.clone();
    if !line.contains(&standing.id) {
      line.push(standing.id.clone());
    }
    for step in line {
      if self.unit(&step).await?.is_some_and(|unit| unit.heads.contains(account)) {
        return Ok(true);
      }
    }
    Ok(false)
  }

  /// Everyone `unit` reaches: those standing in it and in every unit below it.
  pub async fn reached(&self, unit: &str) -> Result<BTreeSet<String>, Failed> {
    let mut people = BTreeSet::new();
    let mut waiting = vec![unit.to_owned()];
    let mut seen = BTreeSet::new();
    while let Some(next) = waiting.pop() {
      if !seen.insert(next.clone()) {
        continue;
      }
      if let Some(unit) = self.unit(&next).await? {
        people.extend(unit.people.iter().cloned());
        waiting.extend(unit.children.iter().cloned());
      }
    }
    Ok(people)
  }
}
