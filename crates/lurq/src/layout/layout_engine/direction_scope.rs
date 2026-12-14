//! Which way a line runs in the tree being laid out and painted: the app's, given before a pass
//! ([`LayoutEngine::set_direction`]), and a subtree's own where an element says one (`Node::direction_scope`), for
//! as long as the engine is in that element.
//!
//! A node's direction is an input of its layout that the node does not hold: it is the one of the nearest element
//! above that says one. So a layout kept for the node is kept with the direction it was laid out in
//! (`LayoutCache::laid_out_in`), and is served in that direction alone: an element given another direction lays
//! what is in it out again with no walk to mark it, and so does a subtree that is moved under another one.

use std::borrow::Cow;

use super::LayoutEngine;
use crate::{
  app::theme::Theme,
  layout::{Direction, quad::RichTextSpan, text_style::TextStyle},
  node::Node,
};

/// What a layer drawn over the tree takes from the subtree it is declared in: its theme and its direction, where
/// the subtree has its own.
#[derive(Clone, Copy, Default)]
pub(crate) struct LayerScope<'a> {
  pub(crate) theme: Option<&'a Theme>,
  pub(crate) direction: Option<Direction>,
}

impl<'a> LayerScope<'a> {
  /// The scope in `node`: its own theme and direction where it has them, and the ones around it otherwise.
  pub(crate) fn within(self, node: &'a Node) -> Self {
    Self {
      theme: node.theme_scope.as_deref().or(self.theme),
      direction: node.direction_scope.or(self.direction),
    }
  }

  /// Gives what a layer shows the theme and the direction of the subtree the layer is declared in, unless it
  /// carries its own.
  pub(crate) fn put_on(self, content: &mut Node) {
    if content.theme_scope.is_none()
      && let Some(theme) = self.theme
    {
      content.set_theme_scope(theme);
    }
    if let Some(direction) = self.direction {
      content.surround_with_direction(direction);
    }
  }
}

/// How far from the left of a line `line` wide a box `width` wide is that is `from_start` from the line's start:
/// as far, where the line starts at the left, and that far from the right where it starts there. Every container
/// lays its children out from the start (a row's first child, a column's `Alignment::Start`, a stack's
/// `TopStart`, a grid's first column) and asks this where that is: what a child is moved by itself
/// (`.offset(x, y)`) and where one is put outright (`.absolute(x, ..)`) are written by a side, and are added after.
#[inline]
pub(super) fn from_left(starts_at_right: bool, from_start: f32, width: f32, line: f32) -> f32 {
  if starts_at_right {
    line - from_start - width
  } else {
    from_start
  }
}

impl LayoutEngine {
  /// Takes the direction a pass starts in: the app's. Changing it marks no node dirty: a layout kept in the other
  /// direction is not served, and [`Self::surroundings_changed`] says a pass is due.
  pub(crate) fn set_direction(&self, direction: Direction) {
    self.direction.set(direction);
  }

  /// Whether the tree is to be laid out again for what is around its nodes and not theirs: a theme some element
  /// carries is at another version than when the tree was last laid out with it, or the direction a pass starts in
  /// is another one than the last pass started in.
  pub(crate) fn surroundings_changed(&self) -> bool {
    self.theme_scopes_changed() || self.direction.get() != self.direction_laid_out.get()
  }

  /// Notes the direction a pass starts in, as it starts.
  pub(super) fn note_direction_laid_out(&self) {
    self.direction_laid_out.set(self.direction.get());
  }

  /// The direction a pass starts in, asked between passes: the app's.
  pub(crate) fn direction(&self) -> Direction {
    self.direction.get()
  }

  /// Whether a line starts at the right where the engine is now: in the node being laid out or painted.
  #[inline]
  pub(super) fn starts_at_right(&self) -> bool {
    self.direction.get().is_rtl()
  }

  /// A text's style as `node`'s text is laid out and drawn: aligned by sides in the direction the node is laid
  /// out in, which the layout says as it begins and a paint, a selection or a press long after can still ask.
  /// Every style of a text or an input goes through it on its way to the glyph engine and into a quad: the glyph
  /// engine, its caches and a renderer know sides only.
  pub(super) fn text_by_side(&self, node: &Node, style: TextStyle) -> TextStyle {
    style.by_side(node.layout_cache.laid_out_in())
  }

