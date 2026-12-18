//! The frames a window's render thread draws, matched with the passes that laid them out.
//!
//! A window that draws on lurq's render thread (`Tree::set_render_thread`) hands its frame over and its pass ends
//! before the frame is presented. Its pass sample waits for the frame ([`ProfilingHandle::defer_pass`]), and the
//! render thread says when it drew the frame, with its spans and its render profile
//! ([`ProfilingHandle::frame_drawn`]). Whichever comes second records the sample: then its present is the
//! frame's own (when the backend's present returned on the render thread), and the inputs the frame answers are
//! presented by it, as a pass that draws on its own thread has them.
use std::{collections::VecDeque, sync::Arc, time::Duration};

use super::{
  collector::{ProfilingHandle, State},
  model::{PassSample, PhaseSpan, PresentTiming, PresentTracker, SampleData},
  phase_slot::PhaseSlot,
};
use crate::{app::profile_types::RenderProfile, time::Instant};

/// Frames or passes kept for one window while they wait for the other: a frame is drawn within a pass or two of
/// its own, and one never drawn (its engine let go of) is not waited for past this.
const MAX_WAITING: usize = 4;

/// A pass whose frame the render thread draws, as its sample is to be recorded once the frame is.
pub(crate) struct DeferredPass {
  pub(crate) frame_id: u64,
  pub(crate) started: Instant,
  pub(crate) sample: PassSample,
  /// When an input that asked for the frame first came since the last present.
  pub(crate) wanted: Option<Instant>,
  pub(crate) refresh: Option<Duration>,
  /// The pass ended wanting the next frame at once.
  pub(crate) wants_next_frame: bool,
  /// The inputs the frame answers have ids below this: those dispatched when its pass ended (`defer_pass`).
  pub(crate) inputs_before: u64,
}

/// A frame the render thread drew, or failed to.
pub(crate) struct DrawnFrame {
  pub(crate) frame_id: u64,
  pub(crate) rendered: bool,
  /// When the backend's present returned.
  pub(crate) presented: Instant,
  pub(crate) profile: Option<RenderProfile>,
  pub(crate) spans: Vec<PhaseSpan>,
  pub(crate) dropped_spans: u32,
}

/// One window's side: its render thread's phases, and what waits.
#[derive(Default)]
pub(crate) struct RenderFrames {
  pub(super) slot: Option<Arc<PhaseSlot>>,
  passes: VecDeque<DeferredPass>,
  drawn: VecDeque<DrawnFrame>,
  presents: PresentTracker,
  /// The last present, when its pass ended wanting the next frame at once.
  continuing_from: Option<Instant>,
}

impl ProfilingHandle {
  /// The slot of the phases of `window`'s render thread; None when the window is not tracked.
  pub(crate) fn render_slot(&self, window: &str) -> Option<Arc<PhaseSlot>> {
    let mut state = self.inner.state.lock().unwrap_or_else(|error| error.into_inner());
    let closed = state.closed;
    let epoch = self.inner.epoch;
    let window = state.windows.get_mut(window)?;
    let open = window.status.open && !closed;
    Some(
      window
        .render
        .slot
        .get_or_insert_with(|| Arc::new(PhaseSlot::new(epoch, open)))
        .clone(),
    )
  }

  /// The pass of frame `pass.frame_id` ended, its frame handed to the render thread: its sample is recorded once
  /// the frame is drawn.
  pub(crate) fn defer_pass(
    &self,
    window: &str,
    #[cfg_attr(not(feature = "perf_profile"), allow(unused_mut))] mut pass: DeferredPass,
  ) {
    let mut state = self.inner.state.lock().unwrap_or_else(|error| error.into_inner());
    #[cfg(feature = "perf_profile")]
    {
      pass.inputs_before = Self::next_interaction(&state);
    }
    let Some(frames) = state.windows.get_mut(window).map(|window| &mut window.render) else {
      return;
    };
    if let Some(at) = frames.drawn.iter().position(|drawn| drawn.frame_id == pass.frame_id) {
      let drawn = frames.drawn.remove(at).unwrap();
      self.record_drawn(&mut state, window, pass, drawn);
      return;
    }
    frames.passes.push_back(pass);
    if frames.passes.len() > MAX_WAITING {
      // Its frame was never drawn: recorded as handed over, with no present.
      let old = frames.passes.pop_front().unwrap();
      self.record_waiting(&mut state, window, old);
    }
  }

  /// The render thread drew (or failed to draw) frame `drawn.frame_id` of `window`.
  pub(crate) fn frame_drawn(&self, window: &str, drawn: DrawnFrame) {
    let mut state = self.inner.state.lock().unwrap_or_else(|error| error.into_inner());
    let Some(frames) = state.windows.get_mut(window).map(|window| &mut window.render) else {
      return;
    };
    if let Some(at) = frames.passes.iter().position(|pass| pass.frame_id == drawn.frame_id) {
      let pass = frames.passes.remove(at).unwrap();
      self.record_drawn(&mut state, window, pass, drawn);
      return;
    }
    frames.drawn.push_back(drawn);
    if frames.drawn.len() > MAX_WAITING {
      frames.drawn.pop_front();
    }
  }

  fn record_waiting(&self, state: &mut State, window: &str, pass: DeferredPass) {
    if self.inner.active.load(std::sync::atomic::Ordering::Acquire) {
      self.record_locked(state, window, pass.started, SampleData::Pass(pass.sample));
    }
  }

  fn record_drawn(&self, state: &mut State, window: &str, pass: DeferredPass, drawn: DrawnFrame) {
    let DeferredPass {
      frame_id,
      started,
      mut sample,
      wanted,
      refresh,
      wants_next_frame,
      inputs_before,
    } = pass;
    let presented_ms = self.millis(drawn.presented);
    let Some(frames) = state.windows.get_mut(window).map(|window| &mut window.render) else {
      return;
    };
    if let Some(frame) = &mut sample.frame {
      frame.render = drawn.profile.unwrap_or_default();
      frame.render_profile_available = drawn.profile.is_some();
    }
    sample.render_spans = drawn.spans;
    sample.dropped_spans = sample.dropped_spans.saturating_add(drawn.dropped_spans);
    if drawn.rendered {
      // First wanted when the frame before ended wanting it, or when the first input that asked for it came.
      let wanted = frames.continuing_from.into_iter().chain(wanted).min();
      let (interval, continuous, missed_vsyncs) = frames.presents.present(drawn.presented, wanted, refresh);
      frames.continuing_from = wants_next_frame.then_some(drawn.presented);
      sample.present = Some(PresentTiming {
        presented_ms,
        interval,
        refresh_interval: refresh,
        continuous,
        missed_vsyncs,
      });
    } else {
      // The render thread could not draw it: no frame, as a pass whose render failed.
      sample.rendered = false;
      sample.frame_id = None;
      sample.frame = None;
      sample.screenshot = false;
    }
    let active = self.inner.active.load(std::sync::atomic::Ordering::Acquire);
    #[cfg(not(feature = "perf_profile"))]
    let _ = frame_id;
    if active {
      self.record_locked(state, window, started, SampleData::Pass(sample));
    }
    // The inputs since the last present are presented by this frame; one not drawn keeps them.
    #[cfg(feature = "perf_profile")]
    if drawn.rendered && active {
      self.inputs_presented_until(state, window, Some((frame_id, drawn.presented)), inputs_before);
    }
    #[cfg(not(feature = "perf_profile"))]
    let _ = inputs_before;
  }
}
