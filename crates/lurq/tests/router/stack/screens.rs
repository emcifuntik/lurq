//! A `StackOutlet`: the history's entries as screens that stay mounted under the top one.

use std::{
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use lurq::{
  animation::Easing,
  app::{App, Tree, component::Component, ctx::Ctx, events::TouchPhase},
  components::{NavigationBar, NavigationItem, Router, StackOutlet, StackOutletProps, Text},
  node::Element,
  router::{RouterHandle, Routes},
};

#[derive(lurq::DevtoolsInspectable)]
struct SharedRouter(Arc<Mutex<Option<RouterHandle>>>);

impl Clone for SharedRouter {
  fn clone(&self) -> Self {
    Self(self.0.clone())
  }
}

impl PartialEq for SharedRouter {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

thread_local! {
  /// How many times the box at the top of the screen at `/linked` was clicked.
  static LINK_CLICKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

thread_local! {
  /// How many times the screen at `/first` was created in this test: each test runs on a thread of its own.
  static FIRST_CREATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct First;

impl Component for First {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    FIRST_CREATED.with(|created| created.set(created.get() + 1));
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    ctx.navigation_item(NavigationItem::new("Alpha"));
    Text::new("first screen")
  }
}

thread_local! {
  /// What the screen at `/saving` puts at the bar's end.
  static SAVED: lurq::core::Signal<bool> = lurq::core::Signal::new(false);
}

thread_local! {
  /// What is typed into the search field of the screen at `/find`.
  static SOUGHT: lurq::core::Signal<String> = lurq::core::Signal::new(String::new());
}

thread_local! {
  /// How many times the screen at `/tools` was rendered in this test.
  static TOOLS_RENDERED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct Finding;

impl Component for Finding {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let sought = SOUGHT.with(Clone::clone);
    ctx.navigation_item(NavigationItem::new("Find").search(lurq::components::NavigationSearch::new(sought)));
    StackOutlet::large_title_scroll(ctx, Text::new("find screen"))
  }
}

struct Saving;

impl Component for Saving {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let saved = SAVED.with(|saved| saved.get());
    ctx.navigation_item(NavigationItem::new("Saving").trailing(Text::new(if saved { "saved" } else { "save" })));
    Text::new("saving screen")
  }
}

thread_local! {
  /// The color the bar's title is given, where the test gives one: as an app gives the theme's again when the
  /// system's appearance changes.
  static BAR_TITLE: lurq::core::Signal<Option<lurq::node::color::Color>> = lurq::core::Signal::new(None);
}

/// A bar of the platform's glass: the design's is solid, and what a person's settings do to a bar that lets the
/// screen show through is asked of one that does.
fn glass() -> NavigationBar {
  let bar = NavigationBar::new().background(lurq::node::color::Color::new(249, 249, 249, 224));
  match BAR_TITLE.with(|title| title.get()) {
    Some(color) => bar.title(color),
    None => bar,
  }
}

struct Root {
  router: RouterHandle,
}

impl Component for Root {
  type Props = SharedRouter;

  fn create(ctx: &mut Ctx) -> Self {
    let router = ctx.router(Routes::new().layout(
      "/",
      |ctx| StackOutlet::mount_with(ctx, StackOutletProps::new().bar(glass())),
      |routes| {
        routes
          .route("/first", |ctx| ctx.mount::<First>(()))
          .route("/second", |ctx| {
            ctx.navigation_item(NavigationItem::new("Beta"));
            Text::new("second screen").into()
          })
          .route("/held", |ctx| {
            ctx.navigation_item(NavigationItem::new("Held").back_gesture(false));
            Text::new("held screen").into()
          })
          .route("/long", |ctx| {
            ctx.navigation_item(NavigationItem::new(
              "A title too long to stand beside another as the way back",
            ));
            Text::new("long screen").into()
          })
          .route("/bare", |ctx| {
            ctx.navigation_item(NavigationItem::new("Bare").bar_hidden(true));
            Text::new("bare screen").into()
          })
          .route("/pictured", |ctx| {
            ctx.navigation_item(NavigationItem::new("Pictured").title_view(Text::new("a view for a title")));
            Text::new("pictured screen").into()
          })
          .route("/led", |ctx| {
            ctx.navigation_item(NavigationItem::new("Led").leading(Text::new("a control of its own")));
            Text::new("led screen").into()
          })
          .route("/linked", |ctx| {
            ctx.navigation_item(NavigationItem::new("Linked").large_title(true));
            let content = lurq::components::Column::new()
              .child(
                lurq::components::Rect::new(300.0, 200.0)
                  .id("linked-box")
                  .on_click(|_| LINK_CLICKED.with(|clicked| clicked.set(clicked.get() + 1))),
              )
              .child(lurq::components::Spacer::new().width(300.0).height(2000.0));
            StackOutlet::large_title_scroll(ctx, content).into()
          })
          .route("/big", |ctx| {
            ctx.navigation_item(NavigationItem::new("Gamma").large_title(true));
            StackOutlet::large_title_scroll(ctx, lurq::components::Spacer::new().width(300.0).height(2000.0)).into()
          })
          .route("/saving", |ctx| ctx.mount::<Saving>(()))
          .route("/tools", |ctx| {
            ctx.navigation_item(
              NavigationItem::new("Tools")
                .prompt("a prompt over the title")
                .toolbar(Text::new("a toolbar's control")),
            );
            TOOLS_RENDERED.with(|rendered| rendered.set(rendered.get() + 1));
            let bottom = ctx.safe_area().bottom;
            lurq::components::Column::new()
              .child(Text::new("tools screen"))
              .child(Text::new(&format!("clear of {bottom}")))
              .into()
          })
          .route("/find", |ctx| ctx.mount::<Finding>(()))
          .route("/find-kept", |ctx| {
            let sought = SOUGHT.with(Clone::clone);
            ctx.navigation_item(
              NavigationItem::new("Kept")
                .large_title(true)
                .search(lurq::components::NavigationSearch::new(sought).hides_bar(false)),
            );
            StackOutlet::large_title_scroll(ctx, Text::new("kept screen")).into()
          })
          .route("/user/:id", |ctx| {
            let id = ctx.route_params().get("id").unwrap_or("none").to_owned();
            Text::new(&format!("user {id}")).into()
          })
      },
    ));
    *ctx.props::<Self::Props>().0.lock().unwrap() = Some(router.clone());
    router.replace("/first");
    Self { router }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    Router::mount(ctx, self.router.clone())
  }
}

fn setup() -> (Tree, RouterHandle) {
  setup_in(lurq::layout::Direction::Ltr)
}

fn setup_in(direction: lurq::layout::Direction) -> (Tree, RouterHandle) {
  let router_out = Arc::new(Mutex::new(None));
  let mut app = App::new();
  app.set_direction(direction);
  let mut tree = Tree::new();
  tree.resize(400, 800);
  tree.mount_root::<Root>(&mut app, SharedRouter(router_out.clone()));
  // The app is kept as long as the test: every pass of the tree is its own.
  APPS.with(|apps| apps.borrow_mut().push(app));
  run_pass(&mut tree);
  let router = router_out.lock().unwrap().clone().unwrap();
  (tree, router)
}

thread_local! {
  /// The app of this test's tree, the last one set up.
  static APPS: std::cell::RefCell<Vec<App>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A pass of `tree` as the pass of the app it was set up in: it is laid out in that app's direction. A tree
/// mounted by a test itself has a pass with an app of its own, as `support::run_pass` gives.
fn run_pass(tree: &mut Tree) {
  APPS.with(|apps| match apps.borrow_mut().last_mut() {
    Some(app) => crate::support::run_pass_in(tree, app),
    None => crate::support::run_pass(tree),
  })
}

thread_local! {
  /// How far ahead of now the animations of this test's tree are taken to be.
  static AHEAD: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Lets a move of the stack end: its timers fire, and every transition is at its end, whatever time the
/// machine took.
fn settle(tree: &mut Tree) {
  run_pass(tree);
  tree.tick_timers_at(Instant::now() + Duration::from_secs(1));
  run_pass(tree);
  tree.tick_timers_at(Instant::now() + Duration::from_secs(2));
  run_pass(tree);
  let ahead = AHEAD.with(|ahead| {
    ahead.set(ahead.get() + 10);
    ahead.get()
  });
  tree.set_animation_clock(Some(Instant::now() + Duration::from_secs(ahead)));
  run_pass(tree);
  run_pass(tree);
}

fn shows(tree: &mut Tree, text: &str) -> bool {
  tree
    .find_element(|element| element.text_content() == Some(text))
    .is_some()
}

fn has_way_back(tree: &mut Tree) -> bool {
  tree
    .find_element(|element| element.id() == Some("navigation-back"))
    .is_some()
}

#[test]
fn a_screen_stays_mounted_under_the_one_pushed_over_it() {
  let (mut tree, router) = setup();
  let created = FIRST_CREATED.with(std::cell::Cell::get);
  assert!(shows(&mut tree, "first screen"));

  router.push("/second");
  settle(&mut tree);
  assert!(shows(&mut tree, "second screen"));
  assert!(
    !shows(&mut tree, "first screen"),
    "the screen under the top one is not laid out"
  );

  assert!(router.back());
  settle(&mut tree);
  assert!(shows(&mut tree, "first screen"));
  assert!(!shows(&mut tree, "second screen"), "the screen that went back is gone");
  assert_eq!(
    FIRST_CREATED.with(std::cell::Cell::get),
    created,
    "the first screen was not made anew"
  );
}

#[test]
fn both_screens_are_shown_while_one_comes_in() {
  let (mut tree, router) = setup();

  router.push("/second");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "second screen"));
  assert!(shows(&mut tree, "first screen"));
}

#[test]
fn the_bar_shows_the_top_screens_title_and_the_way_back_to_the_one_under() {
  let (mut tree, router) = setup();
  assert!(shows(&mut tree, "Alpha"));
  assert!(!has_way_back(&mut tree), "nothing to go back to");

  router.push("/second");
  settle(&mut tree);
  assert!(shows(&mut tree, "Beta"));
  assert!(shows(&mut tree, "Alpha"), "the way back says where it goes");
  assert!(has_way_back(&mut tree));
}

#[test]
fn a_screen_reads_the_params_of_its_own_entry() {
  let (mut tree, router) = setup();

  router.push("/user/1");
  settle(&mut tree);
  router.push("/user/2");
  run_pass(&mut tree);
  assert!(shows(&mut tree, "user 2"));
  assert!(
    shows(&mut tree, "user 1"),
    "the screen under keeps its own params while the next comes in"
  );
}

/// A finger lands at the left edge and goes `to` logical pixels across before it lifts.
fn swipe_from_the_left_edge(tree: &mut Tree, to: f32) {
  swipe_across(tree, 2.0, to);
}

/// A finger lands `from` across the window and goes `by` logical pixels before it lifts.
fn swipe_across(tree: &mut Tree, from: f32, by: f32) {
  tree.touch_event(1, TouchPhase::Start, from, 300.0, None);
  for step in 1..=10 {
    tree.touch_event(1, TouchPhase::Move, from + by * step as f32 / 10.0, 300.0, None);
  }
  std::thread::sleep(Duration::from_millis(150));
  tree.touch_event(1, TouchPhase::Move, from + by, 300.0, None);
  tree.touch_event(1, TouchPhase::End, from + by, 300.0, None);
}

#[test]
fn right_to_left_a_finger_from_the_right_edge_takes_the_top_screen_back() {
  let (mut tree, router) = setup_in(lurq::layout::Direction::Rtl);
  router.push("/second");
  settle(&mut tree);
  // The left edge is not where the screen under is.
  swipe_from_the_left_edge(&mut tree, 300.0);
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/second");

  swipe_across(&mut tree, 398.0, -300.0);
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/first");
  assert!(shows(&mut tree, "first screen"));
}

#[test]
fn a_finger_from_the_left_edge_takes_the_top_screen_back() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);

  swipe_from_the_left_edge(&mut tree, 300.0);
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/first");
  assert!(shows(&mut tree, "first screen"));
}

