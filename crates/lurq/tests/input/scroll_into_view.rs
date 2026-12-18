//! Scrolling an element into view on request: `ElementHandle::scroll_into_view`, `Ctx::scroll_into_view`, and the
//! reveal that follows a focus request (`Ctx::focus`, `ElementHandle::focus`). A pointer click focuses without
//! scrolling. Tab is covered by `tab_order::scroll_into_view`.

use std::sync::Arc;

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Button, Column, Rect, RevealOnFocus, Row, ScrollHorizontal, ScrollVertical, TextInput},
  core::{ElementRect, ElementRef, Signal},
  node::Element,
};

const ITEM: f32 = 40.0;
const VIEW: f32 = 100.0;

fn button(index: usize) -> Button {
  Button::new(&format!("Item {index}"))
    .id(format!("item-{index}"))
    .size(ITEM, ITEM)
    .tab_index(0)
}

fn items(target: Option<&ElementRef>) -> Column {
  let mut column = Column::new();
  for index in 0..10 {
    let mut item = button(index);
    if index == 7
      && let Some(target) = target
    {
      item = item.ref_element(target.clone());
    }
    column = column.child(item);
  }
  column
}

fn headless(root: impl Into<Element>) -> Tree {
  let mut tree = Tree::new();
  tree.set_root(root);
  tree.pass_headless(&mut App::new());
  tree
}

fn bounds(tree: &mut Tree, id: &str) -> ElementRect {
  tree
    .get_element_by_id_mut(id)
    .and_then(|element| element.bounds())
    .unwrap_or_else(|| panic!("#{id} should be laid out"))
}

fn assert_within(rect: ElementRect, start: f32, end: f32, label: &str) {
  assert!(
    rect.y >= start - 0.5 && rect.y + rect.height <= end + 0.5,
    "{label}: [{}..{}] is outside [{start}..{end}]",
    rect.y,
    rect.y + rect.height
  );
}

#[test]
fn element_handle_scrolls_an_element_deep_in_a_scroll_view_into_view() {
  let mut tree = headless(ScrollVertical::new(items(None)).height(VIEW));

  tree
    .get_element_by_id_mut("item-7")
    .expect("item-7 exists")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());

  // Nearest: item 7 ([280..320]) ends at the viewport bottom.
  let rect = bounds(&mut tree, "item-7");
  assert!((rect.y - 60.0).abs() < 0.5, "item-7 top = {}", rect.y);
}

#[test]
fn scroll_into_view_leaves_a_visible_element_in_place() {
  let mut tree = headless(ScrollVertical::new(items(None)).height(VIEW));

  tree
    .get_element_by_id_mut("item-1")
    .expect("item-1 exists")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());

  assert_eq!(bounds(&mut tree, "item-0").y, 0.0);
}

#[test]
fn scroll_into_view_scrolls_nested_containers_innermost_first() {
  let inner = ScrollVertical::new(items(None)).id("inner").height(VIEW);
  let content = Column::new()
    .child(Rect::new(ITEM, 300.0))
    .child(inner)
    .child(Rect::new(ITEM, 300.0));
  let mut tree = headless(ScrollVertical::new(content).height(200.0));

  tree
    .get_element_by_id_mut("item-7")
    .expect("item-7 exists")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());

  let inner = bounds(&mut tree, "inner");
  assert_within(inner, 0.0, 200.0, "inner scroll view in the outer viewport");
  let item = bounds(&mut tree, "item-7");
  assert_within(item, inner.y, inner.y + VIEW, "item-7 in the inner viewport");
  assert_within(item, 0.0, 200.0, "item-7 in the outer viewport");
}

#[test]
fn scroll_into_view_scrolls_horizontally_in_a_horizontal_container() {
  let mut row = Row::new();
  for index in 0..10 {
    row = row.child(button(index));
  }
  let mut tree = headless(ScrollHorizontal::new(row).width(VIEW));

  tree
    .get_element_by_id_mut("item-7")
    .expect("item-7 exists")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());

  let rect = bounds(&mut tree, "item-7");
  assert!((rect.x - 60.0).abs() < 0.5, "item-7 left = {}", rect.x);
}

#[derive(Clone, Copy, Debug, PartialEq, lurq::DevtoolsInspectable)]
enum Request {
  None,
  Scroll,
  Focus,
}

struct RequestState {
  target: ElementRef,
  request: Signal<Request>,
}

