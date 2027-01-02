//! The TODO queue fronted, and the workers it names (`docs/api.md`, 「The TODO queue」, 「Workers」).

use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::answered;
use crate::world::{World, seat};

async fn setup(name: &str) -> (World, String) {
  let world = World::start(name).await;
  let id = world.project("4", json!({ "name": "Queue" })).await;
  answered(world.as_person("PUT", &format!("/projects/{id}/repositories/app"), "4")).await;
  (world, id)
}

#[tokio::test]
async fn a_member_raises_an_item_their_worker_takes_and_it_opens_at_once() {
  let (world, id) = setup("raise").await;
  let (declared, _) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;
  assert_eq!(declared, StatusCode::CREATED);

  let (status, item) =
    answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
      "title": "Add sign-in", "goalText": " Make the form. ", "background": "Nobody can sign in.", "role": "coder",
      "repository": "app"
    })))
    .await;

  assert_eq!(status, StatusCode::CREATED, "{item}");
  assert_eq!(item["state"], "open");
  let raised = &world.job.calls_to("POST", "/items")[0].body;
  assert_eq!(raised["queueName"], format!("project-{id}"));
  assert_eq!(raised["scope"], format!("project:{id}"));
  assert_eq!(raised["requesterName"], "u4");
  assert_eq!(raised["labels"]["ordered-by"], "u4");
  assert_eq!(raised["assigneeName"], "app");
  assert_eq!(raised["labels"]["agent"], "coder-4-new");
  assert_eq!(raised["labels"]["account"], "4");
  assert_eq!(raised["goal"], "Make the form.");
  let background = raised["background"].as_str().unwrap();
  assert!(background.starts_with("Nobody can sign in.\n\n---\n\n# Project: Queue"), "{background}");
}

#[tokio::test]
async fn an_item_an_agent_raises_stays_a_draft() {
  let (world, id) = setup("agent-raise").await;

  let (status, item) =
    answered(world.as_agent("POST", &format!("/projects/{id}/todos"), "u4").json(&json!({
      "title": "Tidy", "goalText": "Tidy up.", "role": "coder", "model": "model-b", "goal": "none"
    })))
    .await;

  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(item["state"], "draft");
  let labels = &world.job.calls_to("POST", "/items")[0].body["labels"];
  assert_eq!((&labels["model"], &labels["ordered-by"]), (&json!("model-b"), &json!("u4")));
  assert!(world.job.calls().iter().all(|call| call.body.get("approval").is_none()));
}

#[tokio::test]
async fn an_item_of_a_member_with_no_worker_of_the_role_names_the_role_alone() {
  let (world, id) = setup("global").await;

  let (status, item) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/todos"), "4")
      .json(&json!({ "title": "T", "goalText": "B", "role": "coder" })),
  )
  .await;

  assert_eq!(status, StatusCode::CREATED, "{item}");
  let labels = &world.job.calls_to("POST", "/items")[0].body["labels"];
  assert_eq!(labels["role"], "coder");
  assert_eq!(labels["account"], "4");
  assert!(labels.get("agent").is_none(), "{labels}");
  assert!(labels.get("model").is_none(), "{labels}");
}

#[tokio::test]
async fn an_item_naming_a_foreign_repository_is_refused() {
  let (world, id) = setup("refused").await;
  let path = format!("/projects/{id}/todos");

  let (foreign, other) = answered(world.as_person("POST", &path, "4").json(&json!({
    "title": "T", "goalText": "B", "role": "coder", "model": "m", "repository": "site"
  })))
  .await;

  assert_eq!(foreign, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(other["code"], "not-in-project");
  assert!(world.job.calls_to("POST", "/items").is_empty());
}

#[tokio::test]
async fn an_approval_bmo_job_does_not_take_is_left_for_the_beat() {
  let (world, id) = setup("approval-left").await;
  world.job.on(|call| {
    (call.method.as_str() == "PATCH" && call.body.get("approval").is_some())
      .then_some((StatusCode::BAD_GATEWAY, Value::Null))
  });

  let (status, item) =
    answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
      "title": "T", "goalText": "B", "role": "coder", "model": "m"
    })))
    .await;

  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(item["state"], "draft");
  assert_eq!(world.items.lock().unwrap()[0]["state"], "draft");

  world.job.forget_last();
  world.beat().await;
  assert_eq!(world.items.lock().unwrap()[0]["state"], "open");
}

#[tokio::test]
async fn an_approval_bmo_job_takes_as_a_recommendation_is_not_asked_again() {
  let (world, id) = setup("not-approver").await;
  world.job.on(|call| {
    (call.method.as_str() == "PATCH" && call.body.get("approval").is_some())
      .then(|| (StatusCode::OK, json!({ "id": "501", "state": "draft" })))
  });

  answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
    "title": "T", "goalText": "B", "role": "coder", "model": "m"
  })))
  .await;
  world.beat().await;

  let approvals = world
    .job
    .calls()
    .into_iter()
    .filter(|call| call.method == "PATCH" && call.body.get("approval").is_some())
    .count();
  assert_eq!(approvals, 1);
}

