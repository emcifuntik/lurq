//! A transparent window: its frame is cleared to nothing, whatever its root's background, and its engine is told
//! it presents with alpha. A secondary window is made with the ways its options say, and the handle its build
//! takes changes them.

use std::{cell::RefCell, rc::Rc};

use raw_window_handle::{DisplayHandle, WindowHandle};

use super::Tree;
use crate::{
  app::{
    App, WindowOptions,
    capture_test_engine::TestSurface,
    render_engine::RenderEngine,
    window::{
      WindowCommand,
      traits::{WindowTraitChange, WindowTraits},
    },
  },
  components::{Column, Text},
  layout::render_list::RenderList,
  node::color::Color,
};

/// What the engine was told: whether the window is transparent, and each frame's clear colour.
#[derive(Default)]
struct Told {
  transparent: RefCell<Vec<bool>>,
  clears: RefCell<Vec<Color>>,
  /// Whether the surface takes alpha, once a frame made it; `None` for a surface that takes it.
  opaque_surface: bool,
}

struct Engine(Rc<Told>);

impl RenderEngine for Engine {
  fn resize(&mut self, _width: u32, _height: u32) {}

  fn set_transparent(&mut self, transparent: bool) {
    self.0.transparent.borrow_mut().push(transparent);
  }

  fn render(&mut self, list: &RenderList, _window: WindowHandle<'_>, _display: DisplayHandle<'_>) -> bool {
    self.0.clears.borrow_mut().push(list.clear_color);
    true
  }

  fn presents_alpha(&self) -> Option<bool> {
    if self.0.clears.borrow().is_empty() {
      None
    } else {
      Some(!self.0.opaque_surface)
    }
  }
}

fn drawn(transparent: bool, root: impl Into<crate::node::Element>) -> Rc<Told> {
  let told = Rc::new(Told::default());
  let mut tree = Tree::new();
  tree.render_engine = Some(Box::new(Engine(told.clone())));
  tree.window().set_transparent(transparent);
  tree.resize(200, 100);
  tree.set_root(root);
  assert!(tree.pass(&mut App::new(), &TestSurface).rendered);
  told
}

#[test]
fn a_transparent_window_is_cleared_to_nothing_where_its_root_has_no_background() {
  let told = drawn(true, Text::new("abc"));
  assert_eq!(
    *told.transparent.borrow(),
    [true],
    "the engine is told before the frame"
  );
  assert_eq!(*told.clears.borrow(), [Color::new(0, 0, 0, 0)]);
}

#[test]
fn a_transparent_window_whose_root_has_a_background_is_cleared_to_nothing_all_the_same() {
  // The root's rect paints its background, with its rounded corners and its alpha: a clear in its colour would
  // fill the corners, and add its alpha under the rect's own.
  let told = drawn(
    true,
    Column::new()
      .background(Color::new(10, 20, 30, 128))
      .corner_radius(16.0),
  );
  assert_eq!(*told.clears.borrow(), [Color::new(0, 0, 0, 0)]);
}

#[test]
fn a_transparent_window_whose_surface_takes_no_alpha_is_drawn_again_on_its_page() {
  let page = Color::new(10, 20, 30, 255);
  let told = Rc::new(Told {
    opaque_surface: true,
    ..Told::default()
  });
  let mut tree = Tree::new();
  tree.render_engine = Some(Box::new(Engine(told.clone())));
  tree.window().set_transparent(true);
  tree.resize(200, 100);
  tree.set_root(Column::new().background(page).corner_radius(16.0));
  let mut app = App::new();
  assert!(tree.pass(&mut app, &TestSurface).rendered);
  // Its first frame made the surface, which takes no alpha: a clear of nothing would show black.
  assert!(tree.pass(&mut app, &TestSurface).rendered, "it is drawn again");
  assert_eq!(*told.clears.borrow(), [Color::new(0, 0, 0, 0), page]);
}

#[test]
fn an_opaque_window_is_cleared_to_the_theme_background() {
  let told = drawn(false, Text::new("abc"));
  assert_eq!(*told.transparent.borrow(), [false]);
  let background = App::new().theme().palette().background;
  assert_eq!(*told.clears.borrow(), [background]);
}

#[test]
fn a_secondary_window_is_made_with_the_ways_its_options_say() {
  let mut app = App::new();
  let mut tree = Tree::new();
  let kept = std::sync::Arc::new(std::sync::Mutex::new(None));
  {
    let kept = kept.clone();
    app.window_opener().open_with(
      WindowOptions::new("Badge", 120, 40)
        .undecorated()
        .position(10, 20)
        .transparent()
        .hidden()
        .skip_taskbar()
        .no_activate()
        .click_through(),
      move |_, tree| {
        tree.set_root(Text::new("UA"));
        *kept.lock().unwrap() = Some(tree.window().handle());
      },
    );
  }
  assert!(tree.apply_secondary_window_requests(&mut app));
  let secondary = tree.secondary_window(0).unwrap();
  assert_eq!(
    secondary.traits(),
    WindowTraits {
      transparent: true,
      visible: false,
      always_on_top: false,
      skip_taskbar: true,
      no_activate: true,
      click_through: true,
    }
  );
  assert_eq!(secondary.position(), Some((10, 20)));
  assert!(secondary.tree().window().transparent(), "its tree clears to nothing");

  // The handle the build kept shows the window; it has no native handle until the shell makes the window.
  let handle = kept.lock().unwrap().take().expect("the build kept its window's handle");
  assert_eq!(handle.raw_window_handle(), None);
  handle.set_visible(true);
  handle.set_always_on_top(true);
  assert_eq!(
    secondary.tree().window().take_shell_commands(),
    [
      WindowCommand::SetTrait(WindowTraitChange::Visible(true)),
      WindowCommand::SetTrait(WindowTraitChange::AlwaysOnTop(true)),
    ]
  );
}
