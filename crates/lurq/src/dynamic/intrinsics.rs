//! The elements a binding builds by name, with their own properties beside the modifiers every element takes.

use super::{
  DynError, DynProps, DynType, Property, controls, media,
  modifiers::{ALIGNMENT_NAMES, ALIGNMENTS},
  names,
};
use crate::{
  app::theme::TypographyStyle,
  components::{Column, Rect, Row, ScrollBoth, ScrollHorizontal, ScrollVertical, Spacer, Stack, Text},
  layout::{layout_kind::Justify, stack_alignment::StackAlignment, text_style::TextAlign},
  node::{Element, dimension::Dimension},
};

/// What an intrinsic takes as children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Children {
  None,
  /// Any number of elements.
  Elements,
  /// One element; more are put in a column.
  One,
  /// Text: the binding joins its text children into the property `text`.
  Text,
}

/// An element a binding builds by name.
#[derive(Clone)]
pub struct Intrinsic {
  pub name: &'static str,
  pub doc: &'static str,
  pub children: Children,
  /// Its own properties; it takes every one of [`modifiers`](super::modifiers) besides.
  pub props: &'static [Property],
  build: fn(&mut DynProps, Vec<Element>) -> Result<Element, DynError>,
}

impl std::fmt::Debug for Intrinsic {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("Intrinsic")
      .field("name", &self.name)
      .field("children", &self.children)
      .finish_non_exhaustive()
  }
}

impl Intrinsic {
  /// A component of `lurq::ui`, as `#[lurq_macros::dynamic_component]` generates it.
  #[doc(hidden)]
  pub fn generated(
    name: &'static str,
    doc: &'static str,
    children: Children,
    props: &'static [Property],
    build: fn(&mut DynProps, Vec<Element>) -> Result<Element, DynError>,
  ) -> Self {
    Self {
      name,
      doc,
      children,
      props,
      build,
    }
  }
}

/// Every intrinsic: the engine's own and the controls written here, then every component of `lurq::ui` generated
/// from its own setters, but those written here.
pub fn intrinsics() -> &'static [Intrinsic] {
  static ALL: std::sync::OnceLock<Vec<Intrinsic>> = std::sync::OnceLock::new();
  ALL.get_or_init(|| {
    let mut all: Vec<Intrinsic> = INTRINSICS.to_vec();
    for generated in crate::ui::dynamic_intrinsics().into_iter().chain(building_blocks()) {
      if !all.iter().any(|written| written.name == generated.name) {
        all.push(generated);
      }
    }
    all
  })
}

pub fn intrinsic(name: &str) -> Option<&'static Intrinsic> {
  intrinsics().iter().find(|intrinsic| intrinsic.name == name)
}

/// Builds the intrinsic `name` with its properties and children: its own properties first, then every other one as a
/// modifier ([`Element::set_dynamic`]).
pub fn build(name: &str, mut props: DynProps, mut children: Vec<Element>) -> Result<Element, DynError> {
  let intrinsic = intrinsic(name).ok_or_else(|| DynError::UnknownElement(name.to_owned()))?;
  match intrinsic.children {
    Children::None | Children::Text if !children.is_empty() => {
      return Err(DynError::Value {
        modifier: format!("{name}'s children"),
        expected: if intrinsic.children == Children::Text {
          "text".into()
        } else {
          "none".into()
        },
        got: format!("{} elements", children.len()),
      });
    }
    Children::One if children.len() != 1 => children = vec![Column::new().with_children(children).into()],
    _ => {}
  }
  let mut element = (intrinsic.build)(&mut props, children)?;
  for (modifier, value) in props.into_rest() {
    element.set_dynamic(&modifier, value).map_err(|error| match error {
      DynError::UnknownModifier { modifier, .. } => DynError::UnknownModifier {
        element: name.to_owned(),
        modifier,
      },
      error => error,
    })?;
  }
  Ok(element)
}

const JUSTIFY: [(&str, Justify); 6] = [
  ("start", Justify::Start),
  ("end", Justify::End),
  ("center", Justify::Center),
  ("space_between", Justify::SpaceBetween),
  ("space_around", Justify::SpaceAround),
  ("space_evenly", Justify::SpaceEvenly),
];

