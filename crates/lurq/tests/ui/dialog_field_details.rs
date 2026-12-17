//! A dialog's mark before its title, its note at the footer's start and its confirm on Enter; a field's error icon
//! and its control at the row's end.

use std::sync::{
  Arc,
  atomic::{AtomicUsize, Ordering},
};

use lurq::{
  app::{App, ctx::Ctx},
  components::{Column, Row, TextInput},
  core::Signal,
  node::Element,
  ui::{Button, Dialog, Field, Input, Switch, icons},
};

use super::stage::Stage;

fn stage(scene: impl Fn(&mut Ctx) -> Element + Send + Sync + 'static) -> Stage {
  let mut stage = Stage::in_app(App::new(), scene);
  stage.tree.resize(400, 300);
  stage.pass();
  stage
}

fn counter() -> (Arc<AtomicUsize>, impl Fn() + Send + Sync + Clone + 'static) {
  let count = Arc::new(AtomicUsize::new(0));
  let counted = count.clone();
  (count, move || {
    counted.fetch_add(1, Ordering::SeqCst);
  })
}

fn count(counter: &AtomicUsize) -> usize {
  counter.load(Ordering::SeqCst)
}

#[test]
fn a_dialog_has_a_mark_before_its_title_and_a_note_before_its_buttons() {
  let mut stage = stage(|_| {
    Column::new()
      .size(400.0, 300.0)
      .child(
        Dialog::new(Signal::new(true))
          .title("Delete connection?")
          .icon(icons::TRASH)
          .note("Nothing is deleted yet")
          .note_icon(icons::INFO)
          .footer(Button::new("Delete").id("delete"))
          .inline(true)
          .id("d"),
      )
      .into()
  });
  let ids = stage.ids();
  for id in ["d-mark", "d-icon", "d-note", "d-note_icon"] {
    assert!(ids.iter().any(|held| held == id), "{id} in {ids:?}");
  }
  let (mark_x, _, mark_width, _) = stage.bounds("d-mark");
  let title = stage.text_quad("Delete connection?").expect("the title");
  assert!(mark_x + mark_width <= title.x, "the mark before the title");
  let note = stage.text_quad("Nothing is deleted yet").expect("the note");
  let (delete_x, ..) = stage.bounds("delete");
  let (panel_x, ..) = stage.bounds("d");
  assert!(note.x + note.width <= delete_x, "the note before the buttons");
  assert!(
    note.x - panel_x < 60.0,
    "the note at the footer's start: {} from the panel",
    note.x - panel_x
  );
}

#[test]
fn a_dialog_given_media_draws_it_in_place_of_the_icon() {
  let stage = stage(|_| {
    Column::new()
      .size(400.0, 300.0)
      .child(
        Dialog::new(Signal::new(true))
          .title("Bind a server")
          .icon(icons::TRASH)
          .media(Row::new().size(20.0, 20.0).id("tile"))
          .inline(true)
          .id("d"),
      )
      .into()
  });
  let ids = stage.ids();
  assert!(
    ids.iter().any(|id| id == "tile") && !ids.iter().any(|id| id == "d-icon"),
    "{ids:?}"
  );
}

/// A dialog over the window that confirms on Enter, with a field of one line, one of several, and a button.
fn confirming() -> (Stage, Arc<AtomicUsize>, Arc<AtomicUsize>) {
  let (confirmed, confirm) = counter();
  let (kept, keep) = counter();
  let stage = stage(move |_| {
    let (confirm, keep) = (confirm.clone(), keep.clone());
    Column::new()
      .size(400.0, 300.0)
      .child(
        Dialog::new(Signal::new(true))
          .title("Rename")
          .child(TextInput::new(Signal::new(String::new())).id("name").width(200.0))
          .child(
            TextInput::new(Signal::new(String::new()))
              .multiline()
              .id("notes")
              .width(200.0),
          )
          .footer(Button::new("Keep").id("keep").on_click(move |_| keep()))
          .on_confirm(move || confirm())
          .id("d"),
      )
      .into()
  });
  (stage, confirmed, kept)
}

#[test]
fn enter_confirms_a_dialog_from_a_field_of_one_line() {
  let (mut stage, confirmed, kept) = confirming();
  stage.click("name");
  stage.key("Enter");
  assert_eq!((count(&confirmed), count(&kept)), (1, 0));
}

#[test]
fn enter_presses_a_focused_button_and_starts_a_line_in_a_field_of_several_and_does_not_confirm() {
  let (mut stage, confirmed, kept) = confirming();
  stage.click("keep");
  let pressed = count(&kept);
  stage.key("Enter");
  assert_eq!(count(&kept), pressed + 1, "Enter presses the focused button");
  stage.click("notes");
  stage.key("Enter");
  assert_eq!(count(&confirmed), 0, "neither confirms");
}

