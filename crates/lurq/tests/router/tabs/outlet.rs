//! A `TabOutlet`: several routers side by side, one shown, the others kept as they were.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton, window::SafeAreaInsets},
  components::{
    Column, NavigationItem, Outlet, Router, StackOutlet, TabBar, TabBarPlace, TabItem, TabOutlet, TabOutletProps, Tabs,
    Text,
  },
  node::Element,
  router::{RouterHandle, Routes},
};

use crate::support::{pointer_click, run_pass};

struct Shared(Arc<Mutex<Option<Tabs>>>, Bar);

impl lurq::app::component::DevtoolsInspectable for Shared {
  fn write_info(&self, _buffer: &mut Vec<lurq::app::component::ComponentInfo>) {}
}

#[derive(Clone, Copy, PartialEq)]
enum Bar {
  None,
  Bottom,
  Top,
  Own,
}

impl PartialEq for Shared {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

thread_local! {
  /// How many times the first screen of the first tab was made in this test.
  static MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
  /// How many times the first tab's screen was pressed in this test.
  static PRESSED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Home;

impl Component for Home {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    MADE.with(|made| made.set(made.get() + 1));
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let bottom = ctx.safe_area().bottom;
    Column::new()
      .size(
        lurq::node::dimension::Dimension::Pct(100.0),
        lurq::node::dimension::Dimension::Pct(100.0),
      )
      .on_click(|_| PRESSED.with(|pressed| pressed.set(pressed.get() + 1)))
      .child(Text::new("home screen"))
      .child(Text::new(&format!("clear of {bottom}")))
  }
}

struct Root {
  tabs: Tabs,
  bar: Bar,
}

impl Component for Root {
  type Props = Shared;

  fn create(ctx: &mut Ctx) -> Self {
    let home = ctx.router(
      Routes::new()
        .route("/", |ctx| ctx.mount::<Home>(()))
        .route("/deeper", |_| Text::new("deeper screen").into()),
    );
    home.replace("/");
    let other = ctx.router(Routes::new().route("/", |_| Text::new("other screen").into()));
    other.replace("/");
    // A tab that is a stack of screens, one of which has the bar away.
    let stacked = ctx.router(Routes::new().layout("/", StackOutlet::mount, |routes| {
      routes
        .route("/", |_| Text::new("stack's first").into())
        .route("/whole", |ctx| {
          ctx.navigation_item(NavigationItem::new("Whole").hides_tab_bar(true));
          let bottom = ctx.safe_area().bottom;
          Text::new(&format!("whole, clear of {bottom}")).into()
        })
    }));
    stacked.replace("/");
    let tabs = Tabs::new();
    tabs
      .add("home", TabItem::new("Home"), home)
      .add("other", TabItem::new("Other").badge("3"), other);
    if ctx.props::<Shared>().1 == Bar::Bottom {
      tabs.add("stacked", TabItem::new("Stacked"), stacked);
    }
    let props = ctx.props::<Shared>();
    *props.0.lock().unwrap() = Some(tabs.clone());
    Self { tabs, bar: props.1 }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let props = TabOutletProps::new(self.tabs.clone());
    TabOutlet::mount(
      ctx,
      match self.bar {
        Bar::None => props,
        Bar::Bottom => props.bar(TabBar::new()),
        Bar::Top => props.bar(TabBar::new().place(TabBarPlace::Top)),
        Bar::Own => props.bar_with(TabBarPlace::Bottom, |state| {
          Text::new(&format!("{} tabs, {} shown", state.entries.len(), state.tabs.active())).into()
        }),
      },
    )
  }
}

fn setup(bar: Bar) -> (Tree, Tabs) {
  let out = Arc::new(Mutex::new(None));
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.resize(400, 800);
  tree.window().set_safe_area(SafeAreaInsets {
    bottom: 34.0,
    ..SafeAreaInsets::default()
  });
  tree.mount_root::<Root>(&mut app, Shared(out.clone(), bar));
  run_pass(&mut tree);
  let tabs = out.lock().unwrap().clone().unwrap();
  (tree, tabs)
}

fn shows(tree: &mut Tree, text: &str) -> bool {
  tree
    .find_element(|element| element.text_content() == Some(text))
    .is_some()
}

fn top_of(tree: &mut Tree, text: &str) -> f32 {
  tree
    .find_element(|element| element.text_content() == Some(text))
    .unwrap_or_else(|| panic!("{text} is shown"))
    .rect()
    .1
}

#[test]
fn the_first_tab_is_shown_and_another_when_it_is_selected() {
  let (mut tree, tabs) = setup(Bar::None);
  assert!(shows(&mut tree, "home screen"));
  assert!(!shows(&mut tree, "other screen"));

  tabs.select("other");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "other screen"));
  assert!(!shows(&mut tree, "home screen"));
  assert_eq!(tabs.active(), "other");
}