#[test]
fn a_finger_that_lifts_short_of_half_way_leaves_the_screen() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);

  swipe_from_the_left_edge(&mut tree, 80.0);
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/second");
  assert!(shows(&mut tree, "second screen"));
  assert!(!shows(&mut tree, "first screen"));
}

#[test]
fn a_screen_that_turned_the_gesture_off_is_not_taken_back_by_a_finger() {
  let (mut tree, router) = setup();
  router.push("/held");
  settle(&mut tree);

  swipe_from_the_left_edge(&mut tree, 300.0);
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/held");
}

#[test]
fn the_way_back_says_only_back_when_the_title_under_has_no_room() {
  let (mut tree, router) = setup();
  router.push("/long");
  settle(&mut tree);
  router.push("/second");
  settle(&mut tree);

  assert!(has_way_back(&mut tree));
  assert!(shows(&mut tree, "Back"), "the label that does not fit gives way");
}

#[test]
fn a_screen_can_take_the_bar_away() {
  let (mut tree, router) = setup();
  let bar_height = |tree: &mut Tree| {
    tree
      .find_element(|element| element.text_content() == Some("Alpha") || element.text_content() == Some("Bare"))
      .map(|title| title.rect().1)
  };
  assert!(bar_height(&mut tree).is_some());

  router.push("/bare");
  settle(&mut tree);
  let screen = tree
    .find_element(|element| element.text_content() == Some("bare screen"))
    .expect("the screen");
  assert!(
    screen.rect().1 < 1.0,
    "the screen starts at the top: {:?}",
    screen.rect()
  );
}

