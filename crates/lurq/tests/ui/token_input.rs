//! A token input and mentions: the box, the tokens in its text with their fill, cross and looks, what the caret,
//! Backspace and a click on a cross do to them, and the list a trigger opens.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{
    App,
    events::MouseButton,
    theme::{PaletteColor, RadiusSize, ThemePalette},
  },
  components::{Column, TextInputController},
  core::Signal,
  layout::quad::{Quad, QuadContent},
  node::{CursorIcon, color::Color},
  ui::{
    Avatar, Field, Mention, Mentions, MentionsController, TagVariant, Themed, Token, TokenInput, TokenInputPart,
    TokenInputRenderer, TokenInputSize, TokenInputView, icons,
  },
};

use super::stage::Stage;

fn light(role: PaletteColor) -> Color {
  ThemePalette::light().get(role)
}

/// The fills of the tokens painted in `color`, left to right and top to bottom.
fn tokens(stage: &Stage, color: Color) -> Vec<Quad> {
  let mut fills: Vec<Quad> = stage
    .quads()
    .into_iter()
    .filter(|quad| {
      matches!(&quad.content, QuadContent::Rect { color: fill, .. } if *fill == color)
        && quad.border_radius.is_some()
        && quad.height <= 30.0
    })
    .collect();
  fills.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
  fills
}

/// The crosses painted at the ends of tokens: the theme's close glyph.
fn crosses(stage: &Stage) -> Vec<Quad> {
  let glyph = stage
    .app
    .theme()
    .icon(icons::CLOSE)
    .expect("the close icon")
    .glyph
    .to_string();
  let mut crosses: Vec<Quad> = stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if *text == glyph))
    .collect();
  crosses.sort_by(|a, b| a.x.total_cmp(&b.x));
  crosses
}

/// The width and the color of the edge of the element with `id`.
fn edge(stage: &mut Stage, id: &str) -> (f32, Color) {
  let quad = stage.border(id).unwrap_or_else(|| panic!("#{id} should have an edge"));
  let side = quad.border.and_then(|border| border.top).expect("an edge on top");
  (side.width, side.color)
}

fn press(stage: &mut Stage, (x, y): (f32, f32)) {
  stage.tree.mouse_move(x, y);
  stage.tree.mouse_down(x, y, MouseButton::Left);
  stage.tree.mouse_up(x, y, MouseButton::Left);
  stage.pass();
}

fn middle(quad: &Quad) -> (f32, f32) {
  (quad.x + quad.width / 2.0, quad.y + quad.height / 2.0)
}

fn tags(value: Signal<String>) -> TokenInput {
  TokenInput::new(value)
    .find_tokens(|text| Token::separated(text, ' '))
    .placeholder("Add tag")
    .id("tags")
}

#[test]
fn a_token_input_is_the_box_of_an_input_with_its_tokens_as_chips() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .child(tags(Signal::new("rust wgpu ".to_owned())))
      .into()
  });
  let (x, y, width, height) = stage.bounds("tags");
  assert_eq!((width, height), (260.0, 36.0));
  assert_eq!(stage.fill_color("tags"), Some(light(PaletteColor::Background)));
  assert_eq!(edge(&mut stage, "tags"), (1.0, light(PaletteColor::Input)));

  let chips = tokens(&stage, light(PaletteColor::Secondary));
  assert_eq!(chips.len(), 2, "rust and wgpu, each a chip");
  let radius = stage.app.theme().radius_value(RadiusSize::Sm);
  for chip in &chips {
    assert_eq!(chip.height, 24.0);
    assert!(
      (chip.y + 12.0 - (y + 18.0)).abs() < 2.0,
      "in the middle of the box: {}",
      chip.y - y
    );
    assert_eq!(chip.border_radius.unwrap().top_left, radius);
  }
  assert!(
    (chips[0].x - x - 6.0).abs() < 1.0,
    "6 from the start of the box: {}",
    chips[0].x - x
  );
  assert!(chips[1].x > chips[0].x + chips[0].width, "one after the other");

  // Each ends with its cross, 12 square in the muted foreground, 6 before the end of the chip.
  let crosses = crosses(&stage);
  assert_eq!(crosses.len(), 2);
  for (cross, chip) in crosses.iter().zip(&chips) {
    assert_eq!((cross.width, cross.height), (12.0, 12.0));
    let QuadContent::Text { style, .. } = &cross.content else {
      unreachable!()
    };
    assert_eq!(style.color, light(PaletteColor::MutedForeground));
    assert!((chip.x + chip.width - (cross.x + cross.width) - 6.0).abs() < 0.5);
  }
}

#[test]
fn the_sizes_are_an_inputs_with_tokens_of_20_24_and_28() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .spacing(12.0)
      .child(tags(Signal::new("sm ".to_owned())).size(TokenInputSize::Sm).id("sm"))
      .child(tags(Signal::new("md ".to_owned())).id("md"))
      .child(tags(Signal::new("lg ".to_owned())).size(TokenInputSize::Lg).id("lg"))
      .into()
  });
  let chips = tokens(&stage, light(PaletteColor::Secondary));
  for ((id, box_height, chip_height), chip) in [("sm", 32.0, 20.0), ("md", 36.0, 24.0), ("lg", 40.0, 28.0)]
    .into_iter()
    .zip(chips)
  {
    assert_eq!(stage.bounds(id).3, box_height, "{id}");
    assert_eq!(chip.height, chip_height, "{id}");
  }
}

