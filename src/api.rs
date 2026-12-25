//! The routes (`docs/api.md`): the health, every project route, the event stream, and `no-route` for the rest.

use std::sync::Arc;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::HeaderMap;
use axum::middleware;
use axum::response::Json;
use axum::routing::{delete, get, post, put};

use crate::access::{Answer, Credential, credential};
use crate::app::App;
use crate::error::ApiError;
use crate::wire::{Health, RoomHeld};
use crate::{
  brief, callers, checklist, choices, context, events, goals, issues, items, jobs, linked_rooms, marks,
  members, notices, own_supervisors, owned, pictures, projects, repositories, room_queue, sorting, sources,
  supervisor_settings, supervisors, tags, todos, workers,
};

/// Every route, the unknown ones answered `no-route`: the health, the beat, the event stream and agency's hook,
/// the screens' routes under the console face's guard, and the face's own, where a face stands (`docs/api.md`,
/// 「The console face」).
pub fn router(app: Arc<App>, face: Option<bmo_console_face::ConsoleFace>) -> Router {
  let screens = screens();
  let routes = Router::new()
    .route("/health", get(health))
    .route("/beats", post(beat))
    .route("/room-holdings/{room}", get(room_holding))
    .route("/events", get(events::stream))
    .route(room_queue::PATH, post(room_queue::ask));
  let guarded = match &face {
    Some(face) => face.guard_screens(screens),
    None => screens,
  };
  let routes = routes
    .merge(guarded)
    .route_layer(middleware::from_fn_with_state(Arc::clone(&app), callers::admit));
  let routes = match &face {
    Some(face) => routes.merge(face.router()),
    None => routes,
  };
  routes.fallback(|| async { ApiError::no_route() }).with_state(app)
}

