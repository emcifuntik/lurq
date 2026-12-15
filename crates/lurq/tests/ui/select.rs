//! A select: its trigger at rest and in each state, the list a press or the
//! keys open under it, what choosing an item does to the signal, and a
//! theme's rules and renderer.

use std::sync::Arc;

use lurq::{
  app::{
    App,
    events::MouseButton,
    theme::{OpacityLevel, PaletteColor, ThemePalette},
  },
  components::{Column, SelectOption},
  core::Signal,
  layout::quad::{Quad, QuadContent},
  node::{SelectIcon, color::Color},
  ui::{
    Case, FontFamily, Interaction, Opacity, Select, SelectPart, SelectRenderer, SelectSize, SelectState, SelectView,
    icons,
  },
};

use super::stage::Stage;

fn light(role: PaletteColor) -> Color {
  ThemePalette::light().get(role)
}

/// The themes the selects here choose from.
fn themes() -> Vec<(String, &'static str)> {
  vec![
    ("system".to_owned(), "System"),
    ("light".to_owned(), "Light"),
    ("dark".to_owned(), "Dark"),
  ]
}

/// The page as a window holds it: as large as the stage's window. The stage lays its scene out with loose
/// constraints, and the open list is a layer drawn below the select; a root as small as the select would leave the
/// list outside its box, where nothing is painted.
fn window() -> Column {
  Column::new().size(400.0, 300.0)
}

/// A page with one select of the themes, bound to `value`, as `dress` makes it.
fn page(value: &Signal<String>, dress: impl Fn(Select<String>) -> Select<String> + Send + Sync + 'static) -> Stage {
  let value = value.clone();
  Stage::new(move |_| {
    window()
      .padding(8.0)
      .child(dress(Select::new(value.clone(), themes()).id("select")))
      .into()
  })
}

/// The width and the color of the edge of the element with `id`.
fn edge(stage: &mut Stage, id: &str) -> (f32, Color) {
  let quad: Quad = stage.border(id).unwrap_or_else(|| panic!("#{id} should have an edge"));
  let side = quad.border.and_then(|border| border.top).expect("an edge on top");
  (side.width, side.color)
}

/// Whether a line of 2 in `color` is drawn inside the box of the element with `id`: the ring of its focus.
fn ring_inside(stage: &mut Stage, id: &str, color: Color) -> bool {
  let (x, y, width, height) = stage.bounds(id);
  stage.quads().into_iter().any(|quad| {
    quad
      .border
      .and_then(|border| border.top)
      .map(|side| (side.width, side.color))
      == Some((2.0, color))
      && quad.x >= x - 0.01
      && quad.y >= y - 0.01
      && quad.x + quad.width <= x + width + 0.01
      && quad.y + quad.height <= y + height + 0.01
  })
}

fn focused(stage: &Stage) -> Option<String> {
  stage
    .tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned))
}

/// The filled rectangles painted in `color`.
fn filled(stage: &Stage, color: Color) -> Vec<Quad> {
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Rect { color: fill, .. } if *fill == color))
    .collect()
}

/// The middle of the text `content` as painted last: in the open list, which is a layer over the page, where the
/// chosen option's label is also the trigger's.
fn middle_of(stage: &Stage, content: &str) -> (f32, f32) {
  let quad = stage
    .quads()
    .into_iter()
    .rfind(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
    .unwrap_or_else(|| panic!("no text {content:?} was painted"));
  (quad.x + quad.width / 2.0, quad.y + quad.height / 2.0)
}

/// A press of the pointer at `(x, y)`: a press on an item of the list chooses it.
fn press_at(stage: &mut Stage, (x, y): (f32, f32)) {
  stage.tree.mouse_move(x, y);
  stage.tree.mouse_down(x, y, MouseButton::Left);
  stage.tree.mouse_up(x, y, MouseButton::Left);
  stage.pass();
}

/// What the theme draws the check with: the text a check icon paints.
fn check_glyph(stage: &Stage) -> String {
  stage
    .app
    .theme()
    .icon(icons::CHECK)
    .expect("the theme has a check")
    .glyph
    .to_string()
}

#[test]
fn a_select_is_a_box_like_an_input_with_its_placeholder_or_its_value() {
  let (empty, chosen) = (Signal::new(String::new()), Signal::new("light".to_owned()));
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .spacing(12.0)
      .child(
        Select::new(empty.clone(), themes())
          .placeholder("Select theme")
          .id("empty"),
      )
      .child(Select::new(chosen.clone(), themes()).id("chosen"))
      .into()
  });
  for id in ["empty", "chosen"] {
    let (_, _, width, height) = stage.bounds(id);
    assert_eq!((width, height), (260.0, 36.0), "{id}");
    assert_eq!(stage.fill_color(id), Some(light(PaletteColor::Background)), "{id}");
    assert_eq!(edge(&mut stage, id), (1.0, light(PaletteColor::Input)), "{id}");
    assert!(
      stage
        .border(id)
        .unwrap()
        .border_radius
        .is_some_and(|radius| radius.top_left == 6.0),
      "{id}: 6 round"
    );
  }
  assert_eq!(stage.text("Select theme"), (light(PaletteColor::MutedForeground), 14.0));
  assert_eq!(stage.text("Light"), (light(PaletteColor::Foreground), 14.0));
  // The text is 12 from the start of the box, and the list is closed.
  let (x, ..) = stage.bounds("chosen");
  let value = stage.text_quad("Light").unwrap();
  assert!((value.x - x - 12.0).abs() < 1.0, "12 in: {}", value.x - x);
  assert!(!stage.paints("System") && !stage.paints("Dark"));
  // The chevron is the theme's, 16 at the end of the box, in the muted foreground.
  let chevron = stage
    .app
    .theme()
    .icon(icons::CHEVRON_DOWN)
    .expect("the theme has a chevron")
    .glyph
    .to_string();
  let quad = stage
    .quads()
    .into_iter()
    .rfind(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if *text == chevron))
    .expect("a chevron");
  let (_, _, width, _) = stage.bounds("chosen");
  assert!(
    (quad.x + 16.0 - (x + width - 12.0)).abs() < 1.0,
    "12 from the end: {}",
    x + width - quad.x - 16.0
  );
  assert_eq!(stage.text(&chevron).0, light(PaletteColor::MutedForeground));
}

