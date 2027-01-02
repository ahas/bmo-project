//! What was last said in each project's room, read from the receiver on each ask and kept nowhere, and the follower
//! of its events that publishes `project.talked` (`docs/api.md`, 「Projects」, 「Events」).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Json;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::access::{Answer, caller, permission, upstream};
use crate::app::App;
use crate::error::ApiError;
use crate::projects::{Row, company_read};
use crate::upstream::Failed;

/// The most rooms the receiver is asked about in one call.
const ROOMS_MAX: usize = 200;

/// The first wait before the receiver's stream is opened again; each next one is twice the last until it opens.
pub const FIRST_WAIT: Duration = Duration::from_secs(1);

const LONGEST_WAIT: Duration = Duration::from_secs(60);

const TALKED: &str = "project.talked";

/// A room's newest conversation message as the receiver answers it.
#[derive(Deserialize)]
pub(crate) struct Talk {
  room: i64,
  pub at: i64,
  message: Value,
}

#[derive(Deserialize)]
struct Talks {
  items: Vec<Value>,
}

/// The newest message of each of `rooms` by the room's id, a room holding none or answered unreadably left out. The
/// receiver words it only for `account`, and only where that account is in the room.
pub(crate) async fn of_rooms(
  app: &App,
  rooms: &[&str],
  account: Option<&str>,
) -> Result<HashMap<String, Talk>, Failed> {
  let mut talks = HashMap::new();
  for batch in rooms.chunks(ROOMS_MAX) {
    let mut query = vec![("rooms", batch.join(","))];
    query.extend(account.map(|account| ("account", account.to_owned())));
    let query = serde_urlencoded::to_string(&query).map_err(|why| Failed::Unreachable(why.to_string()))?;
    let answered = app.receiver.get(&format!("/last-messages?{query}")).await?;
    let read = serde_json::from_value::<Talks>(answered)
      .map_err(|_| Failed::Unreachable("the receiver's last messages do not read".to_owned()))?;
    let answered_rooms = read.items.len();
    let known = talks.len();
    talks.extend(
      read
        .items
        .into_iter()
        .filter_map(|item| serde_json::from_value::<Talk>(item).ok())
        .map(|talk| (talk.room.to_string(), talk)),
    );
    let unread = answered_rooms - (talks.len() - known);
    if unread > 0 {
      eprintln!("bmo-project: the last messages of {unread} rooms do not read and are passed over");
    }
  }
  Ok(talks)
}

#[derive(Debug, Deserialize)]
pub struct TalksQuery {
  pub account: Option<String>,
  pub project: Option<String>,
}

#[derive(Serialize)]
struct ProjectTalk {
  project: String,
  at: i64,
  message: Value,
}

/// `GET /projects/talks`: the newest message of the room of every project the caller reads, live and archived, or of
/// `project` alone.
pub async fn list(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<TalksQuery>,
) -> Answer<Json<Value>> {
  let caller = caller(&app, &headers, query.account.as_deref()).await?;
  let directory = app.directory();
  let rows = match &query.project {
    Some(id) => app.store.project(id)?.into_iter().collect(),
    None => match company_read(&directory, &caller).await? {
      Some(company) => every_project(&app, company.as_deref(), None)?,
      None => Vec::new(),
    },
  };
  let mut readable = Vec::new();
  for row in rows {
    if let Some(room) = &row.room
      && permission(&app, &directory, &caller, &row).await?.is_some()
    {
      readable.push((row.id.clone(), room.clone()));
    }
  }
  let rooms: Vec<&str> = readable.iter().map(|(_, room)| room.as_str()).collect();
  // A round others speak in too would show them what only the caller's account may read.
  let account = caller.shared.is_none().then_some(caller.account.as_str());
  let talks = of_rooms(&app, &rooms, account).await.map_err(upstream)?;
  let items: Vec<ProjectTalk> = readable
    .iter()
    .filter_map(|(project, room)| {
      let talk = talks.get(room)?;
      Some(ProjectTalk {
        project: project.clone(),
        at: talk.at,
        message: talk.message.clone(),
      })
    })
    .collect();
  Ok(Json(json!({ "items": items, "more": false })))
}

/// The projects of `company`, live and archived, those of `room` alone where one is named.
pub(crate) fn every_project(
  app: &App,
  company: Option<&str>,
  room: Option<&str>,
) -> Result<Vec<Row>, ApiError> {
  let mut rows = app.store.projects_in(company, false, room, None)?;
  rows.extend(app.store.projects_in(company, true, room, None)?);
  Ok(rows)
}

/// Follows the receiver's event stream for as long as the service runs, publishing `project.talked` for the project
/// whose own room a message was said, changed or cleared in.
pub async fn follow(app: Arc<App>, first_wait: Duration) {
  if !app.receiver.named() {
    eprintln!("bmo-project: the receiver's events are not followed: no receiver is named");
    return;
  }
  let mut wait = first_wait;
  let mut opened_before = false;
  loop {
    match app.receiver.open_stream("/events").await {
      Ok(stream) => {
        wait = first_wait;
        // What was said while no stream stood open was heard by nobody.
        if opened_before {
          publish_every(&app);
        }
        opened_before = true;
        read_stream(&app, stream).await;
      }
      Err(why) => eprintln!("bmo-project: the receiver's events are not open and are asked again: {why:?}"),
    }
    tokio::time::sleep(wait).await;
    wait = (wait * 2).min(LONGEST_WAIT);
  }
}

/// Reads the stream until it ends. The receiver writes each event's JSON on one `data:` line.
async fn read_stream(app: &App, stream: reqwest::Response) {
  let mut bytes = stream.bytes_stream();
  let mut buffer = Vec::new();
  while let Some(Ok(chunk)) = bytes.next().await {
    buffer.extend_from_slice(&chunk);
    while let Some(end) = buffer.iter().position(|byte| *byte == b'\n') {
      let line: Vec<u8> = buffer.drain(..=end).collect();
      if let Some(data) = line.strip_prefix(b"data:") {
        heard(app, data);
      }
    }
  }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct News {
  #[serde(rename = "type")]
  kind: String,
  chat_id: i64,
}

/// Publishes what one event says of a project's room; an event of another kind, or of no project's room, is passed over.
fn heard(app: &App, data: &[u8]) {
  let Ok(news) = serde_json::from_slice::<News>(data) else {
    return;
  };
  if !matches!(news.kind.as_str(), "message" | "message-changed" | "room-cleared") {
    return;
  }
  publish(app, every_project(app, None, Some(&news.chat_id.to_string())));
}

fn publish_every(app: &App) {
  publish(app, every_project(app, None, None));
}

fn publish(app: &App, rows: Result<Vec<Row>, ApiError>) {
  match rows {
    Ok(rows) => {
      for row in rows.iter().filter(|row| row.room.is_some()) {
        app.events.publish(TALKED, &row.id, None);
      }
    }
    Err(why) => eprintln!("bmo-project: the projects of a room could not be read: {}", why.error),
  }
}
