//! A value given for a property, read as what the property takes.

use std::{borrow::Cow, sync::Arc};

use super::{DynCallback, DynError, DynValue};
use crate::node::{
  CursorIcon, Element, Style,
  border::{Border, BorderPlacement, BorderRadius},
  color::Color,
  dimension::Dimension,
  padding::Padding,
};

/// A property's value with the property's name, read as what the property takes; a value it does not take is an
/// error naming both.
#[derive(Debug)]
pub struct Arg {
  name: Cow<'static, str>,
  value: DynValue,
}

impl Arg {
  pub fn new(name: impl Into<Cow<'static, str>>, value: DynValue) -> Self {
    Self {
      name: name.into(),
      value,
    }
  }

  pub fn name(&self) -> &str {
    &self.name
  }

  pub fn into_value(self) -> DynValue {
    self.value
  }

  pub(crate) fn error(&self, expected: &str) -> DynError {
    DynError::Value {
      modifier: self.name.to_string(),
      expected: expected.into(),
      got: self.value.describe(),
    }
  }

  pub fn bool(self) -> Result<bool, DynError> {
    match self.value {
      DynValue::Bool(value) => Ok(value),
      _ => Err(self.error("true or false")),
    }
  }

  pub fn number(self) -> Result<f64, DynError> {
    match self.value {
      DynValue::Number(value) if value.is_finite() => Ok(value),
      _ => Err(self.error("a number")),
    }
  }

  pub fn f32(self) -> Result<f32, DynError> {
    self.number().map(|value| value as f32)
  }

  pub fn whole(self) -> Result<i64, DynError> {
    match self.value {
      DynValue::Number(value) if value.is_finite() && value.fract() == 0.0 => Ok(value as i64),
      _ => Err(self.error("a whole number")),
    }
  }

  pub fn string(self) -> Result<Arc<str>, DynError> {
    match self.value {
      DynValue::String(text) => Ok(text),
      _ => Err(self.error("a string")),
    }
  }

  /// One string, or a list of them.
  pub fn strings(self) -> Result<Vec<Arc<str>>, DynError> {
    let error = self.error("a string or a list of strings");
    match self.value {
      DynValue::String(text) => Ok(vec![text]),
      DynValue::Array(items) => items
        .into_iter()
        .map(|item| match item {
          DynValue::String(text) => Ok(text),
          _ => Err(error.clone()),
        })
        .collect(),
      _ => Err(error),
    }
  }

  pub fn callback(self) -> Result<DynCallback, DynError> {
    match self.value {
      DynValue::Callback(callback) => Ok(callback),
      _ => Err(self.error("a function")),
    }
  }

  pub fn element(self) -> Result<Element, DynError> {
    match self.value {
      DynValue::Element(element) => Ok(*element),
      _ => Err(self.error("an element")),
    }
  }

  pub fn color(self) -> Result<Color, DynError> {
    match &self.value {
      DynValue::String(text) => Color::parse(text).ok_or_else(|| self.error("a color (\"#rrggbb\", \"rgb(..)\")")),
      _ => Err(self.error("a color (\"#rrggbb\", \"rgb(..)\")")),
    }
  }

  /// Logical pixels, `"50%"`, or `"auto"`.
  pub fn length(self) -> Result<Dimension, DynError> {
    const EXPECTED: &str = "a length (a number, \"50%\" or \"auto\")";
    match &self.value {
      DynValue::Number(value) if value.is_finite() => Ok(Dimension::Px(*value as f32)),
      DynValue::String(text) if &**text == "auto" => Ok(Dimension::Auto),
      DynValue::String(text) => text
        .strip_suffix('%')
        .and_then(|number| number.trim().parse::<f32>().ok())
        .filter(|number| number.is_finite())
        .map(Dimension::Pct)
        .ok_or_else(|| self.error(EXPECTED)),
      _ => Err(self.error(EXPECTED)),
    }
  }

  /// `[x, y]`.
  pub fn point(self) -> Result<(f32, f32), DynError> {
    let [x, y] = self.pair("[x, y]")?;
    Ok((x.f32()?, y.f32()?))
  }

  /// `[width, height]`, each a length.
  pub fn size(self) -> Result<(Dimension, Dimension), DynError> {
    let [width, height] = self.pair("[width, height]")?;
    Ok((width.length()?, height.length()?))
  }