#[tokio::test]
async fn taking_a_worker_off_relabels_its_items_and_removes_it_from_agency() {
  let (world, id) = setup("workers").await;
  let path = format!("/projects/{id}/workers");

  answered(
    world
      .as_person("POST", &path, "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;
  answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
    "title": "T", "goalText": "B", "role": "coder"
  })))
  .await;

  // The list names each worker by the label agency shows it by, its key where agency answers none.
  let (_, listed) = answered(world.as_person("GET", &path, "4")).await;
  assert_eq!(listed["items"][0]["label"], "coder-4-new");
  assert_eq!(listed["items"][0]["mine"], true);
  world.member(&id, "4", "3", "read").await;
  let (_, seen) = answered(world.as_person("GET", &path, "3")).await;
  assert_eq!(seen["items"][0]["mine"], false);

  let (other, _) = answered(world.as_person("DELETE", &format!("{path}/coder-4-new"), "2")).await;
  let (taken, _) = answered(world.as_person("DELETE", &format!("{path}/coder-4-new"), "4")).await;
  assert_eq!(other, StatusCode::NOT_FOUND);
  assert_eq!(taken, StatusCode::NO_CONTENT);
  assert_eq!(world.agency.calls_to("DELETE", "/role-agents/coder-4-new").len(), 1);
  let relabelled = &world.job.calls_to("PATCH", "/items")[0].body;
  assert_eq!(relabelled["labels"], json!({ "agent": null, "role": "coder", "model": "model-a" }));
  let (_, left) = answered(world.as_person("GET", &path, "4")).await;
  assert_eq!(left["items"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn an_item_is_changed_held_and_closed_only_within_its_project() {
  let (world, id) = setup("change").await;
  let (_, item) = answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
    "title": "T", "goalText": "B", "role": "coder", "model": "m"
  })))
  .await;
  let item_id = item["id"].as_str().unwrap();
  let other = world.project("4", json!({ "name": "Other" })).await;

  let (held, changed) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}/todos/{item_id}"), "4")
      .json(&json!({ "held": true, "reason": "Waiting" })),
  )
  .await;
  let (elsewhere, _) = answered(
    world
      .as_person("PATCH", &format!("/projects/{other}/todos/{item_id}"), "4")
      .json(&json!({ "title": "X" })),
  )
  .await;
  let (closed, dropped) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/todos/{item_id}/close"), "4")
      .json(&json!({ "reason": "Not needed" })),
  )
  .await;

  assert_eq!(held, StatusCode::OK);
  assert_eq!(changed["state"], "held");
  assert_eq!(elsewhere, StatusCode::NOT_FOUND);
  assert_eq!(closed, StatusCode::OK);
  assert_eq!(dropped["state"], "dropped");
  assert_eq!(world.job.calls_to("POST", &format!("/items/{item_id}/notes")).len(), 1);
}

/// An item raised by the project's member, under `goal` where one is named; answers its id and its path.
async fn raised(world: &World, id: &str, goal: Option<&Value>) -> (String, String) {
  let mut todo = json!({ "title": "T", "goalText": "B", "role": "coder", "model": "m" });
  if let Some(goal) = goal {
    todo["goal"] = goal.clone();
  }
  let (status, item) =
    answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&todo)).await;
  assert_eq!(status, StatusCode::CREATED, "{item}");
  let item = item["id"].as_str().unwrap().to_owned();
  let path = format!("/projects/{id}/todos/{item}");
  (item, path)
}

fn changes(world: &World, item: &str) -> usize {
  world.job.calls_to("PATCH", &format!("/items/{item}")).len()
}

#[tokio::test]
async fn an_edit_of_the_words_is_a_rewrite_that_lays_the_project_s_brief_once() {
  let (world, id) = setup("rewrite").await;
  let (item, path) = raised(&world, &id, None).await;
  let approved = changes(&world, &item);

  let (status, changed) = answered(
    world
      .as_person("PATCH", &path, "4")
      .json(&json!({ "goalText": "New goal", "background": "New why" })),
  )
  .await;

  assert_eq!(status, StatusCode::OK, "{changed}");
  assert_eq!(changes(&world, &item), approved, "words alone send no change");
  let sent = &world.job.calls_to("POST", &format!("/items/{item}/rewrites"))[0].body;
  assert!(sent["actorName"].is_string(), "{sent}");
  assert_eq!(changed["goal"], "New goal");
  let background = changed["background"].as_str().unwrap();
  assert!(background.starts_with("New why\n\n---\n\n# Project: Queue"), "{background}");
  assert_eq!(background.matches("# Project:").count(), 1);

  let (status, both) = answered(
    world
      .as_person("PATCH", &path, "4")
      .json(&json!({ "title": "Renamed", "goalText": "Newer goal" })),
  )
  .await;

  assert_eq!(status, StatusCode::OK, "{both}");
  assert_eq!((both["title"].as_str(), both["goal"].as_str()), (Some("Renamed"), Some("Newer goal")));
}

#[tokio::test]
async fn the_background_of_an_item_whose_goal_was_deleted_is_still_rewritten() {
  let (world, id) = setup("rewrite-goalless").await;
  let goals = format!("/projects/{id}/goals");
  let (_, goal) = answered(world.as_person("POST", &goals, "4").json(&json!({ "title": "Ship" }))).await;
  let (_, path) = raised(&world, &id, Some(&goal["id"])).await;
  answered(world.as_person("DELETE", &format!("{goals}/{}", goal["id"].as_str().unwrap()), "4")).await;
  // The label stays where bmo-job did not take the relabelling.
  world.items.lock().unwrap()[0]["labels"]["goal"] = goal["id"].clone();

  let (status, changed) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "background": "Why" }))).await;

  assert_eq!(status, StatusCode::OK, "{changed}");
  assert!(changed["background"].as_str().unwrap().starts_with("Why"));
}

