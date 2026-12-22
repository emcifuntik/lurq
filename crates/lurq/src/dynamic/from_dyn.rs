//! What a value from another language is read as, by the type a modifier takes: what the generated table
//! (`#[lurq_macros::dynamic_table]` on `NodeUpdate`) reads each parameter with.

use std::sync::Arc;

use super::{Arg, DynError, DynType, DynValue};
use crate::{
  core::ElementRef,
  layout::alignment::Alignment,
  node::{
    BackgroundColor, CursorIcon, Style, TextColor,
    border::{Border, BorderRadius},
    border_size_value::BorderSizeValue,
    color::Color,
    dimension::Dimension,
    padding::Padding,
    radius_value::RadiusValue,
    spacing_value::SpacingValue,
  },
};

/// A Rust value a binding's value is read as: what a modifier's parameter of this type takes.
pub trait FromDyn: Sized {
  /// What it takes, for a binding's types.
  const TY: DynType;

  fn from_dyn(arg: Arg) -> Result<Self, DynError>;
}

macro_rules! from_arg {
  ($($ty:ty => $dyn_ty:expr, |$arg:ident| $read:expr;)*) => {$(
    impl FromDyn for $ty {
      const TY: DynType = $dyn_ty;

      fn from_dyn($arg: Arg) -> Result<Self, DynError> {
        $read
      }
    }
  )*};
}

from_arg! {
  bool => DynType::Bool, |arg| arg.bool();
  f32 => DynType::Number, |arg| arg.f32();
  f64 => DynType::Number, |arg| arg.number();
  i32 => DynType::Number, |arg| arg.whole().map(|value| value as i32);
  u8 => DynType::Number, |arg| arg.whole().map(|value| value.clamp(0, 255) as u8);
  i8 => DynType::Number, |arg| arg.whole().map(|value| value.clamp(-128, 127) as i8);
  u32 => DynType::Number, |arg| arg.whole().map(|value| value.max(0) as u32);
  u64 => DynType::Number, |arg| arg.whole().map(|value| value.max(0) as u64);
  usize => DynType::Number, |arg| arg.whole().map(|value| value.max(0) as usize);
  Arc<str> => DynType::String, |arg| arg.string();
  String => DynType::String, |arg| arg.string().map(|text| text.to_string());
  char => DynType::String, |arg| {
    let error = arg.error("one character");
    let text = arg.string()?;
    let mut characters = text.chars();
    match (characters.next(), characters.next()) {
      (Some(character), None) => Ok(character),
      _ => Err(error),
    }
  };
  Color => DynType::Color, |arg| arg.color();
  BackgroundColor => DynType::Color, |arg| arg.color().map(BackgroundColor::from);
  TextColor => DynType::Color, |arg| arg.color().map(TextColor::from);
  Dimension => DynType::Length, |arg| arg.length();
  SpacingValue => DynType::Length, |arg| arg.length().map(SpacingValue::from);
  RadiusValue => DynType::Number, |arg| arg.f32().map(RadiusValue::from);
  BorderSizeValue => DynType::Number, |arg| arg.f32().map(BorderSizeValue::from);
  Padding => DynType::Edges, |arg| arg.edges();
  BorderRadius => DynType::Corners, |arg| arg.corners();
  Border => DynType::Border, |arg| arg.border();
  Style => DynType::Style, |arg| arg.style();
  CursorIcon => DynType::Enum(&super::modifiers::CURSOR_NAMES), |arg| arg.cursor();
  Alignment => DynType::Enum(&super::modifiers::ALIGNMENT_NAMES), |arg| arg.one_of(&super::modifiers::ALIGNMENTS);
  ElementRef => DynType::Ref, |arg| arg.element_ref();
}

impl FromDyn for crate::app::theme::RoleName {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    arg.string().map(|name| crate::app::theme::RoleName::from(&*name))
  }
}

impl FromDyn for crate::node::Element {
  const TY: DynType = DynType::Element;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    arg.element()
  }
}

/// A list of values, each read by its own type: a single value is a list of one, nothing an empty list.
impl<T: FromDyn> FromDyn for Vec<T> {
  const TY: DynType = DynType::List(&T::TY);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let name = arg.name().to_owned();
    match arg.into_value() {
      DynValue::Array(items) => items
        .into_iter()
        .enumerate()
        .map(|(index, item)| T::from_dyn(Arg::new(format!("{name}[{index}]"), item)))
        .collect(),
      DynValue::Null => Ok(Vec::new()),
      value => T::from_dyn(Arg::new(name, value)).map(|item| vec![item]),
    }
  }
}

/// Any data: a table's row, a value a signal holds.
impl FromDyn for super::DynData {
  const TY: DynType = DynType::Data;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("data: no function, element or signal in it");
    super::DynData::of(arg.value()).ok_or(error)
  }
}

/// How two rows compare: a number below 0, 0 or above 0, as a comparing function answers; nothing is equal.
impl FromDyn for std::cmp::Ordering {
  const TY: DynType = DynType::Number;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a number below 0, 0 or above 0");
    match arg.into_value() {
      DynValue::Null => Ok(std::cmp::Ordering::Equal),
      DynValue::Number(number) if !number.is_nan() => Ok(number.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)),
      _ => Err(error),
    }
  }
}

/// How a cell is edited: a map of one of `text`, `number`, `checkbox` (each a function of the row) or `choice`
/// (`[choices, function of the row answering the place of its choice]`).
impl FromDyn for crate::ui::CellEditor<super::DynData> {
  const TY: DynType = DynType::Struct(&[
    ("text", DynType::Handler(super::EventKind::Values(&[DynType::Data]))),
    ("number", DynType::Handler(super::EventKind::Values(&[DynType::Data]))),
    ("checkbox", DynType::Handler(super::EventKind::Values(&[DynType::Data]))),
    (
      "choice",
      DynType::Args(&[
        DynType::Strings,
        DynType::Handler(super::EventKind::Values(&[DynType::Data])),
      ]),
    ),
  ]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    use super::DynData;
    let error = arg.error("a map of one of text, number, checkbox or choice");
    let DynValue::Map(entries) = arg.into_value() else {
      return Err(error);
    };
    let mut entries = entries.into_iter();
    let (Some((kind, value)), None) = (entries.next(), entries.next()) else {
      return Err(error);
    };
    let call = |callback: &super::DynCallback, row: &DynData| callback.call(row.value());
    match (&*kind, value) {
      ("text", DynValue::Callback(callback)) => Ok(Self::text(move |row| {
        String::from_dyn(Arg::new("text", call(&callback, row))).unwrap_or_default()
      })),
      ("number", DynValue::Callback(callback)) => Ok(Self::number(move |row| {
        f64::from_dyn(Arg::new("number", call(&callback, row))).unwrap_or_default()
      })),
      ("checkbox", DynValue::Callback(callback)) => Ok(Self::checkbox(move |row| {
        bool::from_dyn(Arg::new("checkbox", call(&callback, row))).unwrap_or_default()
      })),
      ("choice", DynValue::Array(parts)) => {
        let mut parts = parts.into_iter();
        let (Some(choices), Some(DynValue::Callback(callback)), None) = (parts.next(), parts.next(), parts.next())
        else {
          return Err(error);
        };
        let choices = Vec::<Arc<str>>::from_dyn(Arg::new("choice", choices))?;
        Ok(Self::choice(choices, move |row| {
          usize::from_dyn(Arg::new("choice", call(&callback, row))).unwrap_or_default()
        }))
      }
      _ => Err(error),
    }
  }
}

/// A list, shared.
impl<T: FromDyn> FromDyn for Arc<[T]> {
  const TY: DynType = DynType::List(&T::TY);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    Vec::<T>::from_dyn(arg).map(Arc::from)
  }
}

impl<T: FromDyn> FromDyn for Option<T> {
  const TY: DynType = DynType::Nullable(&T::TY);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    if matches!(arg.value(), DynValue::Null) {
      return Ok(None);
    }
    T::from_dyn(arg).map(Some)
  }
}

/// An enum read by its names, in snake case.
macro_rules! enum_from_dyn {
  ($($ty:ty { $($name:literal => $variant:expr),* $(,)? })*) => {$(
    impl FromDyn for $ty {
      const TY: DynType = DynType::Enum(&[$($name),*]);

      fn from_dyn(arg: Arg) -> Result<Self, DynError> {
        arg.one_of(&[$(($name, $variant)),*])
      }
    }
  )*};
}

