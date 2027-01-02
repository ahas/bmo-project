//! Who calls, and what they hold on a project (`docs/api.md`, 「The control port」; `docs/design.md`, 「Who owns a
//! project」).

use axum::http::HeaderMap;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::app::App;
use crate::directory::Directory;
use crate::error::ApiError;
use crate::model::Permission;
use crate::projects::Row;
use crate::upstream::Failed;

pub type Answer<T> = Result<T, ApiError>;

/// How a call reached the service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
  /// The console, for the person signed in.
  Console,
  /// An agent, through this unit's tool.
  Tool,
  /// Another unit of the deployment, for an account it names.
  Unit,
}

/// The room a tool call's round answers, and the message of it the call is made for.
#[derive(Clone, Debug, Default)]
pub struct Round {
  pub room: Option<i64>,
  pub message: Option<i64>,
  /// The messages the round holds, named where the call names none; they record who asked and hold nothing.
  pub messages: Vec<i64>,
}

/// Whose words a call is held to beside its caller's own, its round answering in a room whose program serves
/// several rooms.
#[derive(Clone, Debug)]
pub struct Shared {
  /// The project room whose project the call is held on.
  home: String,
  accounts: Vec<String>,
  /// Whether some word is of nobody who can be named, which holds nothing.
  unknown: bool,
}

/// The account a call acts for.
#[derive(Clone, Debug)]
pub struct Caller {
  pub account: String,
  /// The console's administrator, who reads every project.
  pub administrator: bool,
  /// The agent that made the call through the tool.
  pub holder: Option<String>,
  /// The one room the holder is a supervisor of; that room's project is the only one it reaches.
  pub bound_room: Option<String>,
  pub via: Via,
  /// Named by the tool alone.
  pub round: Round,
  pub shared: Option<Shared>,
}

impl Caller {
  /// A unit's call for `account`, which holds what the account holds as a person.
  pub fn unit(account: String) -> Self {
    Self {
      account,
      administrator: false,
      holder: None,
      bound_room: None,
      via: Via::Unit,
      round: Round::default(),
      shared: None,
    }
  }

  /// Whether the call is held on `project` to the people its round's words are of.
  pub fn held_to_speakers(&self, project: &Row) -> bool {
    self.shared.as_ref().is_some_and(|shared| project.room.as_ref() == Some(&shared.home))
  }

  /// Who a record says did what this call writes: the agent where an agent called, else the account.
  pub fn actor(&self) -> String {
    self.holder.clone().unwrap_or_else(|| self.account.clone())
  }
}

/// An upstream failure as this unit answers it: a unit that did not answer is `unreachable`.
pub fn upstream(failed: Failed) -> ApiError {
  ApiError::of("unreachable", failed.to_string())
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
  headers.get(name)?.to_str().ok().map(str::trim).filter(|value| !value.is_empty())
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
  header(headers, "authorization")?
    .strip_prefix("Bearer ")
    .filter(|token| !token.is_empty())
}

/// The credential a call came in under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Credential {
  /// The service token.
  Service,
  /// The console's credential.
  Console,
  /// Neither token: a unit's own key, which the account service answers for.
  Key(String),
}

/// The call's credential; 401 where it carries none, or a key no account service is named to answer for.
pub fn credential(app: &App, headers: &HeaderMap) -> Answer<Credential> {
  let given = bearer(headers).ok_or_else(ApiError::unauthorized)?;
  let server = &app.settings.server.token;
  let console = &app.settings.console.token;
  if !server.is_empty() && given == server {
    Ok(Credential::Service)
  } else if !console.is_empty() && given == console {
    Ok(Credential::Console)
  } else if app.web.named() {
    Ok(Credential::Key(given.to_owned()))
  } else {
    Err(ApiError::unauthorized())
  }
}

fn console_refusal(error: &str) -> ApiError {
  ApiError::of("forbidden", error)
    .who_may("the console, for the person signed in")
    .next("Call with the signed-in person's account in Owner-Key and their role in Owner-Role.")
}

/// The person a unit's key names.
pub(crate) struct Named {
  pub account: String,
  /// The agent whose tool session named them.
  holder: Option<String>,
  bound_room: Option<String>,
  /// Whether `Owner-Key` named them, the console's road.
  by_owner_key: bool,
}

