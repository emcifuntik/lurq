use std::mem::size_of;

use cosmic_text::LayoutLine;

use super::{
  rows::{padding::Padding, row_extent},
  *,
};
impl DecoratedInputLayout {
  pub(super) fn append_empty_row(&mut self, start: usize, end: usize) {
    let height = (self.config.base.font_size * self.config.base.line_height).max(1.0);
    let x = self.alignment_offset(0.0);
    let row = self.rows.len();
    self.carets.push(InputCaret {
      byte: start,
      x,
      y: self.size.height,
      height,
      font_size: self.config.base.font_size,
      row,
    });
    if start != end {
      self.carets.push(InputCaret {
        byte: end,
        x,
        y: self.size.height,
        height,
        font_size: self.config.base.font_size,
        row,
      });
    }
    self.rows.push(InputRow {
      range: start..end,
      ending: None,
      y: self.size.height,
      height,
      band_top: 0.0,
      band_height: self.config.base.font_size,
      left: x,
      width: 0.0,
      rtl: false,
      indent: 0.0,
      room: None,
      reach: None,
    });
    self.size.height += height;
    self.line_height = self.line_height.max(height);
  }

  /// A paragraph that takes no room and draws nothing, from the byte `start` to the byte `end`: a row of no
  /// height where the layout has come to, which the carets of its ends stand on. A line of a block past its fold.
  pub(super) fn append_hidden_row(&mut self, start: usize, end: usize) {
    let (row, y) = (self.rows.len(), self.size.height);
    let caret = |byte| InputCaret {
      byte,
      x: 0.0,
      y,
      height: 0.0,
      font_size: self.config.base.font_size,
      row,
    };
    let ends = [caret(start), caret(end)];
    self
      .carets
      .extend(ends.into_iter().take(if start == end { 1 } else { 2 }));
    self.rows.push(InputRow {
      range: start..end,
      ending: None,
      y,
      height: 0.0,
      band_top: 0.0,
      band_height: 0.0,
      left: 0.0,
      width: 0.0,
      rtl: false,
      indent: 0.0,
      room: None,
      reach: None,
    });
  }

  pub(super) fn append_row(
    &mut self,
    row: LayoutLine,
    styles: &[usize],
    metrics: &[(f32, f32)],
    padding: &Padding,
    offset: usize,
    coverage: Range<usize>,
    rtl: bool,
  ) {
    let line = row
      .line_height_opt
      .unwrap_or(self.config.base.font_size * self.config.base.line_height);
    // The line of the row's text: what the row is as high as where it holds no box.
    let line = if self.config.exact_rows {
      line.max(1.0)
    } else {
      line.max(row.max_ascent + row.max_descent).max(1.0)
    };
    let text_top = (line - row.max_ascent - row.max_descent) * 0.5;
    // A box stands on the baseline, and the text keeps its line at the foot of the row: the row grows upward
    // by what its tallest box rises over that line.
    let tallest = row
      .glyphs
      .iter()
      .filter_map(|glyph| self.config.object_size(styles[glyph.metadata].checked_sub(1)?))
      .map(|(_, height)| height)
      .fold(0.0_f32, f32::max);
    // A row of a block alone is as high as the block: it stands on the row's foot, with no line of text under it.
    let block = !row.glyphs.is_empty()
      && row.glyphs.iter().all(|glyph| {
        styles[glyph.metadata]
          .checked_sub(1)
          .and_then(|token| self.config.styles.get(token))
          .is_some_and(|token| token.chip.block)
      });
    let (lift, height) = if block && tallest > 0.0 {
      (tallest - (text_top + row.max_ascent), tallest)
    } else {
      let lift = (tallest - (text_top + row.max_ascent)).max(0.0);
      (lift, line + lift)
    };
    let top = self.size.height;
    let band_top = lift + text_top;
    let baseline = top + band_top + row.max_ascent;
    let (left, right) = row_extent(&row.glyphs);
    let width = (right - left).max(0.0);
    let shift = 0.0;
    // The caret beside a box is as high as the text's line, not as the box.
    let caret_box = if block && tallest > 0.0 {
      (top + (tallest - line).max(0.0), line.min(tallest))
    } else {
      (top + lift, line)
    };
    self.append_clusters(
      &row,
      styles,
      metrics,
      padding,
      offset,
      (top, caret_box),
      baseline,
      shift,
    );
    self.ensure_row_boundaries(offset, coverage.clone(), caret_box.0, caret_box.1, shift);
    for mut glyph in row.glyphs {
      let style = styles[glyph.metadata];
      // A box draws nothing of the character it stands for.
      if style > 0 && self.config.styles[style - 1].chip.object.is_some() {
        continue;
      }
      let text = if style == 0 {
        &self.config.base
      } else {
        &self.config.styles[style - 1].text
      };
      let source = &self.config.source[offset + glyph.start..offset + glyph.end];
      // Whitespace/control glyphs retain source geometry but paint no ink.
      if source.chars().all(|ch| {
        ch.is_whitespace()
          || ch.is_control()
          || matches!(ch, '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{2066}'..='\u{2069}')
      }) {
        continue;
      }
      glyph.x += shift;
      glyph.start += offset;
      glyph.end += offset;
      self.glyphs.push(InputGlyph {
        glyph,
        // A type raised over its line (a footnote's number) is drawn that much above the row's baseline.
        baseline: baseline - text.baseline_shift,
        row: self.rows.len(),
        color: text.color,
        shadow: text.shadow,
        label: false,
      });
    }
    self.rows.push(InputRow {
      range: offset + coverage.start..offset + coverage.end,
      ending: None,
      y: top,
      height,
      band_top,
      band_height: row.max_ascent + row.max_descent,
      left,
      width,
      rtl,
      indent: 0.0,
      room: None,
      reach: None,
    });
    self.size.width = self.size.width.max(width);
    self.size.height += height;
    self.line_height = self.line_height.max(height);
  }