/// The entries of a map a binding gave for a struct, taken by key; a key nothing takes is an error.
pub(crate) struct Fields {
  name: String,
  entries: Vec<(Arc<str>, DynValue)>,
}

impl Fields {
  pub(crate) fn of(arg: Arg, expected: &str) -> Result<Self, DynError> {
    let error = arg.error(expected);
    let name = arg.name().to_owned();
    match arg.into_value() {
      DynValue::Map(entries) => Ok(Self { name, entries }),
      _ => Err(error),
    }
  }

  /// The value at `key`, if it was given.
  pub(crate) fn take<T: FromDyn>(&mut self, key: &'static str) -> Result<Option<T>, DynError> {
    let Some(at) = self.entries.iter().position(|(given, _)| &**given == key) else {
      return Ok(None);
    };
    let (_, value) = self.entries.remove(at);
    if matches!(value, DynValue::Null) {
      return Ok(None);
    }
    T::from_dyn(Arg::new(format!("{}.{key}", self.name), value)).map(Some)
  }

  /// Every key was taken.
  pub(crate) fn done(self) -> Result<(), DynError> {
    match self.entries.first() {
      None => Ok(()),
      Some((key, _)) => Err(DynError::UnknownModifier {
        element: self.name,
        modifier: key.to_string(),
      }),
    }
  }
}

/// A struct read from a map of its fields: `$ty { key: Type => |value, x| update }`.
macro_rules! struct_from_dyn {
  ($ty:ty, $expected:literal, $start:expr, { $($key:literal : $field:ty => |$value:ident, $x:ident| $update:expr),* $(,)? }) => {
    impl FromDyn for $ty {
      const TY: DynType = DynType::Struct(&[$(($key, <$field as FromDyn>::TY)),*]);

      fn from_dyn(arg: Arg) -> Result<Self, DynError> {
        let mut fields = Fields::of(arg, $expected)?;
        #[allow(unused_mut)]
        let mut current: $ty = $start;
        $(
          if let Some($x) = fields.take::<$field>($key)? {
            let $value = current;
            current = $update;
          }
        )*
        fields.done()?;
        Ok(current)
      }
    }
  };
}

mod enums {
  use super::*;
  use crate::{
    animation::{AnimationDirection, AnimationFillMode, StepPosition},
    app::{events::MouseButton, theme::TypographyStyle},
    layout::{
      glass::GlassFollows,
      layout_kind::Justify,
      scrollbar::ScrollBarVisibility,
      stack_alignment::StackAlignment,
      text_style::{FontStyle, TextAlign, TextCase, VerticalAlign},
    },
    node::{
      BackgroundSize, FocusAxis, HitTestBehavior, TextTransformMode, WindowControl,
      node_kind::{
        ContentKind, KeyboardKind, ReturnKey, RevealOnFocus, TextInputOverflow, TextInputOverflowAnchor, TextOverflow,
      },
      slider_style::SliderOrientation,
    },
  };

  enum_from_dyn! {
    Justify { "start" => Justify::Start, "end" => Justify::End, "center" => Justify::Center,
      "space_between" => Justify::SpaceBetween, "space_around" => Justify::SpaceAround, "space_evenly" => Justify::SpaceEvenly }
    StackAlignment { "top_start" => StackAlignment::TopStart, "top_center" => StackAlignment::TopCenter,
      "top_end" => StackAlignment::TopEnd, "center_start" => StackAlignment::CenterStart, "center" => StackAlignment::Center,
      "center_end" => StackAlignment::CenterEnd, "bottom_start" => StackAlignment::BottomStart,
      "bottom_center" => StackAlignment::BottomCenter, "bottom_end" => StackAlignment::BottomEnd }
    crate::app::theme::CaretMode { "persistent" => crate::app::theme::CaretMode::Persistent,
      "blinking" => crate::app::theme::CaretMode::Blinking }
    BackgroundSize { "stretch" => BackgroundSize::Stretch, "cover" => BackgroundSize::Cover,
      "contain" => BackgroundSize::Contain, "natural" => BackgroundSize::Natural }
    WindowControl { "minimize" => WindowControl::Minimize, "maximize" => WindowControl::Maximize, "close" => WindowControl::Close }
    MouseButton { "left" => MouseButton::Left, "right" => MouseButton::Right, "middle" => MouseButton::Middle,
      "back" => MouseButton::Back, "forward" => MouseButton::Forward }
    HitTestBehavior { "auto" => HitTestBehavior::Auto, "none" => HitTestBehavior::None, "content_only" => HitTestBehavior::ContentOnly }
    TextOverflow { "clip" => TextOverflow::Clip, "ellipsis" => TextOverflow::Elipsis,
      "ellipsis_start" => TextOverflow::ElipsisStart, "ellipsis_middle" => TextOverflow::ElipsisMiddle }
    TextTransformMode { "bitmap" => TextTransformMode::Bitmap, "rasterized" => TextTransformMode::Rasterized }
    TextInputOverflow { "multiline" => TextInputOverflow::Multiline, "scroll" => TextInputOverflow::Scroll }
    TextInputOverflowAnchor { "start" => TextInputOverflowAnchor::Start, "end" => TextInputOverflowAnchor::End }
    KeyboardKind { "text" => KeyboardKind::Text, "email" => KeyboardKind::Email, "url" => KeyboardKind::Url,
      "number" => KeyboardKind::Number, "decimal" => KeyboardKind::Decimal, "phone" => KeyboardKind::Phone,
      "search" => KeyboardKind::Search, "none" => KeyboardKind::None }
    ReturnKey { "default" => ReturnKey::Default, "done" => ReturnKey::Done, "go" => ReturnKey::Go, "next" => ReturnKey::Next,
      "search" => ReturnKey::Search, "send" => ReturnKey::Send }
    RevealOnFocus { "with_keyboard" => RevealOnFocus::WithKeyboard, "always" => RevealOnFocus::Always, "never" => RevealOnFocus::Never }
    ContentKind { "auto" => ContentKind::Auto, "none" => ContentKind::None, "name" => ContentKind::Name,
      "email" => ContentKind::Email, "username" => ContentKind::Username, "password" => ContentKind::Password,
      "new_password" => ContentKind::NewPassword, "one_time_code" => ContentKind::OneTimeCode,
      "phone" => ContentKind::Phone, "url" => ContentKind::Url }
    SliderOrientation { "horizontal" => SliderOrientation::Horizontal, "vertical" => SliderOrientation::Vertical }
    TypographyStyle { "heading" => TypographyStyle::Heading, "title" => TypographyStyle::Title, "body" => TypographyStyle::Body,
      "description" => TypographyStyle::Description, "caption" => TypographyStyle::Caption, "label" => TypographyStyle::Label,
      "field_label" => TypographyStyle::FieldLabel, "button" => TypographyStyle::Button, "link" => TypographyStyle::Link,
      "mono" => TypographyStyle::Mono, "heading1" => TypographyStyle::Heading1, "heading2" => TypographyStyle::Heading2,
      "heading3" => TypographyStyle::Heading3, "heading4" => TypographyStyle::Heading4, "heading5" => TypographyStyle::Heading5,
      "heading6" => TypographyStyle::Heading6, "prose" => TypographyStyle::Prose, "article" => TypographyStyle::Article }
    TextAlign { "start" => TextAlign::Start, "left" => TextAlign::Left, "center" => TextAlign::Center,
      "right" => TextAlign::Right, "justified" => TextAlign::Justified, "end" => TextAlign::End }
    FocusAxis { "horizontal" => FocusAxis::Horizontal, "vertical" => FocusAxis::Vertical, "both" => FocusAxis::Both, "none" => FocusAxis::None }
    ScrollBarVisibility { "auto" => ScrollBarVisibility::Auto, "always" => ScrollBarVisibility::Always,
      "never" => ScrollBarVisibility::Never, "on_hover" => ScrollBarVisibility::OnHover,
      "while_scrolling" => ScrollBarVisibility::WhileScrolling }
    AnimationDirection { "normal" => AnimationDirection::Normal, "reverse" => AnimationDirection::Reverse,
      "alternate" => AnimationDirection::Alternate, "alternate_reverse" => AnimationDirection::AlternateReverse }
    AnimationFillMode { "none" => AnimationFillMode::None, "forwards" => AnimationFillMode::Forwards,
      "backwards" => AnimationFillMode::Backwards, "both" => AnimationFillMode::Both }
    StepPosition { "jump_start" => StepPosition::JumpStart, "jump_end" => StepPosition::JumpEnd,
      "jump_none" => StepPosition::JumpNone, "jump_both" => StepPosition::JumpBoth }
    GlassFollows { "backdrop" => GlassFollows::Backdrop, "appearance" => GlassFollows::Appearance }
    TextCase { "as_written" => TextCase::AsWritten, "upper" => TextCase::Upper, "lower" => TextCase::Lower }
    VerticalAlign { "top" => VerticalAlign::Top, "center" => VerticalAlign::Center, "bottom" => VerticalAlign::Bottom,
      "line_box" => VerticalAlign::LineBox }
    FontStyle { "normal" => FontStyle::Normal, "italic" => FontStyle::Italic }
  }
}