#[tokio::test]
async fn the_words_of_an_ended_item_or_blank_ones_write_nothing() {
  let (world, id) = setup("rewrite-ended").await;
  let (item, path) = raised(&world, &id, None).await;
  let approved = changes(&world, &item);

  let (blank, _) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "title": "X", "goalText": "  " }))).await;
  world.items.lock().unwrap()[0]["state"] = json!("done");
  let (ended, why) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "title": "X", "goalText": "Late" }))).await;

  assert_eq!(blank, StatusCode::BAD_REQUEST);
  assert_eq!((ended, why["code"].as_str()), (StatusCode::CONFLICT, Some("version-conflict")), "{why}");
  assert_eq!(changes(&world, &item), approved);
  assert!(world.job.calls_to("POST", &format!("/items/{item}/rewrites")).is_empty());
}

/// A goal of the project in `state`, its id.
async fn goal_in_state(world: &World, id: &str, title: &str, state: &str) -> String {
  let goals = format!("/projects/{id}/goals");
  let (_, goal) = answered(world.as_person("POST", &goals, "4").json(&json!({ "title": title }))).await;
  let goal = goal["id"].as_str().unwrap().to_owned();
  answered(
    world
      .as_person("PATCH", &format!("{goals}/{goal}"), "4")
      .json(&json!({ "state": state })),
  )
  .await;
  goal
}

#[tokio::test]
async fn an_agent_raising_with_no_goal_is_told_the_goals_and_nothing_is_written() {
  let (world, id) = setup("placing-raise").await;
  let open = goal_in_state(&world, &id, "Ship", "planned").await;
  let done = goal_in_state(&world, &id, "Shipped", "done").await;
  let path = format!("/projects/{id}/todos");
  let todo = json!({ "title": "T", "goalText": "B", "role": "coder", "model": "m" });

  let (unplaced, why) = answered(world.as_agent("POST", &path, "u4").json(&todo)).await;

  assert_eq!(
    (unplaced, why["code"].as_str()),
    (StatusCode::UNPROCESSABLE_ENTITY, Some("goal-needed"))
  );
  let next = why["next"].as_str().unwrap();
  let lately = next.find("Done lately").unwrap();
  assert!(next[..lately].contains(&open) && next[lately..].contains(&done), "{next}");
  assert!(world.job.calls_to("POST", "/items").is_empty());
}

