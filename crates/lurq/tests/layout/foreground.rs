use lurq::{
  app::{
    App, Tree,
    component::Component,
    ctx::Ctx,
    theme::{PaletteColor, TypographyStyle},
  },
  components::{Column, Popup, Row, Text},
  core::ElementRef,
  layout::{Constraints, Size, quad::QuadContent, text_style::TextStyle},
  node::{BackgroundColor, Element, color::Color},
};

use crate::support::TestSurface;

const RED: Color = Color::new(200, 30, 30, 255);
const BLUE: Color = Color::new(30, 60, 200, 255);
const GREEN: Color = Color::new(20, 160, 80, 255);
/// The theme's foreground: what text that names no color is drawn in.
const INK: Color = Color::new(9, 9, 11, 255);

fn painted(app: &mut App, root: impl Into<Element>) -> Tree {
  let mut tree = Tree::new();
  tree.set_root(root);
  tree.set_layout_constraints_override(Some(Constraints::loose(Size::new(400.0, 300.0))));
  tree.pass(app, &TestSurface);
  tree
}

fn text_colors(tree: &Tree) -> Vec<(String, Color)> {
  tree
    .resolve_quads(tree.last_layout().unwrap())
    .iter()
    .filter_map(|quad| match &quad.content {
      QuadContent::Text { text, style, .. } => Some((text.clone(), style.color)),
      _ => None,
    })
    .collect()
}

fn color_of(tree: &Tree, text: &str) -> Color {
  text_colors(tree)
    .into_iter()
    .find_map(|(painted, color)| (painted == text).then_some(color))
    .unwrap_or_else(|| panic!("no text {text:?} was painted"))
}

/// The fills of the rectangles of `width` by 6 that were painted, in the order they are painted.
fn fills(tree: &Tree, width: f32) -> Vec<Color> {
  tree
    .resolve_quads(tree.last_layout().unwrap())
    .iter()
    .filter_map(|quad| match &quad.content {
      QuadContent::Rect { color, .. } if quad.width == width && quad.height == 6.0 => Some(*color),
      _ => None,
    })
    .collect()
}

#[test]
fn a_fill_of_the_current_foreground_is_the_color_a_text_there_would_have() {
  let mark = |width: f32| {
    Row::new()
      .size(width, 6.0)
      .background(BackgroundColor::CurrentForeground)
  };
  let mut app = App::new();
  let tree = painted(
    &mut app,
    Column::new()
      // With no foreground above it, the theme's.
      .child(mark(10.0))
      // The nearest foreground above it, and the element's own before that.
      .child(
        Row::new()
          .foreground(RED)
          .child(mark(20.0))
          .child(Row::new().foreground(BLUE).child(mark(30.0)))
          .child(mark(40.0).foreground(GREEN)),
      ),
  );
  assert_eq!(fills(&tree, 10.0), [INK]);
  assert_eq!(fills(&tree, 20.0), [RED]);
  assert_eq!(fills(&tree, 30.0), [BLUE]);
  assert_eq!(fills(&tree, 40.0), [GREEN]);
}

#[test]
fn text_is_drawn_in_the_foreground_of_its_nearest_ancestor() {
  let mut app = App::new();
  let tree = painted(
    &mut app,
    Column::new()
      .foreground(RED)
      .child(Text::new("outer"))
      .child(Row::new().foreground(BLUE).child(Row::new().child(Text::new("inner")))),
  );

  assert_eq!(color_of(&tree, "outer"), RED);
  assert_eq!(color_of(&tree, "inner"), BLUE);
}

#[test]
fn a_foreground_ends_with_the_element_that_set_it() {
  let mut app = App::new();
  let tree = painted(
    &mut app,
    Column::new()
      .child(Text::new("before"))
      .child(Row::new().foreground(RED).child(Text::new("inside")))
      .child(Text::new("after")),
  );

  assert_eq!(color_of(&tree, "before"), INK);
  assert_eq!(color_of(&tree, "inside"), RED);
  assert_eq!(color_of(&tree, "after"), INK);
}

#[test]
fn text_with_no_foreground_above_keeps_its_typography_color() {
  let mut app = App::new();
  app.theme().set_typography_style(
    TypographyStyle::Caption,
    TextStyle {
      color: GREEN,
      ..TextStyle::default()
    },
  );
  let tree = painted(
    &mut app,
    Column::new()
      .child(Text::new("body"))
      .child(Text::new("caption").variant(TypographyStyle::Caption)),
  );

  assert_eq!(color_of(&tree, "body"), INK);
  assert_eq!(color_of(&tree, "caption"), GREEN);
}

