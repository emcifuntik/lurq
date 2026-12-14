//! Rich text set by the engine of a text input ([`crate::node::typeset`]): a paragraph of a `Markdown` document.
//!
//! The leaf's spans are one text for that engine, a style a span, the box of a span its style's room and fill:
//! the engine breaks its rows as it breaks a styled input's, in logical pixels, with the room round code counted
//! in the row. What it lays out is what is painted, so the paragraph's carets, the boxes of its spans (where its
//! links stand and its lines are drawn) and its fills are read from the one layout.

use std::{ops::Range, sync::Arc};

use super::{
  LayoutEngine, TextLayoutOutput, bounded_text_width, text_layout_output::TextOutput, transformed_quad_frame,
};
use crate::{
  app::glyph_engine::{
    GlyphEngine,
    input_tokens::{
      DecoratedInputLayout, InputConfig, ParagraphFormat, ParagraphMark, TextLines, TokenChip, TokenStyle,
    },
  },
  layout::{
    Constraints, Size,
    layout_result::LayoutResult,
    quad::{ClipRect, Quad, QuadContent, RichTextSpan},
  },
  node::{
    border::{BorderPlacement, ResolvedBorder, ResolvedBorders},
    node::Node,
    node_kind::{NodeKind, TextOverflow, TextState},
    transform::Transform2D,
    typeset::Typeset,
  },
};

impl LayoutEngine {
  /// How the leaf `node` is set by the input's engine, where it is: a rich text with a [`Typeset`] whose text is
  /// not cut with an ellipsis, which that engine does not draw.
  pub(super) fn typeset_of(node: &Node) -> Option<Arc<Typeset>> {
    let NodeKind::RichText { state, .. } = node.node_kind() else {
      return None;
    };
    state.typeset().filter(|_| node.text_overflow == TextOverflow::Clip)
  }

  /// The layout a typeset leaf was laid out as, which its result holds.
  pub(super) fn typeset_layout(result: &LayoutResult) -> Option<&Arc<DecoratedInputLayout>> {
    match result.text_layout.as_deref()? {
      TextLayoutOutput::Text(output) => output.typeset.as_ref(),
      _ => None,
    }
  }

  /// What a typeset leaf paints: the layout it was laid out as, with the words of its links that are under the
  /// pointer or have the focus in the colors of their states. A link's state changes what is painted, never what
  /// is laid out.
  pub(super) fn typeset_content(&self, node: &Node, result: &LayoutResult) -> Option<QuadContent> {
    let layout = Self::typeset_layout(result)?.clone();
    let NodeKind::RichText { spans, .. } = node.node_kind() else {
      return None;
    };
    let mut ink: Vec<(Range<usize>, crate::node::color::Color)> = Vec::new();
    if !node.children().is_empty() {
      let painted = self.painted_rich_text_spans(node, spans, result);
      let ranges = Self::span_ranges(spans);
      for ((span, shown), range) in spans.iter().zip(&painted).zip(ranges) {
        if span.style.color != shown.style.color && !range.is_empty() {
          ink.push((range, shown.style.color));
        }
      }
    }
    Some(QuadContent::DecoratedInput {
      layout,
      ink: (!ink.is_empty()).then(|| ink.into()),
    })
  }

  /// Where the glyphs of the bytes `range` of a typeset leaf's text are drawn in its box, a rectangle a row and a
  /// run: what its highlights and its selection cover. The room of a box (code in a sentence) is no part of the
  /// words on either side of it, so a range that starts at the code starts where the code's first letter is.
  /// `None` for a leaf that is not typeset.
  pub(super) fn typeset_rows(
    result: &LayoutResult,
    range: Range<usize>,
  ) -> Option<Vec<crate::node::text_selection::TextSelectionRange>> {
    let layout = Self::typeset_layout(result)?;
    let top = Self::inline_text_frame(result).map_or(0.0, |(top, _)| top);
    Some(
      layout
        .body_rows(range)
        .into_iter()
        .map(|mut row| {
          row.y += top;
          row
        })
        .collect(),
    )
  }

  /// The bytes of each of `spans` in the text they make together.
  pub(super) fn span_ranges(spans: &[RichTextSpan]) -> Vec<Range<usize>> {
    let mut at = 0;
    spans
      .iter()
      .map(|span| {
        let range = at..at + span.text.len();
        at = range.end;
        range
      })
      .collect()
  }

  /// Lays a typeset leaf out in `constraints`: its spans as one text of the input's engine, wrapped at the width it
  /// is given where it wraps.
  pub(super) fn layout_typeset_text(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    spans: &[RichTextSpan],
    state: &TextState,
    typeset: &Typeset,
    constraints: Constraints,
  ) -> LayoutResult {
    let wraps = node.text_wrap && bounded_text_width(constraints.max_width);
    let width = if wraps { constraints.max_width } else { f32::MAX };
    let config = self.typeset_config(
      spans,
      typeset,
      width,
      constraints.min_width,
      node.layout_cache.laid_out_in(),
    );
    let layout = glyph_engine.decorated_input(config);
    // As wide as its widest row, or as the least width it is given where its rows are aligned in that.
    let natural = Size::new(
      if layout.viewport_width.is_finite() {
        layout.viewport_width
      } else {
        layout.size.width
      },
      layout.size.height,
    );
    let size = if node.text_wrap {
      constraints.constrain(natural)
    } else {
      Size::new(
        natural.width.max(constraints.min_width),
        natural.height.max(constraints.min_height),
      )
    };
    let display_text = state
      .selectable()
      .then(|| Arc::from(spans.iter().map(|span| span.text.as_str()).collect::<String>()));
    let output = TextOutput {
      display_text,
      render_wrap: wraps,
      carets: None,
      text_top: 0.0,
      drawn_width: None,
      decoration: None,
      inline: None,
      typeset: Some(layout),
    };
    Self::text_result(state, size, output)
  }

