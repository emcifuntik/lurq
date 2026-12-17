//! `focusable(false)` on the controls of the design system: the control takes no focus, by a press, by Tab or by a
//! request, a press of it still does what it did and leaves the focus where it was, and what the app put in a
//! component is as the app made it.

use std::sync::{
  Arc,
  atomic::{AtomicUsize, Ordering},
};

use lurq::{
  app::{Accelerator, ctx::Ctx, events::MouseButton},
  components::{Column, Row, SelectOption},
  core::{Date, Signal, Time},
  layout::layout_kind::ScrollState,
  node::Element,
  ui::*,
};

use super::stage::Stage;

fn focused(stage: &Stage) -> Option<String> {
  stage
    .tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned))
}

/// A page of a button that takes the focus (`before`), what `control` builds in a box of its own (`box`), and
/// another button (`after`).
fn page(control: impl Fn(&mut Ctx) -> Element + Send + Sync + 'static) -> Stage {
  let mut stage = Stage::new(move |ctx: &mut Ctx| {
    Column::new()
      .size(600.0, 900.0)
      .spacing(8.0)
      .child(Button::new("Before").id("before"))
      // The control's root is `it`: a press in its box is a press on the control, not on a margin round it.
      .child(Row::new().child(Row::new().id("box").child(control(ctx).id("it"))))
      .child(Button::new("After").id("after"))
      .into()
  });
  stage.tree.resize(600, 900);
  stage.pass();
  stage
}

fn press(stage: &mut Stage, x: f32, y: f32) {
  stage.tree.mouse_move(x, y);
  stage.tree.mouse_down(x, y, MouseButton::Left);
  stage.tree.mouse_up(x, y, MouseButton::Left);
  stage.pass();
}

/// Presses all over what the page's box holds, and Tab from `before`: the focus stays on `before` under every
/// press, and Tab goes to `after`, past everything between them.
#[track_caller]
fn takes_no_focus(stage: &mut Stage) {
  sweeps_with_no_focus(stage, false);
}

/// [`takes_no_focus`]; where `floats`, for a bar with room round it that the pointer goes through, a press that
/// lands in that room and drops the focus is no press of the bar.
#[track_caller]
fn sweeps_with_no_focus(stage: &mut Stage, floats: bool) {
  stage.click("before");
  assert_eq!(focused(stage).as_deref(), Some("before"));
  let (x, y, width, height) = stage.bounds("it");
  assert!(width > 0.0 && height > 0.0, "the control is laid out");
  for row in 0..3 {
    for column in 0..7 {
      let at = (
        x + width * (column as f32 + 0.5) / 7.0,
        y + height * (row as f32 + 0.5) / 3.0,
      );
      assert!(at.0 < 600.0 && at.1 < 900.0, "the control is in the window");
      press(stage, at.0, at.1);
      // A press before this one may have made the control smaller (a tab closed): a press that is no longer on
      // it is a press of the page.
      let (now_x, now_y, now_width, now_height) = stage.bounds("it");
      let off = at.0 < now_x || at.0 > now_x + now_width || at.1 < now_y || at.1 > now_y + now_height;
      if (floats || off) && focused(stage).is_none() {
        stage.click("before");
      }
      assert_eq!(
        focused(stage).as_deref(),
        Some("before"),
        "a press at {at:?} moved the focus"
      );
    }
  }
  stage.key("Escape");
  stage.pass();
  if focused(stage).as_deref() != Some("before") {
    stage.click("before");
  }
  stage.key("Tab");
  assert_eq!(focused(stage).as_deref(), Some("after"), "Tab stopped between");
}

/// What `control` builds takes the focus by a press or by Tab when it is not told otherwise: the page tells one
/// that does from one that does not.
#[track_caller]
fn takes_the_focus(stage: &mut Stage) {
  stage.click("before");
  stage.key("Tab");
  assert_ne!(focused(stage).as_deref(), Some("after"), "Tab stops at it");
  assert_ne!(focused(stage).as_deref(), Some("before"));
}

/// Checks a control both ways: as it is built with `true`, a stop of Tab, and with `false`, taking no focus.
#[track_caller]
fn both_ways(control: impl Fn(&mut Ctx, bool) -> Element + Send + Sync + Clone + 'static) {
  let told = control.clone();
  takes_the_focus(&mut page(move |ctx| told(ctx, true)));
  takes_no_focus(&mut page(move |ctx| control(ctx, false)));
}

#[test]
fn a_button_told_so_takes_no_focus_and_is_still_pressed() {
  let pressed = Arc::new(AtomicUsize::new(0));
  let count = pressed.clone();
  let mut stage = page(move |_| {
    let count = count.clone();
    Button::new("Bold")
      .id("bold")
      .focusable(false)
      .on_click(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
      })
      .into()
  });
  takes_no_focus(&mut stage);
  assert_eq!(pressed.load(Ordering::SeqCst), 21, "every press was the button's");
  // A request for it is ignored.
  stage.tree.get_element_by_id_mut("it").expect("the button").focus();
  assert_eq!(focused(&stage).as_deref(), Some("after"));

  // One not told so takes it, as before.
  let mut stage = page(|_| Button::new("Bold").into());
  stage.click("it");
  assert_eq!(focused(&stage).as_deref(), Some("it"));
}

