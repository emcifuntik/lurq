use std::{
  os::windows::io::IntoRawHandle,
  sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
  },
};

use lurq::{
  app::component::DevtoolsInspectable,
  core::Signal,
  images::{CardFrame, CardFrames, CardSurface, ImageData, NativeImageData, card_frames_adapter},
};
use lurq_browser_engine::{Frame, FrameSink};
use windows::Win32::{
  Foundation::{HWND, POINT},
  Graphics::{
    Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    Gdi::ClientToScreen,
  },
  UI::{
    HiDpi::GetDpiForWindow,
    WindowsAndMessaging::{IsIconic, IsWindowVisible},
  },
};

/// The window's handle, and the box in it in logical pixels.
#[derive(Clone, Copy)]
pub(crate) struct ShownIn {
  /// The view that shows it: the last of them, where there are more.
  pub by: ViewId,
  pub window: isize,
  pub x: f32,
  pub y: f32,
  pub width: f32,
  pub height: f32,
  /// Whether any of it is in the window, and not scrolled away.
  pub in_view: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ViewId(u64);

impl ViewId {
  pub fn new() -> Self {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    Self(NEXT.fetch_add(1, Ordering::Relaxed))
  }
}

fn is_on_a_screen(window: isize) -> bool {
  let window = HWND(window as _);
  let mut cloaked = 0u32;
  unsafe {
    // Windows cloaks what is on another desktop.
    let _ = DwmGetWindowAttribute(
      window,
      DWMWA_CLOAKED,
      (&raw mut cloaked).cast(),
      size_of::<u32>() as u32,
    );
    IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() && cloaked == 0
  }
}

/// What lurq draws the page's frames from.
#[derive(Clone)]
pub(crate) struct Picture(pub ImageData);

impl DevtoolsInspectable for Picture {}

pub(crate) struct Sink {
  pub shown_in: Mutex<Option<ShownIn>>,
  pub frames: Mutex<Option<CardFrames>>,
  pub picture: Signal<Option<Picture>>,
}

impl Sink {
  pub fn new() -> Self {
    Self {
      shown_in: Mutex::default(),
      frames: Mutex::default(),
      picture: Signal::new(None),
    }
  }
}

impl Sink {
  pub fn is_in_a_view(&self) -> bool {
    self.shown_in.lock().unwrap().is_some()
  }
}

impl FrameSink for Sink {
  fn size(&self) -> Option<(u32, u32)> {
    let shown = (*self.shown_in.lock().unwrap())?;
    let scale = self.scale();
    let side = |length: f32| (f64::from(length) * scale).ceil() as u32;
    let is_seen = shown.in_view && shown.width > 0.0 && shown.height > 0.0 && is_on_a_screen(shown.window);
    is_seen.then(|| (side(shown.width), side(shown.height)))
  }

  fn scale(&self) -> f64 {
    let window = self.shown_in.lock().unwrap().map_or(0, |shown| shown.window);
    match unsafe { GetDpiForWindow(HWND(window as _)) } {
      0 => 1.0,
      dpi => f64::from(dpi) / 96.0,
    }
  }

  fn adapter(&self) -> Option<(u32, i32)> {
    card_frames_adapter()
  }

  fn place(&self) -> Option<(i32, i32)> {
    let ShownIn { window, x, y, .. } = (*self.shown_in.lock().unwrap())?;
    let scale = self.scale();
    let side = |length: f32| (f64::from(length) * scale).round() as i32;
    let mut at = POINT { x: side(x), y: side(y) };
    unsafe { ClientToScreen(HWND(window as _), &mut at) }
      .as_bool()
      .then_some((at.x, at.y))
  }

  fn show(&self, frame: Frame) {
    let shown = CardFrame::of(frame.texture).ready_at(frame.ready).lease(frame.lease);
    let mut frames = self.frames.lock().unwrap();
    let Some(given) = frame.textures else {
      if let Some(frames) = &*frames {
        frames.show(shown);
      }
      return;
    };
    let surfaces = given
      .textures
      .into_iter()
      .map(|handle| CardSurface::Rgba(handle.into_raw_handle() as isize))
      .collect();
    // SAFETY: the handles are of shared textures of one size and of a fence, and are given away.
    let new = unsafe { CardFrames::with_fence(surfaces, given.fence.into_raw_handle() as isize) };
    new.show(shown);
    *frames = Some(new.clone());
    drop(frames);
    let (width, height) = frame.size;
    self.picture.set(Some(Picture(
      NativeImageData::from_card_frames(width, height, new).image_data(),
    )));
  }
}