impl FromDyn for crate::node::ButtonKind {
  const TY: DynType = DynType::Enum(&["button", "submit"]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    use crate::node::ButtonKind;
    arg.one_of(&[
      ("button", ButtonKind::Button),
      #[cfg(feature = "form")]
      ("submit", ButtonKind::Submit),
    ])
  }
}

mod structs {
  use std::time::Duration;

  use super::*;
  use crate::{
    animation::{Animation, AnimationIterationCount, Easing, Transition, TransitionProperty},
    app::theme::ShadowStyle,
    layout::{
      glass::{Glass, GlassFollows},
      layout_kind::{FrameConstraints, ShrinkLimit, Sticky},
      repeat::Repeat,
      scrollbar::{ScrollBarStyle, ScrollBarVisibility},
      text_style::{
        FontStyle, FontWeight, TextAlign, TextCase, TextShadow, TextStrikethrough, TextStyle, TextUnderline,
      },
    },
    node::{
      FocusAxis, FocusGroup,
      border::Borders,
      box_shadow::{BoxShadow, BoxShadowValue},
      checkbox_style::CheckboxStyle,
      outline::Outline,
      slider_style::SliderPartStyle,
      transform::Transform2D,
    },
  };

  /// Milliseconds, as a binding says a time.
  pub(crate) struct Millis(pub(crate) Duration);

  from_arg! {
    Millis => DynType::Number, |arg| arg.number().map(|ms| Millis(Duration::from_secs_f64(ms.max(0.0) / 1000.0)));
    crate::app::events::MouseButtonMask => DynType::Strings, |arg| {
      use crate::app::events::MouseButtonMask;
      let error = arg.error("a list of left, right, middle, other, any");
      let mut mask = MouseButtonMask::NONE;
      for name in arg.strings()? {
        mask |= match &*name {
          "left" => MouseButtonMask::LEFT,
          "right" => MouseButtonMask::RIGHT,
          "middle" => MouseButtonMask::MIDDLE,
          "other" => MouseButtonMask::OTHER,
          "any" => MouseButtonMask::ANY,
          _ => return Err(error),
        };
      }
      Ok(mask)
    };
    ShrinkLimit => DynType::Enum(&["min_size", "content", "content_first", "drop"]), |arg| {
      if let DynValue::Number(at) = arg.value() {
        return Ok(ShrinkLimit::ContentOr(*at as f32));
      }
      arg.one_of(&[
        ("min_size", ShrinkLimit::MinSize),
        ("content", ShrinkLimit::Content),
        ("content_first", ShrinkLimit::ContentFirst),
        ("drop", ShrinkLimit::Drop),
      ])
    };
    FontWeight => DynType::Number, |arg| {
      if let DynValue::Number(weight) = arg.value() {
        return Ok(FontWeight::Numeric(*weight as u16));
      }
      arg.one_of(&[
        ("thin", FontWeight::Thin), ("extra_light", FontWeight::ExtraLight), ("light", FontWeight::Light),
        ("normal", FontWeight::Normal), ("medium", FontWeight::Medium), ("semi_bold", FontWeight::SemiBold),
        ("bold", FontWeight::Bold), ("extra_bold", FontWeight::ExtraBold), ("black", FontWeight::Black),
      ])
    };
    Easing => DynType::Enum(&["linear", "ease", "ease_in", "ease_out", "ease_in_out"]), |arg| {
      if let DynValue::Array(points) = arg.value()
        && points.len() == 4
      {
        let point = |index: usize| match points[index] {
          DynValue::Number(value) => value,
          _ => 0.0,
        };
        return Ok(Easing::CubicBezier { x1: point(0), y1: point(1), x2: point(2), y2: point(3) });
      }
      arg.one_of(&[
        ("linear", Easing::Linear), ("ease", Easing::EASE), ("ease_in", Easing::EASE_IN),
        ("ease_out", Easing::EASE_OUT), ("ease_in_out", Easing::EASE_IN_OUT),
      ])
    };
    AnimationIterationCount => DynType::Number, |arg| match arg.value() {
      DynValue::String(text) if &**text == "infinite" => Ok(AnimationIterationCount::Infinite),
      _ => arg.number().map(AnimationIterationCount::Count),
    };
    ShadowStyle => DynType::Enum(&["sm", "md", "lg"]), |arg| arg.one_of(&[
      ("sm", ShadowStyle::Sm), ("md", ShadowStyle::Md), ("lg", ShadowStyle::Lg),
    ]);
    BoxShadowValue => DynType::Struct(&[
      ("offset_x", DynType::Number), ("offset_y", DynType::Number), ("blur", DynType::Number),
      ("spread", DynType::Number), ("color", DynType::Color), ("inset", DynType::Bool),
    ]), |arg| match arg.value() {
      DynValue::String(_) => ShadowStyle::from_dyn(arg).map(BoxShadowValue::from),
      DynValue::Array(_) => {
        let name = arg.name().to_owned();
        let DynValue::Array(items) = arg.into_value() else { unreachable!() };
        items
          .into_iter()
          .enumerate()
          .map(|(index, item)| BoxShadow::from_dyn(Arg::new(format!("{name}[{index}]"), item)))
          .collect::<Result<Vec<_>, _>>()
          .map(|shadows| BoxShadowValue::Shadows(shadows.into()))
      }
      _ => BoxShadow::from_dyn(arg).map(|shadow| BoxShadowValue::Shadows(vec![shadow].into())),
    };
    Transform2D => DynType::Struct(&[
      ("translate", DynType::Point), ("scale", DynType::Number), ("rotate", DynType::Number), ("skew", DynType::Point),
    ]), |arg| {
      let mut fields = Fields::of(arg, "a map of translate, scale, rotate (degrees), skew")?;
      let mut transform = Transform2D::IDENTITY;
      if let Some(by) = fields.take::<Vec<f32>>("scale")? {
        let (x, y) = match by.as_slice() { [both] => (*both, *both), [x, y] => (*x, *y), _ => (1.0, 1.0) };
        transform = transform.then(&Transform2D::scale(x, y));
      }
      if let Some(degrees) = fields.take::<f32>("rotate")? {
        transform = transform.then(&Transform2D::rotate_deg(degrees));
      }
      if let Some(skew) = fields.take::<Vec<f32>>("skew")? {
        transform = transform.then(&Transform2D::skew(skew.first().copied().unwrap_or(0.0), skew.get(1).copied().unwrap_or(0.0)));
      }
      if let Some(by) = fields.take::<Vec<f32>>("translate")? {
        transform = transform.then(&Transform2D::translate(by.first().copied().unwrap_or(0.0), by.get(1).copied().unwrap_or(0.0)));
      }
      fields.done()?;
      Ok(transform)
    };
  }

  struct_from_dyn!(Sticky, "a map of top, right, bottom, left", Sticky::default(), {
    "top": f32 => |sticky, at| Sticky { top: Some(at), ..sticky },
    "right": f32 => |sticky, at| Sticky { right: Some(at), ..sticky },
    "bottom": f32 => |sticky, at| Sticky { bottom: Some(at), ..sticky },
    "left": f32 => |sticky, at| Sticky { left: Some(at), ..sticky },
  });

