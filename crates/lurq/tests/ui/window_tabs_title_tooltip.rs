//! A window tab whose title is cut says it whole in a tooltip while it is cut (issue #368): the label, or the words
//! the app gave the tab in its place; a title that is whole shows none.

use std::time::Duration;

use lurq::{
  core::Signal,
  layout::quad::QuadContent,
  ui::{WindowTab, WindowTabs, icons},
};

use super::{stage::Stage, window_tabs::wide};

/// A stage of `tabs` at the top of a window of 800 by 300, as a title bar holds them: there is room under them.
fn staged<T: Clone + PartialEq + Send + Sync + 'static>(
  tabs: impl Fn() -> WindowTabs<T> + Send + Sync + 'static,
) -> Stage {
  wide(move |_| {
    lurq::components::Column::new()
      .size(800.0, 300.0)
      .padding(8.0)
      .child(tabs())
      .into()
  })
}

const LONG: &str = "a_file_whose_name_is_much_longer_than_a_tab.rs";
const WORDS: &str = "lurq: a file whose name is much longer than a tab";

/// How many times the text `content` is painted whole.
fn said(stage: &Stage, content: &str) -> usize {
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
    .count()
}

/// The pointer rests on `id` until a tooltip's delay is long over.
fn rest_on(stage: &mut Stage, id: &str, at: &mut u64) {
  *at += 2;
  stage.hover(id);
  stage.tick_timers(Duration::from_secs(*at));
  stage.pass();
}

#[test]
fn a_cut_title_is_said_whole_in_a_tooltip_and_a_whole_one_is_not() {
  let mut stage = staged(|| {
    WindowTabs::controlled(
      0,
      [
        WindowTab::new(0, LONG).icon(icons::FILE_CODE).id("long"),
        WindowTab::new(1, "blur.rs").icon(icons::FILE_CODE).id("short"),
      ],
      |_| {},
    )
  });
  assert!(stage.cut_text_quad(LONG).is_some(), "the long title is painted, cut");
  assert_eq!(said(&stage, LONG), 0, "nothing says it whole at rest");
  stage.own_timers();
  let mut at = 0;

  rest_on(&mut stage, "short", &mut at);
  assert_eq!(said(&stage, "blur.rs"), 1, "no tooltip over a title that is whole");

  rest_on(&mut stage, "long", &mut at);
  assert_eq!(said(&stage, LONG), 1, "its tooltip says it whole");
  let (_, y, _, height) = stage.bounds("long");
  let tooltip = stage.text_quad(LONG).expect("the tooltip's text");
  assert!(
    tooltip.y >= y + height,
    "under the tab, as a title bar has no room over it"
  );
}

#[test]
fn a_mounted_strip_says_a_cut_title_whole_too() {
  let value = Signal::new(0u8);
  let mut stage = wide(move |ctx| {
    lurq::components::Column::new()
      .size(800.0, 300.0)
      .padding(8.0)
      .child(
        WindowTabs::new(
          value.clone(),
          [WindowTab::new(0, LONG).id("long"), WindowTab::new(1, "blur.rs")],
        )
        .mount(ctx),
      )
      .into()
  });
  stage.own_timers();
  let mut at = 0;
  rest_on(&mut stage, "long", &mut at);
  assert_eq!(said(&stage, LONG), 1);
}

#[test]
fn the_words_a_tab_was_given_are_said_in_place_of_its_title_while_it_is_cut() {
  let mut stage = staged(|| {
    WindowTabs::controlled(
      0,
      [
        WindowTab::new(0, LONG).tooltip(WORDS).id("long"),
        WindowTab::new(1, "blur.rs").tooltip("src/render/blur.rs").id("short"),
      ],
      |_| {},
    )
  });
  stage.own_timers();
  let mut at = 0;

  rest_on(&mut stage, "long", &mut at);
  assert_eq!(said(&stage, WORDS), 1, "the app's words, in place of the title");
  assert_eq!(said(&stage, LONG), 0, "and not the title beside them");

  rest_on(&mut stage, "short", &mut at);
  assert_eq!(
    said(&stage, "src/render/blur.rs"),
    0,
    "a title that is whole shows no tooltip"
  );
}

#[test]
fn a_strip_told_not_to_says_no_title_in_a_tooltip() {
  let mut stage = staged(|| {
    WindowTabs::controlled(
      0,
      [
        WindowTab::new(0, LONG).id("long"),
        WindowTab::new(1, LONG).tooltip(WORDS).id("worded"),
      ],
      |_| {},
    )
    .title_tooltip_when_cut(false)
  });
  stage.own_timers();
  let mut at = 0;
  rest_on(&mut stage, "long", &mut at);
  assert_eq!(said(&stage, LONG), 0);
  rest_on(&mut stage, "worded", &mut at);
  assert_eq!(said(&stage, WORDS), 0, "its own words neither");
}

#[test]
fn a_tab_of_its_icon_alone_says_the_words_it_was_given_and_nothing_without_them() {
  let mut stage = staged(|| {
    WindowTabs::controlled(
      1,
      [
        WindowTab::new(0, "Home")
          .icon(icons::FILE_CODE)
          .icon_only(true)
          .tooltip("Every project")
          .id("home"),
        WindowTab::new(1, "Pinned")
          .icon(icons::FILE_CODE)
          .icon_only(true)
          .id("pinned"),
      ],
      |_| {},
    )
  });
  stage.own_timers();
  let mut at = 0;
  rest_on(&mut stage, "pinned", &mut at);
  assert_eq!(
    said(&stage, "Pinned"),
    0,
    "a label that is not drawn is not said by itself"
  );
  rest_on(&mut stage, "home", &mut at);
  assert_eq!(said(&stage, "Every project"), 1, "the app's words are");
}

#[test]
fn a_tab_keeps_its_width_and_its_place_with_its_tooltip() {
  let widths = |tooltips: bool| {
    let mut stage = staged(move || {
      WindowTabs::controlled(
        0,
        [
          WindowTab::new(0, LONG).id("long"),
          WindowTab::new(1, "blur.rs").id("short"),
        ],
        |_| {},
      )
      .title_tooltip_when_cut(tooltips)
    });
    (stage.bounds("long"), stage.bounds("short"))
  };
  assert_eq!(
    widths(true),
    widths(false),
    "the tooltip takes no room and moves nothing"
  );
}