const STACK_ALIGNMENTS: [(&str, StackAlignment); 9] = [
  ("top_start", StackAlignment::TopStart),
  ("top_center", StackAlignment::TopCenter),
  ("top_end", StackAlignment::TopEnd),
  ("center_start", StackAlignment::CenterStart),
  ("center", StackAlignment::Center),
  ("center_end", StackAlignment::CenterEnd),
  ("bottom_start", StackAlignment::BottomStart),
  ("bottom_center", StackAlignment::BottomCenter),
  ("bottom_end", StackAlignment::BottomEnd),
];

const VARIANTS: [(&str, TypographyStyle); 18] = [
  ("heading", TypographyStyle::Heading),
  ("title", TypographyStyle::Title),
  ("body", TypographyStyle::Body),
  ("description", TypographyStyle::Description),
  ("caption", TypographyStyle::Caption),
  ("label", TypographyStyle::Label),
  ("field_label", TypographyStyle::FieldLabel),
  ("button", TypographyStyle::Button),
  ("link", TypographyStyle::Link),
  ("mono", TypographyStyle::Mono),
  ("heading1", TypographyStyle::Heading1),
  ("heading2", TypographyStyle::Heading2),
  ("heading3", TypographyStyle::Heading3),
  ("heading4", TypographyStyle::Heading4),
  ("heading5", TypographyStyle::Heading5),
  ("heading6", TypographyStyle::Heading6),
  ("prose", TypographyStyle::Prose),
  ("article", TypographyStyle::Article),
];

const TEXT_ALIGNS: [(&str, TextAlign); 6] = [
  ("start", TextAlign::Start),
  ("left", TextAlign::Left),
  ("center", TextAlign::Center),
  ("right", TextAlign::Right),
  ("justified", TextAlign::Justified),
  ("end", TextAlign::End),
];

const JUSTIFY_NAMES: [&str; 6] = names(&JUSTIFY);
const STACK_ALIGN_NAMES: [&str; 9] = names(&STACK_ALIGNMENTS);
const VARIANT_NAMES: [&str; 18] = names(&VARIANTS);
const TEXT_ALIGN_NAMES: [&str; 6] = names(&TEXT_ALIGNS);

const LINE_PROPS: &[Property] = &[
  Property {
    name: "spacing",
    ty: DynType::Number,
    doc: "Room between its children.",
  },
  Property {
    name: "align_items",
    ty: DynType::Enum(&ALIGNMENT_NAMES),
    doc: "Where its children stand across it.",
  },
  Property {
    name: "justify",
    ty: DynType::Enum(&JUSTIFY_NAMES),
    doc: "How its children share its length.",
  },
  Property {
    name: "wrap",
    ty: DynType::Bool,
    doc: "Its children go on to another line when they do not fit.",
  },
];

macro_rules! line {
  ($builder:expr, $props:expr) => {{
    let mut line = $builder;
    if let Some(arg) = $props.take("spacing") {
      line = line.spacing(arg.f32()?);
    }
    if let Some(arg) = $props.take("align_items") {
      line = line.align_items(arg.one_of(&ALIGNMENTS)?);
    }
    if let Some(arg) = $props.take("justify") {
      line = line.justify(arg.one_of(&JUSTIFY)?);
    }
    if let Some(arg) = $props.take("wrap")
      && arg.bool()?
    {
      line = line.wrap();
    }
    Ok(line.into())
  }};
}

fn only(children: Vec<Element>) -> Element {
  children.into_iter().next().unwrap_or_else(|| Column::new().into())
}

