//! What an agent working on a project is handed. A turn's brief (`docs/api.md`, 「The turn's brief」) is the context,
//! the goals not done with the goal of the item it works ahead of them, and the open issues most severe first, all
//! of them as one block of plain text bounded by the brief's limit. The goal guide is the goals and how an item is
//! placed under one, which the project's room holds.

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
use crate::issues::{Issue, IssuesQuery};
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
  pub issues: Vec<Issue>,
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

/// The goals an item may be put under, active before planned, those done last, and how one is put under them.
pub fn goal_guide(app: &App, project: &Row) -> Answer<String> {
  let mut guide = format!("Goals of the project {} ({}):\n", project.name, project.id);
  let project = project.id.as_str();
  let open = app.store.goals_not_done(project)?;
  if open.is_empty() {
    guide.push_str("- none is open yet\n");
  }
  for goal in &open {
    let why: String = goal.why.chars().take(GUIDE_WHY_CHARS).collect();
    let why = if why.is_empty() { why } else { format!(" — {why}") };
    let _ = writeln!(guide, "- {} [{}] {}{why}", goal.title, goal.id, goal.state);
  }
  let done = app.store.goals_done_last(project, GUIDE_DONE_GOALS)?;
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
  Ok(guide)
}

fn open_issues(app: &App, project: &str) -> Answer<Vec<Issue>> {
  let mut issues = app.store.issues(project, &IssuesQuery::default())?;
  issues.retain(|issue| matches!(issue.state.as_str(), "open" | "in-progress"));
  Ok(issues)
}

/// The brief of `project` as it stands, with `goal`'s own block ahead of the project's other goals where one is
/// named. A `goal` the project does not hold is refused: an agent is never handed a brief that quietly left its
/// own goal out.
pub async fn of(app: &App, project: &Row, goal: Option<&str>) -> Answer<Brief> {
  let id = project.id.as_str();
  let context = app.store.context(id)?;
  let goal = goal.filter(|goal| *goal != crate::todos::NO_GOAL);
  let held = match goal {
    Some(goal) => Some(app.store.goal_row_of(id, goal)?.ok_or_else(|| crate::goals::unknown(goal))?),
    None => None,
  };
  let mut goals = app.store.goals_not_done(id)?;
  if let Some(held) = &held {
    goals.retain(|standing| standing.id != held.id);
  }
  let issues = open_issues(app, id)?;
  let max = app.settings.project.max_brief_chars;
  let mut head = format!("# Project: {} ({id})\n", project.name);
  if !project.description.is_empty() {
    let _ = writeln!(head, "\n{}", project.description);
  }
  if !context.text.is_empty() {
    let _ = writeln!(head, "\n## Context\n\n{}", context.text);
  }
  if let Some(held) = &held {
    let _ = write!(head, "\n{}", written(held));
  }
  if !goals.is_empty() {
    let _ = writeln!(head, "\n## Goals\n");
    for goal in &goals {
      let why = if goal.why.is_empty() { String::new() } else { format!(" — {}", goal.why) };
      let _ = writeln!(head, "- {} [{}] {}{why}", goal.title, goal.id, goal.state);
    }
  }
  let mut text = head;
  if !issues.is_empty() {
    let _ = writeln!(text, "\n## Open issues\n");
    let mut left_out = 0;
    for (at, issue) in issues.iter().enumerate() {
      let entry = format!("- #{} [{}] {} ({})\n", issue.number, issue.severity, issue.title, issue.state);
      if text.chars().count() + entry.chars().count() + 80 > max {
        left_out = issues.len() - at;
        break;
      }
      text.push_str(&entry);
    }
    if left_out > 0 {
      let _ =
        writeln!(text, "- … {left_out} less severe issues left out; read them with the project's issues.");
    }
  }
  if text.chars().count() > max {
    text = text.chars().take(max).collect();
  }
  Ok(Brief {
    context,
    goal: held,
    goals,
    issues,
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
