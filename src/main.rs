//! The `bmo-project` command: `serve` answers the routes until it is told to stop; `health` ends 0 only where
//! the service its settings name answers ready; `tool-env` writes where the tool finds the service.

use std::path::PathBuf;
use std::process::ExitCode;

use bmo_project::settings::Settings;
use bmo_project::tool_env::{Written, write_env};
use bmo_project::wire::Health;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "bmo-project", version = bmo_project::VERSION, about = "The project service and its command.")]
struct Command {
  #[command(subcommand)]
  verb: Verb,
}

#[derive(Subcommand)]
enum Verb {
  /// Opens the store and answers the routes until the process is told to stop.
  Serve,
  /// Whether the service the settings name answers ready: exit code 0 where it does, 1 where not.
  Health,
  /// Prints how a console reaches the service, as one JSON object, for a deployment's console probe.
  ConsoleReach,
  Settle,
  /// Writes the env file the tool reads the service's address and token from, under the data root.
  ToolEnv {
    /// The data root; the settings' where none is given.
    #[arg(long, value_name = "dir")]
    data_root: Option<PathBuf>,
  },
}

fn tool_env(settings: &Settings, data_root: Option<PathBuf>) -> Result<(), String> {
  let root = data_root.unwrap_or_else(|| settings.data_root());
  match write_env(settings, &root)? {
    Written::Written(path) => println!("written: {}", path.display()),
    Written::Unchanged(path) => println!("unchanged: {}", path.display()),
  }
  Ok(())
}

async fn health(settings: &Settings) -> Result<(), String> {
  let base = settings.base_address();
  let response = reqwest::Client::builder()
    .no_proxy()
    .build()
    .map_err(|why| format!("no HTTP client: {why}"))?
    .get(format!("{base}/health"))
    .bearer_auth(&settings.server.token)
    .send()
    .await
    .map_err(|why| format!("{base}: {why}"))?;
  let status = response.status();
  let health: Health = response.json().await.map_err(|why| format!("{base} answered {status}: {why}"))?;
  if health.ready {
    Ok(())
  } else {
    Err(format!(
      "the service is not ready: {}",
      health.reason.as_deref().unwrap_or("it gave no reason")
    ))
  }
}

#[tokio::main]
async fn main() -> ExitCode {
  let Command { verb } = Command::parse();
  if let Verb::Settle = verb {
    return match bmo_app_settings::retire_console_lines("PROJECT") {
      Ok(_) => ExitCode::SUCCESS,
      Err(why) => {
        eprintln!("bmo-project: {why}");
        ExitCode::FAILURE
      }
    };
  }
  let ended = match Settings::load() {
    Err(why) => Err(why),
    Ok(settings) => match verb {
      Verb::Serve => bmo_project::serve(settings).await,
      Verb::Health => health(&settings).await,
      Verb::ToolEnv { data_root } => tool_env(&settings, data_root),
      Verb::Settle => Ok(()),
      Verb::ConsoleReach => {
        println!("{}", bmo_project::console::reach(&settings));
        Ok(())
      }
    },
  };
  match ended {
    Ok(()) => ExitCode::SUCCESS,
    Err(why) => {
      eprintln!("bmo-project: {why}");
      ExitCode::FAILURE
    }
  }
}
