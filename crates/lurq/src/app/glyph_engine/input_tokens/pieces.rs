//! Wrapped input text laid out a paragraph at a time. Each hard paragraph is
//! laid out on its own, keyed by its text, its styles and the width, and kept;
//! an edit lays out again only the paragraph it changed and places the others
//! from the cache below each other.
use std::{
  collections::{HashMap, VecDeque},
  hash::{DefaultHasher, Hash, Hasher},
  sync::Arc,
};

use cosmic_text::LineIter;

use super::{
  DecoratedInputLayout, GlyphEngine, InputCell, InputConfig, InputSlot, NO_ROW, ParagraphFormat, ParagraphMark,
  TokenStyle,
};

/// At most this many paragraphs, and this many bytes of them, are kept.
const MAX_PARAGRAPHS: usize = 2048;
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub(super) struct ParagraphCache {
  entries: HashMap<u64, Vec<Arc<DecoratedInputLayout>>>,
  /// Keys in insertion order, oldest first, for eviction.
  order: VecDeque<u64>,
  bytes: usize,
}

impl ParagraphCache {
  pub(super) fn clear(&mut self) {
    self.entries.clear();
    self.order.clear();
    self.bytes = 0;
  }

  pub(super) fn estimated_memory_bytes(&self) -> usize {
    self.bytes + self.order.capacity() * std::mem::size_of::<u64>()
  }

  fn find(&self, key: u64, config: &InputConfig) -> Option<Arc<DecoratedInputLayout>> {
    self
      .entries
      .get(&key)?
      .iter()
      .find(|piece| &piece.config == config)
      .cloned()
  }

  fn insert(&mut self, key: u64, piece: Arc<DecoratedInputLayout>) {
    let bytes = piece.allocated_bytes();
    if bytes > MAX_BYTES {
      return;
    }
    while self.order.len() >= MAX_PARAGRAPHS || self.bytes + bytes > MAX_BYTES {
      let Some(oldest) = self.order.pop_front() else {
        break;
      };
      if let Some(pieces) = self.entries.get_mut(&oldest) {
        if !pieces.is_empty() {
          self.bytes -= pieces.remove(0).allocated_bytes();
        }
        if pieces.is_empty() {
          self.entries.remove(&oldest);
        }
      }
    }
    self.bytes += bytes;
    self.order.push_back(key);
    self.entries.entry(key).or_default().push(piece);
  }
}

