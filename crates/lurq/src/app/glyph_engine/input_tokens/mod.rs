//! Whole-paragraph input shaping; cached geometry is also the paint payload.
use std::{borrow::Cow, collections::VecDeque, ops::Range, sync::Arc};

use cosmic_text::LayoutGlyph;

use super::GlyphEngine;
#[cfg(test)]
use super::attrs_for_style;
use crate::{
  layout::{
    Size,
    text_style::{TextAlign, TextShadow, TextStyle},
  },
  node::{
    color::Color,
    text_selection::{CaretPosition, CaretPositions, TextSelectionRange},
  },
};

mod alignment;
mod chunks;
#[cfg(test)]
#[path = "../../../../tests/input/text_input/crlf_geometry.rs"]
mod crlf_tests;
mod geometry;
mod justification;
mod mirror;
mod paint;
#[cfg(test)]
#[path = "../../../../tests/input/text_input/paint_oracle.rs"]
pub(crate) mod paint_oracle;
mod paragraphs;
mod pieces;
mod rows;
#[cfg(test)]
#[path = "../../../../tests/input/text_input/scroll_geometry.rs"]
mod scroll_tests;
#[cfg(test)]
#[path = "../../../../tests/input/text_input/rtl_geometry.rs"]
mod tests;

#[derive(Clone, PartialEq)]
pub(crate) struct TokenStyle {
  pub(crate) range: Range<usize>,
  pub(crate) text: TextStyle,
  pub(crate) padding: f32,
  pub(crate) fill: Option<(Color, f32)>,
  /// Lines under and through the range's text, in its color.
  pub(crate) lines: TextLines,
  /// What a token has besides its fill: its own room at its end, its height, its edge and its icon.
  pub(crate) chip: TokenChip,
}

impl TokenStyle {
  /// The room after the range's text: its padding, or the chip's own.
  pub(crate) fn padding_end(&self) -> f32 {
    self.chip.padding_end.unwrap_or(self.padding)
  }
}

/// What an input token has besides the fill of a styled range. A range with the default has none of it.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct TokenChip {
  /// The room after the text, in place of the padding: the end's own, and the icon's with its gap.
  pub(crate) padding_end: Option<f32>,
  /// The height of the fill, in place of its line's.
  pub(crate) height: Option<f32>,
  /// A line inside the fill: its width and color.
  pub(crate) border: Option<(f32, Color)>,
  pub(crate) icon: Option<TokenIcon>,
  /// The token is one thing to the caret: at its ends the caret stands outside its fill, before its padding and
  /// after the room at its end, and never between its text and its icon.
  pub(crate) atomic: bool,
  /// The selection covers the token and it has a look of its own for that: its fill is drawn over the selection's
  /// highlight, which would otherwise lie over it.
  pub(crate) over_selection: bool,
  /// The range is no text but a box of this width and height that stands on the baseline of its row: its glyph
  /// draws nothing and takes the box's width, and the row is as high as its tallest box asks. What an object of
  /// a styled input is laid out as ([`InputObjectBox`]).
  pub(crate) object: Option<(f32, f32)>,
  /// How much of the room before the text and of the room after it is outside the fill: the box stands that far
  /// from the word beside it, as a key stands the design's gap from the sentence around it. The room is part of
  /// the padding, which the row counts whole.
  pub(crate) margin: (f32, f32),
  /// The box is a block of its own paragraph (a table kept as it is written): a row that holds nothing else is
  /// exactly as high as the box, with no line of text under it, as a document draws the block.
  pub(crate) block: bool,
  /// The box is as wide as the room its paragraph has, whatever its own width: a block of code of a document.
  pub(crate) fills: bool,
  /// The box is laid out as wide as it is by itself, at most the room, and is then made as wide as the room its
  /// paragraph has in the input once the input's width is known: a block of code of a document that is as wide
  /// as its widest block.
  pub(crate) stretches: bool,
  /// The range is a part of a run that a row does not end in where the run fits on a row: the ranges of one
  /// number that follow one another are one word to what breaks the rows, as the words of a link are. A run
  /// wider than a row is broken where it must be.
  pub(crate) whole: Option<u32>,
}

