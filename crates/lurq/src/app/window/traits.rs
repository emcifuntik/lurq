//! What a window is to the desktop beside its size and its title: whether it is seen, kept over the others, shown
//! on the taskbar, given the focus, given the mouse, and whether what is under it shows where the app draws
//! nothing. The app says it as the window is made (`WinitWindow::with_*`, `WindowOptions`) and changes it while
//! the window is open (`WindowHandle::set_*`); the shell keeps what it last said.

/// A window's ways with the desktop, as the shell makes it and keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowTraits {
  /// What the app leaves undrawn shows what is under the window. Said only as the window is made.
  pub(crate) transparent: bool,
  /// The window is seen.
  pub(crate) visible: bool,
  /// The window is kept over the other windows of the desktop, those of other apps among them.
  pub(crate) always_on_top: bool,
  /// The window has no button on the taskbar and is not among the windows Alt+Tab goes through.
  pub(crate) skip_taskbar: bool,
  /// The window is never made the active one: shown, or pressed, it leaves the focus where it was.
  pub(crate) no_activate: bool,
  /// The mouse goes through the window to what is under it.
  pub(crate) click_through: bool,
}

impl Default for WindowTraits {
  fn default() -> Self {
    Self {
      transparent: false,
      visible: true,
      always_on_top: false,
      skip_taskbar: false,
      no_activate: false,
      click_through: false,
    }
  }
}

/// A change the app asks of an open window's ways; see [`WindowTraits`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowTraitChange {
  Visible(bool),
  AlwaysOnTop(bool),
  SkipTaskbar(bool),
  NoActivate(bool),
  ClickThrough(bool),
}

impl WindowTraits {
  /// The ways after `change`.
  pub(crate) fn changed(mut self, change: WindowTraitChange) -> Self {
    match change {
      WindowTraitChange::Visible(visible) => self.visible = visible,
      WindowTraitChange::AlwaysOnTop(on_top) => self.always_on_top = on_top,
      WindowTraitChange::SkipTaskbar(skip) => self.skip_taskbar = skip,
      WindowTraitChange::NoActivate(no_activate) => self.no_activate = no_activate,
      WindowTraitChange::ClickThrough(through) => self.click_through = through,
    }
    self
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_window_is_seen_and_ordinary_unless_told() {
    let traits = WindowTraits::default();
    assert!(traits.visible);
    assert!(!traits.transparent && !traits.always_on_top && !traits.skip_taskbar);
    assert!(!traits.no_activate && !traits.click_through);
  }

  #[test]
  fn a_change_changes_its_way_alone() {
    let traits = WindowTraits::default()
      .changed(WindowTraitChange::Visible(false))
      .changed(WindowTraitChange::ClickThrough(true));
    assert_eq!(
      traits,
      WindowTraits {
        visible: false,
        click_through: true,
        ..WindowTraits::default()
      }
    );
  }
}
