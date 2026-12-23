//! What the shell asks of Android, where winit has no word for it: the activity, whether its window has a surface,
//! and the insets of the system's bars and of the keyboard.

use std::sync::{
  Mutex,
  atomic::{AtomicBool, Ordering},
};

use winit::platform::android::activity::InsetType;

use super::AndroidApp;
use crate::app::window::SafeAreaInsets;

static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);
/// Android takes the window's surface while the app is in the background; nothing is drawn then.
static HAS_SURFACE: AtomicBool = AtomicBool::new(false);

pub(super) fn set_app(app: AndroidApp) {
  *APP.lock().unwrap() = Some(app);
}

/// The activity the app runs in, as `android_main` was given it.
pub(super) fn app() -> Option<AndroidApp> {
  APP.lock().unwrap().clone()
}

pub(super) fn set_has_surface(has: bool) {
  HAS_SURFACE.store(has, Ordering::Release);
}

pub(super) fn has_surface() -> bool {
  HAS_SURFACE.load(Ordering::Acquire)
}

/// The insets in logical pixels.
pub(super) fn safe_area(scale: f64) -> SafeAreaInsets {
  let Some(app) = app() else {
    return SafeAreaInsets::default();
  };
  let inset = |kind| app.window_insets(kind).unwrap_or_default();
  let (bars, cutout, ime) = (
    inset(InsetType::SystemBars),
    inset(InsetType::DisplayCutout),
    inset(InsetType::Ime),
  );
  let logical = |pixels: i32| (f64::from(pixels.max(0)) / scale) as f32;
  let bottom = logical(bars.bottom.max(cutout.bottom));
  let keyboard = (logical(ime.bottom) - bottom).max(0.0);
  SafeAreaInsets {
    top: logical(bars.top.max(cutout.top)),
    right: logical(bars.right.max(cutout.right)),
    bottom: bottom + keyboard,
    left: logical(bars.left.max(cutout.left)),
    keyboard,
  }
}