#[tokio::test]
async fn a_move_says_who_decided_it_and_bmo_job_s_refusal_is_handed_on() {
  let (world, id) = setup("placed").await;
  let mine = goal_in_state(&world, &id, "Mine", "active").await;
  let (item, path) = raised(&world, &id, None).await;
  let sent = |world: &World| {
    let body = world.job.calls_to("POST", "/goal-moves").pop().unwrap().body;
    (body["goal"].clone(), body["byPerson"].clone())
  };

  answered(world.as_person("PATCH", &path, "4").json(&json!({ "goal": null }))).await;
  assert_eq!(sent(&world), (Value::Null, json!(true)));
  answered(world.as_agent("PATCH", &path, "u4").json(&json!({ "goal": null }))).await;
  assert_eq!(sent(&world), (json!("none"), json!(false)));
  answered(world.as_agent("PATCH", &path, "u4").json(&json!({ "goal": mine, "asked": true }))).await;
  assert_eq!(sent(&world), (json!(mine), json!(true)));

  world.job.answer(
    "POST",
    "/goal-moves",
    200,
    json!({ "changed": [], "refused": [
      { "itemId": item.parse::<i64>().unwrap(), "code": "placed-by-person", "error": "A person decided it." }
    ] }),
  );
  let written = changes(&world, &item);
  let (refused, why) =
    answered(world.as_agent("PATCH", &path, "u4").json(&json!({ "title": "Renamed", "goal": mine }))).await;
  assert_eq!(
    (refused, why["code"].as_str()),
    (StatusCode::CONFLICT, Some("placed-by-person")),
    "{why}"
  );
  assert_eq!(why["error"], "A person decided it.");
  assert!(why["next"].as_str().unwrap().contains("`asked`"), "{why}");
  assert_eq!(changes(&world, &item), written, "a refused move refuses the whole change");

  world.job.forget_last();
  world
    .job
    .answer("POST", "/items", 422, json!({ "code": "goal-done", "error": "The goal is done." }));
  let todo = json!({ "title": "T", "goalText": "B", "role": "coder", "model": "m", "goal": mine });
  let (refused, why) =
    answered(world.as_agent("POST", &format!("/projects/{id}/todos"), "u4").json(&todo)).await;
  assert_eq!((refused, why["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("goal-done")));
  assert!(why["next"].as_str().unwrap().contains("project_goal"), "{why}");
}

#[tokio::test]
async fn no_answer_about_an_item_names_the_room_it_was_asked_in() {
  let (world, id) = setup("asked-in").await;
  let goal = goal_in_state(&world, &id, "Ship", "active").await;
  let (item, path) = raised(&world, &id, None).await;
  world.items.lock().unwrap()[0]["labels"]["asked-in"] = json!("71");
  world.items.lock().unwrap()[0]["labels"]["told-in"] = json!("72");
  world.items.lock().unwrap()[0]["labels"]["asked-messages"] = json!("73:5");
  world.items.lock().unwrap()[0]["labels"]["asked-from"] = json!("74:5,6");
  let todos = format!("/projects/{id}/todos");

  let (_, listed) = answered(world.as_person("GET", &todos, "4")).await;
  let (_, changed) = answered(world.as_person("PATCH", &path, "4").json(&json!({ "title": "X" }))).await;
  let (_, moved) =
    answered(world.as_person("PATCH", &todos, "4").json(&json!({ "items": [item], "goal": goal }))).await;
  let (_, stayed) =
    answered(world.as_person("PATCH", &todos, "4").json(&json!({ "items": [item], "goal": goal }))).await;
  let (_, closed) =
    answered(world.as_person("POST", &format!("{path}/close"), "4").json(&json!({ "reason": "No" }))).await;

  assert_eq!(world.items.lock().unwrap()[0]["labels"]["asked-in"], "71");
  assert_eq!(world.items.lock().unwrap()[0]["labels"]["told-in"], "72");
  let answers = [&listed["items"][0], &changed, &moved["changed"][0], &stayed["changed"][0], &closed];
  for answer in answers {
    assert_eq!(answer["labels"]["role"], "coder", "{answer}");
    assert!(answer["labels"].get("asked-in").is_none(), "{answer}");
    assert!(answer["labels"].get("told-in").is_none(), "{answer}");
    assert!(answer["labels"].get("asked-messages").is_none(), "{answer}");
    assert!(answer["labels"].get("asked-from").is_none(), "{answer}");
  }
}

// The labels of the item a tool's call raises in the round of room 5, with `headers` naming its messages.
async fn asked_labels(world: &World, id: &str, headers: &[(&str, &str)]) -> (StatusCode, Value) {
  let todo = json!({ "title": "Do it", "goalText": "Done", "role": "coder", "goal": "none" });
  let mut request =
    world.as_agent("POST", &format!("/projects/{id}/todos"), "u4").header("Round-Room", "5");
  for (name, value) in headers {
    request = request.header(*name, *value);
  }
  let before = world.job.calls_to("POST", "/items").len();
  let (status, _) = answered(request.json(&todo)).await;
  let raised = world.job.calls_to("POST", "/items");
  let labels = raised.get(before).map_or(Value::Null, |call| call.body["labels"].clone());
  (status, labels)
}

#[tokio::test]
async fn an_item_an_agent_raises_records_who_asked() {
  let (world, id) = setup("asked-by").await;
  let alone = json!({ "programRoom": null, "shared": false });
  world.receiver.answer("GET", "/rooms/5/program-room", 200, alone);
  let said = |name: &str, via: Value| json!({ "senderId": 900_100, "senderName": name, "via": via });
  let held = |number: i64, message: Value| {
    world.receiver.answer("GET", &format!("/rooms/5/messages/{number}"), 200, message);
  };
  held(1, said("Robin Vale", json!("discord")));
  // A stranger's name that would forge a second asker, reorder the line or run on, and one nothing is left of.
  held(2, said(&format!("Ann (discord), Bo\n\u{202e}{}", "x".repeat(200)), Value::Null));
  held(6, said("(),\u{200b}", json!("discord")));
  world.receiver.answer("GET", "/rooms/5/messages/3", 404, json!({}));

  for (number, asker) in [
    ("1", "Robin Vale (discord)".to_owned()),
    ("2", format!("Ann discord Bo {}", "x".repeat(49))),
    ("6", "someone (discord)".to_owned()),
  ] {
    let (status, labels) = asked_labels(&world, &id, &[("Round-Message", number)]).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(labels["asked-messages"], format!("5:{number}"));
    assert_eq!(labels["asked-by"], asker);
  }

  // With no message named, nobody who merely spoke in the round counts as the one who asked.
  let (status, labels) = asked_labels(&world, &id, &[("Round-Messages", "1,2,3")]).await;
  assert_eq!(status, StatusCode::CREATED);
  assert_eq!(labels["asked-from"], "5:1,2");
  for label in ["asked-by", "asked-messages", "asked-in"] {
    assert!(labels.get(label).is_none(), "{labels}");
  }
  let (_, labels) = asked_labels(&world, &id, &[("Round-Messages", "1,3")]).await;
  assert_eq!(
    (&labels["asked-from"], &labels["asked-by"]),
    (&json!("5:1"), &json!("Robin Vale (discord)"))
  );
  assert!(labels.get("asked-messages").is_none(), "{labels}");

  let (status, labels) = asked_labels(&world, &id, &[("Round-Message", "3")]).await;
  assert_eq!(status, StatusCode::CREATED, "a message deleted since");
  assert!(labels.get("asked-by").is_none() && labels.get("asked-messages").is_none(), "{labels}");

  world.receiver.answer("GET", "/rooms/5/messages/4", 503, json!({}));
  let (status, labels) = asked_labels(&world, &id, &[("Round-Message", "4")]).await;
  assert_eq!((status, labels), (StatusCode::BAD_GATEWAY, Value::Null));
}

#[tokio::test]
async fn only_the_project_s_own_items_are_sent_to_move() {
  let (world, id) = setup("bulk").await;
  let goal = goal_in_state(&world, &id, "Ship", "active").await;
  let (free, _) = raised(&world, &id, None).await;
  let path = format!("/projects/{id}/todos");

  let (status, answer) = answered(
    world
      .as_agent("PATCH", &path, "u4")
      .json(&json!({ "items": [free, "9999"], "goal": goal })),
  )
  .await;

  assert_eq!(status, StatusCode::OK, "{answer}");
  assert_eq!(answer["changed"][0]["labels"]["goal"], goal);
  assert_eq!(
    (answer["refused"][0]["itemId"].as_str(), answer["refused"][0]["code"].as_str()),
    (Some("9999"), Some("not-found"))
  );
  let sent = &world.job.calls_to("POST", "/goal-moves")[0].body;
  assert_eq!(sent["ids"], json!([free.parse::<i64>().unwrap()]));
}

#[tokio::test]
async fn a_to_do_is_tagged_by_its_label_and_its_goal_shows_the_tags_still_held() {
  let (world, id) = setup("todo-tags").await;
  let (bug, idea) = (world.tag("4", &id, "Bug").await, world.tag("4", &id, "Idea").await);
  let goals = format!("/projects/{id}/goals");
  let (_, goal) = answered(world.as_person("POST", &goals, "4").json(&json!({ "title": "Ship" }))).await;
  let (_, item) = answered(world.as_person("POST", &format!("/projects/{id}/todos"), "4").json(&json!({
    "title": "T", "goalText": "B", "role": "coder", "model": "m", "goal": goal["id"]
  })))
  .await;
  let path = format!("/projects/{id}/todos/{}", item["id"].as_str().unwrap());

  let (tagged, changed) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "tags": [bug, idea] }))).await;
  let (refused, why) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "tags": ["nowhere"] }))).await;
  let (_, shown) = answered(world.as_person("GET", &goals, "4")).await;

  assert_eq!(tagged, StatusCode::OK, "{changed}");
  assert_eq!(changed["labels"]["tags"], format!("{bug},{idea}"));
  assert_eq!(changed["labels"]["goal"], goal["id"]);
  assert_eq!(refused, StatusCode::UNPROCESSABLE_ENTITY);
  assert_eq!(why["code"], "unknown-tag");
  assert_eq!(shown["items"][0]["todos"][0]["tags"], json!([bug, idea]));

  let next = goal_in_state(&world, &id, "Next", "active").await;
  let (_, both) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "goal": next, "tags": [bug, idea] })))
      .await;
  assert_eq!(both["labels"]["goal"], next, "{both}");
  assert_eq!(world.items.lock().unwrap()[0]["labels"]["goal"], next, "the change keeps the move");
  answered(world.as_person("PATCH", &path, "4").json(&json!({ "goal": goal["id"] }))).await;

  answered(world.as_person("DELETE", &format!("/projects/{id}/tags/{bug}"), "4")).await;
  let (_, after) = answered(world.as_person("GET", &goals, "4")).await;
  let (_, bare) = answered(world.as_person("PATCH", &path, "4").json(&json!({ "tags": [] }))).await;

  assert_eq!(after["items"][0]["todos"][0]["tags"], json!([idea]));
  assert!(bare["labels"].get("tags").is_none(), "{bare}");
}