#[test]
fn the_sizes_are_the_heights_of_the_controls_with_their_type() {
  let (small, medium, large) = (
    Signal::new("system".to_owned()),
    Signal::new("light".to_owned()),
    Signal::new("dark".to_owned()),
  );
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .spacing(12.0)
      .child(Select::new(small.clone(), themes()).size(SelectSize::Sm).id("sm"))
      .child(Select::new(medium.clone(), themes()).id("md"))
      .child(Select::new(large.clone(), themes()).size(SelectSize::Lg).id("lg"))
      .into()
  });
  for (id, text, height, size) in [
    ("sm", "System", 32.0, 13.0),
    ("md", "Light", 36.0, 14.0),
    ("lg", "Dark", 40.0, 15.0),
  ] {
    assert_eq!(stage.bounds(id).3, height, "{id}");
    assert_eq!(stage.text(text).1, size, "{id}");
  }
}

#[test]
fn a_press_opens_the_list_under_it_and_a_press_of_an_item_chooses_it() {
  let value = Signal::new("light".to_owned());
  let mut stage = page(&value, |select| select);
  let (x, y, width, height) = stage.bounds("select");
  stage.click("select");
  assert!(stage.paints("System") && stage.paints("Dark"), "the list is open");
  // Open, the trigger has the ring inside it.
  assert!(ring_inside(&mut stage, "select", light(PaletteColor::Ring)));

  // The panel is 4 under the trigger, as wide, on the popover's fill in an edge of the border's color, 8 round.
  let panel = stage
    .quads()
    .into_iter()
    .find(|quad| {
      (quad.x - x).abs() < 0.5
        && (quad.y - (y + height + 4.0)).abs() < 0.5
        && (quad.width - width).abs() < 0.5
        && quad.border.and_then(|border| border.top).map(|side| side.color) == Some(light(PaletteColor::Border))
    })
    .expect("the panel of the list");
  assert!(
    panel.border_radius.is_some_and(|radius| radius.top_left == 8.0),
    "8 round"
  );
  assert!(
    filled(&stage, light(PaletteColor::Popover))
      .iter()
      .any(|quad| (quad.x, quad.y, quad.width) == (panel.x, panel.y, panel.width)),
    "on the popover's fill"
  );

  // Items are 32 high, their text 8 in from the panel's padding of 4, in the body's type.
  let (system, light_item, dark) = (
    middle_of(&stage, "System"),
    middle_of(&stage, "Light"),
    middle_of(&stage, "Dark"),
  );
  assert!((light_item.1 - system.1 - 32.0).abs() < 0.5, "32 apart");
  assert!((dark.1 - light_item.1 - 32.0).abs() < 0.5, "32 apart");
  let first = stage.text_quad("System").unwrap();
  assert!((first.x - (x + 12.0)).abs() < 1.0, "4 and 8 in: {}", first.x - x);
  assert_eq!(stage.text("Dark"), (light(PaletteColor::Foreground), 14.0));

  // The chosen item has the check at its end, 12 in from the panel's edge.
  let check = check_glyph(&stage);
  let mark = stage
    .quads()
    .into_iter()
    .find(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if *text == check))
    .expect("a check on the chosen item");
  assert!(
    (mark.y + mark.height / 2.0 - light_item.1).abs() < 2.0,
    "on the chosen item's row"
  );
  assert!(
    (mark.x + mark.width - (x + width - 12.0)).abs() < 1.0,
    "at its end: {}",
    x + width - mark.x - mark.width
  );

  // The item under the pointer is on the highlight.
  stage.tree.mouse_move(dark.0, dark.1);
  stage.pass();
  assert!(
    filled(&stage, light(PaletteColor::Highlight))
      .iter()
      .any(|quad| quad.height == 32.0 && quad.y <= dark.1 && quad.y + 32.0 >= dark.1),
    "the item under the pointer is on the highlight"
  );

  press_at(&mut stage, dark);
  assert_eq!(value.get(), "dark");
  assert!(!stage.paints("System"), "the list is closed");
  assert!(stage.paints("Dark"), "the trigger shows what was chosen");
}

#[test]
fn the_keys_open_the_list_move_through_it_and_choose() {
  let value = Signal::new("system".to_owned());
  let mut stage = page(&value, |select| select);
  // Tab reaches it, and its focus is the ring inside it.
  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("select"));
  assert!(ring_inside(&mut stage, "select", light(PaletteColor::Ring)));
  stage.key("ArrowDown");
  assert!(stage.paints("Dark"), "the arrow opens the list");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(value.get(), "light");
  assert!(!stage.paints("Dark"), "Enter closes the list");
}

#[test]
fn a_value_no_option_has_shows_the_placeholder_and_a_disabled_option_is_dimmed_and_not_chosen() {
  let value = Signal::new(String::new());
  let bound = value.clone();
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .child(
        Select::new(
          bound.clone(),
          [
            SelectOption::new("kyiv".to_owned(), "Kyiv"),
            SelectOption::new("lisbon".to_owned(), "Lisbon").disabled(true),
          ],
        )
        .placeholder("Select a time zone")
        .id("select"),
      )
      .into()
  });
  assert!(stage.paints("Select a time zone"));
  // It is dimmed to the board's 0.45. The row is a layer of what is in it, so the opacity is the layer's and not a
  // quad's: the recipe says it.
  let item = stage
    .app
    .theme()
    .resolve::<Select>(&Case::new().state(SelectState::Disabled, true), None)
    .part(SelectPart::Item)
    .rest();
  assert_eq!(item.opacity, Some(Opacity::Value(0.45)));
  stage.click("select");
  assert!(stage.paints("Lisbon"), "the disabled option is listed");
  let lisbon = middle_of(&stage, "Lisbon");
  press_at(&mut stage, lisbon);
  assert_eq!(value.get(), "", "a disabled option is not chosen");
}