#[derive(Clone, lurq::DevtoolsInspectable)]
struct RequestProps(#[devtools_ignore] Arc<RequestState>);

impl PartialEq for RequestProps {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

/// A scroll view whose item 7 carries `target`; render issues the request
/// held by the signal.
struct RequestingList;

impl Component for RequestingList {
  type Props = RequestProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let state = ctx.props::<Self::Props>().0.clone();
    match state.request.get() {
      Request::None => {}
      Request::Scroll => ctx.scroll_into_view(&state.target),
      Request::Focus => ctx.focus(&state.target),
    }
    ScrollVertical::new(items(Some(&state.target))).height(VIEW)
  }
}

fn mount_requesting_list() -> (Tree, Arc<RequestState>) {
  let state = Arc::new(RequestState {
    target: ElementRef::new(),
    request: Signal::new(Request::None),
  });
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.mount_root::<RequestingList>(&mut app, RequestProps(state.clone()));
  tree.pass_headless(&mut app);
  (tree, state)
}

#[test]
fn ctx_scroll_into_view_reveals_the_element_in_the_next_frame() {
  let (mut tree, state) = mount_requesting_list();
  assert_eq!(bounds(&mut tree, "item-0").y, 0.0);

  state.request.set(Request::Scroll);
  tree.pass_headless(&mut App::new());

  let rect = bounds(&mut tree, "item-7");
  assert!((rect.y - 60.0).abs() < 0.5, "item-7 top = {}", rect.y);
}

struct TwoState {
  first: ElementRef,
  second: ElementRef,
  ask: Signal<bool>,
}

#[derive(Clone, lurq::DevtoolsInspectable)]
struct TwoProps(#[devtools_ignore] Arc<TwoState>);

impl PartialEq for TwoProps {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

/// Two scroll views side by side, the eighth item of each carrying a ref: a render asks for both.
struct TwoLists;

impl Component for TwoLists {
  type Props = TwoProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let state = ctx.props::<Self::Props>().0.clone();
    if state.ask.get() {
      ctx.scroll_into_view(&state.first);
      ctx.scroll_into_view(&state.second);
    }
    let list = |name: &str, target: &ElementRef| {
      let mut column = Column::new();
      for index in 0..10 {
        let mut item = Button::new(&format!("{name} {index}"))
          .id(format!("{name}-{index}"))
          .size(ITEM, ITEM)
          .tab_index(0);
        if index == 7 {
          item = item.ref_element(target.clone());
        }
        column = column.child(item);
      }
      ScrollVertical::new(column).height(VIEW)
    };
    Row::new()
      .child(list("a", &state.first))
      .child(list("b", &state.second))
  }
}

#[test]
fn two_elements_asked_for_in_one_pass_are_both_scrolled_into_view() {
  // Two parts of a window, each asking for its own: a side bar for its selected item, a strip of tabs for its tab.
  let state = Arc::new(TwoState {
    first: ElementRef::new(),
    second: ElementRef::new(),
    ask: Signal::new(false),
  });
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.mount_root::<TwoLists>(&mut app, TwoProps(state.clone()));
  tree.pass_headless(&mut app);
  assert_eq!(bounds(&mut tree, "a-0").y, 0.0);
  assert_eq!(bounds(&mut tree, "b-0").y, 0.0);

  state.ask.set(true);
  tree.pass_headless(&mut app);

  for id in ["a-7", "b-7"] {
    let rect = bounds(&mut tree, id);
    assert!((rect.y - 60.0).abs() < 0.5, "{id} top = {}", rect.y);
  }
}

#[test]
fn ctx_focus_scrolls_the_focused_element_into_view() {
  let (mut tree, state) = mount_requesting_list();

  state.request.set(Request::Focus);
  tree.pass_headless(&mut App::new());

  assert!(state.target.focused());
  let rect = bounds(&mut tree, "item-7");
  assert!((rect.y - 60.0).abs() < 0.5, "item-7 top = {}", rect.y);
}

#[test]
fn element_handle_focus_scrolls_the_focused_element_into_view() {
  let mut tree = headless(ScrollVertical::new(items(None)).height(VIEW));

  tree.get_element_by_id_mut("item-7").expect("item-7 exists").focus();
  tree.pass_headless(&mut App::new());

  let rect = bounds(&mut tree, "item-7");
  assert!((rect.y - 60.0).abs() < 0.5, "item-7 top = {}", rect.y);
}

#[test]
fn clicking_a_partly_visible_element_focuses_it_without_scrolling() {
  let mut tree = headless(ScrollVertical::new(items(None)).height(VIEW));

  // Item 2 spans [80..120]: only its top half is in the viewport.
  crate::support::pointer_click(&mut tree, 20.0, 90.0, MouseButton::Left);
  tree.pass_headless(&mut App::new());

  let focused = tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some("item-2"));
  assert_eq!(bounds(&mut tree, "item-0").y, 0.0);
}

#[test]
fn what_sticks_beside_an_element_takes_no_room_from_it_and_what_sticks_over_it_does() {
  use lurq::layout::layout_kind::Sticky;
  // A page of items, and beside them a list that sticks to the top, taller than the view's top half.
  let page = |over: bool| {
    let mut column = Column::new().width(120.0);
    for index in 0..20 {
      column = column.child(button(index).width(120.0));
    }
    let stuck = Rect::new(if over { 120.0 } else { 80.0 }, 70.0).sticky(Sticky::top(0.0));
    if over {
      // Over the items: the same column, its first child sticking.
      ScrollVertical::new(Column::new().child(stuck).child(column)).height(VIEW)
    } else {
      ScrollVertical::new(
        Row::new()
          .align_items(lurq::layout::Alignment::Start)
          .child(column)
          .child(stuck),
      )
      .height(VIEW)
    }
  };

  // Beside: scrolled by 80, item 3 is at 40, in view under the band the list covers at its side, and stays.
  let mut tree = headless(page(false));
  tree.scroll(10.0, 10.0, 0.0, -80.0, lurq::app::events::ScrollPhase::Scroll);
  tree.pass_headless(&mut App::new());
  assert_eq!(bounds(&mut tree, "item-3").y, 40.0);
  tree.get_element_by_id_mut("item-3").expect("item-3").scroll_into_view();
  tree.pass_headless(&mut App::new());
  assert_eq!(
    bounds(&mut tree, "item-3").y,
    40.0,
    "an item beside the list is not moved for it"
  );

  // Over: the band sticks across the items, and an item under it is brought out from under it.
  let mut tree = headless(page(true));
  tree.get_element_by_id_mut("item-0").expect("item-0").scroll_into_view();
  tree.pass_headless(&mut App::new());
  let rect = bounds(&mut tree, "item-0");
  assert!(
    rect.y >= 70.0 - 0.5,
    "an item under what sticks over it is shown clear of it: {}",
    rect.y
  );
}

/// A page that asks for one of its items at the start of the view, once `ask` is set.
struct StartPage;

#[derive(Clone, lurq::DevtoolsInspectable)]
struct StartProps {
  #[devtools_ignore]
  target: ElementRef,
  #[devtools_ignore]
  ask: Signal<Option<usize>>,
}

impl PartialEq for StartProps {
  fn eq(&self, _: &Self) -> bool {
    true
  }
}

impl Component for StartPage {
  type Props = StartProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let props = ctx.props::<StartProps>().clone();
    let asked = props.ask.get();
    if asked.is_some() {
      ctx.scroll_into_view_start(&props.target);
    }
    let mut column = Column::new();
    for index in 0..10 {
      let mut item = button(index);
      if Some(index) == asked {
        item = item.ref_element(props.target.clone());
      }
      column = column.child(item);
    }
    ScrollVertical::new(column).height(VIEW)
  }
}