/// The routes the screens call, which the console face guards where one stands.
fn screens() -> Router<Arc<App>> {
  Router::new()
    .route("/sources", get(sources::list))
    .route("/choices/{kind}", get(choices::list))
    .route("/sources/{source}/find", get(sources::find))
    .route("/projects", get(projects::list).post(projects::create))
    .route("/projects/last-talked", get(projects::last_talked))
    .route("/projects/rooms", get(projects::rooms))
    .route("/projects/marks", get(marks::list))
    .route("/projects/{id}/marks", put(marks::set))
    .route("/projects/{id}", get(projects::show).patch(projects::change).delete(projects::delete))
    .route(
      "/projects/{id}/picture",
      get(pictures::picture)
        .put(pictures::set_picture)
        .delete(pictures::drop_picture)
        .layer(DefaultBodyLimit::max(pictures::PICTURE_MAX)),
    )
    .route("/projects/{id}/archive", post(projects::archive))
    .route("/projects/{id}/restore", post(projects::restore))
    .route("/projects/{id}/handover", post(projects::handover))
    .route("/projects/{id}/members", get(members::list))
    .route("/projects/{id}/members/{account}", put(members::set).delete(members::unset))
    .route("/projects/{id}/units", get(members::units))
    .route("/projects/{id}/units/{unit}", put(members::join).delete(members::leave))
    .route("/projects/{id}/linked-rooms", get(linked_rooms::list))
    .route(
      "/projects/{id}/linked-rooms/{room}",
      put(linked_rooms::link).delete(linked_rooms::unlink),
    )
    .route("/projects/{id}/room/supervisors", get(supervisors::standing).post(supervisors::bring))
    .route("/projects/{id}/room/supervisors/{supervisor}", delete(supervisors::take_out))
    .route(
      "/projects/{id}/room/supervisors/{supervisor}/settings",
      get(supervisor_settings::read)
        .patch(supervisor_settings::change)
        .delete(supervisor_settings::forget),
    )
    .route(
      "/projects/{id}/room/supervisors/{supervisor}/settings/models",
      get(supervisor_settings::models),
    )
    .route("/projects/{id}/room/supervisor-choices", get(supervisors::choices))
    .route("/projects/{id}/own-supervisors", post(own_supervisors::make))
    .route("/projects/{id}/own-supervisors/choices", get(own_supervisors::choices))
    .route(
      "/projects/{id}/own-supervisors/{supervisor}",
      get(own_supervisors::show)
        .patch(own_supervisors::change)
        .delete(own_supervisors::delete),
    )
    .route("/projects/{id}/context", get(context::context).put(context::write_context))
    .route("/projects/{id}/context/versions", get(context::context_versions))
    .route("/projects/{id}/goals", get(goals::list).post(goals::create))
    .route(
      "/projects/{id}/goals/{goal}",
      get(goals::show).patch(goals::change).delete(goals::remove),
    )
    .route("/projects/{id}/tags", get(tags::list).post(tags::create))
    .route("/projects/{id}/tags/{tag}", axum::routing::patch(tags::change).delete(tags::remove))
    .route("/projects/{id}/checklist", get(checklist::list).post(checklist::create))
    .route(
      "/projects/{id}/checklist/{entry}",
      axum::routing::patch(checklist::change).delete(checklist::remove),
    )
    .route("/projects/{id}/jobs", get(jobs::list))
    .route("/projects/{id}/jobs/{job}/tags", put(jobs::set_tags))
    .route("/projects/{id}/issues", get(issues::list).post(issues::create))
    .route("/projects/{id}/issues/{issue}", get(issues::show).patch(issues::change))
    .route("/projects/{id}/issues/{issue}/comments", post(issues::comment))
    .route("/projects/{id}/issues/{issue}/todos", post(issues::todo))
    .route("/projects/{id}/items", get(items::list).post(items::create))
    .route("/projects/{id}/items/{item}", axum::routing::patch(items::change).delete(items::delete))
    .route("/projects/{id}/sections", get(items::sections).post(items::add_section))
    .route(
      "/projects/{id}/sections/{section}",
      axum::routing::patch(items::change_section).delete(items::delete_section),
    )
    .route("/projects/{id}/workers", get(workers::list).post(workers::declare))
    .route("/projects/{id}/workers/{agent}", delete(workers::take_off).patch(workers::rest))
    .route("/projects/{id}/repositories", get(repositories::list))
    .route(
      "/projects/{id}/repositories/{repository}",
      put(repositories::include).delete(repositories::leave_out),
    )
    .route("/projects/{id}/todos", get(todos::list).post(todos::create).patch(todos::move_items))
    .route("/projects/{id}/todos/{item}", axum::routing::patch(todos::change))
    .route("/projects/{id}/unsorted", get(sorting::list))
    .route("/projects/{id}/todos/{item}/close", post(todos::close))
    .route("/projects/{id}/brief", get(brief::show))
    .route("/projects/{id}/notices", get(notices::list))
    .route("/projects/{id}/notices/checks/{item}", delete(notices::check_done))
    .route("/projects/{id}/open", get(sources::opening))
    .route("/projects/{id}/items/{item}/text", get(sources::text))
    .merge(owned::routes())
}

/// Ready once the store answers; the units the service calls are no part of it (`docs/api.md`, 「Health」).
async fn health(State(app): State<Arc<App>>, headers: HeaderMap) -> Answer<Json<Health>> {
  credential(&app, &headers)?;
  let reason = app.store.version().err();
  Ok(Json(Health {
    ready: reason.is_none(),
    reason,
    version: crate::VERSION.to_owned(),
  }))
}

/// `GET /room-holdings/{room}` (`docs/api.md`, 「Rooms named」).
async fn room_holding(
  State(app): State<Arc<App>>,
  headers: HeaderMap,
  Path(room): Path<i64>,
) -> Answer<Json<RoomHeld>> {
  credential(&app, &headers)?;
  Ok(Json(RoomHeld {
    rows: app.store.room_held(room)?,
  }))
}

/// `POST /beats`: one beat now, for the service token alone.
async fn beat(State(app): State<Arc<App>>, headers: HeaderMap) -> Answer<axum::http::StatusCode> {
  if credential(&app, &headers)? != Credential::Service || headers.contains_key("holder-name") {
    return Err(
      ApiError::of("forbidden", "A beat is run on the service token alone.")
        .who_may("the deployment")
        .next("Wait for the next beat."),
    );
  }
  crate::steps::beat(&app, true, true, true).await;
  Ok(axum::http::StatusCode::NO_CONTENT)
}
