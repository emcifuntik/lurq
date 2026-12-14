//! A document whose paragraphs run right to left is laid out from the left and mirrored when it is whole.
//!
//! What a paragraph draws round its text (the room before it, a marker, a bar, a box and its band, a table's
//! lines and its cells) is placed from the left by everything that lays a paragraph out, and none of that knows
//! a direction. A layout told it is mirrored ([`InputConfig::mirrored`]) is made the same way and then turned
//! over across its width: each thing a paragraph draws goes to the place as far from the right edge as it was
//! from the left one, and the words of a row go with their row, in the order they were shaped in. The carets,
//! the boxes a point is found in and the rooms kept for child nodes are turned with them, so what reads the
//! layout after reads a layout that was made that way.
//!
//! What asks for such a layout asks for it with every alignment on the other side
//! (`TextAlign::other_side`): the input's own, and a cell's. A row that is to end up at the right is laid out at
//! the left, where what its paragraph draws beside it is placed, and both are turned over together.
use super::*;

impl DecoratedInputLayout {
  /// Whether the layout is mirrored when it is whole: one that is told so and wraps its rows in a width. A row
  /// that scrolls has nothing round its text, and starts where its alignment says.
  pub(super) fn is_mirrored(&self) -> bool {
    self.config.mirrored && self.config.wrap
  }

  /// Turns the layout over across its width, once its rows are aligned (`align_viewport`).
  pub(super) fn mirror(&mut self) {
    if !self.is_mirrored() || !self.viewport_width.is_finite() {
      return;
    }
    let across = self.viewport_width;
    // The words of a row keep their order: the row's box is turned over, and they move by as much.
    let moves: Vec<f32> = self
      .rows
      .iter()
      .map(|row| across - 2.0 * row.left - row.width)
      .collect();
    let of_row = |row: usize| moves.get(row).copied().unwrap_or(0.0);
    // The words the layout draws beside its text (an item's number, a band's name) are turned over a word at a
    // time: each is one box. A glyph of none of them (a box's tick, a band's icon) is its own.
    let mut words: Vec<(Range<usize>, f32)> = self
      .labels
      .iter()
      .filter(|label| !label.glyphs.is_empty())
      .filter_map(|label| {
        let glyphs = self.glyphs.get(label.glyphs.clone())?;
        let left = glyphs.iter().map(|glyph| glyph.glyph.x).fold(f32::MAX, f32::min);
        let right = glyphs
          .iter()
          .map(|glyph| glyph.glyph.x + glyph.glyph.w)
          .fold(f32::MIN, f32::max);
        Some((label.glyphs.clone(), across - left - right))
      })
      .collect();
    words.sort_by_key(|(glyphs, _)| glyphs.start);
    let mut word = 0;
    for (index, glyph) in self.glyphs.iter_mut().enumerate() {
      if !glyph.label {
        glyph.glyph.x += of_row(glyph.row);
        continue;
      }
      while words.get(word).is_some_and(|(glyphs, _)| glyphs.end <= index) {
        word += 1;
      }
      glyph.glyph.x += match words.get(word) {
        Some((glyphs, by)) if glyphs.contains(&index) => *by,
        _ => across - 2.0 * glyph.glyph.x - glyph.glyph.w,
      };
    }
    for fragment in &mut self.fragments {
      if fragment.text {
        fragment.x += of_row(fragment.row);
      } else {
        fragment.x = across - fragment.x - fragment.width;
      }
    }
    for caret in &mut self.carets {
      caret.x += of_row(caret.row);
    }
    for object in &mut self.objects {
      object.x += of_row(object.row);
    }
    for slot in &mut self.slots {
      slot.x = across - slot.x - slot.width;
    }
    for interval in &mut self.intervals {
      let by = of_row(interval.row);
      interval.x += by;
      interval.right += by;
      interval.body.0 += by;
      interval.body.1 += by;
    }
    for cell in &mut self.cells {
      cell.x = across - cell.x - cell.width;
    }
    for (row, by) in self.rows.iter_mut().zip(&moves) {
      row.left += by;
      if let Some([left, right, ..]) = &mut row.reach {
        (*left, *right) = (across - *right, across - *left);
      }
    }
  }
}
