//! What an agent working on a project is handed (`docs/api.md`, 「The turn's brief」): the context, the project goal,
//! the active short-term goals and the open issues, most severe first, and all of them as one block of plain text
//! bounded by the brief's limit.

use std::fmt::Write;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use serde::Serialize;

use crate::access::Answer;
use crate::app::App;
use crate::goals::{Context, Goal, ShortGoal};
use crate::issues::{Issue, IssuesQuery};
use crate::projects::{AccountQuery, Row, open};

/// The brief.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Brief {
  pub context: Context,
  pub goal: Goal,
  pub short_goals: Vec<ShortGoal>,
  pub issues: Vec<Issue>,
  pub text: String,
}

fn open_issues(app: &App, project: &str) -> Answer<Vec<Issue>> {
  let mut issues = Vec::new();
  for state in ["open", "in-progress"] {
    issues.extend(app.store.issues(
      project,
      &IssuesQuery {
        state: Some(state.into()),
        ..IssuesQuery::default()
      },
    )?);
  }
  let rank = |severity: &str| match severity {
    "critical" => 0,
    "high" => 1,
    "normal" => 2,
    _ => 3,
  };
  issues.sort_by(|one, other| {
    rank(&one.severity)
      .cmp(&rank(&other.severity))
      .then(other.raised_at.cmp(&one.raised_at))
  });
  Ok(issues)
}

/// The brief of `project` as it stands.
pub async fn of(app: &App, project: &Row) -> Answer<Brief> {
  let id = project.id.as_str();
  let context = app.store.context(id)?;
  let goal = app.store.goal(id)?;
  let short_goals = app.store.short_goals(id, Some("active"))?;
  let issues = open_issues(app, id)?;
  let max = app.settings.project.max_brief_chars;
  let mut head = format!("# Project: {} ({id})\n", project.name);
  if !project.description.is_empty() {
    let _ = writeln!(head, "\n{}", project.description);
  }
  if !context.text.is_empty() {
    let _ = writeln!(head, "\n## Context\n\n{}", context.text);
  }
  if !goal.statement.is_empty() {
    let reached = if goal.reached_at.is_some() { " (reached)" } else { "" };
    let _ = writeln!(head, "\n## Project goal{reached}\n\n{}", goal.statement);
    for condition in &goal.conditions {
      let _ = writeln!(head, "- {condition}");
    }
  }
  if !short_goals.is_empty() {
    let _ = writeln!(head, "\n## Short-term goals\n");
    for short in &short_goals {
      let why = if short.why.is_empty() { String::new() } else { format!(" — {}", short.why) };
      let _ = writeln!(head, "- {} [{}]{why}", short.title, short.id);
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
    goal,
    short_goals,
    issues,
    text,
  })
}

/// `GET /projects/{projectId}/brief`.
pub async fn show(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(id): Path<String>,
  Query(query): Query<AccountQuery>,
) -> Answer<Json<Brief>> {
  let opened = open(&app, &headers, query.account.as_deref(), &id).await?;
  Ok(Json(of(&app, &opened.project).await?))
}
