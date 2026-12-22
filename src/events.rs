//! The stream of what changed (`docs/api.md`, 「Events」): each change published once to every open stream, which
//! sends a reader only the events of the projects it reads.

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event as Sent, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, watch};

use crate::access::{Answer, Credential, caller, credential, permission};
use crate::app::App;
use crate::callers::names_nobody;
use crate::projects::AccountQuery;

/// How many events a slow stream may fall behind before it misses some.
const BACKLOG: usize = 256;

/// One change.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
  #[serde(rename = "type")]
  pub kind: &'static str,
  pub project_id: String,
  /// The changed object's id, where it is not the project itself.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub id: Option<String>,
}

/// The publisher every route and the beat hand their changes to.
pub struct Events {
  sender: broadcast::Sender<Event>,
  /// Set once the service is told to stop, which ends every open stream so the stop does not wait on them.
  stop: watch::Sender<bool>,
}

impl Default for Events {
  fn default() -> Self {
    Self::new()
  }
}

impl Events {
  pub fn new() -> Self {
    Self {
      sender: broadcast::channel(BACKLOG).0,
      stop: watch::channel(false).0,
    }
  }

  /// Ends every open stream, at once and from then on.
  pub fn stop(&self) {
    self.stop.send_replace(true);
  }

  /// Resolves once the service is told to stop.
  pub fn stopped(&self) -> impl Future<Output = ()> + Send + 'static {
    let mut stop = self.stop.subscribe();
    async move {
      let _ = stop.wait_for(|stopped| *stopped).await;
    }
  }

  /// Publishes `kind` for `project`, of `id` where one is given; with no stream open it goes nowhere.
  pub fn publish(&self, kind: &'static str, project: &str, id: Option<&str>) {
    let _ = self.sender.send(Event {
      kind,
      project_id: project.to_owned(),
      id: id.map(str::to_owned),
    });
  }

  pub fn subscribe(&self) -> broadcast::Receiver<Event> {
    self.sender.subscribe()
  }
}

/// `GET /events`: the changes of the projects the caller reads, as server-sent events, each `type` its data's.
/// A key naming no one, admitted on the stream itself (`callers::admit`), is sent every change.
pub async fn stream(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Query(query): Query<AccountQuery>,
) -> Answer<Response> {
  let account = query.account.as_deref();
  let reader = match credential(&app, &headers)? {
    Credential::Key(_) if names_nobody(&headers, account) => None,
    _ => Some(caller(&app, &headers, account).await?),
  };
  let mut changes = app.events.subscribe();
  let stopped = app.events.stopped();
  let (sender, receiver) = mpsc::channel::<Result<Sent, Infallible>>(64);
  tokio::spawn(async move {
    let mut reads: HashMap<String, bool> = HashMap::new();
    loop {
      let event = match changes.recv().await {
        Ok(event) => event,
        Err(broadcast::error::RecvError::Lagged(_)) => continue,
        Err(broadcast::error::RecvError::Closed) => break,
      };
      if let Some(reader) = &reader {
        if matches!(event.kind, "project.members" | "project.changed") {
          reads.remove(&event.project_id);
        }
        let readable = match reads.get(&event.project_id) {
          Some(known) => *known,
          None => {
            let judged = match app.store.project(&event.project_id) {
              Ok(Some(row)) => {
                let directory = app.directory();
                permission(&app, &directory, reader, &row).await.ok().flatten().is_some()
              }
              _ => false,
            };
            reads.insert(event.project_id.clone(), judged);
            judged
          }
        };
        if !readable {
          continue;
        }
      }
      let data = serde_json::to_string(&event).unwrap_or_default();
      if sender.send(Ok(Sent::default().event(event.kind).data(data))).await.is_err() {
        break;
      }
    }
  });
  let stream = received(receiver).take_until(stopped);
  Ok(Sse::new(stream).keep_alive(KeepAlive::default()).into_response())
}

fn received<T: Send + 'static>(
  mut receiver: mpsc::Receiver<T>,
) -> impl futures_util::Stream<Item = T> + Send {
  futures_util::stream::poll_fn(move |context| receiver.poll_recv(context))
}
