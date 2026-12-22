use std::{
  collections::{HashMap, VecDeque},
  io::ErrorKind,
  path::PathBuf,
  sync::Arc,
};

use parking_lot::RwLock;
use ureq::{RequestBuilder, typestate::WithoutBody};

use crate::resources::{
  ResourceConfig, ResourceError, core::LoadResourceResult, resource_cache::ResourceCache, thread_pool::ThreadPool,
};

type PendingMap = Arc<RwLock<HashMap<Arc<str>, ResourceConfig>>>;
type ResolvedMap = Arc<RwLock<ArrivedBytes>>;
type ErrorMap = Arc<RwLock<KeptErrors>>;

/// How many failed resources the loader keeps the error of, so that a node that asks for one again is told so
/// and not loaded again: the oldest failures past this many are forgotten, and loaded again if they are asked for.
/// More than an app shows broken at once, and few enough that an app that meets a new bad address on every page
/// keeps a few kilobytes of them.
const KEPT_RESOURCE_ERRORS: usize = 256;

/// The errors of the failed resources, the oldest let go of past [`KEPT_RESOURCE_ERRORS`].
#[derive(Default)]
struct KeptErrors {
  errors: HashMap<Arc<str>, (ResourceError, u64)>,
  clock: u64,
}

impl KeptErrors {
  fn get(&self, path: &str) -> Option<&ResourceError> {
    self.errors.get(path).map(|(error, _)| error)
  }

  fn insert(&mut self, path: Arc<str>, error: ResourceError) {
    self.clock += 1;
    if self.errors.len() >= KEPT_RESOURCE_ERRORS
      && !self.errors.contains_key(&path)
      && let Some(oldest) = self
        .errors
        .iter()
        .min_by_key(|(_, (_, at))| *at)
        .map(|(path, _)| path.clone())
    {
      self.errors.remove(&oldest);
    }
    self.errors.insert(path, (error, self.clock));
  }
}

/// How many resources with no time to live the loader keeps the bytes of until they are asked for, and how many
/// bytes of them: the oldest past either are let go of, and loaded again if they are asked for after all. What a node
/// waits for is taken at the next pass; what stays is of nodes that went before it arrived.
const KEPT_ARRIVED: usize = 256;
const KEPT_ARRIVED_BYTES: usize = 64 * 1024 * 1024;

/// The bytes that arrived with no time to live, each until it is asked for, in the order they arrived.
#[derive(Default)]
struct ArrivedBytes {
  arrived: VecDeque<(Arc<str>, Arc<Vec<u8>>)>,
  bytes: usize,
}

impl ArrivedBytes {
  fn take(&mut self, path: &str) -> Option<Arc<Vec<u8>>> {
    let at = self.arrived.iter().position(|(arrived, _)| &**arrived == path)?;
    let (_, data) = self.arrived.remove(at)?;
    self.bytes -= data.len();
    Some(data)
  }

  /// Keeps `data` until it is asked for. The latest is kept however large it is: what waits for it would never have
  /// it otherwise.
  fn insert(&mut self, path: Arc<str>, data: Arc<Vec<u8>>) {
    self.take(&path);
    self.bytes += data.len();
    self.arrived.push_back((path, data));
    while self.arrived.len() > 1 && (self.arrived.len() > KEPT_ARRIVED || self.bytes > KEPT_ARRIVED_BYTES) {
      if let Some((_, oldest)) = self.arrived.pop_front() {
        self.bytes -= oldest.len();
      }
    }
  }

  fn clear(&mut self) {
    *self = Self::default();
  }
}

#[derive(Default)]
pub struct LoaderConfig {
  pub headers: Vec<(String, String)>,
}

pub struct ResourceLoader {
  asset_root: Option<PathBuf>,
  cache: ResourceCache,
  pool: ThreadPool,
  pending: PendingMap,
  resolved: ResolvedMap,
  errors: ErrorMap,
  config: Arc<LoaderConfig>,
}

impl Default for ResourceLoader {
  fn default() -> Self {
    Self::new()
  }
}

impl ResourceLoader {
  pub fn new() -> Self {
    Self {
      asset_root: None,
      cache: ResourceCache::default(),
      pool: ThreadPool::new(4),
      pending: Arc::new(RwLock::new(HashMap::default())),
      resolved: Arc::default(),
      errors: Arc::default(),
      config: Arc::new(LoaderConfig::default()),
    }
  }

  pub fn set_root(&mut self, root: PathBuf) {
    self.asset_root = Some(root)
  }

