//! The services attached to this host (bmo-app-sdk's `docs/attach.md`): read from the account service as a request
//! needs them, so a service is linked from as soon as it states what it offers.

use bmo_app_attach::Attachment;

use crate::app::App;
use crate::error::ApiError;
use crate::upstream::Upstream;

/// The attached services that offer something to link; none where no account service is named.
pub async fn list(app: &App) -> Result<Vec<Attachment>, ApiError> {
  let Some(account) = &app.account else {
    return Ok(Vec::new());
  };
  let mut attached = account
    .attachments()
    .await
    .map_err(|why| ApiError::of("unreachable", why.to_string()))?;
  attached.retain(|one| !one.links.is_empty());
  Ok(attached)
}

/// The three link reads of an attached service, called with this unit's key and nothing else.
pub fn reads(app: &App, attached: &Attachment) -> Result<Upstream, ApiError> {
  let base = format!("{}/links", attached.address.trim_end_matches('/'));
  Upstream::at("a source", &base, &app.key).map_err(ApiError::failed)
}
