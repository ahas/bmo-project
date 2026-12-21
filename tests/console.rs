//! The console face (`docs/api.md`, 「The console face」): the manifest the service serves, read through bmo-ui's own
//! reading of the contract on the release the client vendors, and the guard it lays over the screens' routes. The
//! face's own rules are bmo-console-face's tests'.

use axum::http::StatusCode;
use bmo_console_face::read_manifest;
use serde_json::json;

use crate::support::{CONSOLE, TOKEN, answered, release_layer, vendored_release};
use crate::world::World;

#[tokio::test]
async fn the_served_manifest_is_read_by_the_contract_on_the_vendored_release() {
  let world = World::start("manifest").await;

  let (status, served) = answered(world.ran.call("GET", "/console-manifest", CONSOLE)).await;
  assert_eq!(status, StatusCode::OK, "{served}");
  let read = read_manifest(&served, &vendored_release()).unwrap_or_else(|why| panic!("{why}"));
  assert_eq!(read["layer"], release_layer());
  assert_eq!(read["name"], "project");
  assert_eq!(read["screenPath"], "/project");
  assert_eq!(read["serviceName"], "project");
  assert_eq!(read["role"], "member");
  assert_eq!(read["ownerKey"], true);
  assert_eq!(read["events"], true);
  assert_eq!(read["sidebarUnread"], json!({ "path": "/projects/rooms", "field": "unread" }));

  // The face takes a unit's key, so the service's own token is a bearer it does not admit.
  let (refused, _) = answered(world.ran.call("GET", "/console-manifest", TOKEN)).await;
  assert_eq!(refused, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_guard_holds_a_console_call_to_its_role_and_owner_key() {
  let world = World::start("guard").await;
  let id = world.project("4", json!({ "name": "Guarded" })).await;
  let path = format!("/projects/{id}");

  let (no_key, _) = answered(world.ran.call("GET", &path, CONSOLE).header("Owner-Role", "member")).await;
  let (no_role, _) = answered(world.ran.call("GET", &path, CONSOLE).header("Owner-Key", "4")).await;
  let (reader, _) = answered(world.as_person("GET", &path, "4")).await;
  let (agent, _) = answered(world.as_agent("GET", &path, "u4")).await;

  assert_eq!(no_key, StatusCode::FORBIDDEN);
  assert_eq!(no_role, StatusCode::FORBIDDEN);
  assert_eq!(reader, StatusCode::OK);
  assert_eq!(agent, StatusCode::OK);
}
