//! What the tests share: the service started in this process on a loopback port over a scratch store, and
//! calls of its routes.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::http::StatusCode;
use bmo_project::settings::Settings;
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

/// The service token.
pub const TOKEN: &str = "service-token";
/// The console's credential.
pub const CONSOLE: &str = "console-token";
/// The bound on a wait for what is due at once, wide enough for a busy machine.
pub const BOUND: Duration = Duration::from_secs(60);

/// The scratch folder a test runs in, removed when the test ends.
pub struct Scratch {
  pub path: PathBuf,
}

static SEQ: AtomicU64 = AtomicU64::new(0);

impl Scratch {
  /// A fresh scratch folder, in memory where the machine has it, so no test waits on the disk.
  pub fn make(name: &str) -> Self {
    let shared = PathBuf::from("/dev/shm");
    let root = if shared.is_dir() { shared } else { std::env::temp_dir() };
    let path = root.join(format!(
      "bmo-project-{}-{}-{name}",
      std::process::id(),
      SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).expect("the scratch folder is made");
    Self { path }
  }

  pub fn join(&self, tail: &str) -> PathBuf {
    self.path.join(tail)
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.path);
  }
}

/// The service as it runs in the test process, stopped when dropped.
pub struct Ran {
  pub address: String,
  stop: Option<oneshot::Sender<()>>,
  task: Option<tokio::task::JoinHandle<()>>,
}

impl Drop for Ran {
  fn drop(&mut self) {
    if let Some(stop) = self.stop.take() {
      let _ = stop.send(());
    }
    if let Some(task) = self.task.take() {
      task.abort();
    }
  }
}

impl Ran {
  /// Starts the service over `settings` on the `listener` the test holds open for it. The port is held, not
  /// probed, so no other test's service is given it between the probe and the bind.
  pub async fn start(settings: Settings, listener: TcpListener) -> Self {
    let address = settings.base_address();
    let (stop, ended) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
      let _ = bmo_project::serve_on(settings, listener, async move {
        let _ = ended.await;
      })
      .await;
    });
    Self {
      address,
      stop: Some(stop),
      task: Some(task),
    }
  }

  /// A call with `token` as its bearer, or with none where it is empty.
  pub fn call(&self, method: &str, path: &str, token: &str) -> reqwest::RequestBuilder {
    let request =
      client().request(method.parse().expect("the method reads"), format!("{}{path}", self.address));
    if token.is_empty() { request } else { request.bearer_auth(token) }
  }
}

/// An HTTP client of a test's own calls, all of them plain HTTP, so it reads no certificate.
pub fn client() -> reqwest::Client {
  reqwest::Client::builder()
    .no_proxy()
    .tls_certs_only([])
    .build()
    .expect("an HTTP client")
}

/// A service over a fresh scratch store, and the scratch it stands in.
pub async fn started(name: &str) -> (Ran, Scratch) {
  let scratch = Scratch::make(name);
  let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port is free");
  let listen = listener.local_addr().expect("the listener names its address");
  let ran = Ran::start(settings(&scratch, listen), listener).await;
  (ran, scratch)
}

/// The status and the JSON answer of a call, the JSON read where the answer carries any.
pub async fn answered(request: reqwest::RequestBuilder) -> (StatusCode, Value) {
  let response = request.send().await.expect("the service answered");
  let status = response.status();
  let value = response.json::<Value>().await.unwrap_or(Value::Null);
  (status, value)
}

/// A call that sets a test up, which the service must take.
pub async fn done(request: reqwest::RequestBuilder) {
  let (status, body) = answered(request).await;
  assert!(status.is_success(), "{status} {body}");
}

/// The settings of a test service: the repository's defaults with its port, tokens, data root and store replaced,
/// read the way a deployment reads them. The data root is the scratch folder, so no unit of the machine is found.
pub fn settings(scratch: &Scratch, listen: SocketAddr) -> Settings {
  let folder = scratch.join("conf");
  fs::create_dir_all(&folder).expect("the settings folder is made");
  let toml = format!(
    "[server]\nlisten = \"{listen}\"\ntoken = \"{TOKEN}\"\ndata_root = \"{}\"\n\
     [console]\ntoken = \"{CONSOLE}\"\n\
     [store]\npath = \"{}\"\n",
    scratch.path.display(),
    scratch.join("project.db").display(),
  );
  fs::write(folder.join("settings.local.toml"), toml).expect("the settings are written");
  Settings::read(&folder, Some(std::collections::HashMap::new())).expect("the settings read")
}

/// The key of the unit of `namespace` kept in the data root, as the deployment's identity step leaves it.
pub fn keep_key(data_root: &Path, namespace: &str, key: &str) {
  let identity = data_root.join("env/identity");

  fs::create_dir_all(&identity).expect("the identity folder is made");
  fs::write(identity.join(format!("{namespace}.token")), format!("{key}\n")).expect("the key is written");
}

/// The client's folder.
const CLIENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/client");

/// The bmo-ui release file the client vendors, as its package manifest names it.
pub fn vendored_release() -> PathBuf {
  let manifest: Value = serde_json::from_slice(
    &fs::read(Path::new(CLIENT).join("package.json")).expect("the client's manifest reads"),
  )
  .expect("the client's manifest is JSON");
  let taken = manifest["devDependencies"]["bmo-ui"].as_str().expect("the client takes bmo-ui");
  Path::new(CLIENT).join(taken.strip_prefix("file:").expect("bmo-ui is taken as a file"))
}

/// The layer the vendored release names, which a bundle built on it names.
pub fn release_layer() -> &'static str {
  static LAYER: OnceLock<String> = OnceLock::new();
  LAYER.get_or_init(|| {
    let read = Command::new("tar")
      .arg("-xzOf")
      .arg(vendored_release())
      .arg("package/shared/layer.json")
      .output()
      .expect("tar runs");
    assert!(read.status.success(), "{}", String::from_utf8_lossy(&read.stderr));
    let file: Value = serde_json::from_slice(&read.stdout).expect("the release's layer file is JSON");
    file["layer"].as_str().expect("the release names its layer").to_owned()
  })
}

/// The console bundle as bmo-ui's bundle build leaves it, in a folder of the scratch: a module, a stylesheet, words
/// and the layer it was built on.
pub fn bundle_folder(scratch: &Scratch) -> PathBuf {
  let folder = scratch.join("dist");
  fs::create_dir_all(&folder).expect("the bundle folder is made");
  fs::write(folder.join("bundle.js"), "export default { routes: [] };\n").expect("the module is written");
  fs::write(folder.join("bundle.css"), ".project-screen{color:red}\n").expect("the stylesheet is written");
  fs::write(
    folder.join("words.json"),
    r#"{"en":{"project":{"title":"Projects"}},"ko":{"project":{"title":"Projects"}}}"#,
  )
  .expect("the words are written");
  fs::write(folder.join("layer.json"), serde_json::json!({ "layer": release_layer() }).to_string())
    .expect("the layer is written");
  folder
}