#[test]
fn an_invalid_select_keeps_the_destructive_color_in_its_edge_and_its_ring() {
  let value = Signal::new(String::new());
  let mut stage = page(&value, |select| select.placeholder("Select theme").invalid(true));
  assert_eq!(edge(&mut stage, "select"), (1.0, light(PaletteColor::Destructive)));
  let forced = Signal::new(String::new());
  let mut focused = page(&forced, |select| {
    select.invalid(true).force(Some(Interaction::FocusVisible))
  });
  assert!(ring_inside(&mut focused, "select", light(PaletteColor::Destructive)));
  stage.click("select");
  assert!(
    ring_inside(&mut stage, "select", light(PaletteColor::Destructive)),
    "open"
  );
}

#[test]
fn warning_and_valid_are_an_inputs_judgments_and_invalid_is_shown_over_them() {
  for (judge, color) in [
    (
      (|select: Select<String>| select.warning(true)) as fn(Select<String>) -> Select<String>,
      PaletteColor::Warning,
    ),
    (|select: Select<String>| select.valid(true), PaletteColor::Success),
    (
      |select: Select<String>| select.valid(true).warning(true).invalid(true),
      PaletteColor::Destructive,
    ),
  ] {
    let value = Signal::new("light".to_owned());
    let mut stage = page(&value, judge);
    assert_eq!(edge(&mut stage, "select"), (1.0, light(color.clone())), "{color:?}");
    let forced = Signal::new("light".to_owned());
    let mut focused = page(&forced, move |select| {
      judge(select).force(Some(Interaction::FocusVisible))
    });
    assert!(ring_inside(&mut focused, "select", light(color.clone())), "{color:?}");
  }
}

#[test]
fn groups_have_a_label_and_a_line_between_them_and_an_option_has_a_hint_at_its_end() {
  let value = Signal::new("windows".to_owned());
  let bound = value.clone();
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .child(
        Select::new(
          bound.clone(),
          [
            SelectOption::new("windows".to_owned(), "Windows").group("Desktop"),
            SelectOption::new("linux".to_owned(), "Linux"),
            SelectOption::new("ios".to_owned(), "iOS").group("Mobile").hint("beta"),
            SelectOption::new("android".to_owned(), "Android")
              .hint("soon")
              .disabled(true),
          ],
        )
        .id("select"),
      )
      .into()
  });
  let (x, _, width, _) = stage.bounds("select");
  stage.click("select");
  // A group's label is 11, semibold, in the muted foreground, over its items.
  assert_eq!(stage.text("Desktop"), (light(PaletteColor::MutedForeground), 11.0));
  assert_eq!(stage.text("Mobile"), (light(PaletteColor::MutedForeground), 11.0));
  let (desktop, windows, linux, mobile, ios) = (
    middle_of(&stage, "Desktop"),
    middle_of(&stage, "Windows"),
    middle_of(&stage, "Linux"),
    middle_of(&stage, "Mobile"),
    middle_of(&stage, "iOS"),
  );
  assert!(
    desktop.1 < windows.1 && linux.1 < mobile.1 && mobile.1 < ios.1,
    "in order"
  );
  // The labels start where the items' text does.
  let (label, item) = (stage.text_quad("Mobile").unwrap(), stage.text_quad("iOS").unwrap());
  assert!((label.x - item.x).abs() < 1.0, "lined up: {} {}", label.x, item.x);
  // A line of 1 in the border's color is between the groups, across the panel inside its padding.
  assert!(
    filled(&stage, light(PaletteColor::Border)).iter().any(|quad| {
      quad.height == 1.0 && (quad.width - (width - 8.0)).abs() < 0.5 && quad.y > linux.1 && quad.y < mobile.1
    }),
    "a line between the groups"
  );
  // The hint is 11 in the mono type, muted, at the end of its item.
  assert_eq!(stage.text("beta"), (light(PaletteColor::MutedForeground), 11.0));
  assert_eq!(stage.font_of("beta"), stage.app.theme().mono_family().to_string());
  let hint = stage.text_quad("beta").unwrap();
  assert!((hint.y + hint.height / 2.0 - ios.1).abs() < 2.0, "on its item's row");
  assert!(hint.x > item.x + item.width, "after the label");
  // Only the chosen item keeps room for the check: the hint of another is at the row's end, 4 and 8 in.
  assert!(
    (hint.x + hint.width - (x + width - 12.0)).abs() < 1.0,
    "at the row's end: {}",
    x + width - hint.x - hint.width
  );
  // The keys pass the labels and the line: from Linux, down is iOS.
  press_at(&mut stage, linux);
  assert_eq!(value.get(), "linux");
  stage.key("ArrowDown");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(value.get(), "ios");
}

#[test]
fn the_open_state_draws_the_ring_with_the_list_closed() {
  let value = Signal::new("light".to_owned());
  let mut stage = page(&value, |select| select.state(SelectState::Open, true));
  assert!(ring_inside(&mut stage, "select", light(PaletteColor::Ring)));
  assert!(!stage.paints("Dark"));
}

