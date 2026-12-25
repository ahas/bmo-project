//! What an earlier install wrote that this release no longer reads, taken out before the release starts.

use std::path::PathBuf;

/// Takes out of the web console's environment the lines an earlier install wrote for this service, which the
/// console finds by its attachment; true where the file was written.
pub fn retire_console_lines() -> Result<bool, String> {
  let named = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
  let Some(data_root) =
    named("BMO_DATA_DIR").or_else(|| named("HOME").map(|home| home.join(".local/share/bmo/data")))
  else {
    return Err("neither BMO_DATA_DIR nor HOME is set".to_owned());
  };
  let link = data_root.join("env/web-console.env");
  let file = match std::fs::canonicalize(&link) {
    Ok(file) => file,
    Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(false),
    Err(why) => return Err(format!("{} cannot be found: {why}", link.display())),
  };
  let text =
    std::fs::read_to_string(&file).map_err(|why| format!("{} cannot be read: {why}", file.display()))?;
  let kept: String = text
    .split_inclusive('\n')
    .filter(|line| !line.starts_with("PROJECT_ADDRESS=") && !line.starts_with("PROJECT_TOKEN="))
    .collect();
  if kept == text {
    return Ok(false);
  }
  // Written beside it with its mode and put in its place, so the file is never read half written.
  let writing = file.with_extension("env.project-writing");
  std::fs::copy(&file, &writing)
    .and_then(|_| std::fs::write(&writing, kept))
    .and_then(|()| std::fs::rename(&writing, &file))
    .map_err(|why| format!("{} cannot be written: {why}", file.display()))?;
  Ok(true)
}
