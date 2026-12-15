//! Hot reload (design/js-bindings.md §3.9): a thread looks at the module folder's files, and when one changed the UI
//! thread loads the app's modules again ([`reload`](crate::reload)).

use std::{
  collections::HashMap,
  path::{Path, PathBuf},
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, SystemTime},
};

use lurq::dynamic::{arm, thread_timeout};

/// How often the files are looked at.
const EVERY: Duration = Duration::from_millis(250);

/// The kinds of file a change of reloads: modules, and the files they import.
fn watched(path: &Path) -> bool {
  path
    .extension()
    .and_then(|extension| extension.to_str())
    .is_some_and(|extension| {
      ["ts", "tsx", "js", "jsx", "mjs", "mts"].contains(&extension)
        || crate::modules::is_asset(&format!(".{extension}"))
    })
}

/// When each watched file under `dir` last changed.
fn stamps(dir: &Path) -> HashMap<PathBuf, SystemTime> {
  let mut stamps = HashMap::new();
  let mut folders = vec![dir.to_path_buf()];
  while let Some(folder) = folders.pop() {
    let Ok(entries) = std::fs::read_dir(&folder) else {
      continue;
    };
    for entry in entries.flatten() {
      let path = entry.path();
      let Ok(meta) = entry.metadata() else { continue };
      if meta.is_dir() {
        if path.file_name().is_none_or(|name| name != "node_modules") {
          folders.push(path);
        }
      } else if watched(&path) {
        if let Ok(changed) = meta.modified() {
          stamps.insert(path, changed);
        }
      }
    }
  }
  stamps
}

/// The thread watching the module folder: it stops when this is dropped.
pub(crate) struct Watcher {
  stop: Arc<AtomicBool>,
  /// What the UI thread runs `reload` from: armed by the thread.
  _wake: lurq::app::ctx::Timeout,
}

impl Watcher {
  /// Starts watching `dir`; made on the UI thread, which reloads.
  pub(crate) fn start(dir: PathBuf) -> Self {
    let stop = Arc::new(AtomicBool::new(false));
    let wake = thread_timeout(crate::runtime::reload);
    let (stopped, armed) = (stop.clone(), wake.clone());
    let spawned = std::thread::Builder::new()
      .name("lurq_js hot reload".into())
      .spawn(move || {
        let mut seen = stamps(&dir);
        while !stopped.load(Ordering::Relaxed) {
          std::thread::sleep(EVERY);
          let now = stamps(&dir);
          if now != seen {
            seen = now;
            tracing::info!(target: "lurq_js", "a module changed: loading the app's modules again");
            arm(&armed, Duration::ZERO);
          }
        }
      });
    if let Err(error) = spawned {
      tracing::warn!(target: "lurq_js", "hot reload does not watch {}: {error}", "the module folder");
    }
    Self { stop, _wake: wake }
  }
}

impl Drop for Watcher {
  fn drop(&mut self) {
    self.stop.store(true, Ordering::Relaxed);
  }
}