#[test]
fn a_tab_that_is_not_shown_keeps_its_screens_and_its_history() {
  let (mut tree, tabs) = setup(Bar::None);
  let made = MADE.with(std::cell::Cell::get);

  tabs.select("other");
  run_pass(&mut tree);
  tabs.select("home");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "home screen"));
  assert_eq!(MADE.with(std::cell::Cell::get), made, "the screen was not made anew");

  tabs.router("home").unwrap().push("/deeper");
  run_pass(&mut tree);
  tabs.select("other");
  run_pass(&mut tree);
  tabs.select("home");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "deeper screen"), "where it was left");
  assert!(tabs.router("home").unwrap().back(), "with the way back it had");
}

#[test]
fn a_press_on_a_tabs_place_shows_it() {
  let (mut tree, tabs) = setup(Bar::Bottom);
  assert!(shows(&mut tree, "Home") && shows(&mut tree, "Other"));
  assert!(shows(&mut tree, "3"), "the badge");
  assert!(top_of(&mut tree, "Other") > 700.0, "the bar is at the bottom");

  // The second of three places, in the bar over the home indicator's room.
  pointer_click(&mut tree, 200.0, 740.0, MouseButton::Left);
  run_pass(&mut tree);
  assert_eq!(tabs.active(), "other");
  assert!(shows(&mut tree, "other screen"));
}

#[test]
fn a_press_on_the_active_tabs_place_goes_back_to_its_first_screen() {
  let (mut tree, tabs) = setup(Bar::Bottom);
  tabs.router("home").unwrap().push("/deeper");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "deeper screen"));

  pointer_click(&mut tree, 60.0, 740.0, MouseButton::Left);
  run_pass(&mut tree);
  assert!(shows(&mut tree, "home screen"));
  assert_eq!(tabs.active(), "home");
}

#[test]
fn under_a_bar_at_the_bottom_a_screen_keeps_clear_of_the_bar_too() {
  let (mut tree, _tabs) = setup(Bar::Bottom);
  run_pass(&mut tree);
  // The home indicator's room, the bar and the line over it.
  assert!(shows(&mut tree, "clear of 83.5"));

  let (mut tree, _tabs) = setup(Bar::None);
  assert!(shows(&mut tree, "clear of 34"));

  let (mut tree, _tabs) = setup(Bar::Top);
  assert!(shows(&mut tree, "clear of 34"));
  assert!(top_of(&mut tree, "Other") < 100.0, "the bar is at the top");
  assert!(top_of(&mut tree, "home screen") > 40.0, "the screen is under it");
}

#[test]
fn a_hidden_bar_gives_its_room_back() {
  let (mut tree, tabs) = setup(Bar::Bottom);
  run_pass(&mut tree);
  assert!(shows(&mut tree, "clear of 83.5"));
  tabs.set_bar_hidden(true);
  run_pass(&mut tree);
  assert!(shows(&mut tree, "clear of 34"));
}

#[test]
fn the_bar_goes_while_the_keyboard_is_up() {
  let (mut tree, _tabs) = setup(Bar::Bottom);
  tree.window().set_safe_area(SafeAreaInsets {
    bottom: 300.0,
    keyboard: 266.0,
    ..SafeAreaInsets::default()
  });
  run_pass(&mut tree);
  assert!(shows(&mut tree, "clear of 300"));
}

