//! Whether what is being built takes the focus: how a component of `lurq::ui` told `focusable(false)` makes
//! everything it builds take none.
//!
//! A component builds its nodes inside [`focusable_scope`]. Where it was told `focusable(false)`, every node made
//! in the scope starts as `focusable(false)` is on it: none of them takes the focus, by a press, by Tab or by a
//! request, and a press anywhere on the component leaves the focus where it was. A panel the component opens (a
//! select's list, a date picker's calendar) is built in the scope too. A node of it that is told it takes the focus
//! (`focusable(true)`) takes none all the same. The one node a component builds outside its scope is one that is
//! typed in and is there for nothing else, the search row of a searchable select's list: it takes the focus while
//! the list is open and gives it back as the list closes.
//!
//! What the app handed the component as an element was built before the scope, and is as the app made it. What the
//! app builds when the component calls it (a cell of a table, the row of a list) is called inside [`app_scope`],
//! which is outside every scope.
//!
//! The scope is of the thread that builds, and of the build alone. A component mounted in a scope (`Ctx::mount`,
//! `Element::component`) remembers it, and renders in it whenever it renders, by itself too: a control's mounted
//! host takes no focus as the control it is the host of was told. What else a component builds later (the rows
//! of a virtual list, from a closure it kept) enters the scope again where it is built.

use std::cell::Cell;

thread_local! {
  static UNFOCUSABLE: Cell<bool> = const { Cell::new(false) };
}

/// Puts the scope back as it was when dropped, a panic in the build too.
struct Restore(bool);

impl Drop for Restore {
  fn drop(&mut self) {
    UNFOCUSABLE.set(self.0);
  }
}

/// What a node made now has for `focusable`: `Some(false)` in a scope that takes no focus, and `None`, the
/// node's own default, outside one.
pub(crate) fn default_focusable() -> Option<bool> {
  UNFOCUSABLE.get().then_some(false)
}

/// Runs `build`, the nodes it makes taking no focus where `focusable` is `false`. Inside a scope that takes none
/// already it takes none whatever `focusable` says: a part of a component that takes no focus takes none.
pub(crate) fn focusable_scope<T>(focusable: bool, build: impl FnOnce() -> T) -> T {
  let before = UNFOCUSABLE.get();
  let _restore = Restore(before);
  UNFOCUSABLE.set(before || !focusable);
  build()
}

/// Enters the scope [`focusable_scope`] runs its build in, until what it gives is dropped: for a render that is
/// a function's whole body, as a mounted component's is.
#[must_use = "the scope ends where this is dropped"]
pub(crate) fn enter(focusable: bool) -> impl Drop {
  let before = UNFOCUSABLE.get();
  UNFOCUSABLE.set(before || !focusable);
  Restore(before)
}

/// Whether what is built now is in a scope that takes no focus: what a component mounted now remembers.
pub(crate) fn unfocusable() -> bool {
  UNFOCUSABLE.get()
}

/// Puts the build in the scope a mounted component remembered, or outside every scope, until what it gives is
/// dropped: its render is in the scope it was mounted in, whatever is being built around it now.
#[must_use = "the scope ends where this is dropped"]
pub(crate) fn remembered(unfocusable: bool) -> impl Drop {
  let before = UNFOCUSABLE.get();
  UNFOCUSABLE.set(unfocusable);
  Restore(before)
}

/// Runs `build`, what the app builds, outside every scope: its nodes are as the app makes them.
pub(crate) fn app_scope<T>(build: impl FnOnce() -> T) -> T {
  let _restore = Restore(UNFOCUSABLE.get());
  UNFOCUSABLE.set(false);
  build()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_scope_that_takes_no_focus_holds_until_it_ends_and_the_app_is_outside_it() {
    assert_eq!(default_focusable(), None);
    focusable_scope(false, || {
      assert_eq!(default_focusable(), Some(false));
      // A part of it says it takes the focus: it does not.
      focusable_scope(true, || assert_eq!(default_focusable(), Some(false)));
      app_scope(|| {
        assert_eq!(default_focusable(), None);
        focusable_scope(false, || assert_eq!(default_focusable(), Some(false)));
        assert_eq!(default_focusable(), None);
      });
      assert_eq!(default_focusable(), Some(false));
    });
    assert_eq!(default_focusable(), None);
    focusable_scope(true, || assert_eq!(default_focusable(), None));
    {
      let _scope = enter(false);
      assert_eq!(default_focusable(), Some(false));
    }
    assert_eq!(default_focusable(), None);
    {
      let _scope = enter(false);
      let _own = remembered(false);
      assert!(!unfocusable());
    }
    {
      let _own = remembered(true);
      assert!(unfocusable());
    }
    assert!(!unfocusable());
  }
}