/// An icon at the end of a token, drawn in the room its padding keeps for it.
#[derive(Clone, PartialEq)]
pub(crate) struct TokenIcon {
  /// The glyph's text, family, size and color.
  pub(crate) style: TextStyle,
  pub(crate) glyph: char,
  pub(crate) size: f32,
  /// The room from the icon to the end of the fill.
  pub(crate) inset: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TextLines {
  pub(crate) underline: bool,
  pub(crate) strikethrough: bool,
  /// What the underline has of its own, where its style says it: its color, its thickness and how far under the
  /// baseline it is. What it leaves unsaid is the text's color and the usual line of its size.
  pub(crate) under: Option<crate::layout::text_style::TextUnderline>,
}

/// Where a span of the text lies on one of its rows: see [`DecoratedInputLayout::span_rows`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpanRow {
  pub(crate) span: usize,
  pub(crate) row: usize,
  pub(crate) x: f32,
  pub(crate) width: f32,
  /// The row's top, its height and its baseline.
  pub(crate) top: f32,
  pub(crate) height: f32,
  pub(crate) baseline: f32,
  /// A glyph the span draws on the row, by its place among the layout's.
  pub(crate) glyph: Option<usize>,
}

/// The room a row keeps after a box that is as wide as it can be, for the caret that stands there.
pub(crate) const OBJECT_CARET_ROOM: f32 = 2.0;

/// Where the box of a range that is an object stands ([`TokenChip::object`]): the byte its range starts at, and
/// its place in the coordinates the glyphs and the carets have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InputObjectBox {
  pub(crate) byte: usize,
  pub(crate) x: f32,
  pub(crate) y: f32,
  pub(crate) width: f32,
  pub(crate) height: f32,
  row: usize,
}

#[derive(Clone, PartialEq)]
pub(crate) struct InputConfig {
  pub(crate) source: Arc<str>,
  pub(crate) base: TextStyle,
  pub(crate) styles: Vec<TokenStyle>,
  pub(crate) width: f32,
  pub(crate) min_width: f32,
  pub(crate) wrap: bool,
  /// How each hard paragraph of a wrapped input is laid out, in order, where the input has kinds of paragraphs;
  /// a paragraph past the end of it, and every one of an input without kinds, is laid out in `base` from the
  /// start of the input.
  pub(crate) paragraphs: Vec<ParagraphFormat>,
  /// Rows are as high as the line height of the type says, whatever the font's own line is: a font whose ascent
  /// and descent are more than the line draws past it, as in CSS. A paragraph with a kind is laid out so, for a
  /// kind's rows to be the same in every font; any other row is never lower than its font's line.
  pub(crate) exact_rows: bool,
  /// The input's paragraphs run right to left: what they draw before their text (an indent, a marker, a bar, a
  /// box's edge) is at the right, and a table's first column is its rightmost. The layout is made from the left,
  /// as any is, and mirrored when it is whole (`mirror.rs`): its alignments are given on the other side.
  pub(crate) mirrored: bool,
}

impl InputConfig {
  /// The size of the box the style `token` is, where it is one: its own, or with a width that is more than the
  /// row's, as wide as the row and as high as keeps its shape. The row keeps the room of a caret after its
  /// widest box, so that the caret after a box as wide as the row is inside the input and seen.
  pub(crate) fn object_size(&self, token: usize) -> Option<(f32, f32)> {
    let chip = &self.styles.get(token)?.chip;
    let (width, height) = chip.object?;
    let (width, height) = (width.max(0.0), height.max(0.0));
    // A block of code of a document is as wide as the room its paragraph has, and as high as it is: it scrolls
    // what is wider, and no caret stands after it.
    if chip.fills && self.width.is_finite() && self.width < f32::MAX {
      return Some((self.width.max(0.0), height));
    }
    // One that is stretched has no caret after it either: it may be as wide as the room.
    let room = if chip.stretches {
      self.width.max(0.0)
    } else {
      (self.width - OBJECT_CARET_ROOM).max(0.0)
    };
    if width > room && room.is_finite() && width > 0.0 {
      return Some((room, height * (room / width)));
    }
    Some((width, height))
  }