#[test]
fn a_foreground_replaces_the_color_of_a_typography_style() {
  let mut app = App::new();
  app.theme().set_typography_style(
    TypographyStyle::Caption,
    TextStyle {
      color: GREEN,
      ..TextStyle::default()
    },
  );
  let tree = painted(
    &mut app,
    Column::new()
      .foreground(RED)
      .child(Text::new("caption").variant(TypographyStyle::Caption)),
  );

  assert_eq!(color_of(&tree, "caption"), RED);
}

#[test]
fn a_color_the_text_names_wins_over_the_foreground() {
  let mut app = App::new();
  let styled = TextStyle {
    color: BLUE,
    ..TextStyle::default()
  };
  let tree = painted(
    &mut app,
    Column::new()
      .foreground(RED)
      .child(Text::new("colored").color(GREEN))
      .child(Text::styled("styled", styled)),
  );

  assert_eq!(color_of(&tree, "colored"), GREEN);
  assert_eq!(color_of(&tree, "styled"), BLUE);
}

#[test]
fn a_text_can_set_its_own_foreground() {
  let mut app = App::new();
  let tree = painted(&mut app, Column::new().child(Text::new("label").foreground(RED)));

  assert_eq!(color_of(&tree, "label"), RED);
}

#[test]
fn a_palette_role_as_foreground_follows_the_theme() {
  let mut app = App::new();
  app.theme().set_palette_color(PaletteColor::Primary, RED);
  let mut tree = painted(
    &mut app,
    Column::new()
      .foreground(PaletteColor::Primary)
      .child(Text::new("label")),
  );
  assert_eq!(color_of(&tree, "label"), RED);

  app.theme().set_palette_color(PaletteColor::Primary, BLUE);
  tree.pass(&mut app, &TestSurface);

  assert_eq!(color_of(&tree, "label"), BLUE);
}

#[test]
fn setting_a_foreground_on_a_live_element_repaints_it_in_place() {
  let mut app = App::new();
  let mut tree = painted(&mut app, Column::new().id("panel").child(Text::new("label")));
  let size_before = tree.last_layout().unwrap().size;

  tree.get_element_by_id_mut("panel").unwrap().set_foreground(RED);
  let report = tree.pass(&mut app, &TestSurface);

  assert!(report.required, "the new color is drawn");
  assert_eq!(color_of(&tree, "label"), RED);
  assert_eq!(tree.last_layout().unwrap().size, size_before);
}

struct PageWithPopup {
  anchor: ElementRef,
}

impl Component for PageWithPopup {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self {
      anchor: ElementRef::new(),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .foreground(RED)
      .child(Text::new("anchor").ref_element(self.anchor.clone()))
      .child(Popup::new(self.anchor.clone(), Column::new().child(Text::new("in popup"))).open_when(true))
  }
}

#[test]
fn the_content_of_a_popup_starts_from_no_foreground() {
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.mount_root::<PageWithPopup>(&mut app, ());
  tree.pass(&mut app, &TestSurface);
  tree.pass(&mut app, &TestSurface);

  assert_eq!(color_of(&tree, "anchor"), RED);
  assert_eq!(color_of(&tree, "in popup"), INK);
}

#[test]
fn text_that_names_no_color_is_drawn_in_the_themes_foreground() {
  let mut app = App::new();
  app.theme().set_palette_color(PaletteColor::Foreground, BLUE);
  app.theme().set_typography_style(
    TypographyStyle::Caption,
    TextStyle {
      color: GREEN,
      ..TextStyle::default()
    },
  );
  let tree = painted(
    &mut app,
    Column::new()
      .child(Text::new("body"))
      .child(Text::new("title").variant(TypographyStyle::Title))
      .child(Text::new("caption").variant(TypographyStyle::Caption))
      .child(Text::new("named").color(RED))
      .child(Text::styled("styled", TextStyle::default()))
      .child(Row::new().foreground(RED).child(Text::new("under"))),
  );

  assert_eq!(color_of(&tree, "body"), BLUE);
  assert_eq!(
    color_of(&tree, "title"),
    BLUE,
    "a typography style with the default color names none"
  );
  assert_eq!(
    color_of(&tree, "caption"),
    GREEN,
    "one with a color of its own keeps it"
  );
  assert_eq!(color_of(&tree, "named"), RED);
  assert_eq!(color_of(&tree, "styled"), BLUE, "so does a style given to the text");
  assert_eq!(color_of(&tree, "under"), RED, "a foreground above the text comes first");
}