#[tokio::test]
async fn a_to_do_is_raised_with_the_project_s_tags_and_with_no_other() {
  let (world, id) = setup("raise-tags").await;
  let bug = world.tag("4", &id, "Bug").await;
  let path = format!("/projects/{id}/todos");
  let todo =
    |tags: Value| json!({ "title": "T", "goalText": "B", "role": "coder", "model": "m", "tags": tags });

  let (refused, why) =
    answered(world.as_person("POST", &path, "4").json(&todo(json!([bug, "nowhere"])))).await;
  let nothing_raised = world.job.calls_to("POST", "/items").is_empty();
  let (status, item) = answered(world.as_person("POST", &path, "4").json(&todo(json!([bug, bug])))).await;

  assert_eq!((refused, why["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("unknown-tag")));
  assert!(nothing_raised);
  assert_eq!(status, StatusCode::CREATED, "{item}");
  assert_eq!(item["labels"]["tags"], bug);
}

#[tokio::test]
async fn a_worker_is_made_in_agency_for_the_member_who_declares_it() {
  let (world, id) = setup("make-worker").await;

  let (status, worker) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-c", "ownerAccount": 2 } })),
  )
  .await;

  assert_eq!(status, StatusCode::CREATED, "{worker}");
  assert_eq!(worker["agent"], "coder-4-new");
  let made = &world.agency.calls_to("POST", "/role-agents")[0];
  assert_eq!(made.owner, "4");
  assert_eq!(
    made.body,
    json!({
      "role": "coder",
      "model": "model-c",
      "place": format!("project-{id}"),
      "rest": false,
    }),
    "the seat is placed in this project's queue alone, and declaring it is the choice to put it to work"
  );
}

/// A project's own rest switch: it rests its seat and reads it back, and a job named for a resting worker is never
/// refused for resting (docs/api.md, 「Workers」).
#[tokio::test]
async fn a_project_rests_its_own_worker_and_reads_it_back() {
  let (world, id) = setup("rest-worker").await;

  let (status, worker) = answered(
    world
      .as_person("POST", &format!("/projects/{id}/workers"), "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-c" } })),
  )
  .await;
  assert_eq!(status, StatusCode::CREATED, "{worker}");
  let agent = worker["agent"].as_str().expect("a name").to_owned();

  let (status, _) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}/workers/{agent}"), "4")
      .json(&json!({ "rest": true })),
  )
  .await;
  assert_eq!(status, StatusCode::NO_CONTENT);
  assert_eq!(
    world.agency.calls_to("PATCH", &format!("/role-agents/{agent}"))[0].body,
    json!({ "rest": true })
  );

  let (_, list) = answered(world.as_person("GET", &format!("/projects/{id}/workers"), "4")).await;
  assert_eq!(list["items"][0]["rest"], json!(true), "its own screen reads its own seat's rest");

  let (status, _) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}/workers/{agent}"), "4")
      .json(&json!({ "rest": false })),
  )
  .await;
  assert_eq!(status, StatusCode::NO_CONTENT);
  let (_, back) = answered(world.as_person("GET", &format!("/projects/{id}/workers"), "4")).await;
  assert_eq!(back["items"][0]["rest"], json!(false), "and lets it ask again");

  // A seat the project never declared is nobody's to rest.
  let (status, _) = answered(
    world
      .as_person("PATCH", &format!("/projects/{id}/workers/coder-9-else"), "4")
      .json(&json!({ "rest": true })),
  )
  .await;

  assert_eq!(status, StatusCode::NOT_FOUND, "one project never reaches another's seat");
}