#[test]
fn the_buttons_and_the_marks() {
  both_ways(|_, focusable| Button::new("Save").focusable(focusable).into());
  both_ways(|_, focusable| Link::new("Docs").on_click(|_| {}).focusable(focusable).into());
  both_ways(|_, focusable| Fab::new("New", icons::PLUS).focusable(focusable).into());
  both_ways(|_, focusable| PlayButton::new().focusable(focusable).into());
  both_ways(|_, focusable| Toggle::new("Bold").focusable(focusable).into());
  both_ways(|_, focusable| Chip::new("Draft").focusable(focusable).into());
  both_ways(|_, focusable| Tag::new("Draft").on_remove(|| {}).focusable(focusable).into());
  both_ways(|_, focusable| ColorSwatch::new("#2563eb").on_click(|_| {}).focusable(focusable).into());
  both_ways(|_, focusable| InfoLabel::new("Name").info("What it is").focusable(focusable).into());
  both_ways(|ctx, focusable| {
    InfoLabel::new("Name")
      .info("What it is")
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    BackToTop::new(&ScrollState::new())
      .force_shown(Some(true))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    BackToTop::new(&ScrollState::new())
      .force_shown(Some(true))
      .focusable(focusable)
      .mount(ctx)
  });
}

#[test]
fn the_checks_and_the_choices() {
  both_ways(|_, focusable| Checkbox::new("Agree").focusable(focusable).into());
  both_ways(|_, focusable| Radio::new("Daily").focusable(focusable).into());
  both_ways(|_, focusable| Switch::new("Sync").focusable(focusable).into());
  both_ways(|_, focusable| CheckboxCard::new("Backups").focusable(focusable).into());
  both_ways(|_, focusable| RadioCard::new("Daily").focusable(focusable).into());
  both_ways(|_, focusable| {
    CheckboxGroup::new(Signal::new(vec!["a"]), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    RadioGroup::new(Signal::new("a"), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    ChipGroup::new(Signal::new("a"), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    ToggleGroup::new(Signal::new("a"), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    SegmentedControl::new(Signal::new("a"), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    SegmentedControl::new(Signal::new("a"), [("a", "A"), ("b", "B")])
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    RadioCardGroup::new(
      Signal::new("a"),
      [("a", RadioCard::new("A")), ("b", RadioCard::new("B"))],
    )
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    CheckboxCardGroup::new(
      Signal::new(vec!["a"]),
      [("a", CheckboxCard::new("A")), ("b", CheckboxCard::new("B"))],
    )
    .focusable(focusable)
    .into()
  });
}

#[test]
fn the_sliders_and_the_rating() {
  both_ways(|_, focusable| Slider::new(Signal::new(40.0)).focusable(focusable).into());
  both_ways(|_, focusable| RangeSlider::new(Signal::new((20.0, 60.0))).focusable(focusable).into());
  both_ways(|_, focusable| AngleSlider::new(Signal::new(90.0)).focusable(focusable).into());
  both_ways(|_, focusable| Rating::new(Signal::new(3.0)).focusable(focusable).into());
  both_ways(|ctx, focusable| Rating::new(Signal::new(3.0)).focusable(focusable).mount(ctx));
}

fn text(value: &str) -> Signal<String> {
  Signal::new(value.to_owned())
}

fn themes() -> Vec<(String, &'static str)> {
  vec![("system".to_owned(), "System"), ("light".to_owned(), "Light")]
}

#[test]
fn the_text_fields() {
  both_ways(|_, focusable| Input::new(text("a")).focusable(focusable).into());
  both_ways(|_, focusable| Textarea::new(text("a")).focusable(focusable).into());
  both_ways(|_, focusable| NumberInput::new(Signal::new(4.0)).focusable(focusable).into());
  both_ways(|_, focusable| PasswordInput::new(text("a")).focusable(focusable).into());
  both_ways(|ctx, focusable| PasswordInput::new(text("a")).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| SearchField::new(text("a")).focusable(focusable).into());
  both_ways(|_, focusable| PathField::new(text("a")).focusable(focusable).into());
  both_ways(|ctx, focusable| PathField::new(text("a")).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| {
    ColorField::new(Signal::new(lurq::node::color::Color::from_hex("#2563eb")))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| InputOtp::new(text("12")).focusable(focusable).into());
  both_ways(|_, focusable| TokenInput::new(text("a")).focusable(focusable).into());
  both_ways(|_, focusable| {
    Mentions::new(text("a"), &MentionsController::new())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| Editable::new(text("a")).focusable(focusable).into());
  both_ways(|ctx, focusable| Editable::new(text("a")).focusable(focusable).mount(ctx));
  #[cfg(feature = "markdown")]
  both_ways(|_, focusable| {
    RichTextEditor::new(Signal::new(lurq::components::RichText::plain("a")))
      .focusable(focusable)
      .into()
  });
  #[cfg(feature = "markdown")]
  both_ways(|ctx, focusable| {
    RichTextEditor::new(Signal::new(lurq::components::RichText::plain("a")))
      .focusable(focusable)
      .mount(ctx)
  });
}

#[test]
fn the_fields_of_parts_and_the_selects() {
  let day = Date::new(2026, 12, 3).unwrap();
  both_ways(move |_, focusable| DateField::new(Signal::new(day)).focusable(focusable).into());
  both_ways(move |ctx, focusable| DateField::new(Signal::new(day)).focusable(focusable).mount(ctx));
  let hour = Time::new(14, 2, 0).unwrap();
  both_ways(move |_, focusable| TimeField::new(Signal::new(hour)).focusable(focusable).into());
  both_ways(move |ctx, focusable| TimeField::new(Signal::new(hour)).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| {
    ShortcutRecorder::new(Signal::new(Accelerator::parse("Ctrl+K").unwrap()))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    ShortcutRecorder::new(Signal::new(Accelerator::parse("Ctrl+K").unwrap()))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    Select::new(Signal::new("system".to_owned()), themes())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    Combobox::new(Signal::new("system".to_owned()), themes())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    MultiSelect::new(Signal::new(vec!["system".to_owned()]), themes())
      .focusable(focusable)
      .into()
  });
}

fn day(month: u8, day: u8) -> Date {
  Date::new(2026, month, day).unwrap()
}

/// With what the app put in the box's component, a button `inner`: Tab from `before` stops at it, whatever the
/// component was told of its own focus.
#[track_caller]
fn keeps_the_apps(control: impl Fn(&mut Ctx) -> Element + Send + Sync + 'static) {
  let mut stage = page(control);
  stage.click("before");
  for _ in 0..6 {
    stage.key("Tab");
    if focused(&stage).as_deref() == Some("inner") {
      break;
    }
  }
  assert_eq!(
    focused(&stage).as_deref(),
    Some("inner"),
    "what the app put in it takes the focus"
  );
  stage.click("before");
  stage.click("inner");
  assert_eq!(focused(&stage).as_deref(), Some("inner"), "and a press of it");
}

fn inner() -> Button {
  Button::new("Inner").id("inner")
}

#[test]
fn the_pickers() {
  both_ways(|_, focusable| {
    Calendar::new(Signal::new(Some(day(11, 9))))
      .today(day(11, 9))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    Calendar::new(Signal::new(Some(day(11, 9))))
      .today(day(11, 9))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    DatePicker::new(Signal::new(Some(day(11, 9))))
      .today(day(11, 9))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    DatePicker::new(Signal::new(Some(day(11, 9))))
      .today(day(11, 9))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    DateRangePicker::new(Signal::new(None))
      .today(day(11, 9))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    DateRangePicker::new(Signal::new(None))
      .today(day(11, 9))
      .focusable(focusable)
      .mount(ctx)
  });
  let hour = Time::new(14, 2, 0).unwrap();
  both_ways(move |_, focusable| TimePicker::new(Signal::new(hour)).focusable(focusable).into());
  both_ways(move |ctx, focusable| TimePicker::new(Signal::new(hour)).focusable(focusable).mount(ctx));
  let month = lurq::core::YearMonth::new(2026, 12).unwrap();
  both_ways(move |_, focusable| MonthPicker::new(Signal::new(month)).focusable(focusable).into());
  both_ways(move |ctx, focusable| MonthPicker::new(Signal::new(month)).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| YearPicker::new(Signal::new(2026)).focusable(focusable).into());
  both_ways(|ctx, focusable| YearPicker::new(Signal::new(2026)).focusable(focusable).mount(ctx));
  let blue = lurq::node::color::Color::from_hex("#2563eb");
  both_ways(move |_, focusable| ColorPicker::new(Signal::new(blue)).focusable(focusable).into());
  both_ways(move |_, focusable| {
    SwatchPicker::new(
      Signal::new(blue),
      [
        Swatch::new(blue),
        Swatch::new(lurq::node::color::Color::from_hex("#16a34a")),
      ],
    )
    .focusable(focusable)
    .into()
  });
  let tree = || [TreeItem::new("src", "src").item(TreeItem::new("main", "main.rs"))];
  both_ways(move |_, focusable| Cascader::new(Signal::new("main"), tree()).focusable(focusable).into());
  both_ways(move |ctx, focusable| {
    Cascader::new(Signal::new("main"), tree())
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(move |_, focusable| TreeSelect::new(Signal::new("main"), tree()).focusable(focusable).into());
  both_ways(move |ctx, focusable| {
    TreeSelect::new(Signal::new("main"), tree())
      .focusable(focusable)
      .mount(ctx)
  });
}

#[test]
fn the_files_the_media_and_the_rest() {
  both_ways(|_, focusable| FileUpload::new(Signal::new(Vec::new())).focusable(focusable).into());
  both_ways(|ctx, focusable| FileUpload::new(Signal::new(Vec::new())).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| DropZone::new().focusable(focusable).into());
  both_ways(|ctx, focusable| DropZone::new().focusable(focusable).mount(ctx));
  both_ways(|_, focusable| {
    SignaturePad::new(Signal::new(Signature::default()))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    SignaturePad::new(Signal::new(Signature::default()))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| SeekBar::new(Signal::new(100.0), 250.0).focusable(focusable).into());
  both_ways(|ctx, focusable| SeekBar::new(Signal::new(100.0), 250.0).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| MediaVolume::new(Signal::new(0.5)).focusable(focusable).into());
  both_ways(|ctx, focusable| MediaVolume::new(Signal::new(0.5)).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| {
    CodeBlock::new("fn main() {}")
      .language("rust")
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    CodeBlock::new("fn main() {}")
      .language("rust")
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    Collapsible::new("Done", lurq::components::Text::new("Three tasks"))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    ExpandableTile::new("Team", lurq::components::Text::new("Plans"))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    StatCard::new("Frames per second", "144")
      .on_click(|_| {})
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    Toggletip::new("What is it?")
      .text("It is.")
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    Splitter::new()
      .pane(SplitterPane::new(lurq::components::Text::new("a")).length(120.0))
      .pane(SplitterPane::new(lurq::components::Text::new("b")))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    Splitter::new()
      .pane(SplitterPane::new(lurq::components::Text::new("a")).length(120.0))
      .pane(SplitterPane::new(lurq::components::Text::new("b")))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    // A scroll area with a label is a region Tab stops at.
    ScrollArea::new()
      .height(60.0)
      .label("Log")
      .child(lurq::components::Rect::new(100.0, 400.0))
      .focusable(focusable)
      .into()
  });
}

#[test]
fn what_the_app_put_in_a_container_keeps_its_focus() {
  keeps_the_apps(|_| Collapsible::new("Done", inner()).open(true).focusable(false).into());
  keeps_the_apps(|_| ExpandableTile::new("Team", inner()).open(true).focusable(false).into());
  keeps_the_apps(|_| Reveal::new(true, inner()).focusable(false).into());
  keeps_the_apps(|_| {
    Splitter::new()
      .pane(SplitterPane::new(inner()).length(120.0))
      .pane(SplitterPane::new(lurq::components::Text::new("b")))
      .focusable(false)
      .into()
  });
  keeps_the_apps(|_| ScrollArea::new().height(60.0).child(inner()).focusable(false).into());
}

#[test]
fn the_players() {
  both_ways(|_, focusable| {
    MediaTime::new(84.0, Some(250.0))
      .on_click(|_| {})
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| AudioPlayer::new(Signal::new(0.0), 250.0).focusable(focusable).into());
  both_ways(|ctx, focusable| {
    AudioPlayer::new(Signal::new(0.0), 250.0)
      .focusable(focusable)
      .mount(ctx)
  });
  let tracks = || [AudioQueueItem::new("Night Drive"), AudioQueueItem::new("Paper Boats")];
  both_ways(move |_, focusable| {
    AudioQueue::new(Signal::new(Some(0)), tracks())
      .focusable(focusable)
      .into()
  });
  both_ways(move |ctx, focusable| {
    AudioQueue::new(Signal::new(Some(0)), tracks())
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| VideoPlayer::new().width(320.0).focusable(focusable).into());
  both_ways(|ctx, focusable| VideoPlayer::new().width(320.0).focusable(focusable).mount(ctx));
}

fn options() -> Vec<SelectOption<u32>> {
  (0..4u32).map(|i| SelectOption::new(i, format!("Option {i}"))).collect()
}

fn tree() -> Vec<TreeItem<&'static str>> {
  vec![
    TreeItem::new("src", "src").item(TreeItem::new("main", "main.rs")),
    TreeItem::new("docs", "docs"),
  ]
}

#[derive(Clone, PartialEq)]
struct File {
  name: String,
}

fn files() -> Vec<File> {
  ["a.rs", "b.rs", "c.rs"]
    .into_iter()
    .map(|name| File { name: name.to_owned() })
    .collect()
}

fn columns() -> Vec<TableColumn<File>> {
  vec![
    TableColumn::new("name", "Name")
      .text(|row: &File| row.name.clone())
      .sortable(true),
  ]
}

#[test]
fn the_components_of_items() {
  both_ways(|_, focusable| {
    Accordion::multiple(
      Signal::new(vec![0]),
      [
        AccordionItem::text(0, "First", "One"),
        AccordionItem::text(1, "Second", "Two"),
      ],
    )
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    Breadcrumb::new(
      ["Home", "Projects", "lurq"]
        .into_iter()
        .map(|label| BreadcrumbStep::new(label).on_select(|| {})),
    )
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    Tabs::new(Signal::new(0), [Tab::new(0, "All"), Tab::new(1, "Open")])
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    Tabs::new(Signal::new(0), [Tab::new(0, "All"), Tab::new(1, "Open")])
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    DocumentTabs::new(
      Signal::new("a"),
      [DocumentTab::new("a", "a.rs"), DocumentTab::new("b", "b.rs")],
    )
    .focusable(focusable)
    .into()
  });
  both_ways(|ctx, focusable| {
    DocumentTabs::new(
      Signal::new("a"),
      [DocumentTab::new("a", "a.rs"), DocumentTab::new("b", "b.rs")],
    )
    .focusable(focusable)
    .mount(ctx)
  });
  both_ways(|_, focusable| {
    WindowTabs::new(Signal::new(1_u8), [(1_u8, "Project"), (2, "Notes")])
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    WindowTabs::new(Signal::new(1_u8), [(1_u8, "Project"), (2, "Notes")])
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| TreeView::new(Signal::new(None), tree()).focusable(focusable).into());
  both_ways(|ctx, focusable| {
    TreeView::new(Signal::new(None), tree())
      .style(TreeViewPart::Root, |s| s.width(220.0).height(200.0))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| Listbox::new(Signal::new(0u32), options()).focusable(focusable).into());
  both_ways(|ctx, focusable| {
    Listbox::new(Signal::new(0u32), options())
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| ListItem::new("Inbox").on_click(|_| {}).focusable(focusable).into());
  both_ways(|_, focusable| {
    ColumnView::new(Signal::new(Vec::new()), tree())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| Pagination::new(Signal::new(2), 9).focusable(focusable).into());
  both_ways(|ctx, focusable| Pagination::new(Signal::new(2), 9).focusable(focusable).mount(ctx));
  both_ways(|_, focusable| {
    Steps::new(Signal::new(1), ["Plan", "Build", "Ship"])
      .pressable(true)
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    Transfer::new(Signal::new(vec![1u32]), options())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    SortableList::new([SortableItem::new(0, "First"), SortableItem::new(1, "Second")])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    Carousel::new([lurq::components::Text::new("One"), lurq::components::Text::new("Two")])
      .focusable(focusable)
      .into()
  });
}

#[test]
fn the_tables_and_the_bars() {
  both_ways(|_, focusable| Table::new(columns(), files()).focusable(focusable).into());
  both_ways(|ctx, focusable| {
    Table::new(columns(), files())
      .height(200.0)
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    DataGrid::new(columns(), files())
      .row_key(|row: &File| row.name.clone())
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    StatusBar::new()
      .leading([StatusItem::new("main").on_select(|| {})])
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    PropertyGrid::new()
      .category(PropertyCategory::new("Appearance").property(Property::text("Name", text("a"))))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    Notification::new("Build done")
      .on_close(|| {})
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| Toast::new("Saved").on_close(|| {}).focusable(focusable).into());
  both_ways(|_, focusable| Alert::new("Update").on_close(|| {}).focusable(focusable).into());
  both_ways(|_, focusable| Banner::new("New version").on_close(|| {}).focusable(focusable).into());
  both_ways(|_, focusable| {
    SettingsCard::new(ListItem::new("Folder"))
      .item(ListItem::new("Open at login"))
      .focusable(focusable)
      .into()
  });
}

#[test]
fn what_the_app_put_in_a_component_of_items_keeps_its_focus() {
  keeps_the_apps(|_| {
    Accordion::multiple(Signal::new(vec![0]), [AccordionItem::new(0, "First", inner())])
      .focusable(false)
      .into()
  });
  keeps_the_apps(|_| Carousel::new([Element::from(inner())]).focusable(false).into());
  keeps_the_apps(|_| Alert::new("Update").action(inner()).focusable(false).into());
  keeps_the_apps(|_| Notification::new("Build done").action(inner()).focusable(false).into());
}

/// A find bar is drawn over the edge of the room it is given: it is pressed where its field's text is.
#[test]
fn a_find_bar_told_so_takes_no_focus() {
  for mounted in [false, true] {
    let build = move |ctx: &mut Ctx, focusable: bool| {
      let bar = FindBar::new(text("needle")).focusable(focusable);
      if mounted { bar.mount(ctx) } else { bar.into() }
    };
    takes_the_focus(&mut page(move |ctx| build(ctx, true)));
    let mut stage = page(move |ctx| build(ctx, false));
    stage.click("before");
    let quad = stage.text_quad("needle").expect("the query is painted");
    press(&mut stage, quad.x + quad.width / 2.0, quad.y + quad.height / 2.0);
    assert_eq!(focused(&stage).as_deref(), Some("before"), "a press of the field");
    stage.key("Tab");
    assert_eq!(focused(&stage).as_deref(), Some("after"), "Tab stopped in the bar");
  }
}

fn picture() -> Picture {
  Picture::new(lurq::images::ImageData::from_rgba(vec![120; 4 * 4 * 4], 4, 4))
}

#[test]
fn the_navigation_and_the_bars_of_commands() {
  both_ways(|_, focusable| {
    Menubar::new(Signal::new(None))
      .menu(MenubarMenu::new("File", [MenuEntry::from(MenuItem::new("New"))]))
      .menu(MenubarMenu::new("Edit", [MenuEntry::from(MenuItem::new("Undo"))]))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    NavigationMenu::new()
      .item(NavItem::new("Docs").on_select(|| {}))
      .item(NavItem::new("Blog").on_select(|| {}))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    NavigationMenu::new()
      .item(NavItem::new("Docs").on_select(|| {}))
      .item(NavItem::new("Blog").on_select(|| {}))
      .focusable(focusable)
      .mount(ctx)
  });
  both_ways(|_, focusable| {
    // The brand is an element the navbar is given: it says of itself whether it takes the focus.
    Navbar::new()
      .brand(NavbarBrand::new("lurq").on_select(|| {}).focusable(focusable))
      .item(NavItem::new("Docs").on_select(|| {}))
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| SidebarTrigger::new(Signal::new(false)).focusable(focusable).into());
  both_ways(|_, focusable| {
    // In a window this narrow a sidebar is a drawer, closed: here it is told it stands in the page.
    Sidebar::new()
      .narrow(false)
      .group(
        SidebarGroup::new("Project")
          .item(SidebarItem::new("Overview").on_select(|| {}))
          .item(SidebarItem::new("Inbox").on_select(|| {})),
      )
      .focusable(focusable)
      .into()
  });
  both_ways(|_, focusable| {
    TableOfContents::new([
      TableOfContentsEntry::new("Intro", &lurq::core::ElementRef::new()),
      TableOfContentsEntry::new("Use", &lurq::core::ElementRef::new()),
    ])
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    Timeline::new([
      TimelineItem::new("Released").on_select(|| {}),
      TimelineItem::new("Planned").on_select(|| {}),
    ])
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    BarList::new([
      BarListItem::new("text", 9.2).on_select(|| {}),
      BarListItem::new("mesh", 7.0).on_select(|| {}),
    ])
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| {
    Toolbar::new()
      .item(Toggle::new("Bold").icon(icons::BOLD).icon_only(true))
      .item(Button::new("Clear"))
      .focusable(focusable)
      .into()
  });
  both_ways(|ctx, focusable| {
    Toolbar::new()
      .item(Toggle::new("Bold").icon(icons::BOLD).icon_only(true))
      .item(Button::new("Clear"))
      .focusable(focusable)
      .mount(ctx)
  });
  // An action bar floats over its page with room round it the pointer goes through.
  takes_the_focus(&mut page(|_| ActionBar::new(2).action(Button::new("Move")).into()));
  sweeps_with_no_focus(
    &mut page(|_| ActionBar::new(2).action(Button::new("Move")).focusable(false).into()),
    true,
  );
  both_ways(|_, focusable| {
    CommandBar::new(
      Signal::new(0),
      [CommandBarTab::new(0, "Home"), CommandBarTab::new(1, "Insert")],
    )
    .focusable(focusable)
    .into()
  });
  both_ways(|ctx, focusable| {
    CommandBar::new(
      Signal::new(0),
      [CommandBarTab::new(0, "Home"), CommandBarTab::new(1, "Insert")],
    )
    .focusable(focusable)
    .mount(ctx)
  });
  both_ways(|_, focusable| {
    EventCalendar::new(
      Signal::new(Some(day(11, 9))),
      [CalendarEvent::new("standup", day(11, 9), "Standup")],
    )
    .today(day(11, 9))
    .focusable(focusable)
    .into()
  });
  both_ways(|_, focusable| picture().on_click(|_| {}).focusable(focusable).into());
  both_ways(|_, focusable| Gallery::new([picture(), picture()]).focusable(focusable).into());
  both_ways(|ctx, focusable| {
    DockLayout::new(
      Signal::new(DockState::new(DockNode::row([
        DockNode::group(["a", "b"]),
        DockNode::group(["c"]),
      ]))),
      [
        DockPanel::new("a", "A").child(lurq::components::Text::new("a")),
        DockPanel::new("b", "B").child(lurq::components::Text::new("b")),
        DockPanel::new("c", "C").child(lurq::components::Text::new("c")),
      ],
    )
    .focusable(focusable)
    .mount(ctx)
  });
}

#[test]
fn what_the_app_put_in_a_bar_or_a_dock_keeps_its_focus() {
  keeps_the_apps(|_| Toolbar::new().item(Element::from(inner())).focusable(false).into());
  keeps_the_apps(|ctx| {
    DockLayout::new(
      Signal::new(DockState::new(DockNode::group(["a"]))),
      [DockPanel::new("a", "A").child(inner())],
    )
    .focusable(false)
    .mount(ctx)
  });
  keeps_the_apps(|_| {
    Tabs::new(
      Signal::new(0),
      [Tab::new(0, "All").panel(|| inner().into()), Tab::new(1, "Open")],
    )
    .focusable(false)
    .into()
  });
}

/// A component of items whose first item (`first`) was told to take no focus and whose second (`second`) was not:
/// a press of the first leaves the focus where it was, and Tab from `before` comes to the second.
#[track_caller]
fn the_first_item_takes_none(control: impl Fn(&mut Ctx) -> Element + Send + Sync + 'static) {
  let mut stage = page(control);
  stage.click("before");
  stage.click("first");
  assert_eq!(
    focused(&stage).as_deref(),
    Some("before"),
    "a press of the item that takes none"
  );
  stage.key("Escape");
  stage.pass();
  if focused(&stage).as_deref() != Some("before") {
    stage.click("before");
  }
  stage.key("Tab");
  assert_eq!(
    focused(&stage).as_deref(),
    Some("second"),
    "Tab comes to the item that takes it"
  );
}

#[test]
fn an_item_told_so_takes_no_focus_and_the_others_do() {
  the_first_item_takes_none(|_| {
    Tabs::new(
      Signal::new(1),
      [
        Tab::new(0, "All").id("first").focusable(false),
        Tab::new(1, "Open").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    DocumentTabs::new(
      Signal::new("b"),
      [
        DocumentTab::new("a", "a.rs").id("first").focusable(false),
        DocumentTab::new("b", "b.rs").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    WindowTabs::new(
      Signal::new(2_u8),
      [
        WindowTab::new(1_u8, "Project").id("first").focusable(false),
        WindowTab::new(2, "Notes").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    Accordion::multiple(
      Signal::new(Vec::new()),
      [
        AccordionItem::text(0, "First", "One").id("first").focusable(false),
        AccordionItem::text(1, "Second", "Two").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    Breadcrumb::new([
      BreadcrumbStep::new("Home")
        .on_select(|| {})
        .id("first")
        .focusable(false),
      BreadcrumbStep::new("Projects").on_select(|| {}).id("second"),
      BreadcrumbStep::new("lurq"),
    ])
    .into()
  });
  the_first_item_takes_none(|_| {
    TreeView::new(
      Signal::new(None),
      [
        TreeItem::new("a", "src").id("first").focusable(false),
        TreeItem::new("b", "docs").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    Sidebar::new()
      .narrow(false)
      .group(
        SidebarGroup::new("Project")
          .item(
            SidebarItem::new("Overview")
              .on_select(|| {})
              .id("first")
              .focusable(false),
          )
          .item(SidebarItem::new("Inbox").on_select(|| {}).id("second")),
      )
      .into()
  });
  the_first_item_takes_none(|_| {
    NavigationMenu::new()
      .item(NavItem::new("Docs").on_select(|| {}).id("first").focusable(false))
      .item(NavItem::new("Blog").on_select(|| {}).id("second"))
      .into()
  });
  the_first_item_takes_none(|_| {
    TableOfContents::new([
      TableOfContentsEntry::new("Intro", &lurq::core::ElementRef::new())
        .id("first")
        .focusable(false),
      TableOfContentsEntry::new("Use", &lurq::core::ElementRef::new()).id("second"),
    ])
    .into()
  });
  the_first_item_takes_none(|_| {
    Timeline::new([
      TimelineItem::new("Released")
        .on_select(|| {})
        .id("first")
        .focusable(false),
      TimelineItem::new("Planned").on_select(|| {}).id("second"),
    ])
    .into()
  });
  the_first_item_takes_none(|_| {
    SortableList::new([
      SortableItem::new(0, "First").id("first").focusable(false),
      SortableItem::new(1, "Second").id("second"),
    ])
    .into()
  });
  the_first_item_takes_none(|_| {
    BarList::new([
      BarListItem::new("text", 9.2)
        .on_select(|| {})
        .id("first")
        .focusable(false),
      BarListItem::new("mesh", 7.0).on_select(|| {}).id("second"),
    ])
    .into()
  });
  the_first_item_takes_none(|_| {
    StatusBar::new()
      .leading([
        StatusItem::new("main").on_select(|| {}).id("first").focusable(false),
        StatusItem::new("sync").on_select(|| {}).id("second"),
      ])
      .into()
  });
  the_first_item_takes_none(|_| {
    CommandBar::new(
      Signal::new(1),
      [
        CommandBarTab::new(0, "Home").id("first").focusable(false),
        CommandBarTab::new(1, "Insert").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    ToggleGroup::new(
      Signal::new("b"),
      [
        Choice::new("a", "A").id("first").focusable(false),
        Choice::new("b", "B").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    SegmentedControl::new(
      Signal::new("b"),
      [
        Choice::new("a", "A").id("first").focusable(false),
        Choice::new("b", "B").id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    RadioGroup::new(
      Signal::new("b"),
      [
        Choice::new("a", "A").id("first").focusable(false),
        Choice::new("b", "B").id("second"),
      ],
    )
    .into()
  });
  let blue = lurq::node::color::Color::from_hex("#2563eb");
  let green = lurq::node::color::Color::from_hex("#16a34a");
  the_first_item_takes_none(move |_| {
    SwatchPicker::new(
      Signal::new(green),
      [
        Swatch::new(blue).id("first").focusable(false),
        Swatch::new(green).id("second"),
      ],
    )
    .into()
  });
  the_first_item_takes_none(|_| {
    AudioQueue::new(
      Signal::new(Some(1)),
      [
        AudioQueueItem::new("Night Drive").id("first").focusable(false),
        AudioQueueItem::new("Paper Boats").id("second"),
      ],
    )
    .into()
  });
}

/// Which of the steps takes the focus is the steps' own rule (the ones a person can go back to): the step told to
/// take none is pressed and leaves the focus where it was, and the same step not told so takes it.
#[test]
fn a_step_told_so_takes_no_focus() {
  for focusable in [true, false] {
    let mut stage = page(move |_| {
      Steps::controlled(
        1,
        [
          Step::new("Plan").id("first").focusable(focusable),
          Step::new("Build"),
          Step::new("Ship"),
        ],
        |_| {},
      )
      .pressable(true)
      .into()
    });
    stage.click("before");
    stage.click("first");
    let expected = if focusable { "first" } else { "before" };
    assert_eq!(focused(&stage).as_deref(), Some(expected));
  }
}

/// A page with a button that opens a menu of Cut (`cut`), Copy (`copy`) and Paste (`paste`), made by `menu` from
/// the open signal and the button's ref.
fn menu_page(
  open: &Signal<bool>,
  menu: impl Fn(Menu) -> Menu + Send + Sync + 'static,
  item: impl Fn(MenuItem, &'static str) -> MenuItem + Send + Sync + 'static,
) -> Stage {
  let (anchor, held) = (lurq::core::ElementRef::new(), open.clone());
  let mut stage = Stage::new(move |_| {
    let show = held.clone();
    Column::new()
      .size(600.0, 900.0)
      .child(
        Row::new()
          .ref_element(anchor.clone())
          .child(Button::new("Edit").id("before").on_click(move |_| show.set(true))),
      )
      .child(menu(
        Menu::new(held.clone(), anchor.clone())
          .item(item(MenuItem::new("Cut").id("cut"), "cut"))
          .item(item(MenuItem::new("Copy").id("copy"), "copy"))
          .item(item(MenuItem::new("Paste").id("paste"), "paste")),
      ))
      .into()
  });
  stage.tree.resize(600, 900);
  stage.pass();
  stage
}

#[test]
fn a_menu_item_told_so_takes_no_focus_and_is_still_chosen() {
  let open = Signal::new(false);
  let chosen = Arc::new(AtomicUsize::new(0));
  let count = chosen.clone();
  let mut stage = menu_page(
    &open,
    |menu| menu,
    move |item, name| {
      let count = count.clone();
      let item = item.on_select(move || {
        count.fetch_add(1, Ordering::SeqCst);
      });
      if name == "cut" { item.focusable(false) } else { item }
    },
  );
  stage.click("before");
  assert!(open.get());
  stage.pass();
  // The menu takes the focus as it opens: on the first item that takes it.
  assert_eq!(focused(&stage).as_deref(), Some("copy"));
  // The arrows pass the item by, going round.
  stage.key("ArrowUp");
  assert_eq!(focused(&stage).as_deref(), Some("paste"));
  stage.key("ArrowDown");
  assert_eq!(focused(&stage).as_deref(), Some("copy"));
  // The pointer on it moves no focus to it, and a press of it chooses it.
  stage.hover("cut");
  assert_eq!(focused(&stage).as_deref(), Some("copy"));
  stage.click("cut");
  assert_eq!(chosen.load(Ordering::SeqCst), 1, "a press chooses it");
  assert!(!open.get());
}

#[test]
fn a_menu_told_so_takes_no_focus_and_its_items_are_still_chosen() {
  let open = Signal::new(false);
  let chosen = Arc::new(AtomicUsize::new(0));
  let count = chosen.clone();
  let mut stage = menu_page(
    &open,
    |menu| menu.focusable(false),
    move |item, _| {
      let count = count.clone();
      item.on_select(move || {
        count.fetch_add(1, Ordering::SeqCst);
      })
    },
  );
  stage.click("before");
  assert!(open.get());
  stage.pass();
  assert_eq!(
    focused(&stage).as_deref(),
    Some("before"),
    "the focus stays on what opened it"
  );
  stage.hover("copy");
  assert_eq!(focused(&stage).as_deref(), Some("before"));
  stage.click("copy");
  assert_eq!(chosen.load(Ordering::SeqCst), 1, "a press chooses the item");
  assert!(!open.get());
  assert_eq!(focused(&stage).as_deref(), Some("before"));
}

#[test]
fn a_choice_or_a_panel_told_so_takes_no_focus() {
  the_first_item_takes_none(|_| {
    ChipGroup::new(
      Signal::new("b"),
      [
        Choice::new("a", "A").id("first").focusable(false),
        Choice::new("b", "B").id("second"),
      ],
    )
    .into()
  });
  // A checkbox of a group has no id of its choice's: it is pressed where its label is.
  for focusable in [true, false] {
    let mut stage = page(move |_| {
      CheckboxGroup::new(
        Signal::new(vec!["b"]),
        [
          Choice::new("a", "Apples").focusable(focusable),
          Choice::new("b", "Pears"),
        ],
      )
      .into()
    });
    stage.click("before");
    let quad = stage.text_quad("Apples").expect("the label is painted");
    press(&mut stage, quad.x + quad.width / 2.0, quad.y + quad.height / 2.0);
    assert_eq!(
      focused(&stage).as_deref() == Some("before"),
      !focusable,
      "a press of the choice moves the focus only where it takes it"
    );
  }
}

#[test]
fn the_charts_and_the_group_of_buttons() {
  both_ways(|_, focusable| {
    ButtonGroup::new([Button::new("Left"), Button::new("Right")])
      .focusable(focusable)
      .into()
  });
  // A mounted chart's plot is a stop of Tab, and the series of its legend are pressed.
  both_ways(|ctx, focusable| {
    BarChart::new(
      ["a", "b", "c"],
      [
        ChartSeries::new("Frame time", [11.8, 13.2, 9.6]),
        ChartSeries::new("Layout", [3.0, 2.0, 1.0]),
      ],
    )
    .focusable(focusable)
    .mount(ctx)
  });
}
