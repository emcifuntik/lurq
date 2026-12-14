//! The search row of a select's open list (#360): an input at the top of the list that has the focus while the
//! list is open and filters the options by what is typed.

use lurq::{
  components::{Column, SelectOption},
  core::Signal,
  ui::{Input, Select},
};

use super::stage::Stage;

/// The branches the selects here choose from: two groups, with a second line on one branch.
fn branches() -> Vec<SelectOption<u8>> {
  vec![
    SelectOption::new(0, "main").group("Local"),
    SelectOption::new(1, "develop"),
    SelectOption::new(2, "feature/select-search").detail("Opened by Marta"),
    SelectOption::new(3, "origin/main").group("Remote"),
    SelectOption::new(4, "origin/release").disabled(true),
    SelectOption::new(5, "origin/hotfix"),
  ]
}

/// A page with an input, a searchable select of the branches bound to `value`, as `dress` makes it, and an input
/// under it that Tab goes on to.
fn page(value: &Signal<u8>, dress: impl Fn(Select<u8>) -> Select<u8> + Send + Sync + 'static) -> Stage {
  let (value, before, after) = (value.clone(), Signal::new(String::new()), Signal::new(String::new()));
  Stage::new(move |_| {
    Column::new()
      .size(500.0, 500.0)
      .padding(8.0)
      .spacing(12.0)
      .child(Input::new(before.clone()).id("before"))
      .child(dress(
        Select::new(value.clone(), branches()).searchable(true).id("branch"),
      ))
      .child(Input::new(after.clone()).id("after"))
      .into()
  })
}

fn is_open(stage: &mut Stage) -> bool {
  stage
    .tree
    .get_element_by_id_mut("branch")
    .and_then(|element| element.as_select())
    .is_some_and(|select| select.is_open())
}

fn focused(stage: &Stage) -> Option<String> {
  stage
    .tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned))
}

/// What the search row's input holds.
fn typed(stage: &mut Stage) -> String {
  stage
    .tree
    .get_element_by_id_mut("branch-search-input")
    .and_then(|element| element.as_text_input())
    .map(|input| input.value())
    .expect("the search row's input")
}

/// Types `text` a key at a time, as a person does.
fn type_in(stage: &mut Stage, text: &str) {
  for ch in text.chars() {
    stage.key(&ch.to_string());
  }
}

/// How many times the text `content` is painted: the trigger's and the list's are two.
fn painted(stage: &Stage, content: &str) -> usize {
  use lurq::layout::quad::QuadContent;
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
    .count()
}

#[test]
fn the_open_list_has_a_search_row_that_has_the_focus() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  assert!(!stage.paints("Search"), "a closed select draws no search row");

  stage.click("branch");
  assert!(is_open(&mut stage));
  assert!(
    stage.paints("Search"),
    "the row says the locale's word while nothing is typed"
  );
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  // Every option is in the list: "main" is the trigger's too.
  assert_eq!(painted(&stage, "main"), 2);
  assert!(stage.paints("develop") && stage.paints("feature/select-search"));

  // The row is over the options, inside the list's panel.
  let search = stage.bounds("branch-search-input");
  let first = stage.text_quad("develop").expect("an option");
  assert!(search.1 < first.y, "the search row is over the options");
}

#[test]
fn what_is_typed_leaves_the_options_that_contain_it_without_regard_to_case() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "MAIN");
  assert_eq!(typed(&mut stage), "MAIN");
  assert!(is_open(&mut stage), "typing keeps the list open");
  // A word in the middle of a label is found: "origin/main".
  assert!(stage.paints("origin/main"));
  assert_eq!(painted(&stage, "main"), 2, "the trigger's and the list's");
  for gone in ["develop", "feature/select-search", "origin/release", "origin/hotfix"] {
    assert!(!stage.paints(gone), "{gone} does not contain what was typed");
  }
}

#[test]
fn the_chosen_option_stays_in_the_trigger_while_the_list_leaves_it_out() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "dev");
  assert_eq!(
    painted(&stage, "main"),
    1,
    "the trigger says what is chosen; the list leaves it out"
  );
  assert!(stage.paints("develop"));
}

#[test]
fn an_option_is_found_by_its_second_line() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "marta");
  assert!(stage.paints("feature/select-search"));
  assert!(!stage.paints("develop"));
}

#[test]
fn a_group_keeps_its_label_only_while_one_of_its_options_is_left() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  assert!(stage.paints("Local") && stage.paints("Remote"));

  type_in(&mut stage, "hot");
  assert!(stage.paints("origin/hotfix"));
  assert!(stage.paints("Remote"), "the group of the option left keeps its label");
  assert!(!stage.paints("Local"), "a group with no option left has no label");

  // The option that starts its group is left out: the first of the group that is left is under the label.
  let label = stage.text_quad("Remote").expect("the group's label");
  let option = stage.text_quad("origin/hotfix").expect("the option");
  assert!(label.y < option.y);
}