  fn append_clusters(
    &mut self,
    row: &LayoutLine,
    styles: &[usize],
    metrics: &[(f32, f32)],
    padding: &Padding,
    offset: usize,
    (top, (caret_top, caret_height)): (f32, (f32, f32)),
    baseline: f32,
    shift: f32,
  ) {
    let visual = row_clusters(&row.glyphs, metrics);
    let mut fragment: Option<(usize, f32, f32, f32, f32)> = None;
    for RowCluster {
      range,
      glyph,
      left,
      right,
      band,
    } in visual
    {
      let token = styles[glyph.metadata].checked_sub(1);
      let (left_pad, right_pad) = padding.edges.get(&range).copied().unwrap_or((0.0, 0.0));
      // The part of the room at an end of a box that is outside its fill.
      let (margin_left, margin_right) = token.map_or((0.0, 0.0), |token| {
        let margin = self.config.styles[token].chip.margin;
        (
          if left_pad > 0.0 { margin.0.min(left_pad) } else { 0.0 },
          if right_pad > 0.0 { margin.1.min(right_pad) } else { 0.0 },
        )
      });
      // The caret at an end of a token stands where its text ends, inside its padding: what is typed there is
      // the token's. An atomic token takes no caret in: the caret at its end is past its fill, clear of the room
      // it keeps there for its icon.
      let (left_pad, right_pad) = if token.is_some_and(|token| self.config.styles[token].chip.atomic) {
        (0.0, 0.0)
      } else {
        (left_pad, right_pad)
      };
      let body_left = left + left_pad + shift;
      let body_right = right - right_pad + shift;
      let (start, end) = if glyph.level.is_rtl() {
        (body_right, body_left)
      } else {
        (body_left, body_right)
      };
      for (byte, x) in [(range.0 + offset, start), (range.1 + offset, end)] {
        self.carets.push(InputCaret {
          byte,
          x,
          y: caret_top,
          height: caret_height,
          font_size: glyph.font_size,
          row: self.rows.len(),
        });
      }
      if let Some((_, height)) = token.and_then(|token| self.config.object_size(token)) {
        self.objects.push(InputObjectBox {
          byte: range.0 + offset,
          x: left + shift,
          y: baseline - height,
          width: (right - left).max(0.0),
          height,
          row: self.rows.len(),
        });
      }
      self.intervals.push(ClusterInterval {
        range: range.0 + offset..range.1 + offset,
        x: left + shift,
        right: right + shift,
        y: top,
        row: self.rows.len(),
        body: (body_left.min(body_right), body_left.max(body_right)),
      });
      if fragment.as_ref().map(|part| part.0) != token
        && let Some(part) = fragment.take()
      {
        self.push_fragment(part, baseline);
      }
      if let Some(token) = token {
        let (ascent, descent) = band;
        let (fill_left, fill_right) = (left + shift + margin_left, right + shift - margin_right);
        fragment = Some(fragment.map_or((token, fill_left, fill_right, ascent, descent), |old| {
          (
            token,
            old.1.min(fill_left),
            old.2.max(fill_right),
            old.3.max(ascent),
            old.4.max(descent),
          )
        }));
      }
    }
    if let Some(part) = fragment {
      self.push_fragment(part, baseline);
    }
  }