  fn has_objects(&self) -> bool {
    self.styles.iter().any(|style| style.chip.object.is_some())
  }
}

/// How one hard paragraph is laid out and what is drawn before it.
#[derive(Clone, PartialEq)]
pub(crate) struct ParagraphFormat {
  /// The paragraph's type, in place of the input's.
  pub(crate) base: TextStyle,
  /// The room before its text.
  pub(crate) indent: f32,
  /// The room between it and the paragraph before.
  pub(crate) gap_before: f32,
  /// The room above it where it starts a run of its kind, and under it where it ends one, inside its fill and
  /// its bar.
  pub(crate) padding: (f32, f32),
  pub(crate) marker: ParagraphMark,
  /// The type of the marker's text, in place of the paragraph's: its baseline is the first row's.
  pub(crate) marker_text: Option<TextStyle>,
  /// A fill behind the paragraph, across the input: its color and the radius of its corners.
  pub(crate) fill: Option<(Color, f32)>,
  /// An edge inside the run's box, in the fill's corners: its width and its color.
  pub(crate) edge: Option<(f32, Color)>,
  /// Whether the paragraph before is of the same kind: a bar and a fill then go on from it as one.
  pub(crate) continues: bool,
  /// The band over the run it starts, which names it: a block of code's language.
  pub(crate) header: Option<ParagraphBand>,
  /// The child node of the input that stands in the band's room, where the band is an element's: a block's bar.
  pub(crate) header_slot: Option<usize>,
  /// The room under the run it ends, inside its fill, and the child node of the input that stands in it: the
  /// button under a folded block.
  pub(crate) footer: Option<(f32, usize)>,
  /// The paragraph takes no room and draws nothing: a line of a block past its fold.
  pub(crate) hidden: bool,
  /// The paragraph is a cell of a table: it stands beside the cells of its row, in its column.
  pub(crate) cell: Option<CellFormat>,
  /// The boxes the paragraph stands in, outermost first: a quote's, a note's, a `<details>` block's. Each keeps
  /// room round what it holds, and the paragraph, with what it draws itself, is laid out in the room they leave.
  pub(crate) frames: Vec<ParagraphFrame>,
  /// Whether the upper corners of the paragraph's fill, and its lower ones, are square whatever its radius: a
  /// summary's fill, in the corners of its block, is square under where the block is shown open.
  pub(crate) fill_flat: (bool, bool),
  /// A line under the paragraph, across its room, under the room it keeps under its text: its thickness and its
  /// color.
  pub(crate) rule_under: Option<(f32, Color)>,
  /// A line over the paragraph, from the start of the text, under the room before the paragraph: its thickness,
  /// its color, how wide it is and the room under it.
  pub(crate) rule_over: Option<(f32, Color, f32, f32)>,
  /// A child node of the input that stands over the box the paragraph draws before its text (a task's): the
  /// node is what the pointer, the focus and what reads the tree reach, and the box is what is seen.
  pub(crate) marker_child: Option<usize>,
}

/// A box a run of paragraphs stands in, drawn round all of it: what a quote, a note and a `<details>` block are
/// to what they hold. Every paragraph of the box says it, the same.
#[derive(Clone, PartialEq)]
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) struct ParagraphFrame {
  /// What tells the box from another at its depth: the paragraphs that say the same are in one box.
  pub(crate) id: usize,
  /// The room it keeps before what it holds, and after it.
  pub(crate) inset: (f32, f32),
  /// The room it keeps above its first paragraph and under its last.
  pub(crate) padding: (f32, f32),
  /// Its fill, and the radius of its corners.
  pub(crate) fill: Option<(Color, f32)>,
  /// An edge inside it: its width, its color and the radius of its corners.
  pub(crate) edge: Option<(f32, Color, f32)>,
  /// A bar down its start: its width and its color.
  pub(crate) bar: Option<(f32, Color)>,
  /// The band over what it holds, which names it: a note's title.
  pub(crate) header: Option<ParagraphBand>,
}