#[test]
fn a_disabled_select_is_dimmed_on_the_muted_fill_and_takes_nothing() {
  let value = Signal::new("light".to_owned());
  let mut stage = page(&value, |select| select.disabled(true));
  assert_eq!(stage.fill_color("select"), Some(light(PaletteColor::Muted)));
  let theme = stage.app.theme().clone();
  let trigger = theme
    .resolve::<Select>(&Case::new().state(SelectState::Disabled, true), None)
    .part(SelectPart::Trigger)
    .rest();
  assert_eq!(trigger.opacity, Some(Opacity::Level(OpacityLevel::Disabled)));
  stage.click("select");
  assert!(!stage.paints("Dark"), "a press does not open it");
  stage.key("Tab");
  assert_ne!(focused(&stage).as_deref(), Some("select"), "Tab passes it by");
  stage.key("ArrowDown");
  assert!(!stage.paints("Dark"));
  assert_eq!(value.get(), "light");
}

#[test]
fn a_theme_restyles_the_items_and_another_renderer_still_chooses() {
  let app = App::new();
  // Taller items, on the primary color under the pointer.
  app.theme().patch_recipe::<Select>(|recipe| {
    recipe
      .base(SelectPart::Item, |s| s.height(40.0))
      .hovered(SelectPart::Item, |s| s.background(PaletteColor::Primary))
  });
  // A chevron of its own, in words.
  let renderer: SelectRenderer = Arc::new(|view: SelectView| {
    let style = view.select_style().chevron(SelectIcon::text("more"));
    view.select(style)
  });
  app.theme().set_renderer::<Select>(renderer);
  let value = Signal::new("system".to_owned());
  let bound = value.clone();
  let mut stage = Stage::in_app(app, move |_| {
    window()
      .padding(8.0)
      .child(Select::new(bound.clone(), themes()).id("select"))
      .into()
  });
  assert!(stage.paints("more"));
  assert_eq!(
    stage.fill_color("select"),
    Some(light(PaletteColor::Background)),
    "the recipe still styles it"
  );
  stage.click("select");
  let (system, dark) = (middle_of(&stage, "System"), middle_of(&stage, "Dark"));
  assert!(
    (dark.1 - system.1 - 80.0).abs() < 0.5,
    "40 apart: {}",
    dark.1 - system.1
  );
  stage.tree.mouse_move(dark.0, dark.1);
  stage.pass();
  assert!(
    filled(&stage, light(PaletteColor::Primary))
      .iter()
      .any(|quad| quad.height == 40.0),
    "the item under the pointer is on the primary color"
  );
  press_at(&mut stage, dark);
  assert_eq!(value.get(), "dark");
}

#[test]
fn the_options_follow_the_density_and_the_box_keeps_its_size() {
  use lurq::app::theme::Density;
  for (density, height) in [
    (Density::Compact, 24.0),
    (Density::Default, 32.0),
    (Density::Comfortable, 40.0),
    (Density::Touch, 44.0),
  ] {
    let app = App::new();
    app.theme().set_density(density);
    let value = Signal::new("light".to_owned());
    let mut stage = Stage::in_app(app, move |_| {
      window()
        .padding(8.0)
        .child(Select::new(value.clone(), themes()).id("select"))
        .into()
    });
    assert_eq!(stage.bounds("select").3, 36.0, "{density:?}: the box is a control");
    stage.click("select");
    let (system, light_item) = (middle_of(&stage, "System"), middle_of(&stage, "Light"));
    assert!(
      (light_item.1 - system.1 - height).abs() < 0.5,
      "{density:?}: {height} apart, not {}",
      light_item.1 - system.1
    );
  }
}

#[test]
fn on_change_is_told_a_persons_choice_and_not_what_the_app_sets_or_what_is_chosen_already() {
  let value = Signal::new("light".to_owned());
  let told = Arc::new(std::sync::Mutex::new(Vec::new()));
  let tell = told.clone();
  let mut stage = page(&value, move |select| {
    let tell = tell.clone();
    select.on_change(move |theme: &String| tell.lock().unwrap().push(theme.clone()))
  });
  stage.click("select");
  let dark = middle_of(&stage, "Dark");
  press_at(&mut stage, dark);
  assert_eq!(value.get(), "dark");
  assert_eq!(*told.lock().unwrap(), ["dark"], "told the new value");

  // What is chosen already is no change.
  stage.click("select");
  let dark = middle_of(&stage, "Dark");
  press_at(&mut stage, dark);
  assert_eq!(told.lock().unwrap().len(), 1);

  // Nor is what the app sets.
  value.set("system".to_owned());
  stage.pass();
  assert!(stage.paints("System"));
  assert_eq!(told.lock().unwrap().len(), 1);
}

#[test]
fn a_controlled_select_tells_a_choice_and_shows_what_the_app_answers_with() {
  // The app holds the theme, and answers "dark" with "system": it does not have a dark theme yet.
  let held = Signal::new("light".to_owned());
  let told = Arc::new(std::sync::Mutex::new(Vec::new()));
  let (value, tell) = (held.clone(), told.clone());
  let mut stage = Stage::new(move |_| {
    let (answer, tell) = (value.clone(), tell.clone());
    window()
      .padding(8.0)
      .child(
        Select::controlled(value.get(), themes(), move |theme: &String| {
          tell.lock().unwrap().push(theme.clone());
          answer.set(if theme == "dark" {
            "system".to_owned()
          } else {
            theme.clone()
          });
        })
        .id("select"),
      )
      .into()
  });
  assert!(stage.paints("Light"));
  stage.click("select");
  let dark = middle_of(&stage, "Dark");
  press_at(&mut stage, dark);
  assert_eq!(*told.lock().unwrap(), ["dark"]);
  assert_eq!(held.get(), "system");
  assert!(
    stage.paints("System") && !stage.paints("Dark"),
    "the app's answer, not what was pressed"
  );

  // The app's answer is chosen, and the select keeps the focus across the renders it causes.
  stage.key("ArrowDown");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(*told.lock().unwrap(), ["dark", "light"]);
  assert!(stage.paints("Light"));
  assert_eq!(focused(&stage).as_deref(), Some("select"));
}

