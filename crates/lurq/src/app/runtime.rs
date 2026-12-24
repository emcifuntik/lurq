#[cfg(feature = "screenshot")]
use std::path::PathBuf;
#[cfg(feature = "devtools")]
use std::sync::Mutex;
use std::{
  sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
  },
  time::Duration,
};

use raw_window_handle::{DisplayHandle, HasDisplayHandle, HasWindowHandle, WindowHandle};

#[cfg(feature = "devtools")]
use crate::app::devtools::{
  DevTools, DevToolsBoolCallback, DevToolsDebugOverlayCallback, DevToolsPathCallback, DevToolsProps, DevToolsSnapshot,
};
#[cfg(feature = "perf_profile")]
use crate::app::profile_types::{FrameProfile, RuntimeMemoryProfile};
#[cfg(feature = "screenshot")]
use crate::app::render_engine::{RenderFrameCapture, RenderFrameCaptureWindowClip};
#[cfg(feature = "form")]
use crate::node::ButtonKind;
use crate::{
  animation::{AnimationEngine, Keyframes, TransitionEngine},
  app::{
    app_state::App,
    component::Component,
    ctx::{
      CollisionStrategy, Ctx, ModalLayer, ModalSpec, ModalTarget, OutsidePress, OverlaySpec, Placement,
      component_tag_name,
    },
    events::{
      DragEvent, DropEvent, DropResult, EventControl, InputSource, KeyboardEvent, MouseButton, MouseEvent,
      MouseEventKind, ScrollEvent, ScrollPhase, ScrollSource, input_source, with_input_source,
    },
    hit_test::{HitRect, hit_test_tree, hit_test_tree_all},
    profile_support::{PerfMeterStats, profile_elapsed, profile_if, profile_scope, profile_value},
    render_engine::{RenderEngine, RenderEngineFactory},
    theme::CaretMode,
  },
  core::{
    ElementRect, ElementRef as OwnedElementRef, ElementRefMut as OwnedElementRefMut, IdGenerator, NodeId, Signal,
    visibility::Area,
  },
  layout::{
    Constraints, Size,
    layout_engine::{ElementLayoutRecord, LayoutEngine, OverlayLayoutIndex, OverlayLayoutRecord},
    layout_kind::{LayoutKind, Position, ScrollAxis, ScrollDirection, ScrollState},
    layout_result::LayoutResult,
    quad::{ClipRect, Quad, QuadContent},
    render_list::{GlyphCmd, RectCmd, RenderGradient, RenderList},
    scrollbar::ScrollBarPart,
    text_style::{FontWeight, TextStyle},
  },
  node::{
    Element, ElementRef, EventHandler, HitTestBehavior, Node, NodeUpdate, SliderOrientation, SyntheticNodeRole,
    TextTransformMode, VoidEventHandler,
    border::{BorderPlacement, BorderRadius, ResolvedBorder, ResolvedBorders},
    color::Color,
    cursor::CursorIcon,
    dimension::Dimension,
    node_kind::{
      CheckboxState, NodeKind, SelectState, SliderAxis, SliderState, SliderThumb, TextInputOverflow, TextInputState,
      TextState,
    },
    transform::Transform2D,
  },
  time::{Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(all(test, feature = "screenshot", feature = "raster"))]
mod atlas_release_tests;
mod autoscroll;
#[cfg(all(test, feature = "screenshot"))]
mod capture_redaction_tests;
#[cfg(test)]
mod caret_blink_tests;
mod file_drag;
mod focus_visible;
mod history_swipe;
mod hover;
#[cfg(all(test, feature = "devtools"))]
mod hover_devtools_tests;
mod ime;
#[cfg(all(test, feature = "screenshot", feature = "raster"))]
mod lost_engine_tests;
mod navigation;
#[cfg(all(test, feature = "screenshot", feature = "raster"))]
mod transparent_window_tests;
pub use ime::{AutofillPeer, KeyboardTraits, TextInputGeometry, TextInputSnapshot};
#[cfg(test)]
mod direction_tests;
mod edit;
pub(crate) mod finger;
#[cfg(test)]
mod finger_tests;
#[cfg(test)]
mod gestures_tests;
#[cfg(all(test, feature = "markdown"))]
mod inline_link_copy_tests;
#[cfg(feature = "markdown")]
mod inline_link_keys;
mod input_token_paint;
mod interaction_groups;
pub(crate) mod key_capture;
mod key_scroll;
mod keyed_focus;
mod keys_first;
mod leaving_layers;
#[cfg(feature = "image")]
mod loading_images;
#[cfg(test)]
mod text_object_copy_tests;
#[cfg(feature = "image")]
pub(crate) use loading_images::note_loading_image_built;
mod menu_row;
mod modal_focus;
mod nested_focus;
mod outside_press;
mod overlay_layers;
mod page_focus;
mod paste;
mod press_repeat;
#[cfg(all(test, feature = "screenshot", feature = "perf_profile"))]
mod profiler_screenshot_tests;
#[cfg(all(target_arch = "wasm32", feature = "clipboard"))]
pub(crate) use paste::copied_rich;
pub use paste::{ClipboardReader, ClipboardWriter};
pub use touch::TouchMomentum;
pub use touch_pointer::TouchRoute;
pub(crate) mod mouse_fingers;
#[cfg(test)]
mod overlay_copies_tests;
#[cfg(test)]
mod refresh_layout_tests;
#[cfg(all(test, feature = "screenshot"))]
mod rich_text_paint_tests;
#[cfg(all(test, feature = "devtools"))]
mod screenshot_blur_tests;
mod scroll_into_view;
mod scroll_rest;
#[cfg(all(test, feature = "screenshot"))]
mod scrolled_text_clip_tests;
mod select_menu;
mod selected_text_lines;
mod tab_navigation;
#[cfg(all(test, feature = "markdown"))]
mod table_copy_tests;
mod touch;
mod touch_pointer;
#[cfg(test)]
mod touch_pointer_tests;
#[cfg(test)]
mod touch_tests;
mod touch_text;
mod trackpad;
mod typeahead;
mod wheel_scroll;
mod window_controls;

use overlay_layers::{HiddenDismiss, OverlayLayers};
use selected_text_lines::{SelectedTextFragment, join_selected_text};

/// Surface of [`Tree::pass_headless`]: it has no window, so passes stop
/// after layout.
struct HeadlessSurface;

impl HasWindowHandle for HeadlessSurface {
  fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
    Err(raw_window_handle::HandleError::Unavailable)
  }
}

impl HasDisplayHandle for HeadlessSurface {
  fn display_handle(&self) -> Result<DisplayHandle<'_>, raw_window_handle::HandleError> {
    Err(raw_window_handle::HandleError::Unavailable)
  }
}

pub(crate) const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(500);
pub(crate) const DOUBLE_CLICK_DISTANCE: f32 = 4.0;
/// How long a vertical wheel delta tells the slant of the horizontal deltas
/// that follow it at the same pointer (see [`Tree::wheel_gesture_vertical`]).
const WHEEL_AXIS_LOCK_WINDOW: Duration = Duration::from_millis(150);
/// How far the pointer may move between them, in logical pixels.
const WHEEL_AXIS_LOCK_DISTANCE: f32 = 8.0;

/// The last wheel or swipe event with a vertical delta: when, where (logical
/// pixels) and how much.
#[derive(Clone, Copy)]
struct RecentVerticalWheel {
  at: Instant,
  x: f32,
  y: f32,
  delta: f32,
}
const SUPPRESSED_CLICK_INTERVAL: Duration = Duration::from_millis(250);
const SUPPRESSED_CLICK_DISTANCE: f32 = 4.0;
const TEXT_INPUT_CARET_BLINK_INTERVAL: Duration = Duration::from_millis(530);
const PERF_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// How long a pass waits for the render thread to finish the frame it draws, before the tree paints canvases.
#[cfg(feature = "canvas")]
const RENDER_SYNC_TIMEOUT: Duration = Duration::from_millis(250);
const VIDEO_TIMELINE_SAMPLE_INTERVAL_MS: u64 = 1_000;
const SLOW_FRAME_PASS_TIMELINE_THRESHOLD: Duration = Duration::from_millis(16);
const PASS_BREAKDOWN_THRESHOLD: Duration = Duration::from_millis(45);
const TRANSPARENT_COLOR: Color = Color::new(0, 0, 0, 0);

/// The frame clear colour: the app root's background, with palette roles
/// resolved through the theme ([`root_page_color`]). Root rect edges are
/// anti-aliased against this colour, so clearing a dark app to white could
/// show a light seam at the window edge.
///
/// A transparent window is cleared to nothing whatever its root is: the root's
/// own rect paints its background, with its corners and its alpha, and what is
/// under the window shows around and through it.
fn root_clear_color(root: Option<&Node>, app: &App, transparent: bool) -> Color {
  if transparent {
    TRANSPARENT_COLOR
  } else {
    root_page_color(root, app)
  }
}

/// The colour of the app's page: the root's background, with palette roles
/// resolved through the theme. The synthetic overlay host that wraps the root
/// while modals or overlays are mounted is skipped. A root without a
/// resolvable background is the theme's `Background`: white in the light
/// palette, so an app that paints no background of its own is dark when the
/// theme is, under text that takes the theme's foreground.
fn root_page_color(root: Option<&Node>, app: &App) -> Color {
  let base = match root {
    Some(host) if host.has_synthetic_role(SyntheticNodeRole::OverlayHost) => host.children.first(),
    root => root,
  };
  let palette = app.theme().palette();
  base
    .and_then(Node::background_color)
    .and_then(|color| color.resolve(&palette))
    .unwrap_or(palette.background)
}
const DEFAULT_SLIDER_THUMB_MIN_SIZE: f32 = 12.0;
/// How many times a frame is laid out again before it is painted for what the observers of a rect before paint
/// change (`ElementRef::observe_rect_before_paint`): one for each level of what is measured within what is measured
/// (a splitter in a splitter's pane), and an end to what would never settle.
const BEFORE_PAINT_PASSES: usize = 4;
#[cfg(feature = "devtools")]
const DEVTOOLS_SYNC_INTERVAL: Duration = Duration::from_millis(100);
#[cfg(feature = "devtools")]
const DEVTOOLS_INTERACTION_SYNC_DELAY: Duration = Duration::from_millis(250);

#[allow(dead_code)]
static IMAGE_BUILD_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);
#[allow(dead_code)]
static IMAGE_REFRESH_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);
static FRAME_PASS_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);
static LAYOUT_FAST_PATH_MISS_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);
static RENDER_LIST_CACHE_HIT_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);
static RENDER_LIST_CACHE_MISS_TIMELINE_LAST_INFO_MS: AtomicU64 = AtomicU64::new(0);

#[allow(dead_code)]
fn log_draw_image_timeline_sampled(
  last_info_ms: &AtomicU64,
  phase: &'static str,
  image_id: u64,
  image_version: u64,
  frame_index: usize,
) {
  if !crate::app::profile_support::video_diagnostics_enabled() {
    return;
  }
  if should_log_video_timeline_sample(last_info_ms) {
    crate::app::profile_support::video_log!(info,
      target: "video::timeline",
      "[video:timeline] draw_image phase={} image_id={} image_version={} frame_index={}",
      phase,
      image_id,
      image_version,
      frame_index
    );
  } else {
    crate::app::profile_support::video_log!(debug,
      target: "video::timeline",
      "[video:timeline] draw_image phase={} image_id={} image_version={} frame_index={}",
      phase,
      image_id,
      image_version,
      frame_index
    );
  }
}

fn should_log_video_timeline_sample(last_info_ms: &AtomicU64) -> bool {
  let now_ms = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_millis()
    .min(u128::from(u64::MAX)) as u64;
  let previous_ms = last_info_ms.load(Ordering::Relaxed);
  now_ms.saturating_sub(previous_ms) >= VIDEO_TIMELINE_SAMPLE_INTERVAL_MS
    && last_info_ms
      .compare_exchange(previous_ms, now_ms, Ordering::Relaxed, Ordering::Relaxed)
      .is_ok()
}

fn timeline_ms(duration: Duration) -> f32 {
  duration.as_secs_f32() * 1000.0
}

fn log_render_list_cache_miss_timeline(reason: &'static str, pass_reasons: PassReasons) {
  if !crate::app::profile_support::video_diagnostics_enabled() {
    return;
  }
  if should_log_video_timeline_sample(&RENDER_LIST_CACHE_MISS_TIMELINE_LAST_INFO_MS) {
    crate::app::profile_support::video_log!(info,
      target: "video::timeline",
      "[video:timeline] render_list_cache phase=miss reason={} pass_reasons={:?}",
      reason,
      pass_reasons
    );
  } else {
    crate::app::profile_support::video_log!(debug,
      target: "video::timeline",
      "[video:timeline] render_list_cache phase=miss reason={} pass_reasons={:?}",
      reason,
      pass_reasons
    );
  }
}

#[allow(clippy::too_many_arguments)]
fn log_layout_fast_path_miss_timeline(
  animation_layout_changed: bool,
  image_resources_changed: bool,
  svg_resources_changed: bool,
  theme_changed: bool,
  has_active_overlays: bool,
  has_dirty_element_ref: bool,
  has_pending_layout_dirty: bool,
  has_runtime_layout_state: bool,
  has_last_layout: bool,
  root_cache_contains: bool,
  root_render_dirty: bool,
  root_child_count: usize,
  component_dirty: bool,
) {
  if !crate::app::profile_support::video_diagnostics_enabled() {
    return;
  }
  if should_log_video_timeline_sample(&LAYOUT_FAST_PATH_MISS_TIMELINE_LAST_INFO_MS) {
    crate::app::profile_support::video_log!(info,
      target: "video::timeline",
      "[video:timeline] layout_fast_path phase=miss animation_layout_changed={} image_resources_changed={} svg_resources_changed={} theme_changed={} has_active_overlays={} has_dirty_element_ref={} has_pending_layout_dirty={} has_runtime_layout_state={} has_last_layout={} root_cache_contains={} root_render_dirty={} root_child_count={} component_dirty={}",
      animation_layout_changed,
      image_resources_changed,
      svg_resources_changed,
      theme_changed,
      has_active_overlays,
      has_dirty_element_ref,
      has_pending_layout_dirty,
      has_runtime_layout_state,
      has_last_layout,
      root_cache_contains,
      root_render_dirty,
      root_child_count,
      component_dirty
    );
  } else {
    crate::app::profile_support::video_log!(debug,
      target: "video::timeline",
      "[video:timeline] layout_fast_path phase=miss animation_layout_changed={} image_resources_changed={} svg_resources_changed={} theme_changed={} has_active_overlays={} has_dirty_element_ref={} has_pending_layout_dirty={} has_runtime_layout_state={} has_last_layout={} root_cache_contains={} root_render_dirty={} root_child_count={} component_dirty={}",
      animation_layout_changed,
      image_resources_changed,
      svg_resources_changed,
      theme_changed,
      has_active_overlays,
      has_dirty_element_ref,
      has_pending_layout_dirty,
      has_runtime_layout_state,
      has_last_layout,
      root_cache_contains,
      root_render_dirty,
      root_child_count,
      component_dirty
    );
  }
}

#[allow(clippy::too_many_arguments)]
fn log_frame_pass_timeline(
  path: &'static str,
  total: Duration,
  layout: Duration,
  quad: Duration,
  glyph: Duration,
  gpu: Duration,
  report: PassReport,
  quad_count: usize,
  rect_count: usize,
  glyph_count: usize,
  text_measure_cache: (usize, usize),
  glyph_cache: (usize, usize),
) {
  if !crate::app::profile_support::video_diagnostics_enabled() {
    return;
  }
  // Text measurement happens during layout — a slow layout with a high
  // measure-miss count means re-shaping, not flex arithmetic.
  let caches = format!(
    "text_measure_hit/miss={}/{} glyph_hit/miss={}/{}",
    text_measure_cache.0, text_measure_cache.1, glyph_cache.0, glyph_cache.1
  );
  let slow = total >= SLOW_FRAME_PASS_TIMELINE_THRESHOLD;
  if slow {
    crate::app::profile_support::video_log!(warn,
      target: "video::timeline",
      "[video:timeline] frame_pass path={} total_ms={:.1} layout_ms={:.1} quad_ms={:.1} glyph_ms={:.1} gpu_ms={:.1} rendered={} cache={} layout_updated={} layout_recalculated={} quad_count={} rect_count={} glyph_count={} {} reasons={:?}",
      path,
      timeline_ms(total),
      timeline_ms(layout),
      timeline_ms(quad),
      timeline_ms(glyph),
      timeline_ms(gpu),
      report.rendered,
      report.used_cached_render_list,
      report.layout_updated,
      report.layout_recalculated,
      quad_count,
      rect_count,
      glyph_count,
      caches,
      report.reasons
    );
  } else if should_log_video_timeline_sample(&FRAME_PASS_TIMELINE_LAST_INFO_MS) {
    crate::app::profile_support::video_log!(info,
      target: "video::timeline",
      "[video:timeline] frame_pass path={} total_ms={:.1} layout_ms={:.1} quad_ms={:.1} glyph_ms={:.1} gpu_ms={:.1} rendered={} cache={} layout_updated={} layout_recalculated={} quad_count={} rect_count={} glyph_count={} {} reasons={:?}",
      path,
      timeline_ms(total),
      timeline_ms(layout),
      timeline_ms(quad),
      timeline_ms(glyph),
      timeline_ms(gpu),
      report.rendered,
      report.used_cached_render_list,
      report.layout_updated,
      report.layout_recalculated,
      quad_count,
      rect_count,
      glyph_count,
      caches,
      report.reasons
    );
  } else {
    crate::app::profile_support::video_log!(debug,
      target: "video::timeline",
      "[video:timeline] frame_pass path={} total_ms={:.1} layout_ms={:.1} quad_ms={:.1} glyph_ms={:.1} gpu_ms={:.1} rendered={} cache={} layout_updated={} layout_recalculated={} quad_count={} rect_count={} glyph_count={} {} reasons={:?}",
      path,
      timeline_ms(total),
      timeline_ms(layout),
      timeline_ms(quad),
      timeline_ms(glyph),
      timeline_ms(gpu),
      report.rendered,
      report.used_cached_render_list,
      report.layout_updated,
      report.layout_recalculated,
      quad_count,
      rect_count,
      glyph_count,
      caches,
      report.reasons
    );
  }
}

fn log_render_list_cache_hit_timeline(
  pass_reasons: PassReasons,
  gpu: Duration,
  rect_count: usize,
  glyph_count: usize,
  image_count: usize,
) {
  if !crate::app::profile_support::video_diagnostics_enabled() {
    return;
  }
  if should_log_video_timeline_sample(&RENDER_LIST_CACHE_HIT_TIMELINE_LAST_INFO_MS) {
    crate::app::profile_support::video_log!(info,
      target: "video::timeline",
      "[video:timeline] render_list_cache phase=hit gpu_ms={:.1} rect_count={} glyph_count={} image_count={} pass_reasons={:?}",
      timeline_ms(gpu),
      rect_count,
      glyph_count,
      image_count,
      pass_reasons
    );
  } else {
    crate::app::profile_support::video_log!(debug,
      target: "video::timeline",
      "[video:timeline] render_list_cache phase=hit gpu_ms={:.1} rect_count={} glyph_count={} image_count={} pass_reasons={:?}",
      timeline_ms(gpu),
      rect_count,
      glyph_count,
      image_count,
      pass_reasons
    );
  }
}

#[cfg(feature = "clipboard")]
fn write_os_clipboard_text(text: &str) -> bool {
  crate::clipboard::copy_to_clipboard(text)
}

#[cfg(not(feature = "clipboard"))]
fn write_os_clipboard_text(_text: &str) -> bool {
  false
}

#[cfg(feature = "devtools")]
fn set_component_debug_metadata(node: &mut Node, ctx: &Ctx) {
  node.set_component_props_debug(ctx.props_debug());
  node.set_component_signals_debug(ctx.signals_debug());
  node.set_component_effects_debug(ctx.effects_debug());
  node.set_component_contexts_debug(ctx.contexts_debug());
  node.set_component_render_debug(Some(ctx.render_debug()));
}

trait AnyRootComponent: Send + Sync {
  fn render(&self, ctx: &mut Ctx) -> Element;
  fn after_layout(&self);
  fn on_mounted(&self);
  fn on_unmounted(&self);
  fn tag_name(&self) -> Arc<str>;
}

struct RootComponentWrapper<C: Component> {
  component: C,
}

impl<C: Component> AnyRootComponent for RootComponentWrapper<C> {
  fn render(&self, ctx: &mut Ctx) -> Element {
    let mut element: Element = self.component.render(ctx).into();
    // The components its output declares (`Element::component`) are mounted now that `ctx` is free again.
    element.node.mount_declared_components(ctx);
    with_edit_menu(ctx, element)
  }

  fn after_layout(&self) {
    self.component.after_layout();
  }

  fn on_mounted(&self) {
    self.component.on_mounted();
  }

  fn on_unmounted(&self) {
    self.component.on_unmounted();
  }

  fn tag_name(&self) -> Arc<str> {
    component_tag_name::<C>()
  }
}

/// The app's root with the menu of editing commands a finger opened declared in it, while one is open: a layer of
/// the window lurq shows by itself, hung from the root. A root that holds no children has none.
fn with_edit_menu(ctx: &Ctx, mut element: Element) -> Element {
  let Some(window) = ctx.window_untracked().cloned() else {
    return element;
  };
  if window.edit_menu().is_none() || !holds_children(&element.node) {
    return element;
  }
  let anchor = match &element.node.element_ref {
    Some(anchor) => anchor.clone(),
    None => {
      let anchor = crate::core::ElementRef::new();
      NodeUpdate::ref_element(&mut *element.node, anchor.clone());
      anchor
    }
  };
  if let Some(menu) = crate::ui::edit_menu::edit_menu_layer(&window, anchor) {
    element.node.children.push(*menu.node);
  }
  element
}

/// Whether a node lays out children: where a layer declared among them is found.
fn holds_children(node: &Node) -> bool {
  matches!(
    node.layout_kind(),
    crate::layout::layout_kind::LayoutKind::Row { .. }
      | crate::layout::layout_kind::LayoutKind::Column { .. }
      | crate::layout::layout_kind::LayoutKind::Stack { .. }
      | crate::layout::layout_kind::LayoutKind::Grid(_)
  )
}

/// A frame capture waiting for the next rendered frame.
#[cfg(feature = "screenshot")]
struct PendingScreenshot {
  target: crate::app::render_engine::RenderCaptureTarget,
  region: Option<crate::app::window::ScreenshotRegion>,
  /// Made for an inspector: sensitive text is painted over.
  redact_sensitive: bool,
}

struct CachedRenderList {
  list: RenderList,
  #[cfg(feature = "raster")]
  image_sources: Vec<Option<crate::images::ImageData>>,
  #[cfg(feature = "raster")]
  video_sources: Vec<Option<crate::images::ImageData>>,
}

/// Whether one of `sources` is to be drawn again: a picture whose frames come by themselves, with a frame not drawn
/// yet, or another that changes by itself. `drawn` are the images of the list drawn last, which `sources` lie along.
#[cfg(feature = "raster")]
fn redraws(sources: &[Option<crate::images::ImageData>], drawn: &[crate::images::ImageCmd]) -> bool {
  sources.iter().zip(drawn).any(|(source, drawn)| {
    source
      .as_ref()
      .is_some_and(|source| source.redraws_after(drawn.version))
  })
}

/// Lets go of the atlas pixels a drawn list holds. A list kept for another
/// frame would otherwise hold a snapshot of the glyph atlas, and the atlas
/// packs its next new glyph into a copy of all its pixels while a snapshot
/// is held. `try_render_cached_render_list` takes the atlas again before it
/// draws the list.
#[cfg_attr(not(feature = "raster"), allow(dead_code))]
fn release_atlas_pixels(list: &mut RenderList) {
  list.atlas.data = Arc::default();
}

/// The marks of [`Tree::timer_marks`], taken before the timers fire and compared after.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TimerMarks {
  component_dirty: bool,
  element_request: bool,
  theme_version: Option<u64>,
  tree_generation: Option<u64>,
  dirty_canvas: bool,
  scroll_into_view: bool,
}

impl TimerMarks {
  fn changed_since(self, before: Self) -> bool {
    self != before
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassReasons {
  pub redraw_requested: bool,
  pub scheduled_redraw: bool,
  pub timer_run: bool,
  pub timer_active: bool,
  pub future_completed: bool,
  pub future_active: bool,
  pub timeline_active: bool,
  pub continuous_redraw_image: bool,
  pub perf_overlay: bool,
  pub pending_click: bool,
  pub input_interaction: bool,
  pub text_input_caret: bool,
  pub theme_changed: bool,
  pub component_dirty: bool,
  pub element_ref_dirty: bool,
  pub layout_dirty: bool,
}

impl PassReasons {
  pub fn any(self) -> bool {
    self.redraw_requested
      || self.scheduled_redraw
      || self.timer_run
      || self.timer_active
      || self.future_completed
      || self.future_active
      || self.timeline_active
      || self.continuous_redraw_image
      || self.perf_overlay
      || self.pending_click
      || self.input_interaction
      || self.text_input_caret
      || self.theme_changed
      || self.component_dirty
      || self.element_ref_dirty
      || self.layout_dirty
  }

  /// The names of the reasons that are set, in declaration order.
  pub fn names(self) -> impl Iterator<Item = &'static str> {
    [
      ("redraw_requested", self.redraw_requested),
      ("scheduled_redraw", self.scheduled_redraw),
      ("timer_run", self.timer_run),
      ("timer_active", self.timer_active),
      ("future_completed", self.future_completed),
      ("future_active", self.future_active),
      ("timeline_active", self.timeline_active),
      ("continuous_redraw_image", self.continuous_redraw_image),
      ("perf_overlay", self.perf_overlay),
      ("pending_click", self.pending_click),
      ("input_interaction", self.input_interaction),
      ("text_input_caret", self.text_input_caret),
      ("theme_changed", self.theme_changed),
      ("component_dirty", self.component_dirty),
      ("element_ref_dirty", self.element_ref_dirty),
      ("layout_dirty", self.layout_dirty),
    ]
    .into_iter()
    .filter_map(|(name, set)| set.then_some(name))
  }

  fn merge(&mut self, other: Self) {
    self.redraw_requested |= other.redraw_requested;
    self.scheduled_redraw |= other.scheduled_redraw;
    self.timer_run |= other.timer_run;
    self.timer_active |= other.timer_active;
    self.future_completed |= other.future_completed;
    self.future_active |= other.future_active;
    self.timeline_active |= other.timeline_active;
    self.continuous_redraw_image |= other.continuous_redraw_image;
    self.perf_overlay |= other.perf_overlay;
    self.pending_click |= other.pending_click;
    self.input_interaction |= other.input_interaction;
    self.text_input_caret |= other.text_input_caret;
    self.theme_changed |= other.theme_changed;
    self.component_dirty |= other.component_dirty;
    self.element_ref_dirty |= other.element_ref_dirty;
    self.layout_dirty |= other.layout_dirty;
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassReport {
  pub required: bool,
  pub rendered: bool,
  pub used_cached_render_list: bool,
  pub layout_updated: bool,
  pub layout_recalculated: bool,
  pub reasons: PassReasons,
}

fn duration_ms(duration: Duration) -> f64 {
  duration.as_secs_f64() * 1000.0
}

fn log_pass_breakdown(
  path: &'static str,
  started_at: Instant,
  setup: Duration,
  initial_cache: Duration,
  layout: Duration,
  second_cache: Duration,
  quad: Duration,
  glyph: Duration,
  gpu: Duration,
  report: PassReport,
) {
  let total = started_at.elapsed();
  if total < PASS_BREAKDOWN_THRESHOLD {
    return;
  }

  crate::app::profile_support::video_log!(debug,
    target: "video::watch::lurq",
    "lurq pass breakdown path={} total_ms={:.2} setup_ms={:.2} initial_cache_ms={:.2} layout_ms={:.2} second_cache_ms={:.2} quad_ms={:.2} glyph_ms={:.2} gpu_ms={:.2} rendered={} cached={} required={} reasons={:?}",
    path,
    duration_ms(total),
    duration_ms(setup),
    duration_ms(initial_cache),
    duration_ms(layout),
    duration_ms(second_cache),
    duration_ms(quad),
    duration_ms(glyph),
    duration_ms(gpu),
    report.rendered,
    report.used_cached_render_list,
    report.required,
    report.reasons
  );
}

// Retain callbacks and external state so removal can blur the old control even
// after reconciliation has dropped its Node. Never recover focus by an old path.
#[derive(Default)]
struct FocusMemory {
  /// The elements that hear the focus leave, from the outermost to the focused one, each with its `on_blur`
  /// handlers: the focused element and every element it is in that has focus or blur handlers.
  heard: Vec<(NodeId, Vec<VoidEventHandler>)>,
  refs: Vec<OwnedElementRef>,
  /// The element refs of the focused node and of the nodes it is in: what is focus-visible within.
  within: Vec<OwnedElementRef>,
  interactions: Vec<crate::node::interaction_state::InteractionState>,
  input: Option<TextInputState>,
}
impl FocusMemory {
  fn capture(root: &Node, input_path: &[usize], input_id: NodeId, event_id: NodeId) -> Self {
    let mut memory = Self::default();
    for id in [input_id, event_id] {
      if let Some(node) = find_node_by_id(root, id) {
        if let Some(reference) = &node.element_ref {
          memory.refs.push(reference.clone());
        }
        if let Some(state) = &node.interaction {
          memory.interactions.push(state.clone());
        }
        if let NodeKind::TextInput { state, .. } = node.node_kind() {
          memory.input = Some(state.clone());
        }
      }
    }
    memory.heard = focus_hearers(root, input_path, event_id)
      .into_iter()
      .map(|node| (node.node_id(), node.events.on_blur.clone()))
      .collect();
    memory
  }

  /// Whether `id` is one of the elements that hear the focus leave.
  fn hears(&self, id: NodeId) -> bool {
    self.heard.iter().any(|(heard, _)| *heard == id)
  }

  /// Lets the focus go: its states are put back, and every element that heard it come hears it leave, the focused
  /// one first, but those in `staying`, which the focus stays in.
  fn clear(self, staying: &[NodeId]) {
    for reference in self.refs {
      reference.set_focused(false);
    }
    for reference in self.within {
      reference.set_focus_visible_within(false);
    }
    for state in self.interactions {
      state.set_focused(false);
    }
    if let Some(input) = self.input {
      input.set_focused(false);
    }
    for (id, handlers) in self.heard.into_iter().rev() {
      if staying.contains(&id) {
        continue;
      }
      for handler in handlers {
        handler.call();
      }
    }
  }
}

/// The elements that hear the focus come to the node at `input_path` and leave it, from the outermost in: the
/// node itself and every element it is in, where they have focus or blur handlers. `on_focus` is called as the
/// focus comes into an element from outside it, and `on_blur` as it leaves the element for something outside it,
/// however it moved: Tab, a press, the app's request. `event_id` is the element a request named, which hears too
/// where it is not one of them.
fn focus_hearers<'a>(root: &'a Node, input_path: &[usize], event_id: NodeId) -> Vec<&'a Node> {
  let listens = |node: &Node| !node.events.on_focus.is_empty() || !node.events.on_blur.is_empty();
  let mut hearers = Vec::new();
  let mut current = root;
  if listens(current) {
    hearers.push(current);
  }
  for &index in input_path {
    let Some(child) = current.children().get(index) else {
      break;
    };
    current = child;
    if listens(current) {
      hearers.push(current);
    }
  }
  if !hearers.iter().any(|node| node.node_id() == event_id)
    && let Some(node) = find_node_by_id(root, event_id).filter(|node| listens(node))
  {
    hearers.push(node);
  }
  hearers
}

pub struct Tree {
  profiling: crate::app::profiler::producer::WindowProfiler,
  id_gen: IdGenerator,
  layout_engine: LayoutEngine,
  render_engine: Option<Box<dyn RenderEngine>>,
  render_engine_factory: Option<RenderEngineFactory>,
  /// When an engine was last made in the place of one that was lost.
  render_engine_replaced: Option<Instant>,
  /// Whether the window is lurq's own tooling (DevTools): its engines run none of the app's extensions.
  draws_tooling: bool,
  /// Whether the window's engines draw on lurq's render thread (`set_render_thread`).
  render_thread: bool,
  root: Option<Node>,
  root_component: Option<Box<dyn AnyRootComponent>>,
  root_ctx: Option<Ctx>,
  last_layout: Option<Arc<LayoutResult>>,
  /// The nodes the last layout dropped from their Row/Column
  /// (`ShrinkLimit::Drop`). Kept while the layout is invalidated, so focus
  /// requested before the next layout cannot land inside them either.
  dropped_nodes: Vec<NodeId>,
  /// Nodes to scroll into view after the next layout (focus requests and
  /// `ElementHandle::scroll_into_view`); see [`scroll_into_view`].
  pending_scroll_into_view: Vec<NodeId>,
  layout_constraints_override: Option<Constraints>,
  viewport_physical: Size,
  scale_factor: f32,
  window: crate::app::window::Window,
  /// Where the pointer last was, and the source of the input that put it
  /// there; `None` once it left the window. The hover is hit-tested again
  /// there after a layout moves content.
  pointer: Option<hover::PointerAt>,
  /// Whether a shell asked for where the window's controls are, after each layout: see `window_controls`.
  publishes_window_controls: bool,
  hover_path: Vec<NodeId>,
  /// The row a group of rows stepped to that its list had not built: focused once it is (`nested_focus`).
  pending_row_focus: Option<nested_focus::PendingRowFocus>,
  /// The states of the nodes an interaction group around them lights: see `interaction_groups`.
  within_states: Vec<crate::node::interaction_state::InteractionState>,
  /// The disabled element the pointer is on: not hovered, but it heard the pointer come (`hover::enter_disabled`).
  disabled_hover: Option<NodeId>,
  active_path: Vec<NodeId>,
  dragging_scroll: Option<ScrollDrag>,
  /// The last layout left something stale ([`verify_scroll_offsets`]): what the next finds is said at DEBUG.
  stale_layout_said: bool,
  /// The middle-button autoscroll under way (`middle_button_autoscroll`).
  autoscroll: Option<autoscroll::Autoscroll>,
  /// The scroll containers a mouse's wheel left on their way ([`Tree::wheel`]).
  wheel_scrolls: Vec<wheel_scroll::WheelScroll>,
  /// Whether a notch of the wheel is animated, as the theme said at the last pass: it is not with motion
  /// reduced or the theme's `smooth_scroll` off.
  wheel_motion: bool,
  dragging_slider: Option<SliderDrag>,
  dragging_text_selection: Option<TextSelectionDrag>,
  /// Where the selection in the selectable texts started, which a Shift
  /// press extends from.
  selectable_text_anchor: Option<SelectableTextAnchor>,
  /// The text input whose tokens the pointer was last over, which is told when it leaves.
  token_hover: Option<TextInputState>,
  active_drag: Option<ActiveDrag>,
  /// Files from the OS dragged over the window; see `file_drag`.
  file_drag: Option<file_drag::FileDragSession>,
  /// Runtime images still decoding after the last pass; see `loading_images`.
  #[cfg(feature = "image")]
  pending_images: Vec<(crate::images::ImageKey, Option<crate::images::ImageSizeCap>)>,
  /// The waker the decoded-image cache calls for this tree's window, made once.
  #[cfg(feature = "image")]
  loading_image_waker: Option<crate::app::window::WindowWaker>,
  /// The window's loop, noted for the medias this thread listens to: what wakes it when one of them changed.
  #[cfg(feature = "media")]
  media_loop: Option<crate::media::LoopNoted>,
  /// This tree's loop, as one of its thread's: what the thread's own timers and frames wake (`ctx::thread_work`).
  thread_loop: Option<crate::app::ctx::thread_work::ThreadLoop>,
  /// The window's loop, as the pictures it draws whose frames come by themselves wake it with each new one.
  #[cfg(feature = "raster")]
  frame_waker: Option<crate::app::window::WindowWaker>,
  /// The loading-image nodes built when the tree last walked for them.
  #[cfg(feature = "image")]
  loading_images_built_seen: u64,
  /// What paste shortcuts read instead of the OS clipboard; see `paste`.
  clipboard_reader: Option<Arc<dyn paste::ClipboardReader>>,
  /// What copies write instead of the OS clipboard; see `paste`.
  clipboard_writer: Option<Arc<dyn paste::ClipboardWriter>>,
  focus_memory: FocusMemory,
  /// The focus group the focused element is in, and which of the group's stops it is: where the focus goes
  /// when the element leaves the tree and the group stays.
  focus_group_place: Option<(NodeId, usize)>,
  focused_node: Option<NodeId>,
  focused_event_node: Option<NodeId>,
  focused_path: Option<Vec<usize>>,
  focused_event_path: Option<Vec<usize>>,
  /// The modality of the last focus-moving input; see [`focus_visible`].
  input_modality: focus_visible::InputModality,
  /// The focus is one that is shown whatever the last input was: an app asked for it so, or a layer that takes the
  /// focus put it there as it opened. Until the focus goes elsewhere or a pointer is pressed.
  focus_shown: bool,
  text_input_caret_blink_started_at: Instant,
  text_input_caret_visible: bool,
  cursor: CursorIcon,
  click_tracker: ClickTracker,
  text_click_tracker: TextClickTracker,
  /// How far apart, in physical pixels, two presses may land and still be one double click, when a shell set
  /// it; see `set_double_click_distance`.
  double_click_distance: Option<f32>,
  /// How long after a press the next one is still a double click, when a shell set it.
  double_click_interval: Option<Duration>,
  click_press: Option<ClickPress>,
  /// A press held on an element that repeats it (`repeat_press`).
  press_repeat: Option<press_repeat::PressRepeat>,
  /// A left press that only closed popups (`OutsidePress::Consume`); its
  /// release is swallowed too.
  swallowed_press: Option<MouseButton>,
  /// What a press's handler asked the focus to go to ([`MouseEvent::focus_key`]): the focus group around the focus
  /// as it was pressed, and the key. Carried out once the render the press causes is done.
  pressed_focus_key: Option<(NodeId, Arc<str>)>,
  suppressed_click: Option<SuppressedClick>,
  needs_redraw: bool,
  tree_rebuilt_since_layout: bool,
  pending_pass_reasons: PassReasons,
  scheduled_redraw_at: Option<Instant>,
  scheduled_redraw_due: bool,
  /// When a scrollbar shown only on hover next changes, as of the last painted frame: the frame then must paint
  /// it again, not show the cached render list.
  scrollbar_change_at: Option<Instant>,
  recent_vertical_wheel: Option<RecentVerticalWheel>,
  perf_overlay_enabled: bool,
  perf_overlay_stats: PerfMeterStats,
  perf_overlay_last_sample: Instant,
  perf_overlay_last_seen_frame: u64,
  perf_overlay_frames_since_sample: u64,
  secondary_windows: Vec<SecondaryWindow>,
  #[cfg(feature = "screenshot")]
  pending_screenshot: Option<PendingScreenshot>,
  /// Recognizes trackpad swipes between pages in the scroll gestures.
  history_swipes: history_swipe::HistorySwipes,
  /// What a finger's scroll gesture scrolls; see `touch_scroll_begin`.
  touch_scroll_targets: Vec<NodeId>,
  /// The scroll being delivered is a finger's, and goes to `touch_scroll_targets`.
  touch_scroll_latched: bool,
  touch_scroll: touch::TouchScroll,
  touch_momentum: TouchMomentum,
  touch_pointer: touch_pointer::TouchPointerState,
  /// A trackpad's pinch and rotation under way; see [`trackpad`].
  trackpad: trackpad::TrackpadGestures,
  /// The finger that is the pointer, as a touch screen's shell gives it; see [`finger`].
  finger: finger::TouchPointer,
  /// Text by touch: the caret's loupe and the selection's handles; see [`touch_text`].
  touch_text: touch_text::TouchText,
  /// Dots drawn where fingers the mouse stands for are; see [`Tree::set_touch_marks`].
  touch_marks: Vec<(f32, f32)>,
  /// Where the sensitive text of the last full render list was painted, for
  /// captures made for inspection (`app::capture_redaction`).
  #[cfg(feature = "screenshot")]
  capture_redactions: Vec<crate::app::capture_redaction::RedactedArea>,
  #[cfg(feature = "screenshot")]
  sensitive_quads: Vec<usize>,
  /// What draws the parts of the window the system draws over the app's frame, laid over a screenshot
  /// (`app::capture_overlay`).
  #[cfg(feature = "screenshot")]
  system_pictures: Option<crate::app::capture_overlay::SystemPictures>,
  #[cfg(feature = "devtools")]
  pub(crate) devtools: Option<DevToolsWindow>,
  #[cfg(feature = "devtools")]
  devtools_state: DevToolsState,
  #[cfg(feature = "devtools")]
  debug_overlay_node_path: Option<Vec<usize>>,
  frame_count: u64,
  #[cfg(feature = "perf_profile")]
  last_profile: FrameProfile,
  #[cfg(feature = "perf_profile")]
  last_memory_profile: RuntimeMemoryProfile,
  #[cfg(feature = "perf_profile")]
  last_memory_profile_sample: Option<Instant>,
  transition_engine: TransitionEngine,
  animation_engine: AnimationEngine,
  /// The time animations and transitions tick at instead of each pass's: see [`Tree::set_animation_clock`].
  animation_clock: Option<Instant>,
  /// The shell says the window cannot be seen (minimized or covered): the app's frame callbacks are paused.
  frames_hidden: bool,
  /// A frame callback was paused since it last ran: its next frame has a delta of zero.
  frames_missed: bool,
  /// When the app's frame callbacks last ran, on the runtime's clock.
  frames_ran_at: Option<Instant>,
  /// The time presses are given at instead of the wall clock's: see [`Tree::set_press_clock`].
  press_clock: Option<Instant>,
  last_theme_version: u64,
  quad_scratch: Vec<Quad>,
  render_rects: Vec<RectCmd>,
  render_glyphs: Vec<GlyphCmd>,
  #[cfg(feature = "raster")]
  render_images: Vec<crate::images::ImageCmd>,
  render_layers: Vec<crate::layout::opacity_layer::LayerCmd>,
  render_backdrops: Vec<crate::layout::backdrop::BackdropCmd>,
  render_glasses: Vec<crate::layout::glass::GlassCmd>,
  /// Where the light on the rims of glass comes from: see [`Tree::set_glass_light`].
  glass_light: [f32; 2],
  /// The glasses that follow their backdrop, by the id of their first node: which look each has and how far
  /// it is on its way to it.
  glass_tones: std::collections::HashMap<u64, GlassToneState>,
  /// When a glass on its way from one look to the other is painted next.
  glass_tone_change_at: Option<Instant>,
  /// The open selects with an option whose tooltip waits to show, and when it shows: their list is built again
  /// then.
  select_option_tips: Vec<(crate::node::select_state::WeakSelectState, Instant)>,
  /// The open selects whose list has a search row, as the last pass built them: the select's node and what
  /// refers to the row's text input.
  select_searches: Vec<(NodeId, OwnedElementRef)>,
  /// Those of `select_searches` whose list the pass before did not have: the lists that opened.
  select_searches_opened: Vec<NodeId>,
  /// The search row that has the focus its list gave it (`runtime/select_menu.rs`).
  select_search: Option<select_menu::SearchFocus>,
  /// Whether the frame painted last had a glass in it.
  has_glass: bool,
  opacity_groups: Vec<crate::layout::opacity_layer::OpacityGroup>,
  cached_render_list: Option<CachedRenderList>,
  #[cfg(feature = "canvas")]
  canvas_registry: Vec<crate::canvas::CanvasHandle>,
  /// Whether every canvas laid out is drawn on the CPU: [`Tree::set_software_canvases`].
  #[cfg(feature = "canvas")]
  software_canvases: bool,
  overlay_dismiss_entries: Vec<OverlayDismissEntry>,
  /// The anchor of each overlay host layer after the page, in host order;
  /// `None` for a select menu or a modal over the page.
  overlay_layer_anchors: Vec<Option<OwnedElementRef>>,
  /// For each layer of `overlay_layer_anchors` whose overlay takes the focus, the layer its anchor is in (counted
  /// from 1, as the host's children after the page are), where that is a layer: a submenu's is its menu's.
  overlay_layer_parents: Vec<Option<usize>>,
  /// The anchors of the open overlays that take the focus, as the last layout had them: what tells an
  /// overlay that opens or closes from one that stays open.
  overlay_focus_movers: Vec<OwnedElementRef>,
  /// The anchors of the open overlays that hold Tab while the focus is in them (`Overlay::traps_tab`).
  overlay_tab_traps: Vec<OwnedElementRef>,
  /// The element the focus goes to in an overlay that takes it and has just opened, once the pass has put
  /// the interaction state back.
  overlay_focus_entry: Option<NodeId>,
  /// What had the focus in a layer taken back while it left: it has it again (`leaving_layers`).
  overlay_focus_back: Option<FocusTarget>,
  /// What had the focus as each open overlay that takes it opened, by its anchor: where the focus goes back to
  /// as it closes.
  overlay_focus_returns: Vec<(OwnedElementRef, Option<FocusTarget>)>,
  /// The node that declares each overlay host layer after the page, in host
  /// order, where it has an id: what tells a layer from another between
  /// passes. `None` for a layer that is leaving.
  overlay_layer_origins: Vec<Option<NodeId>>,
  /// The open modals that take the focus, by the node that declares each, the first opened first, with what
  /// had the focus before each opened: see [`modal_focus`].
  modal_focus: Vec<(NodeId, Option<FocusTarget>, Option<tab_navigation::FocusStart>)>,
  /// Where Tab goes on from while nothing has the focus, a browser's sequential focus navigation starting point:
  /// the node that last had the focus and its path then, or the one a press that took no focus was on. See
  /// [`tab_navigation::FocusStart`].
  focus_start: Option<tab_navigation::FocusStart>,
  /// The modals that take the focus among the layers the last pass built.
  built_focus_modals: Vec<NodeId>,
  /// The open modals (dialogs, not the window's chrome), by the node that declares each, in the order they opened:
  /// the one opened last is stacked over the others whatever their order in the tree. See [`modal_focus`].
  modal_open_order: Vec<NodeId>,
  /// The open modals met by the pass being built, to forget those that closed.
  modals_met: Vec<NodeId>,
  /// The modals the last pass built, each with the declaration it was built from and where: the next pass keeps
  /// the layer of one whose declaration and place did not change (issue #386).
  modals_built: Vec<(Arc<crate::app::ctx::ModalSpec>, crate::core::element_ref::ElementRect)>,
  /// The arrow keys moved the focus in a group that follows the pointer, and took the hover away with it: the
  /// hover stays away, under a pointer that holds still, until the pointer moves.
  hover_held_by_keys: bool,
  /// What has been typed into the typeahead of a focus group, and when: see [`typeahead`].
  typeahead: Option<typeahead::Typeahead>,
  /// Alt is down and nothing else was pressed since: its release puts the focus on a row of menus. See
  /// [`menu_row`].
  alt_alone: bool,
  /// Whether an element of the tree takes every key: see [`key_capture`].
  keys_captured: bool,
  /// What had the focus before Alt alone put it on a row of menus, which Alt alone again gives it back to.
  menu_row_return: Option<FocusTarget>,
  /// The closed layers the overlay host still draws, while their exit
  /// animations play: see [`leaving_layers`].
  leaving_layers: Vec<leaving_layers::LeavingLayer>,
  /// The roots of the layers and of the children that began to leave, until
  /// input is taken out of them.
  layers_left: Vec<NodeId>,
  /// The removed children the tree still draws where they were, while their
  /// exit animations play: see [`leaving_layers`].
  leaving_children: Vec<leaving_layers::LeavingLayer>,
  /// The anchors of the dropdowns in the tree, open or closed, while the
  /// overlay host is up: a press on one switches dropdowns.
  dropdown_anchors: Vec<OwnedElementRef>,
  /// Key releases that belong to an input method composition.
  ime_keys: ime::ImeKeys,
  /// Monotonic id source for secondary windows; ids are never reused so a
  /// closed window can be reported as gone instead of resolving to whatever
  /// window later occupies its Vec slot.
  next_secondary_window_id: u64,
  /// MCP server state; present only on the root tree after `enable_mcp`.
  #[cfg(feature = "mcp")]
  pub(crate) mcp: Option<Box<crate::mcp::McpState>>,
  /// Parked `lurq_wait` replies, resolved as this tree's frames complete.
  #[cfg(feature = "mcp")]
  pub(crate) mcp_wait_entries: Vec<crate::mcp::McpWaitEntry>,
  /// MCP calls run again once their window is laid out (a `lurq_act` that met a tree rebuilt since its last
  /// layout); on the root tree, which drains the calls.
  #[cfg(feature = "mcp")]
  pub(crate) mcp_deferred: Vec<crate::mcp::McpDeferredCall>,
  /// Set when an MCP call delivered held input (a `press`, a `move` while
  /// something is held, ...); the shell presents right after the drain, as it
  /// does from inside a real mouse-move stream.
  #[cfg(feature = "mcp")]
  pub(crate) mcp_input_present: bool,
}

struct OverlayDismissEntry {
  anchor: OwnedElementRef,
  bounds: ElementRect,
  open: Signal<bool>,
  dismiss_on_outside_click: bool,
  outside_press: OutsidePress,
  dismiss_on_escape: bool,
  /// What runs after a press outside it or Escape closed it.
  on_dismiss: Option<crate::app::ctx::OverlayDismiss>,
  /// The overlay's index among the overlay host's children (the page is 0).
  /// A press on a layer above it, such as a select menu or a popup opened
  /// from inside it, is not outside it.
  layer: usize,
  /// Whether the overlay is drawn. One hidden with its anchor out of view
  /// has nothing a press could land on: every press is outside it.
  shown: bool,
}

#[cfg_attr(not(feature = "winit"), allow(dead_code))]
pub(crate) struct SecondaryWindow {
  /// Stable id minted by the root tree on push; never reused, unlike the
  /// window's Vec index.
  id: u64,
  /// Optional app-assigned machine name (titles aren't unique) so external
  /// tooling can target `window: "settings"`.
  name: Option<String>,
  title: String,
  width: u32,
  height: u32,
  /// Whether the OS window is created with native decorations.
  decorations: bool,
  /// The OS window's ways with the desktop: transparent, hidden, kept on top, off the taskbar, never activated,
  /// let the mouse through.
  traits: crate::app::window::traits::WindowTraits,
  /// Where the OS window is put, in physical pixels of the desktop; where the system puts it, without.
  position: Option<(i32, i32)>,
  tree: Tree,
  open: bool,
  /// Whether it was closed and what it showed was let go of: its tree is an empty one.
  let_go: bool,
  metadata: SecondaryWindowMetadata,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SecondaryWindowMetadata {
  pub(crate) window_id: Option<String>,
  pub(crate) raw_window_handle: Option<String>,
  pub(crate) raw_display_handle: Option<String>,
  pub(crate) hwnd: Option<isize>,
}

#[cfg(feature = "devtools")]
#[cfg_attr(not(feature = "winit"), allow(dead_code))]
pub(crate) struct DevToolsWindow {
  pub(crate) secondary_index: usize,
  pub(crate) metadata: SecondaryWindowMetadata,
}

#[cfg_attr(not(feature = "winit"), allow(dead_code))]
impl SecondaryWindow {
  #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
  fn new(title: impl Into<String>, width: u32, height: u32, tree: Tree) -> Self {
    let title = title.into();
    tree.window().record_initial_title(&title);
    Self {
      id: 0,
      name: None,
      title,
      width,
      height,
      decorations: true,
      traits: Default::default(),
      position: None,
      tree,
      open: true,
      let_go: false,
      metadata: SecondaryWindowMetadata::default(),
    }
  }

  fn with_name(mut self, name: Option<String>) -> Self {
    self.name = name;
    self
  }

  #[cfg_attr(not(feature = "mcp"), allow(dead_code))]
  pub(crate) fn id(&self) -> u64 {
    self.id
  }

  #[cfg_attr(not(feature = "mcp"), allow(dead_code))]
  pub(crate) fn name(&self) -> Option<&str> {
    self.name.as_deref()
  }

  fn with_decorations(mut self, decorations: bool) -> Self {
    self.decorations = decorations;
    self
  }

  fn with_traits(mut self, traits: crate::app::window::traits::WindowTraits) -> Self {
    self.traits = traits;
    self.tree.window().set_transparent(traits.transparent);
    self
  }

  fn with_position(mut self, position: Option<(i32, i32)>) -> Self {
    self.position = position;
    self
  }

  #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
  fn new_closed(title: impl Into<String>, width: u32, height: u32, tree: Tree) -> Self {
    let mut window = Self::new(title, width, height, tree);
    window.open = false;
    window
  }

  #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
  fn open(&mut self) -> bool {
    if self.open {
      return false;
    }
    self.open = true;
    self.tree.profiling.set_open(true);
    true
  }

  fn close(&mut self) -> bool {
    if !self.open {
      return false;
    }
    self.open = false;
    self.tree.profiling.set_open(false);
    self.set_metadata(SecondaryWindowMetadata::default());
    true
  }

  pub(crate) fn title(&self) -> &str {
    &self.title
  }

  pub(crate) fn width(&self) -> u32 {
    self.width
  }

  pub(crate) fn height(&self) -> u32 {
    self.height
  }

  pub(crate) fn decorations(&self) -> bool {
    self.decorations
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn traits(&self) -> crate::app::window::traits::WindowTraits {
    self.traits
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn position(&self) -> Option<(i32, i32)> {
    self.position
  }

  pub(crate) fn tree(&self) -> &Tree {
    &self.tree
  }

  pub(crate) fn tree_mut(&mut self) -> &mut Tree {
    &mut self.tree
  }

  pub(crate) fn set_metadata(&mut self, metadata: SecondaryWindowMetadata) {
    self.metadata = metadata;
  }
}

#[cfg(feature = "devtools")]
struct DevToolsState {
  debug_overlay_path: Arc<Mutex<Option<Vec<usize>>>>,
  overlay_enabled: Arc<Mutex<bool>>,
  pick_mode: Arc<Mutex<bool>>,
  selected_path: Arc<Mutex<Vec<usize>>>,
  selected_path_dirty: Arc<Mutex<bool>>,
  screenshot_request: Arc<Mutex<Option<DevToolsScreenshotRequest>>>,
  picked_path: Option<Vec<usize>>,
  picked_revision: u64,
  snapshot_revision: u64,
  last_sync: Instant,
  last_input_interaction: Instant,
}

#[cfg(feature = "devtools")]
struct DevToolsScreenshotRequest {
  node_path: Vec<usize>,
  output_path: PathBuf,
  attempts: u8,
}

#[cfg(feature = "devtools")]
impl Default for DevToolsState {
  fn default() -> Self {
    Self {
      debug_overlay_path: Arc::new(Mutex::new(None)),
      overlay_enabled: Arc::new(Mutex::new(true)),
      pick_mode: Arc::new(Mutex::new(false)),
      selected_path: Arc::new(Mutex::new(Vec::new())),
      selected_path_dirty: Arc::new(Mutex::new(false)),
      screenshot_request: Arc::new(Mutex::new(None)),
      picked_path: None,
      picked_revision: 0,
      snapshot_revision: 0,
      last_sync: Instant::now() - DEVTOOLS_SYNC_INTERVAL,
      last_input_interaction: Instant::now() - DEVTOOLS_INTERACTION_SYNC_DELAY,
    }
  }
}

#[cfg(feature = "devtools")]
fn devtools_debug_overlay_callback(debug_overlay_path: Arc<Mutex<Option<Vec<usize>>>>) -> DevToolsDebugOverlayCallback {
  Arc::new(move |path| {
    *debug_overlay_path.lock().unwrap() = path;
  })
}

#[cfg(feature = "devtools")]
fn devtools_bool_callback(value: Arc<Mutex<bool>>) -> DevToolsBoolCallback {
  Arc::new(move |enabled| {
    *value.lock().unwrap() = enabled;
  })
}

#[cfg(feature = "devtools")]
fn devtools_selected_path_callback(
  selected_path: Arc<Mutex<Vec<usize>>>,
  selected_path_dirty: Arc<Mutex<bool>>,
) -> DevToolsPathCallback {
  Arc::new(move |path| {
    *selected_path.lock().unwrap() = path;
    *selected_path_dirty.lock().unwrap() = true;
  })
}

#[cfg(feature = "devtools")]
fn devtools_save_node_screenshot_callback(
  screenshot_request: Arc<Mutex<Option<DevToolsScreenshotRequest>>>,
) -> DevToolsPathCallback {
  Arc::new(move |node_path| {
    let screenshot_request = screenshot_request.clone();
    std::thread::spawn(move || {
      let Some(mut output_path) = devtools_pick_screenshot_path() else {
        return;
      };

      match output_path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) if extension.eq_ignore_ascii_case("png") => {}
        _ => {
          output_path.set_extension("png");
        }
      }

      *screenshot_request.lock().unwrap() = Some(DevToolsScreenshotRequest {
        node_path,
        output_path,
        attempts: 0,
      });
    });
  })
}

/// Asks where to save a node screenshot. `None` when the dialog is cancelled.
#[cfg(all(feature = "devtools", not(any(target_os = "ios", target_os = "android"))))]
fn devtools_pick_screenshot_path() -> Option<std::path::PathBuf> {
  rfd::FileDialog::new()
    .add_filter("PNG image", &["png"])
    .set_file_name("lurq-node.png")
    .save_file()
}

/// iOS and Android have no save dialog (`rfd` has no backend for them), so a node screenshot is not saved there.
#[cfg(all(feature = "devtools", any(target_os = "ios", target_os = "android")))]
fn devtools_pick_screenshot_path() -> Option<std::path::PathBuf> {
  None
}

impl Default for Tree {
  fn default() -> Self {
    Self::new()
  }
}

impl Tree {
  pub fn new() -> Self {
    let tree = Self {
      profiling: crate::app::profiler::producer::WindowProfiler::new(),
      id_gen: IdGenerator::new(),
      layout_engine: LayoutEngine::new(),
      render_engine: None,
      render_engine_factory: None,
      render_engine_replaced: None,
      draws_tooling: false,
      render_thread: false,
      root: None,
      root_component: None,
      root_ctx: None,
      last_layout: None,
      dropped_nodes: Vec::new(),
      pending_scroll_into_view: Vec::new(),
      layout_constraints_override: None,
      viewport_physical: Size::new(800.0, 600.0),
      scale_factor: 1.0,
      window: crate::app::window::Window::new(),
      pointer: None,
      publishes_window_controls: false,
      hover_path: Vec::new(),
      pending_row_focus: None,
      within_states: Vec::new(),
      disabled_hover: None,
      active_path: Vec::new(),
      dragging_scroll: None,
      stale_layout_said: false,
      autoscroll: None,
      wheel_scrolls: Vec::new(),
      wheel_motion: true,
      dragging_slider: None,
      dragging_text_selection: None,
      selectable_text_anchor: None,
      token_hover: None,
      active_drag: None,
      file_drag: None,
      #[cfg(feature = "image")]
      pending_images: Vec::new(),
      #[cfg(feature = "image")]
      loading_image_waker: None,
      #[cfg(feature = "media")]
      media_loop: None,
      thread_loop: None,
      #[cfg(feature = "raster")]
      frame_waker: None,
      #[cfg(feature = "image")]
      loading_images_built_seen: 0,
      clipboard_reader: None,
      clipboard_writer: None,
      focus_memory: FocusMemory::default(),
      focus_group_place: None,
      focused_node: None,
      focused_event_node: None,
      focused_path: None,
      focused_event_path: None,
      input_modality: focus_visible::InputModality::default(),
      focus_shown: false,
      text_input_caret_blink_started_at: Instant::now(),
      text_input_caret_visible: true,
      cursor: CursorIcon::Default,
      click_tracker: ClickTracker::default(),
      text_click_tracker: TextClickTracker::default(),
      double_click_distance: None,
      double_click_interval: None,
      click_press: None,
      press_repeat: None,
      swallowed_press: None,
      pressed_focus_key: None,
      suppressed_click: None,
      needs_redraw: true,
      tree_rebuilt_since_layout: false,
      pending_pass_reasons: PassReasons::default(),
      scheduled_redraw_at: None,
      scheduled_redraw_due: false,
      scrollbar_change_at: None,
      recent_vertical_wheel: None,
      perf_overlay_enabled: false,
      perf_overlay_stats: PerfMeterStats::default(),
      perf_overlay_last_sample: Instant::now(),
      perf_overlay_last_seen_frame: 0,
      perf_overlay_frames_since_sample: 0,
      secondary_windows: Vec::new(),
      #[cfg(feature = "screenshot")]
      pending_screenshot: None,
      history_swipes: history_swipe::HistorySwipes::default(),
      touch_scroll_targets: Vec::new(),
      touch_scroll_latched: false,
      touch_scroll: touch::TouchScroll::default(),
      touch_momentum: TouchMomentum::default(),
      touch_pointer: touch_pointer::TouchPointerState::default(),
      trackpad: trackpad::TrackpadGestures::default(),
      finger: finger::TouchPointer::default(),
      touch_text: touch_text::TouchText::default(),
      touch_marks: Vec::new(),
      #[cfg(feature = "screenshot")]
      capture_redactions: Vec::new(),
      #[cfg(feature = "screenshot")]
      sensitive_quads: Vec::new(),
      #[cfg(feature = "screenshot")]
      system_pictures: None,
      #[cfg(feature = "devtools")]
      devtools: None,
      #[cfg(feature = "devtools")]
      devtools_state: DevToolsState::default(),
      #[cfg(feature = "devtools")]
      debug_overlay_node_path: None,
      frame_count: 0,
      #[cfg(feature = "perf_profile")]
      last_profile: FrameProfile::default(),
      #[cfg(feature = "perf_profile")]
      last_memory_profile: RuntimeMemoryProfile::default(),
      #[cfg(feature = "perf_profile")]
      last_memory_profile_sample: None,
      transition_engine: TransitionEngine::new(),
      animation_engine: AnimationEngine::new(),
      animation_clock: None,
      frames_hidden: false,
      frames_missed: false,
      frames_ran_at: None,
      press_clock: None,
      last_theme_version: u64::MAX,
      quad_scratch: Vec::new(),
      render_rects: Vec::new(),
      render_glyphs: Vec::new(),
      #[cfg(feature = "raster")]
      render_images: Vec::new(),
      render_layers: Vec::new(),
      render_backdrops: Vec::new(),
      render_glasses: Vec::new(),
      glass_light: crate::layout::glass::DEFAULT_GLASS_LIGHT,
      glass_tones: std::collections::HashMap::new(),
      glass_tone_change_at: None,
      select_option_tips: Vec::new(),
      select_searches: Vec::new(),
      select_searches_opened: Vec::new(),
      select_search: None,
      has_glass: false,
      opacity_groups: Vec::new(),
      cached_render_list: None,
      #[cfg(feature = "canvas")]
      canvas_registry: Vec::new(),
      #[cfg(feature = "canvas")]
      software_canvases: false,
      overlay_dismiss_entries: Vec::new(),
      overlay_layer_anchors: Vec::new(),
      overlay_layer_parents: Vec::new(),
      overlay_focus_movers: Vec::new(),
      overlay_focus_entry: None,
      overlay_focus_back: None,
      overlay_focus_returns: Vec::new(),
      overlay_tab_traps: Vec::new(),
      overlay_layer_origins: Vec::new(),
      modal_focus: Vec::new(),
      focus_start: None,
      built_focus_modals: Vec::new(),
      modal_open_order: Vec::new(),
      modals_met: Vec::new(),
      modals_built: Vec::new(),
      hover_held_by_keys: false,
      typeahead: None,
      alt_alone: false,
      keys_captured: false,
      menu_row_return: None,
      leaving_layers: Vec::new(),
      layers_left: Vec::new(),
      leaving_children: Vec::new(),
      dropdown_anchors: Vec::new(),
      ime_keys: ime::ImeKeys::default(),
      next_secondary_window_id: 1,
      #[cfg(feature = "mcp")]
      mcp: None,
      #[cfg(feature = "mcp")]
      mcp_wait_entries: Vec::new(),
      #[cfg(feature = "mcp")]
      mcp_deferred: Vec::new(),
      #[cfg(feature = "mcp")]
      mcp_input_present: false,
    };
    tree
      .window
      .set_resolved_size(tree.viewport_physical.width, tree.viewport_physical.height);
    tree.window.set_scale_factor(tree.scale_factor);
    tree
  }

  pub fn scale_factor(&self) -> f32 {
    self.scale_factor
  }

  pub fn set_scale_factor(&mut self, scale: f32) {
    if self.scale_factor == scale {
      self.window.set_scale_factor(scale);
      return;
    }

    self.scale_factor = scale;
    self.window.set_scale_factor(scale);
    self.invalidate_viewport_layout();
    // Selection carets and rich-text link and underline geometry are laid
    // out at the paint's scale, inside caches below the root.
    self.layout_engine.set_paint_scale(scale);
    if let Some(root) = self.root.as_ref() {
      invalidate_layout_cache_recursive(root);
    }
  }

  fn invalidate_viewport_layout(&mut self) {
    self.last_layout = None;
    self.cached_render_list = None;
    if let Some(root) = self.root.as_ref() {
      root.layout_cache.invalidate();
    }
    self.needs_redraw = true;
    self.pending_pass_reasons.layout_dirty = true;
  }

  /// Whether the frame is cleared to nothing: the window is transparent, and its engine presents with alpha, or
  /// has not made its surface yet (an engine that cannot is told by its first frame, and the window is drawn
  /// again on its page). Without an engine, a headless tree, as the window is.
  pub(crate) fn clears_transparent(&self) -> bool {
    self.window.transparent()
      && self
        .render_engine
        .as_ref()
        .is_none_or(|engine| engine.presents_alpha() != Some(false))
  }

  /// The reactive window handle for this tree's window. The shell pushes
  /// position updates here; size and scale are kept in sync by `resize` and
  /// `set_scale_factor`.
  pub fn window(&self) -> &crate::app::window::Window {
    &self.window
  }

  pub fn set_window_position(&mut self, x: i32, y: i32) {
    self.window.set_position(x, y);
  }

  #[cfg(feature = "perf_profile")]
  pub(crate) fn memory_profile_with_glyph(&self, glyph_engine_bytes: usize) -> RuntimeMemoryProfile {
    let runtime_struct_bytes = std::mem::size_of::<Self>();
    let root_tree_bytes = self.root.as_ref().map(Node::estimated_memory_bytes).unwrap_or(0);
    let root_context_bytes = self.root_ctx.as_ref().map(Ctx::estimated_memory_bytes).unwrap_or(0);
    let root_component_bytes = self
      .root_component
      .as_ref()
      .map(|_| std::mem::size_of::<Box<dyn AnyRootComponent>>())
      .unwrap_or(0);
    let last_layout_bytes = self
      .last_layout
      .as_deref()
      .map(LayoutResult::estimated_memory_bytes)
      .unwrap_or(0);
    let render_engine_bytes = self
      .render_engine
      .as_ref()
      .map(|_| std::mem::size_of::<Box<dyn RenderEngine>>())
      .unwrap_or(0);
    let hover_path_bytes = self.hover_path.capacity() * std::mem::size_of::<NodeId>();
    let active_path_bytes = self.active_path.capacity() * std::mem::size_of::<NodeId>();
    let dragging_scroll_bytes = self
      .dragging_scroll
      .as_ref()
      .map(|_| std::mem::size_of::<ScrollDrag>())
      .unwrap_or(0);
    let total_bytes = runtime_struct_bytes
      + root_tree_bytes
      + root_context_bytes
      + root_component_bytes
      + last_layout_bytes
      + glyph_engine_bytes
      + render_engine_bytes
      + hover_path_bytes
      + active_path_bytes
      + dragging_scroll_bytes;

    RuntimeMemoryProfile {
      total_bytes,
      runtime_struct_bytes,
      root_tree_bytes,
      root_context_bytes,
      root_component_bytes,
      last_layout_bytes,
      glyph_engine_bytes,
      render_engine_bytes,
      hover_path_bytes,
      active_path_bytes,
      dragging_scroll_bytes,
    }
  }

  #[cfg(feature = "perf_profile")]
  fn cached_memory_profile(&mut self, app: &App) -> RuntimeMemoryProfile {
    let now = Instant::now();
    let should_sample = match self.last_memory_profile_sample {
      Some(last_sample) => now.duration_since(last_sample) >= PERF_SAMPLE_INTERVAL,
      None => true,
    };

    if should_sample {
      self.last_memory_profile =
        self.memory_profile_with_glyph(app.shared.glyph_engine.lock().estimated_memory_bytes());
      self.last_memory_profile_sample = Some(now);
    }

    self.last_memory_profile
  }

  #[cfg(feature = "perf_profile")]
  pub fn last_profile(&self) -> &FrameProfile {
    &self.last_profile
  }

  /// Shared bounded profiling API; session operations never mutate the UI.
  pub fn profiling_handle(&self) -> crate::app::profiler::ProfilingHandle {
    self.profiling.handle()
  }

  #[cfg(feature = "perf_profile")]
  pub fn profile(&self) -> &FrameProfile {
    &self.last_profile
  }

  pub fn draw_perf_overlay(&mut self) {
    if self.perf_overlay_enabled {
      return;
    }
    self.perf_overlay_enabled = true;
    self.perf_overlay_last_sample = Instant::now();
    self.perf_overlay_last_seen_frame = self.frame_count;
    self.perf_overlay_frames_since_sample = 0;
    self.needs_redraw = true;
    self.pending_pass_reasons.perf_overlay = true;
  }

  pub fn request_redraw(&mut self) {
    self.needs_redraw = true;
    self.pending_pass_reasons.redraw_requested = true;
  }

  #[cfg(feature = "screenshot")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn request_screenshot(
    &mut self,
    output_path: impl Into<PathBuf>,
    region: Option<crate::app::window::ScreenshotRegion>,
  ) {
    self.request_screenshot_capture(PendingScreenshot {
      target: crate::app::render_engine::RenderCaptureTarget::Path(output_path.into()),
      region,
      redact_sensitive: false,
    });
  }

  /// Queue a capture of the next rendered frame for an inspector, delivered
  /// to `target`, with sensitive text painted over
  /// (`app::capture_redaction`).
  #[cfg(feature = "mcp")]
  pub(crate) fn request_inspection_capture(
    &mut self,
    target: crate::app::render_engine::RenderCaptureTarget,
    region: Option<crate::app::window::ScreenshotRegion>,
  ) {
    self.request_screenshot_capture(PendingScreenshot {
      target,
      region,
      redact_sensitive: true,
    });
  }

  /// Queue a capture of the next rendered frame. Only one capture can be
  /// pending per tree; a superseded byte-target capture completes with an
  /// error rather than silently vanishing.
  #[cfg(feature = "screenshot")]
  fn request_screenshot_capture(&mut self, request: PendingScreenshot) {
    if let Some(previous) = self.pending_screenshot.replace(request) {
      previous
        .target
        .fail("superseded by a newer capture request before a frame was rendered");
    }
    self.request_redraw();
  }

  /// Asks for a frame that paints the scrollbars again once one shown only on hover is due to change (the end of
  /// its delay, the next step of its fade): the bar's opacity comes from the time of the frame, which no cached
  /// render list has.
  fn tick_scrollbar_change(&mut self) {
    if self.scrollbar_change_at.is_some_and(|at| self.now() >= at) {
      self.scrollbar_change_at = None;
      self.cached_render_list = None;
      self.needs_redraw = true;
    }
  }

  /// Says where the light on the rims of glass comes from: a vector across the window toward the light, y down,
  /// as long as the light is off to that side, up to 1 (see
  /// [`DEFAULT_GLASS_LIGHT`](crate::layout::glass::DEFAULT_GLASS_LIGHT), which is straight above: the rim is
  /// lit the same all the way round). A phone's shell sets it from the way the device is held.
  pub fn set_glass_light(&mut self, light: [f32; 2]) {
    let length = light[0].hypot(light[1]);
    let light = if length > 1.0 {
      [light[0] / length, light[1] / length]
    } else {
      light
    };
    if self.glass_light != light {
      self.glass_light = light;
      if self.has_glass() {
        self.cached_render_list = None;
        self.needs_redraw = true;
      }
    }
  }

  /// Whether the frame painted last had a glass in it.
  pub fn has_glass(&self) -> bool {
    self.has_glass
  }

  /// Asks for a frame that paints the glasses again while one is on its way from its light look to its dark
  /// one or back: how far it is comes from the time of the frame, which no cached render list has.
  fn tick_glass_tones(&mut self) {
    if self.glass_tone_change_at.is_some_and(|at| self.now() >= at) {
      self.glass_tone_change_at = None;
      self.cached_render_list = None;
      self.needs_redraw = true;
    }
  }

  /// Has the list of each select whose option's tooltip is due built again, with the tooltip.
  fn tick_select_option_tips(&mut self) {
    if self.select_option_tips.is_empty() {
      return;
    }
    let now = self.now();
    self.select_option_tips.retain(|(select, at)| {
      if now < *at {
        return true;
      }
      if let Some(select) = select.upgrade() {
        select.show_option_tip();
      }
      false
    });
  }

  /// Remembers when the bars the frame painted next change, and wakes the shell then.
  fn schedule_scrollbar_change(&mut self, at: Option<Instant>) {
    self.scrollbar_change_at = at;
    if let Some(at) = at {
      self.request_redraw_at(at);
    }
  }

  pub(crate) fn request_redraw_at(&mut self, at: Instant) {
    self.scheduled_redraw_at = Some(self.scheduled_redraw_at.map_or(at, |current| current.min(at)));
  }

  /// Forgets the redraws scheduled with [`Tree::request_redraw_at`]; the next pass schedules what it still needs.
  /// The shell calls it while the window is hidden: its next frame comes after a gap, not late.
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn drop_scheduled_redraws(&mut self) {
    self.scheduled_redraw_at = None;
    #[cfg(feature = "perf_profile")]
    self.profiling.break_run();
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn next_scheduled_redraw(&self) -> Option<Instant> {
    #[cfg(feature = "query")]
    {
      self
        .scheduled_redraw_at
        .into_iter()
        .chain(self.root_ctx.as_ref().and_then(Ctx::next_query_deadline))
        .min()
    }
    #[cfg(not(feature = "query"))]
    {
      self.scheduled_redraw_at
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn tick_scheduled_redraw(&mut self, now: Instant) {
    if self.scheduled_redraw_at.is_some_and(|at| now >= at) {
      self.scheduled_redraw_at = None;
      self.scheduled_redraw_due = true;
      self.needs_redraw = true;
      self.pending_pass_reasons.scheduled_redraw = true;
    }
  }

  pub fn tick_timers(&mut self) {
    self.tick_timers_at(Instant::now());
  }

  pub fn tick_timers_at(&mut self, now: Instant) {
    #[cfg(feature = "image")]
    self.notice_decoded_images();
    let before = self.timer_marks();
    if self.tick_press_repeat(now) {
      self.needs_redraw = true;
      self.apply_reactive_updates_after_event();
    }
    let told = self.tell_media();
    self.note_thread_loop();
    let thread_fired = crate::app::ctx::thread_work::tick_timers(now);
    let fired = self.root_ctx.as_mut().is_some_and(|ctx| ctx.tick_timers(now)) || told || thread_fired;
    // A pass presents a frame, and on a FIFO swapchain that present can wait for its vblank, holding back the
    // input and timers that come meanwhile: a timer asks for one only when its callback left something to draw.
    if fired && self.timer_marks().changed_since(before) {
      self.needs_redraw = true;
      self.pending_pass_reasons.timer_run = true;
      self.apply_reactive_updates_after_event();
    }
  }

  /// What a timer callback can change on screen. A callback gets no [`Ctx`] or [`Tree`], so it reaches the UI
  /// only through handles it captured, and each kind leaves a mark here: signals, stores, the theme and i18n
  /// dirty the components that read them; element refs, scroll states, text input states and node-bound styles
  /// mark their node's layout watch, which notifies the root's; canvases count their paints; focus and
  /// scroll-into-view requests wait in the ctx. Futures it starts or wakes are ticked by [`Tree::tick_futures`],
  /// and window commands are applied by the shell.
  fn timer_marks(&self) -> TimerMarks {
    let ctx = self.root_ctx.as_ref();
    TimerMarks {
      component_dirty: ctx.is_some_and(Ctx::any_dirty),
      element_request: ctx.is_some_and(Ctx::has_element_request),
      theme_version: ctx.map(|ctx| ctx.theme().version()),
      tree_generation: self.root.as_ref().map(|root| root.layout_cache.watch().generation()),
      dirty_canvas: self.has_dirty_canvas(),
      scroll_into_view: !self.pending_scroll_into_view.is_empty(),
    }
  }

  /// Notes this tree's loop as one of its thread's, once.
  fn note_thread_loop(&mut self) {
    if self.thread_loop.is_none() {
      self.thread_loop = Some(crate::app::ctx::thread_work::ThreadLoop::note(self.window.loop_waker()));
    }
  }

  /// Whether this tree runs its thread's own frame callbacks (`ctx::thread_work`).
  fn runs_thread_frames(&self) -> bool {
    crate::app::ctx::thread_work::leads(self.thread_loop.as_ref())
  }

  pub fn tick_futures(&mut self) {
    let dirty_before = self.root_ctx.as_ref().is_some_and(Ctx::any_dirty);
    let active_before = self.root_ctx.as_ref().is_some_and(Ctx::has_active_futures);
    let completed = self.root_ctx.as_mut().is_some_and(Ctx::tick_futures);
    let dirty_after_poll = self.root_ctx.as_ref().is_some_and(Ctx::any_dirty);
    if completed || (!dirty_before && dirty_after_poll) {
      tracing::debug!(
        target: "lurq::reactivity",
        "[lurq:reactivity] future_poll completed={} active_before={} dirty_before={} dirty_after_poll={}",
        completed,
        active_before,
        dirty_before,
        dirty_after_poll
      );
    }
    if completed {
      self.needs_redraw = true;
      self.pending_pass_reasons.future_completed = true;
      self.apply_reactive_updates_after_event();
      tracing::debug!(
        target: "lurq::reactivity",
        "[lurq:reactivity] future_completed applied dirty_after_apply={} needs_redraw={}",
        self.root_ctx.as_ref().is_some_and(Ctx::any_dirty),
        self.needs_redraw
      );
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn perf_overlay_enabled(&self) -> bool {
    self.perf_overlay_enabled
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn tick_perf_overlay(&mut self) {
    if self.perf_overlay_enabled && Instant::now().duration_since(self.perf_overlay_last_sample) >= PERF_SAMPLE_INTERVAL
    {
      self.needs_redraw = true;
      self.pending_pass_reasons.perf_overlay = true;
    }
  }

  /// Whether something advances with time rather than input, so passes are required. A held drag is not such a
  /// source: its state changes only on input events, which request their own redraw, so a pointer held still
  /// lets the loop wait. The shell waits for these sources' deadlines and wakes ([`Tree::needs_polling`],
  /// [`Tree::next_scheduled_redraw`], [`Tree::next_timer_at`]) instead of polling while one is active.
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn has_active_tick_sources(&self) -> bool {
    self.perf_overlay_enabled
      || self.autoscroll_moving()
      || self.has_active_timeline()
      || self.has_continuous_redraw_image()
      || self.has_moving_canvas()
      || self.click_tracker.has_pending()
      || self.has_focused_blinking_text_input(CaretMode::Blinking)
      || self.press_repeat.is_some()
      || self
        .root_ctx
        .as_ref()
        .is_some_and(|ctx| ctx.has_active_timers() || ctx.has_active_futures())
      || crate::app::ctx::thread_work::has_active_timers()
  }

  /// Whether the shell must poll its event loop: there is work for its next turn that nothing wakes the loop for.
  /// Timers, futures, streams and scheduled redraws do not count: they wake the loop or give it a deadline
  /// ([`Tree::next_scheduled_redraw`], [`Tree::next_timer_at`]).
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn needs_polling(&self) -> bool {
    #[cfg(feature = "query")]
    if self.root_ctx.as_ref().is_some_and(Ctx::has_ready_queries) {
      return true;
    }
    self.click_tracker.has_pending()
  }

  /// When the earliest running timer fires: the shell wakes then without an event, as it does for
  /// [`Tree::next_scheduled_redraw`].
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn next_timer_at(&self) -> Option<Instant> {
    let timers = self.root_ctx.as_ref().and_then(Ctx::next_timer_fire);
    #[cfg(feature = "mcp")]
    let deferred_call = self
      .mcp_deferred
      .iter()
      .map(crate::mcp::McpDeferredCall::deadline)
      .min();
    #[cfg(not(feature = "mcp"))]
    let deferred_call = None;
    timers
      .into_iter()
      .chain(crate::app::ctx::thread_work::next_timer_fire())
      .chain(self.next_press_repeat())
      .chain(deferred_call)
      .min()
  }

  /// Whether any animation or transition is currently running, a mouse
  /// wheel's scroll on its way among them ([`Tree::wheel`]), or a callback of
  /// the app's frames ([`Ctx::on_frame`], [`Tree::has_frame_callbacks`]). While true the
  /// shell asks for a frame at each [`Tree::next_timeline_change`] and the
  /// runtime recomputes layout on each of them, so this staying `true` on an
  /// idle screen is a bug (stale runs for unmounted nodes are pruned at the end
  /// of each full pass).
  pub fn has_active_timeline(&self) -> bool {
    // A layer or a child on its way out is dropped by a pass, so passes go on until it is.
    self.transition_engine.has_active
      // The app's own frames are a timeline that changes at every frame.
      || self.has_frame_callbacks()
      || self.animation_engine.has_active
      || !self.leaving_layers.is_empty()
      || !self.leaving_children.is_empty()
      // A wheel's scroll on its way is an animation of the offset.
      || self.wheel_scrolling()
      // The look of a token under the pointer on its way.
      || crate::node::node_kind::text_input::token_fade::active()
  }

  /// When the running animations and transitions next draw something else, as of the last pass: the end of a
  /// delay, the next step of a span eased by [`Easing::Steps`](crate::animation::Easing::Steps), the next
  /// iteration or the end. A span that changes continuously returns the time of the last pass: its next frame is
  /// due at once, at the display's pace. `None` when nothing runs or nothing will change.
  ///
  /// Animations do not set [`Tree::needs_redraw`]: a shell that drives the tree itself paces its next frame from
  /// this time as the winit shell does, at `max(changes_at, presented + T/2, started + 3T/4)` for a display that
  /// refreshes every `T`, where `started` and `presented` are when the last frame's pass started and when its
  /// present returned. With a FIFO swapchain the acquire then puts each frame on its own vblank; a pace of a whole
  /// refresh from the present drifts past vblanks.
  pub fn next_timeline_change(&self) -> Option<Instant> {
    if !self.has_active_timeline() {
      return None;
    }
    let transition = self.transition_engine.next_change();
    let animation = self.animation_engine.next_change();
    let layer_dropped = self
      .leaving_layers
      .iter()
      .chain(&self.leaving_children)
      .map(|layer| layer.until)
      .min();
    // A frame callback wants the next frame at once, as a span that changes continuously does.
    let frame_callback = self
      .has_frame_callbacks()
      .then(|| self.frames_ran_at.unwrap_or_else(|| self.now()))
      // A token's look on its way changes continuously: its next frame is due at once.
      .or_else(|| crate::node::node_kind::text_input::token_fade::active().then(|| self.now()));
    transition
      .into_iter()
      .chain(animation)
      .chain(layer_dropped)
      .chain(self.next_wheel_scroll_step())
      .chain(frame_callback)
      .min()
  }

  /// Whether a callback of the app's frames runs for the next frame: a component's ([`Ctx::on_frame`]), the
  /// window's ([`WindowHandle::on_frame`](crate::app::window::WindowHandle::on_frame)), or its thread's
  /// (a binding's, `lurq::dynamic::thread_frame`, run by the thread's first window). While one does, the window
  /// draws a frame each refresh of its display ([`Tree::next_timeline_change`]), and each pass that draws one lays the
  /// window out and paints it. Paused callbacks of a hidden window count: they want frames once it shows.
  pub fn has_frame_callbacks(&self) -> bool {
    self.window.frames().any_active()
      || self.root_ctx.as_ref().is_some_and(Ctx::has_active_frame_callbacks)
      || (self.runs_thread_frames() && crate::app::ctx::thread_work::has_active_frames())
  }

  /// The shell says whether the window can be seen: while it is minimized or covered the app's frame callbacks are
  /// paused, and the first frame they run for when it shows again has a delta of zero. A minimized window
  /// ([`Window::set_minimized`](crate::app::window::Window::set_minimized)) pauses them by itself.
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn set_frames_hidden(&mut self, hidden: bool) {
    self.frames_hidden = hidden;
    self.frames_missed |= hidden;
  }

  /// Runs the app's frame callbacks for the frame this pass draws, at its time on the runtime's clock: the window's
  /// first, then the components', parents before children. At the start of the pass, so that what they set is
  /// rendered and laid out in this frame.
  /// Tells the handlers of the medias this thread listens to what changed since they were last told
  /// ([`Media::on_load`](crate::media::Media::on_load) and the rest): whether anything was told.
  fn tell_media(&mut self) -> bool {
    #[cfg(feature = "media")]
    {
      if self.media_loop.is_none() {
        self.media_loop = Some(crate::media::note_loop(self.window.loop_waker()));
      }
      crate::media::tell_news()
    }
    #[cfg(not(feature = "media"))]
    false
  }

  fn run_frame_callbacks(&mut self) {
    self.note_thread_loop();
    if !self.has_frame_callbacks() {
      return;
    }
    if self.frames_hidden || self.window.info().is_minimized {
      self.frames_missed = true;
      return;
    }
    // What is dirty is rendered first: a component this frame no longer has runs no callback for it.
    if self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      self.apply_reactive_updates_after_event();
      if !self.has_frame_callbacks() {
        return;
      }
    }
    let window_frames = self.window.frames().clone();
    let thread_frames = self.runs_thread_frames();
    if std::mem::take(&mut self.frames_missed) {
      window_frames.forget_last();
      if thread_frames {
        crate::app::ctx::thread_work::forget_last_frames();
      }
      if let Some(ctx) = &self.root_ctx {
        ctx.forget_last_frames();
      }
    }
    let now = self.now();
    let mut ran = window_frames.run(now);
    if thread_frames {
      ran |= crate::app::ctx::thread_work::run_frames(now);
    }
    ran |= self.root_ctx.as_ref().is_some_and(|ctx| ctx.run_frame_callbacks(now));
    if !ran {
      return;
    }
    self.frames_ran_at = Some(now);
    // As after a timer: what the callbacks dirtied is rendered before the pass lays the window out.
    if self
      .root_ctx
      .as_ref()
      .is_some_and(|ctx| ctx.any_dirty() || ctx.has_element_request())
    {
      self.apply_reactive_updates_after_event();
    }
  }

  /// Whether a canvas's drawing is on its way somewhere (`Canvas::paint_moving`): the shell asks for a frame at
  /// once, at the display's pace, until it is there. A moving canvas is drawn again on its own at the start of each
  /// pass and asks for no layout.
  pub fn has_moving_canvas(&self) -> bool {
    #[cfg(feature = "canvas")]
    {
      self.canvas_registry.iter().any(crate::canvas::CanvasHandle::moving)
    }
    #[cfg(not(feature = "canvas"))]
    {
      false
    }
  }

  /// Draws each moving canvas where it is by now, on the runtime's clock.
  #[cfg(feature = "canvas")]
  fn advance_canvas_motion(&mut self) {
    let now = self.now();
    for canvas in &self.canvas_registry {
      canvas.advance_motion(now);
    }
  }

  pub(crate) fn has_continuous_redraw_image(&self) -> bool {
    #[cfg(feature = "raster")]
    {
      self
        .cached_render_list
        .as_ref()
        .is_some_and(|cached| redraws(&cached.image_sources, &cached.list.images))
    }

    #[cfg(not(feature = "raster"))]
    {
      false
    }
  }

  /// [`Self::has_continuous_redraw_image`] for the pictures that are not a video's: the shell presents a video's
  /// frames directly, and paces only the others.
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn has_continuous_redraw_still(&self) -> bool {
    #[cfg(feature = "raster")]
    {
      self.cached_render_list.as_ref().is_some_and(|cached| {
        cached
          .image_sources
          .iter()
          .zip(&cached.video_sources)
          .zip(&cached.list.images)
          .any(|((source, video), drawn)| {
            video.is_none()
              && source
                .as_ref()
                .is_some_and(|source| source.redraws_after(drawn.version))
          })
      })
    }

    #[cfg(not(feature = "raster"))]
    {
      false
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn has_continuous_redraw_video(&self) -> bool {
    #[cfg(feature = "raster")]
    {
      self
        .cached_render_list
        .as_ref()
        .is_some_and(|cached| redraws(&cached.video_sources, &cached.list.images))
    }

    #[cfg(not(feature = "raster"))]
    {
      false
    }
  }

  pub fn frame_count(&self) -> u64 {
    self.frame_count
  }

  fn viewport_logical(&self) -> Size {
    let s = self.scale_factor();
    Size::new(self.viewport_physical.width / s, self.viewport_physical.height / s)
  }

  pub fn set_render_engine_factory<F>(&mut self, factory: F)
  where
    F: Fn() -> Box<dyn RenderEngine> + 'static,
  {
    let factory: RenderEngineFactory = Arc::new(factory);
    self.render_engine = Some(self.engine_of(&factory));
    self.render_engine_factory = Some(factory);
    self.apply_render_engine_factory_to_secondaries();
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn secondary_window_count(&self) -> usize {
    self.secondary_windows.len()
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn secondary_window(&self, index: usize) -> Option<&SecondaryWindow> {
    self.secondary_windows.get(index).filter(|window| window.open)
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn secondary_window_mut(&mut self, index: usize) -> Option<&mut SecondaryWindow> {
    self.secondary_windows.get_mut(index).filter(|window| window.open)
  }

  /// The secondary window with stable id `id`, open or closed, and whether it is open.
  #[cfg(feature = "mcp")]
  pub(crate) fn secondary_tree_by_id_mut(&mut self, id: u64) -> Option<(&mut Tree, bool)> {
    self
      .secondary_windows
      .iter_mut()
      .find(|window| window.id == id)
      .map(|window| (&mut window.tree, window.open))
  }

  #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
  fn push_secondary_window(&mut self, mut window: SecondaryWindow) -> usize {
    let index = self.secondary_windows.len();
    window.id = self.next_secondary_window_id;
    self.next_secondary_window_id += 1;
    window
      .tree
      .adopt_profiling(&self.profiling, self.profiling.child_id(window.id), false, window.open);
    self.apply_render_engine_factory_to_secondary(&mut window);
    self.secondary_windows.push(window);
    index
  }

  fn adopt_profiling(
    &mut self,
    parent: &crate::app::profiler::producer::WindowProfiler,
    id: String,
    devtools: bool,
    open: bool,
  ) {
    self.profiling.attach(parent, id, devtools);
    self.profiling.set_open(open);
    for (index, child) in self.secondary_windows.iter_mut().enumerate() {
      #[cfg(feature = "devtools")]
      let devtools = self
        .devtools
        .as_ref()
        .is_some_and(|tools| tools.secondary_index == index);
      #[cfg(not(feature = "devtools"))]
      let devtools = {
        let _ = index;
        false
      };
      child
        .tree
        .adopt_profiling(&self.profiling, self.profiling.child_id(child.id), devtools, child.open);
    }
  }

  /// An engine from `factory` for this tree's window. One of lurq's own tooling runs none of the app's
  /// extensions.
  fn engine_of(&self, factory: &RenderEngineFactory) -> Box<dyn RenderEngine> {
    let mut engine = factory();
    if self.draws_tooling {
      engine.draws_tooling();
    }
    self.on_render_thread(engine)
  }

  /// Lets the engine go of the window's surface, before the window is closed: an engine on the render thread waits
  /// until it has. The next frame makes it again.
  pub(crate) fn release_window_surface(&mut self) {
    if let Some(engine) = &mut self.render_engine {
      engine.release_window_surface();
    }
  }

  /// `engine` on lurq's render thread when this tree draws there and the engine can be moved to it; else itself.
  #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
  fn on_render_thread(&self, mut engine: Box<dyn RenderEngine>) -> Box<dyn RenderEngine> {
    #[cfg(not(target_arch = "wasm32"))]
    if self.render_thread
      && let Some(taken) = engine.take_send()
    {
      return Box::new(crate::app::render_thread::ThreadedEngine::new(
        taken,
        self.window.loop_waker(),
      ));
    }
    engine
  }

  /// Whether the window's engine would draw a frame at once: one on the render thread is not ready while it draws
  /// the frame before or waits for the display to take the next. The shell starts no pass and asks for no redraw
  /// until it is; the engine wakes the loop then, and the inputs that came meanwhile go into that frame.
  pub(crate) fn ready_for_frame(&self) -> bool {
    self
      .render_engine
      .as_ref()
      .is_none_or(|engine| engine.ready_for_frame())
  }

  /// Waits until the frames handed to this window's engine are drawn, for at most `timeout`.
  #[cfg(test)]
  pub(crate) fn finish_render_frames(&mut self, timeout: Duration) -> bool {
    self
      .render_engine
      .as_mut()
      .is_none_or(|engine| engine.finish_frames(timeout))
  }

  /// Whether this window, and the windows it opens, draw on a thread of lurq's own: the tree lays a frame out and
  /// hands it over, and the render thread encodes, submits and presents it while this thread goes on to the next
  /// input. The engines of every window are on one render thread, where they share their device. An engine that
  /// cannot be moved there ([`RenderEngine::take_send`]) draws on this thread as before.
  ///
  /// Off for a tree; the winit shell turns it on for its windows on Windows and macOS (`LURQ_RENDER_THREAD=0` keeps
  /// them on the UI thread). Told before the tree's engine is made, or the engine made with the tree's factory is made
  /// again for it.
  pub fn set_render_thread(&mut self, on: bool) {
    if self.render_thread == on {
      return;
    }
    self.render_thread = on;
    for window in &mut self.secondary_windows {
      window.tree.set_render_thread(on);
    }
    if self.render_engine.is_some()
      && let Some(factory) = self.render_engine_factory.clone()
    {
      self.render_engine = None;
      let mut engine = self.engine_of(&factory);
      engine.resize(
        self.viewport_physical.width as u32,
        self.viewport_physical.height as u32,
      );
      self.render_engine = Some(engine);
      self.request_redraw();
    }
  }

  #[cfg_attr(not(feature = "devtools"), allow(dead_code))]
  fn apply_render_engine_factory_to_secondary(&self, window: &mut SecondaryWindow) {
    // An engine the window's `build` gave it was made before the window heard where it draws: it is made again there.
    window.tree.set_render_thread(self.render_thread);
    if window.open
      && window.tree.render_engine.is_none()
      && let Some(factory) = &self.render_engine_factory
    {
      window.tree.render_engine = Some(window.tree.engine_of(factory));
      window.tree.render_engine_factory = Some(factory.clone());
    }
  }

  fn apply_render_engine_factory_to_secondaries(&mut self) {
    let Some(factory) = self.render_engine_factory.clone() else {
      return;
    };
    for window in &mut self.secondary_windows {
      window.tree.render_thread = self.render_thread;
      if window.open {
        window.tree.render_engine = Some(window.tree.engine_of(&factory));
        window.tree.render_engine_factory = Some(factory.clone());
      }
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn ensure_secondary_window_render_engine(&mut self, index: usize) {
    let Some(factory) = self.render_engine_factory.clone() else {
      return;
    };
    let Some(window) = self.secondary_windows.get_mut(index) else {
      return;
    };
    if window.open && window.tree.render_engine.is_none() {
      let mut engine = window.tree.engine_of(&factory);
      // A window opened again is as large as it was, and its tree tells the engine of a change alone.
      let size = window.tree.viewport_physical;
      engine.resize(size.width as u32, size.height as u32);
      window.tree.render_engine = Some(engine);
      window.tree.render_engine_factory = Some(factory.clone());
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn set_secondary_window_metadata(&mut self, index: usize, metadata: SecondaryWindowMetadata) {
    let Some(window) = self.secondary_windows.get_mut(index) else {
      return;
    };
    window.set_metadata(metadata.clone());

    #[cfg(feature = "devtools")]
    if let Some(devtools) = &mut self.devtools
      && devtools.secondary_index == index
    {
      devtools.metadata = metadata;
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn close_secondary_window(&mut self, index: usize) -> bool {
    let Some(window) = self.secondary_windows.get_mut(index) else {
      return false;
    };
    if !window.close() {
      return false;
    }
    window.tree.profiling.set_open(false);
    // The engine goes with its window, while the window is still there: it holds its surface, and the extensions
    // of the app's are told of it (`WgpuFrameExtension::shutdown`). DevTools opened again is given another.
    window.tree.render_engine = None;
    // What else the window had goes at the loop's next turn (`let_go_of_closed_windows`).
    self.window.wake();
    // The window's handles name nothing once it is closed (`WindowHandle::raw_window_handle`).
    window.tree.window().set_parent(None);

    #[cfg(feature = "devtools")]
    if self
      .devtools
      .as_ref()
      .is_some_and(|devtools| devtools.secondary_index == index)
    {
      if let Some(devtools) = &mut self.devtools {
        devtools.metadata = SecondaryWindowMetadata::default();
      }
      *self.devtools_state.debug_overlay_path.lock().unwrap() = None;
      *self.devtools_state.pick_mode.lock().unwrap() = false;
      return self.clear_debug_overlay();
    }

    false
  }

  /// Lets go of what the closed windows showed: their components are unmounted, and what they keep goes with them.
  /// None of them is opened again but DevTools, which keeps its tree. Not done as a window closes: the turn after
  /// gives its tree the release of what an MCP session held in it.
  ///
  /// A window's place in the list stays, with an empty tree in it: the shell and DevTools know a window by its index.
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn let_go_of_closed_windows(&mut self) {
    for index in 0..self.secondary_windows.len() {
      #[cfg(feature = "devtools")]
      if self
        .devtools
        .as_ref()
        .is_some_and(|devtools| devtools.secondary_index == index)
      {
        continue;
      }
      let window = &mut self.secondary_windows[index];
      if !window.open && !window.let_go {
        window.let_go = true;
        window.tree = Tree::new();
      }
    }
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn apply_secondary_window_requests(&mut self, app: &mut App) -> bool {
    #[allow(unused_mut)]
    let mut changed = false;
    #[cfg(feature = "devtools")]
    {
      changed |= self.apply_devtools_requests();
    }

    // User-requested windows (see `WindowOpener`): build each tree with the
    // caller's mount closure and register it open — the shell creates the OS
    // window on the next sync.
    app.shared.window_opener.opened_by(self.window());
    for request in app.shared.window_opener.take() {
      let mut tree = Tree::new();
      (request.build)(app, &mut tree);
      self.push_secondary_window(
        SecondaryWindow::new(request.title, request.width, request.height, tree)
          .with_decorations(request.decorations)
          .with_traits(request.traits)
          .with_position(request.position)
          .with_name(request.name),
      );
      changed = true;
    }
    changed
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn secondary_pick_mode(&self) -> bool {
    #[cfg(feature = "devtools")]
    {
      self.devtools_pick_mode()
    }
    #[cfg(not(feature = "devtools"))]
    false
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn pick_secondary_node_at(&mut self, _x: f32, _y: f32) -> Option<Vec<usize>> {
    #[cfg(feature = "devtools")]
    {
      self.pick_devtools_node_at(_x, _y)
    }
    #[cfg(not(feature = "devtools"))]
    None
  }

  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn cancel_secondary_pick(&mut self) {
    #[cfg(feature = "devtools")]
    self.cancel_devtools_pick();
  }

  #[cfg(feature = "devtools")]
  pub fn mount_devtools(&mut self, app: &mut App) {
    let mut devtools = Tree::new();
    devtools.draws_tooling = true;
    let selected_path = self.devtools_state.selected_path.lock().unwrap().clone();
    devtools.mount_root::<DevTools>(
      app,
      self.devtools_props(
        DevToolsSnapshot::from_tree_for_selection(self, &selected_path),
        self.devtools_state.snapshot_revision,
      ),
    );
    let index = self.push_secondary_window(SecondaryWindow::new_closed("lurq DevTools", 1440, 900, devtools));
    self.secondary_windows[index].tree.profiling.mark_devtools();
    self.devtools = Some(DevToolsWindow {
      secondary_index: index,
      metadata: SecondaryWindowMetadata::default(),
    });
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn open_devtools(&mut self) -> bool {
    let Some(index) = self.devtools.as_ref().map(|devtools| devtools.secondary_index) else {
      return false;
    };
    let Some(window) = self.secondary_windows.get_mut(index) else {
      return false;
    };
    if !window.open() {
      return false;
    }
    self.sync_devtools_now();
    true
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn close_devtools(&mut self) -> bool {
    let Some(index) = self.devtools.as_ref().map(|devtools| devtools.secondary_index) else {
      return false;
    };
    if !self.secondary_windows.get(index).is_some_and(|window| window.open) {
      return false;
    }
    self.close_secondary_window(index);
    true
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn toggle_devtools(&mut self) -> bool {
    let Some(index) = self.devtools.as_ref().map(|devtools| devtools.secondary_index) else {
      return false;
    };
    if self.secondary_windows.get(index).is_some_and(|window| window.open) {
      self.close_devtools()
    } else {
      self.open_devtools()
    }
  }

  #[cfg(not(feature = "devtools"))]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn open_devtools(&mut self) -> bool {
    false
  }

  #[cfg(not(feature = "devtools"))]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn close_devtools(&mut self) -> bool {
    false
  }

  #[cfg(not(feature = "devtools"))]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn toggle_devtools(&mut self) -> bool {
    false
  }

  #[cfg(feature = "devtools")]
  fn devtools_tree_mut(&mut self) -> Option<&mut Tree> {
    let index = self.devtools.as_ref()?.secondary_index;
    self.secondary_window_mut(index).map(SecondaryWindow::tree_mut)
  }

  #[cfg(feature = "devtools")]
  fn devtools_is_open(&self) -> bool {
    let Some(index) = self.devtools.as_ref().map(|devtools| devtools.secondary_index) else {
      return false;
    };
    self.secondary_window(index).is_some()
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn devtools_pick_mode(&self) -> bool {
    *self.devtools_state.pick_mode.lock().unwrap()
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn pick_devtools_node_at(&mut self, x: f32, y: f32) -> Option<Vec<usize>> {
    let picked_path = self.debug_overlay_node_at(x, y);
    *self.devtools_state.pick_mode.lock().unwrap() = false;
    self.devtools_state.picked_path = picked_path.clone();
    self.devtools_state.picked_revision = self.devtools_state.picked_revision.saturating_add(1);

    let overlay_enabled = *self.devtools_state.overlay_enabled.lock().unwrap();
    *self.devtools_state.debug_overlay_path.lock().unwrap() = if overlay_enabled { picked_path.clone() } else { None };
    self.apply_devtools_requests();
    self.sync_devtools_now();
    picked_path
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn cancel_devtools_pick(&mut self) {
    *self.devtools_state.pick_mode.lock().unwrap() = false;
    self.devtools_state.picked_path = None;
    self.devtools_state.picked_revision = self.devtools_state.picked_revision.saturating_add(1);
    self.sync_devtools_now();
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn apply_devtools_requests(&mut self) -> bool {
    let debug_overlay_path = self.devtools_state.debug_overlay_path.lock().unwrap().clone();
    let overlay_changed = match debug_overlay_path {
      Some(path) => self.draw_debug_overlay_over_node(path),
      None => self.clear_debug_overlay(),
    };

    let selected_path_dirty = {
      let mut dirty = self.devtools_state.selected_path_dirty.lock().unwrap();
      let was_dirty = *dirty;
      *dirty = false;
      was_dirty
    };
    if selected_path_dirty {
      self.sync_devtools_now();
    }

    let screenshot_requested = self.devtools_state.screenshot_request.lock().unwrap().is_some();
    if screenshot_requested {
      self.needs_redraw = true;
    }

    overlay_changed || screenshot_requested
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn sync_devtools_now(&mut self) {
    self.sync_devtools_inner(true);
  }

  #[cfg(feature = "devtools")]
  fn sync_devtools(&mut self) {
    self.sync_devtools_inner(false);
  }

  #[cfg(feature = "devtools")]
  fn sync_devtools_inner(&mut self, force: bool) {
    if !self.devtools_is_open() {
      return;
    }

    let now = Instant::now();

    if !force && self.has_active_input_interaction() {
      self.devtools_state.last_input_interaction = now;
      return;
    }

    if !force && now.duration_since(self.devtools_state.last_input_interaction) < DEVTOOLS_INTERACTION_SYNC_DELAY {
      return;
    }

    if !force && now.duration_since(self.devtools_state.last_sync) < DEVTOOLS_SYNC_INTERVAL {
      return;
    }

    let snapshot_revision = self.devtools_state.snapshot_revision.saturating_add(1);
    let selected_path = self.devtools_state.selected_path.lock().unwrap().clone();
    let props = self.devtools_props(
      DevToolsSnapshot::from_tree_for_selection(self, &selected_path),
      snapshot_revision,
    );
    let Some(devtools) = self.devtools_tree_mut() else {
      return;
    };
    devtools.update_root_props::<DevTools>(props);
    self.devtools_state.snapshot_revision = snapshot_revision;
    self.devtools_state.last_sync = now;
  }

  /// Whether the pointer currently holds an interactive drag (scrollbar,
  /// slider, text selection, or an `on_drag_*` session). The winit shell
  /// presents directly from `about_to_wait` while this is true — on Windows
  /// a continuous WM_MOUSEMOVE stream starves WM_PAINT, so redraws requested
  /// from drag handlers would otherwise only land when the mouse pauses.
  pub fn has_active_input_interaction(&self) -> bool {
    self.dragging_scroll.is_some()
      || self.dragging_slider.is_some()
      || self.dragging_text_selection.is_some()
      || self.active_drag.is_some()
  }

  #[cfg(feature = "devtools")]
  fn devtools_props(&self, snapshot: DevToolsSnapshot, snapshot_revision: u64) -> DevToolsProps {
    DevToolsProps {
      snapshot,
      snapshot_revision,
      #[cfg(feature = "persistent_storage")]
      persistent_storage_revision: self.devtools_persistent_storage_revision(),
      picked_path: self.devtools_state.picked_path.clone(),
      picked_revision: self.devtools_state.picked_revision,
      system: self.window().info().system,
      on_debug_overlay_path: Some(devtools_debug_overlay_callback(
        self.devtools_state.debug_overlay_path.clone(),
      )),
      on_overlay_enabled: Some(devtools_bool_callback(self.devtools_state.overlay_enabled.clone())),
      on_pick_inspected: Some(devtools_bool_callback(self.devtools_state.pick_mode.clone())),
      on_selected_path: Some(devtools_selected_path_callback(
        self.devtools_state.selected_path.clone(),
        self.devtools_state.selected_path_dirty.clone(),
      )),
      on_save_node_screenshot: Some(devtools_save_node_screenshot_callback(
        self.devtools_state.screenshot_request.clone(),
      )),
      profiling: Some(self.profiling_handle()),
    }
  }

  #[cfg(all(feature = "devtools", feature = "persistent_storage"))]
  fn devtools_persistent_storage_revision(&self) -> u64 {
    self
      .root_ctx
      .as_ref()
      .map(|ctx| ctx.app_ref().persistent_storage().revision())
      .unwrap_or_default()
  }

  fn clear_animation_runtime_state(&mut self) {
    self.transition_engine.clear_state();
    self.animation_engine.clear_state();
  }

  pub fn mount_root<C: Component>(&mut self, app: &mut App, props: C::Props) {
    self.clear_focus();
    self.unhover_replaced_root();
    if let Some(component) = self.root_component.take() {
      component.on_unmounted();
    }
    if let Some(old) = &mut self.root {
      #[cfg(feature = "canvas")]
      detach_canvas_recursive(old);
      reset_element_ref_flags_recursive(old);
      old.free_ids(&self.id_gen);
    }
    self.clear_animation_runtime_state();
    // The system's appearance, where it is known before this window was made (the app asked, or a shell heard
    // it for another window): the root reads it in its `create` and its first render.
    if let Some(appearance) = app.theme().heard_system_appearance() {
      let mut system = self.window.info().system;
      if system.appearance != appearance {
        system.appearance = appearance;
        self.window.set_system_settings(system);
      }
    }
    let mut ctx = Ctx::new_root()
      .with_theme(app.theme().clone())
      .with_window(self.window.clone())
      .with_breakpoint();
    {
      ctx = ctx.with_i18n(app.i18n().clone());
    }
    ctx.set_app_ref(app);
    ctx.set_root_props(props);
    ctx.set_component_name(std::any::type_name::<C>());
    let component = C::create(&mut ctx);
    let wrapper = RootComponentWrapper { component };
    ctx.begin_render();
    let mut node = wrapper.render(&mut ctx).node;
    ctx.end_render();
    node.set_tag_name(wrapper.tag_name());
    #[cfg(feature = "devtools")]
    set_component_debug_metadata(&mut node, &ctx);
    wrapper.on_mounted();
    self.root = Some(*node);
    if let Some(root) = &mut self.root {
      root.assign_tree_ids(&self.id_gen);
    }
    self.root_component = Some(Box::new(wrapper));
    self.root_ctx = Some(ctx);
    self.last_layout = None;
    self.cached_render_list = None;
    self.last_theme_version = u64::MAX;
    self.active_path.clear();
    self.clear_focus();
    self.focus_start = None;
    {
      crate::app::profile_support::frame_section!("ul:focus_request");
      self.apply_focus_request();
    }
  }

  /// Input of a kind came: the app's pointer follows it, unless the app pinned it or it does not follow.
  pub(crate) fn pointer_input(&self, pointer: crate::app::Pointer) {
    if let Some(app) = self.root_ctx.as_ref().and_then(Ctx::app_if_set) {
      app.shared.pointer.input(pointer);
    }
  }

  /// Sets what the person points with, as if the platform said so, with no input: for a test, a preview or a tool.
  /// It applies at once, to an open lightbox too, and does not pin it: the next input of the other kind moves it
  /// again, as [`App::follow_pointer`](crate::app::App::follow_pointer) says.
  pub fn set_pointer(&mut self, pointer: crate::app::Pointer) {
    if let Some(app) = self.root_ctx.as_ref().and_then(Ctx::app_if_set) {
      app.shared.pointer.tell(pointer, false);
    }
    self.apply_reactive_updates_after_event();
  }

  /// How long a pause in typing ends a step of undo: the app's ([`App::set_typing_undo_pause`]).
  ///
  /// [`App::set_typing_undo_pause`]: crate::app::App::set_typing_undo_pause
  pub(crate) fn typing_undo_pause(&self) -> Option<std::time::Duration> {
    self
      .root_ctx
      .as_ref()
      .and_then(Ctx::app_if_set)
      .map_or(crate::node::node_kind::text_input::TYPING_UNDO_PAUSE, |app| {
        *app.shared.typing_undo_pause.lock()
      })
  }

  /// What the person points with, as the app's pointer says.
  pub fn pointer(&self) -> crate::app::Pointer {
    self
      .root_ctx
      .as_ref()
      .and_then(Ctx::app_if_set)
      .map_or_else(crate::app::Pointer::platform_default, |app| app.shared.pointer.now())
  }

  pub(crate) fn set_app_ref(&mut self, app: &mut App) {
    if let Some(ctx) = &mut self.root_ctx {
      ctx.set_app_ref(app);
    }
    for secondary in &mut self.secondary_windows {
      secondary.tree.set_app_ref(app);
    }
  }

  pub fn update_root_props<C: Component>(&mut self, props: C::Props) {
    let changed = self.root_ctx.as_mut().is_some_and(|ctx| ctx.update_root_props(props));
    if changed {
      self.needs_redraw = true;
    }
  }

  pub fn rebuild(&mut self) {
    if self.root_component.is_none() || self.root_ctx.is_none() {
      return;
    }
    #[cfg(feature = "perf_profile")]
    let mut _profile_update = self
      .profiling
      .context
      .update(crate::app::profiler::UiUpdateKind::RootRebuild);
    if let (Some(component), Some(ctx)) = (&self.root_component, &mut self.root_ctx) {
      #[cfg(feature = "canvas")]
      let old_canvases = self.root.as_ref().map(canvas_bindings).unwrap_or_default();
      let mut old_parts = self.root.take().map(|old| {
        reset_element_ref_flags_recursive(&old);
        overlay_host_parts(old)
      });
      #[cfg(feature = "perf_profile")]
      let render_span = ctx.render_span(|| None);
      ctx.begin_render();
      let mut node = component.render(ctx).node;
      ctx.end_render();
      #[cfg(feature = "perf_profile")]
      drop(render_span);
      #[cfg(feature = "perf_profile")]
      _profile_update.commit();
      node.set_tag_name(component.tag_name());
      #[cfg(feature = "devtools")]
      set_component_debug_metadata(&mut node, ctx);
      // The unchanged components the render held back: their live nodes are moved over from the old tree
      // once the rest is matched with it, and the ones it has not are made from their slots.
      let cached = |slot: u64| ctx.cached_output_of(slot);
      match old_parts.as_mut() {
        Some(parts) => {
          let moved = node.settle_held_components(&parts.base, &cached);
          node.preserve_runtime_state_from(&parts.base);
          node.preserve_ids_from(&mut parts.base);
          node.take_held_components_from(&mut parts.base, moved);
        }
        None => {
          node.settle_held_components(&Node::new(), &cached);
        }
      }
      self.root = Some(match old_parts {
        Some(parts) => root_with_preserved_overlay_parts(*node, parts, &self.id_gen),
        None => *node,
      });
      if let Some(root) = &mut self.root {
        #[cfg(feature = "canvas")]
        detach_canvases_not_carried(old_canvases, Some(root));
        root.assign_tree_ids(&self.id_gen);
      }
      {
        crate::app::profile_support::frame_section!("ul:begin_leaving");
        self.begin_leaving_children();
      }
      self.tree_rebuilt_since_layout = true;
      self.cached_render_list = None;
      self.refresh_interaction_state();
    }
    {
      crate::app::profile_support::frame_section!("ul:focus_request");
      self.apply_focus_request();
    }
  }

  pub fn set_root(&mut self, element: impl Into<Element>) {
    self.clear_focus();
    self.unhover_replaced_root();
    if let Some(component) = self.root_component.take() {
      component.on_unmounted();
    }
    let mut old_root = self.root.take();
    #[cfg(feature = "canvas")]
    let old_canvases = old_root.as_ref().map(canvas_bindings).unwrap_or_default();
    if let Some(old) = &mut old_root {
      reset_element_ref_flags_recursive(old);
    }
    self.clear_animation_runtime_state();
    let mut node = element.into().into_node();
    // No component renders this tree: what it declares has no `Ctx` to be mounted in.
    node.warn_of_declared_components();
    let old_parts = old_root.map(overlay_host_parts);
    if let Some(mut parts) = old_parts {
      node.preserve_runtime_state_from(&parts.base);
      node.preserve_ids_from(&mut parts.base);
      node = root_with_preserved_overlay_parts(node, parts, &self.id_gen);
    }
    #[cfg(feature = "canvas")]
    detach_canvases_not_carried(old_canvases, Some(&node));
    node.assign_tree_ids(&self.id_gen);
    self.root = Some(node);
    {
      crate::app::profile_support::frame_section!("ul:begin_leaving");
      self.begin_leaving_children();
    }
    self.root_component = None;
    self.root_ctx = None;
    self.last_layout = None;
    self.cached_render_list = None;
    self.last_theme_version = u64::MAX;
    self.active_path.clear();
    self.active_drag = None;
    self.clear_focus();
    self.focus_start = None;
  }

  pub fn root(&self) -> Option<ElementRef<'_>> {
    self.root.as_ref().map(ElementRef::new)
  }

  /// DOM `document.activeElement`: the element that has focus (the control
  /// itself, not the wrapper that owns its `on_focus` handler), or `None`.
  pub fn focused_element(&self) -> Option<ElementRef<'_>> {
    let root = self.root.as_ref()?;
    let node = match self.focused_path.as_deref() {
      Some(path) => find_node_by_path(root, path).filter(|node| Some(node.node_id()) == self.focused_node),
      None => None,
    };
    node
      .or_else(|| find_node_by_id(root, self.focused_node?))
      .map(ElementRef::new)
  }

  pub fn find_element(&mut self, predicate: impl for<'a> Fn(ElementRef<'a>) -> bool) -> Option<OwnedElementRef> {
    let root = self.root.as_mut()?;
    let layout = self.last_layout.as_ref()?;
    find_element_recursive(root, layout, 0.0, 0.0, 0.0, 0.0, &predicate)
  }

  pub fn find_element_mut(&mut self, predicate: impl for<'a> Fn(ElementRef<'a>) -> bool) -> Option<OwnedElementRefMut> {
    self.find_element(predicate).map(|element_ref| element_ref.mutable())
  }

  /// Browser-style lookup: the first node in tree order whose author-supplied
  /// `id` (set via the builder `.id("...")`) matches. Pending component
  /// re-renders are flushed first so the result reflects the latest state.
  ///
  /// Unlike [`Tree::find_element`], this walks the live tree directly and so
  /// works before the first layout pass; anything that needs geometry
  /// (`bounds`, `click`) does still require a pass.
  ///
  /// Duplicate ids resolve to the first match, like the DOM; debug builds log
  /// a warning when more than one node carries the id, once for each id (and
  /// at DEBUG after that).
  pub fn get_element_by_id(&mut self, id: &str) -> Option<ElementRef<'_>> {
    self.refresh_dirty_subtrees_settled();
    let root = self.root.as_ref()?;
    let found = find_by_element_id(root, id)?;
    #[cfg(debug_assertions)]
    {
      let count = count_element_id_matches(root, id);
      if count > 1 {
        // An app may look an id up in every frame: each id is warned of once.
        static SAID: std::sync::Mutex<std::collections::BTreeSet<String>> =
          std::sync::Mutex::new(std::collections::BTreeSet::new());
        let first = SAID.lock().is_ok_and(|mut said| said.insert(id.to_owned()));
        crate::core::fault_log::say_fault!(
          first,
          warn,
          target: "lurq::lookup",
          "get_element_by_id({id:?}) matched {count} nodes; returning the first in tree order"
        );
      }
    }
    Some(ElementRef::new(found))
  }

  /// All nodes carrying the given class (set via the builder `.class("...")`),
  /// in tree order. Pending component re-renders are flushed first.
  pub fn get_elements_by_class_name(&mut self, class: &str) -> Vec<ElementRef<'_>> {
    self.refresh_dirty_subtrees_settled();
    let mut found = Vec::new();
    if let Some(root) = self.root.as_ref() {
      collect_by_class(root, class, &mut found);
    }
    found
  }

  /// Like [`Tree::get_element_by_id`], but returns a short-lived
  /// [`ElementHandle`] for mutation and typed interaction. Re-resolve per
  /// lookup — handles are not meant to be stored (re-renders replace nodes
  /// wholesale, and the borrow checker enforces the short lifetime).
  pub fn get_element_by_id_mut(&mut self, id: &str) -> Option<ElementHandle<'_>> {
    self.refresh_dirty_subtrees_settled();
    let node_id = find_by_element_id(self.root.as_ref()?, id)?.node_id();
    Some(ElementHandle { tree: self, node_id })
  }

  pub fn id_gen(&self) -> &IdGenerator {
    &self.id_gen
  }

  pub fn resize(&mut self, width: u32, height: u32) {
    let size = Size::new(width as f32, height as f32);
    if self.viewport_physical == size {
      return;
    }

    self.viewport_physical = size;
    self.window.set_resolved_size(size.width, size.height);
    if let Some(engine) = &mut self.render_engine {
      engine.resize(width, height);
    }
    self.invalidate_viewport_layout();
  }

  /// Runs a pass without a window: rebuilds dirty components, lays out the
  /// tree (overlays and modals included) and updates hit-testing, focus and
  /// scroll state, but draws nothing and never touches the render engine.
  /// For headless tests of input, focus and layout; call [`Tree::resize`]
  /// first to choose the viewport.
  pub fn pass_headless(&mut self, app: &mut App) -> PassReport {
    self.request_redraw();
    self.pass(app, &HeadlessSurface)
  }

  /// An engine whose graphics device is lost (`RenderEngine::lost`) draws nothing again: another is made in
  /// its place by what made it, as large as the window, and the window is drawn anew. Not more often than
  /// once a second: an engine that is lost as soon as it is made is not made in every frame.
  ///
  /// The engines of this tree's other windows go with it, whichever of them found the loss: the shell asks
  /// this of the main window's tree before it draws any of them.
  pub(crate) fn replace_lost_render_engine(&mut self) {
    let lost = |engine: &Option<Box<dyn RenderEngine>>| engine.as_ref().is_some_and(|engine| engine.lost());
    if !lost(&self.render_engine)
      && !self
        .secondary_windows
        .iter()
        .any(|window| lost(&window.tree.render_engine))
    {
      return;
    }
    let Some(factory) = self.render_engine_factory.clone() else {
      return;
    };
    if self
      .render_engine_replaced
      .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(1))
    {
      return;
    }
    self.render_engine_replaced = Some(Instant::now());
    // The lost one first: it holds the window's surface, which the next one takes. And those of this tree's
    // other windows with it, though nothing draws them now: they lost the same device, and Direct3D says a
    // card gives no other to a program in which anything holds the lost one. An engine asks for its device
    // when it first draws. This window's goes too where another window's found the loss, for the same
    // reason: left holding the lost device, it kept the other window from the card (that one drew on another
    // card from then on, and on a machine with one card on nothing).
    self.render_engine = None;
    for window in &mut self.secondary_windows {
      window.tree.replace_lost_render_engine();
    }
    let mut engine = self.engine_of(&factory);
    engine.resize(
      self.viewport_physical.width as u32,
      self.viewport_physical.height as u32,
    );
    self.render_engine = Some(engine);
    // What the canvases held was on the lost device: each is drawn again, by its painter in this pass, which
    // goes over them as after a resize, and by who observes it.
    #[cfg(feature = "canvas")]
    {
      for canvas in &self.canvas_registry {
        canvas.content_lost();
      }
      self.invalidate_viewport_layout();
    }
    self.request_redraw();
    self.window.wake();
    // The app hears of it once lurq has let go of what was made with the lost device and has an engine in its
    // place: what it makes again from here is made with the new device.
    self
      .window
      .dispatch_app_event(&crate::app::window::AppEvent::GraphicsDeviceLost);
  }

  pub fn pass(&mut self, app: &mut App, surface: &(impl HasWindowHandle + HasDisplayHandle)) -> PassReport {
    self.replace_lost_render_engine();
    // A window no shell of lurq's made is known by what the app draws into.
    let window = crate::app::window::parent::ParentWindow::of(surface);
    if window.is_some() && window != self.window.parent() {
      self.window.set_parent(window);
    }
    if let Some(engine) = &mut self.render_engine {
      // A frame the render thread could not draw, or after which its engine wants the next, is drawn again.
      if engine.redraw_pending() {
        self.needs_redraw = true;
      }
      // The app paints its canvases on this thread and the engine reads them as it draws: the frame being drawn
      // is done before they are painted again.
      #[cfg(feature = "canvas")]
      if !self.canvas_registry.is_empty() {
        engine.finish_frames(RENDER_SYNC_TIMEOUT);
      }
    }
    #[cfg(feature = "perf_profile")]
    let (_profile_start, _profile_phase) = self.profiling.begin_pass(self.frame_count + 1);
    #[cfg(feature = "perf_profile")]
    if self.profiling.detailed() {
      self.layout_engine.count_component_layouts();
    }
    #[cfg(all(feature = "canvas", feature = "perf_profile"))]
    let _canvas_text = self.profiling.context.canvas_text_scope();
    #[cfg(feature = "perf_profile")]
    if let Some(engine) = &mut self.render_engine {
      engine.set_profile_context(self.profiling.context.clone());
    }
    let report = {
      crate::app::profile_support::frame_section!("pass");
      self.pass_inner(app, surface)
    };
    // The registries of the design system's components let go of what their unmounted instances kept at the
    // first build after this.
    crate::ui::instances::pass_ended();
    // A tree with nothing to draw with is driven headless: no dialog of the system opens over it.
    self.window.note_drawn(self.render_engine.is_some());
    #[cfg(feature = "mcp")]
    {
      #[cfg(feature = "perf_profile")]
      let _notify_phase = self
        .profiling
        .context
        .phase(crate::app::profiler::Phase::PassNotifications);
      self.mcp_notify_pass(&report);
    }
    #[cfg(feature = "perf_profile")]
    if self.profiling.captured() {
      // The counters are the profiler's own work: not part of the pass total.
      self.profiling.end_pass_work();
      self.record_pass_counters(app);
    }
    // Publish completion only after observers and MCP reconciliation/replies.
    // A blocked notification must remain unfinished to diagnostic readers.
    #[cfg(feature = "perf_profile")]
    {
      if self.profiling.detailed() {
        let counts = self.layout_engine.take_component_layouts();
        self.profiling.component_layouts(counts);
      }
      let wants_next_frame = report.rendered && self.profiling.capturing() && self.wants_next_frame_at_once();
      self.profiling.set_wants_next_frame(wants_next_frame);
      self.profiling.finish_pass(
        _profile_start,
        &report,
        self
          .render_engine
          .as_ref()
          .map(|engine| engine.profile_backend())
          .unwrap_or("none"),
        report.rendered.then_some(&self.last_profile),
      );
      // Drawn frames only: a pass that draws nothing tells nothing of what a frame costs.
      if report.rendered {
        crate::app::profile_support::log_frame_sections(|| {
          fn count(node: &Node) -> usize {
            1 + node.children().iter().map(count).sum::<usize>()
          }
          self.root.as_ref().map_or(0, count)
        });
      }
    }
    report
  }

  /// Whether the frame just presented wants the next one at once, as the
  /// shell paces them: something that changes with every frame (a running
  /// animation or transition, a continuous image, a moving autoscroll, the
  /// perf overlay) or a redraw already asked for. Profiling counts the frames
  /// that follow as one run, and only there a late frame missed a vsync.
  #[cfg(feature = "perf_profile")]
  fn wants_next_frame_at_once(&self) -> bool {
    self.needs_redraw
      || self.perf_overlay_enabled
      || self.autoscroll_moving()
      || self.has_continuous_redraw_image()
      || self.has_moving_canvas()
      || self.next_timeline_change().is_some_and(|at| at <= Instant::now())
  }

  /// Counts and sizes a captured pass records when it ends: its allocations
  /// first, so the walks below are not counted as the pass's.
  #[cfg(feature = "perf_profile")]
  fn record_pass_counters(&mut self, app: &App) {
    use crate::app::profiler::{CacheSizes, PassCounters};
    let allocations = self.profiling.pass_allocations();
    let nodes = self.root.as_ref().map_or(0, Node::subtree_len);
    let (text_cache_bytes, glyph_atlas_bytes, canvas_text_cache_bytes) = {
      let engine = app.shared.glyph_engine.lock();
      #[cfg(feature = "canvas")]
      let canvas_text = engine.existing_canvas_text_engine();
      let sizes = (engine.estimated_memory_bytes(), engine.atlas_bytes());
      // The Canvas text engine is locked after the glyph engine is released.
      drop(engine);
      #[cfg(feature = "canvas")]
      let canvas_text_bytes = canvas_text.map_or(0, |engine| engine.lock().shape_cache_bytes());
      #[cfg(not(feature = "canvas"))]
      let canvas_text_bytes = 0;
      (sizes.0, sizes.1, canvas_text_bytes)
    };
    let memory = self.memory_profile_with_glyph(text_cache_bytes);
    self.profiling.set_counters(PassCounters {
      nodes,
      memory_bytes: memory.total_bytes,
      caches: CacheSizes {
        glyph_atlas_bytes,
        text_cache_bytes,
        canvas_text_cache_bytes,
        canvas_asset_cache_bytes: self.last_profile.render.canvas.asset_cache_bytes,
      },
      allocations,
    });
  }

  fn pass_inner(&mut self, app: &mut App, surface: &(impl HasWindowHandle + HasDisplayHandle)) -> PassReport {
    self.set_app_ref(app);
    self.write_requested_copies();
    self.run_requested_edits();
    self.run_requested_navigations();
    let pass_started_at = Instant::now();
    {
      crate::app::profile_support::frame_section!("setup:scheduled_redraw");
      self.tick_scheduled_redraw(Instant::now());
    }
    {
      crate::app::profile_support::frame_section!("setup:scrollbar_change");
      self.tick_scrollbar_change();
      self.tick_glass_tones();
      self.tick_select_option_tips();
    }
    {
      crate::app::profile_support::frame_section!("setup:frame_callbacks");
      self.run_frame_callbacks();
    }
    // As after a timer: what the handlers of a media's events dirtied is rendered in this pass.
    if self.tell_media()
      && self
        .root_ctx
        .as_ref()
        .is_some_and(|ctx| ctx.any_dirty() || ctx.has_element_request())
    {
      self.needs_redraw = true;
      self.apply_reactive_updates_after_event();
    }
    #[cfg(feature = "canvas")]
    self.advance_canvas_motion();
    let theme_version = self
      .root_ctx
      .as_ref()
      .map(|ctx| ctx.theme().version())
      .unwrap_or_else(|| app.theme().version());
    // The app's direction is the one every pass starts in: another one than the last pass started in is a pass due.
    self.layout_engine.set_direction(app.shared.direction.get_untracked());
    let caret_mode = self
      .root_ctx
      .as_ref()
      .map(|ctx| ctx.theme().caret_mode())
      .unwrap_or_else(|| app.theme().caret_mode());
    let mut reasons = self.pending_pass_reasons;
    {
      crate::app::profile_support::frame_section!("setup:pass_reasons");
      reasons.merge(self.collect_pass_reasons(theme_version, caret_mode));
    }
    let needs_redraw = {
      crate::app::profile_support::frame_section!("setup:needs_redraw");
      self.needs_redraw()
    };
    let has_active_tick_sources = {
      crate::app::profile_support::frame_section!("setup:tick_sources");
      self.has_active_tick_sources()
    };
    let theme_changed = self.last_theme_version != theme_version || self.layout_engine.surroundings_changed();
    let required = needs_redraw || has_active_tick_sources || theme_changed;
    let mut report = PassReport {
      required,
      reasons,
      ..PassReport::default()
    };
    let setup = pass_started_at.elapsed();
    if !required {
      self.pending_pass_reasons = PassReasons::default();
      log_pass_breakdown(
        "not_required",
        pass_started_at,
        setup,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        report,
      );
      return report;
    }
    self.pending_pass_reasons = PassReasons::default();
    #[cfg(feature = "canvas")]
    for canvas in &self.canvas_registry {
      // Acknowledge every canvas, including writes racing the reasons snapshot.
      // Do not short-circuit after the first dirty surface.
      report.reasons.redraw_requested |= canvas.consume_paint();
    }
    self.needs_redraw = false;
    self.scheduled_redraw_at = None;

    let frame_wall_start = Instant::now();
    let _frame_start = profile_scope!();
    let scale = self.scale_factor();
    // Cheap counter reset; the cache hit/miss stats feed the frame timeline
    // log (and the perf overlay when profiling). The text caches count the
    // passes to tell what is still in use.
    app.shared.glyph_engine.lock().begin_pass();
    self.update_perf_overlay_stats();

    let now = Instant::now();
    {
      crate::app::profile_support::frame_section!("setup:pending_click");
      self.flush_due_pending_click(self.press_clock.unwrap_or(now));
    }
    {
      crate::app::profile_support::frame_section!("interaction_groups");
      self.refresh_interaction_groups();
    }

    let initial_cache_start = Instant::now();
    let initial_cache_result = if self.root.is_some()
      && self.render_engine.is_some()
      && let (Ok(window), Ok(display)) = (surface.window_handle(), surface.display_handle())
    {
      let clear_color = root_clear_color(self.root.as_ref(), app, self.clears_transparent());
      self.try_render_cached_render_list(app, clear_color, window, display, report.reasons)
    } else {
      None
    };
    let initial_cache = initial_cache_start.elapsed();
    match initial_cache_result {
      Some(true) => {
        report.rendered = true;
        report.used_cached_render_list = true;
        log_pass_breakdown(
          "initial_cache_hit",
          pass_started_at,
          setup,
          initial_cache,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          report,
        );
        return report;
      }
      Some(false) => {
        log_pass_breakdown(
          "initial_cache_skip",
          pass_started_at,
          setup,
          initial_cache,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          Duration::ZERO,
          report,
        );
        return report;
      }
      None => {}
    }

    let layout_wall_start = Instant::now();
    let _layout_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _layout_phase = self.profiling.context.phase(crate::app::profiler::Phase::LayoutUpdate);
    {
      crate::app::profile_support::frame_section!("wheel_scrolls");
      self.tick_wheel_scrolls(app.theme());
    }
    crate::core::element_ref::take_observed_before_paint();
    // The layouts of this pass are one frame to the transitions: what a node comes in with in them is there at once.
    self.transition_engine.begin_pass();
    self.animation_engine.begin_pass();
    let mut layout_updated = {
      crate::app::profile_support::frame_section!("update_layout");
      self.update_layout(app)
    };
    // An element's size changed what a component that watches it before paint renders (a timeline that folds its
    // sides to one in a narrow room), or the sizes it gives its parts through their refs (a splitter that keeps a
    // pane at its least size): render and lay out again, so this frame already shows the form that fits. What is
    // laid out again may be measured anew (a splitter in a pane that changed), so this goes on until nothing it
    // watches changes, a few times at most.
    for _ in 0..BEFORE_PAINT_PASSES {
      if !(crate::core::element_ref::take_observed_before_paint() && self.changed_before_paint()) {
        break;
      }
      layout_updated |= self.update_layout(app);
    }
    crate::core::element_ref::take_observed_before_paint();
    // A scroll-into-view request moved a container: lay out again so this
    // frame already shows the element where it was revealed.
    if self.resolve_pending_scroll_into_view() {
      layout_updated |= self.update_layout(app);
    }
    // The layout may have moved content under a pointer that held still: the
    // hover follows, and what its handlers change (a tooltip that goes) is
    // laid out again so this frame already shows it.
    if layout_updated && self.refresh_hover_at_pointer() {
      self.update_layout(app);
    }
    // The tree may have been built again, and the pointer may be on something else now.
    {
      crate::app::profile_support::frame_section!("interaction_groups");
      self.refresh_interaction_groups();
    }
    {
      crate::app::profile_support::frame_section!("caret_blink");
      // On the runtime's clock, as the blink was started on it: a test that drives time sets it.
      let blink_now = self.now();
      self.update_text_input_caret_blink(blink_now, caret_mode);
    }
    self.tell_text_input_caret();
    let layout_wall_dur = layout_wall_start.elapsed();
    let _layout_dur = profile_elapsed!(_layout_start);
    #[cfg(feature = "perf_profile")]
    {
      self.profiling.layout(_layout_dur);
      drop(_layout_phase);
    }
    let _layout_recalculated: bool = profile_value!(layout_updated && self.layout_engine.last_recalculated());
    report.layout_updated = layout_updated;
    report.layout_recalculated = layout_updated && self.layout_engine.last_recalculated();

    if self.root.is_none() {
      return report;
    }
    if self.render_engine.is_none() {
      return report;
    }
    let clear_color = root_clear_color(self.root.as_ref(), app, self.clears_transparent());

    // A surface without handles (`pass_headless`) gets layout only.
    let (Ok(window), Ok(display)) = (surface.window_handle(), surface.display_handle()) else {
      return report;
    };

    let mut second_cache = Duration::ZERO;
    if report.layout_recalculated {
      log_render_list_cache_miss_timeline("layout_recalculated", report.reasons);
    } else {
      let second_cache_start = Instant::now();
      let second_cache_result = self.try_render_cached_render_list(app, clear_color, window, display, report.reasons);
      second_cache = second_cache_start.elapsed();
      match second_cache_result {
        Some(true) => {
          report.rendered = true;
          report.used_cached_render_list = true;
          log_pass_breakdown(
            "second_cache_hit",
            pass_started_at,
            setup,
            initial_cache,
            layout_wall_dur,
            second_cache,
            Duration::ZERO,
            Duration::ZERO,
            Duration::ZERO,
            report,
          );
          return report;
        }
        Some(false) => {
          log_pass_breakdown(
            "second_cache_skip",
            pass_started_at,
            setup,
            initial_cache,
            layout_wall_dur,
            second_cache,
            Duration::ZERO,
            Duration::ZERO,
            Duration::ZERO,
            report,
          );
          return report;
        }
        None => {}
      }
    }

    let root = match &self.root {
      Some(r) => r,
      None => return report,
    };

    let result = match self.last_layout.take() {
      Some(result) => result,
      None => return report,
    };

    let quad_wall_start = Instant::now();
    let _quad_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _quad_phase = self.profiling.context.phase(crate::app::profiler::Phase::QuadResolve);
    let viewport_clip = ClipRect::rect(
      0.0,
      0.0,
      self.viewport_physical.width / scale,
      self.viewport_physical.height / scale,
    );
    let mut quads = std::mem::take(&mut self.quad_scratch);
    quads.clear();
    self.layout_engine.begin_scrollbar_frame(self.now());
    self
      .layout_engine
      .begin_glass_frame(self.now(), self.pointer.as_ref().map(hover::PointerAt::position));
    {
      crate::app::profile_support::frame_section!("paint:resolve_quads");
      self
        .layout_engine
        .resolve_quads_with_viewport_into(root, &result, viewport_clip, &mut quads);
    }
    let scrollbar_change_at = self.layout_engine.take_scrollbar_change();
    let glass_press_change_at = self.layout_engine.take_glass_change();
    let mut opacity_groups = std::mem::take(&mut self.opacity_groups);
    self.layout_engine.take_opacity_groups(&mut opacity_groups);
    #[cfg(feature = "screenshot")]
    let (mut sensitive_quads, mut capture_redactions) = {
      let mut sensitive_quads = std::mem::take(&mut self.sensitive_quads);
      self.layout_engine.take_sensitive_quads(&mut sensitive_quads);
      let mut capture_redactions = std::mem::take(&mut self.capture_redactions);
      capture_redactions.clear();
      (sensitive_quads, capture_redactions)
    };
    let quad_wall_dur = quad_wall_start.elapsed();
    let _quad_dur = profile_elapsed!(_quad_start);
    #[cfg(feature = "perf_profile")]
    drop(_quad_phase);
    let quad_count = quads.len();
    #[cfg(feature = "devtools")]
    let devtools_overlay = self.devtools_overlay_target(root, &result);

    self.last_layout = Some(result);

    let mut glyph_engine = app.shared.glyph_engine.lock();
    let glyph_wall_start = Instant::now();
    crate::app::profile_support::frame_section!("paint:glyphs_and_render");
    let _glyph_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _glyph_phase = self
      .profiling
      .context
      .phase(crate::app::profiler::Phase::GlyphRasterize);
    let mut rects = std::mem::take(&mut self.render_rects);
    rects.clear();
    rects.reserve(quad_count);
    let mut glyphs = std::mem::take(&mut self.render_glyphs);
    glyphs.clear();
    glyphs.reserve(quad_count * 4);
    #[cfg(feature = "raster")]
    let mut images = {
      let mut images = std::mem::take(&mut self.render_images);
      images.clear();
      images
    };
    #[cfg(feature = "raster")]
    let image_frame_time = crate::time::Instant::now();
    #[cfg(feature = "raster")]
    let mut image_sources = Vec::new();
    #[cfg(feature = "raster")]
    let mut video_sources = Vec::new();

    // `LURQ_GLYPH_DEBUG` — collect the marked text runs' bboxes+orders so the
    // end of the build can report which rects paint over them.
    let glyph_debug_marker = crate::app::glyph_engine::glyph_debug_marker();
    let mut glyph_debug_regions: Vec<(String, f32, f32, f32, f32, usize)> = Vec::new();

    let mut backdrops = std::mem::take(&mut self.render_backdrops);
    backdrops.clear();
    let mut glasses = std::mem::take(&mut self.render_glasses);
    glasses.clear();
    let glass_light = self.glass_light;
    let mut glass_tones = std::mem::take(&mut self.glass_tones);
    // How dark the backdrop of each glass node is, for the words on it in the next frame.
    let mut glass_inks: Vec<(u64, f32)> = Vec::new();
    // Who is told that their glass turned, once the frame's commands are made.
    let mut glass_looks: Vec<(crate::layout::glass::GlassLookHandler, bool)> = Vec::new();
    let (glass_now, glass_frame) = (self.now(), self.frame_count);
    // The window's own page says whether the app is a dark one: an app may paint a dark page over a light theme. A
    // transparent window is cleared to nothing, and its page is its root's background or the theme's.
    let page = if clear_color.a() == 0 {
      root_page_color(self.root.as_ref(), app)
    } else {
      clear_color
    };
    let dark_appearance = crate::layout::glass_tone::dark_page(page);
    // What a glass reads under it before anything is painted: the clear colour as the window shows it. An opaque
    // surface shows a clear without alpha in its colour; a transparent window's nothing is the desktop, not known.
    let shown_clear = if clear_color.a() == 0 && !self.clears_transparent() {
      Color::new(clear_color.r(), clear_color.g(), clear_color.b(), 255)
    } else {
      clear_color
    };

    for (order, quad) in quads.iter_mut().enumerate() {
      let scaled_clip = if quad.clip.active {
        quad.clip.scaled(scale)
      } else {
        ClipRect::default()
      };

      let scaled_x = quad.x * scale;
      let scaled_y = quad.y * scale;
      let scaled_width = quad.width * scale;
      let scaled_height = quad.height * scale;
      // Where a text was laid out, which tells what its clip cuts (`text_glyph_clip`).
      let text_box = [scaled_x, scaled_y, scaled_x + scaled_width, scaled_y + scaled_height];
      let cull_clip = if matches!(
        &quad.content,
        QuadContent::Text { .. } | QuadContent::RichText { .. } | QuadContent::DecoratedInput { .. }
      ) {
        expand_text_clip_for_culling(scaled_clip)
      } else {
        scaled_clip
      };
      // A shadow paints beyond its quad.
      let cull_outset = match &quad.content {
        QuadContent::BoxShadow(shadow) => shadow.outset() * scale,
        _ => 0.0,
      };
      if quad.transform.is_identity()
        && cull_clip.active
        && !rect_intersects_clip(
          scaled_x - cull_outset,
          scaled_y - cull_outset,
          scaled_width + 2.0 * cull_outset,
          scaled_height + 2.0 * cull_outset,
          cull_clip,
        )
      {
        continue;
      }

      // A rich text's runs are taken out of its quad, which nothing reads after this, and scaled where they are:
      // a copy of them would be a copy of their words.
      let mut scaled_spans = match &mut quad.content {
        QuadContent::RichText { spans, .. } => std::mem::take(spans),
        _ => Vec::new(),
      };
      let quad = &*quad;

      match &quad.content {
        QuadContent::Rect { color, gradient } => {
          let (x, y, w, h) = (quad.x * scale, quad.y * scale, quad.width * scale, quad.height * scale);
          let radii = scaled_radii(quad.border_radius, scale, w, h);
          let final_color = apply_opacity(*color, quad.opacity);
          let gradient = gradient
            .as_ref()
            .map(|gradient| apply_opacity_gradient(gradient, quad.opacity));
          let xf = quad.transform.matrix_2x2();
          let xf_origin = quad
            .transform_origin
            .map(|[x, y]| [x * scale, y * scale])
            .unwrap_or([w * 0.5, h * 0.5]);

          rects.push(RectCmd {
            order,
            x,
            y,
            width: w,
            height: h,
            color: final_color,
            radii,
            stroke: [0.0; 4],
            stroke_color: TRANSPARENT_COLOR,
            stroke_style: crate::layout::render_list::StrokeStyle::default(),
            transform: xf,
            transform_origin: xf_origin,
            clip: scaled_clip,
            gradient,
            shadow: None,
          });

          if let Some(borders) = quad.border {
            push_border_rects(
              &mut rects,
              order,
              x,
              y,
              w,
              h,
              scale,
              quad.border_radius,
              borders,
              quad.opacity,
              xf,
              xf_origin,
              scaled_clip,
            );
          }
        }
        QuadContent::Text {
          text,
          style,
          wrap,
          vertical_align,
          transform_mode,
        } => {
          let glyph_start = glyphs.len();
          let mut scaled_style = style.clone();
          scaled_style.scale_pixels(scale);
          // Layout shapes in logical pixels, while paint reshapes at the DPI-scaled
          // font size: the width is one that cannot add a paint-only line.
          let max_width = crate::layout::layout_engine::painted_max_width(scale, *wrap, style.text_align, quad.width);
          let glyph_xf = quad.transform.matrix_2x2();
          let glyph_origin = quad
            .transform_origin
            .map(|[x, y]| [(quad.x + x) * scale, (quad.y + y) * scale])
            .unwrap_or([
              quad.x * scale + quad.width * scale * 0.5,
              quad.y * scale + quad.height * scale * 0.5,
            ]);
          let glyph_clip = expand_text_clip_for_rasterization(scaled_clip);
          if quad.transform.is_identity() {
            // Where the text sits in its box and its glyphs, with their
            // order and clip: one lookup for a text painted before. A text
            // that wraps into fewer lines painted than laid out (near a
            // break, the scaled type fits a word more) starts where the
            // layout put its first line, not lower by half a line.
            let (align, box_y) = match glyph_engine.painted_wrap_offset(
              text,
              style,
              &scaled_style,
              quad.width,
              quad.height,
              max_width,
              *wrap,
              *vertical_align,
              scale,
            ) {
              Some(offset) => (crate::layout::text_style::VerticalAlign::LineBox, scaled_y + offset),
              None => (*vertical_align, scaled_y),
            };
            glyph_engine.paint_text_into(
              text,
              &scaled_style,
              max_width,
              *wrap,
              align,
              scaled_height,
              quad.x * scale,
              box_y,
              glyph_clip,
              order,
              &mut glyphs,
            );
          } else {
            let text_y = scaled_y
              + glyph_engine.painted_text_offset(
                text,
                style,
                &scaled_style,
                quad.width,
                quad.height,
                max_width,
                *wrap,
                *vertical_align,
                scale,
              );
            if *transform_mode == TextTransformMode::Rasterized {
              glyph_engine.rasterize_text_with_baked_transform_into(
                text,
                &scaled_style,
                max_width,
                *wrap,
                quad.x * scale,
                text_y,
                quad.transform,
                glyph_origin,
                &mut glyphs,
              );
            } else {
              let raster_scale = transformed_text_raster_scale(quad.transform);
              scaled_style.scale_pixels(raster_scale);
              let raster_max_width = if max_width.is_finite() {
                max_width * raster_scale
              } else {
                f32::MAX
              };
              let raster_x = quad.x * scale * raster_scale;
              let raster_y = text_y * raster_scale;
              let unsnapped_start = glyphs.len();
              glyph_engine.rasterize_text_unsnapped_with_wrap_into(
                text,
                &scaled_style,
                raster_max_width,
                *wrap,
                raster_x,
                raster_y,
                &mut glyphs,
              );
              for glyph in &mut glyphs[unsnapped_start..] {
                glyph.x /= raster_scale;
                glyph.y /= raster_scale;
                glyph.width /= raster_scale;
                glyph.height /= raster_scale;
              }
            }
            for g in &mut glyphs[glyph_start..] {
              g.order = order;
              g.clip = glyph_clip;
              if *transform_mode == TextTransformMode::Bitmap {
                g.transform = glyph_xf;
                g.transform_origin = [glyph_origin[0] - g.x, glyph_origin[1] - g.y];
              }
            }
          }
          settle_text_glyph_clip(scaled_clip, text_box, &mut glyphs[glyph_start..]);
          if let Some(marker) = glyph_debug_marker
            .as_ref()
            .filter(|marker| text.contains(marker.as_str()))
          {
            let run = &glyphs[glyph_start..];
            let x0 = run.iter().map(|g| g.x).fold(f32::INFINITY, f32::min);
            let y0 = run.iter().map(|g| g.y).fold(f32::INFINITY, f32::min);
            let x1 = run.iter().map(|g| g.x + g.width).fold(f32::NEG_INFINITY, f32::max);
            let y1 = run.iter().map(|g| g.y + g.height).fold(f32::NEG_INFINITY, f32::max);
            eprintln!(
              "[glyph-debug:{marker}] ORDER text={text:?} order={order} glyphs={} bbox=({x0}, {y0})..({x1}, {y1}) color={:?} opacity={} sharpness={:?}",
              run.len(),
              run.first().map(|g| g.color),
              quad.opacity,
              run.first().map(|g| g.sharpness),
            );
            glyph_debug_regions.push((text.clone(), x0, y0, x1, y1, order));
            if let Some(force) = crate::app::glyph_engine::glyph_debug_force() {
              let noclip = force == "noclip" || force == "both";
              let lift = force == "order" || force == "both";
              for g in &mut glyphs[glyph_start..] {
                if noclip {
                  g.clip = ClipRect::default();
                }
                if lift {
                  g.order += 10_000;
                }
              }
              eprintln!("[glyph-debug:{marker}] FORCED {force} on {text:?}");
            }
          }
          if let Some(shadow) = &style.shadow {
            append_text_shadow_glyphs(&mut glyphs, glyph_start, shadow, scale);
          }
          // Rects premultiply quad opacity into their color above; glyphs
          // (including the shadow run just appended) must do the same or text
          // stays fully opaque inside a faded subtree.
          if quad.opacity < 1.0 {
            let factor = quad.opacity.clamp(0.0, 1.0);
            for g in &mut glyphs[glyph_start..] {
              g.color[3] *= factor;
            }
          }
          #[cfg(feature = "screenshot")]
          if sensitive_quads.binary_search(&order).is_ok() {
            capture_redactions.extend(crate::app::capture_redaction::RedactedArea::of_glyph_run(
              &glyphs[glyph_start..],
            ));
          }
        }
        QuadContent::DecoratedInput { layout, ink } => {
          let range = input_token_paint::resolve_input_quad(
            &mut glyph_engine,
            layout,
            ink.as_deref(),
            quad,
            scale,
            order,
            expand_text_clip_for_rasterization(scaled_clip),
            &mut glyphs,
          );
          settle_text_glyph_clip(scaled_clip, text_box, &mut glyphs[range.start..range.end]);
          #[cfg(feature = "screenshot")]
          if sensitive_quads.binary_search(&order).is_ok() {
            capture_redactions.extend(crate::app::capture_redaction::RedactedArea::of_glyph_run(
              &glyphs[range],
            ));
          }
        }
        QuadContent::RichText {
          spans: _,
          wrap,
          vertical_align,
          transform_mode,
        } => {
          let glyph_start = glyphs.len();
          for span in &mut scaled_spans {
            span.style.scale_pixels(scale);
          }
          let align = scaled_spans
            .first()
            .map(|span| span.style.text_align)
            .unwrap_or(crate::layout::text_style::TextAlign::Left);
          let max_width = crate::layout::layout_engine::painted_max_width(scale, *wrap, align, quad.width);
          let glyph_xf = quad.transform.matrix_2x2();
          let glyph_origin = quad
            .transform_origin
            .map(|[x, y]| [(quad.x + x) * scale, (quad.y + y) * scale])
            .unwrap_or([
              quad.x * scale + quad.width * scale * 0.5,
              quad.y * scale + quad.height * scale * 0.5,
            ]);
          let glyph_clip = expand_text_clip_for_rasterization(scaled_clip);
          let text_y = scaled_y
            + glyph_engine.rich_text_vertical_align_offset(
              &scaled_spans,
              1.0,
              max_width,
              *wrap,
              *vertical_align,
              scaled_height,
            );
          if quad.transform.is_identity() {
            glyph_engine.rasterize_rich_text_with_wrap_clipped_into(
              &scaled_spans,
              max_width,
              *wrap,
              quad.x * scale,
              text_y,
              glyph_clip,
              &mut glyphs,
            );
          } else if *transform_mode == TextTransformMode::Rasterized {
            glyph_engine.rasterize_rich_text_with_baked_transform_into(
              &scaled_spans,
              max_width,
              *wrap,
              quad.x * scale,
              text_y,
              quad.transform,
              glyph_origin,
              &mut glyphs,
            );
          } else {
            let raster_scale = transformed_text_raster_scale(quad.transform);
            for span in &mut scaled_spans {
              span.style.scale_pixels(raster_scale);
            }
            let raster_max_width = if max_width.is_finite() {
              max_width * raster_scale
            } else {
              f32::MAX
            };
            let raster_x = quad.x * scale * raster_scale;
            let raster_y = text_y * raster_scale;
            let unsnapped_start = glyphs.len();
            glyph_engine.rasterize_rich_text_unsnapped_with_wrap_into(
              &scaled_spans,
              raster_max_width,
              *wrap,
              raster_x,
              raster_y,
              &mut glyphs,
            );
            for glyph in &mut glyphs[unsnapped_start..] {
              glyph.x /= raster_scale;
              glyph.y /= raster_scale;
              glyph.width /= raster_scale;
              glyph.height /= raster_scale;
            }
          }
          for g in &mut glyphs[glyph_start..] {
            g.order = order;
            g.clip = glyph_clip;
            if !quad.transform.is_identity() && *transform_mode == TextTransformMode::Bitmap {
              g.transform = glyph_xf;
              g.transform_origin = [glyph_origin[0] - g.x, glyph_origin[1] - g.y];
            }
          }
          settle_text_glyph_clip(scaled_clip, text_box, &mut glyphs[glyph_start..]);
          if let Some(shadow) = scaled_spans.first().and_then(|span| span.style.shadow) {
            append_text_shadow_glyphs(&mut glyphs, glyph_start, &shadow, scale);
          }
          if quad.opacity < 1.0 {
            let factor = quad.opacity.clamp(0.0, 1.0);
            for g in &mut glyphs[glyph_start..] {
              g.color[3] *= factor;
            }
          }
        }
        #[cfg(feature = "raster")]
        QuadContent::Image { data, uv_min, uv_max } | QuadContent::Video { data, uv_min, uv_max } => {
          let is_video = matches!(&quad.content, QuadContent::Video { .. });
          let frame = data.frame_at(image_frame_time);
          if data.requires_continuous_redraw() {
            log_draw_image_timeline_sampled(
              &IMAGE_BUILD_TIMELINE_LAST_INFO_MS,
              "build",
              data.id(),
              frame.version,
              frame.frame_index,
            );
          }
          if let Some(next_frame_at) = frame.next_frame_at
            && !data.requires_continuous_redraw()
          {
            self.request_redraw_at(next_frame_at);
          }
          let image_transform = quad.transform.matrix_2x2();
          let image_transform_origin = quad
            .transform_origin
            .map(|[x, y]| [x * scale, y * scale])
            .unwrap_or([quad.width * scale * 0.5, quad.height * scale * 0.5]);
          let max_r = scaled_width.min(scaled_height) * 0.5;
          let radii = quad
            .border_radius
            .map(|r| {
              [
                (r.top_left * scale).min(max_r),
                (r.top_right * scale).min(max_r),
                (r.bottom_right * scale).min(max_r),
                (r.bottom_left * scale).min(max_r),
              ]
            })
            .unwrap_or([0.0; 4]);
          images.push(crate::images::ImageCmd {
            order,
            x: quad.x * scale,
            y: quad.y * scale,
            width: quad.width * scale,
            height: quad.height * scale,
            image_id: data.id(),
            frame_index: frame.frame_index,
            version: frame.version,
            data: frame.data,
            animation_frames: frame.animation_frames,
            native: frame.native,
            image_width: frame.width,
            image_height: frame.height,
            image_format: frame.format,
            uv_min: *uv_min,
            uv_max: *uv_max,
            radii,
            transform: image_transform,
            transform_origin: image_transform_origin,
            clip: scaled_clip,
            opacity: quad.opacity,
          });
          if let Some(native) = data.native() {
            native.drawn_in(quad.width * scale, quad.height * scale);
          }
          if let Some(wakers) = data.frame_wakers() {
            let wake = self.frame_waker.get_or_insert_with(|| self.window.loop_waker());
            wakers.attach(Arc::as_ptr(wake).cast::<()>() as usize, wake);
          }
          image_sources.push(Some(data.clone()));
          video_sources.push(is_video.then(|| data.clone()));
        }
        #[cfg(feature = "canvas")]
        QuadContent::Svg { data } => {
          let w = quad.width * scale;
          let h = quad.height * scale;
          // Quad opacity rides the image command, not the raster: a faded
          // icon shares the cache entry with its opaque siblings.
          let raster = crate::svg::rasterize::rasterize(data, w, h);
          let image_transform = quad.transform.matrix_2x2();
          let image_transform_origin = quad
            .transform_origin
            .map(|[x, y]| [x * scale, y * scale])
            .unwrap_or([w * 0.5, h * 0.5]);
          images.push(crate::images::ImageCmd {
            order,
            x: quad.x * scale,
            y: quad.y * scale,
            width: w,
            height: h,
            image_id: raster.image_id,
            frame_index: 0,
            version: 0,
            data: raster.data,
            animation_frames: None,
            native: None,
            image_width: raster.width,
            image_height: raster.height,
            image_format: crate::images::ImagePixelFormat::Rgba8,
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            radii: [0.0; 4],
            transform: image_transform,
            transform_origin: image_transform_origin,
            clip: scaled_clip,
            opacity: quad.opacity,
          });
          image_sources.push(None);
          video_sources.push(None);
        }
        QuadContent::BoxShadow(shadow) => {
          rects.push(crate::layout::box_shadow::shadow_rect_cmd(
            order,
            quad,
            shadow,
            scale,
            scaled_clip,
          ));
        }
        QuadContent::Backdrop {
          glass: Some(surface),
          group,
          ..
        } => {
          let mut tone = |backdrop: &crate::layout::backdrop::BackdropCmd, glass: &crate::layout::glass::GlassCmd| {
            let lightness = match surface.glass.follows {
              crate::layout::glass::GlassFollows::Backdrop => crate::layout::glass_tone::lightness_behind(
                shown_clear,
                &rects,
                #[cfg(feature = "raster")]
                &images,
                backdrop,
                glass,
              ),
              // Light or dark as the app is, whatever is behind.
              crate::layout::glass::GlassFollows::Appearance => Some(f32::from(u8::from(!dark_appearance))),
            };
            let key = surface.keys.first().copied().unwrap_or_default();
            let (dark, turned) = glass_dark_mix(
              &mut glass_tones,
              key,
              lightness,
              dark_appearance,
              glass_now,
              glass_frame,
            );
            glass_inks.extend(surface.keys.iter().map(|key| (*key, dark)));
            if let Some(now_dark) = turned {
              glass_looks.extend(surface.look_handlers.iter().map(|heard| (heard.clone(), now_dark)));
            }
            dark
          };
          if let Some(backdrop) = glass_backdrop(
            order,
            quad,
            surface,
            scale,
            scaled_clip,
            glass_light,
            &mut glasses,
            &mut tone,
          ) {
            backdrops.push(crate::layout::backdrop::BackdropCmd {
              group: *group,
              ..backdrop
            });
          }
        }
        QuadContent::Backdrop {
          blur,
          glass: None,
          group,
        } => {
          let (w, h) = (quad.width * scale, quad.height * scale);
          backdrops.push(crate::layout::backdrop::BackdropCmd {
            order,
            x: quad.x * scale,
            y: quad.y * scale,
            width: w,
            height: h,
            radii: scaled_radii(quad.border_radius, scale, w, h),
            transform: quad.transform.matrix_2x2(),
            transform_origin: quad
              .transform_origin
              .map(|[x, y]| [x * scale, y * scale])
              .unwrap_or([w * 0.5, h * 0.5]),
            clip: scaled_clip,
            // The radius is in the node's own units, like the box.
            sigma: {
              let [a, b, c, d] = quad.transform.matrix_2x2();
              let transform_scale = (a * d - b * c).abs().sqrt();
              let radius = (*blur * transform_scale).min(crate::layout::opacity_layer::MAX_BLUR_RADIUS);
              crate::layout::opacity_layer::blur_sigma(radius) * scale
            },
            opacity: quad.opacity.clamp(0.0, 1.0),
            glass: None,
            reach: 0.0,
            spread: 0.0,
            group: *group,
          });
        }
        QuadContent::None => {}
      }
    }

    quads.clear();
    self.quad_scratch = quads;
    self.has_glass = !glasses.is_empty();
    // A glass that is gone starts again from what is behind it when it comes back.
    glass_tones.retain(|_, tone| tone.frame == glass_frame);
    let glass_turning = glass_tones
      .values()
      .any(|tone| tone.mix != f32::from(u8::from(tone.dark)));
    self.glass_tones = glass_tones;
    for (heard, dark) in glass_looks {
      (heard.0)(dark);
    }
    self.layout_engine.set_glass_tones(glass_inks.into_iter());
    // A glass that is turning to its other look, or springing under a press, is painted again by itself.
    self.glass_tone_change_at = glass_turning
      .then(|| glass_now + GLASS_TONE_FRAME)
      .into_iter()
      .chain(glass_press_change_at)
      .min();
    if let Some(at) = self.glass_tone_change_at {
      self.request_redraw_at(at);
    }

    let mut layers = std::mem::take(&mut self.render_layers);
    crate::layout::opacity_layer::resolve_layers(
      &opacity_groups,
      quad_count,
      [self.viewport_physical.width, self.viewport_physical.height],
      scale,
      &rects,
      &glyphs,
      #[cfg(feature = "raster")]
      &images,
      &mut layers,
    );
    self.opacity_groups = opacity_groups;
    self.schedule_scrollbar_change(scrollbar_change_at);
    #[cfg(feature = "screenshot")]
    {
      sensitive_quads.clear();
      self.sensitive_quads = sensitive_quads;
      self.capture_redactions = capture_redactions;
    }

    #[cfg(feature = "screenshot")]
    let frame_capture = if self
      .render_engine
      .as_ref()
      .is_some_and(|render_engine| render_engine.supports_frame_capture())
    {
      self.take_pending_frame_capture()
    } else {
      self.drop_unsupported_screenshot();
      #[cfg(feature = "devtools")]
      {
        #[cfg(feature = "raster")]
        self.save_pending_devtools_screenshot(
          clear_color,
          &rects,
          &glyphs,
          &images,
          &layers,
          &backdrops,
          &glyph_engine.atlas(),
        );
        #[cfg(not(feature = "raster"))]
        self.save_pending_devtools_screenshot(clear_color, &rects, &glyphs, &layers, &backdrops, &glyph_engine.atlas());
      }
      None
    };

    #[cfg(feature = "devtools")]
    if frame_capture.is_none() {
      push_devtools_overlay(
        &mut rects,
        &mut glyphs,
        &mut glyph_engine,
        devtools_overlay,
        quad_count,
        scale,
        self.viewport_physical,
      );
    }
    #[cfg(feature = "screenshot")]
    let perf_overlay = if frame_capture.is_some() {
      None
    } else {
      self.perf_overlay_enabled.then_some(self.perf_overlay_stats)
    };
    #[cfg(not(feature = "screenshot"))]
    let perf_overlay = self.perf_overlay_enabled.then_some(self.perf_overlay_stats);
    self.push_touch_text_marks(&mut rects, &mut glyphs, quad_count + 21_000, scale);
    self.push_touch_marks(&mut rects, quad_count * 2 + 30_000, scale);
    self.push_autoscroll_mark(&mut rects, quad_count + 19_000, scale);
    push_perf_meter(
      &mut rects,
      &mut glyphs,
      &mut glyph_engine,
      perf_overlay,
      quad_count + 20_000,
      scale,
      self.viewport_physical,
    );

    if let Some(marker) = &glyph_debug_marker {
      for (text, x0, y0, x1, y1, text_order) in &glyph_debug_regions {
        for rect in &rects {
          let covers = rect.order >= *text_order
            && rect.x < *x1
            && rect.x + rect.width > *x0
            && rect.y < *y1
            && rect.y + rect.height > *y0;
          if covers {
            eprintln!(
              "[glyph-debug:{marker}] COVERING RECT over {text:?} (text order {text_order}): order={} at ({}, {}) {}x{} radii={:?} rgba=({}, {}, {}, {})",
              rect.order,
              rect.x,
              rect.y,
              rect.width,
              rect.height,
              rect.radii,
              rect.color.r(),
              rect.color.g(),
              rect.color.b(),
              rect.color.a(),
            );
          }
        }
      }
    }

    let glyph_wall_dur = glyph_wall_start.elapsed();
    let _glyph_dur = profile_elapsed!(_glyph_start);
    #[cfg(feature = "perf_profile")]
    drop(_glyph_phase);
    let _rect_count: usize = profile_value!(rects.len());
    let _glyph_count: usize = profile_value!(glyphs.len());

    let list = RenderList {
      clear_color,
      rects,
      glyphs,
      #[cfg(feature = "raster")]
      images,
      layers,
      backdrops,
      glasses,
      atlas: glyph_engine.atlas(),
    };

    drop(glyph_engine);

    // A recording's screenshot takes a frame no inspector capture takes, as
    // the window shows it, overlays included.
    #[cfg(all(feature = "screenshot", feature = "perf_profile"))]
    let frame_capture = frame_capture.or_else(|| self.profiler_frame_capture());

    let gpu_wall_start = Instant::now();
    let _gpu_start = profile_scope!();
    #[cfg(feature = "perf_profile")]
    let _render_phase = self.profiling.context.phase(crate::app::profiler::Phase::Render);
    let scale_factor = self.scale_factor();
    let transparent = self.window.transparent();
    let Some(render_engine) = &mut self.render_engine else {
      return report;
    };
    render_engine.set_scale_factor(scale_factor);
    render_engine.set_transparent(transparent);
    #[cfg(feature = "canvas")]
    {
      let _canvas_start = profile_scope!();
      #[cfg(feature = "perf_profile")]
      let _canvas_phase = self
        .profiling
        .context
        .phase(crate::app::profiler::Phase::CanvasPreparation);
      render_engine.prepare_canvases(&self.canvas_registry);
      #[cfg(feature = "perf_profile")]
      self.profiling.canvas_preparation(profile_elapsed!(_canvas_start));
    }
    let rendered = {
      #[cfg(feature = "screenshot")]
      {
        render_engine.render_with_capture(&list, window, display, frame_capture)
      }
      #[cfg(not(feature = "screenshot"))]
      {
        render_engine.render(&list, window, display)
      }
    };
    if !rendered {
      self.needs_redraw = true;
      return report;
    }
    // A transparent window whose engine found it cannot present with alpha is drawn again, on its page.
    if list.clear_color.a() == 0 && self.window.transparent() && render_engine.presents_alpha() == Some(false) {
      self.needs_redraw = true;
    }
    // When the backend's present call returned: the CPU side of the present, which is all wgpu and DXGI's Present
    // report. A frame the render thread draws is presented later, and its sample waits for it.
    #[cfg(feature = "perf_profile")]
    if render_engine.draws_later() {
      self.profiling.render_deferred();
    } else {
      self.profiling.presented(Instant::now());
    }
    report.rendered = true;
    if let Some(root) = self.root.as_ref() {
      root.clear_guards();
    }
    let gpu_wall_dur = gpu_wall_start.elapsed();
    let _gpu_dur = profile_elapsed!(_gpu_start);
    #[cfg(feature = "perf_profile")]
    drop(_render_phase);
    let renderer_wants_redraw = render_engine.wants_redraw();

    let (measure_stats, glyph_stats) = {
      let engine = app.shared.glyph_engine.lock();
      (
        (engine.measure_hits, engine.measure_misses),
        (engine.glyph_hits, engine.glyph_misses),
      )
    };
    profile_if! {
      let render_profile = render_engine.last_profile();
      let glyph_engine_profile = app.shared.glyph_engine.lock().profile();
      self.last_profile = FrameProfile {
        layout: _layout_dur,
        layout_recalculated: _layout_recalculated,
        quad_resolve: _quad_dur,
        glyph_rasterize: _glyph_dur,
        gpu_submit: _gpu_dur,
        render: render_profile.unwrap_or_default(),
        render_profile_available: render_profile.is_some(),
        total: profile_elapsed!(_frame_start),
        quad_count,
        rect_count: _rect_count,
        glyph_count: _glyph_count,
        glyph_cache_hits: glyph_stats.0,
        glyph_cache_misses: glyph_stats.1,
        text_measure_cache_hits: measure_stats.0,
        text_measure_cache_misses: measure_stats.1,
        glyph_engine: glyph_engine_profile,
        memory: self.cached_memory_profile(app),
      };
      crate::app::profiler::notify_frame_profile(&self.last_profile);
    }
    if renderer_wants_redraw {
      self.needs_redraw = true;
    }
    log_frame_pass_timeline(
      "full",
      frame_wall_start.elapsed(),
      layout_wall_dur,
      quad_wall_dur,
      glyph_wall_dur,
      gpu_wall_dur,
      report,
      quad_count,
      list.rects.len(),
      list.glyphs.len(),
      measure_stats,
      glyph_stats,
    );
    log_pass_breakdown(
      "full",
      pass_started_at,
      setup,
      initial_cache,
      layout_wall_dur,
      second_cache,
      quad_wall_dur,
      glyph_wall_dur,
      gpu_wall_dur,
      report,
    );

    #[cfg(feature = "raster")]
    let should_cache_render_list = self.should_store_cached_render_list();
    #[cfg(not(feature = "raster"))]
    let should_cache_render_list = false;

    if should_cache_render_list {
      let mut list = list;
      release_atlas_pixels(&mut list);
      self.cached_render_list = Some(CachedRenderList {
        list,
        #[cfg(feature = "raster")]
        image_sources,
        #[cfg(feature = "raster")]
        video_sources,
      });
      self.scheduled_redraw_due = false;
      self.frame_count += 1;
      #[cfg(feature = "devtools")]
      self.sync_devtools();
      return report;
    }

    self.cached_render_list = None;
    let RenderList {
      clear_color: _,
      mut rects,
      mut glyphs,
      #[cfg(feature = "raster")]
      mut images,
      mut layers,
      mut backdrops,
      mut glasses,
      atlas: _,
    } = list;
    rects.clear();
    glyphs.clear();
    layers.clear();
    backdrops.clear();
    glasses.clear();
    self.render_glasses = glasses;
    self.render_rects = rects;
    self.render_glyphs = glyphs;
    self.render_layers = layers;
    self.render_backdrops = backdrops;
    #[cfg(feature = "raster")]
    {
      images.clear();
      self.render_images = images;
    }
    self.scheduled_redraw_due = false;
    self.frame_count += 1;
    #[cfg(feature = "devtools")]
    self.sync_devtools();
    report
  }

  pub fn mouse_move(&mut self, x: f32, y: f32) {
    self.mouse_move_with_meta(x, y, false, false, false, false);
  }

  pub fn mouse_move_with_modifiers(&mut self, x: f32, y: f32, shift: bool, ctrl: bool, alt: bool) {
    self.mouse_move_with_meta(x, y, shift, ctrl, alt, false);
  }

  /// [`mouse_move_with_modifiers`](Self::mouse_move_with_modifiers) with the
  /// Meta key (Cmd on macOS, the Windows key on Windows) too.
  pub fn mouse_move_with_meta(&mut self, x: f32, y: f32, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Pointer);
    // A mouse or a trackpad that moves makes the pointer fine; what a finger or a pen moves as the pointer does not.
    if !self.touch_pointer.down && !self.touch_pointer.mouse_pen {
      self.pointer_input(crate::app::Pointer::Fine);
    }
    self.track_pointer(x, y);
    let active_scrollbar_drag = self.dragging_scroll.is_some();
    self.dispatch_mouse(
      x,
      y,
      MouseButton::Left,
      MouseEventKind::Move,
      MouseModifiers { shift, ctrl, alt, meta },
    );
    if !active_scrollbar_drag {
      self.apply_reactive_updates_after_event();
    }
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  pub fn mouse_leave_window(&mut self) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Pointer);
    self.pointer = None;
    if let Some(left) = self.token_hover.take() {
      left.hover_token_at_point(None);
    }
    if self.end_autoscroll() {
      // The release that follows, if it comes, belongs to the autoscroll.
      self.swallowed_press = Some(MouseButton::Middle);
    }
    self.clear_hover_path();
    self.apply_reactive_updates_after_event();
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  /// Ends a profiled input dispatch with whether it left a frame to draw.
  #[cfg(feature = "perf_profile")]
  fn end_profiled_input(&mut self, input: crate::app::profiler::producer::InputGuard) {
    let wants_frame = self.profiling.capturing() && self.needs_redraw();
    self.profiling.end_input(input, wants_frame);
  }

  /// When the shell received the input event it dispatches next; None for
  /// any other event. Only kept with the `perf_profile` feature, for the
  /// input samples' queue delay and latency.
  #[cfg(feature = "perf_profile")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn stamp_profiled_input(&mut self, received: Option<Instant>) {
    self.profiling.stamp_input(received);
  }

  /// The refresh interval of the display the window is on, as the shell
  /// reads it; profiling times presented frames against it.
  #[cfg(feature = "perf_profile")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn set_profiled_refresh_interval(&mut self, refresh: Duration) {
    self.profiling.set_refresh_interval(Some(refresh));
  }

  pub fn mouse_down(&mut self, x: f32, y: f32, button: MouseButton) {
    self.mouse_down_with_meta(x, y, button, false, false, false, false);
  }

  pub fn mouse_down_with_modifiers(&mut self, x: f32, y: f32, button: MouseButton, shift: bool, ctrl: bool, alt: bool) {
    self.mouse_down_with_meta(x, y, button, shift, ctrl, alt, false);
  }

  /// [`mouse_down_with_modifiers`](Self::mouse_down_with_modifiers) with the
  /// Meta key (Cmd on macOS, the Windows key on Windows) too.
  pub fn mouse_down_with_meta(
    &mut self,
    x: f32,
    y: f32,
    button: MouseButton,
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
  ) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Pointer);
    // A press is where the keys go on from: a row a group of rows waited for is no longer awaited.
    self.pending_row_focus = None;
    self.dispatch_mouse_down(x, y, button, MouseModifiers { shift, ctrl, alt, meta });
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  fn dispatch_mouse_down(&mut self, x: f32, y: f32, button: MouseButton, modifiers: MouseModifiers) {
    self.track_pointer(x, y);
    self.lay_out_rebuilt_for_input();
    self.set_input_modality(self.pointer_modality());
    // A press between Alt and its release makes the release no Alt alone.
    self.alt_alone = false;
    if self.swallowed_press == Some(button) {
      // Its release never arrived (the OS took it); this is a new press.
      self.swallowed_press = None;
    }
    let scale = self.scale_factor();
    if button == MouseButton::Left && self.consume_outside_press(x / scale, y / scale) {
      self.swallowed_press = Some(button);
      self.click_press = None;
      self.click_tracker.take_pending();
      self.apply_reactive_updates_after_event();
      return;
    }
    let position = (x, y);
    let target_ids = self.hit_target_ids_at(x, y);
    let transient_root = self.root.as_ref().and_then(|root| {
      target_ids.iter().copied().find(|target_id| {
        find_node_by_id(root, *target_id).is_some_and(|node| node.has_synthetic_role(SyntheticNodeRole::SelectMenu))
      })
    });

    if button == MouseButton::Left {
      let now = self.press_now();
      if let Some(click_target_id) = self.click_tracker.pending_match_for_targets(
        now,
        position,
        button,
        &target_ids,
        self.double_click_distance.unwrap_or(DOUBLE_CLICK_DISTANCE),
        self.double_click_interval.unwrap_or(DOUBLE_CLICK_INTERVAL),
      ) {
        self.click_press = None;
        self.click_tracker.take_pending();
        // The second press is a press as well: every `on_mouse_up` has its `on_mouse_down`, and what is pressed
        // shows so. Its release clicks nothing, the two presses being the double click; a finger's two being a
        // double tap, told as `on_double_tap`, and no double click.
        self.dispatch_mouse(x, y, button, MouseEventKind::Down, modifiers);
        if !self.touch_pointer.down {
          self.dispatch_mouse_with_click_target(
            x,
            y,
            button,
            MouseEventKind::DoubleClick,
            modifiers,
            Some(click_target_id),
          );
        }
        self.apply_reactive_updates_after_event();
        return;
      }
    }

    let repeat = (button == MouseButton::Left)
      .then(|| self.press_repeat_target(&target_ids))
      .flatten();
    self.click_press = Some(ClickPress {
      position,
      button,
      target_ids,
      transient_root,
    });
    self.dispatch_mouse(x, y, button, MouseEventKind::Down, modifiers);
    // A press that repeats is its own click: its release clicks nothing.
    if let Some(target) = repeat {
      self.click_press = None;
      self.start_press_repeat(target, x, y);
    }
    self.apply_reactive_updates_after_event();
  }

  pub fn mouse_up(&mut self, x: f32, y: f32, button: MouseButton) {
    self.mouse_up_with_meta(x, y, button, false, false, false, false);
  }

  pub fn mouse_up_with_modifiers(&mut self, x: f32, y: f32, button: MouseButton, shift: bool, ctrl: bool, alt: bool) {
    self.mouse_up_with_meta(x, y, button, shift, ctrl, alt, false);
  }

  /// [`mouse_up_with_modifiers`](Self::mouse_up_with_modifiers) with the
  /// Meta key (Cmd on macOS, the Windows key on Windows) too.
  pub fn mouse_up_with_meta(
    &mut self,
    x: f32,
    y: f32,
    button: MouseButton,
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
  ) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Pointer);
    self.dispatch_mouse_up(x, y, button, MouseModifiers { shift, ctrl, alt, meta });
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  fn dispatch_mouse_up(&mut self, x: f32, y: f32, button: MouseButton, modifiers: MouseModifiers) {
    self.track_pointer(x, y);
    self.lay_out_rebuilt_for_input();
    if button == MouseButton::Left {
      self.end_press_repeat();
    }
    if self.swallowed_press == Some(button) {
      self.swallowed_press = None;
      // The pointer now hovers whatever the closed popup exposed.
      self.dispatch_mouse(x, y, button, MouseEventKind::Move, modifiers);
      self.apply_reactive_updates_after_event();
      return;
    }
    let transient_root = self
      .click_press
      .as_ref()
      .filter(|press| press.button == button)
      .and_then(|press| press.transient_root);
    let transient_disappeared =
      transient_root.is_some_and(|target_id| !self.hit_target_ids_at(x, y).contains(&target_id));
    if transient_disappeared {
      // A transient overlay may commit and disappear on press. Keep the
      // remainder of that pointer sequence from falling through to content
      // newly exposed beneath it.
      self.clear_active_path();
      self.needs_redraw = true;
      self.synthesize_click(x, y, button, modifiers);
      // Pointer capture ends with the release. Re-evaluate hover immediately
      // because the stationary pointer is now over the content exposed by
      // the closed overlay.
      self.dispatch_mouse(x, y, button, MouseEventKind::Move, modifiers);
      self.apply_reactive_updates_after_event();
      return;
    }
    self.dispatch_mouse(x, y, button, MouseEventKind::Up, modifiers);
    // What a release's handlers rendered again (a bar over a selection drawn anew) is laid out before the click is
    // told: a text input built again has no layout of its text to find a link or a picture in until then.
    self.lay_out_rebuilt_for_input();
    self.synthesize_click(x, y, button, modifiers);
    // The mouse's side buttons go back and forward on their release, from what is under the pointer. In a browser
    // they are the browser's, and its move comes back as the command through the router that follows the address.
    if let Some(command) = crate::app::events::NavigationCommand::of_button(button)
      && !cfg!(target_arch = "wasm32")
    {
      let scale = self.scale_factor();
      self.dispatch_navigation(
        command,
        crate::app::events::NavigationSource::Mouse,
        &crate::app::window::NavigationOrigin::Point(x / scale, y / scale),
      );
      self.apply_reactive_updates_after_event();
    }
  }

  /// Ends a press the OS took over, for example to run a native window move or resize loop.
  ///
  /// Such a loop consumes the release, so the shell calls this once the loop owns the button. The
  /// release takes the normal mouse-up path, clearing active styles, scrollbar, slider, and text
  /// selection drags, but produces no click: the press moved the window, it did not press the element.
  /// An `on_drag_*` session ends as a miss without reaching a drop target. Does nothing unless
  /// `button` is held.
  pub fn mouse_press_taken_by_os(&mut self, x: f32, y: f32, button: MouseButton) {
    if button == MouseButton::Middle && self.end_autoscroll() {
      self.apply_reactive_updates_after_event();
      return;
    }
    let pressed = self.click_press.as_ref().is_some_and(|press| press.button == button)
      || self.active_drag.as_ref().is_some_and(|drag| drag.button == button)
      || self.dragging_scroll.is_some()
      || self.dragging_slider.is_some()
      || self.dragging_text_selection.is_some();
    if button == MouseButton::Left {
      self.end_press_repeat();
    }
    if !pressed {
      return;
    }

    self.click_press = None;
    if self.active_drag.as_ref().is_some_and(|drag| drag.button == button) {
      let drag = self.active_drag.take().unwrap();
      let scale = self.scale_factor();
      let event = drag.event(x / scale, y / scale, Some(DropResult::Missed), self.viewport_logical());
      for handler in drag.on_end {
        handler.call(&event);
      }
    }
    self.dispatch_mouse(x, y, button, MouseEventKind::Up, MouseModifiers::default());
    self.clear_active_path();
    // Drags that end on release arm a suppression for the click that release would produce. There
    // is no such click here, so the suppression would swallow the next real one instead.
    self.suppressed_click = None;
    self.needs_redraw = true;
    self.apply_reactive_updates_after_event();
  }

  fn synthesize_click(&mut self, x: f32, y: f32, button: MouseButton, modifiers: MouseModifiers) {
    let now = Instant::now();
    // A click held back for a double click, and its second, are timed as the presses are: on the press clock.
    let press_now = self.press_now();
    let position = (x, y);

    // Drag handlers record suppression after dispatch converts pointer coordinates to logical units.
    let scale = self.scale_factor();
    let logical_position = (x / scale, y / scale);
    if self.should_suppress_click(now, logical_position, button) {
      self.click_press = None;
      self.click_tracker.take_pending();
      self.apply_reactive_updates_after_event();
      return;
    }

    let Some(click_target) = self.take_matching_click_press(position, button) else {
      self.apply_reactive_updates_after_event();
      return;
    };

    // A finger's or a pen's click: held back only where a double tap is listened for, and its second no double
    // click (on a phone a double tap zooms).
    let touch = self.touch_pointer.down;
    if button == MouseButton::Left
      && let ClickDispatchTarget::Node(click_target_id) = click_target
      && self.click_tracker.pending_matches(
        press_now,
        position,
        button,
        click_target_id,
        self.double_click_distance.unwrap_or(DOUBLE_CLICK_DISTANCE),
        self.double_click_interval.unwrap_or(DOUBLE_CLICK_INTERVAL),
      )
    {
      self.click_tracker.take_pending();
      // The second of a finger's two taps was told as `on_double_tap`: neither tap clicks.
      if !touch {
        self.dispatch_mouse_with_click_target(
          x,
          y,
          button,
          MouseEventKind::DoubleClick,
          modifiers,
          Some(click_target_id),
        );
      }
      self.apply_reactive_updates_after_event();
      return;
    }

    self.flush_pending_click();

    match click_target {
      ClickDispatchTarget::Node(click_target_id)
        if button == MouseButton::Left
          && if touch {
            self.click_target_has_double_tap_handler(click_target_id)
          } else {
            self.click_target_has_dblclick_handler(click_target_id)
          } =>
      {
        self.click_tracker.set_pending(
          press_now,
          position,
          button,
          modifiers,
          click_target_id,
          self.pointer_kind_now(),
        );
        self.needs_redraw = true;
      }
      ClickDispatchTarget::Node(click_target_id) => {
        self.dispatch_mouse_with_click_target(x, y, button, MouseEventKind::Click, modifiers, Some(click_target_id));
        self.apply_reactive_updates_after_event();
      }
      ClickDispatchTarget::CurrentHit => {
        self.dispatch_mouse_with_click_target(x, y, button, MouseEventKind::Click, modifiers, None);
        self.apply_reactive_updates_after_event();
      }
    }
  }

  /// A wheel or swipe event at a point, in physical pixels, with a delta in logical pixels: of a touchpad, a
  /// precise wheel or a finger. The scroll containers under the point move by it at once. A mouse's notches
  /// go to [`wheel`](Self::wheel), which animates them; a scroll it left on its way in a container this
  /// scrolls stops, and the content moves from where it is drawn.
  pub fn scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32, phase: ScrollPhase) {
    self.scroll_with_meta(x, y, delta_x, delta_y, phase, false, false, false, false);
  }

  /// [`scroll`](Self::scroll) with the keys held as it came, which its [`ScrollEvent`] tells: a touchpad's
  /// pinch on Windows is its travel with Ctrl held.
  #[allow(clippy::too_many_arguments)]
  pub fn scroll_with_meta(
    &mut self,
    x: f32,
    y: f32,
    delta_x: f32,
    delta_y: f32,
    phase: ScrollPhase,
    shift: bool,
    ctrl: bool,
    alt: bool,
    meta: bool,
  ) {
    let input = ScrollInput {
      animated: false,
      notched: false,
      modifiers: MouseModifiers { shift, ctrl, alt, meta },
      source: ScrollSource::Wheel,
    };
    self.scroll_event(x, y, delta_x, delta_y, phase, input);
  }

  /// [`scroll`](Self::scroll), or with `how.animated` [`wheel`](Self::wheel).
  fn scroll_event(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32, phase: ScrollPhase, how: ScrollInput) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Scroll);
    // A wheel turns under a pointer, which is then there. A finger's scroll comes from where the finger
    // landed, and the finger goes with what it moves: no pointer is left there to hover what comes under it.
    if !self.touch_scroll_latched {
      self.track_pointer(x, y);
    }
    self.lay_out_rebuilt_for_input();
    let horizontal_taken = self.dispatch_scroll(x, y, delta_x, delta_y, phase, how);
    let scale = self.scale_factor();
    self.recognize_history_swipe(
      (x / scale, y / scale),
      (delta_x / scale, delta_y / scale),
      phase,
      horizontal_taken,
    );
    self.apply_reactive_updates_after_event();
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  pub fn key_down(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool) {
    self.key_down_with_meta(key, code, shift, ctrl, alt, false);
  }

  pub fn key_down_with_meta(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Keyboard);
    self.dispatch_key_down(key, code, shift, ctrl, alt, meta);
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  fn dispatch_key_down(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    if !ime::is_input_methods(&key)
      && self.dispatch_captured_key(true, &key, &code, shift, ctrl, alt, meta, self.is_composing())
    {
      return;
    }
    if (key == "Escape" || code == "Escape") && self.end_autoscroll() {
      // Esc ends the autoscroll and does nothing else; the release that
      // follows clicks nothing.
      self.swallowed_press = Some(MouseButton::Middle);
      self.apply_reactive_updates_after_event();
      return;
    }
    self.note_key_press_modality(&key, ctrl, alt, meta);
    self.note_alt_press(&key, ctrl, meta);
    // Keys never reach a node that was dropped since it took focus.
    {
      crate::app::profile_support::frame_section!("ul:blur_dropped");
      self.blur_focus_in_dropped_child();
    }
    // The input method takes the keys it reports as `Process` (on Windows,
    // the Enter that confirms a composition included): no handler or default
    // sees them. Other presses arrive as usual, marked while composing.
    if self.withhold_composition_key_down(&key, &code) {
      self.apply_reactive_updates_after_event();
      return;
    }
    let control = EventControl::new();
    let mut evt = KeyboardEvent {
      key: key.clone(),
      code: code.clone(),
      shift,
      ctrl,
      alt,
      meta,
      target_id: NodeId::UNASSIGNED,
      text_input_focused: self.text_input_focused(),
      composing: self.is_composing(),
      focus_within: false,
      direction: crate::layout::Direction::Ltr,
      focus_takes_enter: self.focus_takes_enter(),
      control,
    };
    if let Some(root) = &self.root {
      keys_first::fire_key(root, &mut evt, self.focused_path.as_deref(), keys_first::KeyPhase::Down);
    }
    // A handler that asked for an element of its group by its key has it focused after the render the key causes.
    let keyed_focus = evt
      .control
      .take_focus_key()
      .and_then(|key| Some((self.focus_group_around_focus()?, key)));
    // An Enter the input method passes on during a composition reaches
    // handlers marked `composing`, but no default acts on it (form submit,
    // button or select activation, newline, blur): it belongs to the
    // composition, as the web's `isComposing` Enter does.
    let composing_enter = evt.composing && matches!((key.as_str(), code.as_str()), ("Enter", _) | (_, "Enter"));
    if !evt.default_prevented() && !composing_enter {
      let click_modifiers = MouseModifiers { shift, ctrl, alt, meta };
      let select_key = select_menu::SelectKey {
        key: &key,
        code: &code,
        alt,
        ctrl,
        meta,
      };
      // A command of editing first (undo, redo, cut, copy, paste, select all), on the focused element and out from
      // it (`runtime/edit.rs`): a key that is one is no other key, whether or not something took it.
      let edit = evt.edit_command();
      // Then going back or forward (`runtime/navigation.rs`), from the focused element: Alt+← in a text input too,
      // which moves by a word with Ctrl. A key that is one is no other key either.
      let navigation = edit.is_none().then(|| evt.navigation_command()).flatten();
      let handled = if let Some(command) = edit {
        self.dispatch_edit(command, Some(&evt), false)
      } else if let Some(command) = navigation {
        self.dispatch_navigation(
          command,
          crate::app::events::NavigationSource::Key,
          &crate::app::window::NavigationOrigin::Focus,
        );
        true
      } else if self.dispatch_select_key(select_key) {
        true
      } else if matches!((key.as_str(), code.as_str()), ("Tab", _) | (_, "Tab")) {
        self.focus_tab(shift)
      } else if (!ctrl || matches!(key.as_str(), "Home" | "End"))
        && !alt
        && !meta
        && (self.focus_group_key(&key, click_modifiers) || (!ctrl && self.focus_group_typeahead(&key)))
      {
        true
      } else if !ctrl && !meta && self.menu_row_key(&key, alt, click_modifiers) {
        true
      } else if !ctrl && !alt && !meta && self.scroll_focused_container(&key, &code, shift) {
        true
      } else if matches!(
        (key.as_str(), code.as_str()),
        ("Enter" | " ", _) | (_, "Enter" | "Space")
      ) && (self.activate_focused_button(click_modifiers)
        || matches!((key.as_str(), code.as_str()), ("Enter", _) | (_, "Enter"))
          && self.follows_focused_link(click_modifiers))
      {
        true
      } else {
        matches!((key.as_str(), code.as_str()), ("Enter", _) | (_, "Enter")) && {
          #[cfg(feature = "form")]
          {
            self.submit_focused_single_line_text_input()
          }
          #[cfg(not(feature = "form"))]
          {
            false
          }
        }
      };

      if handled || self.dismiss_top_overlay_on_escape(&key, &code) {
        self.needs_redraw = true;
      } else if edit.is_none() && navigation.is_none() {
        let blurred_text_input = self.blur_focused_text_input_on_key(&key, &code);
        let cleared_text_selection = self.clear_selectable_text_selection_on_key(&key, &code);
        if blurred_text_input || cleared_text_selection || self.dispatch_text_input(&evt) {
          self.needs_redraw = true;
        }
      }
    }
    self.apply_reactive_updates_after_event();
    if let Some((group, key)) = keyed_focus {
      self.focus_keyed_in_group(group, &key, true);
    }
  }

  pub fn key_up(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool) {
    self.key_up_with_meta(key, code, shift, ctrl, alt, false);
  }

  pub fn key_up_with_meta(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    #[cfg(feature = "perf_profile")]
    let input = self.profiling.input(crate::app::profiler::InputKind::Keyboard);
    self.dispatch_key_up(key, code, shift, ctrl, alt, meta);
    #[cfg(feature = "perf_profile")]
    self.end_profiled_input(input);
  }

  fn dispatch_key_up(&mut self, key: String, code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    let composing = self.is_composition_key_up(&key, &code);
    if self.dispatch_captured_key(false, &key, &code, shift, ctrl, alt, meta, composing) {
      return;
    }
    let mut evt = KeyboardEvent {
      key,
      code,
      shift,
      ctrl,
      alt,
      meta,
      target_id: NodeId::UNASSIGNED,
      text_input_focused: self.text_input_focused(),
      composing,
      focus_within: false,
      direction: crate::layout::Direction::Ltr,
      focus_takes_enter: self.focus_takes_enter(),
      control: EventControl::new(),
    };
    let root = match &self.root {
      Some(r) => r,
      None => return,
    };
    keys_first::fire_key(root, &mut evt, self.focused_path.as_deref(), keys_first::KeyPhase::Up);
    // Alt let go with nothing pressed while it was down goes to a row of menus, unless a handler took it.
    if evt.key == "Alt" && std::mem::take(&mut self.alt_alone) && !evt.default_prevented() && self.menu_row_alt() {
      self.needs_redraw = true;
    }
    self.apply_reactive_updates_after_event();
  }

  fn dismiss_top_overlay_on_escape(&mut self, key: &str, code: &str) -> bool {
    if !matches!(key, "Escape") && code != "Escape" {
      return false;
    }

    let Some(entry) = self
      .overlay_dismiss_entries
      .iter()
      .rev()
      .find(|entry| entry.dismiss_on_escape)
    else {
      return false;
    };

    entry.open.set(false);
    if let Some(on_dismiss) = entry.on_dismiss.clone() {
      on_dismiss();
    }
    true
  }

  fn clear_selectable_text_selection_on_key(&mut self, key: &str, code: &str) -> bool {
    if !matches!(key, "Escape") && code != "Escape" {
      return false;
    }

    let Some(root) = &self.root else {
      return false;
    };
    self.selectable_text_anchor = None;
    clear_selectable_text_selections(root)
  }

  /// Tab / Shift+Tab: moves focus to the next stop in the current Tab scope
  /// (see [`tab_navigation`]) and scrolls it into view.
  /// An arrow key, Home or End while the focus is on something in a focus group
  /// ([`crate::node::FocusGroup`]): the focus moves to the next thing in the group, and that is pressed if
  /// the group's choice follows its focus. `false` when the key is not the group's, the focus is in no
  /// group, or it is on a control that takes the arrow keys itself.
  fn focus_group_key(&mut self, key: &str, modifiers: MouseModifiers) -> bool {
    // While a group of rows waits for the row it stepped to, the keys go on from that row: see `nested_focus`.
    if let Some(handled) = self.pending_rows_key(key, modifiers) {
      return handled;
    }
    let (Some(focused), Some(path)) = (self.focused_node, self.focused_path.clone()) else {
      return false;
    };
    let Some(root) = &self.root else {
      return false;
    };
    // The innermost group around the focused node that takes this key. What is in a group of no keys is in
    // no group around that one either.
    let mut found = None;
    // Ctrl+Home and Ctrl+End are a group of rows' own, where one is around a stop of a row of several stops: the
    // first stop of the first row and the last of the last, past the group of the row's own stops.
    let ends = modifiers.ctrl && matches!(key, "Home" | "End");
    let mut rows_found = None;
    let mut node = root;
    for &index in &path {
      if node.focus_group_value().is_some_and(|group| group.is_none()) {
        found = None;
        rows_found = None;
      }
      if let Some((group, step)) = node
        .focus_group_value()
        .and_then(|group| Some((group, group.step(key, node.layout_cache.laid_out_in())?)))
        // PageUp and PageDown are a group's only where it pages or steps over rows of its own.
        .filter(|(group, step)| {
          !step.is_page() || group.pages || node.focus_branch().is_some_and(|branch| branch.rows.is_some())
        })
      {
        found = Some((node, group, step));
        if ends && node.focus_branch().is_some_and(|branch| branch.rows.is_some()) {
          rows_found = found;
        }
      }
      let Some(child) = node.children().get(index) else {
        return false;
      };
      node = child;
    }
    // A text input moves its caret with these keys, a slider its value, a select its choice.
    if matches!(
      node.node_kind(),
      NodeKind::TextInput { .. } | NodeKind::Slider { .. } | NodeKind::Select { .. }
    ) {
      return false;
    }
    let column = node.focus_branch().and_then(|branch| branch.column);
    // Ctrl+Home and Ctrl+End are a grid's alone: elsewhere they are left to what else takes them.
    if modifiers.ctrl && column.is_none() {
      return false;
    }
    let found = match rows_found {
      Some(rows) if column.is_some() => Some(rows),
      _ => found,
    };
    let Some((group_node, group, step)) = found else {
      return false;
    };
    // A group of rows a list builds only in part steps over its rows: see `nested_focus`.
    if let Some(rows) = group_node.focus_branch().and_then(|branch| branch.rows.clone())
      && let Some(row) = node.focus_branch().and_then(|branch| branch.row)
    {
      let group_id = group_node.node_id();
      let aim = match (column, step) {
        (Some(_), crate::node::FocusStep::First) if ends => nested_focus::ColumnAim::First,
        (Some(_), crate::node::FocusStep::Last) if ends => nested_focus::ColumnAim::Last,
        (Some(column), _) => nested_focus::ColumnAim::Same(column),
        (None, _) => nested_focus::ColumnAim::First,
      };
      return self.focus_rows_key(group_id, rows, group, row, step, modifiers, aim);
    }
    // Right, Left and `*` in a nested group open, close and climb: see `nested_focus`.
    if step.is_nested() {
      let group_id = group_node.node_id();
      return self.focus_group_branch_key(group_id, focused, step);
    }
    let stops = tab_navigation::group_stops(group_node, &self.dropped_nodes);
    let Some(current) = stops.iter().position(|stop| stop.input_id == focused) else {
      return false;
    };
    let last = stops.len() - 1;
    let next = match step {
      crate::node::FocusStep::First => 0,
      crate::node::FocusStep::Last => last,
      crate::node::FocusStep::Back if current > 0 => current - 1,
      crate::node::FocusStep::Back if group.wrap => last,
      crate::node::FocusStep::On if current < last => current + 1,
      crate::node::FocusStep::On if group.wrap => 0,
      // A page back or on: see `page_focus`.
      crate::node::FocusStep::PageBack => self.focus_group_page(&stops, current, false),
      crate::node::FocusStep::PageOn => self.focus_group_page(&stops, current, true),
      crate::node::FocusStep::Back
      | crate::node::FocusStep::On
      | crate::node::FocusStep::Open
      | crate::node::FocusStep::Close
      | crate::node::FocusStep::OpenSiblings => current,
    };
    // The key is the group's even where it moves nothing: at an end of a group that does not wrap.
    if next != current {
      let target = stops[next];
      self.set_input_modality(focus_visible::InputModality::Keyboard);
      self.focus_node(target);
      self.scroll_focused_into_view();
      // A move with Shift in a group that extends with it presses what it moved to with Shift: a range.
      if group.activate || (group.shift_extends && modifiers.shift) {
        self.activate_focused_button(modifiers);
      }
      // In a group the focus follows the pointer in, what the keys moved to is the one item that is lit: the
      // element under a pointer that holds still is not hovered until the pointer moves.
      if group.follow_pointer {
        self.clear_hover_path();
        self.hover_held_by_keys = true;
      }
    }
    true
  }

  fn focus_tab(&mut self, reverse: bool) -> bool {
    // Tab is where the keys go on from: a row a group of rows waited for is no longer awaited.
    self.pending_row_focus = None;
    self.set_input_modality(focus_visible::InputModality::Keyboard);
    // A range's thumbs are a stop of Tab each: Tab goes from its low thumb to its high one before it leaves.
    if let Some(state) = self.focused_node.and_then(|id| self.current_slider_state(id))
      && state.tab_within(reverse)
    {
      return true;
    }
    let Some(root) = &self.root else {
      return false;
    };
    let focused = self.focused_node.zip(self.focused_path.as_deref());
    let start = self
      .focus_start
      .as_ref()
      .filter(|_| focused.is_none())
      .map(|start| start.point(root, &self.dropped_nodes));
    let moved = self.focus_moving_layers();
    let trap = self.tab_trap();
    match tab_navigation::tab_move(root, &self.dropped_nodes, &moved, trap, focused, start, reverse) {
      tab_navigation::TabMove::Focus(target) => {
        if let Some(state) = self.current_slider_state(target.input_id) {
          state.enter_by_tab(reverse);
        }
        self.focus_node(target);
        self.scroll_focused_into_view();
        true
      }
      tab_navigation::TabMove::Stay => true,
      tab_navigation::TabMove::Unhandled => false,
    }
  }

  /// Moves the focus on to the next stop of Tab after where it is or was, or to the one before where nothing
  /// follows: what `FocusHandle::focus_onward` asks.
  fn focus_onward(&mut self) {
    let target = {
      let Some(root) = &self.root else {
        return;
      };
      let focused = self.focused_node.zip(self.focused_path.as_deref());
      let start = self
        .focus_start
        .as_ref()
        .filter(|_| focused.is_none())
        .map(|start| start.point(root, &self.dropped_nodes));
      let moved = self.focus_moving_layers();
      tab_navigation::onward_stop(root, &self.dropped_nodes, &moved, focused, start)
    };
    if let Some(target) = target {
      self.focus_node(target);
      self.scroll_focused_into_view();
    }
  }

  /// Moves focus off a node its Row/Column dropped to make room
  /// (`ShrinkLimit::Drop`): a dropped node is not drawn, so it must not keep
  /// taking keys.
  /// Writes the disabled state of a live element that was just disabled or enabled, and of everything in it.
  fn sync_disabled_under(&self, id: NodeId) {
    let Some(root) = &self.root else {
      return;
    };
    let Some(path) = find_path_by_id(root, id) else {
      return;
    };
    let Some(node) = find_node_by_path(root, &path) else {
      return;
    };
    let inherited = path
      .split_last()
      .is_some_and(|(_, parents)| tab_navigation::path_is_disabled(root, parents));
    node.sync_disabled_tree(inherited);
  }

  /// Whether the node, or an element it is in, is disabled.
  fn is_node_disabled(&self, id: NodeId) -> bool {
    let Some(root) = &self.root else {
      return false;
    };
    find_path_by_id(root, id).is_some_and(|path| tab_navigation::path_is_disabled(root, &path))
  }

  fn blur_focus_in_dropped_child(&mut self) {
    let (Some(root), Some(path)) = (&self.root, &self.focused_path) else {
      return;
    };
    if tab_navigation::path_is_dropped(root, &self.dropped_nodes, path) {
      self.blur_focus();
      return;
    }
    // Nor does a disabled element keep the focus it had. In a focus group the focus stays in the group: on
    // the element before the one that was disabled, or the one after it. Next pressed onto the last page
    // disables itself, and the keyboard is still in the pagination.
    // Nor does an inert one: its focus goes where that of an element taken out of the tree goes, to the stop of its
    // group that takes its place, or to nothing.
    let inert = tab_navigation::path_is_inert(root, path);
    if !inert && !tab_navigation::path_is_disabled(root, path) {
      return;
    }
    let mut group = None;
    let mut node = root;
    // A group inside an inert element is inert with it.
    let mut in_inert = false;
    for &index in path {
      in_inert |= node.is_inert();
      match node.focus_group_value() {
        Some(held) if held.is_none() => group = None,
        Some(_) if !node.is_disabled() && !in_inert => group = Some(node),
        _ => {}
      }
      let Some(child) = node.children().get(index) else {
        break;
      };
      node = child;
    }
    let near = group.and_then(|group| {
      let (stops, before) = tab_navigation::group_stops_around(group, &self.dropped_nodes, self.focused_node);
      let before = before?;
      if inert {
        return stops.get(before).or(stops.last()).copied();
      }
      before
        .checked_sub(1)
        .and_then(|index| stops.get(index))
        .or_else(|| stops.get(before))
        .copied()
    });
    match near {
      Some(target) => self.focus_node(target),
      None => {
        self.blur_focus();
      }
    }
  }

  fn scroll_focused_into_view(&mut self) {
    let (Some(root), Some(layout), Some(focused)) = (&self.root, &self.last_layout, self.focused_node) else {
      return;
    };
    if scroll_into_view::scroll_into_view(root, layout, focused) {
      self.needs_redraw = true;
    }
  }

  #[cfg(feature = "form")]
  fn submit_focused_single_line_text_input(&mut self) -> bool {
    let Some(focused) = self.focused_node else {
      return false;
    };
    let is_single_line = {
      let Some(root) = &self.root else {
        return false;
      };
      let node = self
        .focused_path
        .as_deref()
        .and_then(|path| find_node_by_path(root, path))
        .or_else(|| find_node_by_id(root, focused));
      matches!(node.map(Node::node_kind), Some(NodeKind::TextInput { state, .. }) if state.overflow() != TextInputOverflow::Multiline)
    };
    is_single_line && self.submit_nearest_form_for_node_id(focused)
  }

  /// Enter on a focused paragraph link follows it.
  fn follows_focused_link(&mut self, modifiers: MouseModifiers) -> bool {
    #[cfg(feature = "markdown")]
    {
      self.activate_focused_link(modifiers)
    }
    #[cfg(not(feature = "markdown"))]
    {
      let _ = modifiers;
      false
    }
  }

  fn activate_focused_button(&mut self, modifiers: MouseModifiers) -> bool {
    let Some(focused) = self.focused_node else {
      return false;
    };
    let (_kind, click, focuses) = {
      let Some(root) = &self.root else {
        return false;
      };
      let node = self
        .focused_path
        .as_deref()
        .and_then(|path| find_node_by_path(root, path))
        .or_else(|| find_node_by_id(root, focused));
      let Some(node) = node else {
        return false;
      };
      let Some(kind) = node.button_kind_value() else {
        return false;
      };
      (kind, node.events.on_click.clone(), node.events.focuses.clone())
    };

    let event = modifiers.keyboard_click(focused);
    // As a click of the pointer does: a handler that stops the event at once is the last one called.
    for handler in click {
      handler.call(&event);
      if event.immediate_propagation_stopped() {
        break;
      }
    }
    // A button that names another element (`focuses`) gives the focus on when the keyboard presses it, as a click does.
    if let Some(target) = focuses
      && let Some(ctx) = &self.root_ctx
    {
      ctx.focus(&target);
    }

    // A handler that took the press for itself (`prevent_default`, as a press asked for aside does) submits nothing.
    #[cfg(feature = "form")]
    if _kind == ButtonKind::Submit && !event.default_prevented() {
      self.submit_nearest_form_for_node_id(focused);
    }
    true
  }

  #[cfg(feature = "form")]
  fn submit_nearest_form_for_node_id(&mut self, node_id: NodeId) -> bool {
    let submission = {
      let Some(root) = &self.root else {
        return false;
      };
      let Some(path) = find_path_by_id(root, node_id) else {
        return false;
      };
      nearest_form_submission(root, &path)
    };
    let Some((handler, data)) = submission else {
      return false;
    };
    handler(data);
    true
  }

  #[cfg(feature = "canvas")]
  pub fn set_canvas_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
    self.window.set_waker(std::sync::Arc::new(waker));
  }

  fn has_dirty_canvas(&self) -> bool {
    #[cfg(feature = "canvas")]
    {
      self.canvas_registry.iter().any(crate::canvas::CanvasHandle::dirty)
    }
    #[cfg(not(feature = "canvas"))]
    {
      false
    }
  }

  pub fn needs_redraw(&self) -> bool {
    self.needs_redraw
      || self.render_engine.as_ref().is_some_and(|engine| engine.redraw_pending())
      || self.window.has_requests()
      || !self.pending_scroll_into_view.is_empty()
      || self.has_dirty_canvas()
      || self.click_tracker.has_pending()
      || self
        .root_ctx
        .as_ref()
        .is_some_and(|ctx| ctx.any_dirty() || ctx.has_element_request())
      || self.root.as_ref().is_some_and(has_dirty_element_ref_recursive)
      // A `ScrollState` can be written with no input of the tree's own behind it: by an event handler that
      // prevented the built-in scroll, or by code outside any event.
      || self.root.as_ref().is_some_and(has_pending_scroll_recursive)
  }

  fn collect_pass_reasons(&self, theme_version: u64, caret_mode: CaretMode) -> PassReasons {
    let root = self.root.as_ref();
    let root_ctx = self.root_ctx.as_ref();

    PassReasons {
      redraw_requested: (self.needs_redraw && !self.scheduled_redraw_due) || self.has_dirty_canvas(),
      scheduled_redraw: self.scheduled_redraw_due,
      timer_active: root_ctx.is_some_and(Ctx::has_active_timers),
      future_active: root_ctx.is_some_and(Ctx::has_active_futures),
      timeline_active: self.has_active_timeline(),
      continuous_redraw_image: self.has_continuous_redraw_image(),
      perf_overlay: self.perf_overlay_enabled,
      pending_click: self.click_tracker.has_pending(),
      input_interaction: self.has_active_input_interaction(),
      text_input_caret: self.has_focused_blinking_text_input(caret_mode),
      theme_changed: self.last_theme_version != theme_version || self.layout_engine.surroundings_changed(),
      component_dirty: root_ctx.is_some_and(|ctx| ctx.any_dirty() || ctx.has_element_request()),
      element_ref_dirty: root.is_some_and(has_dirty_element_ref_recursive),
      layout_dirty: root.is_some_and(has_pending_layout_dirty_recursive),
      ..PassReasons::default()
    }
  }

  /// The cursor the window shows: that of what is under the pointer, or, while an `on_drag_*` session holds
  /// the pointer, the one it had where the drag began, over whatever the pointer crosses and outside the
  /// window too.
  pub fn cursor(&self) -> CursorIcon {
    match &self.active_drag {
      Some(drag) => drag.cursor,
      None => self.cursor,
    }
  }

  pub fn clear_needs_redraw(&mut self) {
    self.needs_redraw = false;
    self.pending_pass_reasons = PassReasons::default();
  }

  fn flush_due_pending_click(&mut self, now: Instant) {
    if self
      .click_tracker
      .pending_is_due(now, self.double_click_interval.unwrap_or(DOUBLE_CLICK_INTERVAL))
    {
      self.flush_pending_click();
    } else if self.click_tracker.has_pending() {
      self.needs_redraw = true;
    }
  }

  fn flush_pending_click(&mut self) {
    let Some(click) = self.click_tracker.take_pending() else {
      return;
    };

    // A pass or the next click runs it, outside the delivery of its input:
    // its handlers see the source of that input, so an MCP click stays
    // synthetic input.
    self.touch_pointer.replaying = Some(click.kind);
    with_input_source(click.source, || {
      self.dispatch_mouse_with_click_target(
        click.position.0,
        click.position.1,
        click.button,
        MouseEventKind::Click,
        click.modifiers,
        Some(click.target_id),
      );
      // The click hovered what was under it where it was made; the hover
      // belongs where the pointer is now, if it is still in the window.
      if self.pointer.is_some() {
        self.refresh_hover_at_pointer();
      } else {
        self.clear_hover_path();
      }
      self.apply_reactive_updates_after_event();
    });
    self.touch_pointer.replaying = None;
  }

  /// Whether the element a finger clicks, or one it is in, listens for a double tap: its click waits for one.
  fn click_target_has_double_tap_handler(&mut self, target_id: NodeId) -> bool {
    self.rebuild_if_dirty();
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    let Some(path) = find_path_by_id(root, target_id) else {
      return false;
    };
    (0..=path.len())
      .rev()
      .any(|depth| find_node_by_path(root, &path[..depth]).is_some_and(|node| !node.events.on_double_tap.is_empty()))
  }

  fn click_target_has_dblclick_handler(&mut self, target_id: NodeId) -> bool {
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    let Some(path) = find_path_by_id(root, target_id) else {
      return false;
    };

    (0..=path.len())
      .rev()
      .any(|depth| find_node_by_path(root, &path[..depth]).is_some_and(|node| !node.events.on_dblclick.is_empty()))
  }

  fn take_matching_click_press(&mut self, position: (f32, f32), button: MouseButton) -> Option<ClickDispatchTarget> {
    let press = self.click_press.take()?;

    if press.button != button {
      return None;
    }

    let release_target_ids = self.hit_target_ids_at(position.0, position.1);
    if press
      .transient_root
      .is_some_and(|target_id| !release_target_ids.contains(&target_id))
    {
      return None;
    }
    for (press_index, target_id) in press.target_ids.iter().copied().enumerate() {
      let Some(release_index) = release_target_ids
        .iter()
        .position(|release_id| *release_id == target_id)
      else {
        continue;
      };

      if press_index > 0
        && release_index > 0
        && distance_squared(press.position, position) <= DOUBLE_CLICK_DISTANCE * DOUBLE_CLICK_DISTANCE
      {
        return Some(ClickDispatchTarget::CurrentHit);
      }

      return Some(ClickDispatchTarget::Node(target_id));
    }

    if press.target_ids.is_empty()
      && release_target_ids.is_empty()
      && distance_squared(press.position, position) <= DOUBLE_CLICK_DISTANCE * DOUBLE_CLICK_DISTANCE
    {
      return Some(ClickDispatchTarget::CurrentHit);
    }

    None
  }

  fn hit_target_ids_at(&mut self, x: f32, y: f32) -> Vec<NodeId> {
    let scale = self.scale_factor();
    let lx = x / scale;
    let ly = y / scale;

    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }

    let root = match &self.root {
      Some(r) => r,
      None => return Vec::new(),
    };
    let result = match &self.last_layout {
      Some(r) => r,
      None => return Vec::new(),
    };

    let mut hits = Vec::new();
    hit_test_tree(root, result, 0.0, 0.0, lx, ly, &self.layout_engine.radii(), &mut hits);
    if take_disabled_hit(&mut hits).is_some() {
      return Vec::new();
    }
    trim_hits_to_scrollbar(&mut hits, lx, ly);
    hits.into_iter().map(|(node, _)| node.node_id()).collect()
  }

  fn suppress_click(&mut self, position: (f32, f32), button: MouseButton) {
    self.suppressed_click = Some(SuppressedClick {
      time: Instant::now(),
      position,
      button,
    });
  }

  fn should_suppress_click(&mut self, now: Instant, position: (f32, f32), button: MouseButton) -> bool {
    let Some(suppressed) = self.suppressed_click else {
      return false;
    };

    self.suppressed_click = None;

    now.duration_since(suppressed.time) <= SUPPRESSED_CLICK_INTERVAL
      && suppressed.button == button
      && distance_squared(suppressed.position, position) <= SUPPRESSED_CLICK_DISTANCE * SUPPRESSED_CLICK_DISTANCE
  }

  fn dispatch_mouse(&mut self, x: f32, y: f32, button: MouseButton, kind: MouseEventKind, modifiers: MouseModifiers) {
    self.dispatch_mouse_with_click_target(x, y, button, kind, modifiers, None);
  }

  fn dispatch_mouse_with_click_target(
    &mut self,
    x: f32,
    y: f32,
    button: MouseButton,
    kind: MouseEventKind,
    modifiers: MouseModifiers,
    click_target: Option<NodeId>,
  ) {
    let control = EventControl::new();
    self.dispatch_mouse_with_control(x, y, button, kind, modifiers, click_target, control.clone());
    // A handler asked for an element of the focus group around the focus by its key: found once the render the
    // press causes is done, in the group the focus was in as it was pressed.
    if let Some(key) = control.take_focus_key()
      && let Some(group) = self.focus_group_around_focus()
    {
      self.pressed_focus_key = Some((group, key));
    }
  }

  #[allow(clippy::too_many_arguments)]
  fn dispatch_mouse_with_control(
    &mut self,
    x: f32,
    y: f32,
    button: MouseButton,
    kind: MouseEventKind,
    modifiers: MouseModifiers,
    click_target: Option<NodeId>,
    control: EventControl,
  ) {
    let mut evt = MouseEvent {
      x,
      y,
      button,
      kind,
      shift: modifiers.shift,
      ctrl: modifiers.ctrl,
      alt: modifiers.alt,
      meta: modifiers.meta,
      from_keyboard: false,
      pointer_kind: self.pointer_kind_now(),
      target_id: NodeId::UNASSIGNED,
      time: self.press_now(),
      control,
    };
    let scale = self.scale_factor();
    let text_click_interval = self.double_click_interval.unwrap_or(DOUBLE_CLICK_INTERVAL);
    // Text clicks are compared in logical pixels, as the event carries them.
    let text_click_distance = self
      .double_click_distance
      .map_or(DOUBLE_CLICK_DISTANCE, |distance| distance / scale);
    let lx = evt.x / scale;
    let ly = evt.y / scale;
    evt.x = lx;
    evt.y = ly;

    // A middle-button autoscroll takes the pointer's moves; its release, or
    // any other press, ends it.
    if self.autoscroll.is_some() {
      match evt.kind {
        MouseEventKind::Move => {
          self.autoscroll_pointer_moved(lx, ly);
          return;
        }
        MouseEventKind::Up if button == MouseButton::Middle => {
          self.end_autoscroll();
          self.suppress_click((lx, ly), button);
        }
        MouseEventKind::Down => {
          self.end_autoscroll();
        }
        _ => {}
      }
    }

    // Handle active scrollbar drag
    if let Some(ref drag) = self.dragging_scroll.clone() {
      match evt.kind {
        MouseEventKind::Move => {
          if drag.drags_thumb {
            self.scroll_with_scrollbar(drag, lx, ly, |state| {
              state.drag_to_axis(drag.axis, lx, ly, &state.style());
            });
          }
          return;
        }
        MouseEventKind::Up => {
          drag.state.end_drag();
          let target_id = self.rebound_scroll_drag_target(drag);
          self.scroll_rests(&drag.state, &[target_id], (evt.x, evt.y), ScrollSource::Scrollbar);
          self.dragging_scroll = None;
          self.clear_active_path();
          self.suppress_click((evt.x, evt.y), button);
          self.needs_redraw = true;
          self.apply_reactive_updates_after_event();
          return;
        }
        _ => {}
      }
    }

    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }

    if let Some(mut drag) = self.dragging_slider.clone() {
      if let Some(state) = self.current_slider_state(drag.target_id) {
        drag.state = state;
      } else if let Some(rebound) = self.current_slider_drag_by_binding(drag.binding_id, drag.thumb) {
        drag = rebound;
      } else {
        self.dragging_slider = None;
        self.clear_active_path();
        self.needs_redraw = true;
        return;
      }
      self.dragging_slider = Some(drag.clone());
      match evt.kind {
        MouseEventKind::Move => {
          drag.update(lx, ly);
          self.needs_redraw = true;
          self.apply_reactive_updates_after_event();
          return;
        }
        MouseEventKind::Up => {
          drag.update(lx, ly);
          drag.finish();
          self.dragging_slider = None;
          self.clear_active_path();
          self.suppress_click((evt.x, evt.y), button);
          self.needs_redraw = true;
          self.apply_reactive_updates_after_event();
          return;
        }
        _ => {}
      }
    }

    if let Some(drag) = self.dragging_text_selection.clone() {
      match evt.kind {
        MouseEventKind::Move => {
          if let (Some(root), Some(result)) = (&self.root, &self.last_layout) {
            drag.update_with_tree(root, result, lx, ly, &self.layout_engine.radii());
          } else {
            drag.update(lx, ly);
          }
          self.needs_redraw = true;
          return;
        }
        MouseEventKind::Up => {
          if let (Some(root), Some(result)) = (&self.root, &self.last_layout) {
            drag.update_with_tree(root, result, lx, ly, &self.layout_engine.radii());
          } else {
            drag.update(lx, ly);
          }
          let has_selection = drag.has_selection(self.root.as_ref());
          drag.finish(self.root.as_ref());
          self.dragging_text_selection = None;
          self.clear_active_path();
          if has_selection {
            self.suppress_click((evt.x, evt.y), button);
          }
          self.needs_redraw = true;
          // The release goes on to what is under the pointer, as the web's `mouseup` after a press that selected:
          // an app hears a selection made or a caret moved by the mouse (#273). Only the click is held back above.
        }
        _ => {}
      }
    }

    if self.active_drag.is_some() {
      match evt.kind {
        MouseEventKind::Move => {
          let (event, handlers) = {
            let window = self.viewport_logical();
            let drag = self.active_drag.as_mut().unwrap();
            let event = drag.event(lx, ly, None, window);
            drag.last_x = lx;
            drag.last_y = ly;
            (event, drag.on_move.clone())
          };
          for handler in handlers {
            handler.call(&event);
          }
          self.needs_redraw = true;
          return;
        }
        MouseEventKind::Up => {
          let drag = self.active_drag.take().unwrap();
          if drag.button != button {
            self.active_drag = Some(drag);
            return;
          }
          let drop_target = self.drop_target_at(lx, ly);
          let drop_result = drop_target
            .as_ref()
            .map(|(target_id, _)| DropResult::Accepted { target_id: *target_id })
            .unwrap_or(DropResult::Missed);
          let drag_event = drag.event(lx, ly, Some(drop_result), self.viewport_logical());
          if let Some((target_id, handlers)) = drop_target {
            let drop_event = DropEvent {
              x: lx,
              y: ly,
              start_x: drag.start_x,
              start_y: drag.start_y,
              total_delta_x: lx - drag.start_x,
              total_delta_y: ly - drag.start_y,
              button,
              source_id: drag.target_id,
              target_id,
              payload: drag.payload.clone(),
            };
            for handler in handlers {
              handler.call(&drop_event);
            }
          }
          let moved = distance_squared((drag.start_x, drag.start_y), (lx, ly))
            > SUPPRESSED_CLICK_DISTANCE * SUPPRESSED_CLICK_DISTANCE;
          for handler in drag.on_end {
            handler.call(&drag_event);
          }
          // A drag that actually moved is not a click — suppress the one the
          // release would otherwise synthesize on the drag source.
          if moved {
            self.suppress_click((evt.x, evt.y), button);
          }
          self.clear_active_path();
          self.needs_redraw = true;
          return;
        }
        _ => {}
      }
    }

    let overlay_dismiss_signals = if matches!(evt.kind, MouseEventKind::Down) && button == MouseButton::Left {
      self.overlay_dismiss_signals_at(lx, ly)
    } else {
      Vec::new()
    };

    let root = match &self.root {
      Some(r) => r,
      None => return,
    };
    let result = match &self.last_layout {
      Some(r) => r,
      None => {
        self.needs_redraw = true;
        return;
      }
    };

    let mut hits = Vec::new();
    hit_test_tree(root, result, 0.0, 0.0, lx, ly, &self.layout_engine.radii(), &mut hits);
    // A press or click on a disabled element reaches nothing: not it, not what it covers and not the elements it is
    // in, as a click on a disabled control of the web. A move still reaches those elements, which stay hovered.
    let disabled_hit = take_disabled_hit(&mut hits);
    // Its scroll containers still scroll, so their scrollbars still take the pointer.
    let scrollable_in_disabled = if disabled_hit.is_some() {
      scroll_containers_in_disabled(root, result, lx, ly, &self.layout_engine.radii(), &hits)
    } else {
      Vec::new()
    };
    trim_hits_to_scrollbar(&mut hits, lx, ly);
    if matches!(evt.kind, MouseEventKind::Move) {
      // The token of a text input under the pointer takes the look its style has for that.
      let over = hits.iter().find_map(|(node, rect)| match node.node_kind() {
        NodeKind::TextInput { state, .. } => {
          let padding = self
            .layout_engine
            .resolved_padding_for_size(node, Size::new(rect.width, rect.height));
          let content_height = (rect.height - padding.top - padding.bottom).max(0.0);
          let top = padding.top + text_input_vertical_offset(state, content_height);
          state.hover_token_at_point(Some((
            rect.local_x - rect.x - padding.left,
            rect.local_y - rect.y - top,
          )));
          Some(state.clone())
        }
        _ => None,
      });
      if let Some(left) = self.token_hover.take()
        && over.as_ref().is_none_or(|over| !over.same_state(&left))
      {
        left.hover_token_at_point(None);
      }
      self.token_hover = over;
    }
    let blocked = disabled_hit.is_some() && !matches!(evt.kind, MouseEventKind::Move);
    // What stays hovered while the press itself has no target.
    let hovered_hits = blocked.then(|| std::mem::take(&mut hits));
    // A scrollbar takes the pointer: nothing below it (text, inputs, sliders)
    // gets the built-in press or click behaviour.
    let on_scrollbar = hits
      .first()
      .is_some_and(|(node, _)| scrollbar_hit_at(node, lx, ly).is_some());
    if matches!(evt.kind, MouseEventKind::Click | MouseEventKind::DoubleClick)
      && let Some(click_target) = click_target
    {
      let Some(target_index) = hits.iter().position(|(node, _)| node.node_id() == click_target) else {
        return;
      };
      hits.drain(..target_index);
    }
    let mut pending_focus = None;
    let mut builtin_needs_redraw = false;
    let mut pending_slider_drag = None;
    let mut pending_text_selection_drag = None;
    let mut reset_text_input_caret_blink = false;
    let mut blur_on_press = false;
    let is_left_button = evt.button == MouseButton::Left;
    let is_left_click = matches!(evt.kind, MouseEventKind::Click) && is_left_button;
    let is_left_down = matches!(evt.kind, MouseEventKind::Down) && is_left_button;
    let click_outside_dispatch = if is_left_click {
      let event = MouseEvent {
        x: evt.x,
        y: evt.y,
        button: evt.button,
        kind: evt.kind,
        shift: evt.shift,
        ctrl: evt.ctrl,
        alt: evt.alt,
        meta: evt.meta,
        from_keyboard: false,
        pointer_kind: evt.pointer_kind,
        target_id: hits
          .first()
          .map(|(node, _)| node.node_id())
          .unwrap_or(NodeId::UNASSIGNED),
        time: evt.time,
        control: EventControl::new(),
      };
      let callbacks = self
        .root_ctx
        .as_ref()
        .map(|ctx| ctx.click_outside_callbacks_at(lx, ly))
        .unwrap_or_default();
      Some((event, callbacks))
    } else {
      None
    };
    #[cfg(feature = "form")]
    let pending_submit = if is_left_click {
      hits
        .iter()
        .find(|(node, _)| node.button_kind_value() == Some(ButtonKind::Submit))
        .and_then(|(node, _)| find_path_by_id(root, node.node_id()))
        .and_then(|path| nearest_form_submission(root, &path))
    } else {
      None
    };

    'mouse_dispatch: for (node, _rect) in &hits {
      evt.target_id = node.node_id();
      match evt.kind {
        MouseEventKind::Click => {
          if evt.button == MouseButton::Left {
            for handler in &node.events.on_click {
              handler.call(&evt);
              if evt.immediate_propagation_stopped() {
                break 'mouse_dispatch;
              }
            }
          }
          for (button, handler) in &node.events.on_mouse_click {
            if *button == evt.button {
              handler.call(&evt);
              if evt.immediate_propagation_stopped() {
                break 'mouse_dispatch;
              }
            }
          }
        }
        MouseEventKind::DoubleClick => {
          if evt.button == MouseButton::Left {
            for handler in &node.events.on_dblclick {
              handler.call(&evt);
              if evt.immediate_propagation_stopped() {
                break 'mouse_dispatch;
              }
            }
          }
        }
        MouseEventKind::Down => {
          for handler in &node.events.on_mouse_down {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break 'mouse_dispatch;
            }
          }
        }
        MouseEventKind::Up => {
          for handler in &node.events.on_mouse_up {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break 'mouse_dispatch;
            }
          }
        }
        MouseEventKind::Move => {
          for handler in &node.events.on_mouse_move {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break 'mouse_dispatch;
            }
          }
        }
      }
      if evt.propagation_stopped() {
        break;
      }
    }

    if !evt.default_prevented() && is_left_down {
      // Focus the select trigger on press so keyboard navigation works: a combobox's text input, which a press on
      // the input itself focuses after this.
      if let Some((node, _)) = hits
        .iter()
        .find(|(node, _)| matches!(node.node_kind(), NodeKind::Select { .. }))
      {
        let target = match node.node_kind() {
          NodeKind::Select { state } if state.is_combobox() => combobox_input_id(node),
          _ => Some(node.node_id()),
        };
        if let Some(target) = target {
          pending_focus = Some(FocusTarget {
            input_id: target,
            event_id: target,
          });
        }
        builtin_needs_redraw = true;
      }

      // Dismiss open selects when the press lands outside their menu and
      // outside the open trigger (the trigger's own click toggles it).
      let on_menu = hits
        .iter()
        .any(|(node, _)| node.has_synthetic_role(SyntheticNodeRole::SelectMenu));
      if !on_menu
        && let Some((node, _)) = hits
          .iter()
          .find(|(node, _)| matches!(node.node_kind(), NodeKind::Select { .. }))
        && close_open_selects_except(root, Some(node.node_id()))
      {
        builtin_needs_redraw = true;
      }
      let on_open_trigger = hits
        .iter()
        .any(|(node, _)| matches!(node.node_kind(), NodeKind::Select { state } if state.is_open()));
      if !on_menu && !on_open_trigger && close_all_open_selects(root) {
        builtin_needs_redraw = true;
      }
      // Like HTML: a press where nothing can take focus blurs the focused
      // element. A press on a focusable element leaves focus to its own
      // focusing (on press or click); `focusable(false)` keeps focus.
      blur_on_press = !on_menu && !blocked && press_blurs_focus(&hits);
    }

    if !evt.default_prevented() && (is_left_click || is_left_down) && !on_scrollbar {
      // A press on what an input holds over its text (a link's node, the bar of a block of code) is that
      // thing's: the input does not take it for its caret, its selection or its focus.
      let on_input_child = pressed_inside_input(&hits);
      if is_left_down {
        if let Some((node, rect)) = hits.iter().find(|(node, _)| !on_input_child && is_typed_input(node))
          && let NodeKind::TextInput { state, .. } = node.node_kind()
        {
          if !evt.shift && !evt.ctrl {
            self.selectable_text_anchor = None;
            clear_selectable_text_selections(root);
          }
          let padding = self
            .layout_engine
            .resolved_padding_for_size(node, Size::new(rect.width, rect.height));
          let content_height = (rect.height - padding.top - padding.bottom).max(0.0);
          let vertical_offset = padding.top + text_input_vertical_offset(state, content_height);
          let (text_x, text_y) = (
            rect.local_x - rect.x - padding.left,
            rect.local_y - rect.y - vertical_offset,
          );
          // A press on the box of a checklist's item checks it as the click ends, and leaves the caret and the
          // selection where they were.
          if !state.check_at_point(text_x, text_y) {
            // With Shift in the input that has the focus, the selection is drawn on from where it was.
            if evt.shift && state.is_focused() {
              state.extend_selection_to_point(text_x, text_y);
            } else {
              state.begin_selection_at_point(text_x, text_y);
            }
            pending_text_selection_drag = Some(TextSelectionDrag {
              kind: TextSelectionDragKind::Input {
                target_id: node.node_id(),
                state: state.clone(),
              },
              x: rect.x + padding.left,
              y: rect.y + vertical_offset,
              transform: rect.transform,
            });
          }
          pending_focus = Some(FocusTarget {
            input_id: node.node_id(),
            event_id: node.node_id(),
          });
          reset_text_input_caret_blink = true;
          builtin_needs_redraw = true;
        }

        let pointer_on_slider = hits
          .iter()
          .any(|(node, _)| matches!(node.node_kind(), NodeKind::Slider { .. }));

        if pending_text_selection_drag.is_none()
          && !pointer_on_slider
          && let Some((node, rect)) =
            selectable_text_drag_start_endpoint(root, result, lx, ly, &self.layout_engine.radii())
          && let Some((state, value)) = selectable_text_state_and_value(node)
        {
          let text_x = rect.local_x - rect.x;
          let text_y = rect.local_y - rect.y;
          let caret = state.caret_index_at_point(&value, text_x, text_y);
          let extended = evt
            .shift
            .then_some(self.selectable_text_anchor)
            .flatten()
            .and_then(|anchor| anchor.extend_to(root, node.node_id(), caret));
          let kind = match extended {
            Some(kind) => kind,
            None => {
              let preserve_existing = evt.ctrl;
              if !preserve_existing {
                clear_selectable_text_selections_except(root, Some(node.node_id()));
              }
              // With the key held, what is selected of this text stays selected beside what is selected next.
              if preserve_existing {
                state.keep_selection(&value);
              } else {
                state.forget_kept();
              }
              state.set_selection_indices(&value, caret, caret);
              self.selectable_text_anchor = Some(SelectableTextAnchor {
                node_id: node.node_id(),
                index: caret,
              });
              TextSelectionDragKind::Text {
                start_id: node.node_id(),
                anchor: caret,
                state,
                value,
                preserve_existing,
              }
            }
          };
          pending_text_selection_drag = Some(TextSelectionDrag {
            kind,
            x: rect.x,
            y: rect.y,
            transform: rect.transform,
          });
          builtin_needs_redraw = true;
        }

        if pending_text_selection_drag.is_none()
          && !evt.shift
          && !evt.ctrl
          && !hits.iter().any(|(node, _)| is_selectable_text_node(node))
        {
          self.selectable_text_anchor = None;
          if clear_selectable_text_selections(root) {
            builtin_needs_redraw = true;
          }
        }

        if pending_text_selection_drag.is_none()
          && let Some((node, rect)) = hits
            .iter()
            .find(|(node, _)| matches!(node.node_kind(), NodeKind::Slider { .. }))
          && let NodeKind::Slider { state } = node.node_kind()
        {
          let parts = state.part_rects(
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            true,
            DEFAULT_SLIDER_THUMB_MIN_SIZE,
          );
          let mut axis = parts.axis();
          // Of a range, the thumb nearer the press is the one dragged, to the end of the drag.
          let thumb = state.nearer_thumb(axis.ratio(lx, ly));
          state.set_active_thumb(thumb);
          // A mouse's press brings the thumb under the pointer. A finger's does not, as a slider of the platform's:
          // the thumb goes with the finger from where it is, wherever on the slider the finger landed.
          if self.touch_pointer.down {
            axis.hold_from(lx, ly, parts.thumb(thumb));
          }
          let drag = SliderDrag {
            target_id: node.node_id(),
            binding_id: state.value_id(),
            state: state.clone(),
            thumb,
            axis,
            on_finish: node.events.on_blur.clone(),
          };
          drag.update(lx, ly);
          pending_slider_drag = Some(drag);
          pending_focus = Some(FocusTarget {
            input_id: node.node_id(),
            event_id: node.node_id(),
          });
          builtin_needs_redraw = true;
        }
      } else if let Some((node, rect)) = hits.iter().find(|(node, _)| !on_input_child && is_typed_input(node)) {
        if let NodeKind::TextInput { state, .. } = node.node_kind() {
          let text_click_count = self.text_click_tracker.record(
            self.press_now(),
            (evt.x, evt.y),
            button,
            node.node_id(),
            text_click_distance,
            text_click_interval,
            |id| find_node_by_id(root, id).is_none(),
          );
          let padding = self
            .layout_engine
            .resolved_padding_for_size(node, Size::new(rect.width, rect.height));
          let content_height = (rect.height - padding.top - padding.bottom).max(0.0);
          let vertical_offset = padding.top + text_input_vertical_offset(state, content_height);
          let text_x = rect.local_x - rect.x - padding.left;
          let text_y = rect.local_y - rect.y - vertical_offset;
          // A styled input's link clicked with the shortcut modifier goes to the app, however quickly it follows
          // another click.
          let link_modifier = Self::platform_shortcut_modifier(evt.ctrl, evt.meta);
          // A press on the box of a checklist's item checks it, and leaves the caret where it was.
          let checked = text_click_count == 1 && is_left_click && state.press_check_at_point(text_x, text_y);
          if !checked && !(link_modifier && state.click_link_at_point(text_x, text_y)) {
            match text_click_count {
              // The press with Shift drew the selection on; the click that ends it leaves it so.
              1 if evt.shift && state.is_focused() => {}
              1 => state.set_caret_from_point(text_x, text_y),
              2 => state.select_word_at_point(text_x, text_y),
              _ => state.select_line_at_point(text_x, text_y),
            }
          }
          reset_text_input_caret_blink = true;
          builtin_needs_redraw = true;
        }
      } else if let Some((node, rect)) = hits
        .iter()
        .find(|(node, rect)| !on_input_child && document_check_at(node, rect))
        && let NodeKind::TextInput { state, .. } = node.node_kind()
      {
        // A press on a task's box or on a summary's chevron of a document is that box's, and selects nothing.
        if is_left_click {
          state.press_check_at_point(rect.local_x - rect.x, rect.local_y - rect.y);
          builtin_needs_redraw = true;
        }
      } else if let Some((node, rect)) = hits.iter().find(|(node, _)| is_selectable_text_node(node))
        && let Some((state, value)) = selectable_text_state_and_value(node)
      {
        let text_click_count = self.text_click_tracker.record(
          self.press_now(),
          (evt.x, evt.y),
          button,
          node.node_id(),
          text_click_distance,
          text_click_interval,
          |id| find_node_by_id(root, id).is_none(),
        );
        if !evt.shift && !evt.ctrl {
          clear_selectable_text_selections_except(root, Some(node.node_id()));
        }
        match text_click_count {
          1 => state.clear_selection_at_point(&value, rect.local_x - rect.x, rect.local_y - rect.y),
          2 => state.select_word_at_point(&value, rect.local_x - rect.x, rect.local_y - rect.y),
          _ => state.select_line_at_point(&value, rect.local_x - rect.x, rect.local_y - rect.y),
        }
        if let Some(index) = state.selection_anchor() {
          self.selectable_text_anchor = Some(SelectableTextAnchor {
            node_id: node.node_id(),
            index,
          });
        }
        builtin_needs_redraw = true;
      }
      if let Some(target) = dispatch_builtin_pointer(&hits, lx, ly, is_left_click) {
        pending_focus = Some(target);
        builtin_needs_redraw = true;
      }
      // A click of a label focuses what it names (`focuses`), unless something under the pointer takes the focus
      // itself and names nothing: a request, as `Ctx::focus` makes, which is applied once the click is handled. A
      // node that takes the focus and names another (a link of an error summary to its field) gives it on.
      if is_left_click
        && let Some(target) = hits
          .iter()
          .find(|(node, _)| node.is_focusable() || node.events.focuses.is_some())
          .and_then(|(node, _)| node.events.focuses.as_ref())
        && let Some(ctx) = &self.root_ctx
      {
        ctx.focus(target);
      }
      if hits.is_empty()
        && is_left_click
        && let Some((node, rect)) = find_slider_in_lane_recursive(root, result, 0.0, 0.0, lx, ly)
        && let NodeKind::Slider { state } = node.node_kind()
      {
        let parts = state.part_rects(
          rect.x,
          rect.y,
          rect.width,
          rect.height,
          node.is_style_hovered(),
          DEFAULT_SLIDER_THUMB_MIN_SIZE,
        );
        state.press_at_ratio(parts.axis().ratio(lx, ly));
        pending_focus = Some(FocusTarget {
          input_id: node.node_id(),
          event_id: node.node_id(),
        });
        builtin_needs_redraw = true;
      }
    }

    // Scrollbars: hovering one shows its hover state, and a left press on one
    // takes the pointer.
    let mut scrollbar_press = None;
    if !evt.default_prevented() {
      for (node, _) in scrollable_in_disabled.iter().chain(&hits) {
        let Some((state, _)) = node.scroll_container() else {
          continue;
        };
        let hit = scrollbar_hit_at(node, lx, ly);
        let bar = hit.map(|(axis, _)| axis);
        if bar != state.hovered_bar() {
          state.set_hovered_bar(bar);
          self.needs_redraw = true;
        }
        if is_left_down && let Some((axis, part)) = hit {
          let drag = ScrollDrag {
            target_id: node.node_id(),
            state: state.clone(),
            axis,
            drags_thumb: part == ScrollBarPart::Thumb,
          };
          scrollbar_press = Some((drag, part));
          break;
        }
      }
    }
    if let Some((drag, part)) = scrollbar_press {
      drop(hits);
      self.press_scrollbar(drag, part, lx, ly);
      return;
    }

    // A middle press on a scroll container that turned autoscroll on starts
    // it, unless a handler prevented the press's default or an element inside
    // the container takes the middle button itself.
    if button == MouseButton::Middle
      && matches!(evt.kind, MouseEventKind::Down)
      && !evt.default_prevented()
      && let Some(target) = autoscroll::autoscroll_target(&hits)
    {
      drop(hits);
      self.begin_autoscroll(target, lx, ly);
      return;
    }

    let pending_drag = if !evt.default_prevented()
      && matches!(evt.kind, MouseEventKind::Down)
      && pending_slider_drag.is_none()
      && pending_text_selection_drag.is_none()
    {
      let now = self.now();
      hits
        .iter()
        .position(|(node, _)| {
          node.events.start_drag_buttons.contains_button(button)
            && (!node.events.on_drag_start.is_empty()
              || !node.events.on_drag_move.is_empty()
              || !node.events.on_drag_end.is_empty())
        })
        .map(|at| {
          let (node, _) = &hits[at];
          // What the node is in comes after it: the nearest scroll container that can scroll is the drag's.
          let scrolls = node
            .events
            .drag_autoscroll
            .then(|| autoscroll::drag_scroll_target(&hits[at + 1..], now))
            .flatten();
          let event = DragEvent {
            x: lx,
            y: ly,
            start_x: lx,
            start_y: ly,
            delta_x: 0.0,
            delta_y: 0.0,
            total_delta_x: 0.0,
            total_delta_y: 0.0,
            button,
            target_id: node.node_id(),
            drop_result: None,
            outside_window: false,
          };
          (
            event,
            node.events.on_drag_start.clone(),
            ActiveDrag {
              target_id: node.node_id(),
              start_x: lx,
              start_y: ly,
              last_x: lx,
              last_y: ly,
              button,
              on_move: node.events.on_drag_move.clone(),
              on_end: node.events.on_drag_end.clone(),
              payload: node.rare.drag_payload.clone(),
              cursor: CursorIcon::Default,
              autoscroll: scrolls,
            },
          )
        })
    } else {
      None
    };
    // A press that begins a drag gives no click, so what the dragged element `focuses` is focused at the press, as a
    // press that repeats focuses it: a pad signed on, a dial turned, takes its keys from the stroke on. It is found in
    // the tree pressed, and not asked for after the render: the drag's first move may render the element anew, with
    // a ref of that render.
    let drag_focus = pending_drag.as_ref().and_then(|(event, ..)| {
      let target = hits
        .iter()
        .find(|(node, _)| node.node_id() == event.target_id)
        .and_then(|(node, _)| node.events.focuses.clone())?;
      focus_target_of_ref(root, &target)
    });

    #[cfg(feature = "form")]
    if !evt.default_prevented()
      && let Some((handler, data)) = pending_submit
    {
      handler(data);
      self.needs_redraw = true;
    }
    if !evt.default_prevented() {
      for (open, on_dismiss) in overlay_dismiss_signals {
        open.set(false);
        if let Some(on_dismiss) = on_dismiss {
          on_dismiss();
        }
        self.needs_redraw = true;
      }
    }
    if !evt.default_prevented()
      && let Some((event, callbacks)) = click_outside_dispatch
    {
      for callback in callbacks {
        callback(&event);
      }
    }

    let hover_hits = hovered_hits.as_ref().unwrap_or(&hits);
    let current_ids: Vec<NodeId> = hover_hits.iter().map(|(n, _)| n.node_id()).collect();

    let mut moved = hover::leave_disabled(root, self.disabled_hover, disabled_hit);
    moved |= hover::move_hover(root, &self.hover_path, hover_hits);
    moved |= hover::enter_disabled(self.disabled_hover, disabled_hit);
    self.disabled_hover = disabled_hit.map(Node::node_id);
    // A move onto an element of a focus group that follows the pointer takes the focus there.
    let pointer_focus = if matches!(evt.kind, MouseEventKind::Move) {
      hover::pointer_focus(root, &self.hover_path, self.focused_path.as_deref(), hover_hits)
    } else {
      None
    };
    if self.draws_hover(moved) {
      self.cached_render_list = None;
      self.needs_redraw = true;
    }

    let clear_active_after_dispatch = matches!(evt.kind, MouseEventKind::Up | MouseEventKind::Click);

    for (node, _) in &hits {
      match evt.kind {
        MouseEventKind::Down => {
          set_node_active(node, true);
          self.cached_render_list = None;
          self.needs_redraw = true;
        }
        MouseEventKind::Up | MouseEventKind::Click => {
          set_node_active(node, false);
          self.cached_render_list = None;
          self.needs_redraw = true;
        }
        _ => {}
      }
    }

    self.hover_path = current_ids;
    self.cursor = hovered_cursor(disabled_hit.into_iter().chain(hover_hits.iter().map(|(node, _)| *node)));
    if matches!(evt.kind, MouseEventKind::Down) && !blocked {
      self.active_path = self.hover_path.clone();
    }
    if builtin_needs_redraw {
      self.needs_redraw = true;
    }
    let pressed = hits.first().map(|(node, _)| node.node_id());
    drop(hits);
    if reset_text_input_caret_blink {
      self.reset_text_input_caret_blink();
    }
    // A finger's tap outside the text input being typed into lets it go, as a mouse's press does, and the
    // keyboard goes down with it (`design/mobile-decisions.md`). A finger that scrolls presses nothing.
    if blur_on_press {
      self.blur_focus();
      // Tab goes on from what was pressed, as a browser's does from a press on text: from the top of the window
      // where the press was on nothing.
      self.focus_start = pressed.and_then(|id| {
        let root = self.root.as_ref()?;
        Some(tab_navigation::FocusStart::new(root, id, find_path_by_id(root, id)?))
      });
    }
    if clear_active_after_dispatch {
      self.clear_active_path();
    }
    if let Some(drag) = pending_slider_drag {
      self.dragging_slider = Some(drag);
    }
    if let Some(drag) = pending_text_selection_drag {
      self.dragging_text_selection = Some(drag);
    }
    if let Some(target) = drag_focus {
      self.focus_node(target);
    }
    if let Some((event, handler, mut drag)) = pending_drag {
      for handler in handler {
        handler.call(&event);
      }
      // The cursor of the press is the drag's until the release, wherever the pointer goes.
      drag.cursor = self.cursor;
      self.active_drag = Some(drag);
      self.needs_redraw = true;
    }
    if let Some(target) = pending_focus {
      self.focus_node(target);
    }
    self.follow_pointer_focus(pointer_focus);
  }

  fn current_slider_state(&self, node_id: NodeId) -> Option<SliderState> {
    let node = find_node_by_id(self.root.as_ref()?, node_id)?;
    match node.node_kind() {
      NodeKind::Slider { state } => Some(state.clone()),
      _ => None,
    }
  }

  /// A left press on a scrollbar. On the thumb it starts a drag. On the track,
  /// which takes the pointer only where the bar owns its lane, it pages one
  /// viewport toward the press, the default on both Windows and macOS (without
  /// auto-repeat while the button is held). Either way the scrollbar holds the
  /// pointer until the release, which clicks nothing.
  fn press_scrollbar(&mut self, drag: ScrollDrag, part: ScrollBarPart, x: f32, y: f32) {
    self.dragging_scroll = Some(drag.clone());
    match part {
      ScrollBarPart::Thumb => drag.state.begin_drag_axis(drag.axis, x, y),
      ScrollBarPart::TrackBefore | ScrollBarPart::TrackAfter => {
        let forward = part == ScrollBarPart::TrackAfter;
        self.scroll_with_scrollbar(&drag, x, y, |state| state.page_axis(drag.axis, forward));
      }
    }
    self.needs_redraw = true;
  }

  /// Applies `scroll` to the scrollbar's state and, if the content moved,
  /// does what the wheel path does: dirties layout so the next pass re-lays
  /// (and `after_layout` hooks observe) the moved content, and runs the
  /// container's scroll and scroll-reach handlers.
  fn scroll_with_scrollbar(&mut self, drag: &ScrollDrag, x: f32, y: f32, scroll: impl FnOnce(&ScrollState)) {
    let previous_scroll_x = drag.state.scroll_x();
    let previous_scroll_y = drag.state.scroll_y();
    let previous_max_scroll_y = (drag.state.content_height() - drag.state.viewport_height()).max(0.0);
    scroll(&drag.state);
    let moved = drag.state.scroll_x() != previous_scroll_x || drag.state.scroll_y() != previous_scroll_y;
    if !moved {
      return;
    }
    let target_id = self.rebound_scroll_drag_target(drag);
    if let Some(root) = &self.root {
      mark_scroll_layout_dirty(root, target_id);
    }
    self.dispatch_scroll_handlers_for_node(target_id, x, y, 0.0, 0.0, ScrollPhase::Scroll, ScrollSource::Scrollbar);
    self.dispatch_scroll_reach_handlers_for_node(
      target_id,
      x,
      y,
      0.0,
      0.0,
      ScrollPhase::Scroll,
      previous_scroll_y,
      previous_max_scroll_y,
      ScrollSource::Scrollbar,
    );
    self.needs_redraw = true;
    self.apply_reactive_updates_after_event();
  }

  /// The scroll node id for an active scrollbar drag. The drag's own scroll
  /// handlers can rebuild the retained tree mid-drag (e.g. a virtualized list
  /// re-windowing), replacing the node captured on mouse-down — without
  /// rebinding, the remaining drag would still move the scroll state but no
  /// scroll handlers would fire, leaving the stale window on screen.
  fn rebound_scroll_drag_target(&mut self, drag: &ScrollDrag) -> NodeId {
    let Some(root) = &self.root else {
      return drag.target_id;
    };
    if find_node_by_id(root, drag.target_id).is_some() {
      return drag.target_id;
    }
    let Some(rebound) = find_scroll_node_id_by_state(root, &drag.state) else {
      tracing::warn!(
        target: "lurq::scroll",
        "scrollbar drag target lost and no node shares its scroll state; scroll handlers skipped"
      );
      return drag.target_id;
    };
    // What the drag does by itself when a list builds its rows again under it: nothing went wrong.
    tracing::debug!(
      target: "lurq::scroll",
      "scrollbar drag target rebound after retained-tree rebuild ({:?} -> {:?})",
      drag.target_id,
      rebound
    );
    if let Some(active) = self.dragging_scroll.as_mut() {
      active.target_id = rebound;
    }
    rebound
  }

  /// The slider a drag holds, found again by the value it is bound to after the node it began on was replaced;
  /// the drag keeps the thumb it holds.
  fn current_slider_drag_by_binding(&self, binding_id: usize, thumb: SliderThumb) -> Option<SliderDrag> {
    let root = self.root.as_ref()?;
    let result = self.last_layout.as_ref()?;
    let (node, rect) = find_slider_by_binding_recursive(root, result, 0.0, 0.0, binding_id)?;
    let NodeKind::Slider { state } = node.node_kind() else {
      return None;
    };
    let parts = state.part_rects(
      rect.x,
      rect.y,
      rect.width,
      rect.height,
      true,
      DEFAULT_SLIDER_THUMB_MIN_SIZE,
    );
    Some(SliderDrag {
      target_id: node.node_id(),
      binding_id: state.value_id(),
      state: state.clone(),
      thumb,
      axis: parts.axis(),
      on_finish: node.events.on_blur.clone(),
    })
  }

  fn blur_focused_text_input_on_key(&mut self, key: &str, code: &str) -> bool {
    let escape = matches!(key, "Escape") || code == "Escape";
    let enter = matches!(key, "Enter") || code == "Enter";
    if !escape && !enter {
      return false;
    }

    let Some(focused) = self.focused_node else {
      return false;
    };
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    let focused_path = self.focused_path.clone();
    let node = focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| find_node_by_id(root, focused));
    let Some(NodeKind::TextInput { state, .. }) = node.map(Node::node_kind) else {
      return false;
    };

    if enter {
      if state.overflow() == TextInputOverflow::Multiline {
        return false;
      }
      #[cfg(feature = "form")]
      if focused_path
        .as_deref()
        .and_then(|path| nearest_form_path_for_path(root, path))
        .is_some()
      {
        return false;
      }
    }

    self.blur_focus();
    self.clear_active_path();
    true
  }

  fn dispatch_text_input(&mut self, evt: &KeyboardEvent) -> bool {
    let key = evt.key.as_str();
    let code = evt.code.as_str();
    let shift = evt.shift;
    let ctrl = evt.ctrl;
    let alt = evt.alt;
    let meta = evt.meta;
    let focused = match self.focused_node {
      Some(id) => id,
      None => return false,
    };
    let root = match &self.root {
      Some(root) => root,
      None => return false,
    };
    let node = self
      .focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| find_node_by_id(root, focused));
    let node = match node {
      Some(node) => node,
      None => return false,
    };

    let command = code;
    let logical = key;
    let word_navigation = Self::platform_word_navigation_modifier(ctrl, alt);
    let direction = node.layout_cache.laid_out_in();

    let node_kind = node.node_kind().clone();
    match node_kind {
      NodeKind::TextInput { state, .. } => {
        state.set_typing_pause(self.typing_undo_pause());
        match (logical, command) {
          ("Enter", _) | (_, "Enter") => {
            if !state.insert_newline(evt) {
              return false;
            }
          }
          ("Backspace", _) | (_, "Backspace") => {
            if !state.backspace(evt) {
              return false;
            }
          }
          ("Delete", _) | (_, "Delete") => {
            if !state.delete(evt) {
              return false;
            }
          }
          // In a paragraph that runs right to left the arrow that points left goes on: to the next character,
          // and to the next word.
          ("ArrowLeft" | "ArrowRight", _) | (_, "ArrowLeft" | "ArrowRight") => {
            let left = key == "ArrowLeft" || code == "ArrowLeft";
            let back = left != state.caret_line_runs_right_to_left(direction);
            match (back, word_navigation) {
              (true, true) => state.move_word_left(shift),
              (false, true) => state.move_word_right(shift),
              (true, false) => state.move_left(shift),
              (false, false) => state.move_right(shift),
            }
          }
          ("ArrowUp", _) | (_, "ArrowUp") => state.move_up(shift),
          ("ArrowDown", _) | (_, "ArrowDown") => state.move_down(shift),
          ("Home", _) | (_, "Home") => state.move_home(shift),
          ("End", _) | (_, "End") => state.move_end(shift),
          _ if !ctrl && !meta && key.chars().count() == 1 => {
            if !state.type_text(key, evt) {
              return false;
            }
          }
          _ => return false,
        }
        self.reset_text_input_caret_blink();
      }
      NodeKind::Checkbox { state } => match (logical, command) {
        (" " | "Space", _) | (_, "Space") => state.toggle(),
        _ => return false,
      },
      // Across a slider whose least value is at the right, the arrow that points left steps up.
      NodeKind::Slider { state }
        if state.runs_right_to_left()
          && matches!(
            (logical, command),
            ("ArrowLeft" | "ArrowRight", _) | (_, "ArrowLeft" | "ArrowRight")
          ) =>
      {
        let left = logical == "ArrowLeft" || command == "ArrowLeft";
        state.nudge(if left { 1 } else { -1 })
      }
      NodeKind::Slider { state } => match (logical, command) {
        ("ArrowRight" | "ArrowUp", _) | (_, "ArrowRight" | "ArrowUp") => state.nudge(1),
        ("ArrowLeft" | "ArrowDown", _) | (_, "ArrowLeft" | "ArrowDown") => state.nudge(-1),
        ("PageUp", _) | (_, "PageUp") => state.page(1),
        ("PageDown", _) | (_, "PageDown") => state.page(-1),
        ("Home", _) | (_, "Home") => state.to_end(false),
        ("End", _) | (_, "End") => state.to_end(true),
        _ => return false,
      },
      _ => return false,
    }

    true
  }

  /// The key held for a shortcut, and the one for moving by words: Command and Option on Apple's platforms,
  /// a phone with a keyboard attached among them.
  fn platform_shortcut_modifier(ctrl: bool, meta: bool) -> bool {
    if cfg!(any(target_os = "macos", target_os = "ios")) {
      meta
    } else {
      ctrl
    }
  }

  fn platform_word_navigation_modifier(ctrl: bool, alt: bool) -> bool {
    if cfg!(any(target_os = "macos", target_os = "ios")) {
      alt
    } else {
      ctrl
    }
  }

  fn drop_target_at(&self, x: f32, y: f32) -> Option<(NodeId, Vec<DropCallback>)> {
    let root = self.root.as_ref()?;
    let result = self.last_layout.as_ref()?;
    let mut hits = Vec::new();
    hit_test_tree_all(root, result, 0.0, 0.0, x, y, &self.layout_engine.radii(), &mut hits);
    hits
      .into_iter()
      .find(|(node, _)| !node.is_disabled() && !node.events.on_drop.is_empty())
      .map(|(node, _)| (node.node_id(), node.events.on_drop.clone()))
  }

  fn apply_focus_request(&mut self) {
    self.apply_focus_request_inner(false);
  }

  fn apply_focus_request_inner(&mut self, discard_missing: bool) {
    if self.root_ctx.as_ref().is_some_and(Ctx::take_blur_request) {
      self.blur_focus();
    }
    if self.root_ctx.as_ref().is_some_and(Ctx::take_scroll_to_top_request) {
      self.touch_scroll_to_top(Instant::now());
    }
    for state in self
      .root_ctx
      .as_ref()
      .map(Ctx::take_scroll_states_to_top)
      .unwrap_or_default()
    {
      self.scroll_state_to_top(&state);
    }
    for (state, x, y) in self
      .root_ctx
      .as_ref()
      .map(Ctx::take_scroll_states_to)
      .unwrap_or_default()
    {
      self.scroll_state_to(&state, x, y);
    }
    if self.root_ctx.as_ref().is_some_and(Ctx::take_focus_onward_request) {
      self.focus_onward();
    }
    let Some((reference, shown)) = self.root_ctx.as_ref().and_then(Ctx::focus_request) else {
      return;
    };
    let target = self
      .root
      .as_ref()
      .and_then(|root| focus_target_of_ref(root, &reference));
    if target.is_some() || discard_missing {
      self.root_ctx.as_ref().unwrap().take_focus_request();
    }
    if let Some(target) = target {
      // The app's focus is where the keys go on from: a row a group of rows waited for is no longer awaited.
      self.pending_row_focus = None;
      self.focus_node_as(target, shown);
      if self.focused_node == Some(target.input_id) {
        self.request_focused_into_view(target.input_id);
      }
    }
  }

  fn focus_node(&mut self, target: FocusTarget) {
    self.focus_node_as(target, false);
  }

  /// Moves the focus to `target`; with `shown`, as one that is shown whatever the last input was
  /// ([`focus_visible`]). What has the focus already and is asked to be shown is shown.
  fn focus_node_as(&mut self, target: FocusTarget, shown: bool) {
    let Some(root) = self.root.as_ref() else {
      return;
    };
    let Some(input_path) = find_path_by_id(root, target.input_id) else {
      return;
    };
    if find_node_by_path(root, &input_path).is_some_and(Node::is_focus_disabled) {
      return;
    }
    if tab_navigation::path_is_disabled(root, &input_path) {
      return;
    }
    // A node its Row/Column dropped (`ShrinkLimit::Drop`) is not drawn and
    // takes no focus, like a disabled one.
    if tab_navigation::path_is_dropped(root, &self.dropped_nodes, &input_path) {
      return;
    }
    // Nor does anything in an inert element.
    if tab_navigation::path_is_inert(root, &input_path) {
      return;
    }
    let event_path = find_path_by_id(root, target.event_id).unwrap_or_else(|| input_path.clone());
    if self.focused_node == Some(target.input_id) && self.focused_event_node == Some(target.event_id) {
      if shown && !self.focus_shown {
        self.focus_shown = true;
        self.refresh_focus_ids();
        self.needs_redraw = true;
      }
      return;
    }
    let memory = FocusMemory::capture(root, &input_path, target.input_id, target.event_id);
    // An element the focus was in already and stays in hears nothing: it neither left it nor came to it.
    let hearers = focus_hearers(root, &input_path, target.event_id);
    let staying: Vec<NodeId> = hearers
      .iter()
      .map(|node| node.node_id())
      .filter(|id| self.focus_memory.hears(*id))
      .collect();
    let focus: Vec<VoidEventHandler> = hearers
      .iter()
      .filter(|node| !staying.contains(&node.node_id()))
      .flat_map(|node| node.events.on_focus.iter().cloned())
      .collect();
    self.clear_focus_staying(&staying);
    self.focus_start = None;
    self.focused_node = Some(target.input_id);
    self.focused_event_node = Some(target.event_id);
    self.focused_path = Some(input_path);
    self.focused_event_path = Some(event_path);
    self.focus_memory = memory;
    self.focus_shown = shown;
    self.refresh_focus_ids();
    for handler in focus {
      handler.call();
    }
    self.needs_redraw = true;
    self.reset_text_input_caret_blink();
  }

  /// Delivers a wheel or swipe event and scrolls the containers under the pointer: at once, or with `animated`
  /// over the frames that follow ([`Tree::wheel`]). `true` when its horizontal part was taken: a handler
  /// prevented its default, or a scroll container moved sideways with it.
  fn dispatch_scroll(
    &mut self,
    x: f32,
    y: f32,
    delta_x: f32,
    delta_y: f32,
    phase: ScrollPhase,
    input: ScrollInput,
  ) -> bool {
    let animated = input.animated;
    let mut evt = ScrollEvent {
      x,
      y,
      delta_x,
      delta_y,
      phase,
      shift: input.modifiers.shift,
      ctrl: input.modifiers.ctrl,
      alt: input.modifiers.alt,
      meta: input.modifiers.meta,
      notched: input.notched,
      source: input.source,
      target_id: NodeId::UNASSIGNED,
      control: EventControl::new(),
    };
    if self.root.is_none() || self.last_layout.is_none() {
      return false;
    }

    let scale = self.scale_factor();
    let lx = evt.x / scale;
    let ly = evt.y / scale;
    evt.x = lx;
    evt.y = ly;

    let gesture_dy = self.wheel_gesture_vertical(lx, ly, evt.delta_y);
    let now = self.now();
    let root = match &self.root {
      Some(r) => r,
      None => return false,
    };
    let result = match &self.last_layout {
      Some(r) => r,
      None => return false,
    };
    let mut hits = Vec::new();
    if self.touch_scroll_latched {
      // A finger scrolls what it landed on for the whole gesture, whatever the content it moved has since
      // brought under the point.
      hits.extend(self.touch_scroll_targets.iter().filter_map(|target| {
        let rect = HitRect {
          x: 0.0,
          y: 0.0,
          width: 0.0,
          height: 0.0,
          local_x: 0.0,
          local_y: 0.0,
          transform: Transform2D::IDENTITY,
        };
        Some((find_node_by_id(root, *target)?, rect))
      }));
    } else {
      hits = scroll_hits(root, result, lx, ly, &self.layout_engine.radii());
    }
    // A wheel or a trackpad is first the element's that listens for it (`on_wheel`), whatever is there to
    // scroll and whether it can: one that takes it is what the wheel was for, and nothing is scrolled.
    if !self.touch_scroll_latched && matches!(evt.phase, ScrollPhase::Scroll) {
      for (node, _) in &hits {
        if node.events.on_wheel.is_empty() {
          continue;
        }
        evt.target_id = node.node_id();
        for handler in &node.events.on_wheel {
          handler.call(&evt);
          if evt.immediate_propagation_stopped() {
            break;
          }
        }
        if evt.immediate_propagation_stopped() || evt.propagation_stopped() {
          break;
        }
      }
      if evt.default_prevented() {
        return true;
      }
      // What it stopped was the wheel's way, not the scroll's.
      evt.control = EventControl::new();
    }
    let scroll_delta_can_be_consumed =
      scroll_delta_can_be_consumed_by_hits(&hits, evt.delta_x, evt.delta_y, gesture_dy, animated);
    // When the delta targets a scroll container that cannot move (edge-clamped
    // or non-overflowing), suppress scroll events entirely; handlers on hits
    // without a matching scroll container still receive wheel events.
    if !scroll_delta_can_be_consumed
      && (scroll_delta_targets_scroll_container(&hits, evt.delta_x, evt.delta_y, gesture_dy)
        || !scroll_handlers_present_for_phase(&hits, evt.phase))
    {
      return false;
    }

    // Fire user handlers before the default auto-scroll so prevent_default
    // can block native scroll behavior. The start and the end of a finger's gesture are not told here: its
    // content starts once and comes to rest once, after the momentum, the way to a page and the spring back
    // the finger left it (`scroll_rest`).
    let phase_told = !self.touch_scroll_latched || matches!(evt.phase, ScrollPhase::Scroll);
    for (node, _) in hits.iter().filter(|_| phase_told) {
      evt.target_id = node.node_id();
      match evt.phase {
        ScrollPhase::Start => {
          for handler in &node.events.on_scroll_start {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break;
            }
          }
        }
        ScrollPhase::Scroll => {
          for handler in &node.events.on_scroll {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break;
            }
          }
        }
        ScrollPhase::End => {
          for handler in &node.events.on_scroll_end {
            handler.call(&evt);
            if evt.immediate_propagation_stopped() {
              break;
            }
          }
        }
      }
      if evt.immediate_propagation_stopped() || evt.propagation_stopped() {
        break;
      }
    }

    if evt.default_prevented() {
      return true;
    }
    if !scroll_delta_can_be_consumed {
      return false;
    }

    // Auto-scroll from the innermost scroll container outward. A container already at its end on an axis
    // moves nothing and leaves that axis of the event whole to the container around it.
    //
    // A wheel or a trackpad moves one container on each axis: the innermost that moves takes that axis of
    // the event whole, and what it could not take, reaching its end, is dropped. So a list scrolled to its
    // end inside a page does not take the page along in the same event; the page moves with the next one.
    //
    // A finger's scroll has its own targets, the gesture's taker and what is inside it
    // (`touch_scroll_begin`), and what one of them could not take goes on to the next.
    //
    // A mouse's notch, animated, says where its container is going, and what a container takes is decided
    // on that: one on its way to its end is at its end.
    let one_container_per_axis = !self.touch_scroll_latched;
    let mut remaining_dx = -evt.delta_x;
    let mut remaining_dy = -evt.delta_y;
    let mut pending_scroll_reach = Vec::new();
    // The containers whose content a finger, or its momentum, moved: each hears so after it moved.
    let mut moved_by_finger = Vec::new();
    let mut horizontal_taken = false;
    for (node, _) in &hits {
      if let Some((state, direction)) = node.scroll_container() {
        let (dx, dy) = node_scroll_deltas(node, direction, remaining_dx, remaining_dy, gesture_dy);
        // A wheel turned up and down that this container takes across.
        let across = node.wheels_across() && dx != 0.0 && remaining_dx == 0.0;
        if dx == 0.0 && dy == 0.0 {
          continue;
        }

        let previous_scroll_y = state.scroll_y();
        let previous_max_scroll_y = (state.content_height() - state.viewport_height()).max(0.0);
        let (overflow_dx, overflow_dy) = if animated {
          let overflow = state.wheel_by_with_overflow(dx, dy, now);
          Self::wheel_turned(
            &mut self.wheel_scrolls,
            node.node_id(),
            &state,
            (evt.x, evt.y),
            now,
            input.source,
          );
          overflow
        } else {
          state.scroll_sideways_by_with_overflow(dx, dy)
        };
        if overflow_dx != dx || overflow_dy != dy {
          node.layout_cache.mark_local_dirty();
          for (hit_node, _) in &hits {
            hit_node.layout_cache.mark_descendant_dirty();
          }
          self.needs_redraw = true;
          if self.touch_scroll_latched {
            moved_by_finger.push((node.node_id(), state.clone()));
          }
        }
        pending_scroll_reach.push((
          node.node_id(),
          evt.x,
          evt.y,
          evt.delta_x,
          evt.delta_y,
          evt.phase,
          previous_scroll_y,
          previous_max_scroll_y,
        ));
        if across {
          // The turn was the vertical one: what is left of it is left vertical, and nothing is left where it moved.
          let moved = overflow_dx != dx;
          remaining_dy = if one_container_per_axis && moved {
            0.0
          } else {
            overflow_dx
          };
        } else if dx != 0.0 {
          let moved = overflow_dx != dx;
          horizontal_taken |= moved;
          remaining_dx = if one_container_per_axis && moved {
            0.0
          } else {
            overflow_dx
          };
        }
        if dy != 0.0 {
          let moved = overflow_dy != dy;
          remaining_dy = if one_container_per_axis && moved {
            0.0
          } else {
            overflow_dy
          };
        }
        if remaining_dx == 0.0 && remaining_dy == 0.0 {
          break;
        }
      }
    }
    // The content is where the finger took it: its container hears an event with no delta, as it does after
    // every step of a wheel's scroll, and a handler that reads the offset there reads what is drawn. A
    // touchpad's and a wheel's own event stays the one with its delta, before the move.
    self.touch_scrolled(&moved_by_finger);
    for (target_id, _) in moved_by_finger {
      self.dispatch_scroll_handlers_for_node(target_id, evt.x, evt.y, 0.0, 0.0, ScrollPhase::Scroll, input.source);
    }
    for (target_id, x, y, delta_x, delta_y, phase, previous_scroll_y, previous_max_scroll_y) in pending_scroll_reach {
      self.dispatch_scroll_reach_handlers_for_node(
        target_id,
        x,
        y,
        delta_x,
        delta_y,
        phase,
        previous_scroll_y,
        previous_max_scroll_y,
        input.source,
      );
    }
    horizontal_taken
  }

  fn dispatch_scroll_handlers_for_node(
    &mut self,
    target_id: NodeId,
    x: f32,
    y: f32,
    delta_x: f32,
    delta_y: f32,
    phase: ScrollPhase,
    source: ScrollSource,
  ) {
    let Some(root) = &self.root else {
      return;
    };
    let Some(node) = find_node_by_id(root, target_id) else {
      return;
    };
    let evt = ScrollEvent {
      x,
      y,
      delta_x,
      delta_y,
      phase,
      shift: false,
      ctrl: false,
      alt: false,
      meta: false,
      notched: false,
      source,
      target_id,
      control: EventControl::new(),
    };

    match evt.phase {
      ScrollPhase::Start => {
        for handler in &node.events.on_scroll_start {
          handler.call(&evt);
          if evt.immediate_propagation_stopped() {
            break;
          }
        }
      }
      ScrollPhase::Scroll => {
        for handler in &node.events.on_scroll {
          handler.call(&evt);
          if evt.immediate_propagation_stopped() {
            break;
          }
        }
      }
      ScrollPhase::End => {
        for handler in &node.events.on_scroll_end {
          handler.call(&evt);
          if evt.immediate_propagation_stopped() {
            break;
          }
        }
      }
    }
  }

  fn dispatch_scroll_reach_handlers_for_node(
    &self,
    target_id: NodeId,
    x: f32,
    y: f32,
    delta_x: f32,
    delta_y: f32,
    phase: ScrollPhase,
    previous_scroll_y: f32,
    previous_max_scroll_y: f32,
    source: ScrollSource,
  ) {
    let Some(root) = &self.root else {
      return;
    };
    let Some(node) = find_node_by_id(root, target_id) else {
      return;
    };
    let Some((state, _)) = node.scroll_container() else {
      return;
    };

    let next_scroll_y = state.scroll_y();
    let next_max_scroll_y = (state.content_height() - state.viewport_height()).max(0.0);
    let reached_top = previous_scroll_y > 2.0 && next_scroll_y <= 2.0;
    let reached_bottom = next_max_scroll_y > 0.0
      && previous_scroll_y < previous_max_scroll_y - 2.0
      && next_scroll_y >= next_max_scroll_y - 2.0;

    if !reached_top && !reached_bottom {
      return;
    }

    let evt = ScrollEvent {
      x,
      y,
      delta_x,
      delta_y,
      phase,
      shift: false,
      ctrl: false,
      alt: false,
      meta: false,
      notched: false,
      source,
      target_id,
      control: EventControl::new(),
    };

    if reached_top {
      for handler in &node.events.on_scroll_reach_top {
        handler.call(&evt);
        if evt.immediate_propagation_stopped() {
          break;
        }
      }
    }

    if reached_bottom {
      for handler in &node.events.on_scroll_reach_bottom {
        handler.call(&evt);
        if evt.immediate_propagation_stopped() {
          break;
        }
      }
    }
  }

  pub fn resolve_quads(&self, result: &LayoutResult) -> Vec<Quad> {
    match &self.root {
      Some(root) => self.layout_engine.resolve_quads(root, result),
      None => vec![],
    }
  }

  pub fn resolve_quads_with_viewport(&self, result: &LayoutResult, viewport: ClipRect) -> Vec<Quad> {
    match &self.root {
      Some(root) => self.layout_engine.resolve_quads_with_viewport(root, result, viewport),
      None => vec![],
    }
  }

  /// What the last layout paints, in paint order: one [`Quad`] per fill,
  /// border, shadow, text run, image and caret, at absolute logical positions
  /// and clipped to the viewport the way a pass draws them. Empty before the
  /// first pass.
  ///
  /// It needs no window or render engine, so a test can run
  /// [`Tree::pass_headless`] and check what an element paints that the
  /// element tree does not show, such as a control's own fill:
  ///
  /// ```
  /// use lurq::{
  ///   app::{App, Tree},
  ///   components::Rect,
  ///   layout::quad::QuadContent,
  ///   node::color::Color,
  /// };
  ///
  /// let mut tree = Tree::new();
  /// tree.set_root(Rect::new(100.0, 50.0).background(Color::from_hex("#22c55e")));
  /// tree.pass_headless(&mut App::new());
  /// let fills: Vec<Color> = tree
  ///   .painted_quads()
  ///   .iter()
  ///   .filter_map(|quad| match quad.content {
  ///     QuadContent::Rect { color, .. } => Some(color),
  ///     _ => None,
  ///   })
  ///   .collect();
  /// assert_eq!(fills, [Color::from_hex("#22c55e")]);
  /// ```
  pub fn painted_quads(&self) -> Vec<Quad> {
    let Some(result) = &self.last_layout else {
      return Vec::new();
    };
    let scale = self.scale_factor();
    let viewport = ClipRect::rect(
      0.0,
      0.0,
      self.viewport_physical.width / scale,
      self.viewport_physical.height / scale,
    );
    self.resolve_quads_with_viewport(result, viewport)
  }

  /// Whether every canvas the tree lays out from now on is drawn on the CPU, as
  /// [`Canvas::software`](crate::components::Canvas::software) draws one: what a test that reads a canvas's pixels
  /// ([`CanvasHandle::snapshot`](crate::canvas::CanvasHandle::snapshot)) wants of a canvas it does not build itself,
  /// a chart's plot. Set it before the canvas is first laid out: its surface is made with its size.
  #[cfg(feature = "canvas")]
  pub fn set_software_canvases(&mut self, software: bool) {
    self.software_canvases = software;
  }

  #[doc(hidden)]
  pub fn set_layout_constraints_override(&mut self, constraints: Option<Constraints>) {
    self.layout_constraints_override = constraints;
    self.last_layout = None;
    self.cached_render_list = None;
  }

  #[doc(hidden)]
  pub fn last_layout(&self) -> Option<&LayoutResult> {
    self.last_layout.as_deref()
  }

  /// The theme's corner radii, as layout resolves the nodes' radii: what hit
  /// testing cuts rounded clips with.
  #[cfg(feature = "mcp")]
  pub(crate) fn theme_radii(&self) -> std::cell::Ref<'_, crate::app::theme::ThemeRadii> {
    self.layout_engine.radii()
  }

  /// Benchmarks only: runs the layout engine over the root under the
  /// viewport's tight constraints, without the rest of a pass (overlays,
  /// hit-testing, focus, quads). `force_dirty` lays every node out again.
  #[doc(hidden)]
  pub fn bench_layout_only(&mut self, app: &mut App, force_dirty: bool) -> Option<LayoutResult> {
    self
      .bench_layout_only_shared(app, force_dirty)
      .map(|result| result.as_ref().clone())
  }

  /// Benchmarks only: the same engine pass, retaining its shared snapshot
  /// instead of copying the root's children into an owned result.
  #[doc(hidden)]
  pub fn bench_layout_only_shared(&mut self, app: &mut App, force_dirty: bool) -> Option<Arc<LayoutResult>> {
    let root = self.root.as_ref()?;
    let constraints = self
      .layout_constraints_override
      .unwrap_or_else(|| Constraints::tight(self.viewport_logical()));
    self.layout_engine.set_theme(app.theme());
    self.layout_engine.set_direction(app.shared.direction.get_untracked());
    Some(
      self
        .layout_engine
        .compute(&mut app.shared.glyph_engine.lock(), root, constraints, force_dirty),
    )
  }

  /// The text selected in the selectable texts (`Text::selectable`,
  /// `MarkdownProps::selectable`) as of the last pass, as Ctrl+C copies it:
  /// the texts drawn side by side on one line, in x order; texts stacked
  /// below each other one line each; what a Markdown paragraph draws as
  /// presentation (a link's isolate marks and trailing runs) left out. `None`
  /// when nothing is selected. A text input keeps its own selection
  /// (`TextInputHandle::selected_text`); this does not read it.
  pub fn selected_text(&self) -> Option<String> {
    selected_selectable_text(self.root.as_ref()?, self.last_layout.as_ref()?)
  }

  #[cfg(feature = "mcp")]
  pub(crate) fn layout_is_stale(&self) -> bool {
    self.tree_rebuilt_since_layout
  }

  fn can_reuse_cached_render_list(&self, reasons: PassReasons) -> bool {
    if self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      return false;
    }
    if !reasons.scheduled_redraw && !reasons.timeline_active && !reasons.continuous_redraw_image {
      return false;
    }
    if reasons.redraw_requested
      || reasons.future_completed
      || reasons.pending_click
      || reasons.input_interaction
      || reasons.text_input_caret
      || reasons.theme_changed
      || reasons.component_dirty
      || reasons.element_ref_dirty
      || reasons.layout_dirty
    {
      return false;
    }
    // A wheel's scroll on its way moves the content with the pass, its last step included.
    if self.perf_overlay_enabled || self.autoscroll.is_some() || !self.wheel_scrolls.is_empty() {
      return false;
    }
    // An animation or a transition that draws something else by now is stepped by the layout, which a kept list
    // skips. A pass asked for by the timeline comes with a redraw request, but one asked for by something else
    // does not: a playing video's frame (the shell draws those at the display's pace and asks for no timeline
    // frame meanwhile) or an image's next frame. Kept, the list would draw a sidebar's collapse where it was when
    // something last laid the window out, and the transition would move only then. A timeline waiting out a delay
    // or a step changes nothing yet, and the list is still the frame.
    if self.next_timeline_change().is_some_and(|at| at <= self.now()) {
      return false;
    }
    #[cfg(feature = "devtools")]
    if self.devtools_is_open() || self.debug_overlay_node_path.is_some() {
      return false;
    }
    self.root.as_ref().is_some_and(|root| !root.has_render_dirty())
  }

  #[cfg(feature = "raster")]
  fn should_store_cached_render_list(&self) -> bool {
    if self.perf_overlay_enabled {
      return false;
    }
    #[cfg(feature = "devtools")]
    if self.devtools_is_open() || self.debug_overlay_node_path.is_some() {
      return false;
    }
    true
  }

  fn try_render_cached_render_list(
    &mut self,
    app: &mut App,
    clear_color: Color,
    window: WindowHandle<'_>,
    display: DisplayHandle<'_>,
    reasons: PassReasons,
  ) -> Option<bool> {
    if self.root_ctx.as_ref().is_some_and(Ctx::has_element_request) || !self.pending_scroll_into_view.is_empty() {
      return None;
    }
    if !self.can_reuse_cached_render_list(reasons) {
      log_render_list_cache_miss_timeline("gate", reasons);
      return None;
    }
    let Some(mut cached) = self.cached_render_list.take() else {
      log_render_list_cache_miss_timeline("empty", reasons);
      return None;
    };

    self.needs_redraw = false;
    cached.list.clear_color = clear_color;
    #[cfg(feature = "raster")]
    self.refresh_cached_image_frames(&mut cached, Instant::now());
    let rect_count = cached.list.rects.len();
    let glyph_count = cached.list.glyphs.len();
    #[cfg(feature = "raster")]
    let image_count = cached.list.images.len();
    #[cfg(not(feature = "raster"))]
    let image_count = 0;

    let gpu_wall_start = Instant::now();
    let _gpu_start = profile_scope!();
    let scale_factor = self.scale_factor();
    let transparent = self.window.transparent();
    let Some(render_engine) = &mut self.render_engine else {
      self.cached_render_list = Some(cached);
      return Some(false);
    };
    render_engine.set_scale_factor(scale_factor);
    render_engine.set_transparent(transparent);
    #[cfg(feature = "perf_profile")]
    let _render_phase = self.profiling.context.phase(crate::app::profiler::Phase::Render);
    #[cfg(feature = "canvas")]
    {
      let _canvas_start = profile_scope!();
      #[cfg(feature = "perf_profile")]
      let _canvas_phase = self
        .profiling
        .context
        .phase(crate::app::profiler::Phase::CanvasPreparation);
      render_engine.prepare_canvases(&self.canvas_registry);
      #[cfg(feature = "perf_profile")]
      self.profiling.canvas_preparation(profile_elapsed!(_canvas_start));
    }
    // The list holds the atlas only while it is drawn (`release_atlas_pixels`).
    cached.list.atlas = app.shared.glyph_engine.lock().atlas();
    // No capture is taken from a cached list: one an engine still holds from
    // a frame it could not render is failed here rather than taken from this
    // frame, whose content (and sensitive text) it was not prepared for.
    let rendered = {
      #[cfg(feature = "screenshot")]
      {
        render_engine.render_with_capture(&cached.list, window, display, None)
      }
      #[cfg(not(feature = "screenshot"))]
      {
        render_engine.render(&cached.list, window, display)
      }
    };
    release_atlas_pixels(&mut cached.list);
    if !rendered {
      self.cached_render_list = Some(cached);
      return Some(false);
    }
    // As in a full pass: a transparent window drawn by an engine without alpha is drawn again, on its page.
    if cached.list.clear_color.a() == 0 && self.window.transparent() && render_engine.presents_alpha() == Some(false) {
      self.needs_redraw = true;
    }
    #[cfg(feature = "perf_profile")]
    if render_engine.draws_later() {
      self.profiling.render_deferred();
    } else {
      self.profiling.presented(Instant::now());
    }
    let gpu_wall_dur = gpu_wall_start.elapsed();
    let _gpu_dur = profile_elapsed!(_gpu_start);
    #[cfg(feature = "perf_profile")]
    drop(_render_phase);
    let renderer_wants_redraw = render_engine.wants_redraw();

    profile_if! {
      let render_profile = render_engine.last_profile();
      self.last_profile = FrameProfile {
        gpu_submit: _gpu_dur,
        render: render_profile.unwrap_or_default(),
        render_profile_available: render_profile.is_some(),
        total: _gpu_dur,
        rect_count: cached.list.rects.len(),
        glyph_count: cached.list.glyphs.len(),
        memory: self.cached_memory_profile(app),
        ..FrameProfile::default()
      };
      crate::app::profiler::notify_frame_profile(&self.last_profile);
    }

    if renderer_wants_redraw {
      self.needs_redraw = true;
    }

    self.cached_render_list = Some(cached);
    self.scheduled_redraw_due = false;
    self.frame_count += 1;
    log_render_list_cache_hit_timeline(reasons, gpu_wall_dur, rect_count, glyph_count, image_count);
    #[cfg(feature = "devtools")]
    self.sync_devtools();
    Some(true)
  }

  #[cfg(feature = "raster")]
  fn refresh_cached_image_frames(&mut self, cached: &mut CachedRenderList, now: Instant) {
    for (image, source) in cached.list.images.iter_mut().zip(cached.image_sources.iter()) {
      let Some(source) = source else {
        continue;
      };
      let frame = source.frame_at(now);
      if source.requires_continuous_redraw() {
        log_draw_image_timeline_sampled(
          &IMAGE_REFRESH_TIMELINE_LAST_INFO_MS,
          "refresh",
          source.id(),
          frame.version,
          frame.frame_index,
        );
      }
      if let Some(next_frame_at) = frame.next_frame_at
        && !source.requires_continuous_redraw()
      {
        self.request_redraw_at(next_frame_at);
      }
      image.frame_index = frame.frame_index;
      image.version = frame.version;
      image.data = frame.data;
      image.animation_frames = frame.animation_frames;
      image.native = frame.native;
      image.image_width = frame.width;
      image.image_height = frame.height;
      image.image_format = frame.format;
    }
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn draw_debug_overlay_over_node(&mut self, path: Vec<usize>) -> bool {
    self.set_debug_overlay_node_path(Some(path))
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn clear_debug_overlay(&mut self) -> bool {
    self.set_debug_overlay_node_path(None)
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  pub(crate) fn debug_overlay_node_at(&mut self, x: f32, y: f32) -> Option<Vec<usize>> {
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    let root = self.root.as_ref()?;
    let result = self.last_layout.as_ref()?;
    let scale = self.scale_factor();
    let mut hits = Vec::new();
    crate::app::hit_test::hit_test_tree_inspecting(
      root,
      result,
      0.0,
      0.0,
      x / scale,
      y / scale,
      &self.layout_engine.radii(),
      &mut hits,
    );
    let node = hits.first()?.0;
    find_path_by_id(root, node.node_id())
  }

  #[cfg(feature = "devtools")]
  #[cfg_attr(not(feature = "winit"), allow(dead_code))]
  fn set_debug_overlay_node_path(&mut self, path: Option<Vec<usize>>) -> bool {
    if self.debug_overlay_node_path == path {
      return false;
    }
    self.debug_overlay_node_path = path;
    self.needs_redraw = true;
    true
  }

  fn rebuild_if_dirty(&mut self) {
    if self.flush_dirty() {
      // What was built may take every key now, or no longer.
      self.note_key_capture();
    }
  }

  /// Builds again what is dirty, until nothing is or the passes run out. Returns whether anything was built.
  fn flush_dirty(&mut self) -> bool {
    const MAX_REACTIVE_FLUSH_PASSES: usize = 8;

    for pass in 0..MAX_REACTIVE_FLUSH_PASSES {
      if self.root_ctx.as_ref().is_some_and(Ctx::is_dirty) {
        self.rebuild();
      } else if self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
        self.refresh_dirty_subtrees();
      } else if pass > 0 {
        tracing::debug!(
          target: "lurq::reactivity",
          "[lurq:reactivity] dirty flush settled passes={}",
          pass
        );
        return true;
      } else {
        return false;
      }
    }

    if self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      tracing::debug!(
        target: "lurq::reactivity",
        "[lurq:reactivity] dirty flush capped passes={} dirty_after_cap=true",
        MAX_REACTIVE_FLUSH_PASSES
      );
      self.needs_redraw = true;
    }
    true
  }

  /// Lays out what was rebuilt since the last layout, before a press, a
  /// release or a wheel hit-tests: a pointer move just before may have
  /// rebuilt components (a hover that opens a box, pushes a row away) that no
  /// frame laid out yet. Hit-testing the layout of the frame before sends the
  /// input to what that frame showed, and drops a wheel over a scroll box that
  /// has no layout yet. The layout is the one the next frame would run (with
  /// a reveal and the hover it moves), which then has nothing left to lay out.
  fn lay_out_rebuilt_for_input(&mut self) {
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    if !self.tree_rebuilt_since_layout || self.root.is_none() || self.last_layout.is_none() {
      return;
    }
    let Some(mut app) = self.root_ctx.as_ref().and_then(Ctx::app_handle) else {
      return;
    };
    self.transition_engine.begin_pass();
    self.animation_engine.begin_pass();
    let mut laid_out = self.update_layout(&mut app);
    if self.resolve_pending_scroll_into_view() {
      laid_out |= self.update_layout(&mut app);
    }
    if laid_out && self.refresh_hover_at_pointer() {
      self.update_layout(&mut app);
    }
  }

  fn apply_reactive_updates_after_event(&mut self) {
    self.write_requested_copies();
    if self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      self.needs_redraw = true;
      {
        crate::app::profile_support::frame_section!("ul:rebuild");
        self.rebuild_if_dirty();
      }
    }
    {
      crate::app::profile_support::frame_section!("ul:focus_request");
      self.apply_focus_request();
    }
    // A command an Edit menu's item or a tool asked for runs on what has the focus once the event is done and the
    // focus it moved is where it goes (a menu that closed gave it back), and what it changed is rendered.
    if self.run_requested_edits() && self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
      self.apply_focus_request();
    }
    // Going back or forward, asked for without input (a menu's item, a stack's back button), as an edit is.
    if self.run_requested_navigations() && self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
      self.apply_focus_request();
    }
    if let Some((group, key)) = self.pressed_focus_key.take() {
      self.focus_keyed_in_group(group, &key, false);
    }
    {
      crate::app::profile_support::frame_section!("interaction_groups");
      self.refresh_interaction_groups();
    }
  }

  /// Writes what the app asked to be put on the clipboard (`WindowHandle::copy_to_clipboard`), in order.
  fn write_requested_copies(&mut self) {
    for (text, done) in self.window.take_copies() {
      let written = self.write_clipboard_text(&text);
      if let Some(done) = done {
        done(written);
      }
    }
  }

  fn reset_text_input_caret_blink(&mut self) {
    self.text_input_caret_blink_started_at = self.now();
    self.set_text_input_caret_visible(true);
  }

  fn update_text_input_caret_blink(&mut self, now: Instant, theme_caret_mode: CaretMode) {
    if !self.has_focused_blinking_text_input(theme_caret_mode) {
      self.set_text_input_caret_visible(true);
      return;
    }

    let interval_ms = TEXT_INPUT_CARET_BLINK_INTERVAL.as_millis().max(1);
    let phase = now.duration_since(self.text_input_caret_blink_started_at).as_millis() / interval_ms;
    self.set_text_input_caret_visible(phase.is_multiple_of(2));
    // Nothing else redraws an idle window: without a redraw at the next
    // toggle the shell never repainted the caret, so it never blinked.
    let next_toggle = self.text_input_caret_blink_started_at + TEXT_INPUT_CARET_BLINK_INTERVAL * (phase as u32 + 1);
    self.request_redraw_at(next_toggle);
  }

  /// Tells the focused input's caret handlers where its caret is, where it moved since they were told.
  fn tell_text_input_caret(&mut self) {
    let Some(root) = self.root.as_ref() else {
      return;
    };
    let state = self
      .focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| self.focused_node.and_then(|id| find_node_by_id(root, id)))
      .and_then(|node| match node.node_kind() {
        NodeKind::TextInput { state, .. } => Some(state.clone()),
        _ => None,
      });
    if let Some(state) = state {
      state.tell_caret();
    }
  }

  fn set_text_input_caret_visible(&mut self, visible: bool) {
    if self.text_input_caret_visible != visible {
      self.text_input_caret_visible = visible;
      self.needs_redraw = true;
    }
    self.layout_engine.set_text_input_caret_visible(visible);
  }

  /// Whether keyboard focus currently sits on a text input — stamped onto
  /// [`KeyboardEvent`]s so global-shortcut handlers can step aside while the
  /// user is typing.
  fn text_input_focused(&self) -> bool {
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    self
      .focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| self.focused_node.and_then(|id| find_node_by_id(root, id)))
      .is_some_and(|node| matches!(node.node_kind(), NodeKind::TextInput { .. }))
  }

  /// Whether what has the keyboard's focus does a thing of its own with Enter: a button, a paragraph's link, a
  /// select, or a text input of several lines. Stamped onto [`KeyboardEvent`]s for a handler that gives Enter a
  /// meaning around them.
  fn focus_takes_enter(&self) -> bool {
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    let Some(node) = self
      .focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| self.focused_node.and_then(|id| find_node_by_id(root, id)))
    else {
      return false;
    };
    if node.button_kind_value().is_some() {
      return true;
    }
    match node.node_kind() {
      NodeKind::TextInput { state, .. } => state.overflow() == TextInputOverflow::Multiline,
      NodeKind::Select { .. } => true,
      #[cfg(feature = "markdown")]
      NodeKind::InlineLink { .. } => true,
      _ => false,
    }
  }

  fn has_focused_blinking_text_input(&self, theme_caret_mode: CaretMode) -> bool {
    let Some(focused) = self.focused_node else {
      return false;
    };
    let Some(root) = self.root.as_ref() else {
      return false;
    };
    self
      .focused_path
      .as_deref()
      .and_then(|path| find_node_by_path(root, path))
      .or_else(|| find_node_by_id(root, focused))
      .is_some_and(|node| {
        matches!(node.node_kind(), NodeKind::TextInput { .. })
          && node.caret_mode_value().unwrap_or(theme_caret_mode) == CaretMode::Blinking
      })
  }

  fn update_perf_overlay_stats(&mut self) {
    if !self.perf_overlay_enabled {
      return;
    }

    let frame_count = self.frame_count;
    if frame_count > self.perf_overlay_last_seen_frame {
      self.perf_overlay_frames_since_sample += frame_count - self.perf_overlay_last_seen_frame;
      self.perf_overlay_last_seen_frame = frame_count;
    }

    let now = Instant::now();
    let elapsed = now.duration_since(self.perf_overlay_last_sample);
    if elapsed >= PERF_SAMPLE_INTERVAL {
      // Without `perf_profile` the profiling fields are compiled out and the default fills them.
      #[allow(clippy::needless_update)]
      let stats = PerfMeterStats {
        fps: (self.perf_overlay_frames_since_sample as f32 / elapsed.as_secs_f32()).round() as u32,
        #[cfg(feature = "perf_profile")]
        total_ms: ms(self.last_profile.total),
        #[cfg(feature = "perf_profile")]
        layout_ms: ms(self.last_profile.layout),
        #[cfg(feature = "perf_profile")]
        quad_resolve_ms: ms(self.last_profile.quad_resolve),
        #[cfg(feature = "perf_profile")]
        glyph_ms: ms(self.last_profile.glyph_rasterize),
        #[cfg(feature = "perf_profile")]
        render_cpu_ms: ms(self.last_profile.render.active_total()),
        #[cfg(feature = "perf_profile")]
        render_acquire_ms: ms(self.last_profile.render.acquire),
        #[cfg(feature = "perf_profile")]
        render_upload_ms: ms(self.last_profile.render.upload_total()),
        #[cfg(feature = "perf_profile")]
        render_encode_ms: ms(self.last_profile.render.encode),
        #[cfg(feature = "perf_profile")]
        render_submit_ms: ms(self.last_profile.render.submit),
        #[cfg(feature = "perf_profile")]
        render_present_ms: ms(self.last_profile.render.present),
        #[cfg(feature = "perf_profile")]
        quad_count: self.last_profile.quad_count,
        #[cfg(feature = "perf_profile")]
        glyph_count: self.last_profile.glyph_count,
        ..PerfMeterStats::default()
      };
      self.perf_overlay_stats = stats;
      self.perf_overlay_frames_since_sample = 0;
      self.perf_overlay_last_sample = now;
    }
  }

  /// Refreshes dirty subtrees while a refresh replaces something, up to as
  /// many times as a pass flushes: a refreshed component may mark others (a
  /// provider's readers, through `propagate_contexts`), which a single
  /// refresh leaves for the next. A lookup between passes sees the settled
  /// subtrees; a dirty root itself waits for the pass, as it did.
  pub(crate) fn refresh_dirty_subtrees_settled(&mut self) {
    const MAX_REFRESH_PASSES: usize = 8;
    for _ in 0..MAX_REFRESH_PASSES {
      if !self.root_ctx.as_ref().is_some_and(Ctx::any_dirty) || !self.refresh_dirty_subtrees() {
        return;
      }
    }
  }

  /// Returns whether a subtree was replaced.
  pub(crate) fn refresh_dirty_subtrees(&mut self) -> bool {
    #[cfg(feature = "perf_profile")]
    let mut _profile_update = self
      .profiling
      .context
      .update(crate::app::profiler::UiUpdateKind::SubtreeRefresh);
    let (replacements, dirty_after_refresh) = match &mut self.root_ctx {
      Some(ctx) => {
        let replacements = {
          crate::app::profile_support::frame_section!("refresh:components");
          ctx.refresh_dirty_subtrees()
        };
        let dirty_after_refresh = ctx.any_dirty();
        (replacements, dirty_after_refresh)
      }
      None => return false,
    };

    if replacements.is_empty() {
      if dirty_after_refresh {
        tracing::debug!(
          target: "lurq::reactivity",
          "[lurq:reactivity] dirty refresh left pending work without replacements"
        );
        self.needs_redraw = true;
      }
      return false;
    }
    #[cfg(feature = "perf_profile")]
    _profile_update.commit();

    if dirty_after_refresh {
      tracing::debug!(
        target: "lurq::reactivity",
        "[lurq:reactivity] dirty refresh left pending work replacements={}",
        replacements.len()
      );
    }

    if let Some(root) = &mut self.root {
      let ctx = self.root_ctx.as_ref();
      let cached = |slot: u64| ctx.and_then(|ctx| ctx.cached_output_of(slot));
      crate::app::profile_support::frame_section!("refresh:replace_slots");
      for (slot_id, replacement) in replacements {
        replace_live_component_slot_everywhere(root, slot_id, replacement, &self.id_gen, &cached);
      }
    }

    {
      crate::app::profile_support::frame_section!("ul:begin_leaving");
      self.begin_leaving_children();
    }
    self.tree_rebuilt_since_layout = true;
    self.cached_render_list = None;
    self.needs_redraw = true;
    {
      crate::app::profile_support::frame_section!("refresh:interaction");
      self.reapply_interaction_state();
    }
    {
      crate::app::profile_support::frame_section!("ul:focus_request");
      self.apply_focus_request();
    }
    true
  }

  pub fn register_keyframes(&mut self, keyframes: Keyframes) {
    self.animation_engine.register_keyframes(keyframes);
    // A node may already play them: its run waits for its frames and asks for no frame of its own.
    self.needs_redraw = true;
  }

  /// Registers keyframes whose runs all play in phase, on the process's animation clock
  /// ([`crate::animation::clock_origin`]): every node playing them, in this window or another, shows the same
  /// pose however late it mounted, and a `Steps` animation shown many times draws one frame per step. See
  /// [`AnimationEngine::register_keyframes_in_phase`] for how direction and `delay` play in phase.
  pub fn register_keyframes_in_phase(&mut self, keyframes: Keyframes) {
    self.animation_engine.register_keyframes_in_phase(keyframes);
    self.needs_redraw = true;
  }

  /// Ticks animations and transitions at `now` in every pass instead of at the moment the pass runs, and reads
  /// the wheel's axis lock ([`WHEEL_AXIS_LOCK_WINDOW`]) at `now` too, until set back to `None`. A mouse wheel's
  /// scroll ([`Tree::wheel`]) starts at `now` and is stepped at it. For tests that drive time explicitly; a
  /// shell paces its frames on the wall clock.
  #[doc(hidden)]
  pub fn set_animation_clock(&mut self, now: Option<Instant>) {
    self.animation_clock = now;
  }

  /// Sets the time presses are given at, in place of the wall clock, until set back to `None`: what a double
  /// press, a double or triple click in text and a click held back for a double click are measured by, and the
  /// time a pointer's events carry. For tests that tell a second press from a first on a clock of their own; a
  /// shell leaves it alone.
  #[doc(hidden)]
  pub fn set_press_clock(&mut self, now: Option<Instant>) {
    self.press_clock = now;
  }

  /// The clock of presses [`set_press_clock`](Self::set_press_clock) set, if one is.
  pub fn press_clock(&self) -> Option<Instant> {
    self.press_clock
  }

  /// The clock of presses: the one [`Self::set_press_clock`] set, or the wall clock.
  fn press_now(&self) -> Instant {
    self.press_clock.unwrap_or_else(Instant::now)
  }

  /// Has every `Timeout` and `Interval` started or restarted on this thread from now on count its delay from
  /// `now`, until set back to `None`. With [`Self::tick_timers_at`] a test then fires timers at moments counted
  /// from its own clock: which of two timers has run out does not depend on how long the machine took between
  /// starting them and the tick. For tests that drive time explicitly; a shell's timers run on the wall clock.
  #[doc(hidden)]
  pub fn set_timer_clock(&mut self, now: Option<Instant>) {
    crate::app::ctx::set_timer_clock(now);
  }

  /// The runtime's clock: the one [`Self::set_animation_clock`] set, or the wall clock.
  fn now(&self) -> Instant {
    self.animation_clock.unwrap_or_else(Instant::now)
  }

  /// The vertical delta a wheel or swipe event belongs to, for telling a
  /// mostly vertical gesture from a sideways one: the event's own, or, for an
  /// event without one, the vertical delta seen within
  /// [`WHEEL_AXIS_LOCK_WINDOW`] at the same pointer. Windows delivers a
  /// precision touchpad's slanted swipe as separate vertical and horizontal
  /// events (`WM_MOUSEWHEEL`, `WM_MOUSEHWHEEL`), so a horizontal event alone
  /// says nothing about the gesture's slant; a mouse's Shift+wheel, with no
  /// vertical wheel just before it at that spot, is sideways. An event with a
  /// vertical delta is remembered until the window passes.
  fn wheel_gesture_vertical(&mut self, x: f32, y: f32, delta_y: f32) -> f32 {
    let now = self.now();
    if delta_y != 0.0 {
      self.recent_vertical_wheel = Some(RecentVerticalWheel {
        at: now,
        x,
        y,
        delta: delta_y,
      });
      return delta_y;
    }
    match self.recent_vertical_wheel {
      Some(recent)
        if now.duration_since(recent.at) <= WHEEL_AXIS_LOCK_WINDOW
          && (recent.x - x).powi(2) + (recent.y - y).powi(2) <= WHEEL_AXIS_LOCK_DISTANCE * WHEEL_AXIS_LOCK_DISTANCE =>
      {
        recent.delta
      }
      _ => 0.0,
    }
  }

  /// Whether what an observer of a rect before paint did asks for the frame to be laid out again: a component it
  /// made dirty, or an element whose ref it gave another size.
  fn changed_before_paint(&self) -> bool {
    self.root_ctx.as_ref().is_some_and(Ctx::any_dirty)
      || self.root.as_ref().is_some_and(has_dirty_element_ref_recursive)
  }

  fn update_layout(&mut self, app: &mut App) -> bool {
    // The looks of tokens on their way are laid out for this frame's moment.
    crate::node::node_kind::text_input::token_fade::begin_frame(self.now());
    let component_dirty_before_rebuild = self.root_ctx.as_ref().is_some_and(Ctx::any_dirty);
    self.transition_engine.begin_frame();
    self.animation_engine.begin_frame();
    {
      crate::app::profile_support::frame_section!("ul:autoscroll");
      self.step_autoscroll();
      self.step_drag_autoscroll();
    }
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    {
      crate::app::profile_support::frame_section!("ul:focus_request");
      self.apply_focus_request();
    }
    {
      crate::app::profile_support::frame_section!("ul:rebuild");
      self.rebuild_if_dirty();
    }
    {
      crate::app::profile_support::frame_section!("ul:leaving");
      self.drop_leaving_children(self.now());
    }
    {
      crate::app::profile_support::frame_section!("ul:dynamic_content");
      self.sync_dynamic_content();
    }
    #[cfg(all(feature = "image", feature = "http"))]
    let image_resources_changed = self.resolve_resource_images(app);
    #[cfg(not(all(feature = "image", feature = "http")))]
    let image_resources_changed = false;
    #[cfg(feature = "image")]
    let image_resources_changed = self.resolve_loading_images() || image_resources_changed;
    // What nobody waits for any more is let go: the loads of components that are gone.
    app.shared.loader.sweep();
    #[cfg(all(feature = "canvas", feature = "http"))]
    let svg_resources_changed = self.resolve_resource_svgs(app);
    #[cfg(not(all(feature = "canvas", feature = "http")))]
    let svg_resources_changed = false;

    let now = self.animation_clock.unwrap_or_else(Instant::now);
    let had_overlay_host = self
      .root
      .as_ref()
      .is_some_and(|root| root.has_synthetic_role(SyntheticNodeRole::OverlayHost));
    let had_active_overlays = self
      .root
      .as_ref()
      .is_some_and(|root| root.has_synthetic_role(SyntheticNodeRole::OverlayHost) && root.children.len() > 1);
    // Transitions read the colors, widths and shadows nodes head to against the theme's roles.
    self.transition_engine.set_theme(app.theme());
    // The app's keyframes, set on its theme, are played as lurq's own are.
    self.animation_engine.take_theme_keyframes(app.theme());
    let mut animation_layout_changed = false;
    if had_overlay_host && !had_active_overlays {
      if let Some(root) = self.root.as_mut()
        && let Some(base) = root.children.first_mut()
      {
        animation_layout_changed |= self.transition_engine.tick(base, now);
        animation_layout_changed |= self.animation_engine.tick(base, now);
      }
    } else if !had_overlay_host && let Some(root) = self.root.as_mut() {
      {
        crate::app::profile_support::frame_section!("ul:transition_tick");
        animation_layout_changed |= self.transition_engine.tick(root, now);
      }
      {
        crate::app::profile_support::frame_section!("ul:animation_tick");
        animation_layout_changed |= self.animation_engine.tick(root, now);
      }
    }

    if let Some(root) = self.root.as_ref() {
      let constraints = self
        .layout_constraints_override
        .unwrap_or_else(|| Constraints::tight(self.viewport_logical()));
      let theme_version = self
        .root_ctx
        .as_ref()
        .map(|ctx| ctx.theme().version())
        .unwrap_or_else(|| app.theme().version());
      self.layout_engine.set_direction(app.shared.direction.get_untracked());
      let theme_changed = self.last_theme_version != theme_version || self.layout_engine.surroundings_changed();
      let has_active_overlays = root.has_synthetic_role(SyntheticNodeRole::OverlayHost) && root.children.len() > 1;
      {
        crate::app::profile_support::frame_section!("ul:layout_tracking");
        root.prepare_layout_tracking();
      }
      let has_dirty_element_ref = {
        crate::app::profile_support::frame_section!("ul:dirty_element_ref_walk");
        has_dirty_element_ref_recursive(root)
      };
      let has_pending_layout_dirty = {
        crate::app::profile_support::frame_section!("ul:pending_layout_dirty_walk");
        has_pending_layout_dirty_recursive(root)
      };
      let has_runtime_layout_state = {
        crate::app::profile_support::frame_section!("ul:runtime_layout_state_walk");
        has_runtime_layout_state_recursive(root)
      };
      let has_active_timeline = {
        crate::app::profile_support::frame_section!("ul:active_timeline");
        self.has_active_timeline()
      };
      let tree_rebuilt_since_layout = self.tree_rebuilt_since_layout;
      let has_render_dirty_timeline_target = {
        crate::app::profile_support::frame_section!("ul:timeline_target_walk");
        self.cached_render_list.is_none() && has_timeline_target_recursive(root)
      };
      let has_last_layout = self.last_layout.is_some();
      let root_cache_contains = root.layout_cache.contains(constraints);
      let root_render_dirty = root.has_render_dirty();
      let component_dirty = component_dirty_before_rebuild || self.root_ctx.as_ref().is_some_and(Ctx::any_dirty);
      if !animation_layout_changed
        && !image_resources_changed
        && !svg_resources_changed
        && !theme_changed
        && !has_active_timeline
        && !tree_rebuilt_since_layout
        && !has_render_dirty_timeline_target
        && !component_dirty
        && !has_dirty_element_ref
        && !has_pending_layout_dirty
        && !has_runtime_layout_state
        && has_last_layout
        && root_cache_contains
        && !self.leaving_layer_due(now)
      {
        self.last_theme_version = theme_version;
        self.layout_engine.settle_theme_scopes();
        #[cfg(feature = "canvas")]
        if let Some(layout) = self.last_layout.as_ref()
          && root.prepare_layout_tracking().canvas
        {
          let offset = root.offset_position().unwrap_or_default();
          update_canvas_placement_recursive(
            root,
            layout,
            &self.layout_engine,
            offset.x,
            offset.y,
            crate::node::transform::Transform2D::IDENTITY,
          );
        }
        {
          crate::app::profile_support::frame_section!("ul:focus_request_inner");
          self.apply_focus_request_inner(true);
        }
        return false;
      }
      if self.has_active_timeline() || component_dirty || has_pending_layout_dirty {
        log_layout_fast_path_miss_timeline(
          animation_layout_changed,
          image_resources_changed,
          svg_resources_changed,
          theme_changed,
          has_active_overlays,
          has_dirty_element_ref,
          has_pending_layout_dirty,
          has_runtime_layout_state,
          has_last_layout,
          root_cache_contains,
          root_render_dirty,
          root.children.len(),
          component_dirty,
        );
      }
    }

    let overlay_parts = {
      crate::app::profile_support::frame_section!("ul:detach_overlay_host");
      self.detach_overlay_host()
    };

    if had_overlay_host && let Some(root) = self.root.as_mut() {
      self.transition_engine.tick(root, now);
      self.animation_engine.tick(root, now);
    }

    if let Some(root) = self.root.as_ref() {
      let constraints = self
        .layout_constraints_override
        .unwrap_or_else(|| Constraints::tight(self.viewport_logical()));
      let theme = self.root_ctx.as_ref().map(Ctx::theme).unwrap_or_else(|| app.theme());
      let theme_version = theme.version();
      // The whole pass, overlays and the overlay host's root included, lays
      // out with the theme as it is now, even if a focus callback below
      // changes it; that change lays out next pass.
      self.layout_engine.set_theme(theme);
      let bold_text = theme.bold_text();
      app.shared.glyph_engine.lock().set_bold_text(bold_text);
      #[cfg(feature = "canvas")]
      let canvas_font = crate::canvas::CanvasFont::from_style(theme.typography().default_style());
      // The theme of the window, or the theme some element of the tree carries, is another one: every
      // node is laid out again.
      let theme_changed = self.last_theme_version != theme_version || self.layout_engine.surroundings_changed();
      if theme_changed {
        // Every node is laid out again, and an element that carries a theme says so as it is: a theme
        // no element carries any more is not watched.
        self.layout_engine.forget_theme_scopes();
      }
      let (mut layout, base_overlay_index) = crate::app::profiler::producer::layout_compute(
        #[cfg(feature = "perf_profile")]
        &mut self.profiling,
        || {
          self.layout_engine.compute_with_overlay_index(
            &mut app.shared.glyph_engine.lock(),
            root,
            constraints,
            theme_changed,
          )
        },
      );
      let focus_return = self.sync_overlay_host_from_layout(
        overlay_parts,
        base_overlay_index,
        &mut app.shared.glyph_engine.lock(),
        constraints,
        theme_changed,
        now,
      );
      // Before a list that leaves lets go of the focus in it: what a closed list's search row gives it back to.
      let search_back = self.closed_select_search();
      {
        crate::app::profile_support::frame_section!("ul:begin_leaving");
        self.begin_leaving_children();
      }
      {
        crate::app::profile_support::frame_section!("ul:release_leaving");
        self.release_input_in_leaving_layers();
      }
      // Focus/blur callbacks may mutate App services; the glyph lock used to
      // construct the overlay host must be released before dispatching them.
      if had_overlay_host
        || self
          .root
          .as_ref()
          .is_some_and(|root| root.has_synthetic_role(SyntheticNodeRole::OverlayHost))
      {
        self.refresh_interaction_state();
      }
      if let Some(anchor) = focus_return {
        self.return_focus_to_anchor(&anchor);
      }
      if let Some(entry) = self.overlay_focus_entry.take() {
        self.focus_layer_entry(FocusTarget {
          input_id: entry,
          event_id: entry,
        });
      }
      if let Some(target) = self.overlay_focus_back.take() {
        self.focus_node(target);
      }
      self.sync_select_search_focus(search_back);
      {
        crate::app::profile_support::frame_section!("ul:modal_focus");
        self.sync_modal_focus();
      }
      {
        crate::app::profile_support::frame_section!("ul:focus_request_inner");
        self.apply_focus_request_inner(true);
      }
      {
        crate::app::profile_support::frame_section!("ul:overlay_subtrees");
        self.tick_overlay_subtrees(now);
      }
      if let Some(root) = self.root.as_ref()
        && root.has_synthetic_role(SyntheticNodeRole::OverlayHost)
      {
        layout = crate::app::profiler::producer::layout_compute(
          #[cfg(feature = "perf_profile")]
          &mut self.profiling,
          || {
            self
              .layout_engine
              .compute(&mut app.shared.glyph_engine.lock(), root, constraints, theme_changed)
          },
        );
      }
      self.last_theme_version = theme_version;
      #[cfg(feature = "canvas")]
      self.canvas_registry.clear();
      #[cfg(feature = "canvas")]
      if let Some(root) = self.root.as_ref() {
        let offset = root.offset_position().unwrap_or_default();
        let canvas_text = app.shared.glyph_engine.lock().canvas_text_engine();
        let canvas_motion = CanvasMotionClock {
          now: self.now(),
          still: self
            .root_ctx
            .as_ref()
            .map(Ctx::theme)
            .unwrap_or_else(|| app.theme())
            .reduced_motion(),
        };
        let _canvas_start = profile_scope!();
        #[cfg(feature = "perf_profile")]
        let _canvas_phase = self
          .profiling
          .context
          .phase(crate::app::profiler::Phase::CanvasRecording);
        bind_canvas_layout_recursive(
          root,
          &layout,
          &self.layout_engine,
          offset.x,
          offset.y,
          crate::node::transform::Transform2D::IDENTITY,
          self.scale_factor,
          &self.window,
          &canvas_font,
          &canvas_text,
          canvas_motion,
          &mut self.canvas_registry,
          self.software_canvases,
        );
        #[cfg(feature = "perf_profile")]
        self.profiling.canvas_recording(profile_elapsed!(_canvas_start));
      }
      // An element nothing scrolls is measured against the window.
      let window = self.viewport_logical();
      let window = Area::new(0.0, 0.0, window.width, window.height);
      if let Some(root) = self.root.as_mut() {
        {
          crate::app::profile_support::frame_section!("ul:element_refs_walk");
          update_element_refs_recursive(root, &layout, 0.0, 0.0, 0.0, 0.0, window);
        }
        {
          crate::app::profile_support::frame_section!("ul:verify_scroll_walk");
          let mut stale = StaleLayout {
            repeats: self.stale_layout_said,
            found: false,
          };
          verify_scroll_offsets(root, &layout, &mut stale);
          self.stale_layout_said = stale.found;
        }
      }
      if let (Some(component), Some(ctx)) = (&self.root_component, &self.root_ctx) {
        let _after_layout_start = profile_scope!();
        #[cfg(feature = "perf_profile")]
        let _after_layout_phase = self
          .profiling
          .context
          .phase(crate::app::profiler::Phase::ComponentAfterLayout);
        // A detailed pass takes a span per component; the one check is here.
        #[cfg(feature = "perf_profile")]
        if let Some(spans) = self.profiling.hook_spans() {
          let _span = spans.enter(ctx.component_name());
          component.after_layout();
          ctx.after_layout_recursive_spans(&spans);
        } else {
          component.after_layout();
          ctx.after_layout_recursive();
        }
        #[cfg(not(feature = "perf_profile"))]
        {
          component.after_layout();
          ctx.after_layout_recursive();
        }
        #[cfg(feature = "perf_profile")]
        self
          .profiling
          .component_after_layout(profile_elapsed!(_after_layout_start));
        if ctx.any_dirty() {
          self.needs_redraw = true;
        }
      }
      if let Some(root) = &self.root {
        {
          crate::app::profile_support::frame_section!("ul:dropped_nodes_walk");
          self.dropped_nodes = tab_navigation::dropped_node_ids(root, &layout);
        }
      }
      self.last_layout = Some(layout);
      self.rest_pages_after_layout();
      self.leave_window_controls();
      {
        crate::app::profile_support::frame_section!("ul:blur_dropped");
        self.blur_focus_in_dropped_child();
      }
      {
        crate::app::profile_support::frame_section!("ul:row_focus");
        self.apply_pending_row_focus();
      }
      self.tree_rebuilt_since_layout = false;
      // All tick walks for this frame ran (base tree + overlay subtrees), so
      // the engines can now drop runs whose nodes left the tree; otherwise an
      // unmounted spinner keeps the timeline "active" and forces this full
      // layout pass every frame forever.
      {
        crate::app::profile_support::frame_section!("ul:transition_finish");
        self.transition_engine.finish_frame();
      }
      {
        crate::app::profile_support::frame_section!("ul:animation_finish");
        self.animation_engine.finish_frame();
      }
      return true;
    }
    false
  }

  fn tick_overlay_subtrees(&mut self, now: Instant) {
    let Some(root) = self.root.as_mut() else {
      return;
    };
    if !root.has_synthetic_role(SyntheticNodeRole::OverlayHost) {
      return;
    }

    for child in root.children.iter_mut().skip(1) {
      self.transition_engine.tick_preserving_active_state(child, now);
      self.animation_engine.tick_preserving_active_state(child, now);
    }
  }

  fn detach_overlay_host(&mut self) -> OverlayHostReuse {
    let Some(root) = self.root.take() else {
      return OverlayHostReuse::default();
    };
    let parts = overlay_host_parts(root);
    self.root = Some(parts.base);
    let mut reuse = OverlayHostReuse {
      old_host: parts.old_host,
      ..OverlayHostReuse::default()
    };
    for (position, layer) in parts.old_overlays.into_iter().enumerate() {
      if layer.is_leaving_layer() {
        reuse.leaving.push((position, layer));
        continue;
      }
      reuse
        .old_overlay_layout_dirty
        .push(has_pending_layout_dirty_recursive(&layer));
      reuse.old_overlay_used.push(false);
      reuse.old_overlay_positions.push(position);
      reuse.old_overlays.push(layer);
    }
    reuse
  }

  fn sync_overlay_host_from_layout(
    &mut self,
    mut old_parts: OverlayHostReuse,
    mut base_overlay_index: OverlayLayoutIndex,
    glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
    constraints: Constraints,
    theme_changed: bool,
    now: Instant,
  ) -> Option<OwnedElementRef> {
    let Some(base) = self.root.take() else {
      old_parts.drop_leaving();
      #[cfg(feature = "canvas")]
      detach_canvases_not_carried(old_parts.unused_canvas_bindings(), None);
      old_parts.free_ids(&self.id_gen);
      self.overlay_dismiss_entries.clear();
      self.overlay_layer_anchors.clear();
      self.overlay_layer_parents.clear();
      self.overlay_focus_movers.clear();
      self.overlay_focus_entry = None;
      self.overlay_layer_origins.clear();
      self.built_focus_modals.clear();
      self.modals_built.clear();
      self.modal_open_order.clear();
      self.overlay_focus_returns.clear();
      self.leaving_layers.clear();
      self.dropdown_anchors.clear();
      self.select_searches.clear();
      self.select_searches_opened.clear();
      return None;
    };

    let viewport = self.viewport_logical();
    // A modal over the whole window is under the title bar the app draws, as the window's content is. What
    // the chrome itself lays over the window, its title bar and its overlays, has all of the window.
    let title_bar = self.window.handle().title_bar_inset().min(viewport.height);
    let mut layers = OverlayLayers::default();
    layers.modals_before = std::mem::take(&mut self.modals_built);
    self.modals_met.clear();
    self.stack_modals_in_open_order(&mut base_overlay_index.overlays);
    let mut dropdown_anchors = std::mem::take(&mut base_overlay_index.dropdown_anchors);
    let mut overlays = build_overlays_from_layout_index(
      base_overlay_index,
      viewport,
      title_bar,
      glyph_engine,
      &self.layout_engine,
      constraints,
      theme_changed,
      now,
      &mut layers,
      #[cfg(feature = "perf_profile")]
      &mut self.profiling,
    );

    let old_origins = std::mem::take(&mut self.overlay_layer_origins);
    let leaving_origins = self.leaving_origins();
    let kept = old_parts.keep_modals(
      &mut overlays,
      std::mem::take(&mut layers.kept_modals),
      &layers.origins,
      &old_origins,
      &self.animation_engine,
    );
    let mut came_back = old_parts.claim(&mut overlays, &layers.origins, 0, &old_origins, &leaving_origins, &kept);
    self.place_again_with_leaving_children(
      &mut overlays,
      &layers.placings,
      viewport,
      glyph_engine,
      constraints,
      theme_changed,
    );

    let mut overlay_index = 0;
    while overlay_index < overlays.len() {
      let mut nested_overlays = if overlays[overlay_index].has_synthetic_role(SyntheticNodeRole::SelectMenu) {
        Vec::new()
      } else {
        let overlay = &overlays[overlay_index];
        // Laid out at the size the host gives it, as it is drawn: a menu's items are as wide as the menu, and a
        // submenu hung from one is placed by the item as it is drawn.
        let layer_constraints = LayoutEngine::absolute_child_constraints(overlay, constraints);
        let (_overlay_layout, mut overlay_layout_index) = crate::app::profiler::producer::layout_compute(
          #[cfg(feature = "perf_profile")]
          &mut self.profiling,
          || {
            self
              .layout_engine
              .compute_with_overlay_index(glyph_engine, overlay, layer_constraints, theme_changed)
          },
        );
        let (origin_x, origin_y) = match overlay.position() {
          Position::Absolute { x, y, .. } => (x, y),
          Position::Static => (0.0, 0.0),
        };
        translate_overlay_layout_index(&mut overlay_layout_index, origin_x, origin_y);
        dropdown_anchors.append(&mut overlay_layout_index.dropdown_anchors);
        self.stack_modals_in_open_order(&mut overlay_layout_index.overlays);
        let nested_entries_start = layers.dismiss_entries.len();
        let nested = build_overlays_from_layout_index(
          overlay_layout_index,
          viewport,
          if overlay.has_synthetic_role(SyntheticNodeRole::WindowChromeLayer) {
            0.0
          } else {
            title_bar
          },
          glyph_engine,
          &self.layout_engine,
          constraints,
          theme_changed,
          now,
          &mut layers,
          #[cfg(feature = "perf_profile")]
          &mut self.profiling,
        );
        // Nested overlays are appended after the ones built so far.
        for entry in &mut layers.dismiss_entries[nested_entries_start..] {
          entry.layer += overlays.len();
        }
        nested
      };

      let first = overlays.len();
      let kept = old_parts.keep_modals(
        &mut nested_overlays,
        std::mem::take(&mut layers.kept_modals),
        &layers.origins[first..],
        &old_origins,
        &self.animation_engine,
      );
      came_back.extend(old_parts.claim(
        &mut nested_overlays,
        &layers.origins[first..],
        first,
        &old_origins,
        &leaving_origins,
        &kept,
      ));
      self.place_again_with_leaving_children(
        &mut nested_overlays,
        &layers.placings[first..],
        viewport,
        glyph_engine,
        constraints,
        theme_changed,
      );
      overlays.append(&mut nested_overlays);
      overlay_index += 1;
    }

    self.modals_built = std::mem::take(&mut layers.modals_built);
    // The tooltips of selects' options that wait: the shell is woken when the first is due, and the pass then has
    // its list built again.
    self.select_option_tips = std::mem::take(&mut layers.option_tips);
    // The lists with a search row: those the pass before did not have opened, and their row takes the focus.
    let searches = std::mem::take(&mut layers.select_searches);
    self.select_searches_opened = searches
      .iter()
      .map(|(select, _)| *select)
      .filter(|select| !self.select_searches.iter().any(|(before, _)| before == select))
      .collect();
    self.select_searches = searches;
    for at in self.select_option_tips.iter().map(|(_, at)| *at).collect::<Vec<_>>() {
      self.request_redraw_at(at);
    }
    self.built_focus_modals = std::mem::take(&mut layers.focus_modals);
    self.forget_closed_modals();
    // A layer that came back while it left goes on entering from where its exit had got to, and what had the focus
    // in it has it again.
    self.animation_engine.turn_round(&came_back, now);
    if let Some(target) = self
      .leaving_layers
      .iter()
      .filter(|layer| came_back.contains(&layer.root))
      .find_map(|layer| layer.focus)
    {
      self.overlay_focus_back = Some(target);
    }
    let leaving = self.leaving_layers(&mut old_parts, &layers, &old_origins, now);
    // What declared the old layers, for what follows to tell an overlay that went to another anchor from one that
    // closed.
    self.overlay_layer_origins = old_origins;
    if overlays.is_empty() && leaving.is_empty() {
      let had_host = old_parts.old_host.is_some();
      let focus_return = self
        .focused_overlay_hidden(had_host, &layers)
        .or_else(|| self.focused_overlay_closed(had_host, &layers));
      self.note_focus_returns(&layers, focus_return.as_ref());
      self.overlay_focus_movers = layers.focus_movers;
      self.overlay_tab_traps = layers.tab_traps;
      self.overlay_focus_entry = None;
      #[cfg(feature = "canvas")]
      detach_canvases_not_carried(old_parts.unused_canvas_bindings(), Some(&base));
      old_parts.free_ids(&self.id_gen);
      self.root = Some(base);
      // Overlays hidden with their anchor are still dismissed.
      self.overlay_dismiss_entries = layers.dismiss_entries;
      self.overlay_layer_anchors.clear();
      self.overlay_layer_origins.clear();
      self.overlay_layer_parents.clear();
      self.dropdown_anchors.clear();
      return focus_return;
    }

    let stack = leaving_layers::stack_layers(overlays, leaving, &mut layers);
    let old_parts_had_host = old_parts.old_host.is_some();
    let mut children = Vec::with_capacity(1 + stack.len());
    children.push(base);
    children.extend(stack);
    let mut host = Node::stack(crate::layout::StackAlignment::TopStart, children);
    host.set_tag_name("OverlayHost");
    host.set_synthetic_role(SyntheticNodeRole::OverlayHost);
    if let Some(old_host) = old_parts.old_host.as_mut() {
      #[cfg(feature = "canvas")]
      detach_canvas_recursive(old_host);
      reset_element_ref_flags_recursive(old_host);
      host.preserve_ids_from(old_host);
    }
    #[cfg(feature = "canvas")]
    detach_canvases_not_carried(old_parts.unused_canvas_bindings(), Some(&host));
    old_parts.free_ids(&self.id_gen);
    host.assign_tree_ids(&self.id_gen);
    self.root = Some(host);
    let focus_return = self
      .focused_overlay_hidden(old_parts_had_host, &layers)
      .or_else(|| self.focused_overlay_closed(old_parts_had_host, &layers));
    self.overlay_focus_entry = self.opened_overlay_focus(&layers);
    self.note_focus_returns(&layers, focus_return.as_ref());
    self.overlay_focus_movers = std::mem::take(&mut layers.focus_movers);
    self.overlay_tab_traps = std::mem::take(&mut layers.tab_traps);
    self.overlay_dismiss_entries = layers.dismiss_entries;
    self.overlay_layer_anchors = layers.anchors;
    self.overlay_layer_parents = self.focus_layer_parents();
    self.overlay_layer_origins = layers.origins;
    self.dropdown_anchors = dropdown_anchors;
    focus_return
  }

  /// Places again the overlays among `overlays` that took a leaving child over from the layer they
  /// continue: each was measured and put by its anchor before it had the child, which is in its flow.
  fn place_again_with_leaving_children(
    &mut self,
    overlays: &mut [Node],
    placings: &[Option<OverlayPlacing>],
    viewport: Size,
    glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
    constraints: Constraints,
    theme_changed: bool,
  ) {
    for (overlay, placing) in overlays.iter_mut().zip(placings) {
      let Some(placing) = placing else {
        continue;
      };
      if !overlay.holds_leaving_child() {
        continue;
      }
      let (placed, ..) = place_overlay(
        std::mem::take(overlay),
        *placing,
        viewport,
        glyph_engine,
        &self.layout_engine,
        constraints,
        theme_changed,
        #[cfg(feature = "perf_profile")]
        &mut self.profiling,
      );
      *overlay = placed;
    }
  }

  fn sync_dynamic_content(&mut self) {
    if let Some(root) = &mut self.root {
      root.sync_dynamic_content_recursive();
    }
  }

  #[cfg(all(feature = "image", feature = "http"))]
  fn resolve_resource_images(&mut self, app: &mut App) -> bool {
    if let Some(root) = &mut self.root {
      let mut image_cache = app.shared.image_resource_cache.lock();
      let changed = Self::resolve_resource_images_recursive(root, &app.shared.resource_loader.lock(), &mut image_cache);
      // The nodes hold what they show now: what none holds may go.
      image_cache.settle();
      drop(image_cache);
      if changed {
        self.needs_redraw = true;
      }
      changed
    } else {
      false
    }
  }

  #[cfg(all(feature = "image", feature = "http"))]
  fn resolve_resource_images_recursive(
    node: &mut Node,
    loader: &crate::resources::ResourceLoader,
    image_cache: &mut super::resource_decodes::ResourceDecodes<crate::images::ImageData>,
  ) -> bool {
    #[cfg(test)]
    crate::core::layout_dirty::visit();
    if !node.prepare_layout_tracking().resource_images {
      return false;
    }
    // Poll resource-backed subtrees even without layout dirt: a load can
    // complete independently of mutations to the nodes.
    let mut layout_dirty = false;

    if let NodeKind::ResourceImage { path, fit } = node.node_kind() {
      let (key, fit): (std::sync::Arc<str>, _) = (path.clone(), *fit);
      if let Some(img) = Self::resolve_image_resource(&key, loader, image_cache) {
        node.intrinsic_size = Some(Size::new(img.width() as f32, img.height() as f32));
        node.node_kind = NodeKind::Image { data: img, fit };
        layout_dirty = true;
      }
    }

    if let Some(key) = node.rare.background_resource_image.clone()
      && let Some(img) = Self::resolve_image_resource(&key, loader, image_cache)
    {
      let current_id = node.background_image.as_deref().map(crate::images::ImageData::id);
      if current_id != Some(img.id()) {
        node.background_image.set(Some(Box::new(img)));
        layout_dirty = true;
      }
    }

    match node.node_kind() {
      NodeKind::Checkbox { state } => {
        if state.resolve_resource_images(|key| Self::resolve_image_resource(key, loader, image_cache)) {
          layout_dirty = true;
        }
      }
      NodeKind::Slider { state } => {
        if state.resolve_resource_images(|key| Self::resolve_image_resource(key, loader, image_cache)) {
          layout_dirty = true;
        }
      }
      _ => {}
    }

    for child in &mut node.children {
      if Self::resolve_resource_images_recursive(child, loader, image_cache) {
        layout_dirty = true;
      }
    }

    if layout_dirty {
      node.layout_cache.invalidate();
    }

    layout_dirty
  }

  #[cfg(all(feature = "image", feature = "http"))]
  fn resolve_image_resource(
    key: &Arc<str>,
    loader: &crate::resources::ResourceLoader,
    image_cache: &mut super::resource_decodes::ResourceDecodes<crate::images::ImageData>,
  ) -> Option<crate::images::ImageData> {
    if let Some(img) = image_cache.get(key) {
      return Some(img);
    }

    let crate::resources::LoadResourceResult::Loaded(bytes) = loader.load_resource(key, None) else {
      return None;
    };

    match crate::images::ImageData::from_bytes(&bytes) {
      Ok(img) => {
        image_cache.insert(key.clone(), img.clone());
        Some(img)
      }
      // Kept as failed: its bytes are gone once taken, and it would be loaded again at every pass.
      Err(error) => {
        loader.fail(key, crate::resources::ResourceError::Unknown(error.to_string()));
        None
      }
    }
  }

  #[cfg(all(feature = "canvas", feature = "http"))]
  fn resolve_resource_svgs(&mut self, app: &mut App) -> bool {
    if let Some(root) = &mut self.root {
      let mut svg_cache = app.shared.svg_resource_cache.lock();
      let changed = Self::resolve_resource_svgs_recursive(root, &app.shared.resource_loader.lock(), &mut svg_cache);
      // The nodes hold what they show now: what none holds may go.
      svg_cache.settle();
      drop(svg_cache);
      if changed {
        self.needs_redraw = true;
      }
      changed
    } else {
      false
    }
  }

  #[cfg(all(feature = "canvas", feature = "http"))]
  fn resolve_resource_svgs_recursive(
    node: &mut Node,
    loader: &crate::resources::ResourceLoader,
    svg_cache: &mut super::resource_decodes::ResourceDecodes<crate::svg::SvgData>,
  ) -> bool {
    #[cfg(test)]
    crate::core::layout_dirty::visit();
    if !node.prepare_layout_tracking().resource_svgs {
      return false;
    }
    let mut layout_dirty = false;

    if let NodeKind::ResourceSvg { path } = node.node_kind() {
      let key: Arc<str> = path.clone();
      if let Some(svg) = Self::resolve_svg_resource(&key, loader, svg_cache) {
        node.intrinsic_size = Some(Size::new(svg.viewbox_width(), svg.viewbox_height()));
        node.node_kind = NodeKind::Svg { data: svg };
        layout_dirty = true;
      }
    }

    for child in &mut node.children {
      if Self::resolve_resource_svgs_recursive(child, loader, svg_cache) {
        layout_dirty = true;
      }
    }

    if layout_dirty {
      node.layout_cache.invalidate();
    }

    layout_dirty
  }

  #[cfg(all(feature = "canvas", feature = "http"))]
  fn resolve_svg_resource(
    key: &Arc<str>,
    loader: &crate::resources::ResourceLoader,
    svg_cache: &mut super::resource_decodes::ResourceDecodes<crate::svg::SvgData>,
  ) -> Option<crate::svg::SvgData> {
    if let Some(svg) = svg_cache.get(key) {
      return Some(svg);
    }

    let crate::resources::LoadResourceResult::Loaded(bytes) = loader.load_resource(key, None) else {
      return None;
    };

    let svg = crate::svg::SvgData::from_bytes(&bytes);
    svg_cache.insert(key.clone(), svg.clone());
    Some(svg)
  }

  fn clear_active_path(&mut self) {
    let active_path = std::mem::take(&mut self.active_path);
    if let Some(root) = self.root.as_ref() {
      for node_id in active_path {
        if let Some(node) = find_node_by_id(root, node_id) {
          set_node_active(node, false);
          self.cached_render_list = None;
          self.needs_redraw = true;
        }
      }
    }
  }

  /// Takes the hover from the nodes of a root that is about to be replaced. What was under the pointer goes with
  /// that root, whatever it looked like, so a frame is asked for whenever something was hovered.
  fn unhover_replaced_root(&mut self) {
    if self.clear_hover_path() {
      self.needs_redraw = true;
    }
  }

  /// Takes the hover from every hovered node, as when the pointer leaves the window, and asks for a frame if that
  /// shows (see the `hover` module). Returns whether a node was hovered.
  fn clear_hover_path(&mut self) -> bool {
    let hover_path = std::mem::take(&mut self.hover_path);
    self.cursor = CursorIcon::Default;
    let mut moved = match (self.root.as_ref(), self.disabled_hover.take()) {
      (Some(root), Some(disabled)) => hover::leave_disabled(root, Some(disabled), None),
      _ => hover::HoverMove::default(),
    };
    if hover_path.is_empty() {
      if self.draws_hover(moved) {
        self.cached_render_list = None;
        self.needs_redraw = true;
      }
      return false;
    }

    if let Some(root) = self.root.as_ref() {
      for node_id in hover_path {
        if let Some(node) = find_node_by_id(root, node_id) {
          moved.changed = true;
          moved.shows |= hover::leave(node);
        }
      }
    }
    if self.draws_hover(moved) {
      self.cached_render_list = None;
      self.needs_redraw = true;
    }
    true
  }

  fn refresh_interaction_state(&mut self) {
    if let Some(root) = self.root.as_ref() {
      reset_element_ref_flags_recursive(root);
    }
    self.reapply_interaction_state();
  }

  /// Puts the hover, press, focus and file-drag flags back on the nodes of
  /// their paths still in the tree, and drops the others from the paths. The
  /// flags are set on those nodes only, so after a component refresh, which
  /// cleared them on the nodes it replaced and on their replacements, this
  /// needs no clearing of the whole tree first.
  fn reapply_interaction_state(&mut self) {
    let Some(root) = self.root.as_ref() else {
      self.hover_path.clear();
      self.active_path.clear();
      self.cursor = CursorIcon::Default;
      self.clear_focus();
      return;
    };

    let mut hover_path = Vec::new();
    for node_id in &self.hover_path {
      if let Some(node) = find_node_by_id(root, *node_id) {
        // A finger hovers nothing; see `touch_pointer`.
        if !self.touch_pointer.down {
          set_node_hovered(node, true);
        }
        self.cached_render_list = None;
        hover_path.push(*node_id);
      }
    }
    self.hover_path = hover_path;

    let mut active_path = Vec::new();
    for node_id in &self.active_path {
      if let Some(node) = find_node_by_id(root, *node_id) {
        set_node_active(node, true);
        self.cached_render_list = None;
        active_path.push(*node_id);
      }
    }
    self.active_path = active_path;

    self.cursor = hovered_cursor(
      self
        .hover_path
        .iter()
        .filter_map(|node_id| find_node_by_id(root, *node_id)),
    );
    self.refresh_focus_ids();
    self.refresh_file_drag_state();
    // What a render made inert lets the focus in it go at once, as one removed does.
    if let (Some(root), Some(path)) = (&self.root, &self.focused_path)
      && tab_navigation::path_is_inert(root, path)
    {
      {
        crate::app::profile_support::frame_section!("ul:blur_dropped");
        self.blur_focus_in_dropped_child();
      }
    }
  }

  fn clear_focus(&mut self) {
    self.clear_focus_staying(&[]);
  }

  /// Takes the focus from what has it, as it goes on to something in the elements of `staying`: they hear no
  /// blur, since the focus does not leave them.
  fn clear_focus_staying(&mut self, staying: &[NodeId]) {
    let had_focus = self.focused_node.is_some() || self.focused_event_node.is_some();
    // A render that builds the focused input anew under another id carries its state, its focus with it, into the
    // node now where it stood: that one leaves the focus too, or it would go on painting a caret.
    if let (Some(root), Some(path)) = (&self.root, self.focused_path.as_ref())
      && let Some(node) = find_node_by_path(root, path)
      && let NodeKind::TextInput { state, .. } = node.node_kind()
    {
      state.set_focused(false);
    }
    // However the focus goes, Tab goes on from where it was.
    if let (Some(root), Some(id), Some(path)) = (&self.root, self.focused_node, self.focused_path.as_ref()) {
      self.focus_start = Some(tab_navigation::FocusStart::new(root, id, path.clone()));
    }
    if let Some(root) = &self.root {
      for id in [self.focused_node, self.focused_event_node].into_iter().flatten() {
        if let Some(node) = find_node_by_id(root, id) {
          set_node_focused(node, false);
        }
      }
    }
    self.focused_node = None;
    self.focused_event_node = None;
    self.focused_path = None;
    self.focused_event_path = None;
    self.focus_group_place = None;
    self.focus_shown = false;
    if had_focus {
      self.cached_render_list = None;
    }
    std::mem::take(&mut self.focus_memory).clear(staying);
  }

  fn blur_focus(&mut self) -> bool {
    if self.focused_node.is_none() {
      return false;
    }
    self.clear_focus();
    self.needs_redraw = true;
    true
  }

  fn refresh_focus_ids(&mut self) {
    let Some(root) = self.root.as_ref() else {
      self.clear_focus();
      return;
    };

    let Some(mut focused_node) = self.focused_node else {
      self.clear_focus();
      return;
    };
    // An element moved under another parent is a new node to the tree, with a new id: the focus follows it where it
    // is found again by its ref or by the value its text input edits.
    if find_path_by_id(root, focused_node).is_none()
      && let Some(found) = refocused(root, &self.focus_memory)
    {
      focused_node = found;
      self.focused_node = Some(found);
      self.focused_event_node = None;
    }
    let Some(input_path) = find_path_by_id(root, focused_node) else {
      // What had the focus has left the tree. In a focus group that is still there the focus goes to what
      // took its place, the next of the group's stops or the last: a tag taken away with the keyboard leaves
      // the focus on the next tag, and not on nothing.
      let place = self.focus_group_place.take();
      let next = place.and_then(|(group, index)| {
        let root = self.root.as_ref()?;
        let path = find_path_by_id(root, group)?;
        if tab_navigation::path_is_disabled(root, &path) {
          return None;
        }
        let group = find_node_by_path(root, &path)?;
        group.focus_group_value()?;
        let stops = tab_navigation::group_stops(group, &self.dropped_nodes);
        stops.get(index).or(stops.last()).copied()
      });
      // The focus goes on from what left: the elements both are in hear nothing of it.
      if let Some(target) = next {
        self.focus_node(target);
      }
      if next.is_none_or(|target| self.focused_node != Some(target.input_id)) {
        self.clear_focus();
      }
      return;
    };
    self.focus_group_place = focus_group_place(root, &input_path, focused_node, &self.dropped_nodes);
    let event_id = self.focused_event_node.unwrap_or(focused_node);
    let event_path = find_path_by_id(root, event_id).unwrap_or_else(|| input_path.clone());

    let mut memory = FocusMemory::capture(root, &input_path, focused_node, event_id);
    for old in &self.focus_memory.refs {
      if !memory.refs.iter().any(|current| old.same_handle(current)) {
        old.set_focused(false);
      }
    }
    let input = find_node_by_path(root, &input_path);
    let visible =
      input.is_some_and(|node| focus_visible::shows_focus_ring(self.input_modality, self.focus_shown, node));
    memory.within = element_refs_along_path(root, &event_path);
    for old in &self.focus_memory.within {
      if !memory.within.iter().any(|current| old.same_handle(current)) {
        old.set_focus_visible_within(false);
      }
    }
    for reference in &memory.within {
      reference.set_focus_visible_within(visible);
    }
    self.focus_memory = memory;
    self.focused_path = Some(input_path.clone());
    self.focused_event_path = Some(event_path.clone());

    if let Some(node) = input {
      set_node_focused(node, true);
      focus_visible::set_node_focus_visible(node, visible);
      self.cached_render_list = None;
      if let NodeKind::TextInput { state, .. } = node.node_kind() {
        state.set_focused(true);
      }
    }
    if let Some(node) = find_node_by_path(root, &event_path) {
      set_node_focused(node, true);
      focus_visible::set_node_focus_visible(node, visible);
      self.cached_render_list = None;
    }
  }
}

/// The innermost focus group around the node at `path`, and which of the group's stops the node is.
fn focus_group_place(root: &Node, path: &[usize], focused: NodeId, dropped: &[NodeId]) -> Option<(NodeId, usize)> {
  let mut group = None;
  let mut node = root;
  for &index in path {
    match node.focus_group_value() {
      Some(held) if held.is_none() => group = None,
      Some(_) => group = Some(node),
      None => {}
    }
    node = node.children().get(index)?;
  }
  let group = group?;
  let index = tab_navigation::group_stops(group, dropped)
    .iter()
    .position(|stop| stop.input_id == focused)?;
  Some((group.node_id(), index))
}

struct OverlayHostParts {
  base: Node,
  old_host: Option<Node>,
  old_overlays: Vec<Node>,
}

/// What the overlay host held before a pass, for the host the pass builds to
/// take over: the open layers, and apart from them the layers that were
/// leaving, which no new layer takes over.
#[derive(Default)]
struct OverlayHostReuse {
  old_host: Option<Node>,
  old_overlays: Vec<Node>,
  old_overlay_used: Vec<bool>,
  old_overlay_layout_dirty: Vec<bool>,
  /// Where each of `old_overlays` was among the old host's layers.
  old_overlay_positions: Vec<usize>,
  /// The layers that were leaving, each with where it was among the old host's layers.
  leaving: Vec<(usize, Node)>,
  /// Leaving layers whose time is up: dropped with the pass.
  dropped: Vec<Node>,
}

impl OverlayHostReuse {
  /// Canvases of the old overlays that no new overlay reused. Their nodes are
  /// dropped after the rebuild, so their surfaces must be detached.
  #[cfg(feature = "canvas")]
  fn unused_canvas_bindings(&self) -> CanvasBindings {
    self
      .old_overlays
      .iter()
      .enumerate()
      .filter(|(index, _)| !self.old_overlay_used.get(*index).copied().unwrap_or(false))
      .map(|(_, overlay)| overlay)
      .chain(&self.dropped)
      .flat_map(canvas_bindings)
      .collect()
  }

  fn free_ids(&mut self, id_gen: &IdGenerator) {
    if let Some(old_host) = &mut self.old_host {
      old_host.free_ids(id_gen);
    }
    for old_overlay in self.old_overlays.iter_mut().chain(&mut self.dropped) {
      old_overlay.free_ids(id_gen);
    }
  }

  /// Every layer that was leaving is dropped with the pass.
  fn drop_leaving(&mut self) {
    let leaving = std::mem::take(&mut self.leaving);
    self.dropped.extend(leaving.into_iter().map(|(_, layer)| layer));
  }

  /// The node that declared the old layer at `index` of `old_overlays`.
  fn old_origin(&self, index: usize, old_origins: &[Option<NodeId>]) -> Option<NodeId> {
    old_origins
      .get(*self.old_overlay_positions.get(index)?)
      .copied()
      .flatten()
  }

  /// Puts in the place of each of `kept`, a modal whose declaration and place did not change, the old layer it
  /// continues, as it was: its layout and its state, with nothing copied (issue #386). Where there is no such old
  /// layer free, or a keyframe animation plays in the old layer ([`AnimationEngine::plays_in`]), the layer is built
  /// from its declaration, and claims an old one as any other: a run writes its poses into nodes it takes to be built
  /// afresh, and a sheet kept while it came back from leaving stood still where its exit had left it. Returns which
  /// of `overlays` are old layers kept.
  ///
  /// [`AnimationEngine::plays_in`]: crate::animation::AnimationEngine::plays_in
  fn keep_modals(
    &mut self,
    overlays: &mut [Node],
    kept: Vec<overlay_layers::KeptModal>,
    origins: &[Option<NodeId>],
    old_origins: &[Option<NodeId>],
    animations: &crate::animation::AnimationEngine,
  ) -> Vec<bool> {
    let mut is_kept = vec![false; overlays.len()];
    for modal in kept {
      let place = modal.place;
      let origin = origins.get(place).copied().flatten();
      match self.same_layer(&overlays[place], origin, old_origins) {
        Some(index)
          if self.old_overlays[index].has_synthetic_role(SyntheticNodeRole::Modal)
            && !animations.plays_in(&self.old_overlays[index]) =>
        {
          let layout_dirty = self.old_overlay_layout_dirty.get(index).copied().unwrap_or(false);
          if let Some(used) = self.old_overlay_used.get_mut(index) {
            *used = true;
          }
          let mut layer = std::mem::replace(&mut self.old_overlays[index], Node::new());
          reset_element_ref_flags_recursive(&layer);
          if layout_dirty {
            invalidate_layout_cache_recursive(&mut layer);
          }
          overlays[place] = layer;
          is_kept[place] = true;
        }
        _ => {
          let key = overlays[place].component_key().map(str::to_owned);
          let mut layer = build_modal_node((*modal.spec).clone_for_reuse(), modal.target);
          set_overlay_reuse_key(&mut layer, key.as_deref());
          overlays[place] = layer;
        }
      }
    }
    is_kept
  }

  fn is_free(&self, index: usize) -> bool {
    index < self.old_overlays.len() && !self.old_overlay_used.get(index).copied().unwrap_or(false)
  }

  /// Hands each of `overlays`, layers built in this pass, the state and ids
  /// of the old layer it continues. `origins` are the nodes that declare
  /// them, `first` is the place of the first of them among the layers built,
  /// and `old_origins` are the nodes that declared the old host's layers.
  ///
  /// A layer continues the old layer of its key, or else the old layer the
  /// same node declared. One that continues none takes back the layer of its
  /// key, or else the one the same node declared, that is leaving
  /// (`leaving_origins`, each leaving layer's root and the node that declared
  /// it): there is one of it, not one entering over one leaving. Only then do
  /// the layers left take the old layer at their own place, so that a layer
  /// never takes the one a later layer continues. Returns the ids of what
  /// layers took back, for what they enter with to go on from where their
  /// exits had got to.
  fn claim(
    &mut self,
    overlays: &mut [Node],
    origins: &[Option<NodeId>],
    first: usize,
    old_origins: &[Option<NodeId>],
    leaving_origins: &[(NodeId, Option<NodeId>)],
    // The layers that are old layers kept as they were ([`Self::keep_modals`]): nothing is claimed for them.
    kept: &[bool],
  ) -> Vec<NodeId> {
    let mut claimed = kept.to_vec();
    claimed.resize(overlays.len(), false);
    for (offset, overlay) in overlays.iter_mut().enumerate() {
      let origin = origins.get(offset).copied().flatten();
      if let Some(index) = self.same_layer(overlay, origin, old_origins) {
        preserve_overlay_reuse_at(overlay, self, index);
        claimed[offset] = true;
      }
    }
    let mut came_back = Vec::new();
    for (offset, overlay) in overlays.iter_mut().enumerate() {
      let origin = origins.get(offset).copied().flatten();
      if !claimed[offset] && self.take_back_leaving(overlay, origin, leaving_origins) {
        overlay.subtree_ids(&mut came_back);
        claimed[offset] = true;
      }
    }
    for (offset, overlay) in overlays.iter_mut().enumerate() {
      let origin = origins.get(offset).copied().flatten();
      if !claimed[offset] && self.takes_place(overlay, origin, first + offset, old_origins) {
        preserve_overlay_reuse_at(overlay, self, first + offset);
      }
    }
    came_back
  }

  /// Takes back into `overlay` the leaving layer it is: the one of its key, or else, where either has none, the
  /// one `origin` declared. The leaving layer ends its leaving and `overlay` continues it, its state and its ids;
  /// what is left of it goes with the pass. Whether there was one.
  fn take_back_leaving(
    &mut self,
    overlay: &mut Node,
    origin: Option<NodeId>,
    leaving_origins: &[(NodeId, Option<NodeId>)],
  ) -> bool {
    let key = overlay.component_key().map(str::to_owned);
    let declared_by = |root: NodeId| {
      leaving_origins
        .iter()
        .find(|(leaving, _)| *leaving == root)
        .and_then(|(_, origin)| *origin)
    };
    let found = self.leaving.iter().position(|(_, layer)| {
      let Some(forgotten) = layer.left_as() else {
        return false;
      };
      let (left_key, _) = forgotten.known_as();
      match (key.as_deref(), left_key.as_deref()) {
        (Some(key), Some(left)) => key == left,
        _ => origin.is_some() && declared_by(layer.node_id()) == origin,
      }
    });
    let Some(found) = found else {
      return false;
    };
    let (_, mut layer) = self.leaving.remove(found);
    layer.end_leaving();
    reset_element_ref_flags_recursive(&layer);
    overlay.preserve_runtime_state_from(&layer);
    overlay.preserve_ids_from(&mut layer);
    self.dropped.push(layer);
    true
  }

  /// The free old layer `overlay` is known to continue: the one of its key,
  /// or the one `origin` declared too, when neither has a key to say more.
  fn same_layer(&self, overlay: &Node, origin: Option<NodeId>, old_origins: &[Option<NodeId>]) -> Option<usize> {
    let key = overlay.component_key();
    let free = || (0..self.old_overlays.len()).filter(|index| self.is_free(*index));
    if key.is_some()
      && let Some(index) = free().find(|index| self.old_overlays[*index].component_key() == key)
    {
      return Some(index);
    }
    let origin = origin?;
    free().find(|index| {
      let old = &self.old_overlays[*index];
      (key.is_none() || old.component_key().is_none()) && self.old_origin(*index, old_origins) == Some(origin)
    })
  }

  /// Whether `overlay`, which continues no old layer it is known by, takes
  /// the old layer at its own place, `index`. A layer that animates in, or
  /// an old one that animates out, is not taken for another layer's, one
  /// that another node declared or that has another key: a popup opened by
  /// the press that closes another enters, and the other leaves.
  fn takes_place(&self, overlay: &Node, origin: Option<NodeId>, index: usize, old_origins: &[Option<NodeId>]) -> bool {
    if !self.is_free(index) {
      return false;
    }
    let old = &self.old_overlays[index];
    let another = matches!((origin, self.old_origin(index, old_origins)), (Some(new), Some(old)) if new != old)
      || matches!((overlay.component_key(), old.component_key()), (Some(new), Some(old)) if new != old);
    !(another && (overlay.has_keyframe_animation() || old.has_keyframe_animation()))
  }
}

fn overlay_host_parts(mut root: Node) -> OverlayHostParts {
  if root.has_synthetic_role(SyntheticNodeRole::OverlayHost) && !root.children.is_empty() {
    let mut children = std::mem::take(&mut root.children);
    let base = children.remove(0);
    OverlayHostParts {
      base,
      old_host: Some(root),
      old_overlays: children,
    }
  } else {
    OverlayHostParts {
      base: root,
      old_host: None,
      old_overlays: Vec::new(),
    }
  }
}

fn root_with_preserved_overlay_parts(base: Node, mut parts: OverlayHostParts, id_gen: &IdGenerator) -> Node {
  parts.base.free_ids(id_gen);

  let Some(mut old_host) = parts.old_host else {
    return base;
  };

  let mut children = Vec::with_capacity(1 + parts.old_overlays.len());
  children.push(base);
  children.append(&mut parts.old_overlays);

  let mut host = Node::stack(crate::layout::StackAlignment::TopStart, children);
  host.set_tag_name("OverlayHost");
  host.set_synthetic_role(SyntheticNodeRole::OverlayHost);
  host.preserve_runtime_state_from(&old_host);
  host.preserve_ids_from(&mut old_host);
  old_host.free_ids(id_gen);
  host
}

fn translate_overlay_layout_index(index: &mut OverlayLayoutIndex, x: f32, y: f32) {
  for element in &mut index.elements {
    element.rect.x += x;
    element.rect.y += y;
  }
  for overlay in &mut index.overlays {
    match overlay {
      OverlayLayoutRecord::SelectMenu { bounds, .. } => {
        bounds.x += x;
        bounds.y += y;
      }
      OverlayLayoutRecord::Modal { parent, .. } => {
        parent.x += x;
        parent.y += y;
      }
      OverlayLayoutRecord::Overlay { .. } => {}
    }
  }
}

fn preserve_overlay_reuse_at(overlay: &mut Node, old_parts: &mut OverlayHostReuse, index: usize) {
  let Some(old_overlay) = old_parts.old_overlays.get_mut(index) else {
    return;
  };
  let old_layout_dirty = old_parts.old_overlay_layout_dirty.get(index).copied().unwrap_or(false);
  if let Some(used) = old_parts.old_overlay_used.get_mut(index) {
    *used = true;
  }
  reset_element_ref_flags_recursive(old_overlay);
  overlay.preserve_runtime_state_from(old_overlay);
  #[cfg(feature = "canvas")]
  detach_canvases_not_carried(canvas_bindings(old_overlay), Some(overlay));
  overlay.preserve_ids_from(old_overlay);
  if old_layout_dirty {
    invalidate_layout_cache_recursive(overlay);
  }
}

/// The layers of what `index` found. It is taken whole: each overlay's layer is built of the copy of its
/// declaration the index holds, and not of a copy of that.
#[allow(clippy::too_many_arguments)]
fn build_overlays_from_layout_index(
  index: OverlayLayoutIndex,
  viewport: Size,
  title_bar: f32,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  layout_engine: &LayoutEngine,
  constraints: Constraints,
  theme_changed: bool,
  // The clock of the pass: what the tooltip of a select's option counts its wait on.
  now: Instant,
  layers: &mut OverlayLayers,
  #[cfg(feature = "perf_profile")] profiling: &mut crate::app::profiler::producer::WindowProfiler,
) -> Vec<Node> {
  let OverlayLayoutIndex {
    elements,
    overlays: records,
    ..
  } = index;
  let mut overlays = Vec::with_capacity(records.len());

  for record in records {
    match record {
      OverlayLayoutRecord::SelectMenu {
        reuse_key,
        origin,
        state,
        bounds,
        visible,
        theme,
        direction,
      } => {
        // A select scrolled out of view does not draw its menu over what
        // covers it; the menu comes back with the select.
        if !visible {
          continue;
        }
        if let (Some(select), Some(input)) = (origin, state.search_input_ref()) {
          layers.select_searches.push((select, input));
        }
        let mut measure = |menu: &Node| {
          let measure_constraints = Constraints::loose(Size::new(
            constraints.max_width.min(viewport.width).max(0.0),
            constraints.max_height.min(viewport.height).max(0.0),
          ));
          crate::app::profiler::producer::layout_compute(
            #[cfg(feature = "perf_profile")]
            profiling,
            || {
              layout_engine
                .compute(
                  glyph_engine,
                  &menu.clone_for_reuse(),
                  measure_constraints,
                  theme_changed,
                )
                .as_ref()
                .clone()
            },
          )
        };
        let select_menu::SelectLayers { mut menu, tip, tip_at } =
          select_menu::build_select_menu(&state, bounds, viewport, now, theme.as_deref(), &mut measure);
        // The menu of a select in a subtree with a theme of its own is laid out and painted with it.
        if let Some(theme) = theme.as_deref() {
          menu.set_theme_scope(theme);
        }
        // And in the direction of a subtree that says its own.
        if let Some(direction) = direction {
          menu.set_direction_scope(direction);
        }
        set_overlay_reuse_key(&mut menu, reuse_key.as_deref());
        overlays.push(menu);
        layers.anchors.push(None);
        layers.takes_focus.push(false);
        layers.origins.push(origin);
        layers.placings.push(None);
        // An option's tooltip waits: the list is built again when its wait is over.
        if let Some(at) = tip_at {
          layers.option_tips.push((state.downgrade(), at));
        }
        // An option's tooltip is a layer of its own over the list, which clips what it holds. It is known by a
        // key of its own and declared by no node, so that it is never taken for the list it stands beside.
        if let Some(mut tip) = tip {
          if let Some(theme) = theme.as_deref() {
            tip.set_theme_scope(theme);
          }
          if let Some(direction) = direction {
            tip.set_direction_scope(direction);
          }
          let key = match (reuse_key.as_deref(), origin) {
            (Some(key), _) => format!("{key}:option-tooltip"),
            (None, origin) => format!("select-option-tooltip:{origin:?}"),
          };
          tip.set_component_key(Some(&key));
          overlays.push(tip);
          layers.anchors.push(None);
          layers.takes_focus.push(false);
          layers.origins.push(None);
          layers.placings.push(None);
        }
      }
      OverlayLayoutRecord::Overlay {
        reuse_key,
        origin,
        mut spec,
      } => {
        // Under the title bar the app draws, as the window's content is: an overlay with no room above its anchor
        // below the bar flips below it, as it does at the window's edge.
        spec.clear[0] = spec.clear[0].max(title_bar);
        let Some(anchor) = find_element_record(&elements, &spec.anchor) else {
          continue;
        };
        // Hidden or drawn, it is open: it moves the focus when it opens, not when its anchor comes back. One
        // that Tab reaches after its anchor is walked and gives the focus back as one that takes it, and moves
        // nothing as it opens.
        if spec.takes_focus || spec.tab_after_anchor || spec.traps_tab {
          layers.focus_movers.push(spec.anchor.clone());
        }
        if spec.traps_tab {
          layers.tab_traps.push(spec.anchor.clone());
        }
        if spec.takes_focus {
          layers.focus_takers.push(spec.anchor.clone());
        }
        // An anchor scrolled or clipped out of view takes its overlay with
        // it: left in place, the overlay would float over whatever now covers
        // the anchor, such as the header above a scrolled list.
        if !anchor.visible {
          let dismiss = HiddenDismiss {
            open: spec.open_signal.clone(),
            on_outside_click: spec.dismiss_on_outside_click,
            on_escape: spec.dismiss_on_escape,
            on_dismiss: spec.on_dismiss.clone(),
          };
          layers.hide(&spec.anchor, dismiss, overlays.len() + 1);
          continue;
        }
        let anchor = anchor.rect;
        if anchor.width <= 0.0 || anchor.height <= 0.0 {
          continue;
        }
        // Placed by another element's box where it has one (`Overlay::placed_by`, `Overlay::clear_of`).
        let anchor = match &spec.frame {
          Some(frame) => {
            let element = frame.element();
            // An element of another layer is not in the index: its box as it was last laid out.
            let laid_out = find_element_record(&elements, element)
              .map(|record| record.rect)
              .or_else(|| element.is_attached().then(|| element.bounds()));
            frame.rect(anchor, laid_out, spec.placement)
          }
          None => anchor,
        };
        let dismiss_anchor = spec.anchor.clone();
        let layer_anchor = spec.anchor.clone();
        let dismiss_signal = spec.open_signal.clone();
        let dismiss_on_outside_click = spec.dismiss_on_outside_click;
        let outside_press = spec.outside_press;
        let dismiss_on_escape = spec.dismiss_on_escape;
        let on_dismiss = spec.on_dismiss.clone();
        let takes_focus = spec.takes_focus;
        let (mut overlay, bounds, placing) = build_overlay_node(
          spec,
          anchor,
          viewport,
          glyph_engine,
          layout_engine,
          constraints,
          theme_changed,
          #[cfg(feature = "perf_profile")]
          profiling,
        );
        set_overlay_reuse_key(&mut overlay, reuse_key.as_deref());
        if let Some(open) = dismiss_signal
          && (dismiss_on_outside_click || dismiss_on_escape)
        {
          layers.dismiss_entries.push(OverlayDismissEntry {
            anchor: dismiss_anchor,
            bounds,
            open,
            dismiss_on_outside_click,
            outside_press,
            dismiss_on_escape,
            on_dismiss,
            layer: overlays.len() + 1,
            shown: true,
          });
        }
        overlays.push(overlay);
        layers.anchors.push(Some(layer_anchor));
        layers.takes_focus.push(takes_focus);
        layers.origins.push(origin);
        layers.placings.push(Some(placing));
      }
      OverlayLayoutRecord::Modal {
        reuse_key,
        origin,
        spec,
        parent,
      } => {
        // A modal over an element scrolled out of view is hidden like an
        // overlay whose anchor is.
        if let ModalTarget::Element(target) = &spec.target
          && find_element_record(&elements, target).is_some_and(|record| !record.visible)
        {
          let dismiss = HiddenDismiss {
            open: spec.open_signal.clone(),
            on_outside_click: false,
            on_escape: spec.dismiss_on_escape,
            on_dismiss: spec.on_dismiss.clone(),
          };
          layers.hide(target, dismiss, overlays.len() + 1);
          continue;
        }
        let owner = match &spec.target {
          ModalTarget::Element(target) => Some(target.clone()),
          _ => None,
        };
        let target = match modal_target_rect_from_index(&spec, parent, viewport, title_bar, &elements) {
          Some(target) if target.width > 0.0 && target.height > 0.0 => target,
          _ => continue,
        };
        let dismiss_signal = spec.open_signal.clone();
        let dismiss_on_escape = spec.dismiss_on_escape;
        let on_dismiss = spec.on_dismiss.clone();
        if spec.takes_focus
          && let Some(origin) = origin
        {
          layers.focus_modals.push(origin);
        }
        layers.modals_built.push((spec.clone(), target));
        // The same declaration at the same place is the layer it was: it takes the old layer, its layout and its
        // state, and is not copied and laid out again (issue #386). Where the theme changed, every layer is built
        // anew.
        let mut modal = if !theme_changed && layers.modal_unchanged(&spec, target) {
          layers.kept_modals.push(overlay_layers::KeptModal {
            place: overlays.len(),
            spec: spec.clone(),
            target,
          });
          Node::new()
        } else {
          build_modal_node((*spec).clone_for_reuse(), target)
        };
        set_overlay_reuse_key(&mut modal, reuse_key.as_deref());
        if let Some(open) = dismiss_signal
          && dismiss_on_escape
        {
          layers.dismiss_entries.push(OverlayDismissEntry {
            anchor: OwnedElementRef::new(),
            bounds: target,
            open,
            dismiss_on_outside_click: false,
            outside_press: OutsidePress::default(),
            dismiss_on_escape,
            on_dismiss,
            layer: overlays.len() + 1,
            shown: true,
          });
        }
        overlays.push(modal);
        layers.anchors.push(owner);
        layers.takes_focus.push(false);
        layers.origins.push(origin);
        layers.placings.push(None);
      }
    }
  }

  overlays
}

fn set_overlay_reuse_key(node: &mut Node, key: Option<&str>) {
  if let Some(key) = key {
    node.set_component_key(Some(key));
  }
}

fn find_element_record<'a>(
  elements: &'a [ElementLayoutRecord],
  target: &OwnedElementRef,
) -> Option<&'a ElementLayoutRecord> {
  elements.iter().find(|record| record.element_ref.same_handle(target))
}

fn modal_target_rect_from_index(
  spec: &ModalSpec,
  parent: ElementRect,
  viewport: Size,
  title_bar: f32,
  elements: &[ElementLayoutRecord],
) -> Option<ElementRect> {
  match &spec.target {
    ModalTarget::Parent => Some(parent),
    // The window under its title bar: a modal of the app is not laid out under the bar the chrome draws
    // over it, where its top would not be seen.
    ModalTarget::Root => Some(ElementRect {
      x: 0.0,
      y: title_bar,
      relative_x: 0.0,
      relative_y: title_bar,
      width: viewport.width,
      height: viewport.height - title_bar,
    }),
    ModalTarget::Element(target) => find_element_record(elements, target).map(|record| record.rect),
  }
}

fn build_modal_node(spec: ModalSpec, target: ElementRect) -> Node {
  let layer = spec.layer;
  let content = spec.node;
  let mut modal = Node::stack(crate::layout::StackAlignment::TopStart, vec![content])
    .hit_test(HitTestBehavior::ContentOnly)
    .absolute_positioned(
      target.x,
      target.y,
      Some(Dimension::Px(target.width)),
      Some(Dimension::Px(target.height)),
    );
  match layer {
    ModalLayer::Dialog => {
      modal.set_tag_name("Modal");
      modal.set_synthetic_role(SyntheticNodeRole::Modal);
    }
    ModalLayer::WindowChrome => {
      modal.set_tag_name("WindowChromeLayer");
      modal.set_synthetic_role(SyntheticNodeRole::WindowChromeLayer);
    }
  }
  modal
}

#[allow(clippy::too_many_arguments)]
fn build_overlay_node(
  spec: OverlaySpec,
  anchor: ElementRect,
  viewport: Size,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  layout_engine: &LayoutEngine,
  constraints: Constraints,
  theme_changed: bool,
  #[cfg(feature = "perf_profile")] profiling: &mut crate::app::profiler::producer::WindowProfiler,
) -> (Node, ElementRect, OverlayPlacing) {
  let told = spec.tells_placement.then(|| spec.anchor.clone());
  let mut node = spec.node;
  if spec.match_anchor_width {
    node = node.width(Dimension::Px(anchor.width));
  }
  if spec.hit_test != HitTestBehavior::Auto {
    node = node.hit_test(spec.hit_test);
  }

  let placing = OverlayPlacing {
    anchor,
    placement: spec.placement,
    offset_x: spec.offset_x,
    offset_y: spec.offset_y,
    collision: spec.collision,
    at: spec.at,
    at_placement: spec.at_placement,
    clear: spec.clear,
    within: spec
      .within
      .as_ref()
      .filter(|element| element.is_attached())
      .map(|element| {
        let [top, right, bottom, left] = spec.within_inset;
        let bounds = element.bounds();
        ElementRect {
          x: bounds.x + left,
          y: bounds.y + top,
          width: (bounds.width - left - right).max(0.0),
          height: (bounds.height - top - bottom).max(0.0),
          ..bounds
        }
      }),
  };
  let (node, bounds, placed) = place_overlay(
    node,
    placing,
    viewport,
    glyph_engine,
    layout_engine,
    constraints,
    theme_changed,
    #[cfg(feature = "perf_profile")]
    profiling,
  );
  if let Some(anchor) = told {
    anchor.set_placed(Some(placed));
  }
  (node, bounds, placing)
}

/// What places an overlay by its anchor, besides its own size.
#[derive(Clone, Copy)]
pub(super) struct OverlayPlacing {
  anchor: ElementRect,
  placement: Placement,
  offset_x: f32,
  offset_y: f32,
  collision: CollisionStrategy,
  /// The point of the window it stands at in place of its anchor (`Overlay::at`).
  at: Option<(f32, f32)>,
  /// Where it stands by that point (`Overlay::at_placed`).
  at_placement: Option<Placement>,
  /// What of the window's edges it keeps clear of (`Overlay::keep_clear`).
  clear: [f32; 4],
  /// The box of the element it is kept inside besides the window (`Overlay::within`), as it was laid out.
  within: Option<ElementRect>,
}

/// Measures `node`, an overlay's content, and puts it by its anchor at that size, and says where it put it, after
/// it flipped. Run again on a layer that was placed, it measures the layer as it is now.
#[allow(clippy::too_many_arguments)]
fn place_overlay(
  node: Node,
  placing: OverlayPlacing,
  viewport: Size,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  layout_engine: &LayoutEngine,
  constraints: Constraints,
  theme_changed: bool,
  #[cfg(feature = "perf_profile")] profiling: &mut crate::app::profiler::producer::WindowProfiler,
) -> (Node, ElementRect, Placement) {
  let OverlayPlacing {
    anchor,
    placement,
    offset_x,
    offset_y,
    collision,
    at,
    at_placement,
    clear,
    within,
  } = placing;
  // A layer is in the direction of where it is declared (`LayerScope`), or the app's: its `Start` and `End`
  // above and below its anchor are that direction's, and it is placed by the sides they are.
  let direction = node.direction_scope.unwrap_or_else(|| layout_engine.direction());
  let placement = placement.by_side(direction);
  let at_placement = at_placement.map(|placement| placement.by_side(direction));
  let measure_constraints = Constraints::loose(Size::new(
    constraints.max_width.min(viewport.width).max(0.0),
    constraints.max_height.min(viewport.height).max(0.0),
  ));
  let pending_runtime_layout_dirty = has_pending_layout_dirty_recursive(&node);
  // Measured as its content sizes it, not at the size an earlier placing gave it.
  let measure_node = node.clone_for_reuse().statically_positioned();
  let measured = crate::app::profiler::producer::layout_compute(
    #[cfg(feature = "perf_profile")]
    profiling,
    || layout_engine.compute(glyph_engine, &measure_node, measure_constraints, theme_changed),
  );
  if pending_runtime_layout_dirty {
    invalidate_layout_cache_recursive(&node);
  }
  let overlay_size = measured.size;
  let placed;
  let (x, y) = match (at, at_placement) {
    // By the point as by an anchor of no size there, flipped where the window less what it keeps clear of has no
    // room that way.
    (Some(point), Some(placement)) => {
      let [top, right, bottom, left] = clear;
      let (px, py) = (point.0 - left, point.1 - top);
      let anchor = ElementRect {
        x: px,
        y: py,
        relative_x: px,
        relative_y: py,
        width: 0.0,
        height: 0.0,
      };
      let room = Size::new(
        (viewport.width - left - right).max(0.0),
        (viewport.height - top - bottom).max(0.0),
      );
      let placement = resolve_overlay_collision(placement, anchor, overlay_size, room, offset_x, offset_y, collision);
      placed = placement;
      let (x, y) = overlay_position(anchor, overlay_size, placement, offset_x, offset_y);
      (x + left, y + top)
    }
    (Some(point), None) => {
      let (x, y) = point_position(
        point,
        overlay_size,
        viewport,
        offset_x,
        offset_y,
        collision,
        direction.is_rtl(),
      );
      // Down and toward the end of the point, or on its other side along an axis where it flipped.
      placed = match (y < point.1, x < point.0) {
        (false, false) => Placement::BottomStart,
        (false, true) => Placement::BottomEnd,
        (true, false) => Placement::TopStart,
        (true, true) => Placement::TopEnd,
      };
      (x, y)
    }
    (None, _) => {
      // It flips where the box it is kept inside has no room, the window's or an element's: the anchor is taken
      // into that box's space.
      let (frame_x, frame_y, room) = within.map_or_else(
        || {
          // The window less what it keeps clear of: its title bar, a phone's safe area.
          let [top, right, bottom, left] = clear;
          let room = Size::new(
            (viewport.width - left - right).max(0.0),
            (viewport.height - top - bottom).max(0.0),
          );
          (left, top, room)
        },
        |frame| (frame.x, frame.y, Size::new(frame.width, frame.height)),
      );
      let moved = ElementRect {
        x: anchor.x - frame_x,
        y: anchor.y - frame_y,
        ..anchor
      };
      let placement = resolve_overlay_collision(placement, moved, overlay_size, room, offset_x, offset_y, collision);
      placed = placement;
      overlay_position(anchor, overlay_size, placement, offset_x, offset_y)
    }
  };
  let (x, y) = if matches!(collision, CollisionStrategy::Clamp | CollisionStrategy::FlipThenClamp) {
    let [top, right, bottom, left] = clear;
    let room = Size::new(
      (viewport.width - left - right).max(overlay_size.width.min(viewport.width)),
      (viewport.height - top - bottom).max(overlay_size.height.min(viewport.height)),
    );
    let (x, y) = clamp_overlay_position(x - left, y - top, overlay_size, room);
    let (x, y) = (x + left, y + top);
    // Into the element's box, then into the window, which wins.
    let (x, y) = match within {
      Some(frame) => {
        let (x, y) = clamp_overlay_position(
          x - frame.x,
          y - frame.y,
          overlay_size,
          Size::new(frame.width, frame.height),
        );
        (x + frame.x, y + frame.y)
      }
      None => (x, y),
    };
    clamp_overlay_position(x, y, overlay_size, viewport)
  } else {
    (x, y)
  };

  let bounds = ElementRect {
    x,
    y,
    relative_x: x,
    relative_y: y,
    width: overlay_size.width,
    height: overlay_size.height,
  };
  (
    node.absolute_positioned(
      x,
      y,
      Some(Dimension::Px(overlay_size.width)),
      Some(Dimension::Px(overlay_size.height)),
    ),
    bounds,
    placed,
  )
}

fn invalidate_layout_cache_recursive(node: &Node) {
  node.layout_cache.invalidate();
  for child in node.children() {
    invalidate_layout_cache_recursive(child);
  }
  if let Some(spec) = node.modal_declaration() {
    invalidate_layout_cache_recursive(&spec.node);
  }
  if let Some(spec) = node.overlay_declaration() {
    invalidate_layout_cache_recursive(&spec.node);
  }
}

fn resolve_overlay_collision(
  placement: Placement,
  anchor: ElementRect,
  overlay: Size,
  viewport: Size,
  offset_x: f32,
  offset_y: f32,
  collision: CollisionStrategy,
) -> Placement {
  if !matches!(collision, CollisionStrategy::Flip | CollisionStrategy::FlipThenClamp) {
    return placement;
  }

  let (x, y) = overlay_position(anchor, overlay, placement, offset_x, offset_y);
  match placement {
    Placement::TopStart | Placement::Top | Placement::TopEnd if y < 0.0 => opposite_placement(placement),
    Placement::BottomStart | Placement::Bottom | Placement::BottomEnd if y + overlay.height > viewport.height => {
      opposite_placement(placement)
    }
    Placement::LeftStart | Placement::Left | Placement::LeftEnd if x < 0.0 => opposite_placement(placement),
    Placement::RightStart | Placement::Right | Placement::RightEnd if x + overlay.width > viewport.width => {
      opposite_placement(placement)
    }
    _ => placement,
  }
}

fn opposite_placement(placement: Placement) -> Placement {
  match placement {
    Placement::TopStart => Placement::BottomStart,
    Placement::Top => Placement::Bottom,
    Placement::TopEnd => Placement::BottomEnd,
    Placement::BottomStart => Placement::TopStart,
    Placement::Bottom => Placement::Top,
    Placement::BottomEnd => Placement::TopEnd,
    Placement::LeftStart => Placement::RightStart,
    Placement::Left => Placement::Right,
    Placement::LeftEnd => Placement::RightEnd,
    Placement::RightStart => Placement::LeftStart,
    Placement::Right => Placement::Left,
    Placement::RightEnd => Placement::LeftEnd,
  }
}

fn overlay_position(
  anchor: ElementRect,
  overlay: Size,
  placement: Placement,
  offset_x: f32,
  offset_y: f32,
) -> (f32, f32) {
  let left = anchor.x;
  let right = anchor.x + anchor.width;
  let top = anchor.y;
  let bottom = anchor.y + anchor.height;
  let center_x = anchor.x + anchor.width * 0.5;
  let center_y = anchor.y + anchor.height * 0.5;

  match placement {
    Placement::TopStart => (left + offset_x, top - overlay.height - offset_y),
    Placement::Top => (
      center_x - overlay.width * 0.5 + offset_x,
      top - overlay.height - offset_y,
    ),
    Placement::TopEnd => (right - overlay.width + offset_x, top - overlay.height - offset_y),
    Placement::BottomStart => (left + offset_x, bottom + offset_y),
    Placement::Bottom => (center_x - overlay.width * 0.5 + offset_x, bottom + offset_y),
    Placement::BottomEnd => (right - overlay.width + offset_x, bottom + offset_y),
    Placement::LeftStart => (left - overlay.width - offset_x, top + offset_y),
    Placement::Left => (
      left - overlay.width - offset_x,
      center_y - overlay.height * 0.5 + offset_y,
    ),
    Placement::LeftEnd => (left - overlay.width - offset_x, bottom - overlay.height + offset_y),
    Placement::RightStart => (right + offset_x, top + offset_y),
    Placement::Right => (right + offset_x, center_y - overlay.height * 0.5 + offset_y),
    Placement::RightEnd => (right + offset_x, bottom - overlay.height + offset_y),
  }
}

/// Where an overlay that stands at `point` of the window is: down and toward the end from the point, `offset_x` and
/// `offset_y` away from it, and on the other side of the point along an axis where the window has no room that way
/// and the other side has, as a context menu opens. Kept inside the window by the clamp that follows.
fn point_position(
  point: (f32, f32),
  overlay: Size,
  viewport: Size,
  offset_x: f32,
  offset_y: f32,
  collision: CollisionStrategy,
  rtl: bool,
) -> (f32, f32) {
  let flips = matches!(collision, CollisionStrategy::Flip | CollisionStrategy::FlipThenClamp);
  let along = |at: f32, offset: f32, size: f32, room: f32| {
    let after = at + offset;
    let before = at - offset - size;
    if flips && after + size > room && before >= 0.0 {
      before
    } else {
      after
    }
  };
  // Toward the end is to the left of the point right to left, and to its right where there is no room.
  let toward_left = |at: f32, offset: f32, size: f32, room: f32| {
    let after = at + offset;
    let before = at - offset - size;
    if flips && before < 0.0 && after + size <= room {
      after
    } else {
      before
    }
  };
  (
    if rtl {
      toward_left(point.0, offset_x, overlay.width, viewport.width)
    } else {
      along(point.0, offset_x, overlay.width, viewport.width)
    },
    along(point.1, offset_y, overlay.height, viewport.height),
  )
}

fn clamp_overlay_position(x: f32, y: f32, overlay: Size, viewport: Size) -> (f32, f32) {
  let max_x = (viewport.width - overlay.width).max(0.0);
  let max_y = (viewport.height - overlay.height).max(0.0);
  (x.clamp(0.0, max_x), y.clamp(0.0, max_y))
}

/// The text input in a combobox, which takes the focus a press on the combobox gives.
fn combobox_input_id(node: &Node) -> Option<NodeId> {
  if matches!(node.node_kind(), NodeKind::TextInput { .. }) {
    return Some(node.node_id());
  }
  node.children().iter().find_map(combobox_input_id)
}

/// Close every open select; returns whether any were open.
fn close_all_open_selects(node: &Node) -> bool {
  close_open_selects_except(node, None)
}

fn close_open_selects_except(node: &Node, except: Option<NodeId>) -> bool {
  let mut changed = false;
  if let NodeKind::Select { state } = node.node_kind()
    && Some(node.node_id()) != except
    && state.is_open()
  {
    state.set_open(false);
    changed = true;
  }
  for child in node.children() {
    changed |= close_open_selects_except(child, except);
  }
  changed
}

fn scroll_axes(direction: ScrollDirection) -> &'static [ScrollAxis] {
  match direction {
    ScrollDirection::Horizontal => &[ScrollAxis::Horizontal],
    ScrollDirection::Vertical => &[ScrollAxis::Vertical],
    ScrollDirection::Both => &[ScrollAxis::Vertical, ScrollAxis::Horizontal],
  }
}

fn scroll_delta_can_be_consumed_by_hits(
  hits: &[(&Node, HitRect)],
  delta_x: f32,
  delta_y: f32,
  gesture_dy: f32,
  animated: bool,
) -> bool {
  let remaining_dx = -delta_x;
  let remaining_dy = -delta_y;

  if remaining_dx == 0.0 && remaining_dy == 0.0 {
    return false;
  }

  for (node, _) in hits {
    let Some((state, direction)) = node.scroll_container() else {
      continue;
    };
    let (dx, dy) = node_scroll_deltas(node, direction, remaining_dx, remaining_dy, gesture_dy);
    if scroll_axis_delta_can_be_consumed(&state, ScrollAxis::Horizontal, dx, animated)
      || scroll_axis_delta_can_be_consumed(&state, ScrollAxis::Vertical, dy, animated)
    {
      return true;
    }
  }

  false
}

fn scroll_delta_targets_scroll_container(
  hits: &[(&Node, HitRect)],
  delta_x: f32,
  delta_y: f32,
  gesture_dy: f32,
) -> bool {
  hits.iter().any(|(node, _)| {
    let Some((_, direction)) = node.scroll_container() else {
      return false;
    };
    node_scroll_deltas(node, direction, -delta_x, -delta_y, gesture_dy) != (0.0, 0.0)
  })
}

/// The part of a wheel or swipe delta the scroll container `node` takes, as [`scroll_container_deltas`] says,
/// but for a container that is scrolled sideways by a wheel turned up and down (`wheel_across`): a delta with no
/// sideways part is taken across.
fn node_scroll_deltas(
  node: &Node,
  direction: ScrollDirection,
  delta_x: f32,
  delta_y: f32,
  gesture_dy: f32,
) -> (f32, f32) {
  if node.wheels_across() && delta_x == 0.0 && delta_y != 0.0 && direction != ScrollDirection::Vertical {
    return (delta_y, 0.0);
  }
  scroll_container_deltas(direction, delta_x, delta_y, gesture_dy)
}

/// The part of a wheel or swipe delta a scroll container takes: the axes it
/// scrolls. A container that scrolls sideways only takes the x delta of a
/// mostly vertical gesture (`|dx| < |gesture_dy|`, the vertical delta of
/// this event or of the one just before it at the same pointer, see
/// [`Tree::wheel_gesture_vertical`]) not at all, leaving the whole delta to
/// the containers around it: a chat's slightly slanted trackpad swipe
/// scrolls the chat and nudges no code block under the pointer. A
/// deliberate sideways swipe and Shift+wheel (which the shell delivers with
/// `dy == 0`) still scroll it.
fn scroll_container_deltas(direction: ScrollDirection, delta_x: f32, delta_y: f32, gesture_dy: f32) -> (f32, f32) {
  let dx = match direction {
    ScrollDirection::Horizontal if delta_x.abs() < gesture_dy.abs() => 0.0,
    ScrollDirection::Horizontal | ScrollDirection::Both => delta_x,
    ScrollDirection::Vertical => 0.0,
  };
  let dy = match direction {
    ScrollDirection::Vertical | ScrollDirection::Both => delta_y,
    ScrollDirection::Horizontal => 0.0,
  };
  (dx, dy)
}

fn scroll_handlers_present_for_phase(hits: &[(&Node, HitRect)], phase: ScrollPhase) -> bool {
  hits.iter().any(|(node, _)| match phase {
    ScrollPhase::Start => !node.events.on_scroll_start.is_empty(),
    ScrollPhase::Scroll => !node.events.on_scroll.is_empty(),
    ScrollPhase::End => !node.events.on_scroll_end.is_empty(),
  })
}

/// Whether `state` can scroll by `delta` along `axis`: from where it is drawn, or for a delta that is
/// `animated` from where it is going ([`ScrollState::scroll_target`]).
fn scroll_axis_delta_can_be_consumed(state: &ScrollState, axis: ScrollAxis, delta: f32, animated: bool) -> bool {
  if delta == 0.0 {
    return false;
  }

  // A device's delta is by the sides, and so is what it is weighed against.
  let (scroll_x, scroll_y) = if animated {
    state.scroll_target_left()
  } else {
    (state.scroll_left(), state.scroll_y())
  };
  match axis {
    ScrollAxis::Horizontal => {
      let overflow = state.content_width() - state.viewport_width();
      let max_scroll_x = overflow.max(0.0);
      (overflow == 0.0 && delta > 0.0 && state.equal_overflow_scroll_probe_enabled())
        || (overflow > 0.0 && delta > 0.0 && scroll_x < max_scroll_x)
        || (delta < 0.0 && scroll_x > 0.0)
    }
    ScrollAxis::Vertical => {
      let overflow = state.content_height() - state.viewport_height();
      let max_scroll_y = overflow.max(0.0);
      (overflow == 0.0 && delta > 0.0 && state.equal_overflow_scroll_probe_enabled())
        || (overflow > 0.0 && delta > 0.0 && scroll_y < max_scroll_y)
        || (delta < 0.0 && scroll_y > 0.0)
    }
  }
}

#[derive(Clone)]
struct ScrollDrag {
  target_id: NodeId,
  state: ScrollState,
  axis: ScrollAxis,
  /// The press landed on the thumb, so moves drag it. A press on the track
  /// pages once and then only holds the pointer until the release.
  drags_thumb: bool,
}

#[derive(Clone)]
struct SliderDrag {
  target_id: NodeId,
  binding_id: usize,
  state: SliderState,
  /// The thumb the drag began on: of a range, the one it moves however near the other it goes.
  thumb: SliderThumb,
  axis: SliderAxis,
  on_finish: Vec<VoidEventHandler>,
}

impl SliderDrag {
  fn update(&self, x: f32, y: f32) -> bool {
    let ratio = self.axis.ratio(x, y);
    self.state.set_active_thumb(self.thumb);
    self.state.set_drag_ratio(ratio);
    self.state.set_from_ratio_of(self.thumb, ratio)
  }

  fn finish(&self) {
    self.state.clear_drag_ratio();
    self.state.change_ended();
    for on_finish in &self.on_finish {
      on_finish.call();
    }
  }
}

#[derive(Clone)]
struct TextSelectionDrag {
  kind: TextSelectionDragKind,
  x: f32,
  y: f32,
  transform: Transform2D,
}

/// Where a selection of the selectable texts started: the text pressed and
/// the caret in it. A Shift press extends the selection from here to the
/// pressed point, as in a browser, and a drag with Shift held goes on from
/// there.
#[derive(Clone, Copy)]
struct SelectableTextAnchor {
  node_id: NodeId,
  index: usize,
}

impl SelectableTextAnchor {
  /// The drag that extends the selection from this anchor to `caret` in the
  /// text `end_id`, selecting that range now; `None` when the anchor's text
  /// is gone or no longer selectable.
  fn extend_to(self, root: &Node, end_id: NodeId, caret: usize) -> Option<TextSelectionDragKind> {
    let (state, value) = selectable_text_state_and_value(find_node_by_id(root, self.node_id)?)?;
    set_selectable_text_range(root, self.node_id, self.index, end_id, caret);
    Some(TextSelectionDragKind::Text {
      start_id: self.node_id,
      anchor: self.index,
      state,
      value,
      preserve_existing: false,
    })
  }
}

#[derive(Clone)]
enum TextSelectionDragKind {
  Input {
    target_id: NodeId,
    state: TextInputState,
  },
  Text {
    start_id: NodeId,
    anchor: usize,
    state: TextState,
    value: String,
    preserve_existing: bool,
  },
}

impl TextSelectionDrag {
  /// Ends the drag: what it did besides selecting, the resize of an object of a text input, is done.
  fn finish(&self, root: Option<&Node>) {
    if let TextSelectionDragKind::Input { state, .. } = &self.kind {
      root
        .and_then(|root| self.current_input_state(root))
        .unwrap_or(state)
        .end_object_resize();
    }
  }

  fn update(&self, x: f32, y: f32) {
    let (local_x, local_y) = self.local_point(x, y);
    match &self.kind {
      TextSelectionDragKind::Input { state, .. } => state.update_selection_to_point(local_x - self.x, local_y - self.y),
      TextSelectionDragKind::Text { state, value, .. } => {
        state.update_selection_to_point(value, local_x - self.x, local_y - self.y)
      }
    }
  }

  fn update_with_tree(
    &self,
    root: &Node,
    layout: &LayoutResult,
    x: f32,
    y: f32,
    radii: &crate::app::theme::ThemeRadii,
  ) {
    match &self.kind {
      TextSelectionDragKind::Input { .. } => {
        let Some(state) = self.current_input_state(root) else {
          self.update(x, y);
          return;
        };
        let (local_x, local_y) = self.local_point(x, y);
        state.update_selection_to_point(local_x - self.x, local_y - self.y);
      }
      TextSelectionDragKind::Text {
        start_id,
        anchor,
        preserve_existing,
        ..
      } if !preserve_existing => {
        if let Some((node, rect)) = selectable_text_endpoint(root, layout, x, y, radii)
          && let Some((state, value)) = selectable_text_state_and_value(node)
        {
          let caret = state.caret_index_at_point(&value, rect.local_x - rect.x, rect.local_y - rect.y);
          set_selectable_text_range(root, *start_id, *anchor, node.node_id(), caret);
        } else {
          self.update(x, y);
        }
      }
      TextSelectionDragKind::Text { .. } => self.update(x, y),
    }
  }

  fn has_selection(&self, root: Option<&Node>) -> bool {
    match &self.kind {
      TextSelectionDragKind::Input { state, .. } => root
        .and_then(|root| self.current_input_state(root))
        .unwrap_or(state)
        .has_selection(),
      TextSelectionDragKind::Text {
        state,
        value,
        preserve_existing,
        ..
      } => {
        if !preserve_existing && let Some(root) = root {
          has_selected_selectable_text(root)
        } else {
          state.has_selection(value)
        }
      }
    }
  }

  fn current_input_state<'a>(&self, root: &'a Node) -> Option<&'a TextInputState> {
    let TextSelectionDragKind::Input { target_id, .. } = &self.kind else {
      return None;
    };
    let node = find_node_by_id(root, *target_id)?;
    let NodeKind::TextInput { state, .. } = node.node_kind() else {
      return None;
    };
    Some(state)
  }

  fn local_point(&self, x: f32, y: f32) -> (f32, f32) {
    if self.transform.is_identity() {
      return (x, y);
    }

    let Some(inverse) = self.transform.inverse_affine() else {
      return (x, y);
    };
    inverse.transform_point(x, y)
  }
}

fn text_input_vertical_offset(state: &TextInputState, height: f32) -> f32 {
  if state.overflow() == TextInputOverflow::Scroll {
    ((height - state.caret_height()).max(0.0)) * 0.5
  } else {
    0.0
  }
}

type DragCallback = EventHandler<DragEvent>;
type DropCallback = EventHandler<DropEvent>;

struct ActiveDrag {
  target_id: NodeId,
  start_x: f32,
  start_y: f32,
  last_x: f32,
  last_y: f32,
  button: MouseButton,
  on_move: Vec<DragCallback>,
  on_end: Vec<DragCallback>,
  payload: Option<crate::app::events::DragPayload>,
  /// The cursor under the pointer where the drag began, which the window shows until the release.
  cursor: CursorIcon,
  /// The scroll container the drag scrolls while its pointer is at the container's edge (`drag_autoscroll`).
  autoscroll: Option<autoscroll::DragScroll>,
}

impl ActiveDrag {
  /// The drag's event at `x`, `y` in a window `window` large, both logical.
  fn event(&self, x: f32, y: f32, drop_result: Option<DropResult>, window: Size) -> DragEvent {
    DragEvent {
      x,
      y,
      start_x: self.start_x,
      start_y: self.start_y,
      delta_x: x - self.last_x,
      delta_y: y - self.last_y,
      total_delta_x: x - self.start_x,
      total_delta_y: y - self.start_y,
      button: self.button,
      target_id: self.target_id,
      drop_result,
      outside_window: x < 0.0 || y < 0.0 || x >= window.width || y >= window.height,
    }
  }
}

#[derive(Default)]
struct ClickTracker {
  pending_click: Option<PendingClick>,
}

impl ClickTracker {
  fn has_pending(&self) -> bool {
    self.pending_click.is_some()
  }

  fn pending_matches(
    &self,
    now: Instant,
    position: (f32, f32),
    button: MouseButton,
    target_id: NodeId,
    distance: f32,
    interval: Duration,
  ) -> bool {
    self.pending_click.is_some_and(|pending| {
      pending.button == button
        && pending.target_id == target_id
        && now.duration_since(pending.time) <= interval
        && distance_squared(pending.position, position) <= distance * distance
    })
  }

  fn pending_match_for_targets(
    &self,
    now: Instant,
    position: (f32, f32),
    button: MouseButton,
    target_ids: &[NodeId],
    distance: f32,
    interval: Duration,
  ) -> Option<NodeId> {
    let pending = self.pending_click?;
    if pending.button != button
      || now.duration_since(pending.time) > interval
      || distance_squared(pending.position, position) > distance * distance
    {
      return None;
    }

    target_ids
      .iter()
      .copied()
      .find(|target_id| *target_id == pending.target_id)
  }

  fn pending_is_due(&self, now: Instant, interval: Duration) -> bool {
    self
      .pending_click
      .is_some_and(|pending| now.duration_since(pending.time) > interval)
  }

  /// Holds back a click of the input being delivered now, with its source and what pressed.
  fn set_pending(
    &mut self,
    now: Instant,
    position: (f32, f32),
    button: MouseButton,
    modifiers: MouseModifiers,
    target_id: NodeId,
    kind: crate::app::events::PointerKind,
  ) {
    self.pending_click = Some(PendingClick {
      time: now,
      position,
      button,
      modifiers,
      target_id,
      source: input_source(),
      kind,
    });
  }

  fn take_pending(&mut self) -> Option<PendingClick> {
    self.pending_click.take()
  }
}

#[derive(Clone, Copy)]
struct PendingClick {
  time: Instant,
  position: (f32, f32),
  button: MouseButton,
  modifiers: MouseModifiers,
  target_id: NodeId,
  /// Where the input that made the click came from.
  source: InputSource,
  /// What pressed: a click held back for a finger's double tap is still a finger's when it is told.
  kind: crate::app::events::PointerKind,
}

struct ClickPress {
  position: (f32, f32),
  button: MouseButton,
  target_ids: Vec<NodeId>,
  transient_root: Option<NodeId>,
}

#[derive(Clone, Copy)]
enum ClickDispatchTarget {
  Node(NodeId),
  CurrentHit,
}

/// How a scroll came: animated, as a mouse's notches are where motion is not reduced ([`Tree::wheel`]); a
/// mouse's notches, animated or not; and the keys held.
#[derive(Clone, Copy, Default)]
struct ScrollInput {
  animated: bool,
  notched: bool,
  modifiers: MouseModifiers,
  /// What moves the content: a wheel or a touchpad, unless a finger's gesture says otherwise.
  source: ScrollSource,
}

#[derive(Clone, Copy, Default)]
struct MouseModifiers {
  shift: bool,
  ctrl: bool,
  alt: bool,
  meta: bool,
}

impl MouseModifiers {
  /// The click a key with these modifiers makes on `target_id`: Enter on a
  /// focused link, Enter or Space on a focused button.
  fn keyboard_click(self, target_id: NodeId) -> MouseEvent {
    MouseEvent {
      x: 0.0,
      y: 0.0,
      button: MouseButton::Left,
      kind: MouseEventKind::Click,
      shift: self.shift,
      ctrl: self.ctrl,
      alt: self.alt,
      meta: self.meta,
      from_keyboard: true,
      pointer_kind: crate::app::events::PointerKind::Mouse,
      target_id,
      time: Instant::now(),
      control: EventControl::new(),
    }
  }
}

#[derive(Default)]
struct TextClickTracker {
  previous: Option<TextClick>,
}

impl TextClickTracker {
  /// How many presses the one on `target_id` is in a run: a press on the same text, at the same point, soon
  /// enough after the one before it goes on with its run. So does a press on another text where the one pressed
  /// before is `gone` from the tree: what took its place under the pointer (the text an editor is typed in, in
  /// place of the document it showed while it was read).
  fn record(
    &mut self,
    now: Instant,
    position: (f32, f32),
    button: MouseButton,
    target_id: NodeId,
    distance: f32,
    interval: Duration,
    gone: impl Fn(NodeId) -> bool,
  ) -> u8 {
    let count = self
      .previous
      .filter(|previous| {
        previous.button == button
          && now.duration_since(previous.time) <= interval
          && distance_squared(previous.position, position) <= distance * distance
          && (previous.target_id == target_id || gone(previous.target_id))
      })
      .map(|previous| (previous.count + 1).min(3))
      .unwrap_or(1);

    self.previous = Some(TextClick {
      time: now,
      position,
      button,
      target_id,
      count,
    });

    count
  }
}

#[derive(Clone, Copy)]
struct TextClick {
  time: Instant,
  position: (f32, f32),
  button: MouseButton,
  target_id: NodeId,
  count: u8,
}

#[derive(Clone, Copy)]
struct SuppressedClick {
  time: Instant,
  position: (f32, f32),
  button: MouseButton,
}

fn distance_squared(a: (f32, f32), b: (f32, f32)) -> f32 {
  let dx = a.0 - b.0;
  let dy = a.1 - b.1;
  dx * dx + dy * dy
}

impl Drop for Tree {
  fn drop(&mut self) {
    self.set_key_capture(false);
    self.clear_focus();
    #[cfg(feature = "canvas")]
    if let Some(root) = &self.root {
      detach_canvas_recursive(root);
    }
    if let Some(component) = self.root_component.take() {
      component.on_unmounted();
    }
  }
}

fn find_element_recursive(
  node: &mut Node,
  layout: &LayoutResult,
  abs_x: f32,
  abs_y: f32,
  parent_x: f32,
  parent_y: f32,
  predicate: &impl for<'b> Fn(ElementRef<'b>) -> bool,
) -> Option<OwnedElementRef> {
  if layout.dropped {
    return find_element_in_dropped(node, abs_x, abs_y, parent_x, parent_y, predicate);
  }
  // A layer on its way out is painted and nothing else: the app has closed it.
  if node.is_leaving_layer() {
    return None;
  }
  let rect = ElementRect {
    x: abs_x,
    y: abs_y,
    relative_x: abs_x - parent_x,
    relative_y: abs_y - parent_y,
    width: layout.size.width,
    height: layout.size.height,
  };
  if predicate(ElementRef::new(node)) {
    return Some(found_element_ref(node, rect));
  }

  for (child_layout, child_node) in layout.children.iter().zip(node.children.iter_mut()) {
    if let Some(found) = find_element_recursive(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      abs_x,
      abs_y,
      predicate,
    ) {
      return Some(found);
    }
  }

  None
}

/// [`find_element_recursive`] inside a subtree its Row/Column dropped: every
/// element there has a zero-size rect at the dropped child's place, as
/// [`collapse_dropped_element_refs`] reports it.
fn find_element_in_dropped(
  node: &mut Node,
  abs_x: f32,
  abs_y: f32,
  parent_x: f32,
  parent_y: f32,
  predicate: &impl for<'b> Fn(ElementRef<'b>) -> bool,
) -> Option<OwnedElementRef> {
  if predicate(ElementRef::new(node)) {
    let rect = ElementRect {
      x: abs_x,
      y: abs_y,
      relative_x: abs_x - parent_x,
      relative_y: abs_y - parent_y,
      width: 0.0,
      height: 0.0,
    };
    return Some(found_element_ref(node, rect));
  }
  node
    .children
    .iter_mut()
    .find_map(|child| find_element_in_dropped(child, abs_x, abs_y, abs_x, abs_y, predicate))
}

fn found_element_ref(node: &mut Node, rect: ElementRect) -> OwnedElementRef {
  let element_ref = node.element_ref_handle();
  #[cfg(feature = "canvas")]
  if let Some(canvas) = node.canvas_handle() {
    element_ref.bind_canvas(&canvas);
  }
  element_ref.update(
    rect.x,
    rect.y,
    rect.relative_x,
    rect.relative_y,
    rect.width,
    rect.height,
  );
  element_ref
}

fn find_by_element_id<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
  if node.element_id() == Some(id) {
    return Some(node);
  }
  node.children().iter().find_map(|child| find_by_element_id(child, id))
}

#[cfg(debug_assertions)]
fn count_element_id_matches(node: &Node, id: &str) -> usize {
  (node.element_id() == Some(id)) as usize
    + node
      .children()
      .iter()
      .map(|child| count_element_id_matches(child, id))
      .sum::<usize>()
}

fn collect_by_class<'a>(node: &'a Node, class: &str, found: &mut Vec<ElementRef<'a>>) {
  if node.has_class(class) {
    found.push(ElementRef::new(node));
  }
  for child in node.children() {
    collect_by_class(child, class, found);
  }
}

fn find_node_by_id_mut(node: &mut Node, id: NodeId) -> Option<&mut Node> {
  if node.node_id() == id {
    return Some(node);
  }
  node
    .children
    .iter_mut()
    .find_map(|child| find_node_by_id_mut(child, id))
}

/// Short-lived mutation handle for a node found via
/// [`Tree::get_element_by_id_mut`].
///
/// Writes go directly into the live node (browser style): in trees with a
/// static root they are permanent, in component trees they last until the
/// owning component re-renders — durable state belongs in signals. Value
/// operations on the typed sub-handles ([`ElementHandle::as_text_input`]
/// etc.) write signal-backed widget state and therefore DO survive
/// re-renders.
pub struct ElementHandle<'t> {
  tree: &'t mut Tree,
  node_id: NodeId,
}

impl<'t> ElementHandle<'t> {
  /// The canvas the element is, where it is one: what it draws and the items it says it holds.
  #[cfg(feature = "canvas")]
  pub fn canvas(&self) -> Option<crate::canvas::CanvasHandle> {
    self.node().and_then(Node::canvas_handle)
  }

  fn node(&self) -> Option<&Node> {
    self
      .tree
      .root
      .as_ref()
      .and_then(|root| find_node_by_id(root, self.node_id))
  }

  fn node_mut(&mut self) -> Option<&mut Node> {
    self
      .tree
      .root
      .as_mut()
      .and_then(|root| find_node_by_id_mut(root, self.node_id))
  }

  fn invalidate_render(&mut self) {
    self.tree.needs_redraw = true;
    self.tree.cached_render_list = None;
  }

  pub fn node_id(&self) -> NodeId {
    self.node_id
  }

  pub fn id(&self) -> Option<&str> {
    self.node()?.element_id()
  }

  pub fn tag_name(&self) -> Option<&str> {
    self.node().map(Node::tag_name)
  }

  pub fn text_content(&self) -> Option<&str> {
    self.node()?.text_content()
  }

  /// What the element is said to be under `name` to tooling: what its `describe(name, ..)` said when it was built,
  /// or what its ref said since (`ElementRefMut::describe`), as `lurq_inspect` reads it. Kept only with the `mcp` or
  /// `devtools` feature.
  #[cfg(any(feature = "devtools", feature = "mcp"))]
  pub fn description(&self, name: &str) -> Option<String> {
    self
      .node()?
      .debug_attrs()
      .iter()
      .find(|(said, _)| said.as_ref() == name)
      .map(|(_, value)| value.to_string())
  }

  pub fn has_class(&self, class: &str) -> bool {
    self.node().is_some_and(|node| node.has_class(class))
  }

  /// Appends a class, deduplicating like the DOM's `classList.add`.
  /// Classes only affect lookup — there is no selector-based styling.
  pub fn add_class(&mut self, class: impl Into<Arc<str>>) {
    if let Some(node) = self.node_mut() {
      node.push_class(class.into());
    }
  }

  pub fn remove_class(&mut self, class: &str) {
    if let Some(node) = self.node_mut() {
      node.remove_class(class);
    }
  }

  /// DOM `classList.toggle`: returns whether the class is present afterwards.
  pub fn toggle_class(&mut self, class: &str) -> bool {
    let Some(node) = self.node_mut() else {
      return false;
    };
    if node.has_class(class) {
      node.remove_class(class);
      false
    } else {
      node.push_class(Arc::from(class));
      true
    }
  }

  /// The node's absolute bounds from the most recent layout pass, or `None`
  /// before the first pass.
  pub fn bounds(&self) -> Option<ElementRect> {
    let root = self.tree.root.as_ref()?;
    let layout = self.tree.last_layout.as_ref()?;
    let path = find_path_by_id(root, self.node_id)?;
    let mut result: &LayoutResult = layout;
    let (mut abs_x, mut abs_y, mut rel_x, mut rel_y) = (0.0, 0.0, 0.0, 0.0);
    for (depth, &index) in path.iter().enumerate() {
      let child = result.children.get(index)?;
      rel_x = child.offset.x;
      rel_y = child.offset.y;
      abs_x += rel_x;
      abs_y += rel_y;
      result = child.result.as_ref();
      if result.dropped {
        // Inside a dropped subtree every element sits, at zero size, at the
        // dropped child's place in its line.
        if depth + 1 < path.len() {
          (rel_x, rel_y) = (0.0, 0.0);
        }
        break;
      }
    }
    Some(ElementRect {
      x: abs_x,
      y: abs_y,
      relative_x: rel_x,
      relative_y: rel_y,
      width: result.size.width,
      height: result.size.height,
    })
  }

  pub fn set_background(&mut self, color: impl Into<crate::node::BackgroundColor>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::background(node, color);
    self.invalidate_render();
  }

  pub fn set_background_gradient(&mut self, gradient: impl Into<crate::node::Gradient>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::background_gradient(node, gradient);
    self.invalidate_render();
  }

  pub fn set_corner_radius(&mut self, radius: impl Into<crate::node::RadiusValue>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::corner_radius(node, radius);
    self.invalidate_render();
  }

  pub fn set_box_shadow(&mut self, shadow: impl Into<crate::node::BoxShadowValue>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::box_shadow(node, shadow);
    self.invalidate_render();
  }

  pub fn set_border(&mut self, border: crate::node::border::Border) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::border(node, border);
    self.invalidate_render();
  }

  pub fn set_opacity(&mut self, opacity: f32) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::opacity(node, opacity);
    self.invalidate_render();
  }

  pub fn set_text_color(&mut self, color: impl Into<crate::node::TextColor>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::text_color(node, color);
    self.invalidate_render();
  }

  /// Sets the color of the text in the element and under it; see `Node::foreground`.
  pub fn set_foreground(&mut self, color: impl Into<crate::node::TextColor>) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::foreground(node, color);
    self.invalidate_render();
  }

  /// Disables or enables the element and everything in it; see `Node::disabled`.
  pub fn set_disabled(&mut self, disabled: bool) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::disabled(node, disabled);
    self.tree.sync_disabled_under(self.node_id);
    self.invalidate_render();
  }

  /// Sets the line drawn around the element; see `Outline`.
  pub fn set_outline(&mut self, outline: crate::node::Outline) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::outline(node, outline);
    self.invalidate_render();
  }

  /// Replaces the node's text content. On `TextInput` nodes use
  /// [`ElementHandle::as_text_input`] + `set_value` instead — the input's
  /// signal-backed value overwrites raw text content on the next pass.
  pub fn set_text_content(&mut self, text: impl Into<String>) {
    let Some(node) = self.node_mut() else { return };
    node.text_content.set(Some(text.into()));
    // The pass' fast path only scans persistent dirty flags, so a live
    // mutation must leave one behind (builder-time invalidation clears them).
    node.layout_cache.mark_local_dirty();
    self.invalidate_render();
  }

  pub fn set_size(
    &mut self,
    width: impl Into<crate::node::dimension::Dimension>,
    height: impl Into<crate::node::dimension::Dimension>,
  ) {
    let Some(node) = self.node_mut() else { return };
    NodeUpdate::size(node, width, height);
    // See `set_text_content` — the fast path needs a persistent dirty flag.
    node.layout_cache.mark_local_dirty();
    self.invalidate_render();
  }

  /// DOM `el.click()`: invokes this node's own `on_click` handlers with a
  /// synthesized left-button [`MouseEvent`] at the node's bounds center
  /// (zeros before the first layout pass). No hit-testing — this works even
  /// when the node is occluded. Focusable nodes are focused first and submit
  /// buttons submit their form, like a real browser click. For
  /// pointer-fidelity clicks use [`Tree::mouse_down`] / [`Tree::mouse_up`].
  pub fn click(&mut self) {
    if self.tree.is_node_disabled(self.node_id) {
      return;
    }
    let center = self.bounds().map(|bounds| bounds.center()).unwrap_or((0.0, 0.0));
    let Some(node) = self.node() else { return };
    // A node that keeps the focus where it was on a press (`focus_on_press(false)`) is not focused by its click.
    let focusable = node.is_focusable() && !node.events.press_keeps_focus;
    let button_kind = node.button_kind_value();
    let handlers = node.events.on_click.clone();
    self.tree.set_input_modality(focus_visible::InputModality::Mouse);
    if focusable {
      self.tree.focus_node(FocusTarget {
        input_id: self.node_id,
        event_id: self.node_id,
      });
    }
    let event = MouseEvent {
      x: center.0,
      y: center.1,
      button: MouseButton::Left,
      kind: MouseEventKind::Click,
      shift: false,
      ctrl: false,
      alt: false,
      meta: false,
      from_keyboard: false,
      pointer_kind: crate::app::events::PointerKind::Mouse,
      target_id: self.node_id,
      time: Instant::now(),
      control: EventControl::new(),
    };
    for handler in handlers {
      handler.call(&event);
    }
    #[cfg(feature = "form")]
    if button_kind == Some(ButtonKind::Submit) {
      self.tree.submit_nearest_form_for_node_id(self.node_id);
    }
    #[cfg(not(feature = "form"))]
    let _ = button_kind;
    self.invalidate_render();
  }

  /// Focuses this node through the tree's focus machinery (fires `on_focus`
  /// / `on_blur` handlers declared on the node itself), then scrolls it into
  /// view in the next pass like [`ElementHandle::scroll_into_view`]. A text
  /// input is scrolled where it is set to be
  /// ([`RevealOnFocus`](crate::node::node_kind::RevealOnFocus)): by default
  /// only while the on-screen keyboard is up.
  pub fn focus(&mut self) {
    self.focus_as(false);
  }

  /// [`focus`](Self::focus), with the focus shown whatever the last input was: its ring is drawn after a press
  /// of the mouse too, as the web's `element.focus({ focusVisible: true })`, until the focus goes elsewhere or a
  /// pointer is pressed. What [`Ctx::focus_visible`] asks.
  pub fn focus_visible(&mut self) {
    self.focus_as(true);
  }

  fn focus_as(&mut self, shown: bool) {
    self.tree.focus_node_as(
      FocusTarget {
        input_id: self.node_id,
        event_id: self.node_id,
      },
      shown,
    );
    if self.tree.focused_node == Some(self.node_id) {
      self.tree.request_focused_into_view(self.node_id);
    }
    self.invalidate_render();
  }

  /// Scrolls this node into view in the next pass: every scroll container
  /// around it scrolls by the smallest amount that shows it, innermost
  /// first, on each axis the container scrolls (the web's
  /// `scrollIntoView({ block: "nearest", inline: "nearest" })`). The app-side
  /// counterpart is [`Ctx::scroll_into_view`].
  pub fn scroll_into_view(&mut self) {
    self.tree.request_scroll_into_view(self.node_id);
    self.invalidate_render();
  }

  /// Removes focus if this node currently holds it; no-op otherwise.
  pub fn blur(&mut self) {
    if self.tree.focused_node == Some(self.node_id) {
      self.tree.blur_focus();
    }
  }

  /// DOM-downcast style: `Some` when the node is a `TextInput`.
  pub fn as_text_input(self) -> Option<TextInputHandle<'t>> {
    matches!(self.node()?.node_kind(), NodeKind::TextInput { .. }).then_some(TextInputHandle { inner: self })
  }

  /// DOM-downcast style: `Some` when the node is a `Checkbox`.
  pub fn as_checkbox(self) -> Option<CheckboxHandle<'t>> {
    matches!(self.node()?.node_kind(), NodeKind::Checkbox { .. }).then_some(CheckboxHandle { inner: self })
  }

  /// DOM-downcast style: `Some` when the node is a `Slider`.
  pub fn as_slider(self) -> Option<SliderHandle<'t>> {
    matches!(self.node()?.node_kind(), NodeKind::Slider { .. }).then_some(SliderHandle { inner: self })
  }

  /// DOM-downcast style: `Some` when the node is a `Select`.
  pub fn as_select(self) -> Option<SelectHandle<'t>> {
    matches!(self.node()?.node_kind(), NodeKind::Select { .. }).then_some(SelectHandle { inner: self })
  }
}

/// Typed interaction handle for `TextInput` nodes; see
/// [`ElementHandle::as_text_input`]. Value writes are signal-backed and
/// survive re-renders.
pub struct TextInputHandle<'t> {
  inner: ElementHandle<'t>,
}

impl TextInputHandle<'_> {
  pub fn mask(&self) -> Option<char> {
    self.state().and_then(TextInputState::mask)
  }

  pub fn is_masked(&self) -> bool {
    self.state().is_some_and(TextInputState::is_masked)
  }

  fn state(&self) -> Option<&TextInputState> {
    match self.inner.node()?.node_kind() {
      NodeKind::TextInput { state, .. } => Some(state),
      _ => None,
    }
  }

  pub fn value(&self) -> String {
    self.state().map(TextInputState::value).unwrap_or_default()
  }

  /// The input method composition the input shows at its caret, if one is
  /// in progress. It is not part of [`value`](Self::value) until committed.
  pub fn composition(&self) -> Option<String> {
    self.state().and_then(TextInputState::composition_text)
  }

  /// DOM `el.value = x` semantics: writes the backing signal and clamps
  /// caret/selection, but does NOT fire `on_input` handlers.
  pub fn set_value(&mut self, value: impl Into<String>) {
    if let Some(state) = self.state() {
      state.set_value(value);
    }
    self.inner.invalidate_render();
  }

  pub fn select_all(&mut self) {
    if let Some(state) = self.state() {
      state.select_all();
    }
    self.inner.invalidate_render();
  }

  /// The selected part of the value, as Ctrl+C copies it; `None` when the
  /// selection is empty.
  pub fn selected_text(&self) -> Option<String> {
    self.state().and_then(TextInputState::selected_text)
  }

  /// What Ctrl+C puts on the clipboard: the selected text, or what a styled
  /// input's [`copy_format`](crate::components::TextInput::copy_format)
  /// makes of the styled selection. `None` when the selection is empty.
  #[cfg(feature = "markdown")]
  pub fn copied_text(&self) -> Option<String> {
    self.state().and_then(TextInputState::clipboard_selection)
  }

  pub fn placeholder(&self) -> Option<String> {
    self.state().and_then(TextInputState::placeholder)
  }

  pub fn set_placeholder(&mut self, placeholder: impl Into<String>) {
    if let Some(state) = self.state() {
      state.set_placeholder(placeholder);
    }
    self.inner.invalidate_render();
  }

  pub fn focus(&mut self) {
    self.inner.focus();
  }
}

/// Typed interaction handle for `Checkbox` nodes; see
/// [`ElementHandle::as_checkbox`].
pub struct CheckboxHandle<'t> {
  inner: ElementHandle<'t>,
}

impl CheckboxHandle<'_> {
  fn state(&self) -> Option<&CheckboxState> {
    match self.inner.node()?.node_kind() {
      NodeKind::Checkbox { state } => Some(state),
      _ => None,
    }
  }

  pub fn is_checked(&self) -> bool {
    self.state().is_some_and(CheckboxState::is_checked)
  }

  pub fn toggle(&mut self) {
    if let Some(state) = self.state() {
      state.toggle();
    }
    self.inner.invalidate_render();
  }

  pub fn set_checked(&mut self, checked: bool) {
    if let Some(state) = self.state() {
      state.set_checked(checked);
    }
    self.inner.invalidate_render();
  }
}

/// Typed interaction handle for `Slider` nodes; see
/// [`ElementHandle::as_slider`].
pub struct SliderHandle<'t> {
  inner: ElementHandle<'t>,
}

impl SliderHandle<'_> {
  fn state(&self) -> Option<&SliderState> {
    match self.inner.node()?.node_kind() {
      NodeKind::Slider { state } => Some(state),
      _ => None,
    }
  }

  /// The value; of a range, its low value.
  pub fn value(&self) -> f32 {
    self.state().map(SliderState::value_f32).unwrap_or_default()
  }

  /// The low value and the high one; of a slider of one value, that value
  /// twice.
  pub fn values(&self) -> (f32, f32) {
    self.state().map(SliderState::values_f32).unwrap_or_default()
  }

  /// Sets the value from a 0..=1 ratio along the track, snapping to the
  /// slider's step, as a press there does: of a range, the nearer thumb
  /// moves.
  pub fn set_from_ratio(&mut self, ratio: f32) {
    if let Some(state) = self.state() {
      state.press_at_ratio(ratio);
    }
    self.inner.invalidate_render();
  }

  /// Steps the value by `delta` slider steps (keyboard-arrow semantics); of
  /// a range, the value of the thumb last pressed or reached by Tab.
  pub fn nudge(&mut self, delta: i32) {
    if let Some(state) = self.state() {
      state.nudge(delta);
    }
    self.inner.invalidate_render();
  }

  pub fn set_range(&mut self, min: i32, max: i32) {
    if let Some(state) = self.state() {
      state.set_range(min, max);
    }
    self.inner.invalidate_render();
  }

  pub fn set_range_f32(&mut self, min: f32, max: f32) {
    if let Some(state) = self.state() {
      state.set_range_f32(min, max);
    }
    self.inner.invalidate_render();
  }

  pub fn set_step(&mut self, step: f32) {
    if let Some(state) = self.state() {
      state.set_step(step);
    }
    self.inner.invalidate_render();
  }
}

/// Typed interaction handle for `Select` nodes; see
/// [`ElementHandle::as_select`].
pub struct SelectHandle<'t> {
  inner: ElementHandle<'t>,
}

impl SelectHandle<'_> {
  fn state(&self) -> Option<&SelectState> {
    match self.inner.node()?.node_kind() {
      NodeKind::Select { state } => Some(state),
      _ => None,
    }
  }

  pub fn is_open(&self) -> bool {
    self.state().is_some_and(SelectState::is_open)
  }

  pub fn set_open(&mut self, open: bool) {
    if let Some(state) = self.state() {
      state.set_open(open);
    }
    self.inner.invalidate_render();
  }

  pub fn toggle_open(&mut self) {
    if let Some(state) = self.state() {
      state.toggle_open();
    }
    self.inner.invalidate_render();
  }

  /// Commits option `index`: fires the select's change callback and, for
  /// single-select, closes the menu.
  pub fn commit(&mut self, index: usize) {
    if let Some(state) = self.state() {
      state.commit(index);
    }
    self.inner.invalidate_render();
  }

  pub fn labels(&self) -> Vec<Arc<str>> {
    self.state().map(SelectState::labels).unwrap_or_default()
  }

  pub fn selected_labels(&self) -> Vec<Arc<str>> {
    self.state().map(SelectState::selected_labels).unwrap_or_default()
  }

  pub fn is_selected(&self, index: usize) -> bool {
    self.state().is_some_and(|state| state.is_selected(index))
  }
}

/// What [`verify_scroll_offsets`] found in one layout. A layout that is stale stays so in every pass until what
/// made it so changes: the pass that first finds it says it at WARN, and the passes after it at DEBUG.
struct StaleLayout {
  /// The pass before this one found something too.
  repeats: bool,
  found: bool,
}

impl StaleLayout {
  /// Marks the pass as one that found something; whether it is the first of its run.
  fn first(&mut self) -> bool {
    self.found = true;
    !self.repeats
  }
}

/// Post-layout invariant probe: every scroll container's child offset in the
/// final layout must equal `-scroll` from its own state. A mismatch means a
/// stale cached layout leaked through the incremental relayout paths.
fn verify_scroll_offsets(node: &Node, result: &crate::layout::layout_result::LayoutResult, stale: &mut StaleLayout) {
  if let LayoutKind::ScrollModifier { state, .. } = node.layout_kind()
    && let Some(child) = result.children.first()
  {
    let expected_y = -state.scroll_y();
    let expected_x = state.viewport_left() - state.scroll_left();
    if (child.offset.y - expected_y).abs() > 0.5 || (child.offset.x - expected_x).abs() > 0.5 {
      crate::core::fault_log::say_fault!(
        stale.first(),
        warn,
        target: "lurq::layout",
        "stale scroll offset in final layout: offset=({:.1},{:.1}) expected=({expected_x:.1},{expected_y:.1}) content_h={:.1}",
        child.offset.x,
        child.offset.y,
        child.result.size.height,
      );
    }
  }
  // A node with a large fixed pixel height (a virtualized list's spacer) must
  // be laid at exactly that height — a mismatch means the final layout served
  // a stale cached result for this subtree. Gated to giant spacers so
  // legitimately clamped fixed-size controls don't produce noise.
  if let Some(crate::node::dimension::Dimension::Px(requested)) = node.frame.height
    && requested > 1000.0
    && (result.size.height - requested).abs() > 0.5
  {
    crate::core::fault_log::say_fault!(
      stale.first(),
      warn,
      target: "lurq::layout",
      "stale child geometry in final layout: laid_h={:.1} requested_h={requested:.1} (tag={} local_dirty={} descendant_dirty={} has_cached={})",
      result.size.height,
      node.tag_name(),
      node.layout_cache.is_local_dirty(),
      node.layout_cache.is_descendant_dirty(),
      node.layout_cache.has_cached_result(),
    );
  }
  // What it checks is in scroll containers: a virtualized list's spacer, an offset kept stale.
  for (child_layout, child) in result.children.iter().zip(node.children()) {
    if child.layout_cache.subtree().scroll {
      verify_scroll_offsets(child, &child_layout.result, stale);
    }
  }
}

/// Find the scroll node sharing `state`'s underlying scroll state — the
/// stable identity of a scroll container across retained-tree rebuilds.
fn find_scroll_node_id_by_state(node: &Node, state: &ScrollState) -> Option<NodeId> {
  if let Some((node_state, _)) = node.scroll_container()
    && node_state.ptr_eq(state)
  {
    return Some(node.node_id());
  }
  for child in node.children() {
    if let Some(found) = find_scroll_node_id_by_state(child, state) {
      return Some(found);
    }
  }
  None
}

/// Dirty the layout of node `id` plus the descendant flags on its ancestor
/// chain, mirroring what the wheel path does through its hit list.
fn mark_scroll_layout_dirty(node: &Node, id: NodeId) -> bool {
  if node.node_id() == id {
    node.layout_cache.mark_local_dirty();
    node.layout_cache.mark_descendant_dirty();
    return true;
  }
  for child in node.children() {
    if mark_scroll_layout_dirty(child, id) {
      node.layout_cache.mark_descendant_dirty();
      return true;
    }
  }
  false
}

fn find_node_by_id(node: &Node, id: NodeId) -> Option<&Node> {
  if node.node_id() == id {
    return Some(node);
  }

  for child in node.children() {
    if let Some(found) = find_node_by_id(child, id) {
      return Some(found);
    }
  }

  None
}

/// The element refs of the node at `path` and of every node it is in.
fn element_refs_along_path(root: &Node, path: &[usize]) -> Vec<OwnedElementRef> {
  let mut current = root;
  let mut refs: Vec<OwnedElementRef> = current.element_ref.iter().cloned().collect();
  for &index in path {
    let Some(child) = current.children().get(index) else {
      break;
    };
    current = child;
    refs.extend(current.element_ref.iter().cloned());
  }
  refs
}

/// The element of `reference` in the tree under `root` as the focus takes it: the first node in it, or itself, that
/// takes the focus, and the element whose handlers hear of it.
fn focus_target_of_ref(root: &Node, reference: &OwnedElementRef) -> Option<FocusTarget> {
  if root
    .element_ref
    .as_ref()
    .is_some_and(|current| current.same_handle(reference))
  {
    fn control(node: &Node) -> Option<NodeId> {
      if node.is_focusable() {
        Some(node.node_id())
      } else {
        node.children().iter().find_map(control)
      }
    }
    return control(root).map(|input_id| FocusTarget {
      input_id,
      event_id: root.node_id(),
    });
  }
  root
    .children()
    .iter()
    .find_map(|child| focus_target_of_ref(child, reference))
}

fn find_node_by_path<'a>(node: &'a Node, path: &[usize]) -> Option<&'a Node> {
  let mut current = node;
  for &index in path {
    current = current.children().get(index)?;
  }
  Some(current)
}

#[cfg(feature = "screenshot")]
impl Tree {
  fn take_pending_frame_capture(&mut self) -> Option<RenderFrameCapture> {
    let capture = self.take_pending_screenshot();
    #[cfg(feature = "devtools")]
    {
      capture.or_else(|| self.take_pending_devtools_frame_capture())
    }
    #[cfg(not(feature = "devtools"))]
    {
      capture
    }
  }

  fn take_pending_screenshot(&mut self) -> Option<RenderFrameCapture> {
    let PendingScreenshot {
      target,
      region,
      redact_sensitive,
    } = self.pending_screenshot.take()?;
    let Some(region) = region else {
      return Some(RenderFrameCapture {
        x: 0,
        y: 0,
        width: self.viewport_physical.width.round().max(1.0) as u32,
        height: self.viewport_physical.height.round().max(1.0) as u32,
        target: self.system_drawn_over(self.inspection_target(target, redact_sensitive, (0, 0)), (0, 0)),
        window_clip: self.screenshot_window_clip(),
      });
    };
    let Some((x, y, width, height)) = crate::app::frame_capture::physical_capture_region(
      region,
      self.scale_factor(),
      self.viewport_physical.width,
      self.viewport_physical.height,
    ) else {
      target.fail(format!(
        "screenshot region {region:?} has no visible area in the viewport"
      ));
      return None;
    };
    // A region crop never touches the window corners, so no corner clip.
    Some(RenderFrameCapture {
      x,
      y,
      width,
      height,
      target: self.system_drawn_over(self.inspection_target(target, redact_sensitive, (x, y)), (x, y)),
      window_clip: None,
    })
  }

  /// Has the system's parts of the window be drawn as a screenshot of it is taken: see
  /// [`app::capture_overlay`](crate::app::capture_overlay).
  #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
  pub(crate) fn set_system_pictures(&mut self, pictures: crate::app::capture_overlay::SystemPictures) {
    self.system_pictures = Some(pictures);
  }

  /// `target`, with the parts of the window the system draws laid over what the renderer drew. `origin` is the
  /// capture's top-left window pixel.
  fn system_drawn_over(
    &self,
    target: crate::app::render_engine::RenderCaptureTarget,
    origin: (u32, u32),
  ) -> crate::app::render_engine::RenderCaptureTarget {
    match &self.system_pictures {
      Some(pictures) => crate::app::capture_overlay::laying_over(target, origin, pictures()),
      None => target,
    }
  }

  /// `target`, painting over the last render list's sensitive text when the
  /// capture is made for inspection. `origin` is the capture's top-left
  /// window pixel.
  fn inspection_target(
    &self,
    target: crate::app::render_engine::RenderCaptureTarget,
    redact_sensitive: bool,
    origin: (u32, u32),
  ) -> crate::app::render_engine::RenderCaptureTarget {
    if !redact_sensitive {
      return target;
    }
    crate::app::capture_redaction::redacting_target(target, origin, self.capture_redactions.clone())
  }

  /// The whole frame, for a recording due a screenshot of it, its sensitive
  /// text painted over as in an inspector's capture; None when none is due
  /// or the engine cannot read frames back.
  #[cfg(feature = "perf_profile")]
  fn profiler_frame_capture(&mut self) -> Option<RenderFrameCapture> {
    if !self
      .render_engine
      .as_ref()
      .is_some_and(|render_engine| render_engine.supports_frame_capture())
    {
      return None;
    }
    let target = self.profiling.screenshot_target()?;
    Some(RenderFrameCapture {
      x: 0,
      y: 0,
      width: self.viewport_physical.width.round().max(1.0) as u32,
      height: self.viewport_physical.height.round().max(1.0) as u32,
      target: self.inspection_target(target, true, (0, 0)),
      window_clip: self.screenshot_window_clip(),
    })
  }

  fn drop_unsupported_screenshot(&mut self) {
    if let Some(pending) = self.pending_screenshot.take() {
      pending.target.fail("render engine does not support frame capture");
    }
  }

  fn screenshot_window_clip(&self) -> Option<RenderFrameCaptureWindowClip> {
    let info = self.window.info();
    if info.is_decorated || info.is_maximized || info.is_full_screen {
      return None;
    }

    use crate::app::WindowCornerRadius;
    let logical_radius = match self.window.corner_radius() {
      WindowCornerRadius::Rounded => 10.0,
      WindowCornerRadius::RoundedSmall => 4.0,
      WindowCornerRadius::Default | WindowCornerRadius::None => return None,
    };
    let radius = logical_radius * self.scale_factor();
    (radius > 0.0).then_some(RenderFrameCaptureWindowClip {
      width: self.viewport_physical.width,
      height: self.viewport_physical.height,
      radii: [radius; 4],
    })
  }
}

#[cfg(feature = "devtools")]
#[derive(Clone, Copy)]
struct DevtoolsOverlayRect {
  x: f32,
  y: f32,
  width: f32,
  height: f32,
}

#[cfg(feature = "devtools")]
#[derive(Clone, Copy)]
struct DevtoolsOverlayTarget {
  outer: DevtoolsOverlayRect,
  inner: Option<DevtoolsOverlayRect>,
}

#[cfg(feature = "devtools")]
impl Tree {
  fn devtools_overlay_target(&self, root: &Node, layout: &LayoutResult) -> Option<DevtoolsOverlayTarget> {
    let path = self.debug_overlay_node_path.as_deref()?;
    devtools_overlay_target_at_path(root, layout, path, 0.0, 0.0)
  }

  fn take_pending_devtools_frame_capture(&mut self) -> Option<RenderFrameCapture> {
    let mut request = self.devtools_state.screenshot_request.lock().unwrap().take()?;

    let Some(bounds) = self.devtools_screenshot_bounds(&request.node_path) else {
      if request.attempts < 2 {
        request.attempts += 1;
        *self.devtools_state.screenshot_request.lock().unwrap() = Some(request);
        self.needs_redraw = true;
      } else {
        tracing::warn!(
          "could not resolve selected devtools node path for screenshot to {}",
          request.output_path.display()
        );
      }
      return None;
    };

    Some(RenderFrameCapture {
      x: bounds.x,
      y: bounds.y,
      width: bounds.width,
      height: bounds.height,
      target: self.inspection_target(
        crate::app::render_engine::RenderCaptureTarget::Path(request.output_path),
        true,
        (bounds.x, bounds.y),
      ),
      window_clip: bounds.window_clip.map(|clip| RenderFrameCaptureWindowClip {
        width: clip.width,
        height: clip.height,
        radii: clip.radii,
      }),
    })
  }

  #[cfg(feature = "raster")]
  fn save_pending_devtools_screenshot(
    &mut self,
    clear_color: Color,
    rects: &[RectCmd],
    glyphs: &[GlyphCmd],
    images: &[crate::images::ImageCmd],
    layers: &[crate::layout::opacity_layer::LayerCmd],
    backdrops: &[crate::layout::backdrop::BackdropCmd],
    atlas: &crate::layout::render_list::GlyphAtlas,
  ) {
    let Some(mut request) = self.devtools_state.screenshot_request.lock().unwrap().take() else {
      return;
    };

    let Some(bounds) = self.devtools_screenshot_bounds(&request.node_path) else {
      if request.attempts < 2 {
        request.attempts += 1;
        *self.devtools_state.screenshot_request.lock().unwrap() = Some(request);
        self.needs_redraw = true;
      } else {
        tracing::warn!(
          "could not resolve selected devtools node path for screenshot to {}",
          request.output_path.display()
        );
      }
      return;
    };

    let output_path = request.output_path;
    let rects = rects.to_vec();
    let glyphs = glyphs.to_vec();
    let images = images.to_vec();
    let layers = layers.to_vec();
    let backdrops = backdrops.to_vec();
    let atlas = atlas.clone();
    let redactions = self.capture_redactions.clone();
    std::thread::spawn(move || {
      if let Err(error) = save_devtools_screenshot(
        &output_path,
        bounds,
        clear_color,
        &rects,
        &glyphs,
        &images,
        &layers,
        &backdrops,
        &atlas,
        &redactions,
      ) {
        tracing::warn!(
          "failed to save devtools node screenshot to {}: {error}",
          output_path.display()
        );
      } else {
        tracing::info!("Saved screenshot here: {}", output_path.display());
      }
    });
  }

  #[cfg(not(feature = "raster"))]
  fn save_pending_devtools_screenshot(
    &mut self,
    clear_color: Color,
    rects: &[RectCmd],
    glyphs: &[GlyphCmd],
    layers: &[crate::layout::opacity_layer::LayerCmd],
    backdrops: &[crate::layout::backdrop::BackdropCmd],
    atlas: &crate::layout::render_list::GlyphAtlas,
  ) {
    let Some(mut request) = self.devtools_state.screenshot_request.lock().unwrap().take() else {
      return;
    };

    let Some(bounds) = self.devtools_screenshot_bounds(&request.node_path) else {
      if request.attempts < 2 {
        request.attempts += 1;
        *self.devtools_state.screenshot_request.lock().unwrap() = Some(request);
        self.needs_redraw = true;
      } else {
        tracing::warn!(
          "could not resolve selected devtools node path for screenshot to {}",
          request.output_path.display()
        );
      }
      return;
    };

    let output_path = request.output_path;
    let rects = rects.to_vec();
    let glyphs = glyphs.to_vec();
    let layers = layers.to_vec();
    let backdrops = backdrops.to_vec();
    let atlas = atlas.clone();
    let redactions = self.capture_redactions.clone();
    std::thread::spawn(move || {
      if let Err(error) = save_devtools_screenshot(
        &output_path,
        bounds,
        clear_color,
        &rects,
        &glyphs,
        &layers,
        &backdrops,
        &atlas,
        &redactions,
      ) {
        tracing::warn!(
          "failed to save devtools node screenshot to {}: {error}",
          output_path.display()
        );
      } else {
        tracing::info!("Saved screenshot here: {}", output_path.display());
      }
    });
  }

  fn devtools_screenshot_bounds(&self, path: &[usize]) -> Option<DevtoolsScreenshotBounds> {
    let root = self.root.as_ref()?;
    let layout = self.last_layout.as_ref()?;
    let target = devtools_overlay_target_at_path(root, layout, path, 0.0, 0.0)?.outer;
    let scale = self.scale_factor();
    let left = (target.x * scale).floor().max(0.0);
    let top = (target.y * scale).floor().max(0.0);
    let right = ((target.x + target.width) * scale)
      .ceil()
      .min(self.viewport_physical.width.max(0.0));
    let bottom = ((target.y + target.height) * scale)
      .ceil()
      .min(self.viewport_physical.height.max(0.0));
    if right <= left || bottom <= top {
      return None;
    }

    Some(DevtoolsScreenshotBounds {
      x: left as u32,
      y: top as u32,
      width: (right - left).max(1.0) as u32,
      height: (bottom - top).max(1.0) as u32,
      window_clip: self.devtools_screenshot_window_clip(),
    })
  }

  fn devtools_screenshot_window_clip(&self) -> Option<DevtoolsWindowClip> {
    self.screenshot_window_clip().map(|clip| DevtoolsWindowClip {
      width: clip.width,
      height: clip.height,
      radii: clip.radii,
    })
  }
}

#[cfg(feature = "devtools")]
fn devtools_overlay_target_at_path(
  node: &Node,
  layout: &LayoutResult,
  path: &[usize],
  abs_x: f32,
  abs_y: f32,
) -> Option<DevtoolsOverlayTarget> {
  if let Some((&index, rest)) = path.split_first() {
    let child_layout = layout.children.get(index)?;
    let child_node = node.children().get(index)?;
    return devtools_overlay_target_at_path(
      child_node,
      &child_layout.result,
      rest,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
    );
  }

  let outer = DevtoolsOverlayRect {
    x: abs_x,
    y: abs_y,
    width: layout.size.width,
    height: layout.size.height,
  };
  let inner = if node.padding != crate::node::padding::Padding::default() {
    layout.children.first().map(|child| DevtoolsOverlayRect {
      x: abs_x + child.offset.x,
      y: abs_y + child.offset.y,
      width: child.result.size.width,
      height: child.result.size.height,
    })
  } else {
    None
  };

  Some(DevtoolsOverlayTarget { outer, inner })
}

#[cfg(feature = "devtools")]
#[derive(Clone, Copy)]
struct DevtoolsScreenshotBounds {
  x: u32,
  y: u32,
  width: u32,
  height: u32,
  window_clip: Option<DevtoolsWindowClip>,
}

#[cfg(feature = "devtools")]
#[derive(Clone, Copy)]
struct DevtoolsWindowClip {
  width: f32,
  height: f32,
  radii: [f32; 4],
}

#[cfg(feature = "devtools")]
enum DevtoolsScreenshotDraw {
  Rect(usize),
  Glyph(usize),
  #[cfg(feature = "raster")]
  Image(usize),
}

#[cfg(feature = "devtools")]
fn save_devtools_screenshot(
  output_path: &std::path::Path,
  bounds: DevtoolsScreenshotBounds,
  clear_color: Color,
  rects: &[RectCmd],
  glyphs: &[GlyphCmd],
  #[cfg(feature = "raster")] images: &[crate::images::ImageCmd],
  layers: &[crate::layout::opacity_layer::LayerCmd],
  backdrops: &[crate::layout::backdrop::BackdropCmd],
  atlas: &crate::layout::render_list::GlyphAtlas,
  redactions: &[crate::app::capture_redaction::RedactedArea],
) -> Result<(), image::ImageError> {
  if let Some(parent) = output_path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
    std::fs::create_dir_all(parent).map_err(image::ImageError::IoError)?;
  }

  let mut pixels = vec![0_u8; bounds.width as usize * bounds.height as usize * 4];
  for y in 0..bounds.height {
    for x in 0..bounds.width {
      let index = (y * bounds.width + x) as usize * 4;
      let world_x = bounds.x as f32 + x as f32 + 0.5;
      let world_y = bounds.y as f32 + y as f32 + 0.5;
      if screenshot_window_clip_contains(bounds, world_x, world_y) {
        pixels[index] = clear_color.r();
        pixels[index + 1] = clear_color.g();
        pixels[index + 2] = clear_color.b();
        pixels[index + 3] = clear_color.a();
      }
    }
  }

  let draw_capacity = rects.len() + glyphs.len() + {
    #[cfg(feature = "raster")]
    {
      images.len()
    }
    #[cfg(not(feature = "raster"))]
    {
      0
    }
  };
  let mut draws = Vec::with_capacity(draw_capacity);
  draws.extend(
    rects
      .iter()
      .enumerate()
      .map(|(index, rect)| (rect.order, DevtoolsScreenshotDraw::Rect(index))),
  );
  draws.extend(
    glyphs
      .iter()
      .enumerate()
      .map(|(index, glyph)| (glyph.order, DevtoolsScreenshotDraw::Glyph(index))),
  );
  #[cfg(feature = "raster")]
  draws.extend(
    images
      .iter()
      .enumerate()
      .map(|(index, image)| (image.order, DevtoolsScreenshotDraw::Image(index))),
  );
  draws.sort_by_key(|(order, _)| *order);

  // Faded subtrees paint into transparent layers of the capture's size,
  // composited once at their opacity (see `layout::opacity_layer`).
  let mut plan = crate::layout::opacity_layer::LayerPlan::default();
  plan.build(draws.len(), |index| draws[index].0, layers, backdrops);
  let mut finished: Vec<Option<Vec<u8>>> = vec![None; plan.targets().len()];
  for (target_index, target) in plan.targets().iter().enumerate() {
    let mut target_pixels = match target.layer {
      Some(_) => vec![0_u8; pixels.len()],
      None => std::mem::take(&mut pixels),
    };
    for step in plan.steps(target) {
      match step {
        crate::layout::opacity_layer::LayerStep::Draws(range) => {
          for (_, draw) in &draws[range.clone()] {
            match *draw {
              DevtoolsScreenshotDraw::Rect(index) => draw_screenshot_rect(&mut target_pixels, bounds, &rects[index]),
              DevtoolsScreenshotDraw::Glyph(index) => {
                draw_screenshot_glyph(&mut target_pixels, bounds, &glyphs[index], atlas)
              }
              #[cfg(feature = "raster")]
              DevtoolsScreenshotDraw::Image(index) => draw_screenshot_image(&mut target_pixels, bounds, &images[index]),
            }
          }
        }
        crate::layout::opacity_layer::LayerStep::Backdrop(index) => {
          blur_screenshot_backdrop(&mut target_pixels, bounds, &backdrops[*index]);
        }
        crate::layout::opacity_layer::LayerStep::Composite(child) => {
          let child_target = &plan.targets()[*child];
          let (Some(layer), Some(mut layer_pixels)) = (child_target.layer, finished[*child].take()) else {
            continue;
          };
          if let Some(blur) = layers[layer].blur {
            blur_screenshot_layer(&mut layer_pixels, bounds.width, blur.sigma);
            for clip in blur.clips.iter().flatten() {
              clip_screenshot_layer(&mut layer_pixels, bounds, clip);
            }
          }
          composite_screenshot_layer(&mut target_pixels, &layer_pixels, bounds.width, layers[layer].opacity);
        }
      }
    }
    if target.layer.is_some() {
      finished[target_index] = Some(target_pixels);
    } else {
      pixels = target_pixels;
    }
  }
  // Inspection captures paint over sensitive text (`app::capture_redaction`).
  crate::app::capture_redaction::redact_pixels(
    &mut pixels,
    bounds.width,
    bounds.height,
    (bounds.x, bounds.y),
    redactions,
  );

  image::save_buffer_with_format(
    output_path,
    &pixels,
    bounds.width,
    bounds.height,
    image::ColorType::Rgba8,
    image::ImageFormat::Png,
  )
}

#[cfg(feature = "devtools")]
fn draw_screenshot_rect(pixels: &mut [u8], bounds: DevtoolsScreenshotBounds, rect: &RectCmd) {
  if let Some(shadow) = &rect.shadow {
    draw_screenshot_box_shadow(pixels, bounds, rect, shadow);
    return;
  }
  let Some(draw) = screenshot_draw_rect(bounds, rect.x, rect.y, rect.width, rect.height, rect.clip) else {
    return;
  };
  let radii = screenshot_effective_rect_radii(bounds, rect);
  let solid_fill = [rect.color.r(), rect.color.g(), rect.color.b(), rect.color.a()];
  if rect.gradient.is_some() || solid_fill[3] > 0 {
    for py in draw.y0..draw.y1 {
      for px in draw.x0..draw.x1 {
        let coverage = screenshot_sample_coverage(bounds, px, py, |world_x, world_y| {
          screenshot_window_clip_contains(bounds, world_x, world_y)
            && screenshot_rounded_rect_contains(world_x, world_y, rect.x, rect.y, rect.width, rect.height, radii)
            && screenshot_clip_contains(rect.clip, world_x, world_y)
        });
        if coverage > 0.0 {
          let world_x = bounds.x as f32 + px as f32 + 0.5;
          let world_y = bounds.y as f32 + py as f32 + 0.5;
          let fill = screenshot_rect_fill_color(rect, solid_fill, world_x, world_y);
          blend_screenshot_pixel(
            pixels,
            bounds.width,
            px,
            py,
            screenshot_color_with_coverage(fill, coverage),
          );
        }
      }
    }
  }

  let stroke = [
    rect.stroke_color.r(),
    rect.stroke_color.g(),
    rect.stroke_color.b(),
    rect.stroke_color.a(),
  ];
  let visible = match rect.stroke_style.side_colors {
    Some(colors) => colors.iter().any(|color| color.a() > 0),
    None => stroke[3] > 0,
  };
  if rect.stroke.iter().any(|width| *width > 0.0) && visible {
    draw_screenshot_stroke(pixels, bounds, rect, stroke);
  }
}

#[cfg(feature = "devtools")]
fn draw_screenshot_box_shadow(
  pixels: &mut [u8],
  bounds: DevtoolsScreenshotBounds,
  rect: &RectCmd,
  shadow: &crate::layout::render_list::RectShadow,
) {
  let outset = shadow.outset();
  let Some(draw) = screenshot_draw_rect(
    bounds,
    rect.x - outset,
    rect.y - outset,
    rect.width + 2.0 * outset,
    rect.height + 2.0 * outset,
    rect.clip,
  ) else {
    return;
  };
  let color = [rect.color.r(), rect.color.g(), rect.color.b(), rect.color.a()];
  for py in draw.y0..draw.y1 {
    for px in draw.x0..draw.x1 {
      let world_x = bounds.x as f32 + px as f32 + 0.5;
      let world_y = bounds.y as f32 + py as f32 + 0.5;
      if !screenshot_window_clip_contains(bounds, world_x, world_y)
        || !screenshot_clip_contains(rect.clip, world_x, world_y)
      {
        continue;
      }
      let coverage = crate::layout::box_shadow::rect_shadow_coverage(rect, shadow, world_x, world_y);
      if coverage > 0.0 {
        blend_screenshot_pixel(
          pixels,
          bounds.width,
          px,
          py,
          screenshot_color_with_coverage(color, coverage),
        );
      }
    }
  }
}

#[cfg(feature = "devtools")]
fn draw_screenshot_glyph(
  pixels: &mut [u8],
  bounds: DevtoolsScreenshotBounds,
  glyph: &GlyphCmd,
  atlas: &crate::layout::render_list::GlyphAtlas,
) {
  if atlas.width == 0 || atlas.height == 0 {
    return;
  }
  let Some(draw) = screenshot_draw_rect(bounds, glyph.x, glyph.y, glyph.width, glyph.height, glyph.clip) else {
    return;
  };

  let atlas_x0 = glyph.atlas_min[0].round() as i32;
  let atlas_y0 = glyph.atlas_min[1].round() as i32;
  let atlas_x1 = glyph.atlas_max[0].round() as i32;
  let atlas_y1 = glyph.atlas_max[1].round() as i32;
  let atlas_w = (atlas_x1 - atlas_x0).max(1);
  let atlas_h = (atlas_y1 - atlas_y0).max(1);
  // Glyph colors arrive in linear space (see glyph_engine's to_linear_f32_array);
  // the PNG stores sRGB, so encode like the sRGB surface does on write.
  let color = [
    screenshot_linear_to_srgb_u8(glyph.color[0]),
    screenshot_linear_to_srgb_u8(glyph.color[1]),
    screenshot_linear_to_srgb_u8(glyph.color[2]),
    (glyph.color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
  ];

  for py in draw.y0..draw.y1 {
    for px in draw.x0..draw.x1 {
      let world_x = bounds.x as f32 + px as f32 + 0.5;
      let world_y = bounds.y as f32 + py as f32 + 0.5;
      if !screenshot_window_clip_contains(bounds, world_x, world_y)
        || !screenshot_clip_contains(glyph.clip, world_x, world_y)
      {
        continue;
      }
      let u = ((world_x - glyph.x) / glyph.width.max(1.0)).clamp(0.0, 1.0);
      let v = ((world_y - glyph.y) / glyph.height.max(1.0)).clamp(0.0, 1.0);
      let sx = (atlas_x0 + (u * atlas_w as f32).floor() as i32).clamp(0, atlas.width as i32 - 1);
      let sy = (atlas_y0 + (v * atlas_h as f32).floor() as i32).clamp(0, atlas.height as i32 - 1);
      let source_index = (sy as u32 * atlas.width + sx as u32) as usize * 4;
      if source_index + 3 >= atlas.data.len() {
        continue;
      }
      let source = &atlas.data[source_index..source_index + 4];
      let rgba = if glyph.color_glyph {
        [
          source[0],
          source[1],
          source[2],
          ((source[3] as u16 * color[3] as u16) / 255) as u8,
        ]
      } else {
        [
          color[0],
          color[1],
          color[2],
          ((source[3] as u16 * color[3] as u16) / 255) as u8,
        ]
      };
      blend_screenshot_pixel(pixels, bounds.width, px, py, rgba);
    }
  }
}

#[cfg(all(feature = "devtools", feature = "raster"))]
fn draw_screenshot_image(pixels: &mut [u8], bounds: DevtoolsScreenshotBounds, image: &crate::images::ImageCmd) {
  if image.image_format != crate::images::ImagePixelFormat::Rgba8 || image.image_width == 0 || image.image_height == 0 {
    return;
  }
  let Some(draw) = screenshot_draw_rect(bounds, image.x, image.y, image.width, image.height, image.clip) else {
    return;
  };

  for py in draw.y0..draw.y1 {
    for px in draw.x0..draw.x1 {
      let world_x = bounds.x as f32 + px as f32 + 0.5;
      let world_y = bounds.y as f32 + py as f32 + 0.5;
      if !screenshot_window_clip_contains(bounds, world_x, world_y)
        || !screenshot_clip_contains(image.clip, world_x, world_y)
        || !screenshot_rounded_rect_contains(
          world_x,
          world_y,
          image.x,
          image.y,
          image.width,
          image.height,
          image.radii,
        )
      {
        continue;
      }
      let local_u = ((world_x - image.x) / image.width.max(1.0)).clamp(0.0, 1.0);
      let local_v = ((world_y - image.y) / image.height.max(1.0)).clamp(0.0, 1.0);
      let u = image.uv_min[0] + (image.uv_max[0] - image.uv_min[0]) * local_u;
      let v = image.uv_min[1] + (image.uv_max[1] - image.uv_min[1]) * local_v;
      let sx = (u * image.image_width as f32)
        .floor()
        .clamp(0.0, image.image_width.saturating_sub(1) as f32) as u32;
      let sy = (v * image.image_height as f32)
        .floor()
        .clamp(0.0, image.image_height.saturating_sub(1) as f32) as u32;
      let source_index = (sy * image.image_width + sx) as usize * 4;
      if source_index + 3 >= image.data.len() {
        continue;
      }
      blend_screenshot_pixel(
        pixels,
        bounds.width,
        px,
        py,
        [
          image.data[source_index],
          image.data[source_index + 1],
          image.data[source_index + 2],
          image.data[source_index + 3],
        ],
      );
    }
  }
}

#[cfg(feature = "devtools")]
#[derive(Clone, Copy)]
struct ScreenshotDrawRect {
  x0: u32,
  y0: u32,
  x1: u32,
  y1: u32,
}

#[cfg(feature = "devtools")]
fn screenshot_draw_rect(
  bounds: DevtoolsScreenshotBounds,
  x: f32,
  y: f32,
  width: f32,
  height: f32,
  clip: ClipRect,
) -> Option<ScreenshotDrawRect> {
  let mut left = x.floor().max(bounds.x as f32);
  let mut top = y.floor().max(bounds.y as f32);
  let mut right = (x + width).ceil().min((bounds.x + bounds.width) as f32);
  let mut bottom = (y + height).ceil().min((bounds.y + bounds.height) as f32);
  if clip.active {
    left = left.max(clip.x);
    top = top.max(clip.y);
    right = right.min(clip.x + clip.width);
    bottom = bottom.min(clip.y + clip.height);
  }
  if right <= left || bottom <= top {
    return None;
  }
  Some(ScreenshotDrawRect {
    x0: (left as u32).saturating_sub(bounds.x),
    y0: (top as u32).saturating_sub(bounds.y),
    x1: (right as u32).saturating_sub(bounds.x).min(bounds.width),
    y1: (bottom as u32).saturating_sub(bounds.y).min(bounds.height),
  })
}

#[cfg(feature = "devtools")]
fn draw_screenshot_stroke(pixels: &mut [u8], bounds: DevtoolsScreenshotBounds, rect: &RectCmd, color: [u8; 4]) {
  // Round a corner where it ends, a stroke outside the box or centred on its edge reaches past its rect.
  let reach = rect.stroke_style.outset(rect.stroke);
  let Some(draw) = screenshot_draw_rect(
    bounds,
    rect.x - reach,
    rect.y - reach,
    rect.width + 2.0 * reach,
    rect.height + 2.0 * reach,
    rect.clip,
  ) else {
    return;
  };
  // The ring, its fade, its dashes and its colors are the ones the quad shaders paint.
  let shape = crate::layout::stroke::StrokeShape {
    half: [rect.width * 0.5, rect.height * 0.5],
    radii: screenshot_effective_rect_radii(bounds, rect),
    stroke: rect.stroke,
    style: rect.stroke_style,
  };
  let centre = (rect.x + shape.half[0], rect.y + shape.half[1]);
  let side_colors = rect
    .stroke_style
    .side_colors
    .map(|colors| colors.map(|color| color.to_linear_f32_array()));

  for py in draw.y0..draw.y1 {
    for px in draw.x0..draw.x1 {
      let clipped = screenshot_sample_coverage(bounds, px, py, |world_x, world_y| {
        screenshot_window_clip_contains(bounds, world_x, world_y)
          && screenshot_clip_contains(rect.clip, world_x, world_y)
      });
      if clipped <= 0.0 {
        continue;
      }
      let (x, y) = (
        bounds.x as f32 + px as f32 + 0.5 - centre.0,
        bounds.y as f32 + py as f32 + 0.5 - centre.1,
      );
      let coverage = clipped * crate::layout::stroke::stroke_coverage(x, y, &shape);
      if coverage > 0.0 {
        let color = match side_colors {
          Some(colors) => {
            screenshot_mixed_stroke_color(colors, crate::layout::stroke::side_color_weights(x, y, &shape))
          }
          None => color,
        };
        blend_screenshot_pixel(
          pixels,
          bounds.width,
          px,
          py,
          screenshot_color_with_coverage(color, coverage),
        );
      }
    }
  }
}

/// The colors of a stroke's sides (linear) mixed by `weights`, in linear light as the quad shaders mix them,
/// and encoded back to sRGB.
#[cfg(feature = "devtools")]
fn screenshot_mixed_stroke_color(colors: [[f32; 4]; 4], weights: [f32; 4]) -> [u8; 4] {
  let mut mixed = [0.0_f32; 4];
  for (color, weight) in colors.iter().zip(weights) {
    for (channel, value) in mixed.iter_mut().zip(color) {
      *channel += value * weight;
    }
  }
  let encode = |linear: f32| {
    let c = linear.clamp(0.0, 1.0);
    let srgb = if c <= 0.003_130_8 {
      c * 12.92
    } else {
      1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round() as u8
  };
  [
    encode(mixed[0]),
    encode(mixed[1]),
    encode(mixed[2]),
    (mixed[3].clamp(0.0, 1.0) * 255.0).round() as u8,
  ]
}

#[cfg(feature = "devtools")]
const SCREENSHOT_SAMPLE_OFFSETS: [(f32, f32); 4] = [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];

#[cfg(feature = "devtools")]
fn screenshot_sample_coverage(
  bounds: DevtoolsScreenshotBounds,
  px: u32,
  py: u32,
  mut contains: impl FnMut(f32, f32) -> bool,
) -> f32 {
  let mut hits = 0_u32;
  for (dx, dy) in SCREENSHOT_SAMPLE_OFFSETS {
    let world_x = bounds.x as f32 + px as f32 + 0.5 + dx;
    let world_y = bounds.y as f32 + py as f32 + 0.5 + dy;
    if contains(world_x, world_y) {
      hits += 1;
    }
  }
  hits as f32 / SCREENSHOT_SAMPLE_OFFSETS.len() as f32
}

#[cfg(feature = "devtools")]
fn screenshot_color_with_coverage(mut color: [u8; 4], coverage: f32) -> [u8; 4] {
  color[3] = (color[3] as f32 * coverage.clamp(0.0, 1.0)).round() as u8;
  color
}

#[cfg(feature = "devtools")]
fn screenshot_window_clip_contains(bounds: DevtoolsScreenshotBounds, x: f32, y: f32) -> bool {
  let Some(clip) = bounds.window_clip else {
    return true;
  };
  screenshot_rounded_rect_contains(x, y, 0.0, 0.0, clip.width, clip.height, clip.radii)
}

#[cfg(feature = "devtools")]
fn screenshot_effective_rect_radii(bounds: DevtoolsScreenshotBounds, rect: &RectCmd) -> [f32; 4] {
  let mut radii = rect.radii;
  let Some(clip) = bounds.window_clip else {
    return radii;
  };

  const WINDOW_RECT_TOLERANCE_PX: f32 = 1.0;
  let covers_window = rect.x <= WINDOW_RECT_TOLERANCE_PX
    && rect.y <= WINDOW_RECT_TOLERANCE_PX
    && rect.x + rect.width >= clip.width - WINDOW_RECT_TOLERANCE_PX
    && rect.y + rect.height >= clip.height - WINDOW_RECT_TOLERANCE_PX;
  if covers_window {
    for (radius, window_radius) in radii.iter_mut().zip(clip.radii) {
      *radius = radius.max(window_radius);
    }
  }
  radii
}

#[cfg(feature = "devtools")]
fn screenshot_rect_fill_color(rect: &RectCmd, fallback: [u8; 4], world_x: f32, world_y: f32) -> [u8; 4] {
  let Some(gradient) = &rect.gradient else {
    return fallback;
  };
  if gradient.stops.is_empty() {
    return fallback;
  }

  let local = [
    world_x - rect.x - rect.width * 0.5,
    world_y - rect.y - rect.height * 0.5,
  ];
  let half = [rect.width * 0.5, rect.height * 0.5];
  screenshot_sample_gradient(gradient, local, half)
}

#[cfg(feature = "devtools")]
fn screenshot_sample_gradient(gradient: &RenderGradient, local: [f32; 2], half: [f32; 2]) -> [u8; 4] {
  if gradient.kind == 3 && gradient.stops.len() == 4 {
    // The four corners mixed across and then down, in sRGB-encoded values.
    let u = ((local[0] + half[0]) / (2.0 * half[0]).max(1e-5)).clamp(0.0, 1.0);
    let v = ((local[1] + half[1]) / (2.0 * half[1]).max(1e-5)).clamp(0.0, 1.0);
    let encoded = |stop: usize, channel: usize| {
      let value = gradient.stops[stop].color[channel];
      if channel == 3 {
        value
      } else {
        f32::from(screenshot_linear_to_srgb_u8(value)) / 255.0
      }
    };
    let mut out = [0_u8; 4];
    for (channel, slot) in out.iter_mut().enumerate() {
      let top = encoded(0, channel) + (encoded(1, channel) - encoded(0, channel)) * u;
      let bottom = encoded(3, channel) + (encoded(2, channel) - encoded(3, channel)) * u;
      *slot = ((top + (bottom - top) * v).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    return out;
  }
  let mut t = match gradient.kind {
    0 => {
      let dir = gradient.dir;
      let hl = (half[0] * dir[0]).abs() + (half[1] * dir[1]).abs();
      ((local[0] * dir[0] + local[1] * dir[1]) + hl) / (2.0 * hl.max(1e-5))
    }
    1 => {
      let center_norm = [gradient.center[0] * 2.0 - 1.0, gradient.center[1] * 2.0 - 1.0];
      let center = [center_norm[0] * half[0], center_norm[1] * half[1]];
      if gradient.flags & 1 != 0 {
        let p = [
          (local[0] - center[0]) / half[0].max(1e-3),
          (local[1] - center[1]) / half[1].max(1e-3),
        ];
        let radius = screenshot_max_corner_distance(center_norm, [1.0, 1.0]);
        screenshot_len(p) / radius.max(1e-5)
      } else {
        let radius = screenshot_max_corner_distance(center, half);
        screenshot_len([local[0] - center[0], local[1] - center[1]]) / radius.max(1e-5)
      }
    }
    2 => {
      let center = [
        (gradient.center[0] * 2.0 - 1.0) * half[0],
        (gradient.center[1] * 2.0 - 1.0) * half[1],
      ];
      let d = [local[0] - center[0], local[1] - center[1]];
      let angle = (d[0].atan2(-d[1]) - gradient.from_angle) / (2.0 * std::f32::consts::PI);
      angle - angle.floor()
    }
    _ => 0.0,
  };

  if gradient.kind != 2 {
    t = t.clamp(0.0, 1.0);
  }

  let mut color = gradient.stops.last().map(|stop| stop.color).unwrap_or([0.0; 4]);
  for stops in gradient.stops.windows(2) {
    let [a, b] = stops else {
      continue;
    };
    if t <= b.position {
      let span = (b.position - a.position).max(1e-5);
      let mix = ((t - a.position) / span).clamp(0.0, 1.0);
      color = [
        a.color[0] + (b.color[0] - a.color[0]) * mix,
        a.color[1] + (b.color[1] - a.color[1]) * mix,
        a.color[2] + (b.color[2] - a.color[2]) * mix,
        a.color[3] + (b.color[3] - a.color[3]) * mix,
      ];
      break;
    }
  }

  [
    screenshot_linear_to_srgb_u8(color[0]),
    screenshot_linear_to_srgb_u8(color[1]),
    screenshot_linear_to_srgb_u8(color[2]),
    (color[3].clamp(0.0, 1.0) * 255.0).round() as u8,
  ]
}

#[cfg(feature = "devtools")]
fn screenshot_max_corner_distance(center: [f32; 2], half: [f32; 2]) -> f32 {
  [
    [-half[0], -half[1]],
    [half[0], -half[1]],
    [-half[0], half[1]],
    [half[0], half[1]],
  ]
  .into_iter()
  .map(|corner| screenshot_len([corner[0] - center[0], corner[1] - center[1]]))
  .fold(0.0, f32::max)
}

#[cfg(feature = "devtools")]
fn screenshot_len(v: [f32; 2]) -> f32 {
  (v[0] * v[0] + v[1] * v[1]).sqrt()
}

#[cfg(feature = "devtools")]
fn screenshot_linear_to_srgb_u8(channel: f32) -> u8 {
  let channel = channel.clamp(0.0, 1.0);
  let srgb = if channel <= 0.003_130_8 {
    channel * 12.92
  } else {
    1.055 * channel.powf(1.0 / 2.4) - 0.055
  };
  (srgb.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(feature = "devtools")]
fn screenshot_clip_contains(clip: ClipRect, x: f32, y: f32) -> bool {
  if !clip.active {
    return true;
  }
  if x < clip.x || y < clip.y || x >= clip.x + clip.width || y >= clip.y + clip.height {
    return false;
  }
  clip.rounded_clips().all(|rounded| {
    screenshot_rounded_rect_contains(
      x,
      y,
      rounded.x,
      rounded.y,
      rounded.width,
      rounded.height,
      rounded.radius.to_array(),
    )
  })
}

#[cfg(feature = "devtools")]
fn screenshot_rounded_rect_contains(
  x: f32,
  y: f32,
  rect_x: f32,
  rect_y: f32,
  width: f32,
  height: f32,
  radii: [f32; 4],
) -> bool {
  if x < rect_x || y < rect_y || x >= rect_x + width || y >= rect_y + height {
    return false;
  }
  let radii = screenshot_normalized_radii(radii, width, height);
  if radii.iter().all(|radius| *radius <= 0.0) {
    return true;
  }

  let right = rect_x + width;
  let bottom = rect_y + height;
  if radii[0] > 0.0 && x < rect_x + radii[0] && y < rect_y + radii[0] {
    return screenshot_point_in_corner(x, y, rect_x + radii[0], rect_y + radii[0], radii[0]);
  }
  if radii[1] > 0.0 && x >= right - radii[1] && y < rect_y + radii[1] {
    return screenshot_point_in_corner(x, y, right - radii[1], rect_y + radii[1], radii[1]);
  }
  if radii[2] > 0.0 && x >= right - radii[2] && y >= bottom - radii[2] {
    return screenshot_point_in_corner(x, y, right - radii[2], bottom - radii[2], radii[2]);
  }
  if radii[3] > 0.0 && x < rect_x + radii[3] && y >= bottom - radii[3] {
    return screenshot_point_in_corner(x, y, rect_x + radii[3], bottom - radii[3], radii[3]);
  }
  true
}

#[cfg(feature = "devtools")]
fn screenshot_normalized_radii(mut radii: [f32; 4], width: f32, height: f32) -> [f32; 4] {
  let max_radius = width.min(height).max(0.0) * 0.5;
  for radius in &mut radii {
    *radius = radius.max(0.0).min(max_radius);
  }
  radii
}

#[cfg(feature = "devtools")]
fn screenshot_point_in_corner(x: f32, y: f32, center_x: f32, center_y: f32, radius: f32) -> bool {
  let dx = x - center_x;
  let dy = y - center_y;
  dx * dx + dy * dy <= radius * radius
}

/// Blurs a capture layer of straight-alpha RGBA rows `width` wide by a
/// Gaussian of `sigma` pixels, as the render engines blur a layer with a
/// [`LayerBlur`](crate::layout::opacity_layer::LayerBlur). Three box passes
/// per axis stand in for the Gaussian. A capture layer is the capture's own
/// size, so what lies outside the capture does not bleed into it.
#[cfg(feature = "devtools")]
fn blur_screenshot_layer(layer: &mut [u8], width: u32, sigma: f32) {
  let width = width as usize;
  if width == 0 || layer.len() < width * 4 {
    return;
  }
  let height = layer.len() / (width * 4);
  // The box whose three passes have the Gaussian's variance.
  let radius = (((1.0 + 4.0 * sigma * sigma).sqrt() - 1.0) * 0.5).round() as usize;
  if radius == 0 {
    return;
  }
  // Colour is averaged premultiplied, or transparent pixels would darken it.
  let mut front: Vec<[f32; 4]> = layer
    .chunks_exact(4)
    .map(|pixel| {
      let alpha = f32::from(pixel[3]) / 255.0;
      [
        f32::from(pixel[0]) * alpha,
        f32::from(pixel[1]) * alpha,
        f32::from(pixel[2]) * alpha,
        f32::from(pixel[3]),
      ]
    })
    .collect();
  let mut back = vec![[0.0_f32; 4]; front.len()];
  let window = (radius * 2 + 1) as f32;
  for _ in 0..3 {
    for (length, lines, step, stride) in [(width, height, 1, width), (height, width, width, 1)] {
      for line in 0..lines {
        let at = |index: usize| line * stride + index * step;
        let mut sum = [0.0_f32; 4];
        for index in 0..=radius.min(length - 1) {
          for channel in 0..4 {
            sum[channel] += front[at(index)][channel];
          }
        }
        for index in 0..length {
          back[at(index)] = sum.map(|value| value / window);
          if index >= radius {
            for channel in 0..4 {
              sum[channel] -= front[at(index - radius)][channel];
            }
          }
          if index + radius + 1 < length {
            for channel in 0..4 {
              sum[channel] += front[at(index + radius + 1)][channel];
            }
          }
        }
      }
      std::mem::swap(&mut front, &mut back);
    }
  }
  for (pixel, blurred) in layer.chunks_exact_mut(4).zip(&front) {
    let alpha = blurred[3].clamp(0.0, 255.0);
    let straight = if alpha > 0.0 { 255.0 / alpha } else { 0.0 };
    for channel in 0..3 {
      pixel[channel] = (blurred[channel] * straight).round().clamp(0.0, 255.0) as u8;
    }
    pixel[3] = alpha.round() as u8;
  }
}

/// Blurs what a capture target holds inside a backdrop blur's box, as the
/// render engines do for a [`BackdropCmd`](crate::layout::backdrop::BackdropCmd):
/// `pixels` (straight alpha, the capture's size) are blurred as a whole, and
/// the result replaces them where the node's rounded box covers them. What
/// lies outside the capture does not bleed in.
#[cfg(feature = "devtools")]
fn blur_screenshot_backdrop(
  pixels: &mut [u8],
  bounds: DevtoolsScreenshotBounds,
  backdrop: &crate::layout::backdrop::BackdropCmd,
) {
  let Some(region) = crate::layout::backdrop::BackdropRegion::new(
    backdrop,
    [bounds.x as i32, bounds.y as i32],
    [bounds.width, bounds.height],
  ) else {
    return;
  };
  let mut blurred = pixels.to_vec();
  blur_screenshot_layer(&mut blurred, bounds.width, backdrop.sigma);
  let shown = region.layer.bounds;
  for world_y in shown.y..shown.y + shown.height {
    for world_x in shown.x..shown.x + shown.width {
      let center = (world_x as f32 + 0.5, world_y as f32 + 0.5);
      let coverage = region.mask.coverage(center.0, center.1)
        * crate::layout::opacity_layer::rounded_clips_coverage(&region.clips, center.0, center.1)
        * region.layer.opacity;
      if coverage <= 0.0 {
        continue;
      }
      let index = ((world_y - bounds.y) * bounds.width + (world_x - bounds.x)) as usize * 4;
      if index + 3 >= pixels.len() {
        continue;
      }
      // Mixed premultiplied, so a transparent side adds no colour.
      let (old_alpha, new_alpha) = (f32::from(pixels[index + 3]), f32::from(blurred[index + 3]));
      let alpha = old_alpha + (new_alpha - old_alpha) * coverage;
      for channel in 0..3 {
        let old = f32::from(pixels[index + channel]) * old_alpha;
        let new = f32::from(blurred[index + channel]) * new_alpha;
        let mixed = old + (new - old) * coverage;
        pixels[index + channel] = if alpha > 0.0 {
          (mixed / alpha).round().clamp(0.0, 255.0) as u8
        } else {
          0
        };
      }
      pixels[index + 3] = alpha.round().clamp(0.0, 255.0) as u8;
    }
  }
}

/// Cuts a capture layer (straight alpha, the capture's size) to a rounded
/// clip: the clip a blurred layer's node is under.
#[cfg(feature = "devtools")]
fn clip_screenshot_layer(
  layer: &mut [u8],
  bounds: DevtoolsScreenshotBounds,
  clip: &crate::layout::opacity_layer::RoundedBox,
) {
  for (index, pixel) in layer.chunks_exact_mut(4).enumerate() {
    if pixel[3] == 0 {
      continue;
    }
    let (x, y) = (index as u32 % bounds.width, index as u32 / bounds.width);
    let coverage = clip.coverage((bounds.x + x) as f32 + 0.5, (bounds.y + y) as f32 + 0.5);
    pixel[3] = (f32::from(pixel[3]) * coverage).round() as u8;
  }
}

/// Composites a layer painted like `pixels` (straight alpha, same size) over
/// them at `opacity`.
#[cfg(feature = "devtools")]
fn composite_screenshot_layer(pixels: &mut [u8], layer: &[u8], width: u32, opacity: f32) {
  for (index, source) in layer.chunks_exact(4).enumerate() {
    let alpha = (f32::from(source[3]) * opacity.clamp(0.0, 1.0)).round() as u8;
    if alpha == 0 {
      continue;
    }
    let (x, y) = (index as u32 % width, index as u32 / width);
    blend_screenshot_pixel(pixels, width, x, y, [source[0], source[1], source[2], alpha]);
  }
}

fn blend_screenshot_pixel(pixels: &mut [u8], width: u32, x: u32, y: u32, source: [u8; 4]) {
  let source_alpha = source[3] as f32 / 255.0;
  if source_alpha <= 0.0 {
    return;
  }
  let index = (y * width + x) as usize * 4;
  if index + 3 >= pixels.len() {
    return;
  }
  let dest_alpha = pixels[index + 3] as f32 / 255.0;
  let out_alpha = source_alpha + dest_alpha * (1.0 - source_alpha);
  if out_alpha <= 0.0 {
    pixels[index..index + 4].copy_from_slice(&[0, 0, 0, 0]);
    return;
  }
  for channel in 0..3 {
    let source_channel = source[channel] as f32 / 255.0;
    let dest_channel = pixels[index + channel] as f32 / 255.0;
    let out = (source_channel * source_alpha + dest_channel * dest_alpha * (1.0 - source_alpha)) / out_alpha;
    pixels[index + channel] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
  }
  pixels[index + 3] = (out_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
}

/// The node that is the element the focus was on, where it is no longer found by its id: the one with the ref it had,
/// or the text input that edits the value it edited.
fn refocused(root: &Node, memory: &FocusMemory) -> Option<NodeId> {
  if memory.refs.is_empty() && memory.input.is_none() {
    return None;
  }
  fn visit(node: &Node, memory: &FocusMemory) -> Option<NodeId> {
    let by_ref = node
      .element_ref
      .as_ref()
      .is_some_and(|reference| memory.refs.iter().any(|kept| kept.same_handle(reference)));
    let by_input = match (node.node_kind(), &memory.input) {
      (NodeKind::TextInput { state, .. }, Some(input)) => state.same_value(input),
      _ => false,
    };
    if by_ref || by_input {
      return Some(node.node_id());
    }
    node.children().iter().find_map(|child| visit(child, memory))
  }
  visit(root, memory)
}

fn find_path_by_id(node: &Node, id: NodeId) -> Option<Vec<usize>> {
  fn visit(node: &Node, id: NodeId, path: &mut Vec<usize>) -> bool {
    if node.node_id() == id {
      return true;
    }

    for (index, child) in node.children().iter().enumerate() {
      path.push(index);
      if visit(child, id, path) {
        return true;
      }
      path.pop();
    }

    false
  }

  let mut path = Vec::new();
  visit(node, id, &mut path).then_some(path)
}

#[derive(Clone, Copy)]
struct FocusTarget {
  input_id: NodeId,
  event_id: NodeId,
}

/// Sets `node`'s hover, for its styles, its scrollbar, a slider it holds and what the app reads of it. Returns
/// whether that dirtied its layout: one of its state styles sizes it.
fn set_node_hovered(node: &Node, hovered: bool) -> bool {
  let relaid = node.set_style_hovered(hovered);
  // Mouse dispatch hovers a scrollbar under the pointer; leaving the
  // container (or the window) leaves its scrollbar too.
  if let Some((state, _)) = node.scroll_container() {
    state.set_pointer_over(hovered);
    if !hovered {
      state.set_thumb_hovered(false);
    }
  }
  if let Some(state) = node.slider_state() {
    state.set_hovered(hovered);
  }
  if let Some(ref state) = node.interaction {
    state.set_hovered(hovered);
  }
  if let Some(ref element_ref) = node.element_ref {
    element_ref.set_hovered(hovered);
  }
  relaid
}

/// The cursor of the innermost of the hovered `nodes` that sets one. A
/// scrollbar under the pointer shows the default cursor, whatever cursor its
/// node sets (a text input's text cursor, say).
/// A disabled element under the pointer is the innermost hit: hit testing folds everything in it into it. Takes it
/// off `hits`, which leaves the elements it is in, and returns it.
fn take_disabled_hit<'a>(hits: &mut Vec<(&'a Node, crate::app::hit_test::HitRect)>) -> Option<&'a Node> {
  hits
    .first()
    .is_some_and(|(node, _)| node.is_disabled())
    .then(|| hits.remove(0).0)
}

/// The scroll containers inside the disabled element at the point, innermost first; `kept` is the hit list that
/// element was taken off. Scrolling is no input to a control: a wheel, a finger and a press on their scrollbars
/// still reach them, so what a disabled element holds can be read to its end.
fn scroll_containers_in_disabled<'a>(
  root: &'a Node,
  layout: &LayoutResult,
  x: f32,
  y: f32,
  radii: &crate::app::theme::ThemeRadii,
  kept: &[(&'a Node, crate::app::hit_test::HitRect)],
) -> Vec<(&'a Node, crate::app::hit_test::HitRect)> {
  let mut all = Vec::new();
  crate::app::hit_test::hit_test_tree_inspecting(root, layout, 0.0, 0.0, x, y, radii, &mut all);
  all.retain(|(node, _)| {
    node.scroll_container().is_some() && !kept.iter().any(|(kept, _)| kept.node_id() == node.node_id())
  });
  all
}

/// The hits a scroll at the point has, innermost first: what a pointer has there and, where it is over a disabled
/// element, the scroll containers inside that element in place of it.
fn scroll_hits<'a>(
  root: &'a Node,
  layout: &LayoutResult,
  x: f32,
  y: f32,
  radii: &crate::app::theme::ThemeRadii,
) -> Vec<(&'a Node, crate::app::hit_test::HitRect)> {
  let mut hits = Vec::new();
  hit_test_tree(root, layout, 0.0, 0.0, x, y, radii, &mut hits);
  if take_disabled_hit(&mut hits).is_none() {
    return hits;
  }
  let mut inside = scroll_containers_in_disabled(root, layout, x, y, radii, &hits);
  inside.append(&mut hits);
  inside
}

fn hovered_cursor<'a>(mut nodes: impl Iterator<Item = &'a Node>) -> CursorIcon {
  nodes
    .find_map(|node| {
      if node
        .scroll_container()
        .is_some_and(|(state, _)| state.is_thumb_hovered())
      {
        Some(CursorIcon::Default)
      } else if let NodeKind::TextInput { state, .. } = node.node_kind()
        && state.token_icon_hovered()
        && !node.is_disabled()
      {
        // The cross that takes a token away is pressed, as a button is.
        Some(CursorIcon::Pointer)
      } else if let NodeKind::TextInput { state, .. } = node.node_kind()
        && state.object_handle_hovered()
        && !node.is_disabled()
      {
        // The handle on the corner of a selected object is dragged along the diagonal.
        Some(CursorIcon::NwseResize)
      } else {
        node.cursor_icon()
      }
    })
    .unwrap_or(CursorIcon::Default)
}

/// Drops the hits above the scroll container whose scrollbar takes the
/// pointer at `(x, y)`, so the scrollbar, not the content under it, gets it.
///
/// Where the scrollbars of nested containers overlap, the bar painted on top
/// wins: a container paints its scrollbars over its content, so the outermost
/// container's bar covers those of the containers inside it. `hits` runs from
/// the innermost node outward, so that is the last match.
fn trim_hits_to_scrollbar(hits: &mut Vec<(&Node, crate::app::hit_test::HitRect)>, x: f32, y: f32) {
  let Some(index) = hits
    .iter()
    .rposition(|(node, _)| scrollbar_hit_at(node, x, y).is_some())
  else {
    return;
  };

  if index > 0 {
    hits.drain(..index);
  }
}

/// The axis and part of `node`'s scrollbar that takes the pointer at
/// `(x, y)`, when `node` is a scroll container showing a scrollbar there.
///
/// Like nested containers, the two bars of a container scrolling both ways
/// resolve their overlap by paint order: the horizontal bar is painted over the
/// vertical one, so it wins in the corner.
fn scrollbar_hit_at(node: &Node, x: f32, y: f32) -> Option<(ScrollAxis, ScrollBarPart)> {
  let (state, direction) = node.scroll_container()?;

  let style = state.style();
  scroll_axes(direction)
    .iter()
    .rev()
    .find_map(|&axis| Some((axis, state.scrollbar_part_at(axis, &style, x, y)?)))
}

fn set_node_active(node: &Node, active: bool) {
  node.set_style_active(active);
  if let Some(ref state) = node.interaction {
    state.set_active(active);
  }
  if let Some(ref element_ref) = node.element_ref {
    element_ref.set_active(active);
  }
}

fn set_node_focused(node: &Node, focused: bool) {
  node.set_style_focused(focused);
  if let Some(ref state) = node.interaction {
    state.set_focused(focused);
  }
  if let Some(ref element_ref) = node.element_ref {
    element_ref.set_focused(focused);
  }
}

fn reset_element_ref_flags_recursive(node: &Node) {
  node.set_style_hovered(false);
  node.set_style_active(false);
  node.set_style_focused(false);
  node.set_style_drag_over(false);
  if let Some(ref element_ref) = node.element_ref {
    element_ref.set_hovered(false);
    element_ref.set_active(false);
  }
  for child in node.children() {
    reset_element_ref_flags_recursive(child);
  }
}

/// Puts a component's fresh output everywhere the live tree holds the
/// component: its place in the page and, for one declared in a modal or an
/// overlay, the layer built from that declaration. The output moves into the
/// last place; any other place takes a copy of it.
fn replace_live_component_slot_everywhere(
  root: &mut Node,
  slot_id: u64,
  mut replacement: Box<Node>,
  id_gen: &IdGenerator,
  cached: &dyn Fn(u64) -> Option<Box<Node>>,
) -> bool {
  let mut places = Vec::new();
  // Only down the subtrees that hold a component's output: its way from the root, not the tree. Where that finds
  // nothing, the whole tree is looked through: what a subtree knows of itself holds where its tracking is fresh,
  // and this is the check of it.
  find_live_component_slot(root, slot_id, true, &mut Vec::new(), &mut places);
  if places.is_empty() {
    find_live_component_slot(root, slot_id, false, &mut Vec::new(), &mut places);
  }
  let count = places.len();
  // An output that goes to several places is copied for each: the components it held back are made from their
  // slots, since their live nodes can go to one place only.
  if count != 1 {
    replacement.settle_held_components(&Node::new(), cached);
  }
  let mut replacement = Some(replacement);
  for (index, path) in places.iter().enumerate() {
    let fresh = if index + 1 == count {
      replacement.take().expect("the output moves into its last place only")
    } else {
      replacement
        .as_ref()
        .expect("the output is kept for its last place")
        .clone_boxed()
    };
    replace_live_component_root(live_node_at(root, path), fresh, id_gen, cached);
    // Numbered as it came in; disabled as what it is in is. The rest of the tree did not change: it is not
    // numbered or synced again.
    if crate::node::node::disabled_in_use()
      && let Some(inherited) = disabled_above(root, path)
    {
      live_node_at(root, path).assign_ids_and_disabled(id_gen, inherited);
    }
  }
  count > 0
}

/// Whether a node at `path` from `root` is in a disabled element: one of the nodes above it is. None where the way
/// goes into a layer's node, which takes nothing from the node that declares it.
fn disabled_above(root: &Node, path: &[LiveStep]) -> Option<bool> {
  let mut node = root;
  let mut disabled = false;
  for step in path {
    disabled |= node.is_disabled();
    match step {
      LiveStep::Child(index) => node = &node.children[*index],
      LiveStep::Modal | LiveStep::Overlay => return None,
    }
  }
  Some(disabled)
}

/// A step from a live node towards a component's root: into a child, or
/// into the node of the modal or overlay declared on it.
#[derive(Clone, Copy)]
enum LiveStep {
  Child(usize),
  Modal,
  Overlay,
}

/// The paths of the roots of component `slot_id` in the live tree. `pruned` passes by a subtree that holds no
/// component's output (see [`Node::holds_no_component`]).
fn find_live_component_slot(
  node: &Node,
  slot_id: u64,
  pruned: bool,
  path: &mut Vec<LiveStep>,
  places: &mut Vec<Vec<LiveStep>>,
) {
  if node.component_slot_id() == Some(slot_id) {
    places.push(path.clone());
    return;
  }
  for (index, child) in node.children.iter().enumerate() {
    if pruned && child.holds_no_component() {
      continue;
    }
    path.push(LiveStep::Child(index));
    find_live_component_slot(child, slot_id, pruned, path, places);
    path.pop();
  }
  if let Some(spec) = node.modal_declaration.as_ref() {
    path.push(LiveStep::Modal);
    find_live_component_slot(&spec.node, slot_id, pruned, path, places);
    path.pop();
  }
  if let Some(spec) = node.overlay_declaration.as_ref() {
    path.push(LiveStep::Overlay);
    find_live_component_slot(&spec.node, slot_id, pruned, path, places);
    path.pop();
  }
}

/// The node at `path`, marking each node on the way to it as holding a
/// changed descendant.
fn live_node_at<'a>(mut node: &'a mut Node, path: &[LiveStep]) -> &'a mut Node {
  for step in path {
    node.layout_cache.mark_descendant_dirty();
    node = match step {
      LiveStep::Child(index) => &mut node.children[*index],
      LiveStep::Modal => {
        &mut node
          .modal_declaration
          .as_mut()
          .expect("the path was found here")
          .changed()
          .node
      }
      LiveStep::Overlay => &mut node.overlay_declaration.as_mut().expect("the path was found here").node,
    };
  }
  node
}

/// Replaces a component's root with its fresh output. The flags of the
/// interaction paths are cleared on both, for `Tree::reapply_interaction_state`.
fn replace_live_component_root(
  node: &mut Node,
  mut replacement: Box<Node>,
  id_gen: &IdGenerator,
  cached: &dyn Fn(u64) -> Option<Box<Node>>,
) {
  replacement.adopt_outer_decoration(node);
  reset_element_ref_flags_recursive(node);
  // The unchanged components the render held back: the ones `node` has are moved over once the rest is
  // matched, the others are made from their slots first.
  let moved = replacement.settle_held_components(node, cached);
  replacement.preserve_runtime_state_from(node);
  #[cfg(feature = "canvas")]
  let old_canvases = canvas_bindings(node);
  // The children that are leaving go over to the replacement here, their canvases with them.
  replacement.preserve_ids_from(node);
  replacement.take_held_components_from(node, moved);
  #[cfg(feature = "canvas")]
  detach_canvases_not_carried(old_canvases, Some(&replacement));
  node.free_ids(id_gen);
  replacement.assign_ids(id_gen);
  *node = *replacement;
  reset_element_ref_flags_recursive(node);
}

#[cfg(test)]
mod layout_tracking_tests {
  use super::*;
  use crate::layout::Offset;

  #[test]
  fn shared_handle_notification_survives_another_headless_pass() {
    let mut app = App::new();
    let reference = crate::core::ElementRefMut::new();
    let build = || {
      let mut tree = Tree::new();
      tree.resize(400, 300);
      tree.set_root(
        crate::components::Stack::new().child(crate::components::Rect::new(50.0, 50.0).ref_element(reference.clone())),
      );
      tree
    };
    let mut first = build();
    let mut second = build();
    first.pass_headless(&mut app);
    second.pass_headless(&mut app);
    reference.set_relative_bounds(30.0, 40.0, 80.0, 70.0);
    first.pass_headless(&mut app);

    let report = second.pass_headless(&mut app);

    assert!(report.layout_updated);
    assert_eq!(
      second.last_layout().unwrap().children[0].result.size,
      Size::new(80.0, 70.0)
    );
  }

  #[test]
  fn shared_handle_clear_override_restores_both_trees_offsets() {
    let mut app = App::new();
    let reference = crate::core::ElementRefMut::new();
    let build = || {
      let mut tree = Tree::new();
      tree.resize(400, 300);
      tree.set_root(
        crate::components::Stack::new().child(crate::components::Rect::new(50.0, 50.0).ref_element(reference.clone())),
      );
      tree
    };
    let mut first = build();
    let mut second = build();
    first.pass_headless(&mut app);
    second.pass_headless(&mut app);
    reference.set_relative_bounds(30.0, 40.0, 50.0, 50.0);
    first.pass_headless(&mut app);
    second.pass_headless(&mut app);
    for tree in [&first, &second] {
      assert!(tree.last_layout().unwrap().children[0].offset == Offset::new(30.0, 40.0));
    }

    reference.clear_bounds_override();
    first.pass_headless(&mut app);
    second.pass_headless(&mut app);

    for tree in [&mut first, &mut second] {
      assert!(tree.last_layout().unwrap().children[0].offset == Offset::default());
      assert!(!tree.pass_headless(&mut app).layout_updated);
    }
  }

  #[cfg(all(feature = "image", feature = "canvas", feature = "http"))]
  #[test]
  fn resource_completion_only_visits_resource_branches() {
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.resize(400, 20_000);
    tree.set_root(crate::node::Element::from_node(Node::column(
      0.0,
      crate::layout::Alignment::Start,
      vec![
        Node::column(
          0.0,
          crate::layout::Alignment::Start,
          (0..10_000).map(|_| Node::new().width(10.0).height(1.0)).collect(),
        ),
        Node::column(
          0.0,
          crate::layout::Alignment::Start,
          vec![Node::resource_image("image"), Node::resource_svg("svg")],
        ),
      ],
    )));
    tree.bench_layout_only_shared(&mut app, false);
    assert!(!tree.root.as_ref().unwrap().layout_cache.needs_dirty_scan());
    app.shared.image_resource_cache.lock().insert(
      Arc::from("image"),
      crate::images::ImageData::from_rgba(vec![255; 24], 2, 3),
    );
    app.shared.svg_resource_cache.lock().insert(
      Arc::from("svg"),
      crate::svg::SvgData::from_str(r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="5"/>"#),
    );
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));

    assert!(tree.resolve_resource_images(&mut app));
    assert!(tree.resolve_resource_svgs(&mut app));

    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    assert!(visits < 40, "resource polling visited {visits} nodes");
    let root = tree.root.as_ref().unwrap();
    assert!(matches!(
      root.children[1].children[0].node_kind(),
      NodeKind::Image { .. }
    ));
    assert!(matches!(root.children[1].children[1].node_kind(), NodeKind::Svg { .. }));
    let result = tree.bench_layout_only_shared(&mut app, false).unwrap();
    assert_eq!(result.children[1].result.children[0].result.size, Size::new(2.0, 3.0));
    assert_eq!(result.children[1].result.children[1].result.size, Size::new(4.0, 5.0));
  }

  #[cfg(all(feature = "image", feature = "http"))]
  #[test]
  fn a_resource_that_is_no_image_is_kept_as_failed() {
    use crate::resources::{LoadResourceResult, ResourceLoader};
    let dir = std::env::temp_dir().join(format!("lurq-no-image-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("broken.png"), b"not an image").unwrap();
    let mut loader = ResourceLoader::new();
    loader.set_root(dir.clone());
    let key: Arc<str> = Arc::from("broken.png");
    let mut cache = super::super::resource_decodes::ResourceDecodes::new(1, usize::MAX);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    // Asked for at each pass, until its bytes arrive and do not decode.
    loop {
      assert!(Tree::resolve_image_resource(&key, &loader, &mut cache).is_none());
      if matches!(loader.get(&key), Some(LoadResourceResult::Error(_))) {
        break;
      }
      assert!(std::time::Instant::now() < deadline, "it is never kept as failed");
      std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::fs::remove_dir_all(&dir).ok();
  }

  #[cfg(all(feature = "image", feature = "canvas", feature = "http"))]
  #[test]
  fn resource_decodes_no_node_shows_are_let_go_of() {
    use super::super::resource_decodes::{UNUSED_RESOURCE_IMAGES, UNUSED_RESOURCE_SVGS};
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.resize(400, 400);
    let shown = 3;
    // Each page shows its own images and SVGs, as a gallery paged through does.
    for page in 0..200 {
      let mut nodes = Vec::new();
      for index in 0..shown {
        let (image, svg) = (format!("image-{page}-{index}"), format!("svg-{page}-{index}"));
        app.shared.image_resource_cache.lock().insert(
          Arc::from(image.as_str()),
          crate::images::ImageData::from_rgba(vec![255; 24], 2, 3),
        );
        app.shared.svg_resource_cache.lock().insert(
          Arc::from(svg.as_str()),
          crate::svg::SvgData::from_str(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}"/>"#,
            page + 1,
            index + 1
          )),
        );
        nodes.push(Node::resource_image(&image));
        nodes.push(Node::resource_svg(&svg));
      }
      tree.set_root(crate::node::Element::from_node(Node::column(
        0.0,
        crate::layout::Alignment::Start,
        nodes,
      )));
      assert!(tree.resolve_resource_images(&mut app));
      assert!(tree.resolve_resource_svgs(&mut app));
    }
    assert!(app.shared.image_resource_cache.lock().len() <= shown + UNUSED_RESOURCE_IMAGES);
    assert!(app.shared.svg_resource_cache.lock().len() <= shown + UNUSED_RESOURCE_SVGS);
    // What the page shows is kept: built again, it is not decoded again.
    let root = tree.root.as_ref().unwrap();
    assert!(matches!(root.children[0].node_kind(), NodeKind::Image { .. }));
    assert!(
      app.shared.image_resource_cache.lock().get("image-199-0").is_some(),
      "a shown image was let go of"
    );
    assert!(app.shared.svg_resource_cache.lock().get("svg-199-0").is_some());
  }

  #[cfg(feature = "image")]
  #[test]
  #[allow(deprecated)]
  fn another_trees_loading_image_does_not_walk_a_clean_tree() {
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.resize(400, 20_000);
    let mut column = crate::components::Column::new();
    for _ in 0..10_000 {
      column = column.child(crate::components::Rect::new(10.0, 1.0));
    }
    tree.set_root(column);
    tree.pass_headless(&mut app);
    let _image = crate::components::Image::from_bytes(&b"not decoded in this tree"[..]);
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));

    assert!(!tree.pass_headless(&mut app).layout_updated);

    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    assert!(visits < 40, "an unrelated loading image caused {visits} visits");
  }

  #[test]
  fn popup_declarations_do_not_wedge_the_layout_fast_path() {
    for open in [false, true] {
      let mut app = App::new();
      let mut tree = Tree::new();
      tree.resize(400, 300);
      let anchor = crate::core::ElementRef::new();
      tree.set_root(
        crate::components::Column::new()
          .child(crate::components::Rect::new(40.0, 40.0).ref_element(anchor.clone()))
          .child(
            crate::components::Popup::new(anchor, crate::components::Rect::new(30.0, 30.0))
              .open(crate::core::Signal::new(open)),
          ),
      );
      tree.pass_headless(&mut app);
      assert!(!has_pending_layout_dirty_recursive(tree.root.as_ref().unwrap()));

      let report = tree.pass_headless(&mut app);

      assert!(!report.layout_updated, "popup open={open} prevented the fast path");
    }
  }

  #[test]
  fn unchanged_large_headless_pass_skips_layout_walks() {
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.resize(400, 20_000);
    let mut column = crate::components::Column::new();
    for _ in 0..10_000 {
      column = column.child(crate::components::Rect::new(10.0, 1.0));
    }
    tree.set_root(column);
    tree.pass_headless(&mut app);
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));

    let report = tree.pass_headless(&mut app);

    assert!(!report.layout_updated);
    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    assert!(visits < 40, "unchanged pass visited {visits} nodes");
  }
}

fn has_dirty_element_ref_recursive(node: &Node) -> bool {
  if !node.layout_cache.needs_dirty_scan() {
    return false;
  }
  #[cfg(test)]
  crate::core::layout_dirty::visit();
  node
    .element_ref
    .as_ref()
    .is_some_and(|element_ref| element_ref.has_layout_dirty())
    || node.children().iter().any(has_dirty_element_ref_recursive)
}

fn has_runtime_layout_state_recursive(node: &Node) -> bool {
  if !node.prepare_layout_tracking().select {
    return false;
  }
  #[cfg(test)]
  crate::core::layout_dirty::visit();
  let local = match node.node_kind() {
    NodeKind::Select { state } => state.is_open(),
    _ => false,
  };
  local || node.children().iter().any(has_runtime_layout_state_recursive)
}

fn has_timeline_target_recursive(node: &Node) -> bool {
  if !node.prepare_layout_tracking().timeline {
    return false;
  }
  #[cfg(test)]
  crate::core::layout_dirty::visit();
  !node.transitions.is_empty()
    || node.playing_animation().is_some()
    || node.children().iter().any(has_timeline_target_recursive)
}

/// Whether a scroll container in the subtree was scrolled, or asked to scroll, since it was last laid out. Like
/// [`has_dirty_element_ref_recursive`], it visits only the subtrees a layout watch was marked in: writing a
/// `ScrollState` marks the watch of the node it is bound to.
fn has_pending_scroll_recursive(node: &Node) -> bool {
  if !node.layout_cache.needs_dirty_scan() {
    return false;
  }
  #[cfg(test)]
  crate::core::layout_dirty::visit();
  // An overlay declaration is never laid out (see `has_pending_layout_dirty_recursive`).
  if node.is_overlay_declaration() {
    return false;
  }
  node
    .scroll_container()
    .is_some_and(|(state, _)| state.has_scroll_dirty())
    || node.children().iter().any(has_pending_scroll_recursive)
}

fn has_pending_layout_dirty_recursive(node: &Node) -> bool {
  if !node.layout_cache.needs_dirty_scan() && !node.layout_cache.is_dirty() {
    return false;
  }
  #[cfg(test)]
  crate::core::layout_dirty::visit();
  // Overlay/modal declaration nodes are invisible to layout (mirrors the
  // `mark_layout_dirty` skip): they are never laid out, so their flags could
  // never be cleared — counting them here would wedge the fast path. Their
  // content is laid out — and tracked — inside the overlay host subtree.
  if node.is_overlay_declaration() {
    return false;
  }
  let text_input_dirty = match node.node_kind() {
    NodeKind::TextInput { state, .. } => state.has_layout_dirty(),
    NodeKind::Select { state } => state.has_layout_dirty(),
    _ => false,
  };
  // Another compute can consume a shared handle's flag before this tree's
  // pass. Its pending revision still needs to reach the layout engine.
  let local = (node.layout_cache.inspected_generation.get() != 0 && node.layout_cache.needs_dirty_scan())
    || text_input_dirty
    || node.layout_cache.is_dirty()
    || node.has_style_layout_dirty()
    || node
      .scroll_container()
      .is_some_and(|(state, _)| state.has_scroll_dirty());
  local || node.children().iter().any(has_pending_layout_dirty_recursive)
}

#[cfg(feature = "canvas")]
fn detach_canvas_recursive(node: &Node) {
  #[cfg(feature = "canvas")]
  if let Some(canvas) = node.canvas_handle() {
    if let Some(reference) = &node.element_ref {
      reference.detach_canvas(canvas.surface_id());
    }
    canvas.detach();
  }

  for child in node.children() {
    detach_canvas_recursive(child);
  }
}

/// Canvas surfaces of a subtree about to be replaced, with the refs bound to them.
#[cfg(feature = "canvas")]
type CanvasBindings = Vec<(crate::canvas::CanvasHandle, Option<crate::core::ElementRef>)>;

#[cfg(feature = "canvas")]
fn canvas_bindings(node: &Node) -> CanvasBindings {
  fn collect(node: &Node, bindings: &mut CanvasBindings) {
    if let Some(canvas) = node.canvas_handle() {
      bindings.push((canvas, node.element_ref.clone()));
    }
    for child in node.children() {
      collect(child, bindings);
    }
  }
  let mut bindings = Vec::new();
  collect(node, &mut bindings);
  bindings
}

/// Unbind the replaced subtree's refs from their canvases and detach the
/// canvases its replacement (if any) did not carry over. A carried-over surface
/// stays attached with its queued drawing and state: detaching it would drop
/// drawing queued earlier in the same frame (for example by the handler whose
/// state change caused the re-render). The next layout binds it and its new
/// node's ref again.
#[cfg(feature = "canvas")]
fn detach_canvases_not_carried(old: CanvasBindings, replacement: Option<&Node>) {
  if old.is_empty() {
    return;
  }
  let kept: std::collections::HashSet<_> = replacement
    .map(canvas_bindings)
    .unwrap_or_default()
    .iter()
    .map(|(canvas, _)| canvas.surface_id())
    .collect();
  for (canvas, reference) in old {
    let id = canvas.surface_id();
    if let Some(reference) = reference {
      reference.detach_canvas(id);
    }
    if !kept.contains(&id) {
      canvas.detach();
    }
  }
}

#[cfg(feature = "canvas")]
fn update_canvas_placement_recursive(
  node: &Node,
  layout: &LayoutResult,
  engine: &crate::layout::layout_engine::LayoutEngine,
  x: f32,
  y: f32,
  inherited: crate::node::transform::Transform2D,
) {
  use crate::node::transform::Transform2D;
  let composed = inherited.then(
    &node
      .effective_transform()
      .around_origin([x + layout.size.width * 0.5, y + layout.size.height * 0.5]),
  );
  if let Some(canvas) = node.canvas_handle() {
    let padding = engine.resolved_padding_for_size(node, layout.size);
    canvas.update_placement(composed.then(&Transform2D::translate(x + padding.left, y + padding.top)));
  }
  for (child_layout, child) in layout.children.iter().zip(node.children()) {
    update_canvas_placement_recursive(
      child,
      &child_layout.result,
      engine,
      x + child_layout.offset.x,
      y + child_layout.offset.y,
      composed,
    );
  }
}

/// The time a pass draws its canvases at, and whether their motion is off (reduced).
#[cfg(feature = "canvas")]
#[derive(Clone, Copy)]
struct CanvasMotionClock {
  now: Instant,
  still: bool,
}

#[cfg(feature = "canvas")]
#[allow(clippy::too_many_arguments)]
fn bind_canvas_layout_recursive(
  node: &Node,
  layout: &LayoutResult,
  engine: &crate::layout::layout_engine::LayoutEngine,
  abs_x: f32,
  abs_y: f32,
  inherited: crate::node::transform::Transform2D,
  scale: f32,
  window: &crate::app::window::Window,
  font: &crate::canvas::CanvasFont,
  text: &Arc<parking_lot::Mutex<crate::canvas::CanvasTextEngine>>,
  motion: CanvasMotionClock,
  registry: &mut Vec<crate::canvas::CanvasHandle>,
  software: bool,
) {
  use crate::node::transform::Transform2D;
  let local = node
    .effective_transform()
    .around_origin([abs_x + layout.size.width * 0.5, abs_y + layout.size.height * 0.5]);
  let composed = inherited.then(&local);
  if let Some(canvas) = node.canvas_handle() {
    if software {
      canvas.software();
    }
    registry.push(canvas.clone());
    let padding = engine.resolved_padding_for_size(node, layout.size);
    let size = Size::new(
      (layout.size.width - padding.left - padding.right).max(0.0),
      (layout.size.height - padding.top - padding.bottom).max(0.0),
    );
    let to_window = composed.then(&Transform2D::translate(abs_x + padding.left, abs_y + padding.top));
    let notification = canvas.bind_layout(size, scale, to_window, window.clone(), font.clone(), text.clone());
    if let Some(reference) = &node.element_ref {
      reference.bind_canvas(&canvas);
    }
    let metrics_changed = notification.is_some();
    if let Some((metrics, observers)) = notification {
      for observer in observers {
        observer(metrics);
      }
    }
    // A canvas drawn from what it is given is drawn again only when that, or its size or scale, changes; one on
    // its way somewhere is drawn at each pass's start besides, until it is there.
    if let Some(painter) = node.canvas_painter() {
      canvas.paint_with(painter, metrics_changed, motion.now, motion.still);
    }
  }
  for (child_layout, child) in layout.children.iter().zip(node.children()) {
    bind_canvas_layout_recursive(
      child,
      &child_layout.result,
      engine,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      composed,
      scale,
      window,
      font,
      text,
      motion,
      registry,
      software,
    );
  }
}

/// Tells every element ref of a subtree where its element was laid out, and what watches how much of an
/// element shows ([`ElementRef::observe_visibility`]) how much of it is inside `shown`: what the scroll
/// containers around the node, and the window, show.
fn update_element_refs_recursive(
  node: &mut Node,
  layout: &LayoutResult,
  abs_x: f32,
  abs_y: f32,
  parent_x: f32,
  parent_y: f32,
  shown: Area,
) {
  if layout.dropped {
    collapse_dropped_element_refs(node, abs_x, abs_y, parent_x, parent_y);
    return;
  }
  if let Some(element_ref) = &node.element_ref {
    element_ref.set_text_cut(node.text_is_cut());
    element_ref.set_text_drawn_width(node.text_drawn_width());
    element_ref.update(
      abs_x,
      abs_y,
      abs_x - parent_x,
      abs_y - parent_y,
      layout.size.width,
      layout.size.height,
    );
    if element_ref.watches_visibility() {
      let placed = Area::new(abs_x, abs_y, layout.size.width, layout.size.height);
      element_ref.tell_visibility(Some((placed, shown)));
    }
  }
  // Same space as the element refs above, so after-layout hooks can compare
  // a scroll viewport with the rows inside it.
  let mut shown = shown;
  if let LayoutKind::ScrollModifier { state, .. } = node.layout_kind() {
    state.set_layout_viewport_y(abs_y);
    // What is in a scroll container shows where its viewport does: the room it has less a bar's lane.
    let within = |viewport: f32, room: f32| if viewport > 0.0 { viewport.min(room) } else { room };
    let width = within(state.viewport_width(), layout.size.width);
    let height = within(state.viewport_height(), layout.size.height);
    shown = Area::new(abs_x + state.viewport_left(), abs_y, width, height).within(shown);
  }

  for (child_layout, child_node) in layout.children.iter().zip(node.children.iter_mut()) {
    // A subtree with no ref and no scroll container has nothing to be told.
    let subtree = child_node.layout_cache.subtree();
    if !subtree.refs && !subtree.scroll {
      continue;
    }
    update_element_refs_recursive(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      abs_x,
      abs_y,
      shown,
    );
  }
}

/// Every element ref in a subtree its Row/Column dropped reports a zero-size
/// rect at the dropped child's place in the line, whatever its own layout
/// inside the zero-size box says.
fn collapse_dropped_element_refs(node: &Node, abs_x: f32, abs_y: f32, parent_x: f32, parent_y: f32) {
  if let Some(element_ref) = &node.element_ref {
    element_ref.set_text_cut(false);
    element_ref.set_text_drawn_width(None);
    element_ref.update(abs_x, abs_y, abs_x - parent_x, abs_y - parent_y, 0.0, 0.0);
    // Nothing of what is not laid out shows.
    if element_ref.watches_visibility() {
      element_ref.tell_visibility(None);
    }
  }
  for child in node.children() {
    collapse_dropped_element_refs(child, abs_x, abs_y, abs_x, abs_y);
  }
}

#[cfg(feature = "form")]
fn nearest_form_path_for_path(root: &Node, path: &[usize]) -> Option<Vec<usize>> {
  for len in (0..=path.len()).rev() {
    let candidate = &path[..len];
    if find_node_by_path(root, candidate).is_some_and(|node| node.events.on_submit.is_some()) {
      return Some(candidate.to_vec());
    }
  }
  None
}

/// A form's submit handler and the data to hand it.
#[cfg(feature = "form")]
type FormSubmission = (Arc<dyn Fn(crate::node::FormData) + Send + Sync>, crate::node::FormData);

#[cfg(feature = "form")]
fn nearest_form_submission(root: &Node, path: &[usize]) -> Option<FormSubmission> {
  let form_path = nearest_form_path_for_path(root, path)?;
  let form = find_node_by_path(root, &form_path)?;
  let handler = form.submit_handler()?;
  let mut data = crate::node::FormData::new();
  collect_form_data(form, &mut data);
  Some((handler, data))
}

#[cfg(feature = "form")]
fn collect_form_data(node: &Node, data: &mut crate::node::FormData) {
  if let Some(name) = node.form_name_value() {
    match node.node_kind() {
      NodeKind::TextInput { state, .. } => data.append(name, state.value()),
      NodeKind::Checkbox { state } => {
        if state.is_checked() {
          data.append(name, "on");
        }
      }
      // A range slider submits its low value and its high one, in that order, under its name.
      NodeKind::Slider { state } => {
        for value in state.value_strings() {
          data.append(name, value);
        }
      }
      NodeKind::Select { state } => {
        for label in state.selected_labels() {
          data.append(name, label.to_string());
        }
      }
      // An element that is no engine control gives what it says it holds.
      _ => {
        if let Some(value) = node.form_value() {
          data.append(name, value.to_string());
        }
      }
    }
  }

  for child in node.children() {
    collect_form_data(child, data);
  }
}

/// Whether a press on `hits` (innermost first) blurs the focused element:
/// only when neither a focusable nor a `focusable(false)` node is hit.
/// Whether what is under the pointer first is a node an input holds over its text: a child of the nearest text
/// input under the pointer, which takes the press in the input's place. A link that only shows its tooltip takes
/// none: the press is the input's.
fn pressed_inside_input(hits: &[(&Node, crate::app::hit_test::HitRect)]) -> bool {
  let Some((first, _)) = hits.first() else {
    return false;
  };
  if matches!(first.node_kind(), NodeKind::TextInput { .. }) {
    return false;
  }
  #[cfg(feature = "markdown")]
  if matches!(first.node_kind(), NodeKind::InlineLink { link } if !link.pressed) {
    return false;
  }
  hits
    .iter()
    .find(|(node, _)| matches!(node.node_kind(), NodeKind::TextInput { .. }))
    .is_some_and(|(input, _)| find_node_by_id(input, first.node_id()).is_some())
}

fn press_blurs_focus(hits: &[(&Node, crate::app::hit_test::HitRect)]) -> bool {
  !hits
    .iter()
    .any(|(node, _)| node.is_focusable() || node.is_focus_disabled())
}

fn dispatch_builtin_pointer(
  hits: &[(&Node, crate::app::hit_test::HitRect)],
  x: f32,
  y: f32,
  click: bool,
) -> Option<FocusTarget> {
  if !click {
    return None;
  }

  let event_id = hits
    .iter()
    .find(|(node, _)| !node.events.on_focus.is_empty() || !node.events.on_blur.is_empty())
    .map(|(node, _)| node.node_id());

  for (node, rect) in hits {
    // Pressed, it leaves the focus where it was (`focus_on_press(false)`): nor does what is around it take it.
    if node.events.press_keeps_focus && node.is_focusable() {
      return None;
    }
    if node.button_kind_value().is_some() {
      return Some(FocusTarget {
        input_id: node.node_id(),
        event_id: event_id.unwrap_or_else(|| node.node_id()),
      });
    }
    match node.node_kind() {
      // Focused on press, before the click. A text input that is a document takes no focus: a press on it is a
      // press on text that is read, and focuses what it is in, where that takes the focus.
      NodeKind::TextInput { .. } if is_typed_input(node) => return None,
      NodeKind::Select { .. } => return None,
      NodeKind::Checkbox { state } => {
        state.toggle();
        return Some(FocusTarget {
          input_id: node.node_id(),
          event_id: event_id.unwrap_or_else(|| node.node_id()),
        });
      }
      NodeKind::Slider { state } => {
        let parts = state.part_rects(
          rect.x,
          rect.y,
          rect.width,
          rect.height,
          node.is_style_hovered(),
          DEFAULT_SLIDER_THUMB_MIN_SIZE,
        );
        state.press_at_ratio(parts.axis().ratio(x, y));
        return Some(FocusTarget {
          input_id: node.node_id(),
          event_id: event_id.unwrap_or_else(|| node.node_id()),
        });
      }
      // `focusable(true)` or a tab index: a click focuses it, like a browser.
      _ if node.is_focusable() => {
        return Some(FocusTarget {
          input_id: node.node_id(),
          event_id: event_id.unwrap_or_else(|| node.node_id()),
        });
      }
      _ => {}
    }
  }

  None
}

fn selected_selectable_text(node: &Node, layout: &LayoutResult) -> Option<String> {
  let mut fragments = Vec::new();
  collect_selected_selectable_text(node, layout, 0.0, 0.0, &mut fragments);
  if fragments.is_empty() {
    return None;
  }
  Some(join_selected_text(fragments))
}

fn has_selected_selectable_text(node: &Node) -> bool {
  if let Some((state, value)) = selectable_text_state_and_value(node)
    && state.selected_text(&value).is_some()
  {
    return true;
  }

  for child in node.children() {
    if has_selected_selectable_text(child) {
      return true;
    }
  }

  false
}

fn collect_selected_selectable_text(
  node: &Node,
  layout: &LayoutResult,
  abs_x: f32,
  abs_y: f32,
  fragments: &mut Vec<SelectedTextFragment>,
) {
  if let Some((state, value)) = selectable_text_state_and_value(node)
    && let Some(text) = selected_content(node, &state, &value)
  {
    let ranges = state.selection_ranges(&value);
    let x = ranges
      .iter()
      .map(|range| abs_x + range.x)
      .reduce(f32::min)
      .unwrap_or(abs_x);
    let end_x = ranges
      .iter()
      .map(|range| abs_x + range.x + range.width)
      .reduce(f32::max)
      .unwrap_or(abs_x + layout.size.width);
    fragments.push(SelectedTextFragment {
      x,
      end_x,
      top: abs_y,
      bottom: abs_y + layout.size.height,
      text,
    });
  }

  for (child_layout, child_node) in layout.children.iter().zip(node.children()) {
    collect_selected_selectable_text(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      fragments,
    );
  }
}

fn selectable_text_endpoint<'a>(
  root: &'a Node,
  layout: &'a LayoutResult,
  x: f32,
  y: f32,
  radii: &crate::app::theme::ThemeRadii,
) -> Option<(&'a Node, HitRect)> {
  let mut hits = Vec::new();
  hit_test_tree(root, layout, 0.0, 0.0, x, y, radii, &mut hits);
  if let Some(hit) = hits.into_iter().find(|(node, _)| is_selectable_text_node(node)) {
    return Some(hit);
  }

  nearest_selectable_text(root, layout, 0.0, 0.0, x, y).map(|(_, node, rect)| (node, rect))
}

/// The selectable text a press at `(x, y)` starts selecting: the text under
/// the pointer, or the nearest one when the press is just off it. A press
/// where a scrollbar takes the pointer starts none, even over text or within
/// reach of it.
fn selectable_text_drag_start_endpoint<'a>(
  root: &'a Node,
  layout: &'a LayoutResult,
  x: f32,
  y: f32,
  radii: &crate::app::theme::ThemeRadii,
) -> Option<(&'a Node, HitRect)> {
  let mut hits = Vec::new();
  hit_test_tree(root, layout, 0.0, 0.0, x, y, radii, &mut hits);
  if hits.iter().any(|(node, _)| scrollbar_hit_at(node, x, y).is_some()) {
    return None;
  }
  if let Some(hit) = hits.into_iter().find(|(node, _)| is_selectable_text_node(node)) {
    return Some(hit);
  }

  let (_, node, rect) = nearest_selectable_text(root, layout, 0.0, 0.0, x, y)?;
  let vertical_slop = (rect.height * 0.75).max(8.0);
  let outside_y = if y < rect.y {
    rect.y - y
  } else if y > rect.y + rect.height {
    y - (rect.y + rect.height)
  } else {
    0.0
  };

  (outside_y <= vertical_slop).then_some((node, rect))
}

fn nearest_selectable_text<'a>(
  node: &'a Node,
  layout: &'a LayoutResult,
  abs_x: f32,
  abs_y: f32,
  x: f32,
  y: f32,
) -> Option<(f32, &'a Node, HitRect)> {
  if layout.dropped {
    return None;
  }
  let mut best: Option<(f32, &'a Node, HitRect)> = None;

  for (child_layout, child_node) in layout.children.iter().zip(node.children()) {
    if let Some(candidate) = nearest_selectable_text(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      x,
      y,
    ) && best
      .as_ref()
      .is_none_or(|(best_distance, ..)| candidate.0 < *best_distance)
    {
      best = Some(candidate);
    }
  }

  if is_selectable_text_node(node) {
    let dx = if x < abs_x {
      abs_x - x
    } else if x > abs_x + layout.size.width {
      x - (abs_x + layout.size.width)
    } else {
      0.0
    };
    let dy = if y < abs_y {
      abs_y - y
    } else if y > abs_y + layout.size.height {
      y - (abs_y + layout.size.height)
    } else {
      0.0
    };
    let distance = dy * dy * 1024.0 + dx * dx;
    let rect = HitRect {
      x: abs_x,
      y: abs_y,
      width: layout.size.width,
      height: layout.size.height,
      local_x: x,
      local_y: y,
      transform: Transform2D::IDENTITY,
    };
    if best
      .as_ref()
      .is_none_or(|(best_distance, ..)| distance < *best_distance)
    {
      best = Some((distance, node, rect));
    }
  }

  best
}

struct SelectableTextRangeNode {
  id: NodeId,
  state: TextState,
  value: String,
}

fn set_selectable_text_range(root: &Node, start_id: NodeId, anchor: usize, end_id: NodeId, caret: usize) {
  let mut nodes = Vec::new();
  collect_selectable_text_range_nodes(root, &mut nodes);

  let Some(start_index) = nodes.iter().position(|node| node.id == start_id) else {
    return;
  };
  let Some(end_index) = nodes.iter().position(|node| node.id == end_id) else {
    return;
  };

  let range_start = start_index.min(end_index);
  let range_end = start_index.max(end_index);
  let forward = start_index <= end_index;

  for (index, node) in nodes.iter().enumerate() {
    let len = node.value.len();
    if index < range_start || index > range_end {
      node.state.clear_selection();
    } else if start_index == end_index {
      node.state.set_selection_indices(&node.value, anchor, caret);
    } else if forward {
      if index == start_index {
        node.state.set_selection_indices(&node.value, anchor, len);
      } else if index == end_index {
        node.state.set_selection_indices(&node.value, 0, caret);
      } else {
        node.state.set_selection_indices(&node.value, 0, len);
      }
    } else if index == start_index {
      node.state.set_selection_indices(&node.value, anchor, 0);
    } else if index == end_index {
      node.state.set_selection_indices(&node.value, len, caret);
    } else {
      node.state.set_selection_indices(&node.value, 0, len);
    }
  }
}

fn collect_selectable_text_range_nodes(node: &Node, nodes: &mut Vec<SelectableTextRangeNode>) {
  if let Some((state, value)) = selectable_text_state_and_value(node) {
    nodes.push(SelectableTextRangeNode {
      id: node.node_id(),
      state,
      value,
    });
  }

  for child in node.children() {
    collect_selectable_text_range_nodes(child, nodes);
  }
}

fn clear_selectable_text_selections(node: &Node) -> bool {
  clear_selectable_text_selections_except(node, None)
}

fn clear_selectable_text_selections_except(node: &Node, except: Option<NodeId>) -> bool {
  let is_except = except.is_some_and(|except| except == node.node_id());
  let mut cleared = false;

  if !is_except
    && let Some((state, value)) = selectable_text_state_and_value(node)
    && state.has_selection(&value)
  {
    state.clear_selection();
    cleared = true;
  }

  for child in node.children() {
    cleared |= clear_selectable_text_selections_except(child, except);
  }

  cleared
}

fn selectable_text_state_and_value(node: &Node) -> Option<(TextState, String)> {
  match node.node_kind() {
    NodeKind::Text { state, .. } if state.selectable() => {
      Some((state.clone(), node.text_content().unwrap_or_default().to_owned()))
    }
    NodeKind::RichText { state, .. } if state.selectable() => Some((state.clone(), node.rich_text_value()?)),
    // A text input that is a document is one text of the page's selection.
    #[cfg(feature = "markdown")]
    NodeKind::TextInput { state, .. } => Some((state.document_text()?, state.value())),
    _ => None,
  }
}

/// Whether a node is a text input that is typed in: one that is a document takes a press as text that is read
/// does, with no caret and no focus.
fn is_typed_input(node: &Node) -> bool {
  matches!(node.node_kind(), NodeKind::TextInput { state, .. } if !state.is_document())
}

/// Whether a point is on a task's box or a summary's chevron of a text input that is a document.
fn document_check_at(node: &Node, rect: &HitRect) -> bool {
  matches!(
    node.node_kind(),
    NodeKind::TextInput { state, .. }
      if state.is_document() && state.check_at_point(rect.local_x - rect.x, rect.local_y - rect.y)
  )
}

/// The selected text of a selectable text node, without what a rich text
/// draws as presentation (a link's isolate marks and trailing runs).
fn selected_content(node: &Node, state: &TextState, value: &str) -> Option<String> {
  // A document's paragraphs are lines of the copy, its items after their markers.
  #[cfg(feature = "markdown")]
  if let NodeKind::TextInput { state: input, .. } = node.node_kind() {
    let copied: Vec<String> = state
      .selected_ranges(value)
      .into_iter()
      .map(|range| input.document_copy(range))
      .filter(|text| !text.is_empty())
      .collect();
    return (!copied.is_empty()).then(|| copied.join("\n"));
  }
  if let NodeKind::RichText { .. } = node.node_kind() {
    let copied: Vec<String> = state
      .selected_ranges(value)
      .into_iter()
      .map(|range| node.rich_text_content(value, range))
      .filter(|text| !text.is_empty())
      .collect();
    return (!copied.is_empty()).then(|| copied.join("\n"));
  }
  state.selected_text(value)
}

fn is_selectable_text_node(node: &Node) -> bool {
  selectable_text_state_and_value(node).is_some()
}

/// The slider in whose lane `(x, y)` is: a horizontal one whose rows it is in, a vertical one whose columns. A
/// press there and on nothing else is a press on the slider.
fn find_slider_in_lane_recursive<'a>(
  node: &'a Node,
  layout: &'a LayoutResult,
  abs_x: f32,
  abs_y: f32,
  x: f32,
  y: f32,
) -> Option<(&'a Node, ElementRect)> {
  for (child_layout, child_node) in layout.children.iter().zip(node.children()) {
    if let Some(found) = find_slider_in_lane_recursive(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      x,
      y,
    ) {
      return Some(found);
    }
  }

  let rect = ElementRect {
    x: abs_x,
    y: abs_y,
    relative_x: 0.0,
    relative_y: 0.0,
    width: layout.size.width,
    height: layout.size.height,
  };

  // A disabled slider is not under the pointer for a press, and is not found by its lane either.
  if let NodeKind::Slider { state } = node.node_kind()
    && !node.is_disabled()
  {
    let in_lane = match state.orientation() {
      SliderOrientation::Horizontal => y >= rect.y && y <= rect.y + rect.height,
      SliderOrientation::Vertical => x >= rect.x && x <= rect.x + rect.width,
    };
    if in_lane {
      return Some((node, rect));
    }
  }

  None
}

fn find_slider_by_binding_recursive<'a>(
  node: &'a Node,
  layout: &'a LayoutResult,
  abs_x: f32,
  abs_y: f32,
  binding_id: usize,
) -> Option<(&'a Node, ElementRect)> {
  for (child_layout, child_node) in layout.children.iter().zip(node.children()) {
    if let Some(found) = find_slider_by_binding_recursive(
      child_node,
      &child_layout.result,
      abs_x + child_layout.offset.x,
      abs_y + child_layout.offset.y,
      binding_id,
    ) {
      return Some(found);
    }
  }

  let NodeKind::Slider { state } = node.node_kind() else {
    return None;
  };
  if state.value_id() != binding_id {
    return None;
  }

  Some((
    node,
    ElementRect {
      x: abs_x,
      y: abs_y,
      relative_x: 0.0,
      relative_y: 0.0,
      width: layout.size.width,
      height: layout.size.height,
    },
  ))
}

fn point_in_element_rect(x: f32, y: f32, rect: ElementRect) -> bool {
  x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

#[cfg(feature = "perf_profile")]
fn ms(duration: Duration) -> f32 {
  duration.as_secs_f32() * 1000.0
}

fn transformed_text_raster_scale(transform: Transform2D) -> f32 {
  let aa = transform.a * transform.a + transform.b * transform.b;
  let bb = transform.c * transform.c + transform.d * transform.d;
  let ab = transform.a * transform.c + transform.b * transform.d;
  let trace = aa + bb;
  let det = aa * bb - ab * ab;
  let discriminant = (trace * trace - 4.0 * det).max(0.0);
  let max_scale = ((trace + discriminant.sqrt()) * 0.5).max(1.0).sqrt();
  max_scale.clamp(2.0, 4.0).ceil()
}

#[cfg(feature = "devtools")]
fn push_devtools_overlay(
  rects: &mut Vec<RectCmd>,
  glyphs: &mut Vec<GlyphCmd>,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  target: Option<DevtoolsOverlayTarget>,
  base_order: usize,
  scale: f32,
  viewport: Size,
) {
  let Some(target) = target else {
    return;
  };

  let outer = scale_devtools_rect(target.outer, scale);
  let inner = target.inner.map(|rect| scale_devtools_rect(rect, scale));
  let order = base_order + 10_000;

  if let Some(inner) = inner {
    rects.push(devtools_overlay_rect_cmd(
      order,
      outer,
      Color::new(251, 146, 60, 48),
      Color::new(251, 146, 60, 235),
    ));
    rects.push(devtools_overlay_rect_cmd(
      order + 1,
      inner,
      Color::new(96, 165, 250, 48),
      Color::new(96, 165, 250, 245),
    ));
  } else {
    rects.push(devtools_overlay_rect_cmd(
      order,
      outer,
      Color::new(96, 165, 250, 42),
      Color::new(96, 165, 250, 245),
    ));
  }

  push_devtools_size_label(
    rects,
    glyphs,
    glyph_engine,
    target.outer,
    outer,
    order + 2,
    scale,
    viewport,
  );
}

#[cfg(feature = "devtools")]
fn scale_devtools_rect(rect: DevtoolsOverlayRect, scale: f32) -> DevtoolsOverlayRect {
  DevtoolsOverlayRect {
    x: rect.x * scale,
    y: rect.y * scale,
    width: rect.width * scale,
    height: rect.height * scale,
  }
}

#[cfg(feature = "devtools")]
fn devtools_overlay_rect_cmd(order: usize, rect: DevtoolsOverlayRect, color: Color, stroke_color: Color) -> RectCmd {
  RectCmd {
    order,
    x: rect.x,
    y: rect.y,
    width: rect.width.max(0.0),
    height: rect.height.max(0.0),
    color,
    radii: [0.0; 4],
    stroke: [1.0; 4],
    stroke_color,
    stroke_style: crate::layout::render_list::StrokeStyle::default(),
    transform: [1.0, 0.0, 0.0, 1.0],
    transform_origin: [0.0, 0.0],
    clip: ClipRect::default(),
    gradient: None,
    shadow: None,
  }
}

#[cfg(feature = "devtools")]
fn push_devtools_size_label(
  rects: &mut Vec<RectCmd>,
  glyphs: &mut Vec<GlyphCmd>,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  logical_rect: DevtoolsOverlayRect,
  physical_rect: DevtoolsOverlayRect,
  order: usize,
  scale: f32,
  viewport: Size,
) {
  let label = format!("{:.0} x {:.0}", logical_rect.width, logical_rect.height);
  let style = TextStyle {
    font_size: 11.0 * scale,
    weight: FontWeight::Medium,
    color: Color::new(229, 231, 235, 255),
    ..Default::default()
  };
  let text_size = glyph_engine.measure_text(&label, &style, f32::MAX);
  let padding_x = 6.0 * scale;
  let padding_y = 3.0 * scale;
  let label_w = text_size.width + padding_x * 2.0;
  let label_h = text_size.height + padding_y * 2.0;
  let gap = 4.0 * scale;
  let outside_x = physical_rect.x.max(0.0);
  let outside_y = physical_rect.y + physical_rect.height + gap;
  let outside_fits =
    outside_x + label_w <= viewport.width && outside_y >= 0.0 && outside_y + label_h <= viewport.height;
  let (label_x, label_y) = if outside_fits {
    (outside_x, outside_y)
  } else {
    let max_x = (viewport.width - label_w).max(0.0);
    let max_y = (viewport.height - label_h).max(0.0);
    (
      (physical_rect.x + gap).clamp(0.0, max_x),
      (physical_rect.y + gap).clamp(0.0, max_y),
    )
  };

  rects.push(RectCmd {
    order,
    x: label_x,
    y: label_y,
    width: label_w,
    height: label_h,
    color: Color::new(17, 24, 39, 235),
    radii: [3.0 * scale; 4],
    stroke: [1.0; 4],
    stroke_color: Color::new(96, 165, 250, 235),
    stroke_style: crate::layout::render_list::StrokeStyle::default(),
    transform: [1.0, 0.0, 0.0, 1.0],
    transform_origin: [0.0, 0.0],
    clip: ClipRect::default(),
    gradient: None,
    shadow: None,
  });

  let mut label_glyphs =
    glyph_engine.rasterize_text(&label, &style, f32::MAX, label_x + padding_x, label_y + padding_y);
  for glyph in &mut label_glyphs {
    glyph.order = order + 1;
    glyph.clip = ClipRect::default();
  }
  glyphs.extend(label_glyphs);
}

fn push_perf_meter(
  rects: &mut Vec<RectCmd>,
  glyphs: &mut Vec<GlyphCmd>,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  stats: Option<PerfMeterStats>,
  order: usize,
  scale: f32,
  viewport: Size,
) {
  let Some(stats) = stats else {
    return;
  };

  let panel_w = 160.0 * scale;
  let panel_h = 213.0 * scale;
  let margin_top = 12.0 * scale;
  let margin_right = 16.0 * scale;
  let padding_x = 8.0 * scale;
  let padding_y = 8.0 * scale;
  let row_h = 15.0 * scale;
  let x = (viewport.width - panel_w - margin_right).max(0.0);
  let y = margin_top.max(0.0);

  rects.push(RectCmd {
    order,
    x,
    y,
    width: panel_w,
    height: panel_h,
    color: Color::from_hex("#111827"),
    radii: [6.0 * scale; 4],
    stroke: [1.0; 4],
    stroke_color: Color::from_hex("#374151"),
    stroke_style: crate::layout::render_list::StrokeStyle::default(),
    transform: [1.0, 0.0, 0.0, 1.0],
    transform_origin: [0.0, 0.0],
    clip: ClipRect::default(),
    gradient: None,
    shadow: None,
  });

  let rows = [
    ("FPS", stats.fps.to_string(), FontWeight::Bold),
    ("total", format!("{:.2} ms", stats.total_ms), FontWeight::Normal),
    ("layout", format!("{:.2} ms", stats.layout_ms), FontWeight::Normal),
    (
      "resolve",
      format!("{:.2} ms", stats.quad_resolve_ms),
      FontWeight::Normal,
    ),
    ("glyph", format!("{:.2} ms", stats.glyph_ms), FontWeight::Normal),
    (
      "render cpu",
      format!("{:.2} ms", stats.render_cpu_ms),
      FontWeight::Normal,
    ),
    ("wait", format!("{:.2} ms", stats.render_acquire_ms), FontWeight::Normal),
    (
      "upload",
      format!("{:.2} ms", stats.render_upload_ms),
      FontWeight::Normal,
    ),
    (
      "encode",
      format!("{:.2} ms", stats.render_encode_ms),
      FontWeight::Normal,
    ),
    (
      "submit",
      format!("{:.2} ms", stats.render_submit_ms),
      FontWeight::Normal,
    ),
    (
      "present",
      format!("{:.2} ms", stats.render_present_ms),
      FontWeight::Normal,
    ),
    ("quads", stats.quad_count.to_string(), FontWeight::Normal),
    ("glyphs", stats.glyph_count.to_string(), FontWeight::Normal),
  ];

  for (index, (label, value, value_weight)) in rows.iter().enumerate() {
    let row_y = y + padding_y + index as f32 * row_h;
    push_raw_text(
      glyphs,
      glyph_engine,
      label,
      x + padding_x,
      row_y,
      10.0 * scale,
      FontWeight::Normal,
      Color::from_hex("#e5e7eb"),
      order + 1,
    );
    let value_size = measure_raw_text(glyph_engine, value, 10.0 * scale, *value_weight);
    push_raw_text(
      glyphs,
      glyph_engine,
      value,
      x + panel_w - padding_x - value_size.width,
      row_y,
      10.0 * scale,
      *value_weight,
      Color::from_hex("#e5e7eb"),
      order + 1,
    );
  }
}

fn measure_raw_text(
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  text: &str,
  font_size: f32,
  weight: FontWeight,
) -> Size {
  let style = TextStyle {
    font_size,
    weight,
    color: Color::new(255, 255, 255, 255),
    ..Default::default()
  };
  glyph_engine.measure_text(text, &style, f32::MAX)
}

#[allow(clippy::too_many_arguments)]
fn push_raw_text(
  glyphs: &mut Vec<GlyphCmd>,
  glyph_engine: &mut crate::app::glyph_engine::GlyphEngine,
  text: &str,
  x: f32,
  y: f32,
  font_size: f32,
  weight: FontWeight,
  color: Color,
  order: usize,
) {
  let style = TextStyle {
    font_size,
    weight,
    color,
    ..Default::default()
  };
  let mut text_glyphs = glyph_engine.rasterize_text(text, &style, f32::MAX, x, y);
  for glyph in &mut text_glyphs {
    glyph.order = order;
    glyph.clip = ClipRect::default();
  }
  glyphs.extend(text_glyphs);
}

fn apply_opacity(color: Color, opacity: f32) -> Color {
  if opacity >= 1.0 {
    return color;
  }
  let a = (color.a() as f32 * opacity.clamp(0.0, 1.0)).round() as u8;
  Color::new(color.r(), color.g(), color.b(), a)
}

fn apply_opacity_gradient(gradient: &RenderGradient, opacity: f32) -> RenderGradient {
  if opacity >= 1.0 {
    return gradient.clone();
  }
  let factor = opacity.clamp(0.0, 1.0);
  let mut gradient = gradient.clone();
  for stop in &mut gradient.stops {
    stop.color[3] *= factor;
  }
  gradient
}

/// A glass that follows its backdrop: which look it has, and how far it is on its way to it.
#[derive(Clone, Copy, Debug)]
struct GlassToneState {
  dark: bool,
  /// 0 in the light look, 1 in the dark one.
  mix: f32,
  /// When `mix` was last moved.
  at: Instant,
  /// The frame the glass was last painted in.
  frame: u64,
}

/// How long a glass takes from one look to the other.
const GLASS_TONE_TIME: Duration = Duration::from_millis(280);
/// How long after a frame the next one of a glass that is turning is painted.
const GLASS_TONE_FRAME: Duration = Duration::from_millis(8);

/// How far toward its dark look the glass `key` is in this frame, 0 to 1, with what lies behind it `lightness`
/// light (`None` when that is not known: the glass stays as it is). A glass seen for the first time has the
/// look of its backdrop at once; one whose backdrop crosses over turns to the other look in
/// [`GLASS_TONE_TIME`]. Also whether the glass is now the dark one, when it was just seen for the first time or
/// just turned.
fn glass_dark_mix(
  tones: &mut std::collections::HashMap<u64, GlassToneState>,
  key: u64,
  lightness: Option<f32>,
  dark_appearance: bool,
  now: Instant,
  frame: u64,
) -> (f32, Option<bool>) {
  let (turns_dark, turns_light) = crate::layout::glass::glass_turns(dark_appearance);
  let mut new = false;
  let tone = tones.entry(key).or_insert_with(|| {
    new = true;
    let dark = lightness.map_or(dark_appearance, |lightness| {
      lightness < (turns_dark + turns_light) * 0.5
    });
    GlassToneState {
      dark,
      mix: f32::from(u8::from(dark)),
      at: now,
      frame,
    }
  });
  let was = tone.dark;
  match lightness {
    Some(lightness) if lightness < turns_dark => tone.dark = true,
    Some(lightness) if lightness > turns_light => tone.dark = false,
    _ => {}
  }
  if tone.dark != was && tone.mix == f32::from(u8::from(was)) {
    // The turn starts now, however long ago the glass was last painted.
    tone.at = now;
  }
  let step = now.saturating_duration_since(tone.at).as_secs_f32() / GLASS_TONE_TIME.as_secs_f32();
  let target = f32::from(u8::from(tone.dark));
  tone.mix = if tone.mix < target {
    (tone.mix + step).min(target)
  } else {
    (tone.mix - step).max(target)
  };
  tone.at = now;
  tone.frame = frame;
  (tone.mix, (new || tone.dark != was).then_some(tone.dark))
}

/// The backdrop command of a glass quad, whose [`GlassCmd`](crate::layout::glass::GlassCmd) is added to
/// `glasses`: the bounds of the glass's shapes, blurred by the material's blur. One shape is the command's box
/// as it is, so that a render engine that draws no glass blurs inside that box. `None` for a glass without a
/// shape that has a size.
fn glass_backdrop(
  order: usize,
  quad: &Quad,
  surface: &crate::layout::quad::GlassQuad,
  scale: f32,
  clip: crate::layout::quad::ClipRect,
  light: [f32; 2],
  glasses: &mut Vec<crate::layout::glass::GlassCmd>,
  tone: &mut dyn FnMut(&crate::layout::backdrop::BackdropCmd, &crate::layout::glass::GlassCmd) -> f32,
) -> Option<crate::layout::backdrop::BackdropCmd> {
  use crate::layout::opacity_layer::{MAX_BLUR_RADIUS, RoundedBox, blur_sigma};
  let placed = |shape: &crate::layout::quad::GlassQuadShape| {
    let (w, h) = (shape.width * scale, shape.height * scale);
    let origin = shape
      .transform_origin
      .map(|[x, y]| [x * scale, y * scale])
      .unwrap_or([w * 0.5, h * 0.5]);
    (
      [shape.x * scale, shape.y * scale, w, h],
      scaled_radii(shape.border_radius, scale, w, h),
      shape.transform.matrix_2x2(),
      origin,
    )
  };
  let shapes: Vec<RoundedBox> = surface
    .shapes
    .iter()
    .filter(|shape| shape.width > 0.0 && shape.height > 0.0)
    .filter_map(|shape| {
      let ([x, y, w, h], radii, transform, origin) = placed(shape);
      RoundedBox::transformed(x, y, w, h, radii, transform, origin)
    })
    .collect();
  let first = surface.shapes.first()?;
  let command = |material: &crate::layout::glass::Glass| {
    crate::layout::glass::GlassCmd::new(
      material,
      &shapes,
      surface.merge * scale,
      scale,
      light,
      [first.x * scale, first.y * scale],
    )
  };
  let mut glass = command(&surface.glass);
  let [x0, y0, x1, y1] = glass.extent()?;
  let amount = surface.glass.amount.clamp(0.0, 1.0);
  let radius = (surface.glass.blur.max(0.0) * amount).min(MAX_BLUR_RADIUS);
  let mut backdrop = crate::layout::backdrop::BackdropCmd {
    // A glass reads what is behind it alone: it is in no group of backdrop blurs.
    group: None,
    order,
    x: x0,
    y: y0,
    width: x1 - x0,
    height: y1 - y0,
    radii: [0.0; 4],
    transform: [1.0, 0.0, 0.0, 1.0],
    transform_origin: [(x1 - x0) * 0.5, (y1 - y0) * 0.5],
    clip,
    // A glass that blurs nothing still reads the copy of its backdrop.
    sigma: (blur_sigma(radius) * scale).max(0.1),
    opacity: quad.opacity.clamp(0.0, 1.0),
    glass: Some(glasses.len() as u32),
    reach: glass.reach(),
    spread: glass.spread(),
  };
  if let [only] = surface.shapes.as_slice() {
    let ([x, y, w, h], radii, transform, origin) = placed(only);
    (backdrop.x, backdrop.y, backdrop.width, backdrop.height) = (x, y, w, h);
    (backdrop.radii, backdrop.transform, backdrop.transform_origin) = (radii, transform, origin);
  }
  if surface.glass.over_dark.is_some() {
    // The look follows what is behind the glass; where it is and what it reads do not.
    let dark = tone(&backdrop, &glass);
    glass = command(&surface.glass.toned(dark));
  }
  glasses.push(glass);
  Some(backdrop)
}

fn scaled_radii(border_radius: Option<BorderRadius>, scale: f32, width: f32, height: f32) -> [f32; 4] {
  let max_r = width.min(height) * 0.5;
  border_radius
    .map(|r| {
      [
        (r.top_left * scale).min(max_r),
        (r.top_right * scale).min(max_r),
        (r.bottom_right * scale).min(max_r),
        (r.bottom_left * scale).min(max_r),
      ]
    })
    .unwrap_or([0.0; 4])
}

// The geometry of one border, passed as the caller already holds it.
#[allow(clippy::too_many_arguments)]
fn push_border_rects(
  rects: &mut Vec<RectCmd>,
  order: usize,
  base_x: f32,
  base_y: f32,
  base_w: f32,
  base_h: f32,
  scale: f32,
  border_radius: Option<BorderRadius>,
  borders: ResolvedBorders,
  opacity: f32,
  transform: [f32; 4],
  transform_origin: [f32; 2],
  clip: ClipRect,
) {
  let origin_abs = [base_x + transform_origin[0], base_y + transform_origin[1]];
  let sides = [borders.top, borders.right, borders.bottom, borders.left];
  let mut used = [false; 4];

  // The sides placed alike and dashed alike are one stroke, whatever their widths and colors, so that they
  // meet in one shape and their colors mix across the corners between them.
  for side in 0..4 {
    let Some(border) = sides[side] else {
      continue;
    };
    if used[side] {
      continue;
    }

    let mut stroke = [0.0; 4];
    let mut colors = [border.color; 4];
    for other_side in side..4 {
      if let Some(other) = sides[other_side]
        && other.placement == border.placement
        && other.dash == border.dash
      {
        used[other_side] = true;
        stroke[other_side] = other.width * scale;
        colors[other_side] = other.color;
      }
    }
    let side_colors = colors
      .iter()
      .any(|color| *color != border.color)
      .then(|| colors.map(|color| apply_opacity(color, opacity)));

    push_border_rect(
      rects,
      order,
      base_x,
      base_y,
      base_w,
      base_h,
      scale,
      border_radius,
      border,
      stroke,
      side_colors,
      opacity,
      transform,
      origin_abs,
      clip,
    );
  }
}

#[allow(clippy::too_many_arguments)]
fn push_border_rect(
  rects: &mut Vec<RectCmd>,
  order: usize,
  base_x: f32,
  base_y: f32,
  base_w: f32,
  base_h: f32,
  scale: f32,
  border_radius: Option<BorderRadius>,
  border: ResolvedBorder,
  stroke: [f32; 4],
  side_colors: Option<[Color; 4]>,
  opacity: f32,
  transform: [f32; 4],
  origin_abs: [f32; 2],
  clip: ClipRect,
) {
  if stroke.iter().all(|width| *width <= 0.0) {
    return;
  }

  // A border on one side of a box with square corners at its ends is a filled band, which lands on whole
  // pixels. With a round corner there it goes round the corner and fades out, and dashed it is cut: both are
  // strokes.
  let radii = scaled_radii(border_radius, scale, base_w, base_h);
  let dashed = border.dash[0] > 0.0 && border.dash[1] > 0.0;
  if let Some(side) = single_stroke_side(stroke)
    && !dashed
    && radii[side] <= 0.0
    && radii[(side + 1) % 4] <= 0.0
  {
    push_single_side_border_rect(
      rects,
      order,
      base_x,
      base_y,
      base_w,
      base_h,
      border,
      side,
      stroke[side],
      opacity,
      transform,
      origin_abs,
      clip,
    );
    return;
  }

  let (mut x, mut y, mut w, mut h) = (base_x, base_y, base_w, base_h);
  // The radii are the box's own, and the stroke is told which of its edges they are the corners of.
  let radii_at = match border.placement {
    BorderPlacement::Outside => {
      x -= stroke[3];
      y -= stroke[0];
      w += stroke[1] + stroke[3];
      h += stroke[0] + stroke[2];
      1.0
    }
    BorderPlacement::Center => {
      x -= stroke[3] * 0.5;
      y -= stroke[0] * 0.5;
      w += (stroke[1] + stroke[3]) * 0.5;
      h += (stroke[0] + stroke[2]) * 0.5;
      0.5
    }
    BorderPlacement::Inside => 0.0,
  };

  rects.push(RectCmd {
    order,
    x,
    y,
    width: w,
    height: h,
    color: TRANSPARENT_COLOR,
    radii,
    stroke,
    stroke_color: apply_opacity(border.color, opacity),
    stroke_style: crate::layout::render_list::StrokeStyle {
      dash: border.dash.map(|length| length * scale),
      radii_at,
      side_colors,
    },
    transform,
    transform_origin: [origin_abs[0] - x, origin_abs[1] - y],
    clip,
    gradient: None,
    shadow: None,
  });
}

fn single_stroke_side(stroke: [f32; 4]) -> Option<usize> {
  let mut side = None;
  for (index, width) in stroke.iter().enumerate() {
    if *width <= 0.0 {
      continue;
    }
    if side.is_some() {
      return None;
    }
    side = Some(index);
  }
  side
}

#[allow(clippy::too_many_arguments)]
fn push_single_side_border_rect(
  rects: &mut Vec<RectCmd>,
  order: usize,
  base_x: f32,
  base_y: f32,
  base_w: f32,
  base_h: f32,
  border: ResolvedBorder,
  side: usize,
  width: f32,
  opacity: f32,
  transform: [f32; 4],
  origin_abs: [f32; 2],
  clip: ClipRect,
) {
  let (x, y, w, h) = match (side, border.placement) {
    (0, BorderPlacement::Outside) => (base_x, base_y - width, base_w, width),
    (0, BorderPlacement::Center) => (base_x, base_y - width * 0.5, base_w, width),
    (0, BorderPlacement::Inside) => (base_x, base_y, base_w, width),
    (1, BorderPlacement::Outside) => (base_x + base_w, base_y, width, base_h),
    (1, BorderPlacement::Center) => (base_x + base_w - width * 0.5, base_y, width, base_h),
    (1, BorderPlacement::Inside) => (base_x + base_w - width, base_y, width, base_h),
    (2, BorderPlacement::Outside) => (base_x, base_y + base_h, base_w, width),
    (2, BorderPlacement::Center) => (base_x, base_y + base_h - width * 0.5, base_w, width),
    (2, BorderPlacement::Inside) => (base_x, base_y + base_h - width, base_w, width),
    (3, BorderPlacement::Outside) => (base_x - width, base_y, width, base_h),
    (3, BorderPlacement::Center) => (base_x - width * 0.5, base_y, width, base_h),
    (3, BorderPlacement::Inside) => (base_x, base_y, width, base_h),
    _ => return,
  };

  rects.push(RectCmd {
    order,
    x,
    y,
    width: w,
    height: h,
    color: apply_opacity(border.color, opacity),
    radii: [0.0; 4],
    stroke: [0.0; 4],
    stroke_color: TRANSPARENT_COLOR,
    stroke_style: crate::layout::render_list::StrokeStyle::default(),
    transform,
    transform_origin: [origin_abs[0] - x, origin_abs[1] - y],
    clip,
    gradient: None,
    shadow: None,
  });
}

fn rect_intersects_clip(x: f32, y: f32, width: f32, height: f32, clip: ClipRect) -> bool {
  x < clip.x + clip.width && x + width > clip.x && y < clip.y + clip.height && y + height > clip.y
}

/// Duplicate the glyphs appended since `glyph_start` as shadow instances and
/// splice them in front so they render beneath the text within the same order.
fn append_text_shadow_glyphs(
  glyphs: &mut Vec<GlyphCmd>,
  glyph_start: usize,
  shadow: &crate::layout::text_style::TextShadow,
  scale: f32,
) {
  // Bounds the per-fragment blur loop in the glyph shaders.
  const MAX_SHADOW_SIGMA: f32 = 16.0;
  if !shadow.is_visible() || glyphs.len() == glyph_start {
    return;
  }
  let dx = shadow.offset_x * scale;
  let dy = shadow.offset_y * scale;
  // CSS blur radius equals twice the Gaussian standard deviation.
  let sigma = (shadow.blur_radius * scale * 0.5).min(MAX_SHADOW_SIGMA);
  let color = shadow.color.to_linear_f32_array();
  let shadows: Vec<GlyphCmd> = glyphs[glyph_start..]
    .iter()
    .map(|glyph| {
      let mut cmd = glyph.clone();
      cmd.x += dx;
      cmd.y += dy;
      // Keep the rotation centre at the same absolute point despite the offset.
      cmd.transform_origin = [glyph.transform_origin[0] - dx, glyph.transform_origin[1] - dy];
      cmd.color = color;
      cmd.color_glyph = false;
      cmd.sharpness = 1.0;
      cmd.shadow_sigma = sigma;
      cmd
    })
    .collect();
  glyphs.splice(glyph_start..glyph_start, shadows);
}

/// How far a glyph's ink may reach past the box its text was laid out in, in
/// physical pixels: glyphs are placed at whole pixels.
const RASTERIZATION_SLOP_PX: f32 = 1.0;

/// The clip a text's glyphs are culled by: its clip let out by
/// `RASTERIZATION_SLOP_PX` on every side. What they are drawn under is
/// [`text_glyph_clip`].
fn expand_text_clip_for_rasterization(clip: ClipRect) -> ClipRect {
  if !clip.active {
    return clip;
  }

  clip.outset(
    RASTERIZATION_SLOP_PX,
    RASTERIZATION_SLOP_PX,
    RASTERIZATION_SLOP_PX,
    RASTERIZATION_SLOP_PX,
  )
}

/// The clip the glyphs of one text are drawn under, given the clip of the
/// text and the box it was laid out in (left, top, right, bottom), both in
/// physical pixels.
///
/// A text cut to its own box (a label in a row that clips) may have its ink
/// reach a pixel past that box, from where its glyphs are placed: the clip is
/// let out by `RASTERIZATION_SLOP_PX` so that pixel is not shaved off. Not on
/// a side where the text goes on past the clip: the lines of a text input
/// scrolled under its edge, a long line in a single-line input, a text taller
/// than the parent that clips it. Its box, or its ink further than rounding
/// puts it, then reaches past the clip, which cuts the text where it is: let
/// out, it would draw the next pixel of what is cut, and the scissor's
/// rounding one more, over what is beside it: the input's border, or the page
/// past the box. Where that pixel falls follows the text's place, so a page
/// scrolled by fractions of a pixel showed it on some frames and not others.
///
/// Where the clip cuts the text, it cuts on whole pixels inside its edge. An
/// edge at a fraction of a pixel (a grid's rows under its header, at 150%)
/// falls inside a row of pixels that the scissor, rounding out, draws whole:
/// the rows' words showed in that row of the header's top edge, in and out as
/// they scrolled under it, though the header painted over them covered the
/// rest of it.
///
/// A glyph drawn through a transform is not its rect: a run with one keeps
/// the clip let out on every side.
fn text_glyph_clip(clip: ClipRect, text_box: [f32; 4], glyphs: &[GlyphCmd]) -> ClipRect {
  if !clip.active {
    return clip;
  }
  const IDENTITY: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
  // A glyph's rect holds the transparent texels the atlas keeps around it; its ink is inside them.
  let inset = crate::app::glyph_engine::GLYPH_ATLAS_PADDING as f32;
  let [mut left, mut top, mut right, mut bottom] = text_box;
  for glyph in glyphs {
    if glyph.transform != IDENTITY {
      return expand_text_clip_for_rasterization(clip);
    }
    left = left.min(glyph.x + inset);
    top = top.min(glyph.y + inset);
    right = right.max(glyph.x + glyph.width - inset);
    bottom = bottom.max(glyph.y + glyph.height - inset);
  }
  let cut = [
    left < clip.x - RASTERIZATION_SLOP_PX,
    top < clip.y - RASTERIZATION_SLOP_PX,
    right > clip.x + clip.width + RASTERIZATION_SLOP_PX,
    bottom > clip.y + clip.height + RASTERIZATION_SLOP_PX,
  ];
  let slop = |cut: bool| if cut { 0.0 } else { RASTERIZATION_SLOP_PX };
  let mut clip = clip.outset(slop(cut[0]), slop(cut[1]), slop(cut[2]), slop(cut[3]));
  // A side that cuts goes in to the next whole pixel; its rounded clips stay where they are, cutting in the shaders.
  let (mut x0, mut y0) = (clip.x, clip.y);
  let (mut x1, mut y1) = (clip.x + clip.width, clip.y + clip.height);
  if cut[0] {
    x0 = x0.ceil();
  }
  if cut[1] {
    y0 = y0.ceil();
  }
  if cut[2] {
    x1 = x1.floor();
  }
  if cut[3] {
    y1 = y1.floor();
  }
  clip.x = x0;
  clip.y = y0;
  clip.width = (x1 - x0).max(0.0);
  clip.height = (y1 - y0).max(0.0);
  clip
}

/// Draws the glyphs of one text under [`text_glyph_clip`].
fn settle_text_glyph_clip(clip: ClipRect, text_box: [f32; 4], glyphs: &mut [GlyphCmd]) {
  if !clip.active || glyphs.is_empty() {
    return;
  }
  let clip = text_glyph_clip(clip, text_box, glyphs);
  for glyph in glyphs {
    glyph.clip = clip;
  }
}

fn expand_text_clip_for_culling(clip: ClipRect) -> ClipRect {
  if !clip.active {
    return clip;
  }

  const TEXT_CULL_OVERSCAN_PX: f32 = 96.0;
  clip.outset(
    TEXT_CULL_OVERSCAN_PX,
    TEXT_CULL_OVERSCAN_PX,
    TEXT_CULL_OVERSCAN_PX,
    TEXT_CULL_OVERSCAN_PX,
  )
}

#[cfg(test)]
mod tests {
  use crate::{
    app::runtime::{
      expand_text_clip_for_culling, expand_text_clip_for_rasterization, text_glyph_clip, transformed_text_raster_scale,
    },
    layout::{quad::ClipRect, render_list::GlyphCmd},
    node::transform::Transform2D,
  };

  #[test]
  fn text_clip_expands_by_one_physical_pixel_for_glyph_rasterization() {
    let clip = ClipRect::rect(10.0, 20.0, 30.0, 40.0);

    let expanded = expand_text_clip_for_rasterization(clip);

    assert_eq!(expanded.x, 9.0);
    assert_eq!(expanded.y, 19.0);
    assert_eq!(expanded.width, 32.0);
    assert_eq!(expanded.height, 42.0);
    assert!(expanded.active);
  }

  /// A 12 px glyph rect (two transparent texels around 8 px of ink) at `x`, `y`.
  fn glyph(x: f32, y: f32) -> GlyphCmd {
    GlyphCmd {
      order: 0,
      x,
      y,
      width: 12.0,
      height: 12.0,
      color: [1.0; 4],
      atlas_min: [0.0; 2],
      atlas_max: [12.0; 2],
      transform: [1.0, 0.0, 0.0, 1.0],
      transform_origin: [0.0; 2],
      sharpness: 1.0,
      color_glyph: false,
      shadow_sigma: 0.0,
      clip: ClipRect::default(),
    }
  }

  /// A text's box well inside `clip_box`.
  const INSIDE: [f32; 4] = [20.0, 30.0, 60.0, 50.0];

  fn clip_box() -> ClipRect {
    ClipRect::rect(10.0, 20.0, 100.0, 40.0)
  }

  /// Left, top, right and bottom.
  fn edges(clip: ClipRect) -> (f32, f32, f32, f32) {
    (clip.x, clip.y, clip.x + clip.width, clip.y + clip.height)
  }

  #[test]
  fn a_text_inside_its_clip_keeps_a_pixel_for_its_glyphs_rounding() {
    // Its ink reaches a pixel past the top and the bottom: rounding, not text the clip cuts.
    let glyphs = [glyph(12.0, 17.0), glyph(40.0, 47.0)];

    assert_eq!(
      edges(text_glyph_clip(clip_box(), INSIDE, &glyphs)),
      edges(expand_text_clip_for_rasterization(clip_box()))
    );
  }

  #[test]
  fn a_text_the_clip_cuts_is_drawn_up_to_the_cut() {
    // The first line is scrolled under the top edge, the last runs past the right one.
    let glyphs = [glyph(12.0, 12.0), glyph(104.0, 40.0)];

    let clip = text_glyph_clip(clip_box(), INSIDE, &glyphs);

    assert_eq!(
      (clip.y, clip.x + clip.width),
      (20.0, 110.0),
      "cut where the text goes on"
    );
    assert_eq!((clip.x, clip.y + clip.height), (9.0, 61.0), "let out where it does not");
  }

  #[test]
  fn a_text_the_clip_cuts_at_a_fraction_of_a_pixel_is_cut_on_the_whole_pixel_inside() {
    // A row's words scrolled under the top edge of a grid's rows at 271.25: the row of pixels from 271 is the
    // header's top edge, its border's and its fill's, and holds none of them. The words run past the right edge at
    // 110.75 too, and end at 110. The sides the words do not reach past are let out.
    let edge = ClipRect::rect(10.5, 271.25, 100.25, 40.0);
    let glyphs = [glyph(12.0, 264.0), glyph(104.0, 280.0)];

    let clip = text_glyph_clip(edge, [20.0, 262.0, 60.0, 290.0], &glyphs);

    assert_eq!(edges(clip), (9.5, 272.0, 110.0, 312.25));
  }

  #[test]
  fn a_text_whose_box_goes_on_past_its_clip_is_cut_there() {
    // A line whose ink rounds just past the bottom, of a text laid out further down: the clip cuts it.
    let glyphs = [glyph(12.0, 49.0)];

    let clip = text_glyph_clip(clip_box(), [10.0, 30.0, 60.0, 90.0], &glyphs);

    assert_eq!(edges(clip), (9.0, 19.0, 111.0, 60.0));
  }

  #[test]
  fn a_transformed_text_keeps_its_clip_let_out() {
    let mut turned = glyph(12.0, 0.0);
    turned.transform = [0.0, -1.0, 1.0, 0.0];

    assert_eq!(
      edges(text_glyph_clip(clip_box(), INSIDE, &[turned])),
      edges(expand_text_clip_for_rasterization(clip_box()))
    );
  }

  #[test]
  fn inactive_text_clip_stays_inactive() {
    let clip = ClipRect::default();

    let expanded = expand_text_clip_for_rasterization(clip);

    assert!(!expanded.active);
  }

  #[test]
  fn text_cull_clip_expands_for_scroll_prewarm() {
    let clip = ClipRect::rect(10.0, 20.0, 30.0, 40.0);

    let expanded = expand_text_clip_for_culling(clip);

    assert_eq!(expanded.x, -86.0);
    assert_eq!(expanded.y, -76.0);
    assert_eq!(expanded.width, 222.0);
    assert_eq!(expanded.height, 232.0);
    assert!(expanded.active);
  }

  #[test]
  fn transformed_text_bitmap_mode_uses_moderate_minimum_raster_scale() {
    let transform = Transform2D::rotate_deg(-2.0).then(&Transform2D::scale(1.02, 1.02));

    assert_eq!(transformed_text_raster_scale(transform), 2.0);
  }

  #[cfg(feature = "devtools")]
  #[test]
  fn screenshot_glyph_encodes_linear_color_back_to_srgb() {
    use crate::{
      app::runtime::{DevtoolsScreenshotBounds, draw_screenshot_glyph},
      layout::render_list::{GlyphAtlas, GlyphCmd},
      node::color::Color,
    };

    let source = Color::new(128, 128, 128, 255);
    let glyph = GlyphCmd {
      order: 0,
      x: 0.0,
      y: 0.0,
      width: 1.0,
      height: 1.0,
      color: source.to_linear_f32_array(),
      atlas_min: [0.0, 0.0],
      atlas_max: [1.0, 1.0],
      transform: [1.0, 0.0, 0.0, 1.0],
      transform_origin: [0.0, 0.0],
      sharpness: 1.0,
      color_glyph: false,
      shadow_sigma: 0.0,
      clip: ClipRect::default(),
    };
    let atlas = GlyphAtlas {
      data: std::sync::Arc::from([255_u8, 255, 255, 255].as_slice()),
      width: 1,
      height: 1,
      version: 0,
      dirty_rects: std::sync::Arc::from([].as_slice()),
      dirty_from_version: 0,
    };
    let bounds = DevtoolsScreenshotBounds {
      x: 0,
      y: 0,
      width: 1,
      height: 1,
      window_clip: None,
    };

    let mut pixels = vec![0_u8, 0, 0, 255];
    draw_screenshot_glyph(&mut pixels, bounds, &glyph, &atlas);

    assert_eq!(&pixels, &[source.r(), source.g(), source.b(), 255]);
  }
}