#[test]
fn the_list_says_when_nothing_matches() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  assert!(!stage.paints("No results"));
  type_in(&mut stage, "zzz");
  assert!(stage.paints("No results"));
  assert!(!stage.paints("develop") && !stage.paints("Local"));
  assert!(is_open(&mut stage));
  // Enter with nothing to choose closes the list and changes nothing.
  stage.key("Enter");
  assert!(!is_open(&mut stage));
  assert_eq!(value.get(), 0);

  let mut told = page(&value, |select| select.empty_text("No such branch"));
  told.click("branch");
  type_in(&mut told, "zzz");
  assert!(told.paints("No such branch") && !told.paints("No results"));
}

#[test]
fn the_arrows_and_enter_work_on_the_options_left() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  // "origin/": three options are left, the second of which cannot be chosen.
  type_in(&mut stage, "origin/");
  // The first left is highlighted as it is typed: Down goes over the disabled one to the last.
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(
    value.get(),
    5,
    "Down from origin/main passes origin/release, which is disabled"
  );
  assert!(!is_open(&mut stage));
  assert_eq!(
    focused(&stage).as_deref(),
    Some("branch"),
    "the focus is the select's again"
  );

  // Enter chooses the first option left, which typing highlighted.
  stage.key("Enter");
  assert!(is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  assert_eq!(typed(&mut stage), "", "what was typed went as the list closed");
  assert!(stage.paints("develop"), "the list opens with every option again");
  type_in(&mut stage, "dev");
  stage.key("Enter");
  assert_eq!(value.get(), 1);

  // Up from the first option left stays on it.
  stage.key("Enter");
  type_in(&mut stage, "main");
  stage.key("ArrowDown");
  stage.key("ArrowUp");
  stage.key("ArrowUp");
  stage.key("Enter");
  assert_eq!(value.get(), 0);
}

#[test]
fn escape_closes_the_list_and_gives_the_focus_back_to_the_select() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "dev");
  stage.key("Escape");
  assert!(!is_open(&mut stage));
  assert_eq!(value.get(), 0, "Escape chooses nothing");
  assert_eq!(focused(&stage).as_deref(), Some("branch"));
  // The select has the keys again: Down opens its list.
  stage.key("ArrowDown");
  assert!(is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
}

#[test]
fn tab_closes_the_list_and_goes_on_from_the_select() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "dev");
  stage.key("Tab");
  assert!(!is_open(&mut stage));
  assert_eq!(value.get(), 0);
  assert_eq!(focused(&stage).as_deref(), Some("after"));
}

#[test]
fn a_press_on_an_option_chooses_it_and_gives_the_focus_back() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  type_in(&mut stage, "hot");
  let option = stage.text_quad("origin/hotfix").expect("the option left");
  let (x, y) = (option.x + 2.0, option.y + 2.0);
  stage.tree.mouse_move(x, y);
  stage.tree.mouse_down(x, y, lurq::app::events::MouseButton::Left);
  stage.tree.mouse_up(x, y, lurq::app::events::MouseButton::Left);
  stage.pass();
  assert_eq!(value.get(), 5);
  assert!(!is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch"));
}

#[test]
fn a_press_in_the_search_row_keeps_the_list_open() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select);
  stage.click("branch");
  stage.click("branch-search-input");
  assert!(is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  type_in(&mut stage, "dev");
  assert_eq!(typed(&mut stage), "dev");
}

#[test]
fn the_row_says_its_own_placeholder_which_makes_the_select_searchable() {
  let value = Signal::new(0u8);
  let mut stage = Stage::new(move |_| {
    Column::new()
      .size(500.0, 500.0)
      .padding(8.0)
      .child(
        Select::new(value.clone(), branches())
          .search_placeholder("Find a branch")
          .id("branch"),
      )
      .into()
  });
  stage.click("branch");
  assert!(stage.paints("Find a branch") && !stage.paints("Search"));
}

#[test]
fn a_select_that_takes_no_focus_gives_it_back_to_what_had_it() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select.focusable(false));
  stage.click("before");
  assert_eq!(focused(&stage).as_deref(), Some("before"));
  stage.click("branch");
  assert!(is_open(&mut stage));
  assert_eq!(
    focused(&stage).as_deref(),
    Some("branch-search-input"),
    "the search row is typed in: it takes the focus while the list is open"
  );
  type_in(&mut stage, "dev");
  stage.key("Enter");
  assert_eq!(value.get(), 1);
  assert_eq!(
    focused(&stage).as_deref(),
    Some("before"),
    "the focus goes back to what had it"
  );
}

#[test]
fn a_select_that_is_not_searchable_has_no_row_and_keeps_its_keys() {
  let value = Signal::new(0u8);
  let mut stage = Stage::new({
    let value = value.clone();
    move |_| {
      Column::new()
        .size(500.0, 500.0)
        .padding(8.0)
        .child(Select::new(value.clone(), branches()).id("branch"))
        .into()
    }
  });
  stage.click("branch");
  assert!(!stage.paints("Search"));
  assert_eq!(focused(&stage).as_deref(), Some("branch"));
  // A letter jumps to the option that starts with it, as before.
  stage.key("d");
  stage.key("Enter");
  assert_eq!(value.get(), 1);
}