impl GlyphEngine {
  /// Lays out wrapped text paragraph by paragraph, unaligned, reusing every
  /// paragraph laid out before with the same text, styles and width.
  pub(super) fn shape_paragraphs(&mut self, output: &mut DecoratedInputLayout) {
    let source = output.config.source.clone();
    let mut paragraphs: Vec<_> = LineIter::new(&source).collect();
    // Like `Buffer::set_text`: one final empty paragraph after a last line
    // break, or for empty text.
    if paragraphs
      .last()
      .is_none_or(|(_, ending)| *ending != cosmic_text::LineEnding::None)
    {
      paragraphs.push((source.len()..source.len(), cosmic_text::LineEnding::None));
    }
    let mut first_style = 0;
    let formatted = !output.config.paragraphs.is_empty();
    // The fill and the bar of the run of paragraphs being laid out, which a paragraph that continues it grows,
    // and every fill, to be made as wide as the room it stands in once the input's width is known: with each,
    // the room the boxes round it keep before it and after it.
    let (mut run_fill, mut run_bar, mut run_edge) = (None::<usize>, None::<usize>, None::<usize>);
    let mut fills: Vec<(usize, f32, f32)> = Vec::new();
    let mut slots: Vec<(usize, f32, f32)> = Vec::new();
    // The boxes that are made as wide as the room of their paragraph once the input's width is known, each
    // with what its paragraph keeps before it and after it.
    let mut stretched: Vec<(usize, f32, f32)> = Vec::new();
    // The boxes open round the paragraph being laid out, outermost first.
    let mut open: Vec<OpenFrame> = Vec::new();
    // The paragraphs up to this one are laid out already: the cells of a row are laid out with its first.
    let mut laid = 0;
    // Where the table being laid out starts, and how wide its columns are.
    let mut table = (0.0, 0.0);
    for index in 0..paragraphs.len() {
      if index < laid {
        continue;
      }
      let (range, ending) = paragraphs[index].clone();
      let format = output.config.paragraphs.get(index).cloned();
      // A line of a block past its fold: no room, nothing drawn, its carets where the layout has come to.
      if format.as_ref().is_some_and(|format| format.hidden) {
        output.append_hidden_row(range.start, range.end);
        let ending = ending.as_str().len();
        if ending > 0 {
          output.append_ending(range.end..range.end + ending);
        }
        continue;
      }
      // The boxes the paragraph stands in: those it does not share with the one before end over it, and those
      // it starts open under the room between the two.
      let frames = format.as_ref().map_or(&[][..], |format| &format.frames[..]);
      let kept = open
        .iter()
        .zip(frames)
        .take_while(|(open, frame)| open.id == frame.id)
        .count();
      output.close_frames(&mut open, kept);
      let cell = format.as_ref().and_then(|format| format.cell.as_ref());
      let gap = format
        .as_ref()
        .filter(|_| index > 0 && cell.is_none_or(|cell| cell.first_row && cell.column == 0))
        .map_or(0.0, |format| format.gap_before.max(0.0));
      output.size.height += gap;
      // The line over the paragraph stands where it is put, whatever the alignment of the rows under it.
      if let Some((thickness, color, width, room)) = format
        .as_ref()
        .and_then(|format| format.rule_over)
        .filter(|(thickness, ..)| *thickness > 0.0)
      {
        output.fragments.push(super::InputFragment {
          x: 0.0,
          y: output.size.height,
          width: width.max(0.0),
          height: thickness,
          color,
          radius: 0.0,
          token: None,
          edge: None,
          check: false,
          line: None,
          flat: (false, false),
          text: false,
          row: super::NO_ROW,
        });
        output.size.height += thickness + room.max(0.0);
      }
      let indent = format
        .as_ref()
        .filter(|format| format.cell.is_none())
        .map_or(0.0, |format| format.indent.max(0.0));
      // The room the boxes keep before the paragraph and after it.
      let (before, after) = frames.iter().fold((0.0, 0.0), |(before, after), frame| {
        (before + frame.inset.0.max(0.0), after + frame.inset.1.max(0.0))
      });
      let (mut left, mut right) = frames[..kept].iter().fold((0.0, 0.0), |(left, right), frame| {
        (left + frame.inset.0.max(0.0), right + frame.inset.1.max(0.0))
      });
      for frame in &frames[kept..] {
        // What a box draws stands where it is put, whatever the alignment of the rows in it.
        let top = output.size.height;
        let part = |width: f32, color, radius, edge| super::InputFragment {
          x: left,
          y: top,
          width,
          height: 0.0,
          color,
          radius,
          token: None,
          edge,
          check: false,
          line: None,
          flat: (false, false),
          text: false,
          row: NO_ROW,
        };
        let mut parts = [None; 3];
        if let Some((color, radius)) = frame.fill {
          parts[0] = Some(output.fragments.len());
          fills.push((output.fragments.len(), left, right));
          output.fragments.push(part(0.0, color, radius, None));
        }
        if let Some((width, color)) = frame.bar {
          parts[1] = Some(output.fragments.len());
          output.fragments.push(part(width, color, 0.0, None));
        }
        if let Some(band) = &frame.header
          && let Some(rule) = self.append_band(output, band, left, NO_ROW)
        {
          fills.extend(rule.into_iter().map(|rule| (rule, left, right)));
        }
        if let Some((width, color, radius)) = frame.edge {
          parts[2] = Some(output.fragments.len());
          fills.push((output.fragments.len(), left, right));
          output.fragments.push(part(
            0.0,
            crate::node::color::Color::new(0, 0, 0, 0),
            radius,
            Some((width, color)),
          ));
        }
        output.size.height += frame.padding.0.max(0.0);
        open.push(OpenFrame {
          id: frame.id,
          parts,
          padding: frame.padding.1.max(0.0),
        });
        left += frame.inset.0.max(0.0);
        right += frame.inset.1.max(0.0);
      }
      if cell.is_some() {
        (run_fill, run_bar, run_edge) = (None, None, None);
        let room = (output.config.width - before - after).max(0.0);
        laid = index + self.append_table_row(output, &paragraphs, index, &mut table, (before, room, after));
        continue;
      }
      let styles = &output.config.styles;
      while first_style < styles.len() && styles[first_style].range.end <= range.start {
        first_style += 1;
      }
      let local = local_styles(&styles[first_style..], range.clone());
      let config = InputConfig {
        source: source[range.clone()].into(),
        base: format
          .as_ref()
          .map_or_else(|| output.config.base.clone(), |format| format.base.clone()),
        styles: local,
        width: (output.config.width - before - after - indent).max(0.0),
        min_width: 0.0,
        wrap: true,
        paragraphs: Vec::new(),
        exact_rows: format.is_some(),
        mirrored: false,
      };
      let stretches = config.styles.iter().any(|style| style.chip.stretches);
      let piece = self.paragraph_piece(config);
      let (top, first_row) = (output.size.height, output.rows_len());
      if stretches {
        stretched.extend(
          (output.objects.len()..output.objects.len() + piece.objects.len()).map(|at| (at, before + indent, after)),
        );
      }
      // The room a run keeps above its first paragraph and under its last, inside its fill and its bar.
      let (padding_top, padding_bottom) = format.as_ref().map_or((0.0, 0.0), |format| {
        // The run ends where the next paragraph that is shown does not go on from it.
        let ends = output
          .config
          .paragraphs
          .iter()
          .skip(index + 1)
          .find(|next| !next.hidden)
          .is_none_or(|next| !next.continues);
        (
          if format.continues {
            0.0
          } else {
            format.padding.0.max(0.0)
          },
          if ends { format.padding.1.max(0.0) } else { 0.0 },
        )
      });
      if let Some(format) = &format {
        if !format.continues {
          (run_fill, run_bar, run_edge) = (None, None, None);
        }
        // Under what the paragraph itself draws: its marks' fills and lines come after these.
        let part = |x: f32, width: f32, color, radius| super::InputFragment {
          x,
          y: top,
          width,
          height: 0.0,
          color,
          radius,
          token: None,
          edge: None,
          check: false,
          line: None,
          flat: format.fill_flat,
          text: false,
          row: first_row,
        };
        match format.fill {
          Some((color, radius)) if run_fill.is_none() => {
            run_fill = Some(output.fragments.len());
            fills.push((output.fragments.len(), before, after));
            output.fragments.push(part(-indent, 0.0, color, radius));
          }
          Some(_) => {}
          None => run_fill = None,
        }
        match format.marker {
          ParagraphMark::Bar { width, color } if run_bar.is_none() => {
            run_bar = Some(output.fragments.len());
            output.fragments.push(super::InputFragment {
              flat: (false, false),
              ..part(-indent, width, color, 0.0)
            });
          }
          ParagraphMark::Bar { .. } => {}
          _ => run_bar = None,
        }
      }
      // The band that names the run, at its top inside its fill, over the room it keeps above its text.
      if let Some(band) = format
        .as_ref()
        .filter(|format| !format.continues)
        .and_then(|format| format.header.as_ref())
      {
        let band_top = output.size.height;
        if let Some(rule) = self.append_band(output, band, -indent, first_row) {
          fills.extend(rule.into_iter().map(|rule| (rule, before, after)));
        }
        // The band is an element's: the input places its child node over the room.
        if let Some(child) = format.as_ref().and_then(|format| format.header_slot) {
          slots.push((output.slots.len(), before, after));
          output.slots.push(InputSlot {
            child,
            x: -indent,
            y: band_top,
            width: 0.0,
            height: band.height.max(0.0),
            row: first_row,
          });
        }
      }
      // The run's edge, over its band: an empty box with an edge, in the fill's corners, which grows with the run.
      if let Some(format) = &format {
        match format.edge {
          Some(edge) if run_edge.is_none() => {
            let radius = format.fill.map_or(0.0, |(_, radius)| radius);
            run_edge = Some(output.fragments.len());
            fills.push((output.fragments.len(), before, after));
            output.fragments.push(super::InputFragment {
              x: -indent,
              y: top,
              width: 0.0,
              height: 0.0,
              color: crate::node::color::Color::new(0, 0, 0, 0),
              radius,
              token: None,
              edge: Some(edge),
              check: false,
              line: None,
              flat: (false, false),
              text: false,
              row: first_row,
            });
          }
          Some(_) => {}
          None => run_edge = None,
        }
      }
      output.size.height += padding_top;
      output.append_piece(&piece, range.start, before + indent);
      output.size.width = output.size.width.max(piece.size.width + before + indent + after);
      output.size.height += padding_bottom;
      // The line under the paragraph, across its room.
      if let Some((thickness, color)) = format
        .as_ref()
        .and_then(|format| format.rule_under)
        .filter(|(thickness, _)| *thickness > 0.0)
      {
        fills.push((output.fragments.len(), before, after));
        output.fragments.push(super::InputFragment {
          x: -indent,
          y: output.size.height - thickness,
          width: 0.0,
          height: thickness,
          color,
          radius: 0.0,
          token: None,
          edge: None,
          check: false,
          line: None,
          flat: (false, false),
          text: false,
          row: first_row,
        });
      }
      // The room under the run for an element, inside its fill: the input places its child node there.
      if let Some((height, child)) = format.as_ref().and_then(|format| format.footer) {
        let height = height.max(0.0);
        slots.push((output.slots.len(), before, after));
        output.slots.push(InputSlot {
          child,
          x: -indent,
          y: output.size.height,
          width: 0.0,
          height,
          row: first_row,
        });
        output.size.height += height;
      }
      for grown in [run_fill, run_bar, run_edge].into_iter().flatten() {
        output.fragments[grown].height = output.size.height - output.fragments[grown].y;
      }
      if let Some(format) = &format {
        if let Some(rule) = self.append_marker(output, format, first_row) {
          fills.push((rule, before, after));
        }
      }
      let ending = ending.as_str().len();
      if ending > 0 {
        output.append_ending(range.end..range.end + ending);
      }
    }
    output.close_frames(&mut open, 0);
    if formatted {
      // The rows an input counts its height in are of its own type, whatever its headings are.
      let base = &output.config.base;
      output.line_height = (base.font_size * base.line_height).max(1.0);
      let width = output.size.width.max(output.config.min_width).min(output.config.width);
      for (fill, before, after) in fills {
        output.fragments[fill].width = (width - before - after).max(0.0);
      }
      for (slot, before, after) in slots {
        output.slots[slot].width = (width - before - after).max(0.0);
      }
      for (object, before, after) in stretched {
        if let Some(object) = output.objects.get_mut(object) {
          object.width = object.width.max(width - before - after);
        }
      }
    }
  }