  /// What the input's engine lays `spans` out by: their text, a style for each span that is not in the
  /// paragraph's own type or is in a box, and a format for each of its lines, whose rows are as high as the
  /// paragraph's line. A span's underline and the line through it are the paragraph's to draw, from the boxes of
  /// its spans, and are no part of its style here.
  fn typeset_config(
    &self,
    spans: &[RichTextSpan],
    typeset: &Typeset,
    width: f32,
    min_width: f32,
    direction: crate::layout::Direction,
  ) -> InputConfig {
    let palette = self.palette.borrow();
    let finite = |value: f32| if value.is_finite() { value.max(0.0) } else { 0.0 };
    // The input's engine reads where the rows start from the base, by sides.
    let base = typeset.base.clone().by_side(direction);
    let mut source = String::with_capacity(spans.iter().map(|span| span.text.len()).sum());
    let mut styles = Vec::new();
    for (index, span) in spans.iter().enumerate() {
      let range = source.len()..source.len() + span.text.len();
      source.push_str(&span.text);
      if range.is_empty() {
        continue;
      }
      let text = span.style.clone();
      let boxed = typeset.boxes.get(index).and_then(Option::as_ref);
      let margin = boxed.map_or((0.0, 0.0), |boxed| (finite(boxed.margin.0), finite(boxed.margin.1)));
      let fill = boxed.and_then(|boxed| Some((boxed.fill.resolve(&palette)?, finite(boxed.radius))));
      styles.push(TokenStyle {
        range,
        text,
        padding: boxed.map_or(0.0, |boxed| finite(boxed.padding.0) + margin.0),
        fill,
        lines: TextLines::default(),
        chip: TokenChip {
          padding_end: boxed.map(|boxed| finite(boxed.padding.1) + margin.1),
          margin,
          height: boxed.and_then(|boxed| boxed.height).map(finite),
          border: boxed
            .and_then(|boxed| boxed.border.as_ref())
            .and_then(|(width, color)| Some((finite(*width), color.resolve(&palette)?)))
            .filter(|(width, _)| *width > 0.0),
          ..TokenChip::default()
        },
      });
    }
    // A line break in the paragraph starts a line of it: each is set as the paragraph is, with no room between.
    let lines = source.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let paragraphs = (0..lines)
      .map(|line| ParagraphFormat {
        base: base.clone(),
        indent: 0.0,
        gap_before: 0.0,
        padding: (0.0, 0.0),
        marker: ParagraphMark::None,
        marker_text: None,
        fill: None,
        edge: None,
        continues: line > 0,
        header: None,
        header_slot: None,
        footer: None,
        hidden: false,
        cell: None,
        frames: Vec::new(),
        fill_flat: (false, false),
        rule_under: None,
        rule_over: None,
        marker_child: None,
      })
      .collect();
    InputConfig {
      source: source.into(),
      base,
      styles,
      width,
      min_width: finite(min_width).min(width),
      wrap: true,
      paragraphs,
      exact_rows: true,
      mirrored: false,
    }
  }

  /// The fills of a typeset leaf's boxes (code in a sentence, a key), under its highlights and its glyphs: from
  /// the layout it was laid out as, at the top its text is drawn from.
  #[allow(clippy::too_many_arguments)]
  pub(super) fn push_typeset_fills(
    &self,
    result: &LayoutResult,
    origin: (f32, f32),
    transform: Transform2D,
    clip: ClipRect,
    opacity: f32,
    quads: &mut Vec<Quad>,
  ) {
    let Some(layout) = Self::typeset_layout(result) else {
      return;
    };
    let top = Self::inline_text_frame(result).map_or(0.0, |(top, _)| top);
    for part in &layout.fragments {
      let (x, y, xf, center) = transformed_quad_frame(origin.0 + part.x, origin.1 + top + part.y, transform);
      let edge = part.token.and_then(|(_, border)| border).map(|(width, color)| {
        let side = Some(ResolvedBorder {
          width,
          color,
          placement: BorderPlacement::Inside,
          dash: [0.0, 0.0],
        });
        ResolvedBorders {
          top: side,
          right: side,
          bottom: side,
          left: side,
        }
      });
      quads.push(Quad {
        x,
        y,
        width: part.width,
        height: part.height,
        opacity,
        transform: xf,
        transform_origin: center,
        content: QuadContent::Rect {
          color: part.color,
          gradient: None,
        },
        border_radius: Some(part.corners()),
        border: edge,
        clip,
      });
    }
  }
}
