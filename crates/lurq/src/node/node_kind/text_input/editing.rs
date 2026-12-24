use super::*;

impl TextInputState {
  pub(crate) fn insert(&self, text: &str, keyboard: &KeyboardEvent) -> bool {
    if text.is_empty() {
      return false;
    }
    self.replace_selection_text(text, keyboard);
    true
  }

  pub(crate) fn replace_selection_text(&self, text: &str, keyboard: &KeyboardEvent) -> bool {
    self.replace_selection_with(text, None, keyboard, false)
  }

  /// Text typed, a key's character or what an input method committed: it joins the typing before it in one step of
  /// undo, as the platform's fields group it ([`UndoGrouping`]). A paste is [`Self::insert`], a step of its own.
  pub(crate) fn type_text(&self, text: &str, keyboard: &KeyboardEvent) -> bool {
    if text.is_empty() {
      return false;
    }
    self.replace_selection_with(text, None, keyboard, true);
    true
  }

  /// Replaces the selection with text that brings its own spans; a plain
  /// input takes only the text.
  #[cfg(feature = "markdown")]
  pub(crate) fn replace_selection_styled(
    &self,
    inserted: &crate::components::StyledText,
    keyboard: &KeyboardEvent,
  ) -> bool {
    let insert = styled::InsertedText {
      styled: inserted,
      kinds: None,
      objects: &[],
    };
    self.replace_selection_with(&inserted.text, Some(&insert), keyboard, false)
  }

  /// Replaces the selection with text that brings what `insert` says with it.
  #[cfg(feature = "markdown")]
  pub(super) fn replace_selection_inserting(
    &self,
    insert: &styled::InsertedText<'_>,
    keyboard: &KeyboardEvent,
  ) -> bool {
    self.replace_selection_with(&insert.styled.text, Some(insert), keyboard, false)
  }

  /// Replaces the selection with text that brings its own spans, the kinds of its paragraphs and its objects, as
  /// one undo step: see [`crate::components::TextInputController::replace_selection_rich`]. An input without
  /// kinds of paragraphs takes the text and its spans, a plain one the text.
  #[cfg(feature = "markdown")]
  pub(crate) fn replace_selection_rich(
    &self,
    inserted: &crate::components::RichText,
    keyboard: &KeyboardEvent,
  ) -> bool {
    // A table is put in whole, in paragraphs of its own: its first cell does not go on from the text before the
    // caret, and the text after the caret does not go on its last.
    let apart = self.table_apart(inserted);
    let inserted = apart.as_ref().unwrap_or(inserted);
    let text = inserted.styled();
    let insert = styled::InsertedText {
      styled: &text,
      kinds: Some(&inserted.paragraphs),
      objects: &inserted.objects,
    };
    self.replace_selection_with(&text.text, Some(&insert), keyboard, false)
  }

  /// `inserted` with a paragraph break before it where it starts with a cell of a table and text stands before
  /// the caret in its paragraph, and one after it where it ends with a cell and text stands after. `None` where
  /// it needs neither.
  #[cfg(feature = "markdown")]
  fn table_apart(&self, inserted: &crate::components::RichText) -> Option<crate::components::RichText> {
    use crate::components::{ParagraphKind, RichText, StyledSpan};
    let cell = |kind: Option<&ParagraphKind>| kind.is_some_and(|kind| kind.is_cell());
    let (first, last) = (cell(inserted.paragraphs.first()), cell(inserted.paragraphs.last()));
    if !first && !last {
      return None;
    }
    let (range, value) = (self.edit_range(), self.value());
    let before = first && range.start > 0 && !value[..range.start].ends_with('\n');
    let after = last && range.end < value.len() && !value[range.end..].starts_with('\n');
    if !before && !after {
      return None;
    }
    let shift = usize::from(before);
    let mut text = String::with_capacity(inserted.text.len() + 2);
    let mut kinds = Vec::with_capacity(inserted.paragraphs.len() + 2);
    if before {
      text.push('\n');
      kinds.push(ParagraphKind::Body);
    }
    text.push_str(&inserted.text);
    kinds.extend_from_slice(&inserted.paragraphs);
    if after {
      text.push('\n');
      kinds.push(ParagraphKind::Body);
    }
    let spans = inserted
      .spans
      .iter()
      .map(|span| StyledSpan::new(span.range.start + shift..span.range.end + shift, span.style.clone()))
      .collect();
    let objects = inserted
      .objects
      .iter()
      .map(|object| crate::components::InlineObject {
        at: object.at + shift,
        ..object.clone()
      })
      .collect();
    Some(RichText::new(text, spans, kinds).with_objects(objects))
  }

