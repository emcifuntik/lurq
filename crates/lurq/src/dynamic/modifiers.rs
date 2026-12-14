//! The modifiers every element takes, by name: the table and what applies each.
//!
//! Each entry is written once, as its name, its type, a line of documentation and what applies it; the table a
//! binding reads ([`modifiers`]) and the match that applies them come from the same lines, so they cannot disagree.
//! Stage 6 of design/js-bindings.md generates the entries from the builders' own macro; these are the core ones.

use super::{
  DynError, DynType, DynValue, EventKind, Property,
  events::{on_key, on_mouse, on_void},
  names,
  value::Arg,
};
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
const CURSOR_NAMES: [&str; 37] = names(&super::value::CURSORS);

macro_rules! modifiers {
  ($($name:literal : $ty:expr, $doc:literal => |$node:ident, $arg:ident| $apply:expr;)*) => {
    static MODIFIERS: &[Property] = &[$(Property { name: $name, ty: $ty, doc: $doc }),*];

    pub(crate) fn apply(node: &mut Node, name: &str, value: DynValue) -> Result<(), DynError> {
      match name {
        $($name => {
          let $node = node;
          let $arg = Arg::new($name, value);
          $apply;
          Ok(())
        })*
        _ => Err(DynError::UnknownModifier { element: String::new(), modifier: name.to_owned() }),
      }
    }
  };
}

/// Every modifier an element takes, whatever its kind.
pub fn modifiers() -> &'static [Property] {
  MODIFIERS
}