  struct_from_dyn!(FrameConstraints, "a map of width, height and their bounds", FrameConstraints::default(), {
    "width": Dimension => |frame, at| FrameConstraints { width: Some(at), ..frame },
    "height": Dimension => |frame, at| FrameConstraints { height: Some(at), ..frame },
    "min_width": Dimension => |frame, at| FrameConstraints { min_width: Some(at), ..frame },
    "max_width": Dimension => |frame, at| FrameConstraints { max_width: Some(at), ..frame },
    "min_height": Dimension => |frame, at| FrameConstraints { min_height: Some(at), ..frame },
    "max_height": Dimension => |frame, at| FrameConstraints { max_height: Some(at), ..frame },
    "aspect_ratio": f32 => |frame, at| FrameConstraints { aspect_ratio: Some(at), ..frame },
  });

  struct_from_dyn!(Outline, "a map of width, color, offset", Outline { width: BorderSizeValue::Px(1.0), color: BackgroundColor::from(Color::new(0, 0, 0, 255)), offset: 0.0 }, {
    "width": BorderSizeValue => |outline, at| Outline { width: at, ..outline },
    "color": BackgroundColor => |outline, at| Outline { color: at, ..outline },
    "offset": f32 => |outline, at| Outline { offset: at, ..outline },
  });

  struct_from_dyn!(Borders, "a map of top, right, bottom, left borders", Borders::default(), {
    "top": Border => |borders, at| Borders { top: Some(at), ..borders },
    "right": Border => |borders, at| Borders { right: Some(at), ..borders },
    "bottom": Border => |borders, at| Borders { bottom: Some(at), ..borders },
    "left": Border => |borders, at| Borders { left: Some(at), ..borders },
  });

  struct_from_dyn!(BoxShadow, "a map of offset_x, offset_y, blur, spread, color, inset", BoxShadow { offset_x: 0.0, offset_y: 0.0, blur: 0.0, spread: 0.0, color: BackgroundColor::from(Color::new(0, 0, 0, 255)), inset: false }, {
    "offset_x": f32 => |shadow, at| BoxShadow { offset_x: at, ..shadow },
    "offset_y": f32 => |shadow, at| BoxShadow { offset_y: at, ..shadow },
    "blur": f32 => |shadow, at| BoxShadow { blur: at, ..shadow },
    "spread": f32 => |shadow, at| BoxShadow { spread: at, ..shadow },
    "color": BackgroundColor => |shadow, at| BoxShadow { color: at, ..shadow },
    "inset": bool => |shadow, at| BoxShadow { inset: at, ..shadow },
  });

  struct_from_dyn!(Repeat, "a map of gap_x, gap_y, stagger", Repeat { gap_x: 0.0, gap_y: 0.0, stagger: 0.0 }, {
    "gap_x": f32 => |repeat, at| Repeat { gap_x: at, ..repeat },
    "gap_y": f32 => |repeat, at| Repeat { gap_y: at, ..repeat },
    "stagger": f32 => |repeat, at| Repeat { stagger: at, ..repeat },
  });

  struct_from_dyn!(Glass, "a map of the glass's look", Glass::regular(), {
    "blur": f32 => |glass, at| glass.blur(at),
    "bend": f32 => |glass, at| glass.bend(at),
    "bezel": f32 => |glass, at| glass.bezel(at),
    "dispersion": f32 => |glass, at| glass.dispersion(at),
    "saturation": f32 => |glass, at| glass.saturation(at),
    "brightness": f32 => |glass, at| glass.brightness(at),
    "tint": Color => |glass, at| glass.tint(at),
    "rim": f32 => |glass, at| glass.rim(at),
    "glow": f32 => |glass, at| glass.glow(at),
    "amount": f32 => |glass, at| glass.amount(at),
    "ink": Color => |glass, at| glass.ink(Some(at)),
    "interactive": bool => |glass, at| glass.interactive(at),
    "follows": GlassFollows => |glass, at| glass.follows(at),
  });

  struct_from_dyn!(Transition, "a map of property, duration, delay, easing", Transition::all().duration_ms(200), {
    "duration": Millis => |transition, at| transition.duration(at.0),
    "delay": Millis => |transition, at| transition.delay(at.0),
    "easing": Easing => |transition, at| transition.easing(at),
    "property": crate::animation::AnimatableProperty => |transition, at| Transition { property: TransitionProperty::Single(at), ..transition },
  });

  struct_from_dyn!(Animation, "a map of keyframes, duration, delay, easing, direction, fill_mode, iterations", Animation::new(0u16), {
    "keyframes": u32 => |animation, at| Animation { keyframes: (at as u16).into(), ..animation },
    "duration": Millis => |animation, at| animation.duration(at.0),
    "delay": Millis => |animation, at| animation.delay(at.0),
    "easing": Easing => |animation, at| animation.easing(at),
    "direction": crate::animation::AnimationDirection => |animation, at| animation.direction(at),
    "fill_mode": crate::animation::AnimationFillMode => |animation, at| animation.fill_mode(at),
    "iterations": AnimationIterationCount => |animation, at| Animation { iteration_count: at, ..animation },
    "plays_with_parent": bool => |animation, at| animation.plays_with_parent(at),
  });

  struct_from_dyn!(ScrollBarStyle, "a map of the scroll bar's look", ScrollBarStyle::default(), {
    "width": f32 => |bar, at| ScrollBarStyle { width: at, ..bar },
    "min_thumb_length": f32 => |bar, at| ScrollBarStyle { min_thumb_length: at, ..bar },
    "track_color": Color => |bar, at| ScrollBarStyle { track_color: at, ..bar },
    "thumb_color": Color => |bar, at| ScrollBarStyle { thumb_color: at, ..bar },
    "thumb_hovered_color": BackgroundColor => |bar, at| ScrollBarStyle { thumb_hovered_color: Some(at), ..bar },
    "thumb_pressed_color": BackgroundColor => |bar, at| ScrollBarStyle { thumb_pressed_color: Some(at), ..bar },
    "thumb_inset": f32 => |bar, at| ScrollBarStyle { thumb_inset: at, ..bar },
    "thumb_radius": f32 => |bar, at| ScrollBarStyle { thumb_radius: at, ..bar },
    "track_radius": f32 => |bar, at| ScrollBarStyle { track_radius: at, ..bar },
    "padding": f32 => |bar, at| ScrollBarStyle { padding: at, ..bar },
    "visible": ScrollBarVisibility => |bar, at| ScrollBarStyle { visible: at, ..bar },
    "fade_delay": Millis => |bar, at| ScrollBarStyle { fade_delay: at.0, ..bar },
    "fade_duration": Millis => |bar, at| ScrollBarStyle { fade_duration: at.0, ..bar },
  });

  struct_from_dyn!(FocusGroup, "a map of axis and the focus group's ways", FocusGroup::both(), {
    "axis": FocusAxis => |group, at| FocusGroup { axis: at, ..group },
    "wrap": bool => |group, at| group.wrap(at),
    "activate": bool => |group, at| group.activate(at),
    "follow_pointer": bool => |group, at| group.follow_pointer(at),
    "typeahead": bool => |group, at| group.typeahead(at),
    "nested": bool => |group, at| group.nested(at),
    "menu_row": bool => |group, at| group.menu_row(at),
    "pages": bool => |group, at| group.pages(at),
    "shift_extends": bool => |group, at| group.shift_extends(at),
    "panel_row": bool => |group, at| group.panel_row(at),
    "one_stop": bool => |group, at| group.one_stop(at),
  });

  struct_from_dyn!(TextShadow, "a map of offset_x, offset_y, blur_radius, color", TextShadow { offset_x: 0.0, offset_y: 0.0, blur_radius: 0.0, color: Color::new(0, 0, 0, 255) }, {
    "offset_x": f32 => |shadow, at| TextShadow { offset_x: at, ..shadow },
    "offset_y": f32 => |shadow, at| TextShadow { offset_y: at, ..shadow },
    "blur_radius": f32 => |shadow, at| TextShadow { blur_radius: at, ..shadow },
    "color": Color => |shadow, at| TextShadow { color: at, ..shadow },
  });