  fn replace_selection_with(
    &self,
    text: &str,
    styled_insert: Option<&styled::InsertedText<'_>>,
    keyboard: &KeyboardEvent,
    typed: bool,
  ) -> bool {
    if text.is_empty() && !self.has_selection() {
      return false;
    }
    // An edit that touches a table is the table's to make.
    if let Some(done) = self.table_edit(self.edit_range(), text, styled_insert, keyboard, false) {
      return done;
    }
    if !self.fire_input(keyboard, || {
      let (mut value, caret) = self.value_without_selection();
      let caret = clamp_to_char_boundary(&value, caret);
      value.insert_str(caret, text);
      value
    }) {
      return false;
    }

    if typed {
      self.begin_typing(TypingKind::Insert, text);
    } else {
      self.push_undo_snapshot();
    }
    let styled = self.styled_before_edit();
    let (start, end) = {
      let value = self.value();
      let inner = self.inner.lock();
      selection_range_indices(&value, inner.selection_anchor, inner.caret).unwrap_or_else(|| {
        let caret = clamp_to_char_boundary(&value, inner.caret);
        (caret, caret)
      })
    };
    self.value.update(|value| value.replace_range(start..end, text));
    let caret = start + text.len();
    let value = self.value();
    let mut inner = self.inner.lock();
    // A controller command must not be mistaken for an external whole-value
    // write when its new caret happens to equal the previous source length.
    inner.last_value = value;
    inner.token_affinity = None;
    inner.caret = caret;
    inner.selection_anchor = None;
    drop(inner);
    match styled_insert {
      Some(inserted) => self.styled_after_insert(styled, start..end, inserted),
      None => self.styled_after_edit(styled, start..end, text.len()),
    }
    if typed {
      self.end_typing(TypingKind::Insert, text);
    }
    self.mark_layout_dirty();
    true
  }

  /// The bytes an edit takes the place of: the selection, or nothing at the caret.
  fn edit_range(&self) -> std::ops::Range<usize> {
    let value = self.value();
    let inner = self.inner.lock();
    let (start, end) = selection_range_indices(&value, inner.selection_anchor, inner.caret).unwrap_or_else(|| {
      let caret = clamp_to_char_boundary(&value, inner.caret);
      (caret, caret)
    });
    start..end
  }

  pub(crate) fn insert_newline(&self, keyboard: &KeyboardEvent) -> bool {
    if self.overflow() != TextInputOverflow::Multiline {
      return false;
    }
    self.type_text("\n", keyboard)
  }

  pub(crate) fn backspace(&self, keyboard: &KeyboardEvent) -> bool {
    if self.select_atomic_beside_caret(true) {
      return true;
    }
    if self.has_selection() {
      if self.table_edit(self.edit_range(), "", None, keyboard, false).is_some() {
        return true;
      }
      if !self.fire_input(keyboard, || self.value_without_selection().0) {
        return true;
      }
      self.push_undo_snapshot();
      self.delete_selection_if_present();
      return true;
    }

    let mut caret = self.inner.lock().caret;
    if caret == 0 {
      return false;
    }
    {
      let value = self.value();
      let at = clamp_to_char_boundary(&value, caret);
      if at > 0 {
        let previous = previous_delete_boundary(&value, at);
        if self.table_edit(previous..at, "", None, keyboard, false).is_some() {
          return true;
        }
      }
    }
    if !self.fire_input(keyboard, || {
      let mut value = self.value();
      let caret = clamp_to_char_boundary(&value, caret);
      if caret > 0 {
        let previous = previous_delete_boundary(&value, caret);
        value.replace_range(previous..caret, "");
      }
      value
    }) {
      return true;
    }

    self.begin_typing(TypingKind::Backspace, "");
    let styled = self.styled_before_edit();
    let mut removed = 0..0;
    self.value.update(|value| {
      caret = clamp_to_char_boundary(value, caret);
      if caret > 0 {
        let previous = previous_delete_boundary(value, caret);
        value.replace_range(previous..caret, "");
        removed = previous..caret;
        caret = previous;
      }
    });
    self.inner.lock().caret = caret;
    self.styled_after_edit(styled, removed, 0);
    self.end_typing(TypingKind::Backspace, "");
    self.mark_layout_dirty();
    true
  }

