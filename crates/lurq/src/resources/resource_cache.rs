use std::{collections::HashMap, sync::Arc, time::Duration};

use parking_lot::RwLock;

use crate::{resources::ResourceConfig, time::Instant};

#[derive(Clone)]
pub(crate) struct CacheItem {
  pub data: Arc<Vec<u8>>,
  expires_at: Instant,
}

#[derive(Default, Clone)]
pub struct ResourceCache {
  cache: Arc<RwLock<HashMap<Arc<str>, CacheItem>>>,
}

impl ResourceCache {
  pub fn get(&self, key: &Arc<str>) -> Option<CacheItem> {
    let r = self.cache.read();
    let item = r.get(key)?;

    if Instant::now() >= item.expires_at {
      drop(r);
      self.cache.write().remove(key);
      return None;
    }

    Some(item.clone())
  }

  pub fn evict_expired(&self) {
    let now = Instant::now();
    self.cache.write().retain(|_, item| now < item.expires_at);
  }

  pub fn flush(&self) {
    self.cache.write().clear();
  }

  /// Keeps `data` for `key` until its time to live is over. What expired is dropped as it is put in: a key never
  /// asked for again would keep its bytes otherwise.
  pub fn insert(&self, key: &Arc<str>, data: Arc<Vec<u8>>, config: ResourceConfig) -> CacheItem {
    let now = Instant::now();
    let expires_at = now + Duration::from_millis(config.ttl as u64);
    let item = CacheItem { data, expires_at };
    let clone = item.clone();

    let mut cache = self.cache.write();
    cache.retain(|_, item| now < item.expires_at);
    cache.insert(key.clone(), item);

    clone
  }

  /// How many entries it keeps.
  #[cfg(test)]
  pub(crate) fn len(&self) -> usize {
    self.cache.read().len()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn expired_bytes_are_dropped_as_more_are_put_in() {
    let cache = ResourceCache::default();
    for index in 0..100 {
      let config = ResourceConfig { ttl: 1, retries: 0 };
      cache.insert(&Arc::from(format!("expired-{index}")), Arc::new(vec![0; 16]), config);
    }
    std::thread::sleep(Duration::from_millis(5));
    cache.insert(&Arc::from("fresh"), Arc::new(vec![0; 16]), ResourceConfig::default());
    assert_eq!(cache.len(), 1);
  }
}
