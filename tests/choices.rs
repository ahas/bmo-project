//! What a project's screen offers to choose from (`docs/api.md`, 「Choices」), each kind read for the caller.

use serde_json::{Value, json};

use crate::support::answered;
use crate::world::World;

fn values(answer: &Value) -> Vec<String> {
  answer["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|choice| choice["value"].as_str().unwrap().to_owned())
    .collect()
}

#[tokio::test]
async fn the_people_and_units_offered_are_the_callers_own_companys_and_match_the_words() {
  let world = World::start("choices-people").await;

  let (status, people) = answered(world.as_person("GET", "/choices/people?q=bo", "4")).await;

  assert_eq!(status, 200, "{people}");
  assert_eq!(values(&people), ["3"]);
  assert_eq!(people["items"][0]["label"], "Bo Builder");
  assert_eq!(people["items"][0]["description"], "Development · Engineer");

  let (_, elsewhere) = answered(world.as_person("GET", "/choices/people", "9")).await;

  assert_eq!(values(&elsewhere), ["9"], "another company's caller sees their own people alone");

  let (status, units) = answered(world.as_person("GET", "/choices/units", "4")).await;

  assert_eq!(status, 200, "{units}");
  assert_eq!(values(&units), ["1", "10", "11"]);
  assert_eq!(units["items"][2]["description"], "Company › Development");

  let (_, found) = answered(world.as_person("GET", "/choices/units?q=plat", "4")).await;

  assert_eq!(values(&found), ["11"]);
}

#[tokio::test]
async fn roles_models_repositories_and_agents_are_offered_as_agency_answers_the_caller() {
  let world = World::start("choices-agency").await;
  let project = world.project("4", json!({ "name": "Launch" })).await;

  // A worker of the caller's own, so their agents and the models those run are offered.
  let (status, _) = answered(
    world
      .as_person("POST", &format!("/projects/{project}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "provider": "registered", "model": "model-b" } })),
  )
  .await;

  assert_eq!(status, 201);

  let (_, roles) = answered(world.as_person("GET", "/choices/roles", "4")).await;

  assert_eq!(values(&roles), ["coder", "writer"]);
  assert_eq!(roles["items"][0]["label"], "Coder");

  let (_, models) = answered(world.as_person("GET", "/choices/models", "4")).await;

  assert_eq!(values(&models), ["model-b", "local-flash"]);

  let (_, of_role) = answered(world.as_person("GET", "/choices/models?role=writer", "4")).await;

  assert!(values(&of_role).is_empty(), "no agent of the role runs a model");

  let (_, agents) = answered(world.as_person("GET", "/choices/agents?role=coder", "4")).await;

  assert_eq!(values(&agents), ["coder-4-new"]);

  let (_, theirs) = answered(world.as_person("GET", "/choices/agents", "3")).await;

  assert!(values(&theirs).is_empty(), "another person's agents are not offered");

  let (_, repositories) = answered(world.as_person("GET", "/choices/repositories?q=app", "4")).await;

  assert_eq!(values(&repositories), ["app"]);

  let (status, refused) = answered(world.as_person("GET", "/choices/planets", "4")).await;

  assert_eq!((status.as_u16(), refused["code"].as_str()), (404, Some("not-found")));
}

#[tokio::test]
async fn an_agent_agency_answers_with_no_switch_is_no_offer_but_a_failure_naming_it() {
  let world = World::start("choices-no-enabled").await;
  world.agency.answer(
    "GET",
    "/role-agents",
    200,
    json!({ "items": [{ "name": "coder-4-old", "role": "coder", "model": "model-b" }] }),
  );

  let (status, refused) = answered(world.as_person("GET", "/choices/agents", "4")).await;

  assert_eq!(status.as_u16(), 502, "{refused}");
  assert_eq!(refused["code"], "unreachable");
  let said = refused["error"].as_str().unwrap();
  assert!(said.contains("coder-4-old") && said.contains("enabled"), "{said}");
}