  /// Draws the band that names a run at the bottom of what is laid out, and makes room for it: its fill and the
  /// line under it, which are made as wide as the input once that is known (their indices are given back), and its
  /// name, `padding_x` from the start of the run's fill, in the middle of its height.
  fn append_band(
    &mut self,
    output: &mut DecoratedInputLayout,
    band: &super::ParagraphBand,
    start: f32,
    first_row: usize,
  ) -> Option<Vec<usize>> {
    let top = output.size.height;
    let height = band.height.max(0.0);
    let rect = |y: f32, height: f32, color| super::InputFragment {
      x: start,
      y,
      width: 0.0,
      height,
      color,
      radius: 0.0,
      token: None,
      edge: None,
      check: false,
      line: None,
      flat: (false, false),
      text: false,
      row: first_row,
    };
    let mut fills = Vec::new();
    if let Some(color) = band.fill {
      fills.push(output.fragments.len());
      output.fragments.push(rect(top, height, color));
    }
    if let Some((thickness, color)) = band.line.filter(|(thickness, _)| *thickness > 0.0) {
      fills.push(output.fragments.len());
      output.fragments.push(rect(top + height - thickness, thickness, color));
    }
    // A band with no name keeps its room and draws no text: an element stands in it.
    if band.text.is_empty() {
      output.size.height += height;
      return (!fills.is_empty()).then_some(fills);
    }
    let one_row = |source: Arc<str>, base: &crate::layout::text_style::TextStyle| InputConfig {
      source,
      base: base.clone(),
      styles: Vec::new(),
      width: f32::MAX,
      min_width: 0.0,
      wrap: false,
      paragraphs: Vec::new(),
      exact_rows: true,
      mirrored: false,
    };
    // The name stands in the middle of the band's height, inside the room the band keeps over and under it.
    let (inner_top, inner) = (
      top + band.padding_y.0.max(0.0),
      (height - band.padding_y.0.max(0.0) - band.padding_y.1.max(0.0)).max(0.0),
    );
    let mut left = start + band.padding_x;
    if let Some((style, glyph, gap)) = &band.icon {
      let piece = self.paragraph_piece(one_row(glyph.to_string().into(), style));
      let offset = inner_top + (inner - piece.size.height) * 0.5;
      output.glyphs.extend(piece.glyphs.iter().map(|glyph| {
        let mut layout = glyph.glyph.clone();
        layout.x += left;
        super::InputGlyph {
          glyph: layout,
          baseline: glyph.baseline + offset,
          row: first_row,
          color: glyph.color,
          shadow: glyph.shadow,
          label: true,
        }
      }));
      left += style.font_size + gap.max(0.0);
    }
    let piece = self.paragraph_piece(one_row(band.text.clone(), &band.style));
    let offset = inner_top + (inner - band.style.font_size * band.style.line_height) * 0.5;
    let named = output.glyphs.len();
    output.glyphs.extend(piece.glyphs.iter().map(|glyph| {
      let mut layout = glyph.glyph.clone();
      layout.x += left;
      super::InputGlyph {
        glyph: layout,
        baseline: glyph.baseline + offset,
        row: first_row,
        color: glyph.color,
        shadow: glyph.shadow,
        label: true,
      }
    }));
    output.labels.push(super::InputLabel {
      text: band.text.clone(),
      style: band.style.clone(),
      glyphs: named..output.glyphs.len(),
      row: first_row,
      dot: None,
    });
    output.size.height += height;
    (!fills.is_empty()).then_some(fills)
  }