#[test]
fn a_token_of_a_variant_is_in_the_colors_of_a_tag_of_it() {
  let stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .child(
        TokenInput::new(Signal::new("passing failing".to_owned()))
          .find_tokens(|_| {
            vec![
              Token::new(0..7).variant(TagVariant::Success),
              Token::new(8..15).variant(TagVariant::Destructive),
            ]
          })
          .id("checks"),
      )
      .into()
  });
  assert_eq!(tokens(&stage, light(PaletteColor::SuccessMuted)).len(), 1);
  assert_eq!(tokens(&stage, light(PaletteColor::DestructiveMuted)).len(), 1);
  let colors: Vec<Color> = crosses(&stage)
    .into_iter()
    .map(|cross| match cross.content {
      QuadContent::Text { style, .. } => style.color,
      _ => unreachable!(),
    })
    .collect();
  assert_eq!(colors, [light(PaletteColor::Success), light(PaletteColor::Destructive)]);
}

#[test]
fn a_click_on_a_cross_takes_its_token_away_as_an_edit_that_undo_brings_back() {
  let value = Signal::new("rust wgpu naga ".to_owned());
  let edits = Arc::new(Mutex::new(Vec::new()));
  let (bound, told) = (value.clone(), edits.clone());
  let mut stage = Stage::new(move |_| {
    let told = told.clone();
    Column::new()
      .padding(8.0)
      .child(tags(bound.clone()).on_input(move |event| told.lock().unwrap().push(event.new_value.clone())))
      .into()
  });
  let cross = crosses(&stage).swap_remove(1);
  // The cross is pressed as a button is: the pointer is a hand over it, and the text cursor beside it.
  let (x, y) = middle(&cross);
  stage.tree.mouse_move(x, y);
  assert_eq!(stage.tree.cursor(), CursorIcon::Pointer);
  stage.tree.mouse_move(x - 20.0, y);
  assert_eq!(stage.tree.cursor(), CursorIcon::Text);
  press(&mut stage, (x, y));
  assert_eq!(value.get(), "rust naga ", "wgpu and the space after it");
  assert_eq!(edits.lock().unwrap().as_slice(), ["rust naga "]);
  assert_eq!(crosses(&stage).len(), 2);

  stage.shortcut("z");
  stage.pass();
  assert_eq!(value.get(), "rust wgpu naga ");
}

#[test]
fn the_caret_goes_past_a_token_whole_and_backspace_selects_it_before_it_deletes_it() {
  let value = Signal::new("rust wgpu x".to_owned());
  let controller = TextInputController::new();
  let (bound, held) = (value.clone(), controller.clone());
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(tags(bound.clone()).controller(held.clone()))
      .into()
  });
  stage.key("Tab");
  assert_eq!(
    stage
      .tree
      .focused_element()
      .and_then(|element| element.id().map(str::to_owned))
      .as_deref(),
    Some("tags")
  );
  // After "wgpu" and its space, Left goes over the space, then over the token at once.
  controller.select(10, 10).unwrap();
  stage.key("ArrowLeft");
  stage.key("ArrowLeft");
  assert_eq!(
    controller.selection().unwrap().caret,
    5,
    "from the end of wgpu to its start"
  );

  // Backspace right after a token selects it, drawn in the primary color; the next deletes it.
  controller.select(9, 9).unwrap();
  stage.pass();
  stage.key("Backspace");
  assert_eq!(controller.selection().unwrap().range(), 5..9);
  assert_eq!(value.get(), "rust wgpu x", "nothing deleted yet");
  assert_eq!(
    tokens(&stage, light(PaletteColor::Primary)).len(),
    1,
    "the selected token"
  );
  stage.key("Backspace");
  assert_eq!(value.get(), "rust  x");
}

#[test]
fn a_click_on_a_token_selects_all_of_it_and_the_pointer_lights_it() {
  let value = Signal::new("rust wgpu ".to_owned());
  let controller = TextInputController::new();
  let (bound, held) = (value.clone(), controller.clone());
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(tags(bound.clone()).controller(held.clone()))
      .into()
  });
  let chip = tokens(&stage, light(PaletteColor::Secondary)).swap_remove(0);
  // Under the pointer it takes the hover of the secondary color.
  let (x, y) = (chip.x + 6.0, chip.y + chip.height / 2.0);
  stage.tree.mouse_move(x, y);
  stage.pass();
  assert_eq!(tokens(&stage, light(PaletteColor::SecondaryHover)).len(), 1);
  // A click on its text selects the whole of it.
  press(&mut stage, (x, y));
  assert_eq!(controller.selection().unwrap().range(), 0..4);
  assert_eq!(tokens(&stage, light(PaletteColor::Primary)).len(), 1);
}