  pub(crate) fn delete(&self, keyboard: &KeyboardEvent) -> bool {
    if self.select_atomic_beside_caret(false) {
      return true;
    }
    if self.has_selection() {
      if self.table_edit(self.edit_range(), "", None, keyboard, false).is_some() {
        return true;
      }
      if !self.fire_input(keyboard, || self.value_without_selection().0) {
        return true;
      }
      self.push_undo_snapshot();
      self.delete_selection_if_present();
      return true;
    }

    let mut caret = self.inner.lock().caret;
    let value = self.value();
    caret = clamp_to_char_boundary(&value, caret);
    if caret >= value.len() {
      return false;
    }
    let next = next_delete_boundary(&value, caret);
    if self.table_edit(caret..next, "", None, keyboard, false).is_some() {
      return true;
    }
    if !self.fire_input(keyboard, || {
      let mut value = value.clone();
      let next = next_delete_boundary(&value, caret);
      value.replace_range(caret..next, "");
      value
    }) {
      return true;
    }

    self.begin_typing(TypingKind::Delete, "");
    let styled = self.styled_before_edit();
    let mut removed = caret..caret;
    self.value.update(|value| {
      let next = next_delete_boundary(value, caret);
      value.replace_range(caret..next, "");
      removed = caret..next;
    });
    self.inner.lock().caret = caret;
    self.styled_after_edit(styled, removed, 0);
    self.end_typing(TypingKind::Delete, "");
    self.mark_layout_dirty();
    true
  }

  /// Whether the paragraph the caret is in runs right to left: what its first strong character says, as the text
  /// is shaped, and `around` (the direction the input is laid out in) where it has none: an empty line, digits.
  /// There an arrow that points left goes on, to the next character. A masked value is drawn as a row of marks,
  /// which runs as the input does.
  pub(crate) fn caret_line_runs_right_to_left(&self, around: crate::layout::Direction) -> bool {
    let value = self.value();
    let inner = self.inner.lock();
    if inner.mask.is_some() {
      return around.is_rtl();
    }
    let caret = clamp_to_char_boundary(&value, inner.caret);
    let start = value[..caret].rfind('\n').map_or(0, |at| at + 1);
    let end = value[caret..].find('\n').map_or(value.len(), |at| caret + at);
    let line = value[start..end].trim_end_matches('\r');
    match unicode_bidi::get_base_direction(line) {
      unicode_bidi::Direction::Ltr => false,
      unicode_bidi::Direction::Rtl => true,
      unicode_bidi::Direction::Mixed => around.is_rtl(),
    }
  }