/// Whom a key's call acts for: its `Owner-Key`, else its holder's account, else its `account` query. A call naming
/// nobody, or a key that is no account's id, is refused: a unit's key alone acts for no one.
pub(crate) async fn named(app: &App, headers: &HeaderMap, account: Option<&str>) -> Answer<Named> {
  let (account, holder, bound_room, by_owner_key) = if let Some(owner) = header(headers, "owner-key") {
    (owner.to_owned(), None, None, true)
  } else if let Some(holder) = header(headers, "holder-name") {
    let (account, bound_room) = holder_account(app, holder).await?;
    (account, Some(holder.to_owned()), bound_room, false)
  } else {
    let account = account.unwrap_or_default().to_owned();
    (account, None, None, false)
  };
  let id =
    account.bytes().all(|byte| byte.is_ascii_digit()) && account.parse::<i64>().is_ok_and(|id| id > 0);

  if id {
    Ok(Named {
      account,
      holder,
      bound_room,
      by_owner_key,
    })
  } else {
    Err(crate::callers::refused("a route of a person with no account named"))
  }
}

/// Who calls: the console's reader, an agent's account through the tool, or a unit's named account. A key's call
/// was judged before its route (`callers::admit`).
pub async fn caller(app: &App, headers: &HeaderMap, account: Option<&str>) -> Answer<Caller> {
  match credential(app, headers)? {
    Credential::Console => {
      let key =
        header(headers, "owner-key").ok_or_else(|| console_refusal("The call carries no Owner-Key."))?;
      if key.chars().count() > 200 {
        return Err(console_refusal("The Owner-Key is longer than 200 characters."));
      }
      let administrator = match header(headers, "owner-role") {
        Some("administrator") => true,
        Some("member") => false,
        _ => return Err(console_refusal("The call carries no Owner-Role of administrator or member.")),
      };
      return Ok(Caller {
        account: key.to_owned(),
        administrator,
        holder: None,
        bound_room: None,
        via: Via::Console,
        round: Round::default(),
        shared: None,
      });
    }
    Credential::Key(key) => {
      let named = named(app, headers, account).await?;
      let console = named.by_owner_key && crate::callers::is_console(app, &key).await;
      let via = match &named.holder {
        _ if console => Via::Console,
        Some(_) => Via::Tool,
        None => Via::Unit,
      };
      let caller = Caller {
        account: named.account,
        administrator: console && header(headers, "owner-role") == Some("administrator"),
        holder: named.holder,
        bound_room: named.bound_room,
        via,
        round: Round::default(),
        shared: None,
      };
      return of_round(app, headers, caller).await;
    }
    Credential::Service => {}
  }
  if let Some(holder) = header(headers, "holder-name") {
    let (account, bound_room) = holder_account(app, holder).await?;
    let caller = Caller {
      account,
      administrator: false,
      holder: Some(holder.to_owned()),
      bound_room,
      via: Via::Tool,
      round: Round::default(),
      shared: None,
    };
    return of_round(app, headers, caller).await;
  }
  match account.filter(|account| !account.is_empty()) {
    Some(account) => Ok(Caller::unit(account.to_owned())),
    None => Err(
      ApiError::of("forbidden", "The service token alone acts for no account.")
        .who_may("a call naming the account it acts for")
        .next("Call with Holder-Name, or with an account query."),
    ),
  }
}

/// The number a header of the tool's names.
fn numbered(headers: &HeaderMap, name: &str) -> Answer<Option<i64>> {
  header(headers, name)
    .map(|text| text.parse().map_err(|_| ApiError::of("bad-request", format!("{name} is a number."))))
    .transpose()
}

/// The numbers a header of the tool's lists, comma separated.
fn listed(headers: &HeaderMap, name: &str) -> Answer<Vec<i64>> {
  header(headers, name)
    .into_iter()
    .flat_map(|text| text.split(','))
    .map(|one| {
      one
        .trim()
        .parse()
        .map_err(|_| ApiError::of("bad-request", format!("{name} lists numbers.")))
    })
    .collect()
}