#[test]
fn ctx_scroll_into_view_start_brings_the_top_of_an_element_to_the_top_of_the_view() {
  let mut app = App::new();
  let mut tree = Tree::new();
  let ask = Signal::new(None);
  tree.mount_root::<StartPage>(
    &mut app,
    StartProps {
      target: ElementRef::new(),
      ask: ask.clone(),
    },
  );
  tree.pass_headless(&mut app);

  // An element below the view: its top comes to the top, where nearest would bring its end to the bottom.
  ask.set(Some(4));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(
    (bounds(&mut tree, "item-4").y).abs() < 0.5,
    "item-4 top = {}",
    bounds(&mut tree, "item-4").y
  );

  // An element already in view moves to the top too.
  ask.set(Some(5));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(
    (bounds(&mut tree, "item-5").y).abs() < 0.5,
    "item-5 top = {}",
    bounds(&mut tree, "item-5").y
  );

  // Near the end of what scrolls it goes as far as the content lets it: the last item ends at the view's end.
  ask.set(Some(9));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  let last = bounds(&mut tree, "item-9");
  assert!(
    (last.y + last.height - VIEW).abs() < 0.5,
    "item-9 end = {}",
    last.y + last.height
  );

  // And back up, above the view.
  ask.set(Some(1));
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(
    (bounds(&mut tree, "item-1").y).abs() < 0.5,
    "item-1 top = {}",
    bounds(&mut tree, "item-1").y
  );
}