#[test]
fn tokens_and_text_share_the_rows_of_a_token_input_on_rows() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .child(
        TokenInput::new(Signal::new(
          "rust wgpu naga winit cosmic taffy parley vello kurbo peniko ".to_owned(),
        ))
        .find_tokens(|text| Token::separated(text, ' '))
        .rows(2, 6)
        .id("tags"),
      )
      .into()
  });
  let chips = tokens(&stage, light(PaletteColor::Secondary));
  assert_eq!(chips.len(), 10);
  let rows: Vec<f32> = chips.iter().map(|chip| chip.y.round()).fold(Vec::new(), |mut rows, y| {
    if !rows.contains(&y) {
      rows.push(y);
    }
    rows
  });
  assert!(rows.len() >= 2, "they wrap: {rows:?}");
  assert!(
    rows[1] - rows[0] >= 26.0,
    "a row holds a token with room around it: {rows:?}"
  );
  let (_, _, _, height) = stage.bounds("tags");
  assert!(height >= 2.0 * 26.0, "as high as its rows: {height}");
}

#[test]
fn read_only_and_disabled_tokens_have_no_cross() {
  let stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .spacing(12.0)
      .child(tags(Signal::new("rust ".to_owned())).read_only(true).id("read"))
      .child(tags(Signal::new("wgpu ".to_owned())).disabled(true).id("off"))
      .child(
        TokenInput::new(Signal::new("naga".to_owned()))
          .find_tokens(|_| vec![Token::new(0..4).removable(false)])
          .id("fixed"),
      )
      .into()
  });
  assert_eq!(tokens(&stage, light(PaletteColor::Secondary)).len(), 3);
  assert!(crosses(&stage).is_empty());
}

#[test]
fn a_disabled_token_input_takes_nothing() {
  let value = Signal::new("rust ".to_owned());
  let bound = value.clone();
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(tags(bound.clone()).disabled(true))
      .into()
  });
  assert_eq!(stage.fill_color("tags"), Some(light(PaletteColor::Muted)));
  stage.click("tags");
  stage.key("Tab");
  assert!(stage.tree.focused_element().is_none());
  stage.tree.text_input_replace(0..0, "x");
  stage.pass();
  assert_eq!(value.get(), "rust ");
}

#[test]
fn a_field_judges_a_token_input() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .padding(8.0)
      .child(Field::new("Tags", tags(Signal::new("rust ".to_owned()))).error("Add at least two tags."))
      .into()
  });
  assert_eq!(edge(&mut stage, "tags"), (1.0, light(PaletteColor::Destructive)));
}

#[test]
fn a_rule_of_a_theme_changes_the_tokens_and_a_renderer_the_anatomy() {
  let app = App::new();
  app.theme().set_recipe::<TokenInput>(
    <TokenInput as Themed>::recipe().base(TokenInputPart::Token, |s| s.background(PaletteColor::Info).height(22.0)),
  );
  let rendered = Arc::new(Mutex::new(0));
  let told = rendered.clone();
  let renderer: TokenInputRenderer = Arc::new(move |view: TokenInputView| {
    *told.lock().unwrap() += view.tokens.len();
    view.render()
  });
  app.theme().set_renderer::<TokenInput>(renderer);
  let stage = Stage::in_app(app, |_| {
    Column::new()
      .padding(8.0)
      .child(tags(Signal::new("rust wgpu ".to_owned())))
      .into()
  });
  let chips = tokens(&stage, light(PaletteColor::Info));
  assert_eq!(chips.len(), 2);
  assert_eq!(chips[0].height, 22.0);
  assert!(*rendered.lock().unwrap() >= 2, "the theme's renderer saw both tokens");
}

fn people() -> Vec<Mention> {
  ["Ivan Zaida", "Ivy Chen", "Ivo Kovac", "Mara Lind"]
    .into_iter()
    .map(|name| Mention::new(name).avatar(Avatar::new(name)))
    .collect()
}

/// A mentions field in a window of its own size, so that its list is painted.
fn comment(value: Signal<String>, mentions: MentionsController) -> Stage {
  Stage::new(move |_| {
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(
        Mentions::new(value.clone(), &mentions)
          .trigger('@', people())
          .trigger('#', |typed: &str| {
            vec![Mention::new(&format!("{typed}-team")).text(&format!("#{typed}-team"))]
          })
          .id("comment"),
      )
      .into()
  })
}

/// Types `text` at the end of the focused field.
fn type_at_end(stage: &mut Stage, value: &Signal<String>, text: &str) {
  let end = value.get().len();
  stage.tree.text_input_replace(end..end, text);
  stage.pass();
}

fn highlighted(stage: &Stage) -> Vec<Quad> {
  stage
    .quads()
    .into_iter()
    .filter(|quad| {
      matches!(&quad.content, QuadContent::Rect { color, .. } if *color == light(PaletteColor::Highlight))
        && quad.height == 36.0
    })
    .collect()
}

