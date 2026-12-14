//! The modifiers every element takes, by name: the table and what applies each.
//!
//! Each entry is written once, as its name, its type, a line of documentation and what applies it; the table a
//! binding reads ([`modifiers`]) and the match that applies them come from the same lines, so they cannot disagree.
//! Stage 6 of design/js-bindings.md generates the entries from the builders' own macro; these are the core ones.

use super::{DynError, DynValue, Property, names, value::Arg};
use crate::{
  layout::alignment::Alignment,
  node::{Node, NodeUpdate},
};

pub(crate) const ALIGNMENTS: [(&str, Alignment); 4] = [
  ("start", Alignment::Start),
  ("center", Alignment::Center),
  ("end", Alignment::End),
  ("stretch", Alignment::Stretch),
];

pub(crate) const ALIGNMENT_NAMES: [&str; 4] = names(&ALIGNMENTS);
pub(crate) const CURSOR_NAMES: [&str; 37] = names(&super::value::CURSORS);

/// Every modifier an element takes, whatever its kind: generated from lurq's `NodeUpdate`
/// (`#[lurq_macros::dynamic_table]`), so a modifier added to lurq is here in the same change.
pub fn modifiers() -> &'static [Property] {
  crate::node::node::node_update_dynamic::table()
}

pub(crate) fn apply(node: &mut Node, name: &str, value: DynValue) -> Result<(), DynError> {
  crate::node::node::node_update_dynamic::apply(node, name, value).unwrap_or_else(|| {
    Err(DynError::UnknownModifier {
      element: String::new(),
      modifier: name.to_owned(),
    })
  })
}

/// `corner_radius`: one number for every corner, or `[top_left, top_right, bottom_right, bottom_left]`.
pub(crate) fn corner_radius(node: &mut Node, arg: Arg) -> Result<(), DynError> {
  node.corner_radius_custom(arg.corners()?);
  Ok(())
}

/// `class`: a class, or a list of them.
pub(crate) fn class(node: &mut Node, arg: Arg) -> Result<(), DynError> {
  node.classes(arg.strings()?);
  Ok(())
}