#[test]
fn what_the_on_screen_keyboard_covers_is_not_in_view() {
  // A page as high as the window (600), its list going on under where the keyboard comes up and past the window.
  let mut column = Column::new();
  for index in 0..40 {
    column = column.child(button(index));
  }
  let mut tree = headless(ScrollVertical::new(column).height(600.0));
  // Item 13 ([520..560]) is in view with no keyboard: a request leaves it where it is.
  tree
    .get_element_by_id_mut("item-13")
    .expect("item-13")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());
  assert_within(bounds(&mut tree, "item-13"), 520.0, 560.0, "no keyboard");

  // A keyboard of 300 over a bottom safe area of 34: the item rises over its top, at 300.
  tree.window().set_safe_area(lurq::app::window::SafeAreaInsets {
    bottom: 300.0,
    keyboard: 266.0,
    ..Default::default()
  });
  tree
    .get_element_by_id_mut("item-13")
    .expect("item-13")
    .scroll_into_view();
  tree.pass_headless(&mut App::new());
  assert_within(bounds(&mut tree, "item-13"), 260.0, 300.0, "over the keyboard");
}

/// A column of 40 above, an element 300 high that takes the focus, and 40 under it, in a view of 100 scrolled to
/// `offset`: where the tall element's top is in the view after it is focused.
fn tall_top_after_focus(offset: f32) -> f32 {
  use lurq::layout::layout_kind::ScrollState;
  let state = ScrollState::new();
  let mut tree = Tree::new();
  tree.set_root(
    ScrollVertical::new(
      Column::new()
        .child(Rect::new(40.0, 40.0))
        .child(Rect::new(40.0, 300.0).id("tall").focusable(true))
        .child(Rect::new(40.0, 40.0)),
    )
    .with_scroll_state(state.clone())
    .height(VIEW),
  );
  tree.pass_headless(&mut App::new());
  state.set_scroll(0.0, offset);
  tree.pass_headless(&mut App::new());
  tree.get_element_by_id_mut("tall").expect("the tall element").focus();
  tree.pass_headless(&mut App::new());
  tree.pass_headless(&mut App::new());
  bounds(&mut tree, "tall").y
}

#[test]
fn focusing_an_element_taller_than_the_view_that_covers_it_moves_nothing() {
  // The tall element spans [40..340]; scrolled to 150 the view is [150..250], inside it (#272).
  assert!((tall_top_after_focus(150.0) - -110.0).abs() < 0.5);
}

#[test]
fn an_element_taller_than_the_view_partly_in_it_is_brought_in_by_its_edge_in_view() {
  // Its top in the view (the view at 0, [0..100]): its top to the view's top.
  assert!((tall_top_after_focus(0.0) - 0.0).abs() < 0.5);
  // Its end in the view (at 280, [280..380], the element ending at 340): its end to the view's end.
  let top = tall_top_after_focus(280.0);
  assert!((top + 300.0 - VIEW).abs() < 0.5, "its end at the view's end: top {top}");
}

/// A page 600 high that scrolls: a title of 160, a text input 3000 high (`tall`), a small one under it (`small`,
/// at 3160) and 600 more under that. `adjust` sets each input.
fn page_of_inputs(adjust: impl Fn(TextInput) -> TextInput) -> Tree {
  let input = |id: &str, height: f32| {
    adjust(
      TextInput::new(Signal::new("words".to_owned()))
        .multiline()
        .id(id)
        .size(300.0, height),
    )
  };
  headless(
    ScrollVertical::new(
      Column::new()
        .child(Rect::new(300.0, 160.0).id("title"))
        .child(input("tall", 3000.0))
        .child(input("small", 40.0))
        .child(Rect::new(300.0, 600.0)),
    )
    .height(600.0),
  )
}

/// Where the title's top is after `id` is given the focus as an app gives it.
fn title_top_after_focus(tree: &mut Tree, id: &str) -> f32 {
  tree.get_element_by_id_mut(id).expect("the input").focus();
  tree.pass_headless(&mut App::new());
  tree.pass_headless(&mut App::new());
  let focused = tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some(id));
  bounds(tree, "title").y
}

