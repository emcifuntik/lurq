//! What went wrong in JS, said at the lines of the `.tsx` the app wrote, and the box a component draws for it in its
//! place (design/js-bindings.md §3.8).

use lurq::{
  app::theme::TypographyStyle,
  components::{Column, Text},
  node::Element,
};
use rquickjs::{Ctx, Value};

use crate::runtime;

/// Where each place of compiled code was in its source: `(line, column)` of the code to `(line, column)` of the
/// source, all from 0, sorted by the code's.
#[derive(Clone, Debug, Default)]
pub(crate) struct LineMap(Vec<(u32, u32, u32, u32)>);

impl LineMap {
  #[cfg_attr(not(feature = "compiler"), allow(dead_code))]
  pub(crate) fn new(mut tokens: Vec<(u32, u32, u32, u32)>) -> Self {
    tokens.sort_unstable();
    Self(tokens)
  }

  /// Its places: the code's line and column, then the source's, from 0.
  #[cfg(feature = "compiler")]
  pub(crate) fn tokens(&self) -> &[(u32, u32, u32, u32)] {
    &self.0
  }

  /// The source's line and column, from 1, of the code's, from 1: the nearest place at or before it on its line, or
  /// the line's first.
  pub(crate) fn source(&self, line: u32, column: u32) -> Option<(u32, u32)> {
    let (line, column) = (line.checked_sub(1)?, column.saturating_sub(1));
    let start = self.0.partition_point(|token| token.0 < line);
    let end = self.0.partition_point(|token| token.0 <= line);
    let on_line = &self.0[start..end];
    let at = on_line.partition_point(|token| token.1 <= column);
    let token = at
      .checked_sub(1)
      .and_then(|before| on_line.get(before))
      .or_else(|| on_line.first())?;
    Some((token.2 + 1, token.3 + 1))
  }
}

/// A JS error as text to show: its message, then where it was thrown, at the source's lines.
pub(crate) fn describe(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
  if !error.is_exception() {
    return error.to_string();
  }
  thrown(&ctx.catch())
}

/// What a thrown value says: an `Error`'s message and stack, or the value.
pub(crate) fn thrown(caught: &Value<'_>) -> String {
  match caught.as_exception() {
    Some(exception) => {
      let message = exception.message().unwrap_or_default();
      let name = exception
        .get::<_, Option<String>>("name")
        .ok()
        .flatten()
        .filter(|name| name != "Error" && !name.is_empty());
      let message = match name {
        Some(name) => format!("{name}: {message}"),
        None => message,
      };
      match exception.stack().filter(|stack| !stack.trim().is_empty()) {
        Some(stack) => format!("{message}\n{}", remap(stack.trim_end())),
        None => message,
      }
    }
    None => format!("threw {}", show(caught)),
  }
}

fn show(value: &Value<'_>) -> String {
  value
    .as_string()
    .and_then(|text| text.to_string().ok())
    .or_else(|| value.as_number().map(|number| number.to_string()))
    .unwrap_or_else(|| format!("{:?}", value.type_of()))
}

/// A QuickJS stack with each `(module:line:column)` of compiled code put back at its source's line and column.
pub(crate) fn remap(stack: &str) -> String {
  let Some(engine) = runtime::running() else {
    return stack.to_owned();
  };
  stack
    .lines()
    .map(|line| {
      remap_line(line, |module, line, column| {
        engine.sources.source_of(module, line, column)
      })
    })
    .collect::<Vec<_>>()
    .join("\n")
}

/// One line of a stack, `    at render (screen.tsx:12:5)`, through `source`.
fn remap_line(line: &str, source: impl Fn(&str, u32, u32) -> Option<(u32, u32)>) -> String {
  let Some(open) = line.rfind('(') else {
    return line.to_owned();
  };
  let Some(close) = line[open..].find(')').map(|close| open + close) else {
    return line.to_owned();
  };
  let place = &line[open + 1..close];
  let mut parts = place.rsplitn(3, ':');
  let (Some(last), Some(middle)) = (parts.next(), parts.next()) else {
    return line.to_owned();
  };
  let (module, line_number, column) = match parts.next() {
    Some(module) => (module, middle.parse().ok(), last.parse().ok()),
    None => (middle, last.parse().ok(), Some(1)),
  };
  let (Some(line_number), Some(column)) = (line_number, column) else {
    return line.to_owned();
  };
  match source(module, line_number, column) {
    Some((line_number, column)) => format!(
      "{}({module}:{line_number}:{column}){}",
      &line[..open],
      &line[close + 1..]
    ),
    None => line.to_owned(),
  }
}

/// What a JS component draws in its place when it cannot draw itself: where, what was thrown, and the stack.
pub(crate) fn error_box(place: &str, why: &str) -> Element {
  let (message, stack) = why.split_once('\n').unwrap_or((why, ""));
  let mut column = Column::new()
    .padding(12.0)
    .spacing(4.0)
    .background("#fef2f2")
    .border(lurq::node::border::Border::inside(1.0, "#fca5a5"))
    .corner_radius(6.0)
    .child(Text::new(place).variant(TypographyStyle::Label).color("#991b1b"))
    .child(Text::new(message).color("#b91c1c").selectable(true));
  if !stack.trim().is_empty() {
    column = column.child(
      Text::new(stack)
        .variant(TypographyStyle::Mono)
        .color("#7f1d1d")
        .selectable(true),
    );
  }
  column.into()
}

#[cfg(test)]
mod tests {
  use super::{LineMap, remap_line};

  #[test]
  fn a_place_of_the_code_is_found_at_the_nearest_token_before_it() {
    let map = LineMap::new(vec![(0, 0, 2, 0), (0, 10, 2, 4), (3, 2, 9, 6)]);
    assert_eq!(map.source(1, 1), Some((3, 1)));
    assert_eq!(map.source(1, 15), Some((3, 5)));
    assert_eq!(
      map.source(4, 1),
      Some((10, 7)),
      "before the line's first token, the first"
    );
    assert_eq!(map.source(2, 1), None, "a line with no token");
  }

  #[test]
  fn a_stack_line_is_put_at_the_source() {
    let source = |module: &str, line, column| (module == "screen.tsx").then_some((line + 10, column + 1));
    assert_eq!(
      remap_line("    at render (screen.tsx:4:7)", source),
      "    at render (screen.tsx:14:8)"
    );
    assert_eq!(remap_line("    at f (other.js:4:7)", source), "    at f (other.js:4:7)");
    assert_eq!(
      remap_line("    at <anonymous> (screen.tsx:3)", source),
      "    at <anonymous> (screen.tsx:13:2)"
    );
    assert_eq!(remap_line("    at native", source), "    at native");
  }
}