/// A tool call with the round it came from, read once for every project it is judged on; any other call as it
/// stands.
async fn of_round(app: &App, headers: &HeaderMap, mut caller: Caller) -> Answer<Caller> {
  let Some(holder) = caller.holder.as_deref().filter(|_| caller.via == Via::Tool) else {
    return Ok(caller);
  };
  caller.round = Round {
    room: numbered(headers, "round-room")?,
    message: numbered(headers, "round-message")?,
    messages: listed(headers, "round-messages")?,
  };
  if let Some(room) = caller.round.room {
    caller.shared = shared_room(app, room, holder, caller.round.message).await?;
  }
  Ok(caller)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Linked {
  program_room: Option<i64>,
  shared: bool,
}

/// Whose words the rounds carried in a room hold, as the receiver answers it.
#[derive(Deserialize)]
pub(crate) struct Speaking {
  pub accounts: Vec<i64>,
  pub unknown: bool,
  carried: bool,
}

async fn receiver_read<T: DeserializeOwned>(app: &App, path: &str) -> Answer<T> {
  let found = app.receiver.get(path).await.map_err(upstream)?;
  serde_json::from_value(found).map_err(|why| {
    ApiError::of("unreachable", format!("The receiver's answer to {path} does not read: {why}"))
  })
}

/// The speakers in `room`, of `supervisor`'s round or of every supervisor's, and of who said `message` alone where
/// it is named.
pub(crate) async fn speaking(
  app: &App,
  room: i64,
  supervisor: Option<&str>,
  message: Option<i64>,
) -> Answer<Speaking> {
  let message = message.map(|message| message.to_string());
  let query: Vec<(&str, &str)> = [("supervisor", supervisor), ("message", message.as_deref())]
    .into_iter()
    .filter_map(|(name, value)| Some((name, value?)))
    .collect();
  let query =
    serde_urlencoded::to_string(query).map_err(|why| ApiError::of("internal", why.to_string()))?;
  receiver_read(app, &format!("/rooms/{room}/speaking?{query}")).await
}

/// Whom a `supervisor`'s call from `room` is held to, none where the room's program serves it alone. The call comes
/// from a round, so one the receiver carries no record of is held to nobody it can name.
async fn shared_room(
  app: &App,
  room: i64,
  supervisor: &str,
  message: Option<i64>,
) -> Answer<Option<Shared>> {
  let linked: Linked = receiver_read(app, &format!("/rooms/{room}/program-room")).await?;
  if !linked.shared {
    return Ok(None);
  }
  let spoken = speaking(app, room, Some(supervisor), message).await?;
  Ok(Some(Shared {
    home: linked.program_room.unwrap_or(room).to_string(),
    accounts: spoken.accounts.iter().map(i64::to_string).collect(),
    unknown: spoken.unknown || !spoken.carried,
  }))
}

/// The account agency files `holder` under, a supervisor's else a role agent's, with the one room of a supervisor of
/// one room.
async fn holder_account(app: &App, holder: &str) -> Answer<(String, Option<String>)> {
  let refused = || {
    ApiError::of("forbidden", format!("Agency files the holder {holder} under no account."))
      .who_may("an agent agency files under an account")
      .next("Call through the tool of an agent that stands for a person.")
  };
  match app.agency.get(&format!("/supervisors/{holder}")).await {
    Ok(supervisor) => {
      let account = owner_account(&supervisor).ok_or_else(refused)?;
      // A mark that cannot be read reaches nothing: agency writes `boundRoom` on every supervisor.
      let bound_room = match supervisor.get("boundRoom") {
        Some(Value::Null) => None,
        room => Some(room.and_then(crate::directory::id_text).ok_or_else(refused)?),
      };
      return Ok((account, bound_room));
    }
    Err(failed) if failed.is(reqwest::StatusCode::NOT_FOUND) => {}
    Err(failed) => return Err(upstream(failed)),
  }
  crate::workers::agent(app, holder)
    .await
    .map_err(upstream)?
    .as_ref()
    .and_then(owner_account)
    .map(|account| (account, None))
    .ok_or_else(refused)
}

fn owner_account(row: &Value) -> Option<String> {
  crate::directory::id_text(&row["ownerAccount"])
}

/// What `caller` holds on `project`: what their account holds, and on a shared room's project no more than each
/// person their round's words are of holds.
pub async fn permission(
  app: &App,
  directory: &Directory,
  caller: &Caller,
  project: &Row,
) -> Answer<Option<Permission>> {
  let mut lowest = held_by(app, directory, caller, project).await?;
  let Some(shared) = caller.shared.as_ref().filter(|_| caller.held_to_speakers(project)) else {
    return Ok(lowest);
  };
  if shared.unknown {
    return Ok(None);
  }
  for account in &shared.accounts {
    let speaker = Caller::unit(account.clone());
    lowest = lowest.min(held_by(app, directory, &speaker, project).await?);
  }
  Ok(lowest)
}

/// What the caller's account holds on `project`, or none where it does not read it (`docs/design.md`, 「Who owns a project」):
/// the owner holds every permission; a permission set for the person stands over what their units give; with none
/// set, the highest a joined unit that reaches them gives; the administrator reads every project; nobody outside
/// the project's company holds anything. A supervisor of one room reads that room's project alone.
pub async fn held_by(
  app: &App,
  directory: &Directory,
  caller: &Caller,
  project: &Row,
) -> Answer<Option<Permission>> {
  if caller.bound_room.is_some() && caller.bound_room != project.room {
    return Ok(None);
  }
  let account = caller.account.as_str();
  let read_floor = caller.administrator.then_some(Permission::Read);
  if project.owner_account.as_deref() == Some(account) {
    return Ok(Some(Permission::Owner));
  }
  let Some(person) = directory.person(account).await.map_err(upstream)? else {
    return Ok(read_floor);
  };
  if person.company != project.company {
    return Ok(read_floor);
  }
  if let Some(unit) = &project.owner_unit
    && directory.heads_over(account, unit).await.map_err(upstream)?
  {
    return Ok(Some(Permission::Owner));
  }
  let held = match app.store.own_permission(&project.id, account)? {
    Some(own) => Permission::read(&own),
    None => app
      .store
      .joined_units(&project.id)?
      .into_iter()
      .filter(|joined| person.reached_by.contains(&joined.unit))
      .filter_map(|joined| Permission::read(&joined.permission))
      .max(),
  };
  Ok(held.max(read_floor))
}

/// The account whose own list in the global queue the call reaches. A supervisor of one room reaches no such
/// list, and a round holding anyone else's words reaches nothing of it.
pub fn own_list(caller: &Caller) -> Answer<i64> {
  let refused = |why: &str, next: &str| {
    ApiError::of("forbidden", why)
      .who_may("the person whose list it is, asking themself")
      .next(next)
  };
  if caller.bound_room.is_some() {
    let why = "A supervisor of one room reaches that room's project alone.";
    return Err(refused(why, "Ask them to ask in a room or a session of their own."));
  }
  let others = |shared: &Shared| shared.unknown || shared.accounts.iter().any(|one| *one != caller.account);
  if caller.shared.as_ref().is_some_and(others) {
    let why = "This round holds words of someone other than the list's person.";
    return Err(refused(
      why,
      "Name the person's own message in `message`, or ask them to ask in a round of their own.",
    ));
  }
  caller
    .account
    .parse()
    .ok()
    .filter(|account| *account > 0)
    .ok_or_else(|| ApiError::of("bad-request", "The call names no account."))
}

/// The refusal of a project the caller does not read: as if it did not stand.
pub fn unread(id: &str) -> ApiError {
  ApiError::of("not-found", format!("No project {id} stands."))
}

/// The refusal of what the caller's account holds and someone their round's words are of does not.
pub fn outsiders_words() -> ApiError {
  ApiError::of("forbidden", "This round holds words of someone who does not hold that on the project.")
    .who_may("a member of the project, asking themself")
    .next("Name the asking member's message in `message`, or ask them to ask in a round of their own.")
}

/// The refusal of what `need` reaches and the caller's permission does not.
pub fn short_of(need: Permission) -> ApiError {
  let who = match need {
    Permission::Owner => "the project's owner".to_owned(),
    other => format!("a member holding {} or more", other.word()),
  };
  ApiError::of("forbidden", format!("This asks the {} permission on the project.", need.word()))
    .who_may(who)
    .next("Ask a member who manages the project to give you the permission, or ask them to do it.")
}