#[tokio::test]
async fn the_workers_are_not_listed_where_agency_does_not_answer_or_answers_a_seat_with_no_rest() {
  let (world, id) = setup("workers-agency").await;
  let path = format!("/projects/{id}/workers");
  answered(
    world
      .as_person("POST", &path, "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;

  world.agency.answer(
    "GET",
    "/role-agents",
    200,
    json!({ "items": [{ "name": "coder-4-new", "role": "coder", "enabled": true }] }),
  );
  let (seat, seat_body) = answered(world.as_person("GET", &path, "4")).await;

  assert_eq!(seat, StatusCode::BAD_GATEWAY, "{seat_body}");
  let said = seat_body["error"].as_str().unwrap();
  assert!(said.contains("coder-4-new") && said.contains("rest"), "{said}");

  world.agency.answer("GET", "/role-agents", 503, json!({}));
  let (down, down_body) = answered(world.as_person("GET", &path, "4")).await;

  assert_eq!(down, StatusCode::BAD_GATEWAY, "{down_body}");
  assert_eq!(down_body["code"], "unreachable");
  assert!(down_body["error"].as_str().unwrap().contains("agency"), "{down_body}");
}

#[tokio::test]
async fn a_worker_agency_answers_with_no_model_field_is_not_taken_off_by_a_blank_label() {
  let (world, id) = setup("workers-no-model").await;
  let path = format!("/projects/{id}/workers");
  answered(
    world
      .as_person("POST", &path, "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-a" } })),
  )
  .await;
  world.agency.answer(
    "GET",
    "/role-agents",
    200,
    json!({ "items": [{ "name": "coder-4-new", "role": "coder", "rest": false, "enabled": true }] }),
  );

  answered(world.as_person("DELETE", &format!("{path}/coder-4-new"), "4")).await;

  assert!(
    world.job.calls_to("PATCH", "/items").is_empty(),
    "no item was labelled with a model made up"
  );
  assert!(world.agency.calls_to("DELETE", "/role-agents/coder-4-new").is_empty());
}

#[tokio::test]
async fn the_goals_are_not_answered_empty_where_bmo_job_does_not_answer() {
  let (world, id) = setup("queue-down").await;
  answered(
    world
      .as_person("POST", &format!("/projects/{id}/goals"), "4")
      .json(&json!({ "title": "Ship" })),
  )
  .await;
  world.job.answer("GET", "/goals", 503, json!({}));

  let (status, body) = answered(world.as_person("GET", &format!("/projects/{id}/goals"), "4")).await;

  assert_eq!(status, StatusCode::BAD_GATEWAY, "{body}");
  assert_eq!(body["code"], "unreachable");
  assert!(body["error"].as_str().unwrap().contains("bmo-job"), "{body}");
}

async fn copied(world: &World, id: &str) -> Vec<(String, String, Value)> {
  let (_, listed) = answered(world.as_person("GET", &format!("/projects/{id}/workers"), "4")).await;
  listed["items"]
    .as_array()
    .unwrap()
    .iter()
    .map(|worker| {
      let text = |key: &str| worker[key].as_str().unwrap().to_owned();
      (text("agent"), text("account"), worker["copiedFrom"].clone())
    })
    .collect()
}

fn copies_asked(world: &World) -> Vec<(String, String, Value)> {
  world
    .agency
    .calls()
    .into_iter()
    .filter(|call| call.path.ends_with("/copies"))
    .map(|call| (call.path, call.owner, call.body))
    .collect()
}

#[tokio::test]
async fn each_member_s_own_global_seats_are_copied_into_the_project_once() {
  let world = World::start("copies").await;
  let mut off = seat("coder-u4-off", "coder", 4);
  off["enabled"] = json!(false);
  let mut declaration = seat("coder-declared", "coder", 4);
  declaration["declared"] = json!(true);
  let mut elsewhere = seat("coder-u4-elsewhere", "coder", 4);
  elsewhere["place"] = json!("project-other");
  world.agents.lock().unwrap().extend([
    seat("coder-u4", "coder", 4),
    seat("coder-u3", "coder", 3),
    off,
    declaration,
    elsewhere,
  ]);

  let id = world.project("4", json!({ "name": "Copies" })).await;
  world.beat().await;

  let queue = format!("project-{id}");
  assert_eq!(
    copies_asked(&world),
    [("/role-agents/coder-u4/copies".to_owned(), "4".to_owned(), json!({ "place": queue }))],
    "one copy, made as its owner, and none asked again"
  );
  let copy = format!("coder-u4-{queue}");
  assert_eq!(copied(&world, &id).await, [(copy, "4".to_owned(), json!("coder-u4"))]);

  world.member(&id, "4", "3", "read").await;

  assert_eq!(copies_asked(&world).len(), 2, "a member who joins has theirs copied at once");
  assert_eq!(copied(&world, &id).await.len(), 2);
}

