//! What an agent working on a project is handed. A turn's brief (`docs/api.md`, 「The turn's brief」) is the context,
//! and the goals not done with the goal of the item it works ahead of them, all
//! of them as one block of plain text bounded by the brief's limit. The goal guide is the goals and the tags and how an
//! item takes them, which the project's room holds.

use std::fmt::Write;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use serde::{Deserialize, Serialize};

use crate::access::Answer;
use crate::app::App;
use crate::context::Context;
use crate::goals::Goal;
use crate::projects::{Row, open};

/// The brief.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
  pub context: Context,
  /// The goal of the item the agent works, where the call named one. It stands ahead of the others.
  pub goal: Option<Goal>,
  /// The goals not done, `active` before `planned`, the item's own left out where it is one of them.
  pub goals: Vec<Goal>,
  pub text: String,
}

/// One goal as the brief lays it out: what it is, how far it stands, why, when it is due and where it is worked.
fn written(goal: &Goal) -> String {
  let mut block = format!("## Goal: {} [{}]\n\n", goal.title, goal.id);
  let _ = writeln!(block, "- State: {}", goal.state);
  if !goal.why.is_empty() {
    let _ = writeln!(block, "- Why: {}", goal.why);
  }
  if let Some(due) = goal.due_at {
    let _ = writeln!(block, "- Due (epoch ms): {due}");
  }
  if goal.repositories.is_empty() {
    let _ = writeln!(block, "- Repositories: every one of the project's");
  } else {
    let _ = writeln!(block, "- Repositories: {}", goal.repositories.join(", "));
  }
  block
}

/// How much of a goal's `why` the guide carries.
const GUIDE_WHY_CHARS: usize = 160;
/// How many of the goals done last the guide names, so one whose work starts again can be reopened.
const GUIDE_DONE_GOALS: usize = 5;

/// The goals not done, `active` before `planned`, each in the members' order.
fn active_first(mut goals: Vec<Goal>) -> Vec<Goal> {
  goals.retain(|goal| goal.state != "done");
  goals.sort_by_key(|goal| goal.state != "active");
  goals
}

/// The goals an item may be put under, active before planned, those done last, and how one is put under them; then
/// the project's tags.
pub async fn goal_guide(app: &App, project: &Row) -> Answer<String> {
  let mut guide = format!("Goals of the project {} ({}):\n", project.name, project.id);
  let held = crate::goals::held(app, &project.id, false).await?;
  let (mut done, open): (Vec<Goal>, Vec<Goal>) = held.into_iter().partition(|goal| goal.state == "done");
  let open = active_first(open);
  if open.is_empty() {
    guide.push_str("- none is open yet\n");
  }
  for goal in &open {
    let why: String = goal.why.chars().take(GUIDE_WHY_CHARS).collect();
    let why = if why.is_empty() { why } else { format!(" — {why}") };
    let _ = writeln!(guide, "- {} [{}] {}{why}", goal.title, goal.id, goal.state);
  }
  done.sort_by(|one, other| other.changed_at.cmp(&one.changed_at).then_with(|| one.id.cmp(&other.id)));
  done.truncate(GUIDE_DONE_GOALS);
  if !done.is_empty() {
    guide.push_str("Done lately, taking no unfinished item:\n");
    for goal in &done {
      let _ = writeln!(guide, "- {} [{}]", goal.title, goal.id);
    }
  }
  guide.push_str(
    "How to place an item: project_todo takes a goal's id as `goal`; file_item takes it in `labels.goal`, its \
     `goal` being the item's words. Where none fits, set with project_goal a broad goal that several items will \
     share, saying in `why` what it holds; never one for a single item. Where a done goal's work starts again, set \
     it `active`. An item that fits nowhere takes a `goal` of `none`.",
  );
  tag_guide(app, &project.id, &mut guide)?;
  Ok(guide)
}

/// The project's tags and how one is put on an item; nothing where the project holds none.
fn tag_guide(app: &App, project: &str, guide: &mut String) -> Answer<()> {
  let tags = app.store.tags(project)?;
  if tags.is_empty() {
    return Ok(());
  }
  guide.push_str("\nTags of the project:\n");
  for tag in &tags {
    let about: String = tag.description.chars().take(GUIDE_WHY_CHARS).collect();
    let about = if about.is_empty() { about } else { format!(" — {about}") };
    let _ = writeln!(guide, "- {} [{}]{about}", tag.name, tag.id);
  }
  guide.push_str(
    "Put on an item only those that fit: project_todo takes their ids as `tags`, an array; file_item takes them \
     in `labels.tags`, one string joined by commas.",
  );
  Ok(())
}

/// The brief of `project` as it stands, with `goal`'s own block ahead of the project's other goals where one is
/// named. A `goal` the project does not hold is refused: an agent is never handed a brief that quietly left its
/// own goal out.
pub async fn of(app: &App, project: &Row, goal: Option<&str>) -> Answer<Brief> {
  let id = project.id.as_str();
  let context = app.store.context(id)?;
  let goal = goal.filter(|goal| *goal != crate::todos::NO_GOAL);
  let all = crate::goals::held(app, id, false).await?;
  let held = match goal {
    Some(goal) => {
      let found = all.iter().find(|standing| standing.id == goal).cloned();
      Some(found.ok_or_else(|| crate::goals::unknown(goal))?)
    }
    None => None,
  };
  let mut goals = active_first(all);
  if let Some(held) = &held {
    goals.retain(|standing| standing.id != held.id);
  }
  let max = app.settings.project.max_brief_chars;
  let mut text = format!("# Project: {} ({id})\n", project.name);
  if !project.description.is_empty() {
    let _ = writeln!(text, "\n{}", project.description);
  }
  if !context.text.is_empty() {
    let _ = writeln!(text, "\n## Context\n\n{}", context.text);
  }
  if let Some(held) = &held {
    let _ = write!(text, "\n{}", written(held));
  }
  if !goals.is_empty() {
    let _ = writeln!(text, "\n## Goals\n");
    for goal in &goals {
      let why = if goal.why.is_empty() { String::new() } else { format!(" — {}", goal.why) };
      let _ = writeln!(text, "- {} [{}] {}{why}", goal.title, goal.id, goal.state);
    }
  }
  if text.chars().count() > max {
    text = text.chars().take(max).collect();
  }
  Ok(Brief {
    context,
    goal: held,
    goals,
    text,
  })
}

/// A read of the project for one reader, with the goal of the item that reader works where there is one.
#[derive(Debug, Default, Deserialize)]
pub struct BriefQuery {
  pub account: Option<String>,
  pub goal: Option<String>,
}

/// `GET /projects/{projectId}/brief`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<BriefQuery>,
) -> Answer<Json<Brief>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(of(&app, &opened.project, query.goal.as_deref()).await?))
}