  pub(super) fn append_ending(&mut self, ending: Range<usize>) {
    let row = self.rows.len() - 1;
    // The row's carets are the last ones: found from the end, so that a long text is not read through for each
    // of its paragraphs.
    let edge = self
      .carets
      .iter()
      .rev()
      .take_while(|caret| caret.row >= row)
      .filter(|caret| caret.row == row && caret.byte == ending.start)
      .last()
      .copied()
      .expect("every completed row has its raw content-end caret");
    // Ending interiors have no independent ink. They retain their raw byte
    // endpoint at the last shaped row's logical edge, even after soft wraps.
    for byte in ending.start + 1..ending.end {
      self.carets.push(InputCaret { byte, ..edge });
    }
    // The row's own top, which is not the caret's where a box made the row higher than its line.
    self.intervals.push(ClusterInterval {
      range: ending.clone(),
      x: edge.x,
      right: edge.x,
      y: self.rows[row].y,
      row,
      body: (edge.x, edge.x),
    });
    self.rows[row].ending = Some(ending);
  }

  fn push_fragment(&mut self, (token, left, right, ascent, descent): (usize, f32, f32, f32, f32), baseline: f32) {
    let width = (right - left).max(0.0);
    let style = &self.config.styles[token];
    let (font_size, line_height, color, lines) = (
      style.text.font_size,
      style.text.line_height,
      style.text.color,
      style.lines,
    );
    if let Some((fill, radius)) = style.fill {
      let line = (font_size * line_height).max(ascent + descent);
      let (height, border) = (style.chip.height.unwrap_or(line), style.chip.border);
      // A fill of its own height is centred where the line's would be.
      let y = baseline - ascent - (line - ascent - descent) * 0.5 + (line - height) * 0.5;
      self.push_rect(left, y, width, height, fill, radius);
      if let Some(part) = self.fragments.last_mut() {
        part.token = Some((token, border));
      }
    }
    // The font's own line metrics are not at hand here; these are the usual
    // positions in ems, kept at least a pixel thick.
    let thickness = (font_size / 14.0).max(1.0);
    if lines.underline {
      let own = lines.under.unwrap_or_default();
      let usable = |value: Option<f32>| value.filter(|value| value.is_finite());
      let thick = usable(own.thickness).filter(|thick| *thick >= 0.0).unwrap_or(thickness);
      let under = usable(own.offset).unwrap_or(font_size * 0.08);
      self.push_rect(left, baseline + under, width, thick, own.color.unwrap_or(color), 0.0);
      if let Some(part) = self.fragments.last_mut() {
        part.line = Some((token, own.color.is_some()));
      }
    }
    if lines.strikethrough {
      self.push_rect(
        left,
        baseline - font_size * 0.28 - thickness * 0.5,
        width,
        thickness,
        color,
        0.0,
      );
    }
  }