  struct_from_dyn!(TextUnderline, "a map of color, thickness, offset", TextUnderline { color: None, thickness: None, offset: None }, {
    "color": Color => |line, at| TextUnderline { color: Some(at), ..line },
    "thickness": f32 => |line, at| TextUnderline { thickness: Some(at), ..line },
    "offset": f32 => |line, at| TextUnderline { offset: Some(at), ..line },
  });

  struct_from_dyn!(TextStrikethrough, "a map of color, thickness", TextStrikethrough { color: None, thickness: None }, {
    "color": Color => |line, at| TextStrikethrough { color: Some(at), ..line },
    "thickness": f32 => |line, at| TextStrikethrough { thickness: Some(at), ..line },
  });

  struct_from_dyn!(TextStyle, "a map of the text's look", TextStyle::default(), {
    "font_family": Arc<str> => |text, at| TextStyle { font_family: at, ..text },
    "font_size": f32 => |text, at| TextStyle { font_size: at, ..text },
    "line_height": f32 => |text, at| TextStyle { line_height: at, ..text },
    "weight": FontWeight => |text, at| TextStyle { weight: at, ..text },
    "style": FontStyle => |text, at| TextStyle { style: at, ..text },
    "text_align": TextAlign => |text, at| TextStyle { text_align: at, ..text },
    "letter_spacing": f32 => |text, at| TextStyle { letter_spacing: at, ..text },
    "color": Color => |text, at| TextStyle { color: at, ..text },
    "shadow": TextShadow => |text, at| TextStyle { shadow: Some(at), ..text },
    "underline": TextUnderline => |text, at| TextStyle { underline: Some(at), ..text },
    "strikethrough": TextStrikethrough => |text, at| TextStyle { strikethrough: Some(at), ..text },
    "case": TextCase => |text, at| TextStyle { case: at, ..text },
  });

  struct_from_dyn!(SliderPartStyle, "a map of width, height, background, corner_radius, border, outline", SliderPartStyle::new(), {
    "width": f32 => |part, at| part.width(at),
    "height": f32 => |part, at| part.height(at),
    "background": Color => |part, at| part.background(at),
    "corner_radius": BorderRadius => |part, at| part.corner_radius_custom(at),
    "border": Border => |part, at| part.border(at),
    "outline": Outline => |part, at| part.outline(at),
  });

  struct_from_dyn!(CheckboxStyle, "a map of width, height, background, corner_radius, border, indicator_width, indicator_height", CheckboxStyle::new(), {
    "width": f32 => |part, at| part.width(at),
    "height": f32 => |part, at| part.height(at),
    "background": Color => |part, at| part.background(at),
    "corner_radius": BorderRadius => |part, at| part.corner_radius_custom(at),
    "border": Border => |part, at| part.border(at),
    "indicator_width": f32 => |part, at| part.indicator_width(at),
    "indicator_height": f32 => |part, at| part.indicator_height(at),
  });

  enum_from_dyn! {
    crate::animation::AnimatableProperty {
      "background_color" => crate::animation::AnimatableProperty::BackgroundColor,
      "border_color" => crate::animation::AnimatableProperty::BorderColor,
      "width" => crate::animation::AnimatableProperty::Width,
      "height" => crate::animation::AnimatableProperty::Height,
      "opacity" => crate::animation::AnimatableProperty::Opacity,
      "blur" => crate::animation::AnimatableProperty::Blur,
      "backdrop_blur" => crate::animation::AnimatableProperty::BackdropBlur,
      "offset_x" => crate::animation::AnimatableProperty::OffsetX,
      "offset_y" => crate::animation::AnimatableProperty::OffsetY,
      "transform" => crate::animation::AnimatableProperty::Transform,
      "foreground" => crate::animation::AnimatableProperty::Foreground,
      "outline" => crate::animation::AnimatableProperty::Outline,
      "box_shadow" => crate::animation::AnimatableProperty::BoxShadow,
      "glass" => crate::animation::AnimatableProperty::Glass,
    }
  }
}

mod gradients {
  use super::*;
  use crate::node::gradient::{Gradient, GradientStop};

  impl FromDyn for GradientStop {
    const TY: DynType = DynType::Color;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Array(parts) = arg.value()
        && parts.len() == 2
      {
        let mut parts = arg.parts(2)?.into_iter();
        let color = BackgroundColor::from_dyn(parts.next().expect("two parts"))?;
        let position = f32::from_dyn(parts.next().expect("two parts"))?;
        return Ok(GradientStop::at(color, position));
      }
      BackgroundColor::from_dyn(arg).map(GradientStop::new)
    }
  }

  impl FromDyn for Gradient {
    const TY: DynType = DynType::Struct(&[
      ("kind", DynType::Enum(&["linear", "radial", "conic"])),
      ("angle", DynType::Number),
      ("stops", DynType::Strings),
      ("center", DynType::Point),
    ]);

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      let mut fields = Fields::of(arg, "a map of kind (linear, radial, conic), angle, stops, center")?;
      let kind: Arc<str> = fields.take("kind")?.unwrap_or_else(|| "linear".into());
      let angle: f32 = fields.take("angle")?.unwrap_or(180.0);
      let stops: Vec<GradientStop> = fields.take("stops")?.unwrap_or_default();
      let center: Option<Vec<f32>> = fields.take("center")?;
      fields.done()?;
      let mut gradient = match &*kind {
        "radial" => Gradient::radial(stops),
        "conic" => Gradient::conic(angle, stops),
        _ => Gradient::linear(angle, stops),
      };
      if let Some(center) = center {
        gradient = gradient.center(
          center.first().copied().unwrap_or(0.5),
          center.get(1).copied().unwrap_or(0.5),
        );
      }
      Ok(gradient)
    }
  }
}

mod ui_types {
  use std::time::Duration;

  use super::*;
  use crate::{
    app::{
      ctx::{CollisionStrategy, Placement},
      theme::{ControlSize, Density, IconSize, MotionDuration},
    },
    ui::{IconChoice, Length, TransitionDuration},
  };

  enum_from_dyn! {
    ControlSize { "sm" => ControlSize::Sm, "md" => ControlSize::Md, "lg" => ControlSize::Lg }
    IconSize { "xs" => IconSize::Xs, "sm" => IconSize::Sm, "md" => IconSize::Md, "lg" => IconSize::Lg, "xl" => IconSize::Xl }
    Density { "compact" => Density::Compact, "default" => Density::Default, "comfortable" => Density::Comfortable,
      "touch" => Density::Touch }
    MotionDuration { "fast" => MotionDuration::Fast, "base" => MotionDuration::Base, "slow" => MotionDuration::Slow,
      "slower" => MotionDuration::Slower }
    CollisionStrategy { "none" => CollisionStrategy::None, "clamp" => CollisionStrategy::Clamp,
      "flip" => CollisionStrategy::Flip, "flip_then_clamp" => CollisionStrategy::FlipThenClamp }
    Placement { "top_start" => Placement::TopStart, "top" => Placement::Top, "top_end" => Placement::TopEnd,
      "bottom_start" => Placement::BottomStart, "bottom" => Placement::Bottom, "bottom_end" => Placement::BottomEnd,
      "left_start" => Placement::LeftStart, "left" => Placement::Left, "left_end" => Placement::LeftEnd,
      "right_start" => Placement::RightStart, "right" => Placement::Right, "right_end" => Placement::RightEnd }
  }

  /// Milliseconds.
  impl FromDyn for Duration {
    const TY: DynType = DynType::Number;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      arg.number().map(|ms| Duration::from_secs_f64(ms.max(0.0) / 1000.0))
    }
  }

  /// Pixels, `"fill"`, `"auto"`, or a size of the theme: `"control_md"`, `"density_compact"`, `"icon_sm"`.
  impl FromDyn for Length {
    const TY: DynType = DynType::Length;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Number(px) = arg.value() {
        return Ok(Length::Px(*px as f32));
      }
      let error = arg.error("pixels, \"fill\", \"auto\", or control_*, density_*, icon_* of the theme");
      let name = arg.string()?;
      let role = |prefix: &str| {
        name
          .strip_prefix(prefix)
          .map(|role| Arg::new("length", DynValue::string(role)))
      };
      Ok(match &*name {
        "fill" => Length::Fill,
        "auto" => Length::Auto,
        _ => {
          if let Some(role) = role("control_") {
            Length::Control(ControlSize::from_dyn(role).map_err(|_| error.clone())?)
          } else if let Some(role) = role("density_") {
            Length::Density(Density::from_dyn(role).map_err(|_| error.clone())?)
          } else if let Some(role) = role("icon_") {
            Length::Icon(IconSize::from_dyn(role).map_err(|_| error.clone())?)
          } else {
            return Err(error);
          }
        }
      })
    }
  }

  /// An icon by its name; nothing is no icon.
  impl FromDyn for IconChoice {
    const TY: DynType = DynType::String;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      match arg.value() {
        DynValue::Bool(false) | DynValue::Null => Ok(IconChoice(None)),
        _ => crate::app::theme::RoleName::from_dyn(arg).map(|name| IconChoice(Some(name))),
      }
    }
  }

  /// Milliseconds, or a duration of the theme by name.
  impl FromDyn for TransitionDuration {
    const TY: DynType = DynType::Number;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::String(_) = arg.value() {
        return MotionDuration::from_dyn(arg).map(TransitionDuration::Role);
      }
      Duration::from_dyn(arg).map(TransitionDuration::Set)
    }
  }
}