#[test]
fn mentions_is_a_box_of_280_and_a_trigger_opens_the_offers_under_it() {
  let value = Signal::new(String::new());
  let mut stage = comment(value.clone(), MentionsController::new());
  let (_, _, width, height) = stage.bounds("comment");
  assert_eq!(width, 280.0);
  assert!(height >= 64.0, "at least 64 high: {height}");
  assert!(!stage.paints("Ivan Zaida"), "no list before a trigger");

  stage.key("Tab");
  type_at_end(&mut stage, &value, "Thanks for the review @iv");
  for name in ["Ivan Zaida", "Ivy Chen", "Ivo Kovac"] {
    assert!(stage.paints(name), "{name} is offered");
  }
  assert!(!stage.paints("Mara Lind"), "what does not have what was typed is not");
  // The first offer is the one Enter chooses, filled with the highlight.
  let active = highlighted(&stage);
  assert_eq!(active.len(), 1);
  let ivan = stage.text_quad("Ivan Zaida").unwrap();
  assert!(ivan.y >= active[0].y && ivan.y < active[0].y + 36.0);
  // The list hangs under the text, inside the window.
  let (_, top, ..) = stage.bounds("comment");
  assert!(ivan.y > top + 8.0);
}

#[test]
fn down_and_enter_choose_an_offer_which_stands_as_a_mention() {
  let value = Signal::new(String::new());
  let mentions = MentionsController::new();
  let mut stage = comment(value.clone(), mentions.clone());
  stage.key("Tab");
  type_at_end(&mut stage, &value, "Thanks @iv");
  stage.key("ArrowDown");
  let chosen = highlighted(&stage);
  let ivy = stage.text_quad("Ivy Chen").unwrap();
  assert!(ivy.y >= chosen[0].y && ivy.y < chosen[0].y + 36.0, "Down moves to Ivy");
  stage.key("Enter");
  assert_eq!(value.get(), "Thanks @Ivy Chen ");
  assert!(!stage.paints("Ivan Zaida"), "the list is closed");
  assert_eq!(mentions.mentioned(), [Arc::from("@Ivy Chen")]);
  assert_eq!(
    tokens(&stage, light(PaletteColor::InfoMuted)).len(),
    1,
    "the mention's fill"
  );

  // Backspace deletes the space, then selects the mention, then deletes it.
  stage.key("Backspace");
  stage.key("Backspace");
  assert_eq!(value.get(), "Thanks @Ivy Chen");
  assert_eq!(mentions.input().selection().unwrap().range(), 7..16);
  stage.key("Backspace");
  assert_eq!(value.get(), "Thanks ");
}

#[test]
fn a_disabled_offer_is_dimmed_passed_by_the_arrows_and_chosen_by_nothing() {
  let value = Signal::new(String::new());
  let mentions = MentionsController::new();
  let (bound, kept) = (value.clone(), mentions.clone());
  let mut stage = Stage::new(move |_| {
    let offers = vec![
      Mention::new("Ivan Zaida").id("ivan").key("ivan"),
      Mention::new("Ivy Chen").id("ivy").disabled(true),
      Mention::new("Ivo Kovac").id("ivo"),
    ];
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(Mentions::new(bound.clone(), &kept).trigger('@', offers).id("comment"))
      .into()
  });
  stage.key("Tab");
  type_at_end(&mut stage, &value, "@iv");
  // Each offer's row has the id it was given.
  let (_, ivy_y, _, ivy_height) = stage.bounds("ivy");
  assert_eq!(ivy_height, 36.0);
  let (_, ivo_y, ..) = stage.bounds("ivo");
  // Down passes the disabled offer by: from Ivan to Ivo.
  stage.key("ArrowDown");
  let lit = highlighted(&stage);
  assert_eq!(lit.len(), 1);
  assert_eq!(lit[0].y, ivo_y, "Ivy is passed by");
  stage.key("ArrowUp");
  assert_eq!(highlighted(&stage)[0].y, stage.bounds("ivan").1);
  // The pointer does not light it, and a click on it chooses nothing.
  let (x, ..) = stage.bounds("ivy");
  stage.tree.mouse_move(x + 20.0, ivy_y + 18.0);
  stage.pass();
  assert!(
    highlighted(&stage).iter().all(|quad| quad.y != ivy_y),
    "the pointer does not light it"
  );
  stage.tree.mouse_down(x + 20.0, ivy_y + 18.0, MouseButton::Left);
  stage.tree.mouse_up(x + 20.0, ivy_y + 18.0, MouseButton::Left);
  stage.pass();
  assert_eq!(value.get(), "@iv", "nothing is chosen");
  assert!(mentions.mentioned().is_empty());
}

#[test]
fn a_disabled_first_offer_leaves_enter_on_the_next() {
  let value = Signal::new(String::new());
  let mentions = MentionsController::new();
  let (bound, kept) = (value.clone(), mentions.clone());
  let mut stage = Stage::new(move |_| {
    let offers = vec![Mention::new("Ivan Zaida").disabled(true), Mention::new("Ivy Chen")];
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(Mentions::new(bound.clone(), &kept).trigger('@', offers).id("comment"))
      .into()
  });
  stage.key("Tab");
  type_at_end(&mut stage, &value, "@iv");
  stage.key("Enter");
  assert_eq!(value.get(), "@Ivy Chen ");
}