  /// Draws what stands before the text of a paragraph whose first row is the row `first_row`: a dot as a fill, a
  /// number as glyphs, a box as a fill with an edge and its icon as a glyph. They are placed from the start of the
  /// paragraph's text, which the alignment then moves with the row. A divider's line is a fill too, which is made
  /// as wide as the input once that is known: its index is given back.
  fn append_marker(
    &mut self,
    output: &mut DecoratedInputLayout,
    format: &ParagraphFormat,
    first_row: usize,
  ) -> Option<usize> {
    let (row_y, row_height) = output.row_box(first_row)?;
    let rect = |x: f32, y: f32, width: f32, height: f32, color, radius| super::InputFragment {
      x,
      y,
      width,
      height,
      color,
      radius,
      token: None,
      edge: None,
      check: false,
      line: None,
      flat: (false, false),
      text: false,
      row: first_row,
    };
    match &format.marker {
      ParagraphMark::None | ParagraphMark::Bar { .. } => {}
      ParagraphMark::Dot { size, gap, color } => {
        // A dot is read as the `-` its item is copied with.
        output.labels.push(super::InputLabel {
          text: "-".into(),
          style: format.base.clone(),
          glyphs: 0..0,
          row: first_row,
          dot: Some(output.fragments.len()),
        });
        output.fragments.push(rect(
          -(gap + size),
          row_y + (row_height - size) * 0.5,
          *size,
          *size,
          *color,
          size * 0.5,
        ));
      }
      ParagraphMark::Text { text, gap, color } => {
        let mut base = format.marker_text.clone().unwrap_or_else(|| format.base.clone());
        base.color = *color;
        let piece = self.paragraph_piece(InputConfig {
          source: text.clone(),
          base,
          styles: Vec::new(),
          width: f32::MAX,
          min_width: 0.0,
          wrap: true,
          paragraphs: Vec::new(),
          exact_rows: true,
          mirrored: false,
        });
        let start = -(gap + piece.size.width);
        // A marker in a type of its own stands on the baseline of the paragraph's first row.
        let shift = match format.marker_text {
          Some(_) => {
            let own = piece.glyphs.first().map(|glyph| glyph.baseline);
            let row = output
              .glyphs
              .iter()
              .rev()
              .take_while(|glyph| glyph.row >= first_row)
              .find(|glyph| glyph.row == first_row)
              .map(|glyph| glyph.baseline - row_y);
            match (own, row) {
              (Some(own), Some(row)) => row - own,
              _ => 0.0,
            }
          }
          None => 0.0,
        };
        let marked = output.glyphs.len();
        output.glyphs.extend(piece.glyphs.iter().map(|glyph| {
          let mut layout = glyph.glyph.clone();
          layout.x += start;
          super::InputGlyph {
            glyph: layout,
            baseline: glyph.baseline + row_y + shift,
            row: first_row,
            color: glyph.color,
            shadow: glyph.shadow,
            label: true,
          }
        }));
        output.labels.push(super::InputLabel {
          text: text.clone(),
          style: piece.config.base.clone(),
          glyphs: marked..output.glyphs.len(),
          row: first_row,
          dot: None,
        });
      }
      ParagraphMark::Check {
        size,
        gap,
        radius,
        edge,
        checked,
      } => {
        let (x, y) = (-(gap + size), row_y + (row_height - size) * 0.5);
        // The node over the box, where the paragraph has one.
        if let Some(child) = format.marker_child {
          output.slots.push(InputSlot {
            child,
            x,
            y,
            width: *size,
            height: *size,
            row: first_row,
          });
        }
        let fill = checked
          .as_ref()
          .map_or(crate::node::color::Color::new(0, 0, 0, 0), |(fill, _)| *fill);
        output.fragments.push(super::InputFragment {
          edge: (edge.0 > 0.0).then_some(*edge),
          check: true,
          line: None,
          flat: (false, false),
          ..rect(x, y, *size, *size, fill, *radius)
        });
        if let Some((_, Some((style, glyph)))) = checked {
          let piece = self.paragraph_piece(InputConfig {
            source: glyph.to_string().into(),
            base: style.clone(),
            styles: Vec::new(),
            width: f32::MAX,
            min_width: 0.0,
            wrap: false,
            paragraphs: Vec::new(),
            exact_rows: true,
            mirrored: false,
          });
          let (left, top) = (
            x + (size - piece.size.width) * 0.5,
            y + (size - piece.size.height) * 0.5,
          );
          output.glyphs.extend(piece.glyphs.iter().map(|glyph| {
            let mut layout = glyph.glyph.clone();
            layout.x += left;
            super::InputGlyph {
              glyph: layout,
              baseline: glyph.baseline + top,
              row: first_row,
              color: glyph.color,
              shadow: glyph.shadow,
              label: true,
            }
          }));
        }
      }
      ParagraphMark::Rule { thickness, color } => {
        let indent = format.indent.max(0.0);
        output.fragments.push(rect(
          -indent,
          row_y + (row_height - thickness) * 0.5,
          0.0,
          *thickness,
          *color,
          0.0,
        ));
        return Some(output.fragments.len() - 1);
      }
    }
    None
  }