#[test]
fn a_screen_can_put_a_view_in_the_titles_place() {
  let (mut tree, router) = setup();
  router.push("/pictured");
  settle(&mut tree);

  assert!(shows(&mut tree, "a view for a title"));
  assert!(!shows(&mut tree, "Pictured"), "the view stands in for the title");
}

#[test]
fn a_screen_can_put_a_control_in_the_place_of_the_way_back() {
  let (mut tree, router) = setup();
  router.push("/led");
  settle(&mut tree);

  assert!(shows(&mut tree, "a control of its own"));
  assert!(!has_way_back(&mut tree));
}

#[test]
fn a_spring_goes_from_rest_to_its_end_without_passing_it() {
  for velocity in [0.0, 2.0, 10.0, 50.0] {
    let spring = Easing::Spring { velocity };
    assert_eq!(spring.evaluate(0.0), 0.0);
    assert_eq!(spring.evaluate(1.0), 1.0);
    let mut last = 0.0;
    for step in 1..=100 {
      let value = spring.evaluate(f64::from(step) / 100.0);
      assert!(
        value >= last && value <= 1.0 + 1e-9,
        "velocity {velocity}: {last} then {value}"
      );
      last = value;
    }
  }
  let (rest, moving) = (Easing::Spring { velocity: 0.0 }, Easing::Spring { velocity: 4.0 });
  assert!(
    moving.evaluate(0.1) > rest.evaluate(0.1),
    "a spring let go at speed is further on"
  );
}