/// A paragraph that is a cell of a table: where it stands in the table, and what the table draws round it. The
/// cells of a row follow one another, the first at column 0; every cell of a table says the same of the table.
#[derive(Clone, PartialEq)]
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) struct CellFormat {
  /// Its place in its row, from 0, and how many cells a row of its table has.
  pub(crate) column: usize,
  pub(crate) columns: usize,
  /// Whether its row is the table's first, and whether it is its last.
  pub(crate) first_row: bool,
  pub(crate) last_row: bool,
  /// How its text is aligned in it.
  pub(crate) align: TextAlign,
  /// The room round its text inside it: before and after it, and above and under it.
  pub(crate) padding: (f32, f32),
  /// The fill of its row.
  pub(crate) fill: Option<Color>,
  /// The lines between the cells and between the rows, and the table's edge: how thick, and their color.
  pub(crate) line: Option<(f32, Color)>,
  /// The radius of the table's corners.
  pub(crate) radius: f32,
  /// The least a column is wide: a table of more columns than the input has room for is wider than it.
  pub(crate) min_width: f32,
}

/// The room a run of paragraphs keeps for a child node of the input, over it or under it, inside its fill: where
/// the node is placed, in the coordinates the glyphs and the carets have.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct InputSlot {
  pub(crate) child: usize,
  pub(crate) x: f32,
  pub(crate) y: f32,
  pub(crate) width: f32,
  pub(crate) height: f32,
  row: usize,
}

/// The band over a run of paragraphs that names it, resolved: its name in its type, its height, the room before
/// the name, and its fill and the line under it.
#[derive(Clone, PartialEq)]
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) struct ParagraphBand {
  pub(crate) text: Arc<str>,
  pub(crate) style: TextStyle,
  pub(crate) height: f32,
  pub(crate) padding_x: f32,
  pub(crate) fill: Option<Color>,
  pub(crate) line: Option<(f32, Color)>,
  /// An icon before the name: its type, its glyph, and the room between it and the name.
  pub(crate) icon: Option<(TextStyle, char, f32)>,
  /// The room over the name and under it inside the band: the name stands in the middle of what is left.
  pub(crate) padding_y: (f32, f32),
}

/// What stands in the room before a paragraph's text. Only a styled input has kinds of paragraphs, and those
/// come with the `markdown` feature.
#[derive(Clone, PartialEq)]
#[cfg_attr(not(feature = "markdown"), allow(dead_code))]
pub(crate) enum ParagraphMark {
  None,
  /// A dot `size` across, centred on the first row, ending `gap` before the text.
  Dot {
    size: f32,
    gap: f32,
    color: Color,
  },
  /// A text in the paragraph's type, ending `gap` before the text.
  Text {
    text: Arc<str>,
    gap: f32,
    color: Color,
  },
  /// A bar `width` wide from the start of the input, as high as the paragraph.
  Bar {
    width: f32,
    color: Color,
  },
  /// A box `size` square, centred on the first row, ending `gap` before the text, with an edge; checked, filled,
  /// with an icon in it: the glyph's type and character.
  Check {
    size: f32,
    gap: f32,
    radius: f32,
    edge: (f32, Color),
    checked: Option<(Color, Option<(TextStyle, char)>)>,
  },
  /// A line `thickness` high across the input, in the middle of the first row.
  Rule {
    thickness: f32,
    color: Color,
  },
}

#[derive(Clone, Copy)]
pub(crate) struct InputCaret {
  pub(crate) byte: usize,
  pub(crate) x: f32,
  pub(crate) y: f32,
  pub(crate) height: f32,
  pub(crate) font_size: f32,
  pub(crate) row: usize,
}

pub(crate) struct InputGlyph {
  pub(crate) glyph: LayoutGlyph,
  pub(crate) baseline: f32,
  row: usize,
  pub(crate) color: Color,
  pub(crate) shadow: Option<TextShadow>,
  /// The glyph is of what the layout draws beside its text and the text does not hold: the number of an item,
  /// the name and the icon of a band, the tick of a box. Its bytes are those of its own word, and say nothing of
  /// where it is in the text.
  pub(crate) label: bool,
}