  pub(crate) fn move_left(&self, selecting: bool) {
    self.break_typing();
    let value = self.value();
    let mut inner = self.inner.lock();
    if selecting {
      if inner.selection_anchor.is_none() {
        inner.selection_anchor = Some(inner.caret);
      }
      inner.caret = previous_char_boundary(&value, clamp_to_char_boundary(&value, inner.caret));
    } else if let Some((start, _)) = selection_range_indices(&value, inner.selection_anchor, inner.caret) {
      inner.caret = start;
      inner.selection_anchor = None;
    } else {
      inner.caret = previous_char_boundary(&value, clamp_to_char_boundary(&value, inner.caret));
      inner.selection_anchor = None;
    }
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::Start);
    self.mark_layout_dirty();
  }

  pub(crate) fn move_right(&self, selecting: bool) {
    self.break_typing();
    let value = self.value();
    let mut inner = self.inner.lock();
    if selecting {
      if inner.selection_anchor.is_none() {
        inner.selection_anchor = Some(inner.caret);
      }
      inner.caret = next_char_boundary(&value, clamp_to_char_boundary(&value, inner.caret));
    } else if let Some((_, end)) = selection_range_indices(&value, inner.selection_anchor, inner.caret) {
      inner.caret = end;
      inner.selection_anchor = None;
    } else {
      inner.caret = next_char_boundary(&value, clamp_to_char_boundary(&value, inner.caret));
      inner.selection_anchor = None;
    }
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::End);
    self.mark_layout_dirty();
  }

  pub(crate) fn move_up(&self, selecting: bool) {
    self.break_typing();
    self.move_vertical(false, selecting);
  }

  pub(crate) fn move_down(&self, selecting: bool) {
    self.break_typing();
    self.move_vertical(true, selecting);
  }

  /// Moves the caret one laid-out row up or down, as near its x as that row
  /// allows: a soft-wrapped paragraph moves a wrapped line at a time. Past
  /// the first row the caret goes to the start, past the last to the end.
  /// A run of vertical moves keeps the x it started from, so a short row on
  /// the way does not pull the caret to its end for the rows after it.
  fn move_vertical(&self, down: bool, selecting: bool) {
    if self.move_token_vertical(down, selecting) {
      self.keep_out_of_tokens(tokens::Toward::Nearest);
      return;
    }
    let value = self.value();
    let mut inner = self.inner.lock();
    let caret = clamp_to_char_boundary(&value, inner.caret);
    let (shown_x, y) = shown_caret_point(&inner, &value, caret);
    let x = match inner.vertical_goal {
      Some((goal_caret, goal_x)) if goal_caret == caret => goal_x,
      _ => shown_x,
    };
    let target =
      closest_caret_on_adjacent_row(&inner.caret_positions, y, x, down).unwrap_or(if down { value.len() } else { 0 });
    move_inner_to(&mut inner, target, selecting);
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::Nearest);
    let goal = Some((self.inner.lock().caret, x));
    // Every other caret move or edit marks the layout dirty and so ends the run; this one continues it.
    self.mark_layout_dirty();
    self.inner.lock().vertical_goal = goal;
  }

  pub(crate) fn move_word_left(&self, selecting: bool) {
    self.break_typing();
    let value = self.value();
    let mut inner = self.inner.lock();
    let target = previous_word_boundary(&value, inner.caret);
    move_inner_to(&mut inner, target, selecting);
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::Start);
    self.mark_layout_dirty();
  }

  pub(crate) fn move_word_right(&self, selecting: bool) {
    self.break_typing();
    let value = self.value();
    let mut inner = self.inner.lock();
    let target = next_word_boundary(&value, inner.caret);
    move_inner_to(&mut inner, target, selecting);
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::End);
    self.mark_layout_dirty();
  }

  pub(crate) fn move_home(&self, selecting: bool) {
    self.break_typing();
    let mut inner = self.inner.lock();
    if selecting && inner.selection_anchor.is_none() {
      inner.selection_anchor = Some(inner.caret);
    }
    inner.caret = 0;
    if !selecting {
      inner.selection_anchor = None;
    }
    drop(inner);
    self.mark_layout_dirty();
  }

  pub(crate) fn move_end(&self, selecting: bool) {
    self.break_typing();
    let len = self.value().len();
    let mut inner = self.inner.lock();
    if selecting && inner.selection_anchor.is_none() {
      inner.selection_anchor = Some(inner.caret);
    }
    inner.caret = len;
    if !selecting {
      inner.selection_anchor = None;
    }
    drop(inner);
    self.mark_layout_dirty();
  }

  pub(crate) fn select_all(&self) {
    self.break_typing();
    let len = self.value().len();
    let mut inner = self.inner.lock();
    inner.selection_anchor = Some(0);
    inner.caret = len;
    drop(inner);
    self.mark_layout_dirty();
  }

  pub(crate) fn selected_text(&self) -> Option<String> {
    let value = self.value();
    let inner = self.inner.lock();
    let (start, end) = selection_range_indices(&value, inner.selection_anchor, inner.caret)?;
    Some(value[start..end].to_owned())
  }

  pub(crate) fn cut_selection(&self, keyboard: &KeyboardEvent) -> Option<String> {
    let selected = self.selected_text()?;
    if self.table_edit(self.edit_range(), "", None, keyboard, false).is_some() {
      return Some(selected);
    }
    if !self.fire_input(keyboard, || self.value_without_selection().0) {
      return Some(selected);
    }
    self.push_undo_snapshot();
    self.delete_selection_if_present();
    Some(selected)
  }

  pub(crate) fn undo(&self, keyboard: &KeyboardEvent) -> bool {
    let current = self.snapshot();
    let Some(snapshot) = self.inner.lock().undo_stack.pop() else {
      return false;
    };
    if !self.fire_input(keyboard, || snapshot.value.clone()) {
      self.push_undo_snapshot_value(snapshot);
      return true;
    }
    self.push_redo_snapshot(current);
    self.restore_snapshot(snapshot);
    self.mark_layout_dirty();
    true
  }

  pub(crate) fn redo(&self, keyboard: &KeyboardEvent) -> bool {
    let current = self.snapshot();
    let Some(snapshot) = self.inner.lock().redo_stack.pop() else {
      return false;
    };
    if !self.fire_input(keyboard, || snapshot.value.clone()) {
      self.push_redo_snapshot(snapshot);
      return true;
    }
    self.push_undo_snapshot_value(current);
    self.restore_snapshot(snapshot);
    self.mark_layout_dirty();
    true
  }

  pub(crate) fn begin_selection_at_point(&self, x: f32, y: f32) {
    self.break_typing();
    // A press on the handle of a selected object starts a drag of it, and leaves the selection as it is.
    if self.begin_object_resize(x, y) {
      return;
    }
    // A press on a token's removing icon selects nothing: a release that leaves a selection is the end of a drag,
    // and makes no click, which is what takes the token away.
    if !self.on_removing_icon(x, y) && self.select_atomic_at_point(x, y) {
      return;
    }
    let caret = self.closest_caret_to_point(x, y);
    let mut inner = self.inner.lock();
    inner.caret = caret;
    inner.selection_anchor = Some(caret);
    drop(inner);
    self.mark_layout_dirty();
  }

  /// A press with Shift: the selection runs from where it was anchored (the caret, where nothing was selected) to
  /// the press, as every text field does. A drag that follows goes on from the same anchor.
  pub(crate) fn extend_selection_to_point(&self, x: f32, y: f32) {
    self.break_typing();
    let caret = self.closest_caret_to_point(x, y);
    let mut inner = self.inner.lock();
    let anchor = inner.selection_anchor.unwrap_or(inner.caret);
    inner.selection_anchor = Some(anchor);
    inner.caret = caret;
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::AwayFromAnchor);
    self.mark_layout_dirty();
  }

  pub(crate) fn update_selection_to_point(&self, x: f32, y: f32) {
    self.break_typing();
    if self.drag_object_resize(x) {
      return;
    }
    let caret = self.closest_caret_to_point(x, y);
    self.inner.lock().caret = caret;
    self.keep_out_of_tokens(tokens::Toward::AwayFromAnchor);
    self.mark_layout_dirty();
  }

  pub(crate) fn set_caret_from_point(&self, x: f32, y: f32) {
    self.break_typing();
    if self.remove_token_at_point(x, y) || self.select_atomic_at_point(x, y) {
      return;
    }
    let caret = self.closest_caret_to_point(x, y);
    let mut inner = self.inner.lock();
    inner.caret = caret;
    inner.selection_anchor = None;
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::Nearest);
    self.mark_layout_dirty();
  }

  pub(crate) fn select_word_at_point(&self, x: f32, y: f32) {
    self.break_typing();
    if self.select_atomic_at_point(x, y) {
      return;
    }
    let caret = self.closest_caret_to_point(x, y);
    let value = self.value();
    let (start, end) = word_selection_bounds(&value, caret);
    let mut inner = self.inner.lock();
    inner.selection_anchor = Some(start);
    inner.caret = end;
    drop(inner);
    self.keep_out_of_tokens(tokens::Toward::End);
    self.mark_layout_dirty();
  }

  pub(crate) fn select_line_at_point(&self, x: f32, y: f32) {
    self.break_typing();
    let caret = self.closest_caret_to_point(x, y);
    let value = self.value();
    let (start, end) = line_bounds(&value, caret);
    let mut inner = self.inner.lock();
    inner.selection_anchor = Some(start);
    inner.caret = end;
    drop(inner);
    self.mark_layout_dirty();
  }
}