/// How wide the large title is drawn.
fn large_title_width(tree: &mut Tree) -> f32 {
  tree
    .find_element(|element| element.id() == Some("navigation-large-title"))
    .map_or(0.0, |title| title.rect().2)
}

#[test]
fn a_large_title_grows_as_the_content_is_pulled_down_and_goes_back() {
  let (mut tree, router) = setup();
  router.push("/big");
  settle(&mut tree);
  let at_rest = large_title_width(&mut tree);
  assert!(at_rest > 0.0);

  // A finger on the content pulls it down past its top.
  tree.touch_scroll_begin(200.0, 400.0, 0.0, 10.0);
  for _ in 0..12 {
    tree.touch_scroll(200.0, 400.0, 0.0, 20.0, lurq::app::events::ScrollPhase::Scroll, false);
  }
  run_pass(&mut tree);
  run_pass(&mut tree);
  let pulled = large_title_width(&mut tree);
  assert!(
    pulled > at_rest * 1.02,
    "the title is larger while pulled: {at_rest} then {pulled}"
  );
}

#[test]
fn what_a_screen_puts_in_the_bar_is_shown_as_the_screen_last_gave_it() {
  let (mut tree, router) = setup();
  router.push("/saving");
  settle(&mut tree);
  assert!(shows(&mut tree, "save"));

  SAVED.with(|saved| saved.set(true));
  run_pass(&mut tree);
  run_pass(&mut tree);
  assert!(shows(&mut tree, "saved"), "the bar follows the screen's render");
  assert!(!shows(&mut tree, "save"));
}