  fn push_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color, radius: f32) {
    self.fragments.push(InputFragment {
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
      // What is pushed so is of the words: a token's fill, a line under or through them.
      text: true,
      row: self.rows.len(),
    });
  }

  fn ensure_row_boundaries(&mut self, offset: usize, coverage: Range<usize>, y: f32, height: f32, shift: f32) {
    for byte in [offset + coverage.start, offset + coverage.end] {
      if self
        .carets
        .iter()
        .rev()
        .take_while(|caret| caret.row == self.rows.len())
        .any(|caret| caret.byte == byte)
      {
        continue;
      }
      let nearest = self
        .carets
        .iter()
        .rev()
        .take_while(|caret| caret.row == self.rows.len())
        .min_by_key(|caret| caret.byte.abs_diff(byte))
        .copied();
      self.carets.push(nearest.map_or(
        InputCaret {
          byte,
          x: shift,
          y,
          height,
          font_size: self.config.base.font_size,
          row: self.rows.len(),
        },
        |caret| InputCaret { byte, ..caret },
      ));
    }
  }

  fn alignment_offset(&self, used: f32) -> f32 {
    if !self.config.width.is_finite() || self.config.width >= f32::MAX {
      return 0.0;
    }
    let available = (self.config.width - used).max(0.0);
    match self.config.base.text_align {
      TextAlign::Left | TextAlign::Start | TextAlign::Justified => 0.0,
      TextAlign::Center => available * 0.5,
      TextAlign::Right | TextAlign::End => available,
    }
  }

  pub(super) fn finish_carets(&mut self) {
    if self.carets.is_empty() {
      self.append_empty_row(0, self.config.source.len());
    }
  }

  pub(crate) fn positions(&self) -> CaretPositions {
    self
      .carets
      .iter()
      .map(|caret| CaretPosition {
        index: caret.byte,
        x: caret.x,
        y: caret.y,
      })
      .collect::<Vec<_>>()
      .into()
  }

  pub(crate) fn same_geometry(&self, other: &Self) -> bool {
    self.revision == other.revision && self.config == other.config
  }
  pub(crate) fn default_caret(&self, byte: usize) -> usize {
    let row = self
      .rows
      .iter()
      .position(|row| row.ending.as_ref().is_some_and(|ending| ending.contains(&byte)))
      .or_else(|| {
        self
          .rows
          .iter()
          .position(|row| byte >= row.range.start && byte <= row.range.end)
      })
      .unwrap_or(self.rows.len() - 1);
    self
      .carets
      .iter()
      .enumerate()
      .filter(|(_, caret)| caret.row == row)
      .min_by_key(|(_, caret)| caret.byte.abs_diff(byte))
      .map_or(0, |(index, _)| index)
  }
  /// The row a point is in. The rows of a text with no table in it stand one under another, and the point is in
  /// the last that starts over it; a row of a cell reaches as far as its cell's box, and the point is in the row
  /// it is nearest to, under or over first and then beside: of rows as near, the last.
  fn row_at(&self, x: f32, y: f32) -> usize {
    if self.cells.is_empty() {
      let bottom = self.rows.last().map_or(0.0, |row| row.y + row.height);
      return self
        .rows
        .partition_point(|row| row.y <= y.min(bottom))
        .saturating_sub(1);
    }
    let mut nearest = (0, f32::INFINITY, f32::INFINITY);
    for (index, row) in self.rows.iter().enumerate() {
      let [left, right, top, bottom] =
        row
          .reach
          .unwrap_or([f32::NEG_INFINITY, f32::INFINITY, row.y, row.y + row.height]);
      let under = if y < top { top - y } else { (y - bottom).max(0.0) };
      let beside = if x < left { left - x } else { (x - right).max(0.0) };
      if under < nearest.1 || (under == nearest.1 && beside <= nearest.2) {
        nearest = (index, under, beside);
      }
    }
    nearest.0
  }

  /// The row whose top is `y`, or that `y` is in: of the rows that start at it or over it, the lowest, and of
  /// those the last. The rows of two cells of one row of a table stand beside each other, not in order.
  fn row_of(&self, y: f32) -> usize {
    if self.cells.is_empty() {
      return self.rows.partition_point(|row| row.y <= y + 0.01).saturating_sub(1);
    }
    let mut found = (0, f32::NEG_INFINITY);
    for (index, row) in self.rows.iter().enumerate() {
      if row.y <= y + 0.01 && row.y >= found.1 {
        found = (index, row.y);
      }
    }
    found.0
  }

  /// The boxes of the cells of the text's tables, in its order: what a test finds a cell by.
  #[doc(hidden)]
  pub fn cells(&self) -> &[InputCell] {
    &self.cells
  }

  pub(crate) fn hit(&self, x: f32, y: f32) -> usize {
    let row = self.row_at(x, y);
    self
      .carets
      .iter()
      .enumerate()
      .filter(|(_, caret)| caret.row == row)
      .min_by(|a, b| (a.1.x - x).abs().total_cmp(&(b.1.x - x).abs()))
      .map_or(0, |(index, _)| index)
  }
  /// The source range of the character cluster drawn under a point, if any.
  #[cfg(feature = "markdown")]
  pub(crate) fn cluster_at(&self, x: f32, y: f32) -> Option<Range<usize>> {
    let index = if self.cells.is_empty() {
      self.rows.iter().position(|row| row.y <= y && y < row.y + row.height)?
    } else {
      self.row_at(x, y)
    };
    let row = self
      .rows
      .get(index)
      .filter(|row| row.y <= y && y < row.y + row.height)?;
    self
      .intervals
      .iter()
      .find(|part| part.row == index && part.y == row.y && part.x <= x && x < part.right && !part.range.is_empty())
      .map(|part| part.range.clone())
  }

  pub(crate) fn vertical(&self, caret: usize, down: bool) -> usize {
    let position = self.carets[caret];
    if !self.cells.is_empty() {
      // Up and down stay in the column: to the nearest row over or under that the caret's place is in the
      // reach of, a row of the same cell first, then of the cell over or under it.
      let from = self.rows[position.row].y;
      let within = |row: &InputRow| {
        row
          .reach
          .is_none_or(|[left, right, ..]| position.x >= left && position.x <= right)
      };
      let next = self
        .rows
        .iter()
        .filter(|row| within(row) && if down { row.y > from + 0.01 } else { row.y < from - 0.01 })
        .map(|row| row.y)
        .min_by(|a, b| if down { a.total_cmp(b) } else { b.total_cmp(a) });
      return match next {
        Some(y) => self.hit(position.x, y),
        None => caret,
      };
    }
    let row = if down {
      (position.row + 1).min(self.rows.len() - 1)
    } else {
      position.row.saturating_sub(1)
    };
    self.hit(position.x, self.rows[row].y)
  }
  pub(crate) fn selection(&self, range: Range<usize>, scroll: (f32, f32)) -> Vec<TextSelectionRange> {
    // A box has no band of text to highlight: what is selected of it is shown over it, by what draws it.
    let mut selected: Vec<_> = self
      .intervals
      .iter()
      .filter(|part| part.range.start < range.end && part.range.end > range.start)
      .filter(|part| !self.objects.iter().any(|object| object.byte == part.range.start))
      .collect();
    selected.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let mut result: Vec<TextSelectionRange> = Vec::new();
    for part in selected {
      let x = part.x - scroll.0;
      let y = part.y - scroll.1;
      if let Some(previous) = result
        .last_mut()
        .filter(|previous| previous.y == y && x <= previous.x + previous.width + 0.01)
      {
        previous.width = previous.width.max(part.right - scroll.0 - previous.x);
      } else {
        result.push(TextSelectionRange {
          x,
          y,
          width: (part.right - part.x).max(1.0),
        });
      }
    }
    result
  }
  /// Where the glyphs of the bytes `range` are drawn, a rectangle a row and a run: as [`Self::selection`], but
  /// each cluster by its own glyphs and not by the room its style keeps beside them. What a paragraph set by
  /// this engine highlights and selects: the room of a box is no part of the words on either side of it.
  pub(crate) fn body_rows(&self, range: Range<usize>) -> Vec<TextSelectionRange> {
    let ink = self.row_ink();
    let mut covered: Vec<(f32, f32, f32)> = self
      .intervals
      .iter()
      .filter(|part| part.range.start < range.end && part.range.end > range.start)
      .filter_map(|part| {
        // Within the ink of its row: a space past the row's last glyph hangs there, and is not shown.
        let (low, high, _) = (*ink.get(part.row)?)?;
        let (left, right) = (part.body.0.max(low), part.body.1.min(high));
        (right > left).then_some((part.y, left, right))
      })
      .collect();
    covered.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut rows: Vec<TextSelectionRange> = Vec::new();
    for (y, left, right) in covered {
      match rows
        .last_mut()
        .filter(|row| row.y == y && left <= row.x + row.width + 0.01)
      {
        Some(row) => row.width = row.width.max(right - row.x),
        None => rows.push(TextSelectionRange {
          x: left,
          y,
          width: right - left,
        }),
      }
    }
    rows
  }

  /// Where the band of the text is in the row `y` is in, from `y` down, and how high it is. `y` is the top of
  /// a row, or of the line a caret stands in: in a row that a box made higher than its line the two differ, and
  /// the band is given from the one that was asked.
  pub(crate) fn selection_band(&self, y: f32) -> (f32, f32) {
    let row = &self.rows[self.row_of(y)];
    let inside = y - row.y;
    let top = if inside > 0.01 && inside < row.height {
      row.band_top - inside
    } else {
      row.band_top
    };
    (top, row.band_height)
  }
  /// The color the glyph of the byte `byte` of the text is drawn in, where a glyph is drawn for it: what a test
  /// reads a mark's or a link's color by.
  #[doc(hidden)]
  pub fn ink_at(&self, byte: usize) -> Option<Color> {
    self
      .glyphs
      .iter()
      .find(|glyph| {
        !glyph.label
          && glyph.glyph.start <= byte
          && byte < glyph.glyph.end
          && self
            .rows
            .get(glyph.row)
            .is_some_and(|row| row.range.start <= byte && byte < row.range.end)
      })
      .map(|glyph| glyph.color)
  }

  /// The text that was laid out: what a test finds a paragraph's words by.
  #[doc(hidden)]
  pub fn text(&self) -> &str {
    &self.config.source
  }

  /// The text that was laid out as runs of one style each, in its order: what a test reads the type and the
  /// color of a paragraph's words by, as it reads a rich text's spans. A run is of one paragraph, in the type of
  /// its paragraph where no mark gives it another; the line breaks between paragraphs are in no run.
  #[doc(hidden)]
  pub fn spans(&self) -> Vec<crate::layout::quad::RichTextSpan> {
    self.runs().into_iter().map(|(_, span)| span).collect()
  }

  /// The runs of [`Self::spans`], each with the bytes of the text it is.
  #[doc(hidden)]
  pub fn runs(&self) -> Vec<(Range<usize>, crate::layout::quad::RichTextSpan)> {
    let source = &self.config.source;
    let mut runs = Vec::new();
    // The paragraphs of the text, each with the type it is laid out in.
    let mut paragraphs = Vec::new();
    let mut from = 0;
    for (index, line) in source.split('\n').enumerate() {
      let base = self
        .config
        .paragraphs
        .get(index)
        .map_or(&self.config.base, |format| &format.base);
      paragraphs.push((from..from + line.len(), base));
      from += line.len() + 1;
    }
    let mut styles = self.config.styles.iter().peekable();
    for (paragraph, base) in paragraphs {
      let mut push = |range: Range<usize>, style: &crate::layout::text_style::TextStyle| {
        if let Some(text) = source.get(range.clone()).filter(|text| !text.is_empty()) {
          runs.push((
            range,
            crate::layout::quad::RichTextSpan {
              text: text.to_owned(),
              style: style.clone(),
            },
          ));
        }
      };
      let mut at = paragraph.start;
      while let Some(style) = styles.next_if(|style| style.range.start < paragraph.end) {
        let (start, end) = (style.range.start.max(at), style.range.end.min(paragraph.end));
        push(at..start, base);
        push(start..end, &style.text);
        at = at.max(end);
      }
      push(at..paragraph.end, base);
    }
    runs
  }

  /// The words the layout draws that its text does not hold (the number of an item of a list, the mark of a
  /// footnote, the name of a band, and `-` for the dot of a bulleted item), each with its type and where it is
  /// drawn: its left, its top, its width and its height. What a test reads a marker by.
  #[doc(hidden)]
  pub fn labels(&self) -> Vec<(String, crate::layout::text_style::TextStyle, [f32; 4])> {
    self
      .labels
      .iter()
      .map(|label| {
        // A dot is where its fill is.
        if let Some(dot) = label.dot.and_then(|dot| self.fragments.get(dot)) {
          return (
            label.text.to_string(),
            label.style.clone(),
            [dot.x, dot.y, dot.width, dot.height],
          );
        }
        let glyphs = self.glyphs.get(label.glyphs.clone()).unwrap_or_default();
        let left = glyphs
          .iter()
          .map(|glyph| glyph.glyph.x.min(glyph.glyph.x + glyph.glyph.w))
          .fold(f32::INFINITY, f32::min);
        let right = glyphs
          .iter()
          .map(|glyph| glyph.glyph.x.max(glyph.glyph.x + glyph.glyph.w))
          .fold(f32::NEG_INFINITY, f32::max);
        let line = label.style.font_size * label.style.line_height;
        let (top, height) = match glyphs.first() {
          Some(glyph) => (glyph.baseline - label.style.font_size, line),
          None => self.rows.get(label.row).map_or((0.0, line), |row| (row.y, row.height)),
        };
        let (left, width) = if right >= left {
          (left, right - left)
        } else {
          (0.0, 0.0)
        };
        (label.text.to_string(), label.style.clone(), [left, top, width, height])
      })
      .collect()
  }

  /// Where the bytes `range` of the text are drawn: the box round their ink on every row they are on, its left,
  /// its top, its width and its height. None where they draw nothing: a paragraph that is folded away.
  #[doc(hidden)]
  pub fn range_box(&self, range: Range<usize>) -> Option<[f32; 4]> {
    let rows = self.span_rows(&[range]);
    let first = rows.first()?;
    let (mut left, mut top, mut right, mut bottom) =
      (first.x, first.top, first.x + first.width, first.top + first.height);
    for row in &rows[1..] {
      left = left.min(row.x);
      top = top.min(row.top);
      right = right.max(row.x + row.width);
      bottom = bottom.max(row.top + row.height);
    }
    Some([left, top, right - left, bottom - top])
  }

  /// Where each of `spans` (ranges of bytes of the text, in its order) lies on each row it is on: the span's
  /// place among them, the row's top, its height and its baseline, the box's left and its width, and a glyph of
  /// the span on that row where it draws one. A box runs from the span's first ink on the row to its last, with
  /// the spaces of the span that stand among the row's ink: not the space a wrapped row ends with.
  pub(crate) fn span_rows(&self, spans: &[Range<usize>]) -> Vec<SpanRow> {
    let span_of = |byte: usize| {
      let index = spans.partition_point(|range| range.end <= byte);
      spans
        .get(index)
        .is_some_and(|range| range.start <= byte)
        .then_some(index)
    };
    let ink = self.row_ink();
    let mut found: Vec<SpanRow> = Vec::new();
    // Where the box of a span on a row is among those found: a text of thousands of spans is not read through
    // for each of its glyphs.
    let mut places: std::collections::HashMap<(usize, usize), usize> = std::collections::HashMap::new();
    let mut extend = |span: usize, row: usize, left: f32, right: f32, glyph: Option<usize>| match places
      .get(&(span, row))
      .and_then(|at| found.get_mut(*at))
    {
      Some(held) => {
        let end = (held.x + held.width).max(right);
        held.x = held.x.min(left);
        held.width = end - held.x;
        held.glyph = held.glyph.or(glyph);
      }
      None => {
        let (top, height) = (self.rows[row].y, self.rows[row].height);
        let baseline = ink[row].map_or(top + height, |(.., baseline)| baseline);
        places.insert((span, row), found.len());
        found.push(SpanRow {
          span,
          row,
          x: left,
          width: right - left,
          top,
          height,
          baseline,
          glyph,
        });
      }
    };
    for (index, input) in self.glyphs.iter().enumerate().filter(|(_, input)| !input.label) {
      if let Some(span) = span_of(input.glyph.start).filter(|_| input.row < self.rows.len()) {
        let (left, right) = (
          input.glyph.x.min(input.glyph.x + input.glyph.w),
          input.glyph.x.max(input.glyph.x + input.glyph.w),
        );
        extend(span, input.row, left, right, Some(index));
      }
    }
    // The spaces of a span that stand among the ink of their row are part of its box: a line under a link of
    // several words runs under the spaces between them.
    for part in self.intervals.iter().filter(|part| part.right > part.x) {
      let row = part.row;
      let (Some(span), Some(Some((low, high, _)))) = (span_of(part.range.start), ink.get(row)) else {
        continue;
      };
      if part.x >= *low - 0.01 && part.right <= *high + 0.01 {
        extend(span, row, part.x, part.right, None);
      }
    }
    found.sort_by(|a, b| a.row.cmp(&b.row).then(a.x.total_cmp(&b.x)));
    found
  }

  /// The ink of each row: from where to where its glyphs are drawn, and its baseline. None for a row that draws
  /// no glyph.
  fn row_ink(&self) -> Vec<Option<(f32, f32, f32)>> {
    let mut ink: Vec<Option<(f32, f32, f32)>> = vec![None; self.rows.len()];
    // A glyph of no width (a joiner, a mark of direction) draws nothing: it is no ink, wherever it stands.
    for input in self.glyphs.iter().filter(|input| input.glyph.w != 0.0) {
      let (left, right) = (
        input.glyph.x.min(input.glyph.x + input.glyph.w),
        input.glyph.x.max(input.glyph.x + input.glyph.w),
      );
      let Some(row) = ink.get_mut(input.row) else {
        continue;
      };
      *row = Some(row.map_or((left, right, input.baseline), |(low, high, baseline)| {
        (low.min(left), high.max(right), baseline)
      }));
    }
    ink
  }

  /// The glyphs whose baseline is between `top` and `bottom`, in the coordinates of the layout, and some beside
  /// them: what a long text draws of itself in the band of it that is seen. Its glyphs are laid out a paragraph
  /// after another, so those of a band are a run of them, found without reading the rest.
  pub(crate) fn glyphs_between(&self, top: f32, bottom: f32) -> &[InputGlyph] {
    let (lowest, highest) = self.bands.get_or_init(|| {
      let mut lowest = Vec::with_capacity(self.glyphs.len());
      let mut reached = f32::NEG_INFINITY;
      for glyph in &self.glyphs {
        reached = reached.max(glyph.baseline);
        lowest.push(reached);
      }
      let mut highest = vec![0.0; self.glyphs.len()];
      let mut least = f32::INFINITY;
      for (index, glyph) in self.glyphs.iter().enumerate().rev() {
        least = least.min(glyph.baseline);
        highest[index] = least;
      }
      (lowest, highest)
    });
    // Every glyph before `first` is above the band, and every one from `last` on under it.
    let first = lowest.partition_point(|reached| *reached < top);
    let last = highest.partition_point(|least| *least <= bottom);
    self.glyphs.get(first..last.max(first)).unwrap_or_default()
  }

  /// The glyph at `index` of the layout's, as it was shaped.
  pub(crate) fn shaped_glyph(&self, index: usize) -> Option<&LayoutGlyph> {
    self.glyphs.get(index).map(|input| &input.glyph)
  }

  /// How high the row is whose top is `y`.
  pub(crate) fn row_height(&self, y: f32) -> f32 {
    self.rows.get(self.row_of(y)).map_or(self.line_height, |row| row.height)
  }

  pub(crate) fn allocated_bytes(&self) -> usize {
    size_of::<Self>()
      + self.config.source.len()
      // The source allocation and the retained layout each have an Arc header.
      + 4 * size_of::<usize>()
      + style_heap(&self.config.base)
      + self
        .config
        .styles
        .iter()
        .map(|style| style_heap(&style.text))
        .sum::<usize>()
      + self.glyphs.capacity() * size_of::<InputGlyph>()
      + self.fragments.capacity() * size_of::<InputFragment>()
      + self.carets.capacity() * size_of::<InputCaret>()
      + self.objects.capacity() * size_of::<InputObjectBox>()
      + self.slots.capacity() * size_of::<InputSlot>()
      + self.intervals.capacity() * size_of::<ClusterInterval>()
      + self.cells.capacity() * size_of::<InputCell>()
      + self.rows.capacity() * size_of::<InputRow>()
      + self.config.styles.capacity() * size_of::<TokenStyle>()
  }
  pub(crate) fn estimated_shared_memory_bytes(layout: &Arc<Self>) -> usize {
    layout.allocated_bytes() / Arc::strong_count(layout)
  }
}