/// Signals of the kinds a binding has not, mirrored both ways from one it has: a number's as an `f32`'s or an
/// index's. One mirror for each signal while it is held, so a render that gives the same signal gives the same one.
mod mirrors {
  use std::{any::Any, cell::RefCell, collections::HashMap};

  use super::{Arg, FromDyn};
  use crate::{
    core::{Signal, signal::SignalValue},
    dynamic::{DynData, DynSignal, DynValue, ToDyn},
  };

  /// The mirrors held, by their source's id and their kind: each a `WeakSignal` of the mirror.
  type Mirrors = HashMap<(usize, &'static str), Box<dyn Any>>;

  thread_local! {
    static MIRRORS: RefCell<Mirrors> = RefCell::new(HashMap::new());
  }

  /// A signal of `B` that follows `source` and sets it back, one for each source and kind while it lives. A value
  /// one side cannot be read as leaves the other as it was.
  pub(crate) fn mirror<A, B>(
    source: Signal<A>,
    kind: &'static str,
    to: impl Fn(&A) -> Option<B> + Clone + Send + Sync + 'static,
    from: impl Fn(&B) -> Option<A> + Send + Sync + 'static,
  ) -> Option<Signal<B>>
  where
    A: SignalValue + Clone + PartialEq + Send + Sync + 'static,
    B: SignalValue + Clone + PartialEq + Send + Sync + 'static,
  {
    let key = (source.id(), kind);
    let held = MIRRORS.with(|mirrors| {
      mirrors
        .borrow()
        .get(&key)
        .and_then(|held| held.downcast_ref::<crate::core::signal::WeakSignal<B>>())
        .and_then(crate::core::signal::WeakSignal::upgrade)
    });
    if let Some(held) = held {
      return Some(held);
    }
    let target = Signal::new(to(&source.get_untracked())?);
    let weak = target.downgrade();
    let back_to = to.clone();
    // The source's subscription is kept by the target's, which is held as long as the target is: once the target
    // is gone, nothing of it is left on the source. The target's keeps the source.
    let forward = source.subscribe(move |value| {
      if let Some(target) = weak.upgrade()
        && let Some(mirrored) = to(value)
        && target.get_untracked() != mirrored
      {
        target.set(mirrored);
      }
    });
    let back = source.clone();
    std::mem::forget(target.subscribe(move |value| {
      let _forward = &forward;
      if back_to(&back.get_untracked()).as_ref() != Some(value)
        && let Some(value) = from(value)
      {
        back.set(value);
      }
    }));
    MIRRORS.with(|mirrors| {
      let mut mirrors = mirrors.borrow_mut();
      mirrors.retain(|_, held| {
        held
          .downcast_ref::<crate::core::signal::WeakSignal<B>>()
          .is_none_or(|held| held.upgrade().is_some())
      });
      mirrors.insert(key, Box::new(target.downgrade()));
    });
    Some(target)
  }

  fn read<T: FromDyn>(value: DynValue) -> Option<T> {
    T::from_dyn(Arg::new("value", value)).ok()
  }

  fn number<T: FromDyn>(value: &f64) -> Option<T> {
    read(DynValue::Number(*value))
  }

  fn text<T: FromDyn>(value: &String) -> Option<T> {
    read(DynValue::string(value.as_str()))
  }

  fn flag<T: FromDyn>(value: &bool) -> Option<T> {
    read(DynValue::Bool(*value))
  }

  fn any<T: FromDyn>(value: &DynData) -> Option<T> {
    read(value.value())
  }

  fn to_number<T: ToDyn>(value: &T) -> Option<f64> {
    match value.to_dyn() {
      DynValue::Number(number) => Some(number),
      _ => None,
    }
  }

  fn to_text<T: ToDyn>(value: &T) -> Option<String> {
    match value.to_dyn() {
      DynValue::String(text) => Some(text.to_string()),
      _ => None,
    }
  }

  fn to_flag<T: ToDyn>(value: &T) -> Option<bool> {
    match value.to_dyn() {
      DynValue::Bool(flag) => Some(flag),
      _ => None,
    }
  }

  fn to_any<T: ToDyn>(value: &T) -> Option<DynData> {
    DynData::of(&value.to_dyn())
  }

  /// A signal a binding gave, of `T`: the same one where it is of `T`, or a mirror read and set as `T`'s
  /// conversions read and tell it (a number's as an `f32`'s or an index's, a list's as a list of keys').
  pub(super) fn shared<T>(given: &DynSignal) -> Option<Signal<T>>
  where
    T: FromDyn + ToDyn + SignalValue + Clone + PartialEq + Send + Sync + 'static,
  {
    let same: Box<dyn Any> = match given {
      DynSignal::Number(signal) => Box::new(signal.clone()),
      DynSignal::Text(signal) => Box::new(signal.clone()),
      DynSignal::Flag(signal) => Box::new(signal.clone()),
      DynSignal::Value(signal) => Box::new(signal.clone()),
    };
    if let Ok(same) = same.downcast::<Signal<T>>() {
      return Some(*same);
    }
    let kind = std::any::type_name::<T>();
    match given {
      DynSignal::Number(signal) => mirror(signal.clone(), kind, number::<T>, to_number::<T>),
      DynSignal::Text(signal) => mirror(signal.clone(), kind, text::<T>, to_text::<T>),
      DynSignal::Flag(signal) => mirror(signal.clone(), kind, flag::<T>, to_flag::<T>),
      DynSignal::Value(signal) => mirror(signal.clone(), kind, any::<T>, to_any::<T>),
    }
  }
}

/// A signal of `B` that follows `source` and sets it back, one for each source and `kind` while it lives: what a
/// binding mirrors a signal of its own values with (a JS value's as data). A value one side cannot be read as leaves
/// the other as it was; `None` where the source's value now cannot.
#[doc(hidden)]
pub fn mirror<A, B>(
  source: crate::core::Signal<A>,
  kind: &'static str,
  to: impl Fn(&A) -> Option<B> + Clone + Send + Sync + 'static,
  from: impl Fn(&B) -> Option<A> + Send + Sync + 'static,
) -> Option<crate::core::Signal<B>>
where
  A: crate::core::signal::SignalValue + Clone + PartialEq + Send + Sync + 'static,
  B: crate::core::signal::SignalValue + Clone + PartialEq + Send + Sync + 'static,
{
  mirrors::mirror(source, kind, to, from)
}

/// A signal of a `T`: the one a binding shares (the same, or a mirror read and set by `T`'s conversions), or, given a
/// value, a signal of the component's own that starts at it.
impl<T> FromDyn for crate::core::Signal<T>
where
  T: FromDyn + super::ToDyn + crate::core::signal::SignalValue + Clone + PartialEq + Send + Sync + 'static,
{
  const TY: DynType = DynType::Signal(&<T as FromDyn>::TY);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    if let DynValue::Signal(given) = arg.value() {
      let error = arg.error(&format!("a signal of {}", std::any::type_name::<T>()));
      return mirrors::shared::<T>(given).ok_or(error);
    }
    T::from_dyn(arg).map(crate::core::Signal::new)
  }
}