#[test]
fn a_field_shows_its_error_icon_only_while_invalid() {
  let mut stage = stage(|_| {
    Column::new()
      .size(400.0, 300.0)
      .child(
        Field::new("Email", Input::new(Signal::new(String::new())))
          .error("Enter a full email address.")
          .error_icon(icons::ALERT_CIRCLE)
          .id("email"),
      )
      .child(
        Field::new("Name", Input::new(Signal::new(String::new())))
          .description("Shown in the title bar.")
          .error_icon(icons::ALERT_CIRCLE)
          .id("name"),
      )
      .into()
  });
  let ids = stage.ids();
  assert!(ids.iter().any(|id| id == "email-icon"), "{ids:?}");
  assert!(!ids.iter().any(|id| id == "name-icon"), "{ids:?}");
  let (icon_x, _, icon_width, _) = stage.bounds("email-icon");
  let words = stage.text_quad("Enter a full email address.").expect("the error");
  assert!(icon_x + icon_width <= words.x, "the icon before the words");
}

#[test]
fn a_field_with_its_control_at_the_end_has_its_words_on_the_left() {
  let mut stage = stage(|_| {
    Column::new()
      .size(400.0, 300.0)
      .child(
        Field::new("Sounds", Switch::new("Sounds").label_hidden(true).id("sounds-switch"))
          .description("Play a sound when a run ends.")
          .control_end(true)
          .full_width(true)
          .id("sounds"),
      )
      .into()
  });
  let label = stage.text_quad("Sounds").expect("the label");
  let description = stage
    .text_quad("Play a sound when a run ends.")
    .expect("the description");
  let (switch_x, switch_y, switch_width, switch_height) = stage.bounds("sounds-switch");
  let (field_x, field_y, field_width, field_height) = stage.bounds("sounds");
  assert!((label.x - description.x).abs() < 0.5, "one over the other");
  assert!(description.y > label.y, "the description under the label");
  assert!(
    description.x + description.width <= switch_x,
    "the words before the control"
  );
  assert!(
    ((switch_x + switch_width) - (field_x + field_width)).abs() < 0.5,
    "the control at the row's end"
  );
  let middle = |at: f32, height: f32| at + height / 2.0;
  assert!(
    (middle(switch_y, switch_height) - middle(field_y, field_height)).abs() < 1.0,
    "the control in the middle of the row's height"
  );
}

#[test]
fn a_dialog_puts_its_mark_on_the_title_row_and_the_description_under_both_where_told() {
  let shown = |with_title: bool| {
    let mut stage = stage(move |_| {
      Column::new()
        .size(400.0, 300.0)
        .child(
          Dialog::new(Signal::new(true))
            .title("Run git init?")
            .description("The folder is not a repository yet, and the project needs one.")
            .icon(icons::FOLDER)
            .close_button(true)
            .mark_with_title(with_title)
            .inline(true)
            .id("d"),
        )
        .into()
    });
    let (mark_x, mark_y, _, mark_height) = stage.bounds("d-mark");
    let title = stage.text_quad("Run git init?").expect("the title");
    let description = stage
      .text_quad("The folder is not a repository yet, and the project needs one.")
      .or_else(|| stage.text_quad("The folder is not a repository yet, and the project"))
      .expect("the description");
    (mark_x, mark_y, mark_height, title, description)
  };
  // Beside both, unless told.
  let (mark_x, _, _, title, description) = shown(false);
  assert!(description.x > mark_x + 32.0, "the description after the mark");
  assert!((description.x - title.x).abs() < 0.5);
  // On the title's row: the title level with the mark's middle, the description under them from the mark's start.
  let (mark_x, mark_y, mark_height, title, description) = shown(true);
  let middle = mark_y + mark_height / 2.0;
  assert!(
    (title.y + title.height / 2.0 - middle).abs() < 2.0,
    "level with the mark: {} and {middle}",
    title.y + title.height / 2.0
  );
  assert!(
    (description.x - mark_x).abs() < 0.5,
    "from the mark's start: {}",
    description.x
  );
  assert!(description.y >= mark_y + mark_height, "under the mark");
}

#[test]
fn a_field_puts_an_action_on_its_descriptions_line_after_its_words() {
  use lurq::ui::Link;
  let (pressed, press) = counter();
  let mut stage = stage(move |_| {
    let press = press.clone();
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(
        Field::new("Key", Input::new(Signal::new("KON".to_owned())))
          .warning(true)
          .description("Taken by Kontur ·")
          .description_action(Link::new("Use KON2").on_click(move |_| press()).id("use"))
          .id("key"),
      )
      .into()
  });
  // The words wrap across the field, each laid out by itself: the action is after the last.
  assert!(stage.paints("Taken "), "the first word");
  let words = stage.text_quad("·").expect("the last word");
  let (link_x, link_y, _, link_height) = stage.bounds("use");
  assert!(
    (link_x - (words.x + words.width) - 6.0).abs() < 0.5,
    "6 after the words: {} and {}",
    link_x,
    words.x + words.width
  );
  assert!(
    (link_y + link_height / 2.0 - (words.y + words.height / 2.0)).abs() < 2.0,
    "on their line"
  );
  stage.click("use");
  assert_eq!(count(&pressed), 1, "and it is pressed");
}