static INTRINSICS: &[Intrinsic] = &[
  Intrinsic {
    name: "Row",
    doc: "Its children side by side.",
    children: Children::Elements,
    props: LINE_PROPS,
    build: |props, children| line!(Row::new().with_children(children), props),
  },
  Intrinsic {
    name: "Column",
    doc: "Its children one under another.",
    children: Children::Elements,
    props: LINE_PROPS,
    build: |props, children| line!(Column::new().with_children(children), props),
  },
  Intrinsic {
    name: "Stack",
    doc: "Its children one over another, the last on top.",
    children: Children::Elements,
    props: &[Property {
      name: "stack_align",
      ty: DynType::Enum(&STACK_ALIGN_NAMES),
      doc: "Where its children stand in it.",
    }],
    build: |props, children| {
      let mut stack = Stack::new().with_children(children);
      if let Some(arg) = props.take("stack_align") {
        stack = stack.stack_align(arg.one_of(&STACK_ALIGNMENTS)?);
      }
      Ok(stack.into())
    },
  },
  Intrinsic {
    name: "Text",
    doc: "A line or a paragraph of text.",
    children: Children::Text,
    props: &[
      Property {
        name: "text",
        ty: DynType::String,
        doc: "What it says.",
      },
      Property {
        name: "variant",
        ty: DynType::Enum(&VARIANT_NAMES),
        doc: "The theme's typography it is set in.",
      },
      Property {
        name: "text_align",
        ty: DynType::Enum(&TEXT_ALIGN_NAMES),
        doc: "How its lines line up.",
      },
      Property {
        name: "color",
        ty: DynType::Color,
        doc: "Its color.",
      },
      Property {
        name: "nowrap",
        ty: DynType::Bool,
        doc: "Stays on one line.",
      },
      Property {
        name: "max_lines",
        ty: DynType::Number,
        doc: "The most lines it takes.",
      },
      Property {
        name: "selectable",
        ty: DynType::Bool,
        doc: "Can be selected and copied.",
      },
    ],
    build: |props, _| {
      let text = match props.take("text") {
        Some(arg) => arg.string()?,
        None => "".into(),
      };
      let mut element = Text::new(&text);
      if let Some(arg) = props.take("variant") {
        element = element.variant(arg.one_of(&VARIANTS)?);
      }
      if let Some(arg) = props.take("text_align") {
        element = element.text_align(arg.one_of(&TEXT_ALIGNS)?);
      }
      if let Some(arg) = props.take("color") {
        element = element.color(arg.color()?);
      }
      if let Some(arg) = props.take("nowrap")
        && arg.bool()?
      {
        element = element.nowrap();
      }
      if let Some(arg) = props.take("max_lines") {
        let name = arg.name().to_owned();
        let lines = arg.whole()?;
        let lines = u32::try_from(lines).map_err(|_| DynError::Value {
          modifier: name,
          expected: "a whole number of lines".into(),
          got: lines.to_string(),
        })?;
        element = element.max_lines(lines);
      }
      if let Some(arg) = props.take("selectable") {
        element = element.selectable(arg.bool()?);
      }
      Ok(element.into())
    },
  },
  Intrinsic {
    name: "Rect",
    doc: "A box of its own size and nothing in it.",
    children: Children::None,
    props: &[
      Property {
        name: "width",
        ty: DynType::Length,
        doc: "Its width.",
      },
      Property {
        name: "height",
        ty: DynType::Length,
        doc: "Its height.",
      },
    ],
    build: |props, _| {
      let width = props
        .take("width")
        .map(|arg| arg.length())
        .transpose()?
        .unwrap_or(Dimension::Px(0.0));
      let height = props
        .take("height")
        .map(|arg| arg.length())
        .transpose()?
        .unwrap_or(Dimension::Px(0.0));
      Ok(Rect::new(width, height).into())
    },
  },
  Intrinsic {
    name: "Spacer",
    doc: "Nothing, taking room: with `flex`, what is left of its row or column.",
    children: Children::None,
    props: &[],
    build: |_, _| Ok(Spacer::new().into()),
  },
  Intrinsic {
    name: "ScrollVertical",
    doc: "Its child, scrolled up and down when it is taller.",
    children: Children::One,
    props: &[],
    build: |_, children| Ok(ScrollVertical::new(only(children)).into()),
  },
  Intrinsic {
    name: "ScrollHorizontal",
    doc: "Its child, scrolled sideways when it is wider.",
    children: Children::One,
    props: &[],
    build: |_, children| Ok(ScrollHorizontal::new(only(children)).into()),
  },
  Intrinsic {
    name: "ScrollBoth",
    doc: "Its child, scrolled both ways.",
    children: Children::One,
    props: &[],
    build: |_, children| Ok(ScrollBoth::new(only(children)).into()),
  },
  Intrinsic {
    name: "TextInput",
    doc: "The engine's text input, unstyled: the signal of its text.",
    children: Children::None,
    props: controls::TEXT_INPUT_PROPS,
    build: controls::text_input,
  },
  Intrinsic {
    name: "Button",
    doc: "The design system's button.",
    children: Children::Text,
    props: controls::BUTTON_PROPS,
    build: controls::button,
  },
  Intrinsic {
    name: "Input",
    doc: "The design system's text field.",
    children: Children::None,
    props: controls::INPUT_PROPS,
    build: controls::input,
  },
  Intrinsic {
    name: "Field",
    doc: "A control with its label, description and error.",
    children: Children::One,
    props: controls::FIELD_PROPS,
    build: controls::field,
  },
  Intrinsic {
    name: "Checkbox",
    doc: "The design system's checkbox.",
    children: Children::Text,
    props: controls::CHECKBOX_PROPS,
    build: controls::checkbox,
  },
  Intrinsic {
    name: "Switch",
    doc: "The design system's switch.",
    children: Children::Text,
    props: controls::SWITCH_PROPS,
    build: controls::switch,
  },
  Intrinsic {
    name: "Slider",
    doc: "The design system's slider.",
    children: Children::None,
    props: controls::SLIDER_PROPS,
    build: controls::slider,
  },
  Intrinsic {
    name: "Select",
    doc: "The design system's select: one of its options.",
    children: Children::None,
    props: controls::SELECT_PROPS,
    build: controls::select,
  },
  Intrinsic {
    name: "Card",
    doc: "The design system's card: a heading and what it holds.",
    children: Children::Elements,
    props: controls::CARD_PROPS,
    build: controls::card,
  },
  Intrinsic {
    name: "Picture",
    doc: "The design system's picture: what its source shows, read and decoded off the UI thread.",
    children: Children::None,
    props: media::PICTURE_PROPS,
    build: media::picture,
  },
  Intrinsic {
    name: "VideoPlayer",
    doc: "The design system's video player, with its controls.",
    children: Children::None,
    props: media::VIDEO_PROPS,
    build: media::video_player,
  },
  Intrinsic {
    name: "Video",
    doc: "A video without the player's controls: its picture, as in a feed.",
    children: Children::None,
    props: media::VIDEO_PROPS,
    build: media::video,
  },
  Intrinsic {
    name: "AudioPlayer",
    doc: "The design system's sound player.",
    children: Children::None,
    props: media::AUDIO_PROPS,
    build: media::audio_player,
  },
];

