//! A window past every monitor, for a tree to be driven in.
#![allow(dead_code)]

use std::{
  cell::RefCell,
  num::NonZeroIsize,
  time::{Duration, Instant},
};

use lurq::{
  app::{App, Tree, events::MouseButton},
  raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
  },
};
use windows::{
  Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
    UI::WindowsAndMessaging::{
      CreateWindowExW, DestroyWindow, SW_SHOWNOACTIVATE, ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    },
  },
  core::w,
};

/// Past every monitor, and never with the focus.
pub struct Away(pub HWND);

impl Away {
  pub fn new() -> Self {
    let styles = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let window = unsafe {
      CreateWindowExW(
        styles,
        w!("STATIC"),
        None,
        WS_POPUP,
        30000,
        30000,
        1280,
        760,
        None,
        None,
        None,
        None,
      )
    };
    let window = Self(window.unwrap());
    let _ = unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
    window
  }

  pub fn cloak(&self, cloak: bool) {
    let cloak = i32::from(cloak);
    unsafe { DwmSetWindowAttribute(self.0, DWMWA_CLOAK, (&raw const cloak).cast(), 4) }.unwrap();
  }
}

impl Drop for Away {
  fn drop(&mut self) {
    let _ = unsafe { DestroyWindow(self.0) };
  }
}

impl HasWindowHandle for Away {
  fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
    let handle = Win32WindowHandle::new(NonZeroIsize::new(self.0.0 as isize).unwrap());
    // SAFETY: the window lives as long as this.
    Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
  }
}

impl HasDisplayHandle for Away {
  fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
    Ok(DisplayHandle::windows())
  }
}

pub struct Stage {
  pub app: App,
  pub tree: Tree,
  pub window: Away,
}

impl Stage {
  pub fn new(app: App, mut tree: Tree) -> Self {
    tree.resize(1280, 760);
    Self {
      app,
      tree,
      window: Away::new(),
    }
  }

  pub fn pass(&mut self) {
    self.tree.pass(&mut self.app, &self.window);
  }

  pub fn until<T>(&mut self, what: &str, is: impl Fn(&mut Self) -> Option<T>) -> T {
    let from = Instant::now();
    loop {
      self.pass();
      if let Some(is) = is(self) {
        return is;
      }
      if from.elapsed() > Duration::from_secs(10) {
        panic!("not so in time: {what}; shown: {:?}", self.texts());
      }
      std::thread::sleep(Duration::from_millis(20));
    }
  }

  pub fn press(&mut self, x: f32, y: f32, button: MouseButton) {
    self.tree.mouse_move(x, y);
    self.tree.mouse_down(x, y, button);
    self.tree.mouse_up(x, y, button);
  }

  /// The middle of what says this, where it is drawn.
  pub fn says(&mut self, text: &str) -> Option<(f32, f32)> {
    let found = self.tree.find_element(|element| element.text_content() == Some(text))?;
    let at = found.bounds();
    (at.width > 0.0 && at.height > 0.0).then_some((at.x + at.width / 2.0, at.y + at.height / 2.0))
  }

  /// All that is said, for a test that fails.
  pub fn texts(&mut self) -> Vec<String> {
    let all = RefCell::new(Vec::new());
    self.tree.find_element(|element| {
      all.borrow_mut().extend(element.text_content().map(str::to_owned));
      false
    });
    all.into_inner()
  }

  /// Waits for it to stand still, for what opens comes with a motion, and presses it.
  pub fn press_what_says(&mut self, text: &str) {
    let still = |stage: &mut Self| {
      let first = stage.says(text)?;
      std::thread::sleep(Duration::from_millis(60));
      stage.pass();
      (stage.says(text) == Some(first)).then_some(first)
    };
    let (x, y) = self.until(text, still);
    self.press(x, y, MouseButton::Left);
  }

  pub fn key(&mut self, name: &str) {
    self.tree.key_down(name.into(), name.into(), false, false, false);
    self.tree.key_up(name.into(), name.into(), false, false, false);
  }
}