#[test]
fn a_tab_moved_among_the_others_keeps_its_screens_and_stays_the_one_shown() {
  let keys = |tabs: &Tabs| tabs.list().into_iter().map(|tab| tab.key).collect::<Vec<_>>();
  let (mut tree, tabs) = setup(Bar::Bottom);
  assert_eq!(keys(&tabs), ["home", "other", "stacked"]);
  let made = MADE.with(std::cell::Cell::get);

  // As taking it out of the list and putting it back at the place does.
  tabs.move_to("home", 2);
  run_pass(&mut tree);
  assert_eq!(keys(&tabs), ["other", "stacked", "home"]);
  assert_eq!(tabs.active(), "home", "the tab that is shown is still the one shown");
  assert!(shows(&mut tree, "home screen"));
  assert_eq!(MADE.with(std::cell::Cell::get), made, "its screen is the one it had");

  tabs.move_to("stacked", 0);
  assert_eq!(keys(&tabs), ["stacked", "other", "home"]);
  // A place past the end is the last, and a key no tab has moves nothing.
  tabs.move_to("other", 9);
  assert_eq!(keys(&tabs), ["stacked", "home", "other"]);
  tabs.move_to("nobody", 0);
  tabs.move_to("home", 1);
  assert_eq!(keys(&tabs), ["stacked", "home", "other"]);
  run_pass(&mut tree);
  assert!(shows(&mut tree, "home screen"));
  assert_eq!(MADE.with(std::cell::Cell::get), made);
}

#[test]
fn a_tab_added_while_the_app_runs_has_a_router_made_outside_a_render() {
  let (mut tree, tabs) = setup(Bar::None);
  // No `Ctx` here, as in the handler of a strip's add button.
  let late = RouterHandle::new(
    Routes::new()
      .route("/", |_| Text::new("late screen").into())
      .route("/more", |_| Text::new("late, further").into()),
  );
  late.replace("/");
  tabs.add("late", TabItem::new("Late"), late.clone());
  tabs.select("late");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "late screen"));
  assert!(!shows(&mut tree, "home screen"));

  // It has a history of its own.
  late.push("/more");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "late, further"));
  assert!(late.back());
  run_pass(&mut tree);
  assert!(shows(&mut tree, "late screen"));
  tabs.select("home");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "home screen"));
}

#[test]
fn a_tab_taken_out_gives_its_place_to_the_next() {
  let (mut tree, tabs) = setup(Bar::Bottom);
  tabs.remove("home");
  run_pass(&mut tree);
  assert_eq!(tabs.active(), "other");
  assert!(shows(&mut tree, "other screen"));
  assert!(!shows(&mut tree, "Home"));
}

#[test]
fn an_app_draws_a_bar_of_its_own() {
  let (mut tree, tabs) = setup(Bar::Own);
  assert!(shows(&mut tree, "2 tabs, home shown"));
  tabs.select("other");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "2 tabs, other shown"));
}

#[test]
fn a_screen_that_hides_the_bar_has_the_bars_room() {
  let (mut tree, tabs) = setup(Bar::Bottom);
  tabs.select("stacked");
  run_pass(&mut tree);
  tabs.router("stacked").unwrap().push("/whole");
  for _ in 0..3 {
    run_pass(&mut tree);
    tree.tick_timers_at(std::time::Instant::now() + std::time::Duration::from_secs(2));
  }
  run_pass(&mut tree);
  assert!(shows(&mut tree, "whole, clear of 34"), "no bar to keep clear of");

  // The bar is out of view, under the window: a press where it was is the screen's.
  pointer_click(&mut tree, 60.0, 740.0, MouseButton::Left);
  run_pass(&mut tree);
  assert_eq!(tabs.active(), "stacked");
}

#[test]
fn a_tab_that_is_not_shown_takes_no_press_from_the_one_that_is() {
  let (mut tree, _tabs) = setup(Bar::Bottom);
  // The first tab is shown, and the others' places in the tree come after it.
  pointer_click(&mut tree, 200.0, 300.0, MouseButton::Left);
  assert_eq!(PRESSED.with(std::cell::Cell::get), 1);
}

/// Seven tabs under a bar of five places, flat or floating.
struct Many {
  tabs: Tabs,
  floating: bool,
}

struct ManyProps(Arc<Mutex<Option<Tabs>>>, bool);

impl PartialEq for ManyProps {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl lurq::app::component::DevtoolsInspectable for ManyProps {
  fn write_info(&self, _buffer: &mut Vec<lurq::app::component::ComponentInfo>) {}
}

impl Component for Many {
  type Props = ManyProps;