  /// The runs of a paragraph of several styles as `node`'s is laid out and drawn: aligned by sides, as
  /// [`Self::text_by_side`] has a text of one style. Every reader of a rich text's runs takes them through it on
  /// their way to the glyph engine, which reads the paragraph's alignment from them: its measure, its carets, the
  /// boxes of its links and its paint are of one layout. Left to right they are the runs as they are written,
  /// which the glyph engine reads so; right to left they are copied only where one says its start or its end.
  pub(super) fn spans_by_side<'a>(&self, node: &Node, spans: &'a [RichTextSpan]) -> Cow<'a, [RichTextSpan]> {
    let direction = node.layout_cache.laid_out_in();
    if !direction.is_rtl()
      || spans
        .iter()
        .all(|span| span.style.text_align.by_side(direction) == span.style.text_align)
    {
      return Cow::Borrowed(spans);
    }
    Cow::Owned(Self::spans_turned(spans.to_vec(), direction))
  }

  /// `spans` with every alignment by sides in `direction`. Left to right they are as they are written, which is
  /// what the paragraph was laid out by ([`Self::spans_by_side`]): a paint that named sides there would ask the
  /// glyph engine for a second layout of the same lines.
  pub(super) fn spans_turned(mut spans: Vec<RichTextSpan>, direction: Direction) -> Vec<RichTextSpan> {
    if !direction.is_rtl() {
      return spans;
    }
    for span in &mut spans {
      span.style.text_align = span.style.text_align.by_side(direction);
    }
    spans
  }

  /// An input's style and its placeholder's, by sides: see [`Self::text_by_side`].
  pub(super) fn input_styles_by_side(
    &self,
    node: &Node,
    style: &TextStyle,
    placeholder: Option<&TextStyle>,
  ) -> (TextStyle, Option<TextStyle>) {
    (
      self.text_by_side(node, style.clone()),
      placeholder.map(|placeholder| self.text_by_side(node, placeholder.clone())),
    )
  }

  /// Enters `node` for laying out or painting it and what is in it: if it says a direction, that is the one read
  /// until [`Self::leave_direction_scope`]. Returns what to give back to it.
  #[inline]
  pub(super) fn enter_direction_scope(&self, node: &Node) -> Option<Direction> {
    let own = node.direction_scope?;
    Some(self.direction.replace(own))
  }

  #[inline]
  pub(super) fn leave_direction_scope(&self, previous: Option<Direction>) {
    if let Some(previous) = previous {
      self.direction.set(previous);
    }
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use super::*;
  use crate::{
    components::{Rect, Stack},
    layout::{
      Constraints, Size, StackAlignment,
      layout_result::{ChildLayout, LayoutResult, Reach, SubtreeHolds},
    },
    node::Element,
  };

  #[test]
  fn a_box_is_as_far_from_the_right_as_it_is_from_the_start() {
    assert_eq!(from_left(false, 10.0, 30.0, 200.0), 10.0);
    assert_eq!(from_left(true, 10.0, 30.0, 200.0), 160.0);
    assert_eq!(
      from_left(true, 0.0, 200.0, 200.0),
      0.0,
      "a box as wide as the line is where it was"
    );
    assert_eq!(
      from_left(true, 0.0, 260.0, 200.0),
      -60.0,
      "one wider runs out at the line's end, the left"
    );
  }

  fn laid_out(size: Size, children: Vec<ChildLayout>) -> LayoutResult {
    LayoutResult {
      size,
      children,
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: Reach::UNKNOWN,
    }
  }

  /// A stack keeps its own layout, with a child's new one patched into it, only where the child stays where it
  /// is at its new size: at the stack's start a wider child does left to right, and at its end right to left.
  #[test]
  fn a_stack_patches_a_resized_child_in_only_where_the_child_does_not_move() {
    let stack_size = Size::new(200.0, 100.0);
    let (was, is) = (Size::new(30.0, 10.0), Size::new(60.0, 10.0));
    let cases = [
      (StackAlignment::TopStart, false, true),
      (StackAlignment::TopStart, true, false),
      (StackAlignment::TopEnd, false, false),
      (StackAlignment::TopEnd, true, true),
      (StackAlignment::TopCenter, false, false),
      (StackAlignment::TopCenter, true, false),
    ];
    for (align, rtl, patched) in cases {
      let stack = Element::from(Stack::with(align, [Rect::new(was.width, was.height)])).into_node();
      let child = &stack.children()[0];
      let cached = laid_out(
        stack_size,
        vec![ChildLayout {
          offset: LayoutEngine::stack_child_offset(child, align, stack_size, was, rtl),
          result: Arc::new(laid_out(was, Vec::new())),
        }],
      );
      assert_eq!(
        LayoutEngine::can_patch_child_size_change(&stack, Constraints::tight(stack_size), child, &cached, 0, is, rtl),
        patched,
        "{align:?}, right to left: {rtl}"
      );
    }
    // Where it is patched in, it is where a layout of the stack would have put it.
    let stack = Element::from(Stack::with(StackAlignment::TopEnd, [Rect::new(30.0, 10.0)])).into_node();
    let at = LayoutEngine::stack_child_offset(&stack.children()[0], StackAlignment::TopEnd, stack_size, is, true);
    assert_eq!((at.x, at.y), (0.0, 0.0));
  }
}