#[test]
fn escape_puts_the_list_away_and_typing_goes_on_as_text() {
  let value = Signal::new(String::new());
  let mut stage = comment(value.clone(), MentionsController::new());
  stage.key("Tab");
  type_at_end(&mut stage, &value, "@iv");
  assert!(stage.paints("Ivan Zaida"));
  stage.key("Escape");
  assert!(!stage.paints("Ivan Zaida"));
  assert!(stage.tree.focused_element().is_some(), "the field keeps the focus");
  type_at_end(&mut stage, &value, "y");
  assert!(!stage.paints("Ivy Chen"), "still away for this trigger");
  assert_eq!(value.get(), "@ivy");
  stage.key("Enter");
  assert_eq!(value.get(), "@ivy\n", "Enter is a new line again");
}

#[test]
fn a_click_on_an_offer_chooses_it_and_a_function_offers_what_it_finds() {
  let value = Signal::new(String::new());
  let mut stage = comment(value.clone(), MentionsController::new());
  stage.key("Tab");
  type_at_end(&mut stage, &value, "ask #design");
  assert!(stage.paints("design-team"));
  let offer = stage.text_quad("design-team").unwrap();
  press(&mut stage, middle(&offer));
  assert_eq!(value.get(), "ask #design-team ");
  assert_eq!(
    stage
      .tree
      .focused_element()
      .and_then(|element| element.id().map(str::to_owned))
      .as_deref(),
    Some("comment"),
    "the press kept the focus in the field"
  );
}

/// The panel of the list of offers: the popover's fill, 220 wide.
fn list_panel(stage: &Stage) -> Option<Quad> {
  stage.quads().into_iter().find(|quad| {
    matches!(&quad.content, QuadContent::Rect { color, .. } if *color == light(PaletteColor::Popover))
      && quad.width == 220.0
  })
}

/// Whether the list stands under the trigger at byte `at` of the field, as the field was laid out last: its left at
/// the trigger's, its top 4 under the trigger's line.
fn stands_at_trigger(stage: &mut Stage, mentions: &MentionsController, at: usize) {
  let panel = list_panel(stage).expect("the list is painted");
  let (x, y, ..) = stage.bounds("comment");
  let point = mentions.input().caret_point(at).unwrap();
  // The box's padding is 12 across and 8 down.
  let (left, top) = (x + 12.0 + point.x, y + 8.0 + point.y + point.height + 4.0);
  assert!(point.x > 50.0, "the trigger is well into the line: {}", point.x);
  assert!(
    (panel.x - left).abs() < 1.0,
    "at the trigger's left: {} for {left}",
    panel.x
  );
  assert!(
    (panel.y - top).abs() < 1.0,
    "under the trigger's line: {} for {top}",
    panel.y
  );
}

#[test]
fn the_list_stands_at_a_trigger_that_arrives_in_a_paste_at_the_first_paint() {
  let value = Signal::new(String::new());
  let mentions = MentionsController::new();
  let mut stage = comment(value.clone(), mentions.clone());
  stage.key("Tab");
  // The whole line at once, as a paste puts it: the trigger is nowhere the text laid out before had.
  stage.tree.text_input_replace(0..0, "Thanks for the review @iv");
  stage.pass_after(std::time::Duration::ZERO);
  stands_at_trigger(&mut stage, &mentions, 22);
}

#[test]
fn the_list_stands_at_a_trigger_in_a_value_the_app_sets_at_the_first_paint() {
  let value = Signal::new(String::new());
  let mentions = MentionsController::new();
  let mut stage = comment(value.clone(), mentions.clone());
  stage.key("Tab");
  value.set("Ping the release owner @iv".to_owned());
  stage.pass_after(std::time::Duration::ZERO);
  assert!(stage.paints("Ivan Zaida"), "the caret was at the end, and stays there");
  stands_at_trigger(&mut stage, &mentions, 23);
}

/// A token input over `items`, with the comma that makes an item, the draft in `draft` and what the app is told
/// of the list in `told`.
fn listed(
  items: &Signal<Vec<String>>,
  draft: &Signal<String>,
  controller: &TextInputController,
  told: &Arc<Mutex<Vec<Vec<String>>>>,
) -> Stage {
  let (items, draft, controller, told) = (items.clone(), draft.clone(), controller.clone(), told.clone());
  let mut stage = Stage::new(move |_| {
    let told = told.clone();
    Column::new()
      .padding(8.0)
      .child(
        TokenInput::list(items.clone())
          .query(draft.clone())
          .controller(controller.clone())
          .on_change(move |items| told.lock().unwrap().push(items.to_vec()))
          .id("tags"),
      )
      .into()
  });
  stage.key("Tab");
  stage
}

fn strings(items: &[&str]) -> Vec<String> {
  items.iter().map(|item| (*item).to_owned()).collect()
}

/// Types `text` where the caret of the focused input is.
fn type_text(stage: &mut Stage, controller: &TextInputController, text: &str) {
  controller.replace_selection(text).unwrap();
  stage.pass();
}