/// Words a layout draws that its text does not hold: the number of an item of a list, the mark of a footnote,
/// the name of a band. Their glyphs are among the layout's.
#[derive(Clone, PartialEq)]
pub(crate) struct InputLabel {
  pub(crate) text: Arc<str>,
  pub(crate) style: TextStyle,
  pub(crate) glyphs: Range<usize>,
  pub(crate) row: usize,
  /// The fill that draws it in place of glyphs, by its place among the layout's: the dot of a bulleted item,
  /// which is read and copied as `-`.
  pub(crate) dot: Option<usize>,
}

pub(crate) struct InputFragment {
  pub(crate) x: f32,
  pub(crate) y: f32,
  pub(crate) width: f32,
  pub(crate) height: f32,
  pub(crate) color: Color,
  pub(crate) radius: f32,
  /// The token's fill the rectangle is, with its edge; `None` for a line under or through text.
  pub(crate) token: Option<(usize, Option<(f32, Color)>)>,
  /// An edge inside a rectangle that is no token's: the box of an item of a checklist.
  pub(crate) edge: Option<(f32, Color)>,
  /// Whether the rectangle is the box of an item of a checklist, which a press checks.
  #[cfg_attr(not(feature = "markdown"), allow(dead_code))]
  pub(crate) check: bool,
  /// The token the rectangle is the underline of, and whether the line is in a color of its own: what paints it
  /// draws it in the color of its link's state, where the link has one.
  #[cfg_attr(not(feature = "markdown"), allow(dead_code))]
  pub(crate) line: Option<(usize, bool)>,
  /// Whether its upper corners, and its lower ones, are square whatever its radius: the fill of a table's first
  /// row is round above only.
  pub(crate) flat: (bool, bool),
  /// Whether the rectangle is of the words of its row: a token's fill, a line under or through them. It goes
  /// where they go when a layout is mirrored; any other is of what a paragraph draws round its text.
  pub(crate) text: bool,
  /// The row it moves with as the row is aligned, or [`NO_ROW`].
  row: usize,
}

/// The row of what stands where it was put, whatever the alignment of the rows: the lines of a table.
const NO_ROW: usize = usize::MAX;

impl InputFragment {
  /// The radii of its corners.
  pub(crate) fn corners(&self) -> crate::node::border::BorderRadius {
    let (above, under) = (
      if self.flat.0 { 0.0 } else { self.radius },
      if self.flat.1 { 0.0 } else { self.radius },
    );
    crate::node::border::BorderRadius::new(above, above, under, under).clamped_to_rect(self.width, self.height)
  }
}

pub(crate) struct ClusterInterval {
  range: Range<usize>,
  x: f32,
  right: f32,
  y: f32,
  /// The row it is on.
  row: usize,
  /// Where the cluster's own glyphs stand, inside the room its style keeps before and after it.
  body: (f32, f32),
}

/// Opaque validated input paint geometry. Only the toolkit can construct or change it.
#[doc(hidden)]
pub struct DecoratedInputLayout {
  pub(crate) config: InputConfig,
  pub(crate) revision: u64,
  pub(crate) glyphs: Vec<InputGlyph>,
  pub(crate) fragments: Vec<InputFragment>,
  pub(crate) carets: Vec<InputCaret>,
  /// The boxes of the ranges that are objects, in the order they were laid out.
  pub(crate) objects: Vec<InputObjectBox>,
  /// The rooms the runs of paragraphs keep for child nodes of the input.
  pub(crate) slots: Vec<InputSlot>,
  rows: Vec<InputRow>,
  intervals: Vec<ClusterInterval>,
  /// The boxes of the cells of its tables, in the order of the text.
  cells: Vec<InputCell>,
  /// The words it draws that its text does not hold, in the order they were laid out.
  pub(crate) labels: Vec<InputLabel>,
  /// Of each glyph, the lowest baseline of the glyphs up to it and the highest of those from it on: what finds
  /// the glyphs in a band of a long text without reading them all. Made when a band is first asked for.
  bands: std::sync::OnceLock<(Vec<f32>, Vec<f32>)>,
  pub(crate) size: Size,
  pub(crate) line_height: f32,
  pub(crate) viewport_width: f32,
}