  fn pair(self, expected: &str) -> Result<[Arg; 2], DynError> {
    let error = self.error(expected);
    match self.value {
      DynValue::Array(items) if items.len() == 2 => {
        let mut items = items.into_iter();
        let first = items.next().unwrap_or(DynValue::Null);
        let second = items.next().unwrap_or(DynValue::Null);
        Ok([
          Arg::new(format!("{}[0]", self.name), first),
          Arg::new(format!("{}[1]", self.name), second),
        ])
      }
      _ => Err(error),
    }
  }

  /// A number for every side, `[vertical, horizontal]`, `[top, right, bottom, left]`, or a map of sides.
  pub fn edges(self) -> Result<Padding, DynError> {
    const EXPECTED: &str = "a number, [vertical, horizontal], [top, right, bottom, left] or a map of sides";
    let error = self.error(EXPECTED);
    match self.value {
      DynValue::Number(value) if value.is_finite() => Ok(Padding::all(value as f32)),
      DynValue::Array(items) => {
        let name = self.name.clone();
        let numbers = items
          .into_iter()
          .enumerate()
          .map(|(index, item)| Arg::new(format!("{name}[{index}]"), item).f32())
          .collect::<Result<Vec<_>, _>>()?;
        match numbers[..] {
          [vertical, horizontal] => Ok(Padding::symmetric(horizontal, vertical)),
          [top, right, bottom, left] => Ok(Padding {
            top: top.into(),
            right: right.into(),
            bottom: bottom.into(),
            left: left.into(),
            ..Padding::new()
          }),
          _ => Err(error),
        }
      }
      DynValue::Map(entries) => {
        let mut padding = Padding::new();
        for (key, value) in entries {
          let side = Arg::new(format!("{}.{key}", self.name), value).f32()?.into();
          match &*key {
            "top" => padding.top = side,
            "right" => padding.right = side,
            "bottom" => padding.bottom = side,
            "left" => padding.left = side,
            "start" => padding.start = side,
            "end" => padding.end = side,
            "horizontal" => (padding.left, padding.right) = (side, side),
            "vertical" => (padding.top, padding.bottom) = (side, side),
            _ => return Err(error),
          }
        }
        Ok(padding)
      }
      _ => Err(error),
    }
  }

  /// A number for every corner, or `[top_left, top_right, bottom_right, bottom_left]`.
  pub fn corners(self) -> Result<BorderRadius, DynError> {
    const EXPECTED: &str = "a number or [top_left, top_right, bottom_right, bottom_left]";
    let error = self.error(EXPECTED);
    match self.value {
      DynValue::Number(value) if value.is_finite() => {
        let value = value as f32;
        Ok(BorderRadius::new(value, value, value, value))
      }
      DynValue::Array(items) if items.len() == 4 => {
        let name = self.name.clone();
        let corners = items
          .into_iter()
          .enumerate()
          .map(|(index, item)| Arg::new(format!("{name}[{index}]"), item).f32())
          .collect::<Result<Vec<_>, _>>()?;
        Ok(BorderRadius::new(corners[0], corners[1], corners[2], corners[3]))
      }
      _ => Err(error),
    }
  }

  /// `[width, color]`, or a map of `width`, `color` and `placement`.
  pub fn border(self) -> Result<Border, DynError> {
    const EXPECTED: &str = "[width, color] or a map of width, color and placement";
    let error = self.error(EXPECTED);
    let name = self.name.clone();
    match self.value {
      DynValue::Array(items) if items.len() == 2 => {
        let mut items = items.into_iter();
        let width = Arg::new(format!("{name}[0]"), items.next().unwrap_or(DynValue::Null)).f32()?;
        let color = Arg::new(format!("{name}[1]"), items.next().unwrap_or(DynValue::Null)).color()?;
        Ok(Border::inside(width, color))
      }
      DynValue::Map(entries) => {
        let (mut width, mut color, mut placement) = (1.0, None, BorderPlacement::Inside);
        for (key, value) in entries {
          let arg = Arg::new(format!("{name}.{key}"), value);
          match &*key {
            "width" => width = arg.f32()?,
            "color" => color = Some(arg.color()?),
            "placement" => {
              placement = arg.one_of(&[
                ("inside", BorderPlacement::Inside),
                ("outside", BorderPlacement::Outside),
                ("center", BorderPlacement::Center),
              ])?
            }
            _ => return Err(error),
          }
        }
        let color = color.ok_or(error)?;
        Ok(Border::new(width, color, placement))
      }
      _ => Err(error),
    }
  }