fn style_heap(style: &crate::layout::text_style::TextStyle) -> usize {
  // Charge each retained shared allocation in full: sharing may save memory,
  // but cannot permit the cache to exceed its allocation budget.
  style.font_family.len()
    + 2 * size_of::<usize>()
    + style.font_features.iter().count() * size_of::<crate::layout::text_style::FontFeature>()
    + if style.font_features.is_empty() {
      0
    } else {
      2 * size_of::<usize>()
    }
}

/// A cluster of a laid-out row: its source range, its first glyph, its
/// left and right, and the tallest ascent and descent of its glyphs.
struct RowCluster<'a> {
  range: (usize, usize),
  glyph: &'a LayoutGlyph,
  left: f32,
  right: f32,
  band: (f32, f32),
}

/// A row's clusters from left to right (ties in source order).
fn row_clusters<'a>(glyphs: &'a [LayoutGlyph], metrics: &[(f32, f32)]) -> Vec<RowCluster<'a>> {
  let mut order: Vec<usize> = (0..glyphs.len()).collect();
  order.sort_unstable_by_key(|&index| (glyphs[index].start, glyphs[index].end, index));
  let mut clusters: Vec<RowCluster<'a>> = Vec::with_capacity(glyphs.len());
  for index in order {
    let glyph = &glyphs[index];
    let range = (glyph.start, glyph.end);
    let left = glyph.x.min(glyph.x + glyph.w);
    let right = glyph.x.max(glyph.x + glyph.w);
    let (ascent, descent) = metrics[glyph.metadata];
    match clusters.last_mut() {
      Some(cluster) if cluster.range == range => {
        cluster.left = cluster.left.min(left);
        cluster.right = cluster.right.max(right);
        cluster.band = (cluster.band.0.max(ascent), cluster.band.1.max(descent));
      }
      _ => clusters.push(RowCluster {
        range,
        glyph,
        left,
        right,
        band: (ascent.max(0.0), descent.max(0.0)),
      }),
    }
  }
  clusters.sort_by(|a, b| a.left.total_cmp(&b.left).then(a.range.cmp(&b.range)));
  clusters
}
