//! The registries where components keep what each of their instances holds across its builds, by the id of what
//! it is bound to: an entry stays while its instance is in the tree, and is dead once nothing holds it.
//!
//! A build looks its entry up, and the dead are dropped as the registry is used: not by a walk over every entry
//! at every build, which costs a pass that builds n instances n walks over n entries.

use std::{
  collections::HashMap,
  hash::Hash,
  ops::{Deref, DerefMut},
  sync::atomic::{AtomicU64, Ordering},
};

/// How many passes of any window have ended.
static PASSES: AtomicU64 = AtomicU64::new(0);

/// A pass ended: a registry drops its dead at the next build after it.
pub(crate) fn pass_ended() {
  PASSES.fetch_add(1, Ordering::Relaxed);
}

/// Drops the dead entries of `map`, those `live` says are not, when the map is full: when an entry put in next
/// would make it grow its table. For a registry whose dead entries hold nothing (a `Weak`), called before a build
/// looks up or puts in its instance's entry: a walk is paid only when the table would double, once per as many
/// entries as it holds, and the dead are never more than the table holds, at most about twice the most instances
/// there were at once.
pub(crate) fn prune_as_it_grows<K: Eq + Hash, V>(map: &mut HashMap<K, V>, mut live: impl FnMut(&V) -> bool) {
  if map.len() >= map.capacity() {
    map.retain(|_, value| live(value));
  }
}

/// A registry whose dead entries still hold something (signals, refs): it drops them at the first build after a
/// pass ended, once a pass, so that what an unmounted instance kept goes with the next pass, and as it grows
/// ([`prune_as_it_grows`]) where no pass ends.
pub(crate) struct Registry<K, V> {
  map: HashMap<K, V>,
  /// The count of passes ended when the dead were last dropped.
  pruned_after: u64,
}

impl<K, V> Default for Registry<K, V> {
  fn default() -> Self {
    Self {
      map: HashMap::new(),
      pruned_after: 0,
    }
  }
}

impl<K: Eq + Hash, V> Registry<K, V> {
  /// Drops the dead entries, those `live` says are not, where a pass ended since it last did or the map is full.
  pub(crate) fn prune(&mut self, mut live: impl FnMut(&V) -> bool) {
    let passes = PASSES.load(Ordering::Relaxed);
    if passes != self.pruned_after || self.map.len() >= self.map.capacity() {
      self.pruned_after = passes;
      self.map.retain(|_, value| live(value));
    }
  }
}

impl<K, V> Deref for Registry<K, V> {
  type Target = HashMap<K, V>;

  fn deref(&self) -> &Self::Target {
    &self.map
  }
}

impl<K, V> DerefMut for Registry<K, V> {
  fn deref_mut(&mut self) -> &mut Self::Target {
    &mut self.map
  }
}

#[cfg(test)]
mod tests {
  use std::sync::{Arc, Weak};

  use super::*;

  #[test]
  fn the_dead_do_not_pile_up_and_a_full_walk_is_rare() {
    let mut map: HashMap<usize, Weak<()>> = HashMap::new();
    let mut walks = 0;
    let mut alive = Vec::new();
    for id in 0..10_000 {
      let before = map.len();
      prune_as_it_grows(&mut map, |held| held.strong_count() > 0);
      if map.len() < before {
        walks += 1;
      }
      let held = Arc::new(());
      map.insert(id, Arc::downgrade(&held));
      // Ten instances are in the tree at a time.
      alive.push(held);
      if alive.len() > 10 {
        alive.remove(0);
      }
      assert!(map.len() <= 64, "{} entries for 10 instances", map.len());
    }
    assert!(walks < 10_000 / 4, "{walks} walks");
  }

  #[test]
  fn a_registry_drops_the_dead_at_the_first_build_after_a_pass() {
    let mut registry: Registry<usize, Weak<()>> = Registry::default();
    let live = |held: &Weak<()>| held.strong_count() > 0;
    let built: Vec<Arc<()>> = (0..100)
      .map(|id| {
        registry.prune(live);
        let held = Arc::new(());
        registry.insert(id, Arc::downgrade(&held));
        held
      })
      .collect();
    // They leave the tree; the first build after the pass drops them.
    drop(built);
    pass_ended();
    registry.prune(live);
    assert!(registry.is_empty());
  }
}