#[test]
fn the_search_row_stays_while_the_options_scroll_under_it() {
  let value = Signal::new(0u8);
  let mut stage = Stage::new({
    let value = value.clone();
    move |_| {
      Column::new()
        .size(500.0, 600.0)
        .padding(8.0)
        .child(
          Select::new(value.clone(), (0..30u8).map(|n| (n, format!("Branch {n:02}"))))
            .searchable(true)
            .id("branch"),
        )
        .into()
    }
  });
  stage.click("branch");
  let row = stage.bounds("branch-search-input");
  // The first Down highlights the chosen option, the first; the others go to the last.
  for _ in 0..30 {
    stage.key("ArrowDown");
  }
  assert_eq!(
    stage.bounds("branch-search-input"),
    row,
    "the row does not scroll with the options"
  );
  let last = stage
    .text_quad("Branch 29")
    .expect("the highlighted option is scrolled into view");
  assert!(last.y > row.1 + row.3, "the options scroll under the row, not over it");
  stage.key("Enter");
  assert_eq!(value.get(), 29);
}

// The engine's select: an option the list leaves out is passed by the keys and by the letters typed, and the
// field still shows it while it is chosen.
#[test]
fn the_engines_list_leaves_a_hidden_option_out_and_its_keys_pass_it_by() {
  use lurq::components::Select as EngineSelect;
  let value = Signal::new(1u8);
  let mut stage = Stage::new({
    let value = value.clone();
    move |_| {
      Column::new()
        .size(500.0, 500.0)
        .padding(8.0)
        .child(
          lurq::node::Element::from(
            EngineSelect::new(value.clone())
              .options([
                SelectOption::new(0, "Alpha"),
                SelectOption::new(1, "Beta").hidden(true),
                SelectOption::new(2, "Bravo"),
                SelectOption::new(3, "Charlie").group("Later").hidden(true),
                SelectOption::new(4, "Delta"),
              ])
              .width(240.0),
          )
          .id("engine"),
        )
        .into()
    }
  });
  stage.click("engine");
  assert_eq!(
    painted(&stage, "Beta"),
    1,
    "the field says the chosen option; the list leaves it out"
  );
  assert!(!stage.paints("Charlie"));
  assert!(
    stage.paints("Later"),
    "the group's label is over the first of its options that is shown"
  );
  let (label, delta) = (stage.text_quad("Later").unwrap(), stage.text_quad("Delta").unwrap());
  assert!(label.y < delta.y);

  // "b" goes to Bravo, not to Beta, which is not in the list.
  stage.key("b");
  stage.key("Enter");
  assert_eq!(value.get(), 2);

  // Down from Bravo passes Charlie.
  stage.key("Enter");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(value.get(), 4);
}

// A list that fades out as it closes is kept until its exit ends, with the search row in it: the focus is the
// select's as it closes all the same, and the row is typed in again as the list comes back.
#[test]
fn a_list_that_leaves_with_an_exit_gives_the_focus_back_as_it_closes() {
  use lurq::{
    app::theme::{MotionDuration, MotionEasing},
    ui::{FADE_IN, FADE_OUT, PartAnimation, SelectPart},
  };
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| {
    select.style(SelectPart::Panel, |s| {
      s.enter(PartAnimation::new(FADE_IN, MotionDuration::Base, MotionEasing::Enter))
        .exit(PartAnimation::new(FADE_OUT, MotionDuration::Base, MotionEasing::Exit))
    })
  });
  stage.click("branch");
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  type_in(&mut stage, "dev");
  stage
    .tree
    .key_down("Escape".to_owned(), "Escape".to_owned(), false, false, false);
  stage
    .tree
    .key_up("Escape".to_owned(), "Escape".to_owned(), false, false, false);
  // One frame: the list has begun to leave.
  stage.frame();
  assert!(!is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch"));
  // Opened again before its exit ended: the row has the focus again.
  stage
    .tree
    .key_down("Enter".to_owned(), "Enter".to_owned(), false, false, false);
  stage
    .tree
    .key_up("Enter".to_owned(), "Enter".to_owned(), false, false, false);
  stage.frame();
  assert!(is_open(&mut stage));
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  type_in(&mut stage, "dev");
  stage.key("Enter");
  assert_eq!(value.get(), 1);
  assert_eq!(focused(&stage).as_deref(), Some("branch"));
}

#[test]
fn tab_from_the_row_of_a_select_that_takes_no_focus_goes_on_from_what_had_it() {
  let value = Signal::new(0u8);
  let mut stage = page(&value, |select| select.focusable(false));
  stage.click("before");
  stage.click("branch");
  assert_eq!(focused(&stage).as_deref(), Some("branch-search-input"));
  stage.key("Tab");
  assert!(!is_open(&mut stage));
  // The select is no stop of Tab: from the input before it, Tab comes to the one after it.
  assert_eq!(focused(&stage).as_deref(), Some("after"));
}