#[test]
fn the_themes_foreground_is_a_role_like_any_other() {
  let mut app = App::new();
  assert_eq!(
    app.theme().palette_color(PaletteColor::Foreground),
    INK,
    "the foreground of the design"
  );
  let mut tree = painted(
    &mut app,
    Column::new()
      .child(Text::new("body"))
      .child(Text::new("role").color(PaletteColor::Foreground)),
  );
  assert_eq!(color_of(&tree, "body"), INK);

  app.theme().set_palette_color(PaletteColor::Foreground, GREEN);
  tree.request_redraw();
  tree.pass(&mut app, &TestSurface);

  assert_eq!(color_of(&tree, "body"), GREEN, "a change of the role repaints the text");
  assert_eq!(color_of(&tree, "role"), GREEN);
}

#[test]
fn a_text_input_is_drawn_in_the_themes_foreground() {
  let mut app = App::new();
  app.theme().set_palette_color(PaletteColor::Foreground, BLUE);
  let tree = painted(
    &mut app,
    lurq::components::TextInput::new(lurq::core::Signal::new("typed".to_owned())),
  );

  assert_eq!(color_of(&tree, "typed"), BLUE);
}

#[test]
fn a_style_that_keeps_the_default_color_names_none_and_takes_the_foreground_above() {
  use lurq::layout::text_style::TextStyle;
  let mut app = App::new();
  let plain = TextStyle {
    font_size: 20.0,
    ..TextStyle::default()
  };
  let colored = TextStyle {
    color: GREEN,
    ..TextStyle::default()
  };
  let tree = painted(
    &mut app,
    Column::new()
      .foreground(RED)
      .child(Text::styled("plain", plain))
      .child(Text::styled("colored", colored)),
  );
  assert_eq!(color_of(&tree, "plain"), RED, "a style with a size and no color");
  assert_eq!(color_of(&tree, "colored"), GREEN, "a style with a color keeps it");
}

/// The runs of the rich texts painted, each with its colour and whether it is underlined.
fn rich_runs(tree: &Tree) -> Vec<(String, Color, bool)> {
  tree
    .resolve_quads(tree.last_layout().unwrap())
    .iter()
    .filter_map(|quad| match &quad.content {
      QuadContent::RichText { spans, .. } => Some(spans.clone()),
      _ => None,
    })
    .flatten()
    .map(|span| (span.text.clone(), span.style.color, span.style.underline.is_some()))
    .collect()
}

// Issue #391: `.color()` on a rich text draws the runs that name no colour of their own in it, as on a plain text, over
// the foreground around it; a run with a colour keeps it, and a role of the palette is the theme's.
#[test]
fn a_rich_texts_color_draws_the_runs_that_name_none() {
  use lurq::layout::quad::RichTextSpan;
  let body = TextStyle {
    font_size: 14.0,
    ..TextStyle::default()
  };
  let colored = TextStyle {
    color: GREEN,
    ..body.clone()
  };
  let rich = || {
    Text::rich([
      RichTextSpan::new("Hello, ", body.clone()),
      RichTextSpan::new("world", colored.clone()),
    ])
  };
  let mut app = App::new();
  let tree = painted(&mut app, Column::new().foreground(BLUE).child(rich().color(RED)));
  let runs = rich_runs(&tree);
  assert!(runs.contains(&("Hello, ".to_owned(), RED, false)), "{runs:?}");
  assert!(
    runs.contains(&("world".to_owned(), GREEN, false)),
    "a run's own colour stays: {runs:?}"
  );

  let tree = painted(&mut app, Column::new().child(rich().color(PaletteColor::Primary)));
  let primary = app.theme().palette().get(PaletteColor::Primary);
  assert!(
    rich_runs(&tree)
      .iter()
      .any(|(text, color, _)| text == "Hello, " && *color == primary)
  );

  // Without one, the foreground around it, as before.
  let tree = painted(&mut app, Column::new().foreground(BLUE).child(rich()));
  assert!(rich_runs(&tree).contains(&("Hello, ".to_owned(), BLUE, false)));
}

// Issue #391: the other setters of a text reach a rich text's runs that have none of their own.
#[test]
fn a_rich_texts_underline_reaches_the_runs_that_have_none() {
  use lurq::layout::{
    quad::RichTextSpan,
    text_style::{TextStyle, TextUnderline},
  };
  let body = TextStyle::default();
  let line = TextUnderline::new();
  let tree = painted(
    &mut App::new(),
    Text::rich([
      RichTextSpan::new("plain ", body.clone()),
      RichTextSpan::new("link", body),
    ])
    .underline(line),
  );
  assert!(rich_runs(&tree).iter().all(|(_, _, underlined)| *underlined));
}