/// Where a cell of a table stands: the bytes of its text, and its box in the coordinates of the carets.
#[derive(Clone, Debug, PartialEq)]
#[doc(hidden)]
pub struct InputCell {
  pub range: Range<usize>,
  pub x: f32,
  pub y: f32,
  pub width: f32,
  pub height: f32,
}

struct InputRow {
  range: Range<usize>,
  ending: Option<Range<usize>>,
  y: f32,
  height: f32,
  band_top: f32,
  band_height: f32,
  left: f32,
  width: f32,
  rtl: bool,
  /// The room before the row's text that its paragraph keeps.
  indent: f32,
  /// The width the row is aligned in, and how, where it is a row of a cell: in place of the input's.
  room: Option<(f32, TextAlign)>,
  /// The box a point is the row's in, where it is a row of a cell: its left, its right, its top and its bottom.
  /// A cell's first row reaches up to the top of the cell and its last down to its bottom.
  reach: Option<[f32; 4]>,
}

impl DecoratedInputLayout {
  /// The byte the paragraph starts at whose box of a checklist's item is at `(x, y)`, in the coordinates of the
  /// carets, with a little room round it for a finger.
  #[cfg(feature = "markdown")]
  pub(crate) fn check_at(&self, x: f32, y: f32) -> Option<usize> {
    const ROOM: f32 = 3.0;
    let part = self.fragments.iter().find(|part| {
      part.check
        && x >= part.x - ROOM
        && x < part.x + part.width + ROOM
        && y >= part.y - ROOM
        && y < part.y + part.height + ROOM
    })?;
    self.rows.get(part.row).map(|row| row.range.start)
  }

  fn empty(config: InputConfig, revision: u64) -> Self {
    Self {
      config,
      revision,
      glyphs: Vec::new(),
      fragments: Vec::new(),
      carets: Vec::new(),
      objects: Vec::new(),
      slots: Vec::new(),
      rows: Vec::new(),
      intervals: Vec::new(),
      cells: Vec::new(),
      labels: Vec::new(),
      bands: std::sync::OnceLock::new(),
      size: Size::default(),
      line_height: 1.0,
      viewport_width: 0.0,
    }
  }
}

impl std::fmt::Debug for DecoratedInputLayout {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("DecoratedInputLayout").finish_non_exhaustive()
  }
}

#[derive(Default)]
pub(crate) struct InputCache {
  revision: u64,
  entries: VecDeque<Arc<DecoratedInputLayout>>,
  /// Laid-out paragraphs, so an edit lays out only the paragraph it changed.
  paragraphs: pieces::ParagraphCache,
  /// Glyph commands of the layouts drawn last.
  raster: paint::RasterCache,
  /// Shaped chunks of long paragraphs, so an edit shapes only its chunk.
  chunks: chunks::ChunkCache,
  /// Shapes every paragraph whole, for tests that compare the two.
  whole_paragraphs: bool,
}

impl InputCache {
  pub(super) fn clear(&mut self) {
    self.revision = self.revision.wrapping_add(1);
    self.entries.clear();
    self.paragraphs.clear();
    self.raster.clear();
    self.chunks.clear();
  }
  fn find(&self, key: &InputConfig) -> Option<Arc<DecoratedInputLayout>> {
    self.entries.iter().find(|layout| &layout.config == key).cloned()
  }
  pub(super) fn estimated_memory_bytes(&self) -> usize {
    self.entries.capacity() * std::mem::size_of::<Arc<DecoratedInputLayout>>()
      + self
        .entries
        .iter()
        .map(|layout| layout.allocated_bytes())
        .sum::<usize>()
      + self.paragraphs.estimated_memory_bytes()
      + self.raster.estimated_memory_bytes()
      + self.chunks.estimated_memory_bytes()
  }
  fn insert(&mut self, layout: Arc<DecoratedInputLayout>) {
    // A fixed entry count alone is not a text-memory bound.
    while self.entries.len() >= 16
      || self.entries.iter().map(|entry| entry.allocated_bytes()).sum::<usize>() + layout.allocated_bytes()
        > 8 * 1024 * 1024
    {
      if self.entries.pop_front().is_none() {
        break;
      }
    }
    if layout.allocated_bytes() <= 8 * 1024 * 1024 {
      self.entries.push_back(layout);
    }
  }
}