/// lurq's own building blocks, generated as the design system's components are.
fn building_blocks() -> Vec<Intrinsic> {
  use crate::components::{Grid, Pager, Popup};
  let mut all: Vec<Intrinsic> = [
    Grid::dynamic_intrinsic(),
    Pager::dynamic_intrinsic(),
    Popup::dynamic_intrinsic(),
    #[cfg(feature = "canvas")]
    crate::components::Svg::dynamic_intrinsic(),
  ]
  .into_iter()
  .flatten()
  .collect();
  all.extend(super::mounted::intrinsics());
  #[cfg(feature = "canvas")]
  all.push(super::canvas::intrinsic());
  all
}

/// What of lurq's building blocks is left out of what a binding builds, setter by setter: for the coverage test.
#[doc(hidden)]
pub fn building_block_coverage() -> Vec<(&'static str, bool, Vec<&'static str>, Vec<(&'static str, &'static str)>)> {
  use crate::components::{Grid, Pager, Popup};
  let mounted = super::mounted::coverage()
    .into_iter()
    .map(|(name, left)| (name, true, left, Vec::new()));
  let mut all = vec![
    #[cfg(feature = "canvas")]
    (
      "Svg",
      crate::components::Svg::dynamic_intrinsic().is_some(),
      crate::components::Svg::dynamic_left_out(),
      crate::components::Svg::dynamic_skipped(),
    ),
    (
      "Grid",
      Grid::dynamic_intrinsic().is_some(),
      Grid::dynamic_left_out(),
      Grid::dynamic_skipped(),
    ),
    (
      "Pager",
      Pager::dynamic_intrinsic().is_some(),
      Pager::dynamic_left_out(),
      Pager::dynamic_skipped(),
    ),
    (
      "Popup",
      Popup::dynamic_intrinsic().is_some(),
      Popup::dynamic_left_out(),
      Popup::dynamic_skipped(),
    ),
  ];
  all.extend(mounted);
  all
}