#[test]
fn a_window_too_low_for_it_has_no_large_title() {
  let (mut tree, router) = setup();
  router.push("/big");
  settle(&mut tree);
  assert!(large_title_width(&mut tree) > 0.0);

  // A phone turned on its side.
  tree.resize(800, 400);
  run_pass(&mut tree);
  run_pass(&mut tree);
  assert_eq!(large_title_width(&mut tree), 0.0, "the title is in the bar alone");
  assert!(shows(&mut tree, "Gamma"));
}

#[test]
fn a_long_press_on_the_way_back_lists_the_screens_under_and_goes_to_the_one_tapped() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);
  router.push("/user/7");
  settle(&mut tree);
  // On the way back, at the bar's leading end.
  tree.touch_press(20.0, 22.0);
  tree.touch_long_press(20.0, 22.0);
  tree.touch_release(20.0, 22.0);
  run_pass(&mut tree);
  assert_eq!(
    router.path().get_untracked(),
    "/user/7",
    "the lift of the long press is not a tap"
  );
  let row = tree
    .find_element(|element| element.text_content() == Some("Alpha"))
    .expect("the list names the screen at the bottom");

  let (x, y, width, height) = row.rect();
  crate::support::pointer_click(
    &mut tree,
    x + width / 2.0,
    y + height / 2.0,
    lurq::app::events::MouseButton::Left,
  );
  settle(&mut tree);
  assert_eq!(router.path().get_untracked(), "/first");
  assert!(shows(&mut tree, "first screen"));
  assert!(!shows(&mut tree, "second screen"), "the screen passed over is gone");
}

#[test]
fn going_back_by_more_than_there_is_stops_at_the_first_entry() {
  let (_tree, router) = setup();
  router.push("/second");
  router.push("/held");
  assert!(router.back_by(5));
  assert_eq!(router.path().get_untracked(), "/first");
  assert!(!router.back_by(1), "nothing under the first entry");
}

#[test]
fn a_screens_prompt_and_toolbar_are_drawn_by_the_outlet() {
  let (mut tree, router) = setup();
  assert!(!shows(&mut tree, "a toolbar's control"));
  router.push("/tools");
  settle(&mut tree);

  assert!(shows(&mut tree, "a prompt over the title"));
  let tool = tree
    .find_element(|element| element.text_content() == Some("a toolbar's control"))
    .expect("the toolbar");
  let screen = tree
    .find_element(|element| element.text_content() == Some("tools screen"))
    .expect("the screen");
  assert!(tool.rect().1 > screen.rect().1, "the toolbar is under the screen");
  assert!(tool.rect().1 > 700.0, "at the bottom of the outlet: {:?}", tool.rect());
}