#[test]
fn a_text_input_that_takes_the_focus_moves_no_scroll() {
  // Issue #313: an input taller than its page, its start in view, was scrolled to the page's top as it took the
  // focus, and every line a person was reading moved up by the height of the title.
  let mut tree = page_of_inputs(|input| input);
  assert_eq!(title_top_after_focus(&mut tree, "tall"), 0.0);
  // One that fits the page and is out of view stays there too: where there is no on-screen keyboard, the app
  // scrolls to it where it wants it shown.
  assert_eq!(title_top_after_focus(&mut tree, "small"), 0.0);
}

#[test]
fn a_text_input_set_to_be_revealed_is_scrolled_into_view_as_it_takes_the_focus() {
  let mut tree = page_of_inputs(|input| input.reveal_on_focus(RevealOnFocus::Always));
  // Its box, by the rule of any element: one taller than the view comes in by its edge that is in view.
  assert!((title_top_after_focus(&mut tree, "tall") - -160.0).abs() < 0.5);
  // The small one, at 3160, ends at the view's end.
  let top = title_top_after_focus(&mut tree, "small");
  assert!((top - -2600.0).abs() < 0.5, "the title at {top}");
  assert_within(bounds(&mut tree, "small"), 0.0, 600.0, "the small input");
}

#[test]
fn the_on_screen_keyboard_brings_a_focused_text_input_over_it() {
  let keyboard = lurq::app::window::SafeAreaInsets {
    bottom: 300.0,
    keyboard: 266.0,
    ..Default::default()
  };
  // The keyboard comes up after the focus: the input rises over its top, at 300.
  let mut tree = page_of_inputs(|input| input);
  title_top_after_focus(&mut tree, "small");
  tree.window().set_safe_area(keyboard);
  tree.reveal_focused_input();
  tree.pass_headless(&mut App::new());
  assert_within(bounds(&mut tree, "small"), 0.0, 300.0, "over the keyboard");

  // With the keyboard up already, the focus brings it there.
  let mut tree = page_of_inputs(|input| input);
  tree.window().set_safe_area(keyboard);
  title_top_after_focus(&mut tree, "small");
  assert_within(bounds(&mut tree, "small"), 0.0, 300.0, "under a keyboard that is up");

  // One set never to be revealed stays where it is, whatever comes up.
  let mut tree = page_of_inputs(|input| input.reveal_on_focus(RevealOnFocus::Never));
  tree.window().set_safe_area(keyboard);
  assert_eq!(title_top_after_focus(&mut tree, "small"), 0.0);
  tree.reveal_focused_input();
  tree.pass_headless(&mut App::new());
  assert_eq!(bounds(&mut tree, "title").y, 0.0);
}

#[test]
fn tab_shows_the_text_input_it_comes_to_whatever_it_is_set_to() {
  let mut tree = headless(
    ScrollVertical::new(
      // The field is half in view: [580..620] of a view 600 high.
      Column::new().child(Rect::new(300.0, 580.0).id("title")).child(
        TextInput::new(Signal::new("words".to_owned()))
          .id("field")
          .tab_index(0)
          .size(300.0, 40.0)
          .reveal_on_focus(RevealOnFocus::Never),
      ),
    )
    .height(600.0),
  );
  tree.key_down("Tab".to_owned(), "Tab".to_owned(), false, false, false);
  tree.pass_headless(&mut App::new());
  let focused = tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some("field"));
  assert_within(bounds(&mut tree, "field"), 0.0, 600.0, "the field Tab came to");
}

#[test]
fn ctx_focus_moves_no_scroll_for_a_text_input() {
  struct Page;
  impl Component for Page {
    type Props = RequestProps;

    fn create(_ctx: &mut Ctx) -> Self {
      Self
    }

    fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
      let state = ctx.props::<Self::Props>().0.clone();
      if matches!(state.request.get(), Request::Focus) {
        ctx.focus(&state.target);
      }
      ScrollVertical::new(
        Column::new().child(Rect::new(300.0, 160.0).id("title")).child(
          TextInput::new(Signal::new("words".to_owned()))
            .multiline()
            .id("tall")
            .size(300.0, 3000.0)
            .ref_element(state.target.clone()),
        ),
      )
      .height(600.0)
    }
  }
  let state = Arc::new(RequestState {
    target: ElementRef::new(),
    request: Signal::new(Request::None),
  });
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.mount_root::<Page>(&mut app, RequestProps(state.clone()));
  tree.pass_headless(&mut app);
  state.request.set(Request::Focus);
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  assert!(state.target.focused());
  assert_eq!(bounds(&mut tree, "title").y, 0.0);
}