#[test]
fn an_optional_select_holds_none_as_its_placeholder_and_a_choice_as_some() {
  let value: Signal<Option<String>> = Signal::new(None);
  let bound = value.clone();
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .child(
        Select::optional(bound.clone(), themes())
          .placeholder("Select theme")
          .id("select"),
      )
      .into()
  });
  assert!(stage.paints("Select theme"));
  stage.click("select");
  let light_item = middle_of(&stage, "Light");
  press_at(&mut stage, light_item);
  assert_eq!(value.get().as_deref(), Some("light"));
  assert!(stage.paints("Light"));
}

#[test]
fn a_read_only_select_shows_its_value_on_the_muted_fill_and_does_not_open() {
  let value = Signal::new("light".to_owned());
  let mut stage = page(&value, |select| select.read_only(true));
  assert_eq!(stage.fill_color("select"), Some(light(PaletteColor::Muted)));
  assert_eq!(edge(&mut stage, "select").1, light(PaletteColor::Border));
  stage.click("select");
  assert!(!stage.paints("Dark"), "a press does not open the list");
  assert_eq!(focused(&stage).as_deref(), Some("select"), "it keeps the focus");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert!(!stage.paints("Dark"), "nor do the keys");
  assert_eq!(value.get(), "light");
}

#[test]
fn the_edge_of_the_trigger_changes_under_the_pointer_by_degrees() {
  let value = Signal::new("system".to_owned());
  let mut stage = page(&value, |select| select);
  let input = light(PaletteColor::Input);
  let ring = light(PaletteColor::Ring);
  assert_eq!(edge(&mut stage, "select").1, input);
  let (x, y) = stage.center("select");
  stage.tree.mouse_move(x, y);
  stage.pass_after(std::time::Duration::ZERO);
  stage.pass_after(std::time::Duration::from_millis(60));
  let on_its_way = edge(&mut stage, "select").1;
  assert!(
    on_its_way != input && on_its_way != ring,
    "on its way to the ring's color: {on_its_way:?}"
  );
  stage.pass();
  assert_eq!(edge(&mut stage, "select").1, ring);
}

#[test]
fn an_option_is_highlighted_under_the_pointer_by_degrees() {
  let value = Signal::new("system".to_owned());
  let mut stage = page(&value, |select| select);
  stage.click("select");
  let quad = stage.text_quad(themes()[2].1).expect("the list is open");
  let (x, y) = (quad.x + quad.width / 2.0, quad.y + quad.height / 2.0);
  let highlight = light(PaletteColor::Highlight);
  let fill = |stage: &Stage| {
    stage
      .quads()
      .into_iter()
      .filter(|quad| {
        matches!(&quad.content, QuadContent::Rect { color, .. }
          if (color.r(), color.g(), color.b()) == (highlight.r(), highlight.g(), highlight.b()) && color.a() > 0)
          && quad.y <= y
          && quad.y + quad.height >= y
      })
      .map(|quad| match quad.content {
        QuadContent::Rect { color, .. } => color.a(),
        _ => 0,
      })
      .max()
  };
  stage.tree.mouse_move(x, y);
  stage.pass_after(std::time::Duration::ZERO);
  stage.pass_after(std::time::Duration::from_millis(40));
  let on_its_way = fill(&stage);
  assert!(
    on_its_way.is_some_and(|alpha| alpha < highlight.a()),
    "fading in: {on_its_way:?}"
  );
  stage.pass();
  assert_eq!(fill(&stage), Some(highlight.a()));
}

/// The family and the size of every text `content` painted, in the order they are painted.
fn types_of(stage: &Stage, content: &str) -> Vec<(String, f32)> {
  stage
    .quads()
    .iter()
    .filter_map(|quad| match &quad.content {
      QuadContent::Text { text, style, .. } if text == content => {
        Some((style.font_family.to_string(), style.font_size))
      }
      _ => None,
    })
    .collect()
}

/// A select of fonts drawn in the mono family, whose first option is a sentence in prose, as `prose` makes it.
fn fonts(
  value: &Signal<String>,
  prose: impl Fn(SelectOption<String>) -> SelectOption<String> + Send + Sync + 'static,
) -> Stage {
  let value = value.clone();
  Stage::new(move |_| {
    let options = [
      prose(SelectOption::new(String::new(), "The default of the parent")),
      SelectOption::new("fira-code".to_owned(), "fira-code"),
    ];
    window()
      .padding(8.0)
      .child(
        Select::new(value.clone(), options)
          .style(SelectPart::Trigger, |s| s.font_family(FontFamily::Mono))
          .style(SelectPart::Item, |s| s.font_family(FontFamily::Mono))
          .id("select"),
      )
      .into()
  })
}

#[test]
fn an_option_with_a_family_of_its_own_is_drawn_in_it_in_the_list_and_in_the_trigger() {
  const PROSE: &str = "The default of the parent";
  let value = Signal::new(String::new());
  let mut stage = fonts(&value, |option| option.font_family(FontFamily::Sans));
  let (sans, mono) = (
    stage.app.theme().sans_family().to_string(),
    stage.app.theme().mono_family().to_string(),
  );
  assert_ne!(sans, mono, "the theme's two families");

  // Chosen, it is what the trigger says: in its own family, at the trigger's size.
  assert_eq!(types_of(&stage, PROSE), [(sans.clone(), 14.0)]);

  stage.click("select");
  assert_eq!(
    types_of(&stage, PROSE),
    [(sans.clone(), 14.0), (sans.clone(), 14.0)],
    "the trigger and the option of the open list"
  );
  assert_eq!(
    stage.font_of("fira-code"),
    mono,
    "an option with no family of its own keeps the select's"
  );

  // Another one chosen: the trigger says it in the select's family.
  value.set("fira-code".to_owned());
  stage.pass();
  assert_eq!(stage.font_of("fira-code"), mono);
}

