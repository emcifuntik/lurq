//! Final input width changes only placement; it never reshapes cached rows.
use super::*;

impl DecoratedInputLayout {
  pub(super) fn align_viewport(&mut self) {
    self.viewport_width = self.size.width.max(self.config.min_width).min(self.config.width);
    let shifts: Vec<_> = self
      .rows
      .iter()
      .map(|row| {
        // A row is aligned in the room its paragraph's indent leaves; a cell's row in its cell, as the cell says.
        let (width, align) = match row.room {
          Some((room, align)) => (room, align),
          None if self.viewport_width.is_finite() => {
            ((self.viewport_width - row.indent).max(0.0), self.config.base.text_align)
          }
          None => (row.width, self.config.base.text_align),
        };
        let extra = (width - row.width).max(0.0);
        // These are cosmic's public alignment semantics for the sides it is told (`TextAlign::to_cosmic`): an
        // input is laid out by sides, and a `Start` or an `End` that reaches here is read left to right.
        let left = if !self.config.wrap && row.width > width {
          // Scroll offsets are nonnegative. Canonicalize an overflowing row
          // to a nonnegative content domain; viewport/anchors reveal either edge.
          0.0
        } else {
          match (align, row.rtl) {
            (TextAlign::Left | TextAlign::Start, false) | (TextAlign::Justified, false) => 0.0,
            (TextAlign::Left | TextAlign::Start, true) => width - row.width - extra,
            (TextAlign::Right | TextAlign::End, false) => extra,
            (TextAlign::Right | TextAlign::End, true) | (TextAlign::Justified, true) => width - row.width,
            (TextAlign::Center, false) => extra * 0.5,
            (TextAlign::Center, true) => width - row.width - extra * 0.5,
          }
        };
        left + row.indent - row.left
      })
      .collect();
    // What a table and a box round paragraphs draw stands where it was put: it is of no row.
    for glyph in &mut self.glyphs {
      glyph.glyph.x += shifts.get(glyph.row).copied().unwrap_or(0.0);
    }
    for fragment in &mut self.fragments {
      fragment.x += shifts.get(fragment.row).copied().unwrap_or(0.0);
    }
    for caret in &mut self.carets {
      caret.x += shifts[caret.row];
    }
    for object in &mut self.objects {
      object.x += shifts[object.row];
    }
    for slot in &mut self.slots {
      slot.x += shifts[slot.row];
    }
    for interval in &mut self.intervals {
      let shift = shifts[interval.row];
      interval.x += shift;
      interval.right += shift;
      interval.body.0 += shift;
      interval.body.1 += shift;
    }
    for (row, shift) in self.rows.iter_mut().zip(shifts) {
      row.left += shift;
    }
  }
}