  fn create(ctx: &mut Ctx) -> Self {
    let tabs = Tabs::new();
    for index in 1..=7 {
      let says = format!("screen {index}");
      let router = ctx.router(Routes::new().route("/", move |_| Text::new(&says).into()));
      router.replace("/");
      tabs.add(format!("t{index}"), TabItem::new(format!("Tab {index}")), router);
    }
    let props = ctx.props::<ManyProps>();
    *props.0.lock().unwrap() = Some(tabs.clone());
    Self {
      tabs,
      floating: props.1,
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let bar = if self.floating {
      TabBar::new().floating()
    } else {
      TabBar::new()
    };
    TabOutlet::mount(ctx, TabOutletProps::new(self.tabs.clone()).bar(bar))
  }
}

fn many(floating: bool) -> (Tree, Tabs) {
  let out = Arc::new(Mutex::new(None));
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.resize(400, 800);
  tree.mount_root::<Many>(&mut app, ManyProps(out.clone(), floating));
  run_pass(&mut tree);
  run_pass(&mut tree);
  let tabs = out.lock().unwrap().clone().unwrap();
  (tree, tabs)
}

fn centre_of(tree: &mut Tree, id: &str) -> (f32, f32) {
  let (x, y, width, height) = tree
    .find_element(|element| element.id() == Some(id))
    .unwrap_or_else(|| panic!("{id} is there"))
    .rect();
  (x + width / 2.0, y + height / 2.0)
}

#[test]
fn tabs_that_do_not_fit_are_listed_by_the_bars_last_place() {
  let (mut tree, tabs) = many(false);
  assert!(shows(&mut tree, "Tab 4"), "four tabs have places");
  assert!(!shows(&mut tree, "Tab 5"), "the fifth place is for the rest");
  assert!(shows(&mut tree, "More"));

  let (x, y) = centre_of(&mut tree, "tab-more-places");
  pointer_click(&mut tree, x, y, MouseButton::Left);
  run_pass(&mut tree);
  assert!(
    shows(&mut tree, "Tab 5") && shows(&mut tree, "Tab 7"),
    "the rest are listed"
  );

  let (x, y) = centre_of(&mut tree, "tab-t6");
  pointer_click(&mut tree, x, y, MouseButton::Left);
  run_pass(&mut tree);
  assert_eq!(tabs.active(), "t6");
  assert!(shows(&mut tree, "screen 6"));
  assert!(!shows(&mut tree, "Tab 7"), "the list is put away");
}

#[test]
fn a_floating_bar_stands_clear_of_the_windows_edges() {
  let (mut tree, tabs) = many(true);
  let (x, y, width, _) = tree
    .find_element(|element| element.id() == Some("tab-t1"))
    .expect("the first place")
    .rect();
  assert!(x >= 21.0, "in from the side: {x}");
  assert!(y > 700.0 && y < 780.0, "over the bottom of the window: {y}");
  assert!(width < 100.0, "five places share the bar: {width}");

  let (x, y) = centre_of(&mut tree, "tab-t3");
  pointer_click(&mut tree, x, y, MouseButton::Left);
  run_pass(&mut tree);
  assert_eq!(tabs.active(), "t3");
}

/// Where a page keeps the router of the stack of screens in it, for the test to drive.
#[derive(Clone)]
struct InnerStack(Arc<Mutex<Option<RouterHandle>>>);

impl PartialEq for InnerStack {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl lurq::app::component::DevtoolsInspectable for InnerStack {
  fn write_info(&self, _buffer: &mut Vec<lurq::app::component::ComponentInfo>) {}
}

/// A page of a tab with a stack of screens of its own in it, one of which hides a tab bar: a demo of a stack.
struct StackedPage {
  stack: RouterHandle,
}

impl Component for StackedPage {
  type Props = InnerStack;