#[test]
fn a_list_holds_its_tokens_and_what_is_typed_is_a_draft_apart() {
  let (items, draft) = (Signal::new(strings(&["rust", "wgpu"])), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  assert_eq!(crosses(&stage).len(), 2, "a token for each item");

  // What is typed is no item: the list is as it was, and nothing is told of it.
  type_text(&mut stage, &controller, "ve");
  type_text(&mut stage, &controller, "llo");
  assert_eq!(items.get(), strings(&["rust", "wgpu"]));
  assert_eq!(draft.get(), "vello");
  assert!(told.lock().unwrap().is_empty());
  assert_eq!(crosses(&stage).len(), 2);

  // The separator makes an item of the draft, which is told once.
  type_text(&mut stage, &controller, ",");
  assert_eq!(items.get(), strings(&["rust", "wgpu", "vello"]));
  assert_eq!(draft.get(), "");
  assert_eq!(told.lock().unwrap().as_slice(), [strings(&["rust", "wgpu", "vello"])]);
  assert_eq!(crosses(&stage).len(), 3);

  // The caret is after the new token: what is typed next is the next draft.
  type_text(&mut stage, &controller, "taffy");
  assert_eq!(draft.get(), "taffy");
  assert_eq!(items.get().len(), 3);
}

#[test]
fn on_query_is_told_the_draft_a_person_types_and_not_what_the_app_sets() {
  let (items, draft) = (Signal::new(strings(&["rust"])), Signal::new(String::new()));
  let controller = TextInputController::new();
  let queries = Arc::new(Mutex::new(Vec::new()));
  let (held, typed, input, told) = (items.clone(), draft.clone(), controller.clone(), queries.clone());
  let mut stage = Stage::new(move |_| {
    let told = told.clone();
    Column::new()
      .padding(8.0)
      .child(
        TokenInput::list(held.clone())
          .query(typed.clone())
          .controller(input.clone())
          .on_query(move |query| told.lock().unwrap().push(query.to_owned()))
          .id("tags"),
      )
      .into()
  });
  stage.key("Tab");
  type_text(&mut stage, &controller, "we");
  type_text(&mut stage, &controller, "b");
  assert_eq!(*queries.lock().unwrap(), ["we", "web"]);
  // The app sets the query: shown, and not told back.
  draft.set("wasm".to_owned());
  stage.pass();
  assert_eq!(draft.get(), "wasm");
  assert_eq!(queries.lock().unwrap().len(), 2);
}

#[test]
fn enter_makes_an_item_of_the_draft_with_the_spaces_in_it() {
  let (items, draft) = (Signal::new(strings(&["Kyiv"])), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  type_text(&mut stage, &controller, "New York");
  assert_eq!(items.get(), strings(&["Kyiv"]), "a space is no separator here");
  stage.key("Enter");
  assert_eq!(items.get(), strings(&["Kyiv", "New York"]));
  assert_eq!(draft.get(), "");
  assert_eq!(crosses(&stage).len(), 2);
  // With no draft Enter makes nothing.
  stage.key("Enter");
  assert_eq!(items.get().len(), 2);
  assert_eq!(told.lock().unwrap().len(), 1);
}

#[test]
fn a_pasted_list_adds_each_of_its_items() {
  let (items, draft) = (Signal::new(Vec::new()), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  type_text(&mut stage, &controller, "rust, wgpu,vello");
  assert_eq!(items.get(), strings(&["rust", "wgpu"]));
  assert_eq!(draft.get(), "vello", "what has no separator after it is still typed");
}

#[test]
fn a_cross_and_backspace_take_an_item_out_of_the_list() {
  let (items, draft) = (
    Signal::new(strings(&["rust", "wgpu", "naga"])),
    Signal::new(String::new()),
  );
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  let cross = crosses(&stage).swap_remove(1);
  press(&mut stage, middle(&cross));
  assert_eq!(items.get(), strings(&["rust", "naga"]));
  assert_eq!(told.lock().unwrap().as_slice(), [strings(&["rust", "naga"])]);
  assert_eq!(crosses(&stage).len(), 2);

  // Backspace after the last token selects it, and the next takes it away.
  stage.key("Backspace");
  assert_eq!(items.get(), strings(&["rust", "naga"]), "selected, not gone");
  assert_eq!(
    tokens(&stage, light(PaletteColor::Primary)).len(),
    1,
    "the selected token"
  );
  stage.key("Backspace");
  assert_eq!(items.get(), strings(&["rust"]));
  assert_eq!(crosses(&stage).len(), 1);
}

#[test]
fn a_list_the_app_sets_is_shown_with_the_draft_kept() {
  let (items, draft) = (Signal::new(strings(&["rust"])), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  type_text(&mut stage, &controller, "ve");
  items.set(strings(&["rust", "wgpu", "naga"]));
  stage.pass();
  assert_eq!(crosses(&stage).len(), 3);
  assert_eq!(draft.get(), "ve");
  assert!(
    told.lock().unwrap().is_empty(),
    "the app is not told of what it did itself"
  );
  type_text(&mut stage, &controller, "l");
  assert_eq!(
    draft.get(),
    "vel",
    "what was typed is still in the input, after the tokens"
  );

  // The app's draft is what the input holds after its tokens.
  draft.set(String::new());
  stage.pass();
  type_text(&mut stage, &controller, "x");
  assert_eq!(draft.get(), "x");
  assert_eq!(items.get().len(), 3);
}

#[test]
fn what_is_typed_among_the_tokens_goes_to_the_draft_after_them() {
  let (items, draft) = (Signal::new(strings(&["rust", "wgpu"])), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  controller.select(0, 0).unwrap();
  stage.pass();
  type_text(&mut stage, &controller, "x");
  assert_eq!(items.get(), strings(&["rust", "wgpu"]), "no token's text changed");
  assert_eq!(draft.get(), "x");
  type_text(&mut stage, &controller, "y");
  assert_eq!(draft.get(), "xy", "the caret followed the draft");
}

#[test]
fn left_and_right_take_the_caret_past_a_token_and_its_mark_in_one_step() {
  let (items, draft) = (Signal::new(strings(&["rust", "wgpu"])), Signal::new(String::new()));
  let (controller, told) = (TextInputController::new(), Arc::new(Mutex::new(Vec::new())));
  let mut stage = listed(&items, &draft, &controller, &told);
  type_text(&mut stage, &controller, "ve");
  let caret = |controller: &TextInputController| controller.selection().unwrap().caret;
  let end = caret(&controller);

  // Through the draft a letter at a time, then past each token whole: no stop between a token and its mark.
  stage.key("ArrowLeft");
  stage.key("ArrowLeft");
  let draft_start = caret(&controller);
  assert_eq!(draft_start, end - 2);
  stage.key("ArrowLeft");
  let second = caret(&controller);
  stage.key("ArrowLeft");
  assert_eq!(caret(&controller), 0, "before the first token");
  assert!(0 < second && second < draft_start, "before the second token: {second}");
  stage.key("ArrowLeft");
  assert_eq!(caret(&controller), 0);

  stage.key("ArrowRight");
  assert_eq!(caret(&controller), second, "after the first token and its mark");
  stage.key("ArrowRight");
  assert_eq!(
    caret(&controller),
    draft_start,
    "after the second, where the draft starts"
  );
  assert_eq!(items.get(), strings(&["rust", "wgpu"]));
  assert_eq!(draft.get(), "ve");
}

/// Takes the focus from the token input `id`, as the app does.
fn leave(stage: &mut Stage, id: &str) {
  stage.tree.get_element_by_id_mut(id).expect("the token input").blur();
  stage.pass();
}

#[test]
fn on_blur_hears_the_text_of_a_token_input_as_the_focus_leaves_it() {
  let value = Signal::new("Hello ".to_owned());
  let (left, controller) = (Arc::new(Mutex::new(Vec::new())), TextInputController::new());
  let (bound, told, input) = (value.clone(), left.clone(), controller.clone());
  let mut stage = Stage::new(move |_| {
    let told = told.clone();
    Column::new()
      .padding(8.0)
      .child(
        TokenInput::new(bound.clone())
          .controller(input.clone())
          .on_blur(move |text| told.lock().unwrap().push(text.to_owned()))
          .id("prompt"),
      )
      .into()
  });
  stage.key("Tab");
  let end = value.get().len();
  controller.select(end, end).unwrap();
  type_text(&mut stage, &controller, "{{name}}");
  assert!(left.lock().unwrap().is_empty(), "typing is not leaving");
  leave(&mut stage, "prompt");
  assert_eq!(*left.lock().unwrap(), ["Hello {{name}}"]);
}

#[test]
fn on_blur_hears_the_draft_of_a_list_after_commit_on_blur_made_an_item_of_it() {
  for commit in [false, true] {
    let items = Signal::new(strings(&["ivan@lurq.dev"]));
    let (left, controller) = (Arc::new(Mutex::new(Vec::new())), TextInputController::new());
    let (held, told, input) = (items.clone(), left.clone(), controller.clone());
    let mut stage = Stage::new(move |_| {
      let told = told.clone();
      Column::new()
        .padding(8.0)
        .child(
          TokenInput::list(held.clone())
            .commit_on_blur(commit)
            .controller(input.clone())
            .on_blur(move |draft| told.lock().unwrap().push(draft.to_owned()))
            .id("to"),
        )
        .into()
    });
    stage.key("Tab");
    type_text(&mut stage, &controller, "not an address");
    leave(&mut stage, "to");
    if commit {
      assert_eq!(*left.lock().unwrap(), [""], "the draft is an item now");
      assert_eq!(items.get(), strings(&["ivan@lurq.dev", "not an address"]));
    } else {
      assert_eq!(*left.lock().unwrap(), ["not an address"], "the draft stays typed");
      assert_eq!(items.get(), strings(&["ivan@lurq.dev"]));
    }
  }
}

#[test]
fn the_look_of_a_token_under_the_pointer_comes_and_goes_by_degrees() {
  let value = Signal::new("rust wgpu ".to_owned());
  let bound = value.clone();
  let mut stage = Stage::new(move |_| Column::new().padding(8.0).child(tags(bound.clone())).into());
  let (rest, over) = (light(PaletteColor::Secondary), light(PaletteColor::SecondaryHover));
  let chip = tokens(&stage, rest).swap_remove(0);
  let (x, y) = (chip.x + 6.0, chip.y + chip.height / 2.0);
  // The fill of the first token: neither the rest nor the hover while it is on its way.
  let first = |stage: &Stage| {
    stage
      .quads()
      .into_iter()
      .filter(|quad| {
        matches!(&quad.content, QuadContent::Rect { .. }) && quad.border_radius.is_some() && quad.height <= 30.0
      })
      .find(|quad| (quad.x - chip.x).abs() < 0.5 && (quad.y - chip.y).abs() < 0.5)
      .and_then(|quad| match quad.content {
        QuadContent::Rect { color, .. } => Some(color),
        _ => None,
      })
  };
  stage.tree.mouse_move(x, y);
  stage.pass_after(std::time::Duration::ZERO);
  stage.pass_after(std::time::Duration::from_millis(60));
  let on_its_way = first(&stage);
  assert!(
    on_its_way.is_some_and(|fill| fill != rest && fill != over),
    "on its way to the hover: {on_its_way:?}"
  );
  assert!(stage.tree.has_active_timeline(), "and drawing frames for it");
  stage.pass();
  assert_eq!(first(&stage), Some(over));
  assert!(!stage.tree.has_active_timeline());
  // And back as the pointer leaves it.
  stage.tree.mouse_move(390.0, 290.0);
  stage.pass_after(std::time::Duration::ZERO);
  stage.pass_after(std::time::Duration::from_millis(60));
  let back = first(&stage);
  assert!(
    back.is_some_and(|fill| fill != rest && fill != over),
    "on its way back: {back:?}"
  );
  stage.pass();
  assert_eq!(first(&stage), Some(rest));
}

/// The quads that draw `text`.
fn texts(stage: &Stage, text: &str) -> Vec<Quad> {
  stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text: drawn, .. } if drawn == text))
    .collect()
}

#[test]
fn a_list_told_so_says_its_placeholder_after_its_tokens_while_nothing_is_typed() {
  let (items, draft, controller) = (
    Signal::new(strings(&["KON-63"])),
    Signal::new(String::new()),
    TextInputController::new(),
  );
  let (held, typed, input) = (items.clone(), draft.clone(), controller.clone());
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .width(360.0)
      .child(
        TokenInput::list(held.clone())
          .query(typed.clone())
          .separators([',', ' '])
          .placeholder("Add a task…")
          .placeholder_after_tokens(true)
          .controller(input.clone())
          .full_width(true)
          .id("tasks"),
      )
      .into()
  });
  stage.key("Tab");

  // After the chip, on its line, in the placeholder's color.
  let cross = &crosses(&stage)[0];
  let prompts = texts(&stage, "Add a task…");
  assert_eq!(prompts.len(), 1, "the placeholder is drawn once, after the chip");
  let prompt = &prompts[0];
  assert!(
    prompt.x >= cross.x + cross.width,
    "{} after the cross at {}",
    prompt.x,
    cross.x
  );
  let (center, chip): (f32, f32) = (prompt.y + prompt.height / 2.0, cross.y + cross.height / 2.0);
  assert!((center - chip).abs() <= 2.0, "on the chip's line: {center} and {chip}");
  let muted = light(PaletteColor::MutedForeground);
  assert!(
    matches!(&prompt.content, QuadContent::Text { style, .. } if style.color == muted),
    "in the placeholder's color"
  );
  // It is no part of the value: the list is its item and the draft is empty.
  assert_eq!(items.get(), strings(&["KON-63"]));
  assert_eq!(draft.get(), "");

  // A press on it puts the caret where the draft starts; a character typed takes it away.
  press(&mut stage, middle(prompt));
  type_text(&mut stage, &controller, "K");
  assert_eq!(draft.get(), "K");
  assert_eq!(items.get(), strings(&["KON-63"]));
  assert!(texts(&stage, "Add a task…").is_empty(), "gone while something is typed");
  stage.key("Backspace");
  assert_eq!(draft.get(), "");
  assert_eq!(texts(&stage, "Add a task…").len(), 1, "back once the draft is empty");

  // With the list empty the input's own placeholder is drawn, once.
  items.set(Vec::new());
  stage.pass();
  assert_eq!(texts(&stage, "Add a task…").len(), 1);
}