#[test]
fn an_option_with_a_typography_role_of_its_own_is_drawn_in_it_and_keeps_the_rows_color() {
  use lurq::app::theme::TypographyStyle;

  const PROSE: &str = "The default of the parent";
  let value = Signal::new("fira-code".to_owned());
  let mut stage = fonts(&value, |option| option.typography(TypographyStyle::Caption));
  let caption = stage.app.theme().typography_style(TypographyStyle::Caption);
  let body = stage.app.theme().typography_style(TypographyStyle::Body);
  assert_ne!(caption.font_size, body.font_size, "the two roles differ in size");

  stage.click("select");
  // The role sets the family and the size at once: the caption's, not the mono the select's items are in.
  assert_eq!(
    types_of(&stage, PROSE),
    [(caption.font_family.to_string(), caption.font_size)]
  );
  let (ink, _) = stage.text(PROSE);
  let (plain, size) = stage.text("fira-code");
  assert_eq!(ink, plain, "the color stays the row's");
  assert_eq!(size, body.font_size, "the other option keeps the item's size");

  // A family over the role is the family the label is in, at the role's size.
  let mut stage = fonts(&value, |option| {
    option
      .typography(TypographyStyle::Caption)
      .font_family(FontFamily::Mono)
  });
  stage.click("select");
  assert_eq!(
    types_of(&stage, PROSE),
    [(stage.app.theme().mono_family().to_string(), caption.font_size)]
  );
}

/// Two long paths that differ at their end, each said whole in its tooltip, and a short one with none.
const SHADOW: &str = "packages/renderer/src/passes/shadow_cascade.rs";
const SHADOW_SAYS: &str = "The cascade pass: packages/renderer/src/passes/shadow_cascade.rs";
const BLUR: &str = "packages/renderer/src/passes/shadow_blur.rs";
const BLUR_SAYS: &str = "The blur pass, which is off";
const SHORT: &str = "main.rs";

/// A select of files at `at` across the window, 200 wide, whose long options have tooltips; the blur pass cannot
/// be chosen.
fn files(value: &Signal<String>, at: f32) -> Stage {
  let value = value.clone();
  Stage::new(move |_| {
    let options = [
      SelectOption::new(SHORT.to_owned(), SHORT),
      SelectOption::new(SHADOW.to_owned(), SHADOW).tooltip(SHADOW_SAYS),
      SelectOption::new(BLUR.to_owned(), BLUR)
        .tooltip(BLUR_SAYS)
        .disabled(true),
    ];
    window()
      .padding_left(at)
      .padding_top(8.0)
      .child(
        Select::new(value.clone(), options)
          .style(SelectPart::Trigger, |s| s.width(200.0))
          .id("select"),
      )
      .into()
  })
}

/// The `nth` text painted that starts with `start`, whole or cut with an ellipsis.
fn text_starting(stage: &Stage, start: &str, nth: usize) -> Quad {
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with(start)))
    .nth(nth)
    .unwrap_or_else(|| panic!("no text {nth} starting with {start:?} is painted"))
}

/// The label of the open list's long option `nth`, the cascade pass's or the blur pass's: cut alike, they are
/// told apart by their order.
fn long_option(stage: &Stage, nth: usize) -> Quad {
  text_starting(stage, "packages/", nth)
}

/// Moves the pointer onto the text `quad` of an option, and paints two frames: the pointer is on the option in
/// the first, and the list is built with it there in the second, which its tooltip counts its wait from.
fn point_at(stage: &mut Stage, quad: Quad) {
  stage.tree.mouse_move(quad.x + 4.0, quad.y + quad.height / 2.0);
  stage.frame();
  stage.frame();
}

#[test]
fn an_options_tooltip_shows_beside_the_list_once_the_pointer_has_rested_on_the_option() {
  use std::time::Duration;

  let value = Signal::new(SHORT.to_owned());
  let mut stage = files(&value, 8.0);
  stage.click("select");
  let says = |stage: &Stage, start: &str| {
    stage
      .quads()
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with(start)))
  };
  let texts = |quad: &Quad| match &quad.content {
    QuadContent::Text { text, .. } => text.clone(),
    _ => String::new(),
  };
  let (cascade, blur) = (long_option(&stage, 0), long_option(&stage, 1));
  assert!(texts(&cascade).ends_with('…'), "the long label is cut in the list");
  assert_eq!(
    texts(&cascade),
    texts(&blur),
    "two labels that differ at their end look the same"
  );

  point_at(&mut stage, cascade);
  stage.pass_after(Duration::from_millis(300));
  assert!(!says(&stage, "The cascade pass"), "not before a tooltip's wait is over");

  stage.pass_after(Duration::from_millis(600));
  // The tooltip's text wraps in its box: however it is painted, it starts as what it was given does.
  let said = text_starting(&stage, "The cascade pass", 0);
  // Beside the list, at its end side: clear of the list, which is as wide as its trigger.
  let (x, _, width, _) = stage.bounds("select");
  assert!(
    said.x >= x + width,
    "at the list's end side: {} against {}",
    said.x,
    x + width
  );
  // Level with its option.
  let row = long_option(&stage, 0);
  let (middle, level) = (said.y + said.height / 2.0, row.y + row.height / 2.0);
  assert!(
    (middle - level).abs() < 12.0,
    "level with the option: {middle} against {level}"
  );

  // The pointer on an option with no tooltip: the tooltip goes, and none comes.
  // The trigger says the short one too: the option of the list is the second.
  let short = text_starting(&stage, SHORT, 1);
  point_at(&mut stage, short);
  stage.pass_after(Duration::from_millis(600));
  assert!(!says(&stage, "The cascade pass"));

  // An option that cannot be chosen says its tooltip under the pointer.
  let blur = long_option(&stage, 1);
  point_at(&mut stage, blur);
  stage.pass_after(Duration::from_millis(600));
  assert!(says(&stage, "The blur pass"), "a disabled option's tooltip");

  // The list closed, nothing of it is left.
  stage.key("Escape");
  assert!(!says(&stage, "The blur pass"));
  assert_eq!(value.get(), SHORT, "nothing was chosen");
}