impl GlyphEngine {
  /// The boxes of `spans` (ranges of bytes of the layout's text, in its order) on the rows of `layout`, as rich
  /// text gives the boxes of its spans: each with its row's baseline and the underline and strikeout of its font.
  /// What a paragraph set by this engine places its links and draws its lines by.
  pub(crate) fn typeset_span_boxes(
    &mut self,
    layout: &DecoratedInputLayout,
    spans: &[Range<usize>],
  ) -> Arc<[super::SpanBox]> {
    layout
      .span_rows(spans)
      .into_iter()
      .map(|held| {
        // A span that draws no glyph on the row (spaces alone) has the lines of the row's own type.
        let lines = held
          .glyph
          .and_then(|index| layout.shaped_glyph(index))
          .map(|glyph| self.underline_metrics.of(&mut self.font_system, glyph));
        let size = layout.config.base.font_size;
        let [
          underline_offset,
          underline_thickness,
          strikethrough_offset,
          strikethrough_thickness,
        ] = lines.unwrap_or([0.125 * size, size / 14.0, -0.3 * size, size / 14.0]);
        super::SpanBox {
          span: u32::try_from(held.span).unwrap_or(u32::MAX),
          x: held.x,
          width: held.width,
          top: held.top,
          height: held.height,
          baseline: held.baseline,
          underline_offset,
          underline_thickness,
          strikethrough_offset,
          strikethrough_thickness,
        }
      })
      .collect()
  }

  pub(crate) fn decorated_input(&mut self, config: InputConfig) -> Arc<DecoratedInputLayout> {
    if let Some(layout) = self.input_cache.find(&config) {
      return layout;
    }
    let mut output = DecoratedInputLayout::empty(config, self.input_cache.revision);
    self.shape_input(&mut output);
    let output = Arc::new(output);
    self.input_cache.insert(output.clone());
    output
  }

  fn shape_input(&mut self, output: &mut DecoratedInputLayout) {
    // Wrapped text is laid out a paragraph at a time from the paragraph
    // cache. Justified rows stretch to the widest paragraph, and a single
    // scrolling line has no paragraphs, so those lay out whole.
    if output.config.wrap && output.config.base.text_align != crate::layout::text_style::TextAlign::Justified {
      self.shape_paragraphs(output);
    } else {
      self.shape_rows(output);
    }
    output.finish_carets();
    output.align_viewport();
    output.mirror();
  }

  /// Lays out the rows of all of `output`'s text, unaligned.
  fn shape_rows(&mut self, output: &mut DecoratedInputLayout) {
    let config = &output.config;
    // CR and LF each become one ASCII space in Scroll, preserving every raw
    // UTF-8 byte offset. Only presentation is flattened; config.source stays raw.
    let presentation = if config.wrap {
      Cow::Borrowed(config.source.as_ref())
    } else {
      Cow::Owned(config.source.replace(['\r', '\n'], " "))
    };
    // A box has no type of its own: where the text has one, it is given the ascent and the descent of the
    // input's, whatever font would have drawn the character it stands for.
    let object_band = if config.has_objects() {
      let base = config.base.clone();
      self.line_ascent_descent(&base)
    } else {
      None
    };
    let mut buffer = self.input_paragraphs(config, &presentation);
    let mut offset = 0;
    let mut prepared = Vec::new();
    for line in &mut buffer.lines {
      let bytes = line.text().len();
      super::direction::mark_line(line);
      let chunked = self.shape_in_chunks(line.text(), line.attrs_list());
      let shape = match &chunked {
        Some(shape) => shape,
        None => line.shape(&mut self.font_system, 8),
      };
      rows::paragraph(&mut prepared, shape, offset, bytes, &output.config, object_band);
      let ending = offset + bytes..offset + bytes + line.ending().as_str().len();
      rows::set_ending(&mut prepared, ending.clone());
      offset = ending.end;
    }
    rows::finish(output, prepared);
    self.buffer_pool.push(buffer);
  }
}