  pub fn reset_root(&mut self) {
    self.asset_root = None
  }

  pub fn evict_expired(&self) {
    self.cache.evict_expired();
  }

  pub fn flush_cache(&self) {
    self.cache.flush();
    self.resolved.write().clear();
  }

  /// What `path` is, or [`LoadResourceResult::Pending`] while it is loaded: asked for again then, it is not loaded a
  /// second time.
  pub fn load_resource(&self, path: &Arc<str>, config: Option<ResourceConfig>) -> LoadResourceResult {
    if let Some(c) = self.get(path) {
      return c;
    }

    let config = config.unwrap_or_default();

    {
      let mut w = self.pending.write();
      // It may have arrived since it was asked for above: a load puts its result down before it stops being pending.
      if !w.contains_key(path)
        && let Some(c) = self.get(path)
      {
        return c;
      }
      if w.insert(path.clone(), config).is_some() {
        return LoadResourceResult::Pending;
      }
    }

    if path.starts_with("http://") || path.starts_with("https://") {
      self.load_remote(path.clone())
    } else {
      self.load_local(path.clone())
    }

    LoadResourceResult::Pending
  }

  pub fn get(&self, path: &Arc<str>) -> Option<LoadResourceResult> {
    {
      let r = self.errors.read();
      if let Some(e) = r.get(path) {
        return Some(LoadResourceResult::Error(e.clone()));
      }
    }

    if let Some(c) = self.cache.get(path) {
      return Some(LoadResourceResult::Loaded(c.data.clone()));
    }

    self.resolved.write().take(path).map(LoadResourceResult::Loaded)
  }

  /// Keeps `path` as failed though its bytes arrived, where they are not what was asked for: asked for again, it is
  /// told so and not loaded again.
  #[cfg(feature = "image")]
  pub(crate) fn fail(&self, path: &Arc<str>, error: ResourceError) {
    self.errors.write().insert(path.clone(), error);
  }

  pub fn set_config(&mut self, config: LoaderConfig) {
    self.config = Arc::new(config);
  }

  fn resolve_pending(
    pending: PendingMap,
    resolved: ResolvedMap,
    errors: ErrorMap,
    cache: ResourceCache,
    path: Arc<str>,
    result: LoadResourceResult,
  ) {
    // Held until the result is where it is asked for, so that `load_resource` finds one or the other.
    let mut pending = pending.write();
    let Some(config) = pending.remove(&path) else {
      return;
    };

    match result {
      LoadResourceResult::Loaded(ref data) => {
        if config.ttl == 0 {
          let mut w = resolved.write();
          w.insert(path, data.clone());
        } else {
          cache.insert(&path, data.clone(), config);
        }
      }
      LoadResourceResult::Error(err) => {
        errors.write().insert(path, err);
      }
      _ => {}
    }
  }

  fn load_remote(&self, path: Arc<str>) {
    let pending = self.pending.clone();
    let cache = self.cache.clone();
    let resolved = self.resolved.clone();
    let errors = self.errors.clone();
    let config = self.config.clone();

    fn build_req(path: &Arc<str>, config: Arc<LoaderConfig>) -> RequestBuilder<WithoutBody> {
      let mut c = ureq::get(path.as_ref());
      for x in &config.headers {
        c = c.header(x.0.clone(), x.1.clone());
      }
      c
    }

    self.pool.execute(move || {
      let retries = {
        let r = pending.read();
        r.get(&path).map(|c| c.retries).unwrap_or(0)
      };

      let mut last_err = None;
      for _ in 0..=retries {
        match build_req(&path, config.clone()).call() {
          Ok(resp) => match resp.into_body().read_to_vec() {
            Ok(bytes) => {
              let result = LoadResourceResult::Loaded(Arc::new(bytes));
              Self::resolve_pending(pending, resolved, errors, cache, path, result);
              return;
            }
            Err(e) => last_err = Some(e),
          },
          Err(e) => last_err = Some(e),
        }
      }

      let result = if let Some(e) = last_err {
        match e {
          ureq::Error::StatusCode(404) => LoadResourceResult::Error(ResourceError::NotFound),
          ureq::Error::StatusCode(code) => LoadResourceResult::Error(ResourceError::NetworkError(code)),
          _ => LoadResourceResult::Error(ResourceError::Unknown(e.to_string())),
        }
      } else {
        LoadResourceResult::Error(ResourceError::Unknown("failed to read response body".into()))
      };

      Self::resolve_pending(pending, resolved, errors, cache, path, result);
    })
  }