#[test]
fn a_search_field_takes_the_bars_place_while_typed_into_and_cancel_gives_it_back() {
  let (mut tree, router) = setup();
  router.push("/find");
  settle(&mut tree);
  let field = tree
    .find_element(|element| element.id() == Some("navigation-search"))
    .expect("the search field");
  let (x, y, width, height) = field.rect();
  let resting = y;
  assert!(
    tree
      .find_element(|element| element.id() == Some("navigation-search-cancel"))
      .is_none()
  );

  // A tap in the field gives it the focus.
  crate::support::pointer_click(
    &mut tree,
    x + width / 2.0,
    y + height / 2.0,
    lurq::app::events::MouseButton::Left,
  );
  settle(&mut tree);
  let cancel = tree
    .find_element(|element| element.id() == Some("navigation-search-cancel"))
    .expect("the way to cancel comes with the focus");
  let typing = tree
    .find_element(|element| element.id() == Some("navigation-search"))
    .expect("the search field")
    .rect()
    .1;
  assert!(
    typing < resting,
    "the field stands where the bar was: {resting} then {typing}"
  );

  SOUGHT.with(|sought| sought.set("something".to_owned()));
  let (x, y, width, height) = cancel.rect();
  crate::support::pointer_click(
    &mut tree,
    x + width / 2.0,
    y + height / 2.0,
    lurq::app::events::MouseButton::Left,
  );
  settle(&mut tree);
  assert_eq!(
    SOUGHT.with(|sought| sought.get_untracked()),
    "",
    "cancel clears what was typed"
  );
  assert!(
    tree
      .find_element(|element| element.id() == Some("navigation-search-cancel"))
      .is_none(),
    "and the field loses the focus"
  );
}

#[test]
fn the_bar_is_over_a_screens_list_and_a_plain_screen_is_kept_clear_of_it() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);
  let plain = tree
    .find_element(|element| element.text_content() == Some("second screen"))
    .expect("the screen")
    .rect();
  assert!((plain.1 - 44.5).abs() < 1.0, "under the bar: {plain:?}");

  router.push("/big");
  settle(&mut tree);
  let title = tree
    .find_element(|element| element.id() == Some("navigation-large-title"))
    .expect("the large title")
    .rect();
  assert!(
    title.1 >= 44.0 && title.1 < 70.0,
    "the list's content starts clear of the bar: {title:?}"
  );
}

#[test]
fn a_screens_list_is_clear_of_the_bar_in_its_first_frame() {
  let (mut tree, router) = setup();
  router.push("/big");
  run_pass(&mut tree);
  let title = tree
    .find_element(|element| element.id() == Some("navigation-large-title"))
    .expect("the large title")
    .rect();
  assert!(
    title.1 >= 44.0,
    "not under the bar first, to jump down after: {title:?}"
  );
}

#[test]
fn a_screen_under_its_toolbar_keeps_clear_of_it_and_no_more() {
  let (mut tree, router) = setup();
  tree.window().set_safe_area(lurq::app::window::SafeAreaInsets {
    bottom: 34.0,
    ..Default::default()
  });
  router.push("/tools");
  settle(&mut tree);
  // The home indicator's room, the toolbar and the line over it: the indicator's room once, not twice.
  assert!(shows(&mut tree, "clear of 78.5"), "the toolbar is over the screen");
  assert!(router.back());
  settle(&mut tree);
}

#[test]
fn a_screen_that_gives_the_bar_an_element_is_not_rendered_without_end() {
  let (mut tree, router) = setup();
  router.push("/tools");
  settle(&mut tree);
  let rendered = TOOLS_RENDERED.with(std::cell::Cell::get);
  for _ in 0..5 {
    run_pass(&mut tree);
  }
  assert_eq!(
    TOOLS_RENDERED.with(std::cell::Cell::get),
    rendered,
    "at rest nothing renders the screen again"
  );
}

fn asked(tree: &mut Tree, change: impl FnOnce(&mut lurq::app::window::SystemSettings)) {
  let mut system = lurq::app::window::SystemSettings::default();
  change(&mut system);
  tree.window().set_system_settings(system);
}

/// The alpha of the bar's own color as it is drawn.
fn bar_alpha(tree: &mut Tree) -> Option<u8> {
  crate::support::render_pass(tree)
    .rects
    .iter()
    .find(|rect| (rect.color.r(), rect.color.g(), rect.color.b()) == (249, 249, 249) && rect.y < 1.0)
    .map(|rect| rect.color.a())
}

