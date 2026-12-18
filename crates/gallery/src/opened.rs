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

/// The pages that are built again as they are opened, each for what its own demo tells the page in the pass that
/// opens it. A page that is built once now leaves this list.
const BUILT_AGAIN: &[&str] = &[
  // What the component on the stage does as it is laid out is an event the playground counts: a picture loaded,
  // the page a pager is on, what came into view.
  "/picture",
  "/engine/pager",
  "/engine/visibility",
  // The page says what its demo measured or loaded: the size of a box, the rows a list shows, a picture decoded.
  "/engine/sizing",
  "/engine/virtualized-list",
  "/engine/backgrounds",
  // The router of the demo gives the page a context of its own.
  "/engine/router",
];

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
  // The pass that opens it: what a page measures as it is laid out is told in this pass, and builds what reads it
  // in this pass.
  tree.pass_headless(app);
  let built = crate::doc::pages_built() - before;
  // What loads off the UI thread (a picture, a page for a preview) is not the opening: it may come in here.
  tree.pass_headless(app);
  built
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
    .filter(|path| !BUILT_AGAIN.contains(path))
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