  /// Lays out the row of a table that starts with the paragraph `first`: its cells beside each other, each in
  /// its column, the text of each laid out as a paragraph is in the width of its cell and placed in the middle of
  /// the row's height; under them the fill of the row, over them the lines between the cells and under the row,
  /// and with the table's last row its edge. `table` is where the table starts and how wide its columns are,
  /// which its first row says. Gives back how many paragraphs the row took.
  fn append_table_row(
    &mut self,
    output: &mut DecoratedInputLayout,
    paragraphs: &[(std::ops::Range<usize>, cosmic_text::LineEnding)],
    first: usize,
    table: &mut (f32, f32),
    (start, room, end): (f32, f32, f32),
  ) -> usize {
    let formats: Vec<ParagraphFormat> = {
      let all = &output.config.paragraphs;
      let columns = all[first].cell.as_ref().map_or(1, |cell| cell.columns.max(1));
      let mut end = first + 1;
      while end - first < columns
        && end < paragraphs.len()
        && all
          .get(end)
          .and_then(|format| format.cell.as_ref())
          .is_some_and(|cell| cell.column == end - first)
      {
        end += 1;
      }
      all[first..end].to_vec()
    };
    let Some(look) = formats[0].cell.clone() else {
      return 1;
    };
    let columns = look.columns.max(formats.len());
    let source = output.config.source.clone();
    let bounded = output.config.width.is_finite() && output.config.width < f32::MAX;
    let room = if bounded { room } else { f32::MAX };
    let padding = (look.padding.0.max(0.0), look.padding.1.max(0.0));
    let shape = |engine: &mut Self, output: &DecoratedInputLayout, at: usize, format: &ParagraphFormat, width: f32| {
      let range = paragraphs[at].0.clone();
      let styles = &output.config.styles;
      let from = styles.partition_point(|style| style.range.end <= range.start);
      engine.paragraph_piece(InputConfig {
        source: source[range.clone()].into(),
        base: format.base.clone(),
        styles: local_styles(&styles[from..], range),
        width,
        min_width: 0.0,
        wrap: true,
        paragraphs: Vec::new(),
        exact_rows: true,
        mirrored: false,
      })
    };
    if look.first_row {
      let column = if bounded {
        (room / columns as f32).max(look.min_width)
      } else {
        // An input as wide as its text: the columns are as wide as the widest cell of the table.
        let all = output.config.paragraphs.clone();
        let mut widest = 0.0_f32;
        let mut at = first;
        while let Some(format) = all
          .get(at)
          .filter(|format| format.cell.is_some() && at < paragraphs.len())
        {
          if at > first
            && format
              .cell
              .as_ref()
              .is_some_and(|cell| cell.first_row && cell.column == 0)
          {
            break;
          }
          widest = widest.max(shape(self, output, at, format, f32::MAX).size.width);
          at += 1;
        }
        (widest + 2.0 * padding.0).max(look.min_width)
      };
      *table = (output.size.height, column.max(1.0));
    }
    let (table_top, column) = *table;
    let inner = (column - 2.0 * padding.0).max(0.0);
    let pieces: Vec<_> = formats
      .iter()
      .enumerate()
      .map(|(at, format)| shape(self, output, first + at, format, if bounded { inner } else { f32::MAX }))
      .collect();
    let top = output.size.height;
    let height = pieces.iter().map(|piece| piece.size.height).fold(0.0_f32, f32::max) + 2.0 * padding.1;
    let width = column * columns as f32;
    let rect = |x: f32, y: f32, width: f32, height: f32, color| super::InputFragment {
      x,
      y,
      width,
      height,
      color,
      radius: 0.0,
      token: None,
      edge: None,
      check: false,
      line: None,
      flat: (false, false),
      text: false,
      row: NO_ROW,
    };
    if let Some(fill) = look.fill {
      output.fragments.push(super::InputFragment {
        radius: look.radius.max(0.0),
        flat: (!look.first_row, !look.last_row),
        ..rect(start, top, width, height, fill)
      });
    }
    for (at, (format, piece)) in formats.iter().zip(&pieces).enumerate() {
      let (range, ending) = paragraphs[first + at].clone();
      let align = format.cell.as_ref().map_or(look.align, |cell| cell.align);
      let (left, rows) = (start + column * at as f32, output.rows.len());
      let piece_top = top + (height - piece.size.height) * 0.5;
      output.append_piece_at(piece, range.start, left + padding.0, piece_top);
      let last = output.rows.len().saturating_sub(1);
      for (index, row) in output.rows.iter_mut().enumerate().skip(rows) {
        row.room = Some((inner, align));
        row.reach = Some([
          left,
          left + column,
          if index == rows { top } else { row.y },
          if index == last {
            top + height
          } else {
            row.y + row.height
          },
        ]);
      }
      output.cells.push(InputCell {
        range: range.clone(),
        x: left,
        y: top,
        width: column,
        height,
      });
      let ending = ending.as_str().len();
      if ending > 0 {
        output.append_ending(range.end..range.end + ending);
      }
    }
    if let Some((thickness, color)) = look.line.filter(|(thickness, _)| *thickness > 0.0) {
      for at in 1..columns {
        output.fragments.push(rect(
          start + column * at as f32 - thickness,
          top,
          thickness,
          height,
          color,
        ));
      }
      if !look.last_row {
        output
          .fragments
          .push(rect(start, top + height - thickness, width, thickness, color));
      }
    }
    output.size.height = top + height;
    output.size.width = output.size.width.max(start + width + end);
    if look.last_row
      && let Some(edge) = look.line.filter(|(thickness, _)| *thickness > 0.0)
    {
      output.fragments.push(super::InputFragment {
        radius: look.radius.max(0.0),
        edge: Some(edge),
        ..rect(
          start,
          table_top,
          width,
          top + height - table_top,
          crate::node::color::Color::new(0, 0, 0, 0),
        )
      });
    }
    formats.len()
  }