// Issue #335: a long error beside its action wraps across the field's width, the action after its last line; or
// stays on one line, cut, the action after it.
const TAKEN: &str = "Taken by Customer onboarding analytics and reporting pipeline for the enterprise tier ·";

fn taken(wraps: bool) -> Stage {
  use lurq::ui::Link;
  stage(move |_| {
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(
        Column::new().width(200.0).child(
          Field::new("Key", Input::new(Signal::new("KON".to_owned())))
            .error(TAKEN)
            .error_icon(icons::ALERT_CIRCLE)
            .description_action(Link::new("Use KON2").on_click(|_| {}).id("use"))
            .description_wraps(wraps)
            .id("key"),
        ),
      )
      .into()
  })
}

#[test]
fn a_long_error_wraps_across_the_field_and_its_action_follows_the_last_line() {
  let mut stage = taken(true);
  let (field_x, _, field_width, _) = stage.bounds("key");
  let first = stage.text_quad("Taken ").expect("the first word");
  let next = stage.text_quad("analytics ").expect("a word of the second line");
  assert!(next.y > first.y, "the words go on to the next lines");
  assert!(
    (next.x - field_x).abs() < 0.5,
    "a later line starts at the field's start"
  );
  let full = stage.text_quad("onboarding ").expect("the first line's last word");
  let (use_x, use_y, use_width, use_height) = stage.bounds("use");
  // A column beside the action ends where the action would start at the field's end; where the first line ends
  // past it depends on the system's font.
  assert!(
    full.y == first.y && full.x + full.width > field_x + field_width - use_width,
    "the first line is as wide as the field, not a column beside the action"
  );
  let last = stage.text_quad("·").expect("the last word");
  assert!(use_x >= last.x + last.width, "the action after the last word");
  assert!(
    (use_y + use_height / 2.0 - (last.y + last.height / 2.0)).abs() < 2.0,
    "on the last line"
  );
  assert!(use_x + use_width <= field_x + field_width + 0.5, "in the field");
}

#[test]
fn a_long_error_on_one_line_is_cut_and_its_action_follows() {
  let mut stage = taken(false);
  let (field_x, _, field_width, _) = stage.bounds("key");
  let words = stage.cut_text_quad(TAKEN).expect("the words, cut");
  assert!(!stage.paints(TAKEN), "not whole");
  let (use_x, use_y, use_width, use_height) = stage.bounds("use");
  assert!(use_x >= words.x + words.width - 0.5, "the action after the words");
  assert!(
    (use_y + use_height / 2.0 - (words.y + words.height / 2.0)).abs() < 2.0,
    "on their line"
  );
  assert!(use_x + use_width <= field_x + field_width + 0.5, "in the field");
}

// Issue #347: a description cut on its one line says its whole words in a tooltip while it is cut, and a ref to them
// says whether they are.
#[test]
fn a_cut_description_is_said_whole_in_a_tooltip_and_its_ref_says_it_is_cut() {
  use std::time::Duration;

  use lurq::{core::ElementRef, layout::quad::QuadContent, ui::Link};
  let said = |stage: &Stage, content: &str| {
    stage
      .quads()
      .into_iter()
      .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
      .count()
  };
  let field = |tooltip: bool, words: ElementRef| {
    Field::new("Key", Input::new(Signal::new("KON".to_owned())))
      .description(TAKEN)
      .description_action(Link::new("Use KON2").on_click(|_| {}))
      .description_wraps(false)
      .description_ref(words)
      .description_tooltip_when_cut(tooltip)
  };
  let (cut, silent) = (ElementRef::new(), ElementRef::new());
  let (held_cut, held_silent) = (cut.clone(), silent.clone());
  let mut stage = stage(move |_| {
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .spacing(24.0)
      .child(Column::new().width(200.0).child(field(true, held_cut.clone())))
      .child(Column::new().width(200.0).child(field(false, held_silent.clone())))
      .into()
  });
  assert!(cut.text_cut() && silent.text_cut(), "the refs say the words are cut");
  assert_eq!(said(&stage, TAKEN), 0, "nothing says them whole at rest");

  stage.own_timers();
  let words = silent.bounds();
  stage.tree.mouse_move(words.x + 10.0, words.y + words.height / 2.0);
  stage.tick_timers(Duration::from_secs(2));
  stage.pass();
  assert_eq!(said(&stage, TAKEN), 0, "a field told not to says nothing");

  let words = cut.bounds();
  stage.tree.mouse_move(words.x + 10.0, words.y + words.height / 2.0);
  stage.tick_timers(Duration::from_secs(4));
  stage.pass();
  assert_eq!(said(&stage, TAKEN), 1, "its tooltip says them whole");
}
