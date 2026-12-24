//! Where an item filed from a project's room goes (`docs/api.md`, 「The room-queue hook」): this unit registers at
//! agency's `room-queue` point and answers there the project's own queue and scope.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Json;
use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{
  Answer, Caller, Credential, credential, outsiders_words, permission, shared_room, short_of,
};
use crate::app::App;
use crate::error::ApiError;
use crate::linked_rooms::project_room;
use crate::model::Permission;
use crate::projects::{Row, queue_of, scope_of};
use crate::repositories::not_in_project;
use crate::upstream::Upstream;

/// The point's path, the same on agency, where it is registered at, and here, where it is asked.
pub const PATH: &str = "/hooks/room-queue";

/// The first wait before agency is asked again to take the registration; each next one is twice the last.
pub const FIRST_WAIT: Duration = Duration::from_secs(1);

const LONGEST_WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize)]
pub struct Posted {
  ask: Filing,
}

/// An item being filed from a room, as agency asks about it.
#[derive(Debug, Deserialize)]
struct Filing {
  room: i64,
  account: Option<i64>,
  repository: Option<String>,
  repositories: Vec<String>,
}

/// `POST /hooks/room-queue`, for agency under its key (judged before the route, `callers::admit`) or on the
/// service token: the queue and scope of the live project whose room the filing comes from, or is linked to, the
/// refusal of one the project does not take, or null where the room is no project's. A
/// failure to judge is the call's own, so agency files nothing.
pub async fn ask(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Json(posted): Json<Posted>,
) -> Answer<Json<Value>> {
  if credential(&app, &headers)? == Credential::Console || headers.contains_key("holder-name") {
    return Err(
      ApiError::of("forbidden", "A hook is asked by agency alone, naming no holder.")
        .who_may("agency")
        .next("File the item through agency or the project's own routes."),
    );
  }
  let filing = posted.ask;
  let room = project_room(&app, &filing.room.to_string()).await?;
  let Some(project) = app.store.projects_in(None, false, Some(&room), None)?.into_iter().next() else {
    return Ok(Json(json!({ "answer": null })));
  };
  let answer = match refusal(&app, &project, &filing).await? {
    Some(refused) => json!({ "code": refused.code, "error": refused.error, "next": refused.next }),
    None => json!({ "queueName": queue_of(&project.id), "scope": scope_of(&project.id) }),
  };
  Ok(Json(json!({ "answer": answer })))
}

/// Why the project does not take the filing, held to what raising a TODO item on its own routes is held to.
async fn refusal(app: &App, project: &Row, filing: &Filing) -> Answer<Option<ApiError>> {
  let held = match filing.account {
    Some(account) => {
      let caller = Caller::unit(account.to_string());
      permission(app, &app.directory(), &caller, project).await?
    }
    None => None,
  };
  if held < Some(Permission::Edit) {
    return Ok(Some(short_of(Permission::Edit)));
  }
  // The filing is asked by its room alone, so every speaker there is judged.
  if let (Some(account), Some(shared)) = (filing.account, shared_room(app, filing.room, None, None).await?)
  {
    let mut caller = Caller::unit(account.to_string());
    caller.shared = Some(shared);
    if permission(app, &app.directory(), &caller, project).await? < Some(Permission::Edit) {
      return Ok(Some(
        outsiders_words()
          .next("File it with project_todo, naming the asking member's message in `message`."),
      ));
    }
  }
  let included = app.store.repositories_of(&project.id)?;
  Ok(
    filing
      .repository
      .iter()
      .chain(&filing.repositories)
      .find(|repository| !included.contains(repository))
      .map(|repository| not_in_project(repository)),
  )
}

/// Registers `base`'s route at agency's point under `token`, asking again until agency takes it, so the two units
/// are deployed in either order. The registration hands agency the service token to call back under where its key
/// is refused, so nothing is registered without one.
pub async fn register(agency: &Upstream, base: &str, token: &str, first_wait: Duration) {
  if !agency.named() || token.is_empty() {
    eprintln!("bmo-project: the room-queue hook is not registered: agency or the service token is not set");
    return;
  }
  let registration = json!({ "url": format!("{base}{PATH}"), "token": token });
  let mut wait = first_wait;
  while let Err(why) = agency.send(Method::PUT, PATH, &registration).await {
    eprintln!("bmo-project: agency did not take the room-queue hook and is asked again: {why}");
    tokio::time::sleep(wait).await;
    wait = (wait * 2).min(LONGEST_WAIT);
  }
}
