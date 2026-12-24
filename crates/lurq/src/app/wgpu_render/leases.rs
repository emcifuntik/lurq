//! What the card may still be working with when nothing is to draw it any more: kept until it has finished.

use std::sync::Arc;

use parking_lot::Mutex;

use crate::images::CardLease;

/// The leases of frames that are drawn no more, kept until the card has finished the work that drew them.
#[derive(Clone, Default)]
pub(super) struct Leases {
  kept: Arc<Mutex<Vec<CardLease>>>,
}

impl Leases {
  pub(super) fn keep(&self, lease: Option<CardLease>) {
    if let Some(lease) = lease {
      self.kept.lock().push(lease);
    }
  }

  /// Lets go of what is kept once the card has done everything given to `queue` so far. Called after a frame
  /// is submitted: what was kept while it was made was drawn by an earlier frame or by that one at the latest.
  pub(super) fn let_go_after(&self, queue: &wgpu::Queue) {
    let kept = std::mem::take(&mut *self.kept.lock());
    if !kept.is_empty() {
      queue.on_submitted_work_done(move || drop(kept));
    }
  }

  /// Lets go of what is kept at once: the card is lost, and does nothing more.
  #[cfg(target_os = "android")]
  pub(super) fn let_go(&self) {
    let kept = std::mem::take(&mut *self.kept.lock());
    drop(kept);
  }
}
