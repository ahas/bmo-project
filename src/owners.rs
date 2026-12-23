//! The owner record each project is stated as (bmo-app-sdk's `docs/attach.md`, 「Owner records」), which whatever
//! keeps a project's things elsewhere follows.

use bmo_app_attach::{Access, Fault, OwnerWrite, Person};

use crate::app::App;
use crate::model::Permission;
use crate::projects::scope_of;

/// The status the account service answers a record stated again after its deletion with.
const GONE: u16 = 410;

fn access(permission: Permission) -> Access {
  match permission {
    Permission::Read => Access::Read,
    Permission::Edit => Access::Edit,
    Permission::Manage => Access::Manage,
    Permission::Owner => Access::Owner,
  }
}

/// States the project's record as it stands now; a project deleted since has nothing left to state.
pub(crate) async fn state(app: &App, id: &str) -> Result<(), String> {
  let Some(account) = &app.account else {
    return Ok(());
  };
  // One record is read and sent at a time, so an older reading never lands after a newer one.
  let _turn = app.stating.lock().await;
  let Some(row) = app.store.project(id).map_err(|failed| failed.error)? else {
    return Ok(());
  };
  let members = crate::members::everyone(app, &app.directory(), &row)
    .await
    .map_err(|failed| failed.error)?;
  let people = members
    .into_iter()
    .map(|member| {
      let account = member
        .account
        .parse()
        .map_err(|why| format!("the account {} is no number: {why}", member.account))?;
      Ok(Person {
        account,
        access: access(member.permission),
      })
    })
    .collect::<Result<_, String>>()?;
  let record = OwnerWrite {
    name: row.name,
    room: row.room,
    archived: row.archived_at.is_some(),
    people,
  };
  match account.put_owner(&scope_of(id), &record).await {
    Err(Fault::Answered { status: GONE, .. }) => Ok(()),
    stated => stated.map_err(|why| why.to_string()),
  }
}

/// Marks a deleted project's record deleted.
pub(crate) async fn remove(app: &App, id: &str) -> Result<(), String> {
  let Some(account) = &app.account else {
    return Ok(());
  };
  account.remove_owner(&scope_of(id)).await.map_err(|why| why.to_string())
}