  /// One of the names, as the value they stand for.
  pub fn one_of<T: Copy>(self, names: &[(&str, T)]) -> Result<T, DynError> {
    if let DynValue::String(text) = &self.value
      && let Some((_, value)) = names.iter().find(|(name, _)| *name == &**text)
    {
      return Ok(*value);
    }
    let list = names
      .iter()
      .map(|(name, _)| format!("\"{name}\""))
      .collect::<Vec<_>>()
      .join(", ");
    Err(self.error(&format!("one of {list}")))
  }

  pub fn cursor(self) -> Result<CursorIcon, DynError> {
    self.one_of(&CURSORS)
  }

  /// The look of a state: a map of what [`DynType::Style`](super::DynType::Style) lists.
  pub fn style(self) -> Result<Style, DynError> {
    let error = self.error(STYLE);
    let DynValue::Map(entries) = self.value else {
      return Err(error);
    };
    let mut style = Style::new();
    for (key, value) in entries {
      if matches!(value, DynValue::Null) {
        continue;
      }
      let arg = Arg::new(format!("{}.{key}", self.name), value);
      style = match &*key {
        "background" => style.background(arg.color()?),
        "foreground" => style.foreground(arg.color()?),
        "opacity" => style.opacity(arg.f32()?),
        "corner_radius" => style.corner_radius_custom(arg.corners()?),
        "border" => style.border(arg.border()?),
        "padding" => style.padding_custom(arg.edges()?),
        "width" => style.width(arg.length()?),
        "height" => style.height(arg.length()?),
        "cursor" => style.cursor(arg.cursor()?),
        _ => {
          return Err(DynError::Value {
            modifier: self.name.to_string(),
            expected: STYLE.into(),
            got: format!("a map with {key}"),
          });
        }
      };
    }
    Ok(style)
  }
}

const STYLE: &str = "a map of background, foreground, opacity, corner_radius, border, padding, width, height, cursor";

pub(crate) const CURSORS: [(&str, CursorIcon); 37] = [
  ("default", CursorIcon::Default),
  ("context_menu", CursorIcon::ContextMenu),
  ("help", CursorIcon::Help),
  ("pointer", CursorIcon::Pointer),
  ("progress", CursorIcon::Progress),
  ("wait", CursorIcon::Wait),
  ("cell", CursorIcon::Cell),
  ("crosshair", CursorIcon::Crosshair),
  ("text", CursorIcon::Text),
  ("vertical_text", CursorIcon::VerticalText),
  ("alias", CursorIcon::Alias),
  ("copy", CursorIcon::Copy),
  ("move", CursorIcon::Move),
  ("no_drop", CursorIcon::NoDrop),
  ("not_allowed", CursorIcon::NotAllowed),
  ("grab", CursorIcon::Grab),
  ("grabbing", CursorIcon::Grabbing),
  ("e_resize", CursorIcon::EResize),
  ("n_resize", CursorIcon::NResize),
  ("ne_resize", CursorIcon::NeResize),
  ("nw_resize", CursorIcon::NwResize),
  ("s_resize", CursorIcon::SResize),
  ("se_resize", CursorIcon::SeResize),
  ("sw_resize", CursorIcon::SwResize),
  ("w_resize", CursorIcon::WResize),
  ("ew_resize", CursorIcon::EwResize),
  ("ns_resize", CursorIcon::NsResize),
  ("nesw_resize", CursorIcon::NeswResize),
  ("nwse_resize", CursorIcon::NwseResize),
  ("col_resize", CursorIcon::ColResize),
  ("row_resize", CursorIcon::RowResize),
  ("all_scroll", CursorIcon::AllScroll),
  ("zoom_in", CursorIcon::ZoomIn),
  ("zoom_out", CursorIcon::ZoomOut),
  ("dnd_ask", CursorIcon::DndAsk),
  ("all_resize", CursorIcon::AllResize),
  ("none", CursorIcon::None),
];