modifiers! {
  "id": DynType::String, "The element's id, for lookup; keeps its identity among siblings that change."
    => |node, arg| node.id(arg.string()?);
  "ref_element": DynType::Ref, "What the binding knows the element by: its bounds, whether it has the focus, the focus."
    => |node, arg| node.ref_element(arg.element_ref()?);
  "class": DynType::Strings, "Classes, for lookup; they do not style."
    => |node, arg| node.classes(arg.strings()?);

  "width": DynType::Length, "Its width." => |node, arg| node.width(arg.length()?);
  "height": DynType::Length, "Its height." => |node, arg| node.height(arg.length()?);
  "size": DynType::Size, "Its width and height." => |node, arg| {
    let (width, height) = arg.size()?;
    node.size(width, height)
  };
  "min_width": DynType::Length, "The narrowest it is." => |node, arg| node.min_width(arg.length()?);
  "max_width": DynType::Length, "The widest it is." => |node, arg| node.max_width(arg.length()?);
  "min_height": DynType::Length, "The lowest it is." => |node, arg| node.min_height(arg.length()?);
  "max_height": DynType::Length, "The tallest it is." => |node, arg| node.max_height(arg.length()?);
  "aspect_ratio": DynType::Number, "Its width over its height." => |node, arg| node.aspect_ratio(arg.f32()?);
  "flex": DynType::Number, "Its share of the room its row or column has left." => |node, arg| node.flex(arg.f32()?);
  "flex_shrink": DynType::Number, "How much it gives up when its row or column is short of room."
    => |node, arg| node.flex_shrink(arg.f32()?);
  "align": DynType::Enum(&ALIGNMENT_NAMES), "Where it stands across its row or column."
    => |node, arg| node.align(arg.one_of(&ALIGNMENTS)?);

  "padding": DynType::Edges, "Room inside its edges." => |node, arg| node.padding_custom(arg.edges()?);
  "padding_top": DynType::Number, "Room inside its top edge." => |node, arg| node.padding_top(arg.f32()?);
  "padding_right": DynType::Number, "Room inside its right edge." => |node, arg| node.padding_right(arg.f32()?);
  "padding_bottom": DynType::Number, "Room inside its bottom edge." => |node, arg| node.padding_bottom(arg.f32()?);
  "padding_left": DynType::Number, "Room inside its left edge." => |node, arg| node.padding_left(arg.f32()?);
  "padding_horizontal": DynType::Number, "Room inside its left and right edges."
    => |node, arg| node.padding_horizontal(arg.f32()?);
  "padding_vertical": DynType::Number, "Room inside its top and bottom edges."
    => |node, arg| node.padding_vertical(arg.f32()?);
  "padding_start": DynType::Number, "Room inside the edge its lines start at."
    => |node, arg| node.padding_start(arg.f32()?);
  "padding_end": DynType::Number, "Room inside the edge its lines end at." => |node, arg| node.padding_end(arg.f32()?);
  "offset": DynType::Point, "Moved by [x, y] from where its parent puts it, taking no other room." => |node, arg| {
    let (x, y) = arg.point()?;
    node.offset(x, y)
  };

  "background": DynType::Color, "Its fill." => |node, arg| node.background(arg.color()?);
  "foreground": DynType::Color, "The color of the text in it." => |node, arg| node.foreground(arg.color()?);
  "opacity": DynType::Number, "From 0, unseen, to 1." => |node, arg| node.opacity(arg.f32()?);
  "corner_radius": DynType::Corners, "How round its corners are." => |node, arg| node.corner_radius_custom(arg.corners()?);
  "border": DynType::Border, "A line around it." => |node, arg| node.border(arg.border()?);
  "blur": DynType::Number, "Blurs what it draws by this radius." => |node, arg| node.blur(arg.f32()?);
  "clip": DynType::Bool, "Hides what of its children goes past its edges." => |node, arg| {
    if arg.bool()? {
      node.clip()
    }
  };
  "cursor": DynType::Enum(&CURSOR_NAMES), "The pointer's look over it." => |node, arg| node.cursor(arg.cursor()?);

  "hovered_style": DynType::Style, "Its look while the pointer is over it." => |node, arg| node.hovered_style(arg.style()?);
  "active_style": DynType::Style, "Its look while it is pressed." => |node, arg| node.active_style(arg.style()?);
  "focused_style": DynType::Style, "Its look while it has the focus." => |node, arg| node.focused_style(arg.style()?);
  "focus_visible_style": DynType::Style, "Its look while it has the focus from the keyboard."
    => |node, arg| node.focus_visible_style(arg.style()?);
  "disabled_style": DynType::Style, "Its look while it is disabled." => |node, arg| node.disabled_style(arg.style()?);

  "disabled": DynType::Bool, "Takes no input and draws its disabled look." => |node, arg| node.disabled(arg.bool()?);
  "focusable": DynType::Bool, "Can have the focus." => |node, arg| node.focusable(arg.bool()?);
  "tab_index": DynType::Number, "Its place in the order Tab goes in." => |node, arg| node.tab_index(arg.whole()? as i32);

  "on_click": DynType::Handler(EventKind::Mouse), "Pressed and released on it, or Enter or Space while it has the focus."
    => |node, arg| node.on_click(on_mouse(arg.callback()?));
  "on_dblclick": DynType::Handler(EventKind::Mouse), "Clicked twice." => |node, arg| node.on_dblclick(on_mouse(arg.callback()?));
  "on_mouse_down": DynType::Handler(EventKind::Mouse), "A button pressed on it."
    => |node, arg| node.on_mouse_down(on_mouse(arg.callback()?));
  "on_mouse_up": DynType::Handler(EventKind::Mouse), "A button released on it."
    => |node, arg| node.on_mouse_up(on_mouse(arg.callback()?));
  "on_mouse_move": DynType::Handler(EventKind::Mouse), "The pointer moved over it."
    => |node, arg| node.on_mouse_move(on_mouse(arg.callback()?));
  "on_mouse_enter": DynType::Handler(EventKind::Void), "The pointer came over it."
    => |node, arg| node.on_mouse_enter(on_void(arg.callback()?));
  "on_mouse_leave": DynType::Handler(EventKind::Void), "The pointer left it."
    => |node, arg| node.on_mouse_leave(on_void(arg.callback()?));
  "on_key_down": DynType::Handler(EventKind::Key), "A key pressed while it, or something in it, has the focus."
    => |node, arg| node.on_key_down(on_key(arg.callback()?));
  "on_key_up": DynType::Handler(EventKind::Key), "A key released while it, or something in it, has the focus."
    => |node, arg| node.on_key_up(on_key(arg.callback()?));
  "on_focus": DynType::Handler(EventKind::Void), "The focus came into it." => |node, arg| node.on_focus(on_void(arg.callback()?));
  "on_blur": DynType::Handler(EventKind::Void), "The focus left it." => |node, arg| node.on_blur(on_void(arg.callback()?));
}