/// Where the caret at `caret` shows on the empty row after the line break a multiline `text` ends with; `None` where
/// it is not on that row. The layout has no such row: the caret position it gives for the end of the text is on the
/// row the break ends, after its last glyph, where a selection of the row ends.
pub(super) fn trailing_row_caret(
  inner: &TextInputInner,
  text: &str,
  caret: usize,
  line_height: f32,
) -> Option<(f32, f32)> {
  // A mask draws a mark in place of the break.
  let on_row = inner.overflow == TextInputOverflow::Multiline
    && inner.mask.is_none()
    && caret == text.len()
    && trailing_break_len(text) > 0;
  on_row.then(|| {
    (
      inner.empty_rows.x,
      trailing_break_row_y(&inner.caret_positions, text, line_height),
    )
  })
}

/// Where the caret at `caret` shows in the laid-out text, as
/// `sync_caret_metrics_to_position` puts it.
fn shown_caret_point(inner: &TextInputInner, value: &str, caret: usize) -> (f32, f32) {
  if let Some(point) = trailing_row_caret(inner, value, caret, inner.caret_height) {
    return point;
  }
  let x = caret_x_for_index(&inner.caret_positions, caret);
  let y = caret_y_for_index(&inner.caret_positions, caret).unwrap_or(inner.caret_y);
  (x, y)
}
