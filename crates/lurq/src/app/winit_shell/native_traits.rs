//! A window's ways with the desktop (`window::traits`), made into winit's attributes, set on the window it made,
//! and changed while it is open.

#[cfg(windows)]
use winit::platform::windows::WindowAttributesExtWindows;
use winit::window::{Window, WindowAttributes, WindowLevel};

use crate::app::window::traits::{WindowTraitChange, WindowTraits};

/// `attrs` with what of `traits` winit makes the window with.
pub(super) fn with_traits(attrs: WindowAttributes, traits: &WindowTraits) -> WindowAttributes {
  let mut attrs = attrs
    .with_transparent(traits.transparent)
    .with_visible(traits.visible)
    .with_window_level(level(traits.always_on_top));
  // A window that never takes the focus is not given it as it is first shown either; and winit shows it without
  // activating it each time it is shown again.
  if traits.no_activate {
    attrs = attrs.with_active(false);
  }
  #[cfg(windows)]
  {
    attrs = attrs.with_skip_taskbar(traits.skip_taskbar);
  }
  attrs
}

/// Whether the window is made hidden and shown once [`made`] has set what winit does not make it with: a style
/// set on a window already seen leaves its button on the taskbar.
pub(super) fn shown_once_made(traits: &WindowTraits) -> bool {
  cfg!(windows) && (traits.skip_taskbar || traits.no_activate)
}

/// Sets on the window winit made what of `traits` winit does not make it with.
pub(super) fn made(window: &Window, traits: &WindowTraits) {
  if traits.click_through {
    set_click_through(window, true);
  }
  #[cfg(windows)]
  super::window_styles::keep(window, &WindowTraits::default(), traits);
}

/// Changes the open window's ways by `change`, from `traits`; gives back its ways after.
pub(super) fn change(window: Option<&Window>, traits: WindowTraits, change: WindowTraitChange) -> WindowTraits {
  let changed = traits.changed(change);
  let Some(window) = window else {
    return changed;
  };
  match change {
    WindowTraitChange::Visible(visible) => window.set_visible(visible),
    WindowTraitChange::AlwaysOnTop(on_top) => window.set_window_level(level(on_top)),
    WindowTraitChange::ClickThrough(through) => set_click_through(window, through),
    WindowTraitChange::SkipTaskbar(_) | WindowTraitChange::NoActivate(_) => {
      #[cfg(windows)]
      {
        use winit::platform::windows::WindowExtWindows;
        // The style first: the taskbar gives a tool window no button.
        super::window_styles::keep(window, &traits, &changed);
        window.set_skip_taskbar(changed.skip_taskbar);
      }
    }
  }
  changed
}

fn level(always_on_top: bool) -> WindowLevel {
  if always_on_top {
    WindowLevel::AlwaysOnTop
  } else {
    WindowLevel::Normal
  }
}

fn set_click_through(window: &Window, through: bool) {
  if let Err(error) = window.set_cursor_hittest(!through) {
    tracing::debug!(target: "lurq::window", %error, "the window cannot let the mouse through");
    return;
  }
  // On Windows winit makes the window layered for it, and a layered window is drawn once it has its layer.
  #[cfg(windows)]
  if through {
    super::window_styles::give_layer(window);
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn an_ordinary_window_is_made_as_winit_makes_one() {
    let attrs = with_traits(WindowAttributes::default(), &WindowTraits::default());
    assert!(attrs.visible && attrs.active && !attrs.transparent);
    assert_eq!(attrs.window_level, WindowLevel::Normal);
    assert!(!shown_once_made(&WindowTraits::default()));
  }

  #[test]
  fn an_overlay_is_made_hidden_transparent_on_top_and_inactive() {
    let traits = WindowTraits {
      transparent: true,
      visible: false,
      always_on_top: true,
      no_activate: true,
      ..WindowTraits::default()
    };
    let attrs = with_traits(WindowAttributes::default(), &traits);
    assert!(!attrs.visible && !attrs.active && attrs.transparent);
    assert_eq!(attrs.window_level, WindowLevel::AlwaysOnTop);
    assert_eq!(shown_once_made(&traits), cfg!(windows));
  }
}