  fn create(ctx: &mut Ctx) -> Self {
    let stack = ctx.router(Routes::new().layout("/", StackOutlet::mount, |routes| {
      routes
        .route("/", |_| Text::new("demo's first").into())
        .route("/whole", |ctx| {
          ctx.navigation_item(NavigationItem::new("Whole").hides_tab_bar(true));
          Text::new("demo's whole").into()
        })
    }));
    stack.replace("/");
    *ctx.props::<InnerStack>().0.lock().unwrap() = Some(stack.clone());
    Self { stack }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    // What the tab's layout tells it, as a page reads what scrolls it.
    let _ = ctx.use_context::<PageFrame>();
    Column::new()
      .child(Text::new("the page"))
      .child(Router::mount(ctx, self.stack.clone()))
  }
}

/// What a tab's layout says to its pages, given anew at each of its renders: what scrolls them.
#[derive(Clone)]
struct PageFrame;

/// Tabs with no bar of their own, a page in the one tab, under a layout that tells its pages something.
struct Pages {
  tabs: Tabs,
}

impl Component for Pages {
  type Props = InnerStack;

  fn create(ctx: &mut Ctx) -> Self {
    let inner = ctx.props::<InnerStack>().clone();
    let page = ctx.router(Routes::new().layout(
      "/",
      |ctx| {
        ctx.provide(PageFrame);
        Column::new().child(Outlet::mount(ctx)).into()
      },
      move |routes| {
        let inner = inner.clone();
        routes.route("/", move |ctx| ctx.mount::<StackedPage>(inner.clone()))
      },
    ));
    page.replace("/");
    let tabs = Tabs::new();
    tabs.add("page", TabItem::new("Page"), page);
    Self { tabs }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    TabOutlet::mount(ctx, TabOutletProps::new(self.tabs.clone()))
  }
}

/// What made the tabs render, of the updates `drive` brings: each cause as the profiler names it.
#[cfg(feature = "perf_profile")]
fn tabs_rendered(tree: &mut Tree, drive: impl FnOnce(&mut Tree)) -> Vec<String> {
  use lurq::app::profiler::{RecordingOptions, SampleData};
  let handle = tree.profiling_handle();
  let started = handle
    .start_recording(RecordingOptions {
      detailed: true,
      ..Default::default()
    })
    .expect("a recording");
  drive(tree);
  let report = handle.end(started.id).expect("its report");
  report
    .samples
    .iter()
    .filter_map(|sample| match &sample.data {
      SampleData::UiUpdate(update) => Some(update.causes.clone()),
      _ => None,
    })
    .flatten()
    .filter(|cause| cause.component.ends_with("TabOutlet"))
    .map(|cause| format!("{:?} {:?}", cause.source.trigger, cause.source.value_type))
    .collect()
}

#[cfg(feature = "perf_profile")]
#[test]
fn tabs_with_no_bar_are_not_rendered_for_a_stack_of_screens_in_their_page() {
  // A stack of screens tells the tabs it is in how far it has their bar out of view. Tabs with no bar have none
  // to move: they are not rendered for it, as the page opens nor as a screen that hides a bar comes in.
  let inner = InnerStack(Arc::new(Mutex::new(None)));
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.resize(400, 800);
  let opened = tabs_rendered(&mut tree, |tree| {
    tree.mount_root::<Pages>(&mut app, inner.clone());
    for _ in 0..3 {
      run_pass(tree);
    }
  });
  assert!(
    opened.iter().all(|cause| cause.starts_with("Mount")),
    "rendered as the page opened: {opened:?}"
  );
  let stack = inner.0.lock().unwrap().clone().expect("the page made its stack");
  let pushed = tabs_rendered(&mut tree, |tree| {
    stack.push("/whole");
    for _ in 0..3 {
      run_pass(tree);
    }
  });
  assert!(shows(&mut tree, "demo's whole"));
  assert!(pushed.is_empty(), "rendered for a screen that hides a bar: {pushed:?}");
}

#[cfg(feature = "perf_profile")]
#[test]
fn a_stack_whose_screen_shows_the_bar_does_not_render_the_tabs_for_it() {
  // A tab that is a stack of screens, its first one with the bar: the bar does not move, and the tabs are rendered
  // for the tab chosen, not for what the stack says of the bar.
  let (mut tree, tabs) = setup(Bar::Bottom);
  let chosen = tabs_rendered(&mut tree, |tree| {
    tabs.select("stacked");
    for _ in 0..3 {
      run_pass(tree);
    }
  });
  assert!(shows(&mut tree, "stack's first"));
  assert!(
    chosen.iter().all(|cause| !cause.contains("BarMove")),
    "rendered for a bar that does not move: {chosen:?}"
  );
}