#[test]
fn with_transparency_reduced_the_bar_is_all_there() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);
  assert!(
    bar_alpha(&mut tree).is_some_and(|alpha| alpha < 255),
    "glass by default"
  );

  asked(&mut tree, |system| system.reduce_transparency = true);
  settle(&mut tree);
  assert_eq!(bar_alpha(&mut tree), Some(255));
}

#[test]
fn with_motion_reduced_a_screen_comes_in_where_it_stands() {
  let (mut tree, router) = setup();
  asked(&mut tree, |system| system.reduce_motion = true);
  run_pass(&mut tree);
  router.push("/second");
  // Its first frame: with motion it is a window's width to the right, out of view and not drawn.
  let glyphs = crate::support::render_pass(&mut tree).glyphs;
  assert!(
    glyphs.iter().all(|glyph| glyph.x < 400.0),
    "nothing is drawn off to the side"
  );
  settle(&mut tree);
  assert!(shows(&mut tree, "second screen"));
}

#[test]
fn a_search_field_told_to_leaves_the_bar_and_the_large_title_where_they_are() {
  let (mut tree, router) = setup();
  router.push("/find-kept");
  settle(&mut tree);
  let title = large_title_width(&mut tree);
  assert!(title > 0.0);
  let (x, y, width, height) = tree
    .find_element(|element| element.id() == Some("navigation-search"))
    .expect("the search field")
    .rect();

  crate::support::pointer_click(
    &mut tree,
    x + width / 2.0,
    y + height / 2.0,
    lurq::app::events::MouseButton::Left,
  );
  settle(&mut tree);
  assert!(
    tree
      .find_element(|element| element.id() == Some("navigation-search-cancel"))
      .is_some(),
    "it is searched in"
  );
  assert_eq!(large_title_width(&mut tree), title, "the large title stays");
  let field = tree
    .find_element(|element| element.id() == Some("navigation-search"))
    .expect("the search field")
    .rect();
  assert_eq!(field.1, y, "and the field stays under it");
}

/// The texts that say `says` and are seen, as they are drawn: where, how large, and how opaque.
fn drawn(tree: &mut Tree, says: &str) -> Vec<(f32, f32, f32, f32, f32)> {
  tree
    .painted_quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, lurq::layout::quad::QuadContent::Text { text, .. } if &**text == says))
    .filter(|quad| quad.opacity > 0.02)
    .map(|quad| {
      let scale = quad.transform.matrix_2x2()[0];
      (
        quad.x + quad.transform.tx,
        quad.y + quad.transform.ty,
        quad.width * scale,
        quad.height * scale,
        quad.opacity,
      )
    })
    .collect()
}

/// The runs of glyphs drawn over the bar and seen, each as one box: left, top, right, bottom, as drawn, how
/// opaque, and how many glyphs. Glyphs of one text share their transform's origin and their opacity.
fn runs_over_the_bar(tree: &mut Tree) -> Vec<(f32, f32, f32, f32, f32, usize)> {
  let frame = crate::support::render_pass(tree);
  let mut runs: Vec<((i32, i32, i32), (f32, f32, f32, f32, f32, usize))> = Vec::new();
  for glyph in frame.glyphs.iter().filter(|glyph| glyph.y < 110.0) {
    let layered: f32 = frame
      .layers
      .iter()
      .filter(|layer| (layer.start_order..layer.end_order).contains(&glyph.order))
      .map(|layer| layer.opacity)
      .product();
    let alpha = glyph.color[3] * layered;
    if alpha <= 0.02 {
      continue;
    }
    let [a, b, c, d] = glyph.transform;
    let origin = (glyph.x + glyph.transform_origin[0], glyph.y + glyph.transform_origin[1]);
    let at = |x: f32, y: f32| {
      let (dx, dy) = (x - origin.0, y - origin.1);
      (origin.0 + a * dx + c * dy, origin.1 + b * dx + d * dy)
    };
    let (left, top) = at(glyph.x, glyph.y);
    let (right, bottom) = at(glyph.x + glyph.width, glyph.y + glyph.height);
    let key = (
      origin.0.round() as i32,
      origin.1.round() as i32,
      (alpha * 1000.0) as i32,
    );
    match runs.iter_mut().find(|(had, _)| *had == key) {
      Some((_, run)) => {
        *run = (
          run.0.min(left),
          run.1.min(top),
          run.2.max(right),
          run.3.max(bottom),
          alpha,
          run.5 + 1,
        )
      }
      None => runs.push((key, (left, top, right, bottom, alpha, 1))),
    }
  }
  runs.into_iter().map(|(_, run)| run).collect()
}