#[test]
fn the_keys_show_the_tooltip_of_the_option_they_highlight() {
  use std::time::Duration;

  let says = |stage: &Stage, start: &str| {
    stage
      .quads()
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with(start)))
  };
  let value = Signal::new(SHORT.to_owned());
  let mut stage = files(&value, 8.0);
  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("select"));
  // Opened by the keys on the chosen option, which has no tooltip.
  stage
    .tree
    .key_down("ArrowDown".to_owned(), "ArrowDown".to_owned(), false, false, false);
  stage.frame();
  stage.pass_after(Duration::from_millis(600));
  assert!(!says(&stage, "The cascade pass"));

  // Down to the long one: its tooltip waits, then shows.
  stage
    .tree
    .key_down("ArrowDown".to_owned(), "ArrowDown".to_owned(), false, false, false);
  stage.frame();
  stage.frame();
  assert!(!says(&stage, "The cascade pass"), "not before a tooltip's wait is over");
  stage.pass_after(Duration::from_millis(600));
  assert!(says(&stage, "The cascade pass"), "the highlighted option's tooltip");

  // The keys do not come to an option that cannot be chosen: its tooltip is the pointer's alone.
  stage
    .tree
    .key_down("ArrowDown".to_owned(), "ArrowDown".to_owned(), false, false, false);
  stage.frame();
  stage.pass_after(Duration::from_millis(600));
  assert!(!says(&stage, "The blur pass"));

  // Back up to the short one: the tooltip goes.
  stage
    .tree
    .key_down("ArrowUp".to_owned(), "ArrowUp".to_owned(), false, false, false);
  stage.frame();
  stage.pass_after(Duration::from_millis(600));
  assert!(!says(&stage, "The cascade pass"));
}

#[test]
fn an_options_tooltip_goes_to_the_lists_start_side_where_its_end_side_has_no_room() {
  use std::time::Duration;

  let value = Signal::new(SHORT.to_owned());
  // A window 400 wide: a list from 196 to 396 leaves no room after it, and room before it.
  let mut stage = files(&value, 196.0);
  stage.tree.resize(400, 300);
  stage.pass();
  stage.click("select");
  let cascade = long_option(&stage, 0);
  point_at(&mut stage, cascade);
  stage.pass_after(Duration::from_millis(600));
  let said = text_starting(&stage, "The cascade pass", 0);
  let (x, ..) = stage.bounds("select");
  assert!(
    said.x + said.width <= x,
    "at the list's start side: {} against {x}",
    said.x + said.width
  );
  assert!(said.x >= 0.0, "in the window");
  // Level with its option there too.
  let row = long_option(&stage, 0);
  let (middle, level) = (said.y + said.height / 2.0, row.y + row.height / 2.0);
  assert!(
    (middle - level).abs() < 12.0,
    "level with the option: {middle} against {level}"
  );
}

/// How many times `content` is painted whole.
fn said(stage: &Stage, content: &str) -> usize {
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
    .count()
}

// Issue #338: the chosen value, cut, is said whole in a tooltip while it is cut, and a ref to it says whether it is.
#[test]
fn a_cut_value_is_said_whole_in_a_tooltip_and_its_ref_says_it_is_cut() {
  use std::time::Duration;

  use lurq::core::ElementRef;
  const LONG: &str = "feature/customer-onboarding-analytics-pipeline";
  let options = || vec![(0, LONG), (1, "main")];
  let (cut, whole) = (ElementRef::new(), ElementRef::new());
  let (held_cut, held_whole) = (cut.clone(), whole.clone());
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(24.0)
      .spacing(16.0)
      .child(
        Select::new(Signal::new(0), options())
          .id("cut")
          .style(SelectPart::Trigger, |s| s.width(140.0))
          .value_ref(held_cut.clone())
          .value_tooltip_when_cut(true),
      )
      .child(
        Select::new(Signal::new(1), options())
          .id("whole")
          .style(SelectPart::Trigger, |s| s.width(140.0))
          .value_ref(held_whole.clone())
          .value_tooltip_when_cut(true),
      )
      .child(
        Select::new(Signal::new(0), options())
          .id("silent")
          .style(SelectPart::Trigger, |s| s.width(140.0)),
      )
      .into()
  });
  assert!(cut.text_cut(), "the app's ref says the value is cut");
  assert!(!whole.text_cut(), "a value with room enough is whole");
  assert!(stage.cut_text_quad(LONG).is_some(), "the value is painted, cut");
  assert_eq!(said(&stage, LONG), 0, "nothing says it whole at rest");

  stage.own_timers();
  stage.hover("whole");
  stage.tick_timers(Duration::from_secs(2));
  stage.pass();
  assert_eq!(said(&stage, "main"), 1, "no tooltip over a value that fits");

  stage.hover("silent");
  stage.tick_timers(Duration::from_secs(4));
  stage.pass();
  assert_eq!(said(&stage, LONG), 0, "a select not told to says nothing");

  stage.hover("cut");
  stage.tick_timers(Duration::from_secs(6));
  stage.pass();
  assert_eq!(said(&stage, LONG), 1, "its tooltip says it whole");
}