/// The choice of a radio group: a signal of the key chosen (or of nothing chosen yet), or the key it starts at.
impl<T> FromDyn for crate::ui::RadioSelection<T>
where
  T: FromDyn + super::ToDyn + crate::core::signal::SignalValue + Clone + PartialEq + Send + Sync + 'static,
{
  const TY: DynType = DynType::Signal(&<T as FromDyn>::TY);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    crate::core::Signal::<T>::from_dyn(arg).map(Self::from)
  }
}

/// A pair, as a list of two.
impl<A: FromDyn, B: FromDyn> FromDyn for (A, B) {
  const TY: DynType = DynType::Args(&[A::TY, B::TY]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let mut parts = arg.parts(2)?.into_iter();
    let first = A::from_dyn(parts.next().expect("two parts"))?;
    let second = B::from_dyn(parts.next().expect("two parts"))?;
    Ok((first, second))
  }
}

/// `[start, end]`.
impl FromDyn for std::ops::Range<usize> {
  const TY: DynType = DynType::Args(&[DynType::Number, DynType::Number]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    <(usize, usize)>::from_dyn(arg).map(|(start, end)| start..end)
  }
}

/// `"2026-12-15"`.
impl FromDyn for crate::core::Date {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a date as YYYY-MM-DD");
    let text = arg.string()?;
    let mut parts = text.splitn(3, '-');
    let (Some(year), Some(month), Some(day)) = (parts.next(), parts.next(), parts.next()) else {
      return Err(error);
    };
    let (Ok(year), Ok(month), Ok(day)) = (year.parse::<i32>(), month.parse::<u8>(), day.parse::<u8>()) else {
      return Err(error);
    };
    crate::core::Date::new(year, month, day).ok_or(error)
  }
}

/// `[start, end]`, dates.
impl FromDyn for crate::core::DateRange {
  const TY: DynType = DynType::Args(&[DynType::String, DynType::String]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    <(crate::core::Date, crate::core::Date)>::from_dyn(arg).map(|(start, end)| crate::core::DateRange::new(start, end))
  }
}

/// What a check answers: nothing (or `true`) where it passes, why it does not as a string (or `false`).
impl FromDyn for Result<(), String> {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("nothing where it passes, or why it does not as a string");
    match arg.into_value() {
      DynValue::Null | DynValue::Bool(true) => Ok(Ok(())),
      DynValue::Bool(false) => Ok(Err(String::new())),
      DynValue::String(why) => Ok(Err(why.to_string())),
      _ => Err(error),
    }
  }
}

/// A grid's track: a number of pixels, `"auto"`, or a share of what is left, `"2fr"`.
impl FromDyn for crate::layout::grid::GridTrack {
  const TY: DynType = DynType::Length;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    use crate::layout::grid::GridTrack;
    let error = arg.error("a number of pixels, \"auto\" or a share such as \"2fr\"");
    match arg.into_value() {
      DynValue::Number(pixels) => Ok(GridTrack::Px(pixels as f32)),
      DynValue::String(text) if &*text == "auto" => Ok(GridTrack::Auto),
      DynValue::String(text) => text
        .strip_suffix("fr")
        .and_then(|share| share.trim().parse::<f32>().ok())
        .map(GridTrack::Fr)
        .ok_or(error),
      _ => Err(error),
    }
  }
}

/// Whether an overlay is open: a boolean the app holds, or a signal of one it sets.
impl FromDyn for crate::app::ctx::OpenState {
  const TY: DynType = DynType::Value(super::ValueKind::Flag);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    match arg.flag_value()? {
      super::Bound::Value(open) => Ok(crate::app::ctx::OpenState::Static(open)),
      super::Bound::Signal(open) => Ok(crate::app::ctx::OpenState::Signal(open)),
    }
  }
}

/// An element ref a binding holds, given where a handle that moves the element is taken.
impl FromDyn for crate::core::ElementRefMut {
  const TY: DynType = DynType::Ref;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("an element ref");
    match arg.into_value() {
      DynValue::Ref(element) => Ok(crate::core::ElementRefMut::sharing(&element)),
      _ => Err(error),
    }
  }
}

/// A value of Rust's a binding carries (`DynValue::Native`), taken as the `T` lurq made it.
macro_rules! native_from_dyn {
  ($($ty:ty => $kind:literal;)*) => {$(
    impl FromDyn for $ty {
      const TY: DynType = DynType::Native($kind);

      fn from_dyn(arg: Arg) -> Result<Self, DynError> {
        let error = arg.error(concat!("a ", $kind, " lurq made"));
        match arg.value() {
          DynValue::Native(native) => native.get::<$ty>().cloned().ok_or(error),
          _ => Err(error),
        }
      }
    }
  )*};
}

native_from_dyn! {
  crate::layout::layout_kind::ScrollState => "scroll state";
  crate::components::TextInputController => "text input controller";
  std::sync::Arc<dyn crate::resources::LinkFetcher> => "link fetcher";
  crate::code::CodeTokenizer => "tokenizer";
}

/// The select of a pagination's page size: a map of a `Select`'s props, its value a key.
impl FromDyn for crate::ui::AnySelect {
  const TY: DynType = DynType::Props(super::PropsOf {
    name: "Select",
    props: crate::ui::Select::<super::DynKey>::dynamic_props,
  });

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    crate::ui::Select::<super::DynKey>::from_dyn(arg).map(crate::ui::AnySelect::from)
  }
}

#[cfg(feature = "form")]
native_from_dyn! {
  crate::components::FormHandle => "form";
  crate::components::Control<String> => "text field";
  crate::components::Control<f64> => "number field";
  crate::components::Control<bool> => "flag field";
  crate::components::Control<(f64, f64)> => "range field";
}

/// The colors of code: a map of each token's role (`keyword`, `comment`) to a color, or to a map of `color`,
/// `weight` and `italic`.
impl FromDyn for crate::app::theme::CodeScheme {
  const TY: DynType = DynType::Struct(&[]);

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    use crate::app::theme::{CodeScheme, CodeStyle};
    let error = arg.error("a map of each role to a color or to { color, weight, italic }");
    let DynValue::Map(entries) = arg.into_value() else {
      return Err(error);
    };
    let mut scheme = CodeScheme::new();
    for (role, value) in entries {
      let style = match value {
        DynValue::Map(_) => {
          let mut fields = Fields::of(Arg::new(role.to_string(), value), "a role's style")?;
          let style = CodeStyle {
            color: fields.take::<crate::node::text_color::TextColor>("color")?,
            weight: fields.take::<crate::layout::text_style::FontWeight>("weight")?,
            italic: fields.take::<bool>("italic")?,
          };
          fields.done()?;
          style
        }
        color => CodeStyle {
          color: Some(crate::node::text_color::TextColor::from_dyn(Arg::new(
            role.to_string(),
            color,
          ))?),
          ..CodeStyle::default()
        },
      };
      scheme = scheme.style(&*role, style);
    }
    Ok(scheme)
  }
}

/// Rich text as its Markdown.
#[cfg(feature = "markdown")]
impl FromDyn for crate::components::RichText {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    arg
      .string()
      .map(|text| crate::components::RichText::from_markdown(&text))
  }
}

/// `HH:MM` or `HH:MM:SS`, in 24 hours.
impl FromDyn for crate::core::Time {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a time as HH:MM or HH:MM:SS");
    let text = arg.string()?;
    let parts: Vec<&str> = text.split(':').collect();
    let number = |part: Option<&&str>| part.and_then(|part| part.parse::<u8>().ok());
    let (Some(hour), Some(minute)) = (number(parts.first()), number(parts.get(1))) else {
      return Err(error);
    };
    let second = if parts.len() > 2 { number(parts.get(2)) } else { Some(0) };
    match (parts.len() <= 3, second) {
      (true, Some(second)) => crate::core::Time::new(hour, minute, second).ok_or(error),
      _ => Err(error),
    }
  }
}

/// `YYYY-MM`.
impl FromDyn for crate::core::YearMonth {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a month as YYYY-MM");
    let text = arg.string()?;
    let Some((year, month)) = text.rsplit_once('-') else {
      return Err(error);
    };
    let (Ok(year), Ok(month)) = (year.parse::<i32>(), month.parse::<u8>()) else {
      return Err(error);
    };
    crate::core::YearMonth::new(year, month).ok_or(error)
  }
}

