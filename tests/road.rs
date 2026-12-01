//! The road the project service's calls to another unit travel: the unit's socket beside its port where
//! one answers on this machine, its address everywhere else (`docs/api.md`, 「Calls it makes」).
//!
//! Every unit is reached through one `Upstream`, which builds its client from the address the settings
//! give it, so the road is checked from that one place: a stand-in unit answers a read with the road it was
//! reached by.

use axum::Router;
use axum::routing::get;
use bmo_project::upstream::Upstream;
use serde_json::{Value, json};

/// A stand-in unit, answering the route with the road it was reached by.
fn answered_on(road: &'static str) -> Router {
  Router::new().route("/road", get(move || async move { axum::Json(json!({ "by": road })) }))
}

/// The road the stand-in named in its answer.
async fn road_a_call_took(base: &str) -> String {
  let unit = Upstream::at("a unit", base, "unit-token");
  let answer: Value = unit.get("/road").await.expect("the unit answered");
  answer["by"].as_str().expect("the answer named its road").to_owned()
}

#[tokio::test]
async fn a_call_to_a_unit_with_a_socket_beside_its_port_is_answered_on_that_socket() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  let sockets = bmo_app_transport::beside(&listener);
  let held = sockets.into_iter().next().expect("the socket beside the port");
  // The road is answered by the listener and the path kept by its standing: the test serves on the
  // one and clears the other once its own assertion has run.
  let (on_socket, standing) = held.into_parts();
  let over_address = tokio::spawn(async move { axum::serve(listener, answered_on("address")).await });
  let over_socket = tokio::spawn(async move { axum::serve(on_socket, answered_on("socket")).await });

  let said = road_a_call_took(&base).await;

  assert_eq!(said, "socket", "the call reached the unit by its socket");
  over_address.abort();
  over_socket.abort();
  drop(standing);
}

#[tokio::test]
async fn a_call_to_a_unit_with_no_socket_beside_its_port_is_answered_on_its_address() {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let base = format!("http://{}", listener.local_addr().unwrap());
  if let Some(standing) = bmo_app_transport::path_for(&base) {
    let _ = std::fs::remove_file(standing);
  }
  let over_address = tokio::spawn(async move { axum::serve(listener, answered_on("address")).await });

  let said = road_a_call_took(&base).await;

  assert_eq!(said, "address", "with no socket the address carries the call");
  over_address.abort();
}