// Issue #338: an option whose tooltip is said only while its label is cut says nothing over a label that fits.
#[test]
fn an_options_tooltip_when_cut_shows_over_a_cut_label_and_not_over_a_whole_one() {
  use std::time::Duration;

  let value = Signal::new(SHORT.to_owned());
  let held = value.clone();
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new(SHORT.to_owned(), SHORT)
        .tooltip("The entry point")
        .tooltip_when_cut(true),
      SelectOption::new(SHADOW.to_owned(), SHADOW)
        .tooltip(SHADOW_SAYS)
        .tooltip_when_cut(true),
    ];
    window()
      .padding_left(8.0)
      .padding_top(8.0)
      .child(
        Select::new(held.clone(), options)
          .style(SelectPart::Trigger, |s| s.width(200.0))
          .id("select"),
      )
      .into()
  });
  stage.click("select");
  let says = |stage: &Stage, start: &str| {
    stage
      .quads()
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with(start)))
  };

  // The short one fits: its tooltip does not come.
  let short = text_starting(&stage, SHORT, 1);
  point_at(&mut stage, short);
  stage.pass_after(Duration::from_millis(600));
  stage.pass_after(Duration::from_millis(600));
  assert!(!says(&stage, "The entry point"), "a whole label says nothing more");

  // The long one is cut: its tooltip comes.
  let cascade = long_option(&stage, 0);
  point_at(&mut stage, cascade);
  stage.pass_after(Duration::from_millis(600));
  stage.pass_after(Duration::from_millis(600));
  assert!(says(&stage, "The cascade pass"), "a cut label is said in its tooltip");
}

// Issue #372: an option's tooltip said only while it is cut counts its second line too: a short label over a long
// path says the path while the path is cut, and nothing over a second line that fits.
#[test]
fn an_options_tooltip_when_cut_counts_a_cut_second_line() {
  use std::time::Duration;

  const SAYS: &str = "The path of the shadow pass, said whole";
  const FITS_SAYS: &str = "The short path, said whole";
  let value = Signal::new("whole".to_owned());
  let held = value.clone();
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new("whole".to_owned(), "whole")
        .detail("src/main.rs")
        .tooltip(FITS_SAYS)
        .tooltip_when_cut(true),
      SelectOption::new("long".to_owned(), "shadow")
        .detail(SHADOW)
        .tooltip(SAYS)
        .tooltip_when_cut(true),
    ];
    window()
      .padding_left(8.0)
      .padding_top(8.0)
      .child(
        Select::new(held.clone(), options)
          .style(SelectPart::Trigger, |s| s.width(200.0))
          .id("select"),
      )
      .into()
  });
  stage.click("select");
  let says = |stage: &Stage, start: &str| {
    stage
      .quads()
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with(start)))
  };
  assert!(
    stage
      .cut_text_quad(SHADOW)
      .is_some_and(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.ends_with('…'))),
    "the long path is cut"
  );

  let short = text_starting(&stage, "src/main.rs", 0);
  point_at(&mut stage, short);
  stage.pass_after(Duration::from_millis(600));
  stage.pass_after(Duration::from_millis(600));
  assert!(
    !says(&stage, FITS_SAYS),
    "a whole label over a whole second line says nothing more"
  );

  let long = long_option(&stage, 0);
  point_at(&mut stage, long);
  stage.pass_after(Duration::from_millis(600));
  stage.pass_after(Duration::from_millis(600));
  assert!(says(&stage, SAYS), "a cut second line is said in its tooltip");
}

// Issue #373: an option drawn faded is dimmed as a disabled one is, and a press still chooses it.
#[test]
fn a_faded_option_is_dimmed_as_a_disabled_one_and_still_chosen() {
  let value = Signal::new(String::new());
  let bound = value.clone();
  let mut stage = Stage::new(move |_| {
    window()
      .padding(8.0)
      .child(
        Select::new(
          bound.clone(),
          [
            SelectOption::new("kyiv".to_owned(), "Kyiv"),
            SelectOption::new("lisbon".to_owned(), "Lisbon (archived)").faded(true),
          ],
        )
        .placeholder("Select a time zone")
        .id("select"),
      )
      .into()
  });
  let item = |state: SelectState| {
    stage
      .app
      .theme()
      .resolve::<Select>(&Case::new().state(state, true), None)
      .part(SelectPart::Item)
      .rest()
      .opacity
  };
  assert_eq!(item(SelectState::Faded), Some(Opacity::Value(0.45)));
  assert_eq!(
    item(SelectState::Faded),
    item(SelectState::Disabled),
    "as a disabled one"
  );
  stage.click("select");
  let lisbon = middle_of(&stage, "Lisbon (archived)");
  press_at(&mut stage, lisbon);
  assert_eq!(value.get(), "lisbon", "a faded option is chosen");
}

// Issue #371: an option's label and its second line give way where the option says: the label in the middle, in the
// open list and in the closed field, the second line at its start.
#[test]
fn an_options_lines_give_way_at_their_start_or_in_their_middle() {
  use lurq::components::TextOverflow;

  const NAME: &str = "module/customer-billing-portal-v2-2";
  let value = Signal::new("v2".to_owned());
  let held = value.clone();
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new("v2".to_owned(), NAME)
        .detail(SHADOW)
        .label_overflow(TextOverflow::ElipsisMiddle)
        .detail_overflow(TextOverflow::ElipsisStart),
      SelectOption::new("main".to_owned(), "main"),
    ];
    window()
      .padding_left(8.0)
      .padding_top(8.0)
      .child(
        Select::new(held.clone(), options)
          .style(SelectPart::Trigger, |s| s.width(160.0))
          .id("select"),
      )
      .into()
  });
  let middles = |stage: &Stage| {
    stage
      .quads()
      .into_iter()
      .filter(|quad| {
        matches!(&quad.content, QuadContent::Text { text, .. }
          if text.split_once('…').is_some_and(|(head, tail)| !head.is_empty() && NAME.starts_with(head) && !tail.is_empty() && NAME.ends_with(tail)))
      })
      .count()
  };
  assert_eq!(
    middles(&stage),
    1,
    "the closed field cuts the chosen label in its middle"
  );
  stage.click("select");
  assert_eq!(middles(&stage), 2, "and so does the open list");
  let detail = stage
    .quads()
    .into_iter()
    .find_map(|quad| match quad.content {
      QuadContent::Text { text, .. } if text.starts_with('…') => Some(text),
      _ => None,
    })
    .expect("the second line is cut at its start");
  assert!(SHADOW.ends_with(&detail['…'.len_utf8()..]), "{detail:?}");
}