#[test]
fn a_list_says_its_placeholder_only_while_it_is_empty_unless_told() {
  let items = Signal::new(strings(&["KON-63"]));
  let held = items.clone();
  let stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(TokenInput::list(held.clone()).placeholder("Add a task…").id("tasks"))
      .into()
  });
  assert!(texts(&stage, "Add a task…").is_empty());
}

#[test]
fn in_text_that_runs_right_to_left_the_arrow_that_points_right_goes_back_past_a_token_whole() {
  // Two tokens of two Hebrew letters and an x: the first at 0..4, the second at 5..9.
  let value = Signal::new("\u{5d0}\u{5d1} \u{5d2}\u{5d3} x".to_owned());
  let controller = TextInputController::new();
  let (bound, held) = (value.clone(), controller.clone());
  let mut stage = Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(tags(bound.clone()).controller(held.clone()))
      .into()
  });
  stage.key("Tab");
  // After the second token and its space, Right goes over the space, then over the token at once.
  controller.select(10, 10).unwrap();
  stage.key("ArrowRight");
  stage.key("ArrowRight");
  assert_eq!(
    controller.selection().unwrap().caret,
    5,
    "from the end of the token to its start"
  );
  stage.key("ArrowLeft");
  assert_eq!(controller.selection().unwrap().caret, 9, "and Left goes on over it");
}