  fn load_local(&self, path: Arc<str>) {
    let path_buf = self.normalize_path(&path);
    let pending = self.pending.clone();
    let cache = self.cache.clone();
    let resolved = self.resolved.clone();
    let errors = self.errors.clone();

    self.pool.execute(move || {
      let retries = {
        let r = pending.read();
        r.get(&path).map(|c| c.retries).unwrap_or(0)
      };

      let mut last_err = None;
      for _ in 0..=retries {
        match std::fs::read(&path_buf) {
          Ok(bytes) => {
            let result = LoadResourceResult::Loaded(Arc::new(bytes));
            Self::resolve_pending(pending, resolved, errors, cache, path, result);
            return;
          }
          Err(e) => last_err = Some(e),
        }
      }

      let result = match last_err.unwrap() {
        e if e.kind() == ErrorKind::NotFound => LoadResourceResult::Error(ResourceError::NotFound),
        e if e.raw_os_error().is_some() => LoadResourceResult::Error(ResourceError::os_err(e.raw_os_error().unwrap())),
        e => LoadResourceResult::Error(ResourceError::Unknown(e.to_string())),
      };

      Self::resolve_pending(pending, resolved, errors, cache, path, result);
    })
  }

  fn normalize_path(&self, path: &Arc<str>) -> PathBuf {
    let mut root = self.asset_root.as_ref().cloned().unwrap_or(PathBuf::new());

    root.push(path.to_string());

    root
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn bytes_nothing_asks_for_are_bounded() {
    let mut kept = ArrivedBytes::default();
    let path = |index: usize| -> Arc<str> { Arc::from(format!("arrived-{index}")) };
    for index in 0..KEPT_ARRIVED + 50 {
      kept.insert(path(index), Arc::new(vec![0; 16]));
    }
    assert_eq!((kept.arrived.len(), kept.bytes), (KEPT_ARRIVED, KEPT_ARRIVED * 16));
    // The oldest are the ones let go of, and one that is taken is not kept.
    assert!(kept.take(&path(0)).is_none());
    assert!(kept.take(&path(KEPT_ARRIVED + 49)).is_some());
    assert_eq!(kept.bytes, (KEPT_ARRIVED - 1) * 16);

    // By their bytes too, but for the latest, which something may wait for.
    let large = KEPT_ARRIVED_BYTES + 1;
    kept.insert(path(0), Arc::new(vec![0; large]));
    assert_eq!((kept.arrived.len(), kept.bytes), (1, large));
    kept.insert(path(1), Arc::new(vec![0; 16]));
    assert_eq!((kept.arrived.len(), kept.bytes), (1, 16));
  }

  #[test]
  fn files_loaded_and_not_asked_for_again_leave_a_bounded_number_of_them() {
    let dir = std::env::temp_dir().join(format!("lurq-arrived-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut loader = ResourceLoader::new();
    loader.set_root(dir.clone());
    for index in 0..KEPT_ARRIVED + 20 {
      std::fs::write(dir.join(index.to_string()), b"data").unwrap();
      loader.load_resource(&Arc::from(index.to_string()), None);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !loader.pending.read().is_empty() {
      assert!(std::time::Instant::now() < deadline, "the files are not loaded");
      std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(loader.resolved.read().arrived.len(), KEPT_ARRIVED);
    drop(loader);
    std::fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn failed_resources_kept_are_bounded() {
    let loader = ResourceLoader::new();
    let first: Arc<str> = Arc::from("lurq-missing-resource-first");
    assert!(matches!(
      loader.load_resource(&first, None),
      LoadResourceResult::Pending
    ));
    let failed = |path: &Arc<str>| {
      let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
      while !matches!(loader.get(path), Some(LoadResourceResult::Error(_))) {
        assert!(std::time::Instant::now() < deadline, "{path} does not fail");
        std::thread::sleep(std::time::Duration::from_millis(1));
      }
    };
    failed(&first);
    // A failure is kept: asked again, it is told so, and nothing reads it again.
    assert!(matches!(
      loader.load_resource(&first, None),
      LoadResourceResult::Error(_)
    ));
    assert!(loader.pending.read().is_empty());
    for index in 0..KEPT_RESOURCE_ERRORS + 50 {
      let path: Arc<str> = Arc::from(format!("lurq-missing-resource-{index}"));
      loader.load_resource(&path, None);
      failed(&path);
    }
    assert_eq!(loader.errors.read().errors.len(), KEPT_RESOURCE_ERRORS);
  }
}