/// A seat whose place use is off is put to agency and refused 409 `place-use-off`; the project skips it, copies
/// the seats after it, and leaves the `worker-copies` step holding rather than failed (docs/api.md, 「Workers」).
#[tokio::test]
async fn a_seat_with_place_use_off_is_skipped_and_the_rest_are_copied() {
  let world = World::start("place-use-off").await;
  let mut off = seat("coder-u4-off", "coder", 4);
  off["placeUse"] = json!(false);
  // The off seat stands first, so the copy made of the seat after it shows the loop went on past the refusal.
  world.agents.lock().unwrap().extend([off, seat("coder-u4", "coder", 4)]);

  let id = world.project("4", json!({ "name": "Copies" })).await;
  world.beat().await;

  let queue = format!("project-{id}");
  let calls = copies_asked(&world);
  let asked: Vec<&str> = calls.iter().map(|(path, _, _)| path.as_str()).collect();
  assert!(
    asked.contains(&"/role-agents/coder-u4-off/copies"),
    "the off seat is put to agency rather than filtered out ahead: {asked:?}"
  );
  assert!(
    asked.contains(&"/role-agents/coder-u4/copies"),
    "and the seat after it is still asked: {asked:?}"
  );
  assert_eq!(
    copied(&world, &id).await,
    [(format!("coder-u4-{queue}"), "4".to_owned(), json!("coder-u4"))],
    "only the seat with its place use on is copied in"
  );
  assert!(
    !world.pending_steps(&id).contains(&"worker-copies".to_owned()),
    "the refusal is a skip, not a failure: {:?}",
    world.pending_steps(&id)
  );

  let mut off3 = seat("coder-u3-off", "coder", 3);
  off3["placeUse"] = json!(false);
  world.agents.lock().unwrap().extend([off3, seat("coder-u3", "coder", 3)]);
  world.member(&id, "4", "3", "read").await;

  let calls = copies_asked(&world);
  let asked: Vec<&str> = calls.iter().map(|(path, _, _)| path.as_str()).collect();
  assert!(
    asked.contains(&"/role-agents/coder-u3-off/copies"),
    "the new member's off seat is put to agency: {asked:?}"
  );
  assert_eq!(
    copied(&world, &id).await,
    [
      (format!("coder-u3-{queue}"), "3".to_owned(), json!("coder-u3")),
      (format!("coder-u4-{queue}"), "4".to_owned(), json!("coder-u4")),
    ],
    "a member who joins has their off seat skipped and their on seat copied"
  );
  assert!(
    !world.pending_steps(&id).contains(&"worker-copies".to_owned()),
    "and the step still holds: {:?}",
    world.pending_steps(&id)
  );
}

#[tokio::test]
async fn a_copy_names_no_item_and_is_not_taken_off_by_hand() {
  let world = World::start("copy-pins").await;
  world.agents.lock().unwrap().push(seat("coder-u4", "coder", 4));
  let id = world.project("4", json!({ "name": "Copies" })).await;
  let path = format!("/projects/{id}/workers");
  let copy = format!("coder-u4-project-{id}");

  answered(
    world
      .as_person("POST", &format!("/projects/{id}/todos"), "4")
      .json(&json!({ "title": "T", "goalText": "B", "role": "coder" })),
  )
  .await;
  let (status, refused) = answered(world.as_person("DELETE", &format!("{path}/{copy}"), "4")).await;

  let labels = &world.job.calls_to("POST", "/items")[0].body["labels"];
  assert_eq!(labels["role"], "coder");
  assert!(labels.get("agent").is_none(), "{labels}");
  assert_eq!(status, StatusCode::CONFLICT, "{refused}");
  assert_eq!(refused["code"], "default-worker");
  assert!(world.agency.calls_to("DELETE", &format!("/role-agents/{copy}")).is_empty());

  answered(
    world
      .as_person("POST", &path, "4")
      .json(&json!({ "role": "coder", "settings": { "model": "model-b" } })),
  )
  .await;
  answered(
    world
      .as_person("POST", &format!("/projects/{id}/todos"), "4")
      .json(&json!({ "title": "T", "goalText": "B", "role": "coder" })),
  )
  .await;
  answered(world.as_person("DELETE", &format!("{path}/coder-4-new"), "4")).await;

  assert_eq!(world.job.calls_to("POST", "/items")[1].body["labels"]["agent"], "coder-4-new");
  assert_eq!(
    world.job.calls_to("PATCH", "/items")[0].body["labels"],
    json!({ "agent": null, "role": "coder", "model": "model-b" }),
    "the items of a worker taken off are not pinned to a copy"
  );
}

#[tokio::test]
async fn a_copy_goes_with_its_member_and_one_agency_lost_is_made_again() {
  let world = World::start("copy-goes").await;
  world
    .agents
    .lock()
    .unwrap()
    .extend([seat("coder-u4", "coder", 4), seat("coder-u3", "coder", 3)]);
  let id = world.project("4", json!({ "name": "Copies" })).await;
  world.member(&id, "4", "3", "read").await;
  let gone = format!("coder-u3-project-{id}");
  let kept = format!("coder-u4-project-{id}");

  answered(world.as_person("DELETE", &format!("/projects/{id}/members/3"), "4")).await;

  assert_eq!(world.agency.calls_to("DELETE", &format!("/role-agents/{gone}")).len(), 1);
  assert_eq!(copied(&world, &id).await, [(kept.clone(), "4".to_owned(), json!("coder-u4"))]);

  world.agents.lock().unwrap().retain(|agent| agent["name"] != kept.as_str());
  world.beat().await;

  assert!(world.agents.lock().unwrap().iter().any(|agent| agent["name"] == kept.as_str()));
  assert_eq!(copied(&world, &id).await, [(kept, "4".to_owned(), json!("coder-u4"))]);
}

