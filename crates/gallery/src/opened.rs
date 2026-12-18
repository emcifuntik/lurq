//! A page is built once when it is opened. What a page measures of itself as it is laid out (how wide its
//! sections are, the size of the component on its stage, how high the panel of its playground is) is read by
//! what shows it, and the page with all that is on it is not built again for it.
//!
//! And the window around the page is not built for it, nor the side bar: the page that is open is a signal the
//! side bar's selection is, which renders the item of the page and the item of the page before, and the strip of
//! the tabs reads where its tabs are, a component of its own.
//!
//! `OPENED_PAGES=/button,/table cargo test -p gallery opened -- --nocapture` opens those pages alone.

use std::cell::{Cell, RefCell};

use lurq::{
  app::{App, Tree, events::MouseButton},
  router::Navigator,
};

use crate::{Gallery, GalleryProps, pages::PAGES};

thread_local! {
  /// The navigator of the gallery last rendered on this thread: what a test opens a page with.
  static NAVIGATOR: RefCell<Option<Navigator>> = const { RefCell::new(None) };
  /// How many times the gallery's root was rendered on this thread.
  static WINDOWS_BUILT: Cell<usize> = const { Cell::new(0) };
  /// How many times the side bar with its items was built on this thread.
  static SIDE_BARS_BUILT: Cell<usize> = const { Cell::new(0) };
}

/// The side bar was built, with an item for each page: counted for the tests of this thread.
pub fn side_bar_built() {
  SIDE_BARS_BUILT.with(|built| built.set(built.get() + 1));
}

/// The gallery's root rendered with `navigator`: counted, and the navigator kept, for the tests of this thread.
pub fn rendered_with(navigator: Navigator) {
  NAVIGATOR.with(|kept| *kept.borrow_mut() = Some(navigator));
  WINDOWS_BUILT.with(|built| built.set(built.get() + 1));
}

/// The gallery on `route` in a desktop's window, laid out. The window is high enough for the whole of a
/// playground: a test presses the tabs under its stage.
fn gallery(route: &str) -> (App, Tree) {
  let mut app = App::new();
  let mut tree = Tree::new();
  crate::pages::engine::prepare(&mut tree);
  tree.resize(1440, 1600);
  tree.mount_root::<Gallery>(
    &mut app,
    GalleryProps {
      route: route.to_owned(),
    },
  );
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  (app, tree)
}

/// Opens the page of `route` in the gallery, as a press of its name in the side bar does, and lays it out. Says
/// how many times the page was built for it.
fn open(app: &mut App, tree: &mut Tree, route: &str) -> usize {
  let before = crate::doc::pages_built();
  NAVIGATOR.with(|kept| kept.borrow().as_ref().expect("the gallery was rendered").push(route));
  // The pass that opens it, and the one after: what a page measures as it is laid out is told in the first, and
  // what loads off the UI thread (a picture decoded, a page for a preview) may come in by the second. Neither builds
  // the page again: what shows them is rendered for them.
  tree.pass_headless(app);
  tree.pass_headless(app);
  crate::doc::pages_built() - before
}

/// Every text the window says, in the order of the tree.
fn said(tree: &mut Tree) -> Vec<String> {
  let said = RefCell::new(Vec::new());
  tree.find_element(|element| {
    if let Some(text) = element.text_content().filter(|text| !text.is_empty()) {
      said.borrow_mut().push(text.to_owned());
    }
    false
  });
  said.into_inner()
}

#[test]
fn a_page_opened_after_another_is_built_once() {
  // The first page of an app measures the window for those after it.
  let (mut app, mut tree) = gallery("/button");
  let only: Option<Vec<String>> = std::env::var("OPENED_PAGES")
    .ok()
    .map(|pages| pages.split(',').map(str::to_owned).collect());
  let again: Vec<String> = PAGES
    .iter()
    .map(|page| page.path)
    .filter(|path| {
      only
        .as_ref()
        .is_none_or(|only| only.iter().any(|chosen| chosen == path))
    })
    .filter_map(|path| match open(&mut app, &mut tree, path) {
      1 => None,
      times => Some(format!("{path} was built {times} times")),
    })
    .collect();
  assert!(again.is_empty(), "{}", again.join("\n"));
}

#[test]
fn the_line_under_a_stage_says_the_size_it_measured() {
  let (mut app, mut tree) = gallery("/tokens");
  open(&mut app, &mut tree, "/button");
  let said = said(&mut tree);
  let size = said
    .iter()
    .find(|text| text.contains(" px"))
    .expect("the stage says a size");
  assert!(!size.starts_with("0 × 0 px"), "{size}");
}

#[test]
fn the_layout_tree_says_the_size_where_the_page_wrote_its_mark() {
  let (mut app, mut tree) = gallery("/tokens");
  open(&mut app, &mut tree, "/button");
  let tab = tree
    .find_element(|element| element.text_content() == Some("Layout tree"))
    .expect("the tab of the layout tree");
  let (x, y) = tab.bounds().center();
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  tree.pass_headless(&mut app);
  let said = said(&mut tree);
  let root = said
    .iter()
    .find(|text| text.starts_with("root"))
    .expect("the tree's first line");
  assert!(root.contains(" px") && !root.contains("0 × 0 px"), "{root}");
  assert!(said.iter().all(|text| !text.contains('\u{e000}')), "a mark is shown");
}