/// A combination as a person writes it: `Ctrl+Shift+P`, `Mod+K`.
impl FromDyn for crate::app::Accelerator {
  const TY: DynType = DynType::String;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a shortcut such as \"Ctrl+Shift+P\" or \"Mod+K\"");
    let text = arg.string()?;
    crate::app::Accelerator::parse(&text).ok_or(error)
  }
}

impl FromDyn for crate::resources::Source {
  const TY: DynType = DynType::Source;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    arg.source()
  }
}

mod more_ui {
  use super::*;
  use crate::{
    components::{ChromeBorderPolicy, ResizeHandlePolicy, SheetDetent, WindowChromeMode},
    files::FileSource,
    ui::{BreadcrumbSeparator, Button, InputAddon, LinkImage, Mention, MentionSource, SpinMotion, ToolbarItem},
  };

  enum_from_dyn! {
    WindowChromeMode { "platform_default" => WindowChromeMode::PlatformDefault, "custom_desktop" => WindowChromeMode::CustomDesktop,
      "always_custom" => WindowChromeMode::AlwaysCustom, "disabled" => WindowChromeMode::Disabled }
  }

  #[cfg(feature = "media")]
  enum_from_dyn! {
    crate::media::Priority { "low" => crate::media::Priority::Low, "normal" => crate::media::Priority::Normal,
      "high" => crate::media::Priority::High }
  }

  /// Files, the photo library, or (on a phone) the camera.
  impl FromDyn for FileSource {
    const TY: DynType = DynType::Enum(&["files", "photo_library", "camera"]);

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      arg.one_of(&[
        ("files", FileSource::Files),
        ("photo_library", FileSource::PhotoLibrary),
        #[cfg(any(target_os = "ios", target_os = "android"))]
        ("camera", FileSource::Camera),
      ])
    }
  }

  /// A text, or `{ icon }`.
  impl FromDyn for BreadcrumbSeparator {
    const TY: DynType = DynType::String;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Map(_) = arg.value() {
        let mut fields = Fields::of(arg, "a text, or { icon }")?;
        let icon: crate::app::theme::RoleName = fields.take("icon")?.ok_or_else(|| DynError::Value {
          modifier: "separator".into(),
          expected: "{ icon }".into(),
          got: "a map without icon".into(),
        })?;
        fields.done()?;
        return Ok(BreadcrumbSeparator::Icon(icon));
      }
      arg.string().map(BreadcrumbSeparator::Text)
    }
  }

  /// `"smooth"`, or steps a second.
  impl FromDyn for SpinMotion {
    const TY: DynType = DynType::Number;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      match arg.value() {
        DynValue::Number(steps) => Ok(SpinMotion::stepped(*steps as u32)),
        _ => arg.one_of(&[("smooth", SpinMotion::SMOOTH)]),
      }
    }
  }

  /// `"medium"`, `"large"`, `"content"`, `{ fraction }` or `{ height }`.
  impl FromDyn for SheetDetent {
    const TY: DynType = DynType::Enum(&["medium", "large", "content"]);

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Map(_) = arg.value() {
        let mut fields = Fields::of(arg, "{ fraction } or { height }")?;
        let fraction: Option<f32> = fields.take("fraction")?;
        let height: Option<f32> = fields.take("height")?;
        fields.done()?;
        return Ok(match (fraction, height) {
          (Some(fraction), _) => SheetDetent::Fraction(fraction),
          (None, Some(height)) => SheetDetent::Height(height),
          (None, None) => SheetDetent::Content,
        });
      }
      arg.one_of(&[
        ("medium", SheetDetent::Medium),
        ("large", SheetDetent::Large),
        ("content", SheetDetent::Content),
      ])
    }
  }

  /// `"platform_default"`, `"disabled"`, or the handles' size.
  impl FromDyn for ResizeHandlePolicy {
    const TY: DynType = DynType::Enum(&["platform_default", "disabled"]);

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Number(size) = arg.value() {
        return Ok(ResizeHandlePolicy::Enabled { size: *size as f32 });
      }
      arg.one_of(&[
        ("platform_default", ResizeHandlePolicy::PlatformDefault),
        ("disabled", ResizeHandlePolicy::Disabled),
      ])
    }
  }

  /// `"platform_default"`, `"hidden"`, or `{ size, color }`.
  impl FromDyn for ChromeBorderPolicy {
    const TY: DynType = DynType::Enum(&["platform_default", "hidden"]);

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Map(_) = arg.value() {
        let mut fields = Fields::of(arg, "{ size, color }")?;
        let size: f32 = fields.take("size")?.unwrap_or(1.0);
        let color: BackgroundColor = fields
          .take("color")?
          .unwrap_or_else(|| BackgroundColor::from(Color::new(0, 0, 0, 64)));
        fields.done()?;
        return Ok(ChromeBorderPolicy::Visible { size, color });
      }
      let error = arg.error("platform_default, hidden, or { size, color }");
      match &*arg.string()? {
        "platform_default" => Ok(ChromeBorderPolicy::PlatformDefault),
        "hidden" => Ok(ChromeBorderPolicy::Hidden),
        _ => Err(error),
      }
    }
  }

  /// A text, `{ icon }`, or `{ button }` (a button's props).
  impl FromDyn for InputAddon {
    const TY: DynType = DynType::String;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      if let DynValue::Map(_) = arg.value() {
        let mut fields = Fields::of(arg, "a text, { icon } or { button }")?;
        let icon: Option<crate::app::theme::RoleName> = fields.take("icon")?;
        let button: Option<Button> = fields.take("button")?;
        fields.done()?;
        return match (icon, button) {
          (Some(icon), _) => Ok(InputAddon::Icon(icon)),
          (None, Some(button)) => Ok(InputAddon::Button(button)),
          (None, None) => Err(DynError::Value {
            modifier: "addon".into(),
            expected: "{ icon } or { button }".into(),
            got: "neither".into(),
          }),
        };
      }
      arg.string().map(InputAddon::Text)
    }
  }

  impl FromDyn for LinkImage {
    const TY: DynType = DynType::Source;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      crate::resources::Source::from_dyn(arg).map(LinkImage::Source)
    }
  }

  /// An element, or a button's props.
  impl FromDyn for ToolbarItem {
    const TY: DynType = DynType::Element;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      match arg.value() {
        DynValue::Element(_) => arg.element().map(ToolbarItem::from),
        _ => Button::from_dyn(arg).map(ToolbarItem::from),
      }
    }
  }

  /// The mentions to offer: a list of them.
  impl FromDyn for MentionSource {
    const TY: DynType = <Vec<Mention> as FromDyn>::TY;

    fn from_dyn(arg: Arg) -> Result<Self, DynError> {
      <Vec<Mention>>::from_dyn(arg).map(MentionSource::List)
    }
  }
}

/// A toast's action: a button's props, or `{ link }` with a link's.
impl FromDyn for crate::ui::ToastAction {
  const TY: DynType = <crate::ui::Button as FromDyn>::TY;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    if let DynValue::Map(entries) = arg.value()
      && entries.iter().any(|(key, _)| &**key == "link")
    {
      let mut fields = Fields::of(arg, "{ link } with a link's props")?;
      let link: crate::ui::Link = fields.take("link")?.expect("it has a link");
      fields.done()?;
      return Ok(crate::ui::ToastAction::from(link));
    }
    crate::ui::Button::from_dyn(arg).map(crate::ui::ToastAction::from)
  }
}

/// `"smooth"`, or steps a second; `{ steps, period }` with the period in milliseconds.
impl FromDyn for crate::ui::SkeletonMotion {
  const TY: DynType = DynType::Number;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    use crate::ui::SkeletonMotion;
    match arg.value() {
      DynValue::Number(steps) => Ok(SkeletonMotion::stepped(*steps as u32)),
      DynValue::Map(_) => {
        let mut fields = Fields::of(arg, "{ steps, period }")?;
        let steps: Option<u32> = fields.take("steps")?;
        let period: Option<std::time::Duration> = fields.take("period")?;
        fields.done()?;
        let motion = steps.map_or(SkeletonMotion::SMOOTH, SkeletonMotion::stepped);
        Ok(period.map_or(motion, |period| motion.period(period)))
      }
      _ => arg.one_of(&[("smooth", SkeletonMotion::SMOOTH)]),
    }
  }
}