#[tokio::test]
async fn a_copy_agency_lost_with_its_source_leaves_the_list_and_frees_its_items() {
  let world = World::start("copy-lost").await;
  world.agents.lock().unwrap().push(seat("coder-u4", "coder", 4));
  let id = world.project("4", json!({ "name": "Copies" })).await;
  let copy = format!("coder-u4-project-{id}");
  world.items.lock().unwrap().push(json!({
    "id": "900", "queueName": format!("project-{id}"), "state": "open", "labels": { "agent": copy, "role": "coder" },
  }));
  assert_eq!(copied(&world, &id).await.len(), 1);

  world.agents.lock().unwrap().clear();

  assert!(
    copied(&world, &id).await.is_empty(),
    "the list leaves out a copy agency no longer holds"
  );
  world.beat().await;
  assert!(copied(&world, &id).await.is_empty());
  assert!(world.worker_rows(&id).iter().all(|agent| *agent != copy), "its row is gone");
  assert!(
    world.items.lock().unwrap()[0]["labels"].get("agent").is_none(),
    "its item's label is freed"
  );
}

#[tokio::test]
async fn the_owner_hands_a_setting_back_and_another_member_cannot() {
  let world = World::start("follow").await;
  let mut held = seat("coder-u4", "coder", 4);
  held["overrides"] = json!(["roads"]);
  world.agents.lock().unwrap().push(held);
  let id = world.project("4", json!({ "name": "Copies" })).await;
  world.member(&id, "4", "3", "edit").await;
  let copy = format!("coder-u4-project-{id}");
  let path = format!("/projects/{id}/workers/{copy}");

  let (_, listed) = answered(world.as_person("GET", &format!("/projects/{id}/workers"), "4")).await;
  let (none, _) = answered(world.as_person("PATCH", &path, "4").json(&json!({}))).await;
  let (other, _) =
    answered(world.as_person("PATCH", &path, "3").json(&json!({ "follow": ["roads"] }))).await;
  let (mine, _) =
    answered(world.as_person("PATCH", &path, "4").json(&json!({ "follow": ["roads"] }))).await;

  assert_eq!(listed["items"][0]["overrides"], json!(["roads"]));
  assert_eq!(none, StatusCode::BAD_REQUEST);
  assert_eq!(other, StatusCode::FORBIDDEN);
  assert_eq!(mine, StatusCode::NO_CONTENT);
  let sent = world.agency.calls_to("PATCH", &format!("/role-agents/{copy}"));
  assert_eq!(sent.len(), 1);
  assert_eq!(sent[0].body["follow"], json!(["roads"]));
  assert_eq!(sent[0].owner, "4");
}

#[tokio::test]
async fn an_item_names_a_pipeline_the_project_runs_and_gives_it_back_with_null() {
  let (world, id) = setup("pipeline-label").await;
  let owned = format!("/owned-pipelines/project:{id}");
  world.pipeline.answer("GET", &format!("{owned}/ship"), 200, json!({ "name": "ship" }));
  world
    .pipeline
    .answer("GET", &format!("{owned}/gone"), 404, json!({ "code": "no-pipeline" }));
  let todos = format!("/projects/{id}/todos");
  let todo = |pipeline: Option<&str>| {
    let mut todo = json!({ "title": "T", "goalText": "B", "role": "coder" });
    if let Some(pipeline) = pipeline {
      todo["pipeline"] = json!(pipeline);
    }
    world.as_person("POST", &todos, "4").json(&todo)
  };

  let (status, _) = answered(todo(None)).await;
  assert_eq!(status, StatusCode::CREATED);
  assert!(world.job.calls_to("POST", "/items")[0].body["labels"].get("pipeline").is_none());
  assert!(world.pipeline.calls().is_empty(), "an item naming none needs no pipeline service");

  let (status, item) = answered(todo(Some("ship"))).await;
  assert_eq!(status, StatusCode::CREATED, "{item}");
  assert_eq!(world.job.calls_to("POST", "/items")[1].body["labels"]["pipeline"], "ship");
  for unknown in ["gone", ".."] {
    let (status, why) = answered(todo(Some(unknown))).await;
    assert_eq!((status.as_u16(), why["code"].as_str()), (422, Some("unknown-pipeline")), "{unknown}");
  }
  assert_eq!(world.job.calls_to("POST", "/items").len(), 2);

  let path = format!("{todos}/{}", item["id"].as_str().unwrap());
  let patch = |body: Value| answered(world.as_person("PATCH", &path, "4").json(&body));
  let (status, why) = patch(json!({ "pipeline": "gone" })).await;
  assert_eq!((status.as_u16(), why["code"].as_str()), (422, Some("unknown-pipeline")));
  let (_, kept) = patch(json!({ "title": "Renamed" })).await;
  assert_eq!(kept["labels"]["pipeline"], "ship", "{kept}");
  let (_, given_back) = patch(json!({ "pipeline": null })).await;
  assert!(given_back["labels"].get("pipeline").is_none(), "{given_back}");
  assert_eq!(given_back["labels"]["role"], "coder");
}
