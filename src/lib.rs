//! The project service: the space one undertaking is carried on in, its links to what other units keep, its
//! own words, its workers, its queue and its room, answered on its own port (`docs/design.md`, `docs/api.md`).

pub mod access;
pub mod api;
pub mod app;
pub mod asked;
pub mod attached;
pub mod brief;
pub mod callers;
pub mod choices;
pub mod console;
pub mod context;
pub mod declared;
pub mod departed;
pub mod directory;
pub mod error;
pub mod events;
pub mod goals;
pub mod goals_carry;
pub mod items;
pub mod jobs;
pub mod linked_rooms;
pub mod marks;
pub mod members;
pub mod model;
pub mod notices;
pub mod own;
pub mod own_supervisors;
pub mod owned;
pub mod owners;
pub mod peers;
pub mod pictures;
pub mod projects;
pub mod repositories;
pub mod room;
pub mod room_queue;
pub mod routing;
pub mod settings;
pub mod sorting;
pub mod sources;
pub mod steps;
pub mod store;
pub mod supervisor_settings;
pub mod supervisors;
pub mod tags;
pub mod talks;
pub mod todos;
pub mod tool_env;
pub mod upstream;
pub mod wire;
pub mod workers;

use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;

use crate::api::router;
use crate::app::App;
use crate::settings::Settings;
use crate::store::Store;

/// The version this build answers with: the set's, which the testbed hands the build as `BMO_VERSION`, else
/// the manifest's placeholder (bmo-chat's `docs/conventions.md`, 「Versions」).
pub const VERSION: &str = match option_env!("BMO_VERSION") {
  Some(version) => version,
  None => env!("CARGO_PKG_VERSION"),
};

/// How long a declaration the account service did not take waits before it is made again.
const DECLARE_PAUSE: Duration = Duration::from_secs(5);

/// Opens the store and answers the routes on the settings' address until the process is told to stop.
pub async fn serve(settings: Settings) -> Result<(), String> {
  let listener = TcpListener::bind(settings.server.listen)
    .await
    .map_err(|why| format!("{} could not be listened on: {why}", settings.server.listen))?;
  serve_on(settings, listener, bmo_app_service::shutdown_signal()).await
}

/// The service on a listener already bound, until `stop` resolves.
pub async fn serve_on(
  settings: Settings,
  listener: TcpListener,
  stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), String> {
  let store = Store::open(&settings.store_path())?;
  let app = App::new(settings, store)?;
  let beat = tokio::spawn(steps::run(Arc::clone(&app)));
  let declaring = tokio::spawn(declared::keep_declared(Arc::new(app.settings.clone()), DECLARE_PAUSE));
  let hooked = Arc::clone(&app);
  let registration = tokio::spawn(async move {
    let base = hooked.settings.base_address();
    let token = &hooked.settings.server.token;
    room_queue::register(&hooked.agency, &base, token, room_queue::FIRST_WAIT).await;
  });
  let following = tokio::spawn(talks::follow(Arc::clone(&app), talks::FIRST_WAIT));
  let running_work = bmo_app_service::manifest!()?.running_work;
  // An empty console credential reaches nothing, so no face stands to be reached.
  let face = if app.settings.console.token.is_empty() {
    eprintln!("bmo-project: the console face is not served: no console credential is set");
    None
  } else {
    match console::face(&app.settings.console.folder, &app) {
      Ok(face) => Some(face),
      Err(why) => {
        eprintln!("bmo-project: the console face is not served: {why}");
        None
      }
    }
  };
  let stopping = Arc::clone(&app);
  let served = bmo_app_service::serve_as_until(listener, router(app, face), running_work, async move {
    stop.await;
    stopping.events.stop();
  })
  .await
  .map_err(|why| why.to_string());
  beat.abort();
  declaring.abort();
  registration.abort();
  following.abort();
  served
}