  fn paragraph_piece(&mut self, config: InputConfig) -> Arc<DecoratedInputLayout> {
    let key = piece_key(&config);
    if let Some(piece) = self.input_cache.paragraphs.find(key, &config) {
      return piece;
    }
    let mut piece = DecoratedInputLayout::empty(config, self.input_cache.revision);
    self.shape_rows(&mut piece);
    let piece = Arc::new(piece);
    self.input_cache.paragraphs.insert(key, piece.clone());
    piece
  }
}

/// A box that is open round the paragraphs being laid out: what it draws, which grows with it, and the room it
/// keeps under its last paragraph.
struct OpenFrame {
  id: usize,
  /// Its fill, its bar and its edge, among the layout's fragments.
  parts: [Option<usize>; 3],
  padding: f32,
}

impl DecoratedInputLayout {
  fn rows_len(&self) -> usize {
    self.rows.len()
  }

  /// Ends the boxes of `open` past the first `kept`, the innermost first: each keeps its room under what it
  /// held, and what it draws is as high as it.
  fn close_frames(&mut self, open: &mut Vec<OpenFrame>, kept: usize) {
    while open.len() > kept {
      let Some(frame) = open.pop() else {
        break;
      };
      self.size.height += frame.padding;
      for part in frame.parts.into_iter().flatten() {
        self.fragments[part].height = self.size.height - self.fragments[part].y;
      }
    }
  }