#[test]
fn a_page_opened_does_not_build_the_window_around_it() {
  let (mut app, mut tree) = gallery("/button");
  let before = WINDOWS_BUILT.with(Cell::get);
  for route in ["/link", "/table", "/button"] {
    open(&mut app, &mut tree, route);
  }
  assert_eq!(
    WINDOWS_BUILT.with(Cell::get) - before,
    0,
    "the gallery's root was rendered"
  );
}

#[test]
fn a_page_opened_does_not_build_the_side_bar() {
  let (mut app, mut tree) = gallery("/button");
  let before = SIDE_BARS_BUILT.with(Cell::get);
  for route in ["/link", "/table", "/button"] {
    open(&mut app, &mut tree, route);
  }
  assert_eq!(
    SIDE_BARS_BUILT.with(Cell::get) - before,
    0,
    "the side bar was built again"
  );
}

#[test]
fn the_strip_calls_its_tab_as_the_page_that_is_opened() {
  let (mut app, mut tree) = gallery("/button");
  // What the title bar says: the window's name and its tabs, the last of the tree.
  let title_bar = |tree: &mut Tree| -> Vec<String> {
    let said = said(tree);
    let name = said
      .iter()
      .rposition(|text| text == "lurq gallery")
      .expect("the window's name");
    said[name..].to_vec()
  };
  assert!(title_bar(&mut tree).iter().any(|text| text == "Button"));
  open(&mut app, &mut tree, "/link");
  let now = title_bar(&mut tree);
  assert!(now.iter().any(|text| text == "Link"), "{now:?}");
  assert!(now.iter().all(|text| text != "Button"), "{now:?}");
}

#[test]
fn the_count_under_a_stage_follows_what_the_component_did() {
  let (mut app, mut tree) = gallery("/tokens");
  open(&mut app, &mut tree, "/button");
  assert!(said(&mut tree).iter().any(|text| text == "× 0"), "nothing done yet");
  // The button on the stage: the first of the page that says "Save changes".
  let button = tree
    .find_element(|element| element.text_content() == Some("Save changes"))
    .expect("the button on the stage");
  let (x, y) = button.bounds().center();
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  tree.pass_headless(&mut app);
  let said = said(&mut tree);
  assert!(said.iter().any(|text| text == "× 1"), "{said:?}");
}

#[test]
fn what_a_page_shows_as_it_is_laid_out_is_said_under_its_stage() {
  // The box the Sizing page measures, and the rows the Virtualized List page builds: said by the line under the
  // stage, which reads them where the page does not.
  let (mut app, mut tree) = gallery("/tokens");
  open(&mut app, &mut tree, "/engine/sizing");
  let line = said(&mut tree)
    .into_iter()
    .find(|text| text.contains("· box "))
    .expect("the line under the stage");
  assert!(!line.contains('\u{e001}') && !line.contains("box  px"), "{line}");
  open(&mut app, &mut tree, "/engine/virtualized-list");
  let line = said(&mut tree)
    .into_iter()
    .find(|text| text.contains(" built · "))
    .expect("the line under the stage");
  assert!(!line.contains(" 0 built"), "rows are built: {line}");
}

#[test]
fn the_visibility_page_marks_its_rows_and_counts_them_as_its_list_scrolls() {
  let (mut app, mut tree) = gallery("/tokens");
  open(&mut app, &mut tree, "/engine/visibility");
  // The rows marked over the threshold, by their names, and the count under the stage.
  let marked = |tree: &mut Tree| -> (Vec<String>, String) {
    let said = said(tree);
    let rows = said
      .windows(2)
      .filter(|pair| pair[0].starts_with("Row ") && pair[1] == "over the threshold")
      .map(|pair| pair[0].clone())
      .collect();
    let line = said
      .into_iter()
      .find(|text| text.contains("rows over the threshold"))
      .expect("the line under the stage");
    (rows, line)
  };
  let (before, line) = marked(&mut tree);
  assert!(before.contains(&"Row 1".to_owned()), "{before:?}");
  assert!(line.contains(&format!("{} of 14 ", before.len())), "{line}");
  let list = tree
    .find_element(|element| element.id() == Some("visibility-list"))
    .expect("the playground's list");
  let (x, y) = list.bounds().center();
  for _ in 0..8 {
    tree.wheel(x, y, 0.0, -120.0, lurq::app::events::ScrollPhase::Scroll);
    tree.pass_headless(&mut app);
  }
  tree.pass_headless(&mut app);
  let (after, line) = marked(&mut tree);
  assert!(
    !after.contains(&"Row 1".to_owned()),
    "the first row went out of view: {after:?}"
  );
  assert!(line.contains(&format!("{} of 14 ", after.len())), "{line}");
}
