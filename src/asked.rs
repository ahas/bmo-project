//! Who asked for a TODO item an agent raises (`docs/api.md`, 「The TODO queue」): read off the round's messages as the
//! receiver keeps them, and written on the item as its `asked-by` label and the label naming the messages.

use reqwest::StatusCode;
use serde_json::{Map, Value, json};

use crate::access::{Answer, Round, upstream};
use crate::app::App;

/// The label naming the room an item was asked in and the message that asked, `<room>:<number>`: the platform reads
/// its room as the one that asked.
pub const ASKED_MESSAGES: &str = "asked-messages";

/// The label naming a round's room and messages where the call named none of them, `<room>:<number>,…`: a record to
/// trace who asked, read by nothing.
pub const ASKED_FROM: &str = "asked-from";

/// The label naming who asked, `<name> (<chat service>)`, several joined by `, `.
const ASKED_BY: &str = "asked-by";

const NAME_MOST: usize = 64;

/// Adds the labels for the message the call is made for, else for the messages of its round, which asked for nothing
/// as a whole: their room is no asker's, and `asked-by` is written only where one sender's words are all of them. A
/// number the room does not hold is passed over, and with none read no label is written.
pub async fn record(app: &App, round: &Round, labels: &mut Map<String, Value>) -> Answer<()> {
  let Some(room) = round.room else { return Ok(()) };
  let named = round.message.map_or_else(|| round.messages.clone(), |message| vec![message]);
  let mut numbers: Vec<String> = Vec::new();
  let mut askers: Vec<String> = Vec::new();
  for number in named {
    let message = match app.receiver.get(&format!("/rooms/{room}/messages/{number}")).await {
      Ok(message) => message,
      Err(failed) if failed.is(StatusCode::NOT_FOUND) => continue,
      Err(failed) => return Err(upstream(failed)),
    };
    numbers.push(number.to_string());
    let asker = asker(&message);
    if !askers.contains(&asker) {
      askers.push(asker);
    }
  }
  if !numbers.is_empty() {
    let label = if round.message.is_some() { ASKED_MESSAGES } else { ASKED_FROM };
    labels.insert(label.into(), json!(format!("{room}:{}", numbers.join(","))));
    if let [asker] = askers.as_slice() {
      labels.insert(ASKED_BY.into(), json!(asker));
    }
  }
  Ok(())
}

fn asker(message: &Value) -> String {
  let field = |name: &str| message[name].as_str().map(plain).filter(|said| !said.is_empty());
  let name = field("agentName")
    .or_else(|| field("senderName"))
    .unwrap_or_else(|| "someone".to_owned());
  match field("via") {
    Some(service) => format!("{name} ({service})"),
    None => name,
  }
}

/// A name is a stranger's text: kept to one short line, without what could hide, reorder or split the label's value.
fn plain(text: &str) -> String {
  let kept: String = text
    .chars()
    .map(|c| if c.is_control() { ' ' } else { c })
    .filter(|c| {
      !matches!(c, ',' | '(' | ')' | '\u{00ad}' | '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        && !matches!(c, '\u{2060}'..='\u{2069}' | '\u{feff}')
    })
    .collect();
  let line = kept.split_whitespace().collect::<Vec<_>>().join(" ");
  line.chars().take(NAME_MOST).collect::<String>().trim_end().to_owned()
}