  /// The top and the height of a row.
  fn row_box(&self, row: usize) -> Option<(f32, f32)> {
    self.rows.get(row).map(|row| (row.y, row.height))
  }

  /// Places a paragraph laid out on its own below the rows so far, its
  /// source starting at byte `offset`, its rows kept `indent` from the start.
  fn append_piece(&mut self, piece: &Self, offset: usize, indent: f32) {
    self.append_piece_at(piece, offset, indent, self.size.height);
    self.size.width = self.size.width.max(piece.size.width + indent);
    self.size.height += piece.size.height;
  }

  /// Places a paragraph laid out on its own with its top at `top`, its source starting at byte `offset`, its
  /// rows kept `indent` from the start. The layout is no higher or wider for it: what places it says so.
  fn append_piece_at(&mut self, piece: &Self, offset: usize, indent: f32, top: f32) {
    let first_row = self.rows.len();
    self.glyphs.extend(piece.glyphs.iter().map(|glyph| {
      let mut layout = glyph.glyph.clone();
      layout.start += offset;
      layout.end += offset;
      super::InputGlyph {
        glyph: layout,
        baseline: glyph.baseline + top,
        row: glyph.row + first_row,
        color: glyph.color,
        shadow: glyph.shadow,
        label: glyph.label,
      }
    }));
    self
      .fragments
      .extend(piece.fragments.iter().map(|part| super::InputFragment {
        y: part.y + top,
        row: part.row + first_row,
        ..*part
      }));
    self.carets.extend(piece.carets.iter().map(|caret| super::InputCaret {
      byte: caret.byte + offset,
      y: caret.y + top,
      row: caret.row + first_row,
      ..*caret
    }));
    self
      .objects
      .extend(piece.objects.iter().map(|object| super::InputObjectBox {
        byte: object.byte + offset,
        y: object.y + top,
        row: object.row + first_row,
        ..*object
      }));
    self
      .intervals
      .extend(piece.intervals.iter().map(|part| super::ClusterInterval {
        range: part.range.start + offset..part.range.end + offset,
        x: part.x,
        right: part.right,
        y: part.y + top,
        row: part.row + first_row,
        body: part.body,
      }));
    self.rows.extend(piece.rows.iter().map(|row| super::InputRow {
      range: row.range.start + offset..row.range.end + offset,
      ending: None,
      y: row.y + top,
      indent,
      ..*row
    }));
    self.line_height = self.line_height.max(piece.line_height);
  }
}

/// The styles over `range`, clipped to it and counted from its start.
fn local_styles(styles: &[TokenStyle], range: std::ops::Range<usize>) -> Vec<TokenStyle> {
  styles
    .iter()
    .take_while(|style| style.range.start < range.end)
    .filter_map(|style| {
      let start = style.range.start.max(range.start);
      let end = style.range.end.min(range.end);
      (start < end).then(|| TokenStyle {
        range: start - range.start..end - range.start,
        ..style.clone()
      })
    })
    .collect()
}

/// A hash of what a paragraph's layout depends on besides its styles' looks,
/// which the cache compares in full.
fn piece_key(config: &InputConfig) -> u64 {
  let mut hasher = DefaultHasher::new();
  config.source.hash(&mut hasher);
  config.width.to_bits().hash(&mut hasher);
  for style in &config.styles {
    style.range.hash(&mut hasher);
  }
  hasher.finish()
}
