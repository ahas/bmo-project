//! What an account deleted for good leaves in a project, archived ones among them: its membership goes, and a project
//! it owned passes to a head of the company where another person or a unit is still in it (`docs/design.md`,
//! 「Who owns a project」). Only bmo-web's word that there is no such user counts an account as deleted.

use crate::app::App;
use crate::directory::Directory;
use crate::model::Permission;
use crate::projects::Row;

/// Settles every project; one that cannot be read now is left as it stands for the next pass.
pub async fn pass(app: &App) {
  let projects = match app.store.every_project() {
    Ok(projects) => projects,
    Err(failed) => return eprintln!("bmo-project: the projects could not be read: {}", failed.error),
  };
  let directory = app.directory();
  for (id, has_room) in projects {
    let settled = async {
      let Some(row) = app.store.project(&id).map_err(|failed| failed.error)? else {
        return Ok(());
      };
      let others = take_out(app, &directory, &row, has_room).await?;
      pass_owned(app, &directory, &row, has_room, others).await
    };
    if let Err(why) = settled.await {
      app.say_once(format!("the deleted accounts of the project {id} are not settled yet: {why}"));
    }
  }
}

/// What the members beside the owner come to: whether one of them holds a permission and stands, and why where
/// bmo-web gave no word on one.
struct Others {
  standing: bool,
  unread: Option<String>,
}

/// Takes the deleted accounts beside the owner out of the project.
async fn take_out(app: &App, directory: &Directory, row: &Row, has_room: bool) -> Result<Others, String> {
  let mut others = Others {
    standing: false,
    unread: None,
  };
  let mut taken = false;
  for (account, permission) in app.store.own_permissions(&row.id).map_err(|failed| failed.error)? {
    if row.owner_account.as_ref() == Some(&account) {
      continue;
    }
    match directory.home(&account).await {
      Ok(Some(_)) => others.standing |= permission != "none",
      Ok(None) => {
        // The receiver's own removal has taken the account out of the room, and in a project passed to nobody
        // there is nobody to ask it again as.
        app
          .store
          .with(|db| {
            db.execute(
              "DELETE FROM room_members WHERE project = ?1 AND account = ?2",
              [&row.id, &account],
            )?;
            db.execute("DELETE FROM members WHERE project = ?1 AND account = ?2", [&row.id, &account])
          })
          .map_err(|failed| failed.error)?;
        taken = true;
      }
      Err(why) => others.unread = Some(why.to_string()),
    }
  }
  if taken {
    carry(app, &row.id, has_room)?;
  }
  Ok(others)
}

/// Passes the project on where its owning account is deleted. One that was that account's alone is left as it
/// stands and opened to nobody.
async fn pass_owned(
  app: &App,
  directory: &Directory,
  row: &Row,
  has_room: bool,
  others: Others,
) -> Result<(), String> {
  let id = &row.id;
  let Some(owner) = &row.owner_account else {
    return others.unread.map_or(Ok(()), Err);
  };
  if directory.home(owner).await?.is_some() {
    return others.unread.map_or(Ok(()), Err);
  }
  let mut shared = others.standing;
  for joined in app.store.joined_units(id).map_err(|failed| failed.error)? {
    shared |= directory.unit(&joined.unit).await?.is_some();
  }
  if !shared {
    if let Some(why) = others.unread {
      return Err(why);
    }
    app.say_once(format!(
      "the project {id} was the deleted account {owner}'s alone, so it passes to nobody and stays as it stands"
    ));
    return Ok(());
  }
  let Some(heir) = directory.heir(&row.company, owner).await? else {
    app.say_once(format!(
      "the project {id} of the deleted account {owner} waits: the company {} has no head to take it",
      row.company
    ));
    return Ok(());
  };
  crate::projects::change_owner(app, id, owner, &heir, None::<Permission>)
    .map_err(|failed| failed.error)?;
  app.say_once(format!("the project {id} of the deleted account {owner} passed to the account {heir}"));
  carry(app, id, has_room)
}

/// Leaves what states the project's people anew elsewhere for this beat's steps.
fn carry(app: &App, id: &str, has_room: bool) -> Result<(), String> {
  let steps = ["owner-record", "routing-spread"].into_iter().chain(has_room.then_some("members"));
  for step in steps {
    app.store.wait(id, step, "").map_err(|failed| failed.error)?;
  }
  app.events.publish("project.changed", id, None);
  Ok(())
}
