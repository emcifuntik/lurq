//! What the app keeps of the images and SVGs it decoded from resources (`Node::resource_image`,
//! `Node::resource_svg`), by their path or address: one decode for every node that shows the same
//! one, and none again when a node of it is built again. What no node holds any more is let go of, the least
//! recently asked for first, past a few kept for a node that comes back.

use std::{collections::HashMap, sync::Arc};

/// Decoded resource images that no node shows, kept at most: a node that shows one again soon (a tab shown
/// again, a list scrolled back) finds it without a decode. Past this many, the least recently asked for go.
pub(crate) const UNUSED_RESOURCE_IMAGES: usize = 32;

/// The decoded RGBA of resource images that no node shows, kept at most, as [`UNUSED_RESOURCE_IMAGES`] says:
/// a quarter of what the decoded-image cache keeps (`images::DEFAULT_BUDGET_BYTES`), so that the images
/// kept for nothing never weigh as much as those shown.
pub(crate) const UNUSED_RESOURCE_IMAGE_BYTES: usize = 32 * 1024 * 1024;

/// Parsed resource SVGs that no node shows, kept at most. A tree is small beside an image's pixels, and an app
/// shows many icons: more of them are kept.
pub(crate) const UNUSED_RESOURCE_SVGS: usize = 64;

/// What the cache keeps: a decode that may be held elsewhere, and how much it weighs.
pub(crate) trait Decoded: Clone {
  /// Whether anything besides the cache holds it: a node that shows it.
  fn held_elsewhere(&self) -> bool;
  /// What it weighs, where that is known: 0 for what has no weight that counts.
  fn bytes(&self) -> usize;
}

#[cfg(feature = "image")]
impl Decoded for crate::images::ImageData {
  fn held_elsewhere(&self) -> bool {
    crate::images::ImageData::held_elsewhere(self)
  }

  fn bytes(&self) -> usize {
    (self.width() as usize) * (self.height() as usize) * 4
  }
}

#[cfg(feature = "canvas")]
impl Decoded for crate::svg::SvgData {
  fn held_elsewhere(&self) -> bool {
    crate::svg::SvgData::held_elsewhere(self)
  }

  fn bytes(&self) -> usize {
    0
  }
}

struct Entry<T> {
  value: T,
  last_used: u64,
}

/// The decodes of resources by their path, with what is kept of those no node shows bounded by a count and a
/// weight.
pub(crate) struct ResourceDecodes<T> {
  entries: HashMap<Arc<str>, Entry<T>>,
  clock: u64,
  /// Something was put in since the last [`settle`](Self::settle): the only way the cache grows.
  grew: bool,
  max_unused: usize,
  max_unused_bytes: usize,
}

impl<T: Decoded> ResourceDecodes<T> {
  /// A cache that keeps at most `max_unused` decodes no node holds, weighing `max_unused_bytes` at most.
  pub(crate) fn new(max_unused: usize, max_unused_bytes: usize) -> Self {
    Self {
      entries: HashMap::new(),
      clock: 0,
      grew: false,
      max_unused,
      max_unused_bytes,
    }
  }

  /// The decode of `key`, now the most recently asked for.
  pub(crate) fn get(&mut self, key: &str) -> Option<T> {
    self.clock += 1;
    let clock = self.clock;
    let entry = self.entries.get_mut(key)?;
    entry.last_used = clock;
    Some(entry.value.clone())
  }

  pub(crate) fn insert(&mut self, key: Arc<str>, value: T) {
    self.clock += 1;
    self.entries.insert(
      key,
      Entry {
        value,
        last_used: self.clock,
      },
    );
    self.grew = true;
  }

  /// How many decodes it keeps.
  #[cfg(test)]
  pub(crate) fn len(&self) -> usize {
    self.entries.len()
  }

  /// Lets go of the decodes no node holds past the count and the weight it keeps, the least recently asked for
  /// first. Called once the nodes of a pass hold what they show; it does nothing where nothing was put in since
  /// it last ran, so a pass that decodes nothing pays nothing.
  pub(crate) fn settle(&mut self) {
    if !std::mem::take(&mut self.grew) {
      return;
    }
    let mut unused: Vec<(u64, usize, Arc<str>)> = self
      .entries
      .iter()
      .filter(|(_, entry)| !entry.value.held_elsewhere())
      .map(|(key, entry)| (entry.last_used, entry.value.bytes(), key.clone()))
      .collect();
    // The most recently asked for first: they are kept while they fit.
    unused.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let mut bytes = 0usize;
    for (index, (_, weight, key)) in unused.into_iter().enumerate() {
      bytes = bytes.saturating_add(weight);
      if index >= self.max_unused || bytes > self.max_unused_bytes {
        self.entries.remove(&key);
      }
    }
  }
}

#[cfg(all(test, feature = "image"))]
mod tests {
  use super::*;
  use crate::images::ImageData;

  fn image() -> ImageData {
    ImageData::from_rgba(vec![255; 4 * 4 * 4], 4, 4)
  }

  #[test]
  fn what_no_node_holds_is_let_go_of_past_the_few_kept() {
    let mut decodes = ResourceDecodes::new(2, usize::MAX);
    let shown: Vec<ImageData> = (0..3)
      .map(|index| {
        let image = image();
        decodes.insert(Arc::from(format!("shown-{index}")), image.clone());
        image
      })
      .collect();
    for index in 0..100 {
      decodes.insert(Arc::from(format!("gone-{index}")), image());
      decodes.settle();
    }
    // What is shown is kept, and of the rest the two asked for last.
    assert_eq!(decodes.len(), 5);
    assert!(decodes.get("shown-0").is_some());
    assert!(decodes.get("gone-99").is_some());
    assert!(decodes.get("gone-98").is_some());
    assert!(decodes.get("gone-97").is_none());
    drop(shown);
  }

  #[test]
  fn the_weight_of_what_no_node_holds_is_bounded() {
    // Each image weighs 64 bytes: two fit in 150.
    let mut decodes = ResourceDecodes::new(usize::MAX, 150);
    for index in 0..10 {
      decodes.insert(Arc::from(format!("image-{index}")), image());
    }
    decodes.settle();
    assert_eq!(decodes.len(), 2);
  }
}