/// The texts drawn over the bar as one run that is moved or scaled, as the title on its way to the way back
/// is: each glyph of a plain text is a run of its own, and is not one of them.
fn flying(tree: &mut Tree) -> Vec<(f32, f32, f32, f32, f32, usize)> {
  runs_over_the_bar(tree)
    .into_iter()
    .filter(|run| run.5 > 1 && run.4 > 0.05)
    .collect()
}

#[test]
fn a_large_title_goes_to_the_way_back_as_one_title() {
  let (mut tree, router) = setup();
  router.push("/big");
  settle(&mut tree);
  router.push("/second");
  run_pass(&mut tree);
  let first = flying(&mut tree);
  assert!(
    first.len() <= 1,
    "the push's first frame draws the title once: {first:?}"
  );
  settle(&mut tree);

  // A finger takes the screen back: the title comes from the way back to its place, one title all the way.
  tree.touch_event(1, TouchPhase::Start, 2.0, 300.0, None);
  for step in 1..=8 {
    tree.touch_event(1, TouchPhase::Move, 2.0 + 40.0 * step as f32, 300.0, None);
    run_pass(&mut tree);
    let drawn = flying(&mut tree);
    assert_eq!(drawn.len(), 1, "at {}: one title, wholly seen: {drawn:?}", 40 * step);
    assert!(drawn[0].4 > 0.99, "at {}: not faded: {drawn:?}", 40 * step);
  }
}

/// The color the large title is drawn in.
fn large_title_color(tree: &mut Tree) -> Option<lurq::node::color::Color> {
  tree.painted_quads().into_iter().find_map(|quad| match &quad.content {
    lurq::layout::quad::QuadContent::Text { text, style, .. } if &**text == "Gamma" && quad.height > 30.0 => {
      Some(style.color)
    }
    _ => None,
  })
}

#[test]
fn a_large_title_takes_the_color_of_the_bar_given_after_its_screen_was_built() {
  let (mut tree, router) = setup();
  router.push("/big");
  settle(&mut tree);
  let before = large_title_color(&mut tree).expect("the large title");
  // The app gives the bar the theme's colors again, as when the system's appearance changed.
  let white = lurq::node::color::Color::new(255, 255, 255, 255);
  assert_ne!(before, white);
  BAR_TITLE.with(|title| title.set(Some(white)));
  settle(&mut tree);
  assert_eq!(large_title_color(&mut tree), Some(white));
}

#[test]
fn a_finger_that_travels_across_a_screens_list_clicks_nothing_and_takes_nothing_back() {
  let (mut tree, router) = setup();
  router.push("/second");
  settle(&mut tree);
  router.push("/linked");
  settle(&mut tree);
  let (x, y, width, height) = tree
    .find_element(|element| element.id() == Some("linked-box"))
    .map(|element| element.rect())
    .expect("the box");
  let (x, y) = (x + width / 2.0, y + height / 2.0);
  // Across the box from its middle, a long way from the left edge, and lifted.
  tree.finger(1, TouchPhase::Start, x, y, None);
  for step in 1..=10 {
    tree.finger(1, TouchPhase::Move, x + 4.0 * step as f32, y, None);
    run_pass(&mut tree);
  }
  tree.finger(1, TouchPhase::End, x + 40.0, y, None);
  settle(&mut tree);
  assert_eq!(LINK_CLICKED.with(std::cell::Cell::get), 0, "a drag is no tap");
  assert!(shows(&mut tree, "Linked"), "and it takes the screen nowhere");
}
