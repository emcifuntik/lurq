use super::*;

impl TextInputState {
  pub(crate) fn copy_runtime_state_from(&self, old: &Self, layout_signature_matches: bool) {
    if Arc::ptr_eq(&self.inner, &old.inner) {
      return;
    }
    // An input that keeps its text while focused and is bound to another signal by this render takes the text it
    // showed into the new signal: what is being typed is the input's until it is left.
    let carried = {
      let old_inner = old.inner.lock();
      (old_inner.focused && self.inner.lock().keeps_text_while_focused && !self.same_value(old))
        .then(|| old.value.get_untracked())
    };
    if let Some(text) = carried
      && self.value.get_untracked() != text
    {
      self.value.set(text);
    }
    let old_inner = old.inner.lock();
    let old_caret = old_inner.caret;
    let old_affinity = old_inner.token_affinity.clone();
    let old_last_value = old_inner.last_value.clone();
    let old_selection_anchor = old_inner.selection_anchor;
    let old_caret_x = old_inner.caret_x;
    let old_caret_y = old_inner.caret_y;
    let old_caret_height = old_inner.caret_height;
    let old_text_band = old_inner.text_band;
    let old_caret_positions = old_inner.caret_positions.clone();
    let old_scroll_x = old_inner.scroll_x;
    let old_scroll = old_inner.scroll.clone();
    let old_follow_caret = old_inner.follow_caret;
    let old_vertical_goal = old_inner.vertical_goal;
    let old_focused = old_inner.focused;
    let old_composition = old_inner.composition.clone();
    let old_undo_stack = old_inner.undo_stack.clone();
    let old_redo_stack = old_inner.redo_stack.clone();
    // The run of typing goes on in the input built again for what was typed, as the steps of undo do.
    let old_typing = (old_inner.typing, old_inner.undo_grouping, old_inner.typing_pause);
    let old_styled = old_inner.styled.clone();
    let old_hover = (old_inner.hovered_token, old_inner.token_icon_hovered);
    let old_fade = (old_inner.token_fade, old_inner.token_fade_length);
    let old_caret_told = old_inner.caret_told;
    let layout_dirty = if layout_signature_matches {
      old.layout_dirty.load(Ordering::Relaxed)
    } else {
      self.layout_dirty.load(Ordering::Relaxed) || old.layout_dirty.load(Ordering::Relaxed)
    };
    let len = self.value().len();
    let mut inner = self.inner.lock();
    inner.last_value = old_last_value;
    // A selection the app's controller set in this state, during the render that built it, is the one it has; the
    // old one's is what it had before.
    if !std::mem::take(&mut inner.selection_set) {
      inner.caret = old_caret.min(len);
      inner.token_affinity = old_affinity;
      inner.selection_anchor = old_selection_anchor.map(|anchor| anchor.min(len));
    }
    inner.caret_x = old_caret_x;
    inner.caret_y = old_caret_y;
    inner.caret_height = old_caret_height;
    inner.text_band = old_text_band;
    inner.caret_positions = old_caret_positions;
    inner.scroll_x = old_scroll_x;
    inner.scroll = old_scroll;
    inner.follow_caret = old_follow_caret;
    inner.vertical_goal = old_vertical_goal;
    inner.focused = old_focused;
    inner.composition = old_composition;
    inner.undo_stack = old_undo_stack;
    inner.redo_stack = old_redo_stack;
    (inner.typing, inner.undo_grouping, inner.typing_pause) = old_typing;
    inner.styled.copy_runtime_state_from(&old_styled);
    // The pointer is where it was: on the same token, until it moves.
    (inner.hovered_token, inner.token_icon_hovered) = old_hover;
    (inner.token_fade, inner.token_fade_length) = old_fade;
    inner.caret_told = old_caret_told;
    self.layout_dirty.store(layout_dirty, Ordering::Relaxed);
  }

  pub(crate) fn sync_caret_metrics_to_position(&self, line_height: f32) {
    if self.sync_token_caret() {
      return;
    }
    let value = self.value();
    let composed = self.composed_text();
    let mut inner = self.inner.lock();
    // While composing, caret positions index the displayed text and the
    // caret sits at the input method's cursor inside the composition.
    let (text, caret) = match composed {
      Some(composed) => {
        let caret = Self::composed_caret(&inner, &value).unwrap_or(inner.caret);
        (composed, caret)
      }
      None => (value, inner.caret),
    };
    let caret = clamp_to_char_boundary(&text, caret);
    if inner.overflow == TextInputOverflow::Multiline
      && caret == text.len()
      && trailing_break_len(&text[..caret]) > 0
      && inner.token_layout.is_none()
    {
      // The row after the break has no glyph: its caret is where the layout put one for it, at the side the
      // text is aligned to, and at the left where the layout has none.
      inner.caret_x = inner
        .caret_positions
        .iter()
        .filter(|position| position.index == text.len())
        .last()
        .map_or(0.0, |position| position.x);
      inner.caret_y = trailing_break_row_y(&inner.caret_positions, &text, line_height);
      return;
    }
    inner.caret_x = caret_x_for_index(&inner.caret_positions, caret);
    inner.caret_y = caret_y_for_index(&inner.caret_positions, caret).unwrap_or_else(|| {
      if inner.overflow == TextInputOverflow::Multiline {
        text[..caret].chars().filter(|ch| *ch == '\n').count() as f32 * line_height
      } else {
        0.0
      }
    });
  }

  /// Every place a caret can be, up to `limit` of them: its index in the displayed text and where it is in the
  /// input's text coordinates, as [`caret_x`](Self::caret_x) and [`caret_y`](Self::caret_y) are for the caret.
  pub(crate) fn caret_table(&self, limit: usize) -> Vec<(usize, f32, f32)> {
    let inner = self.inner.lock();
    let (scroll_x, scroll_y) = (inner.scroll_x, inner.scroll_y());
    inner
      .caret_positions
      .iter()
      .take(limit)
      .map(|position| (position.index, position.x - scroll_x, position.y - scroll_y))
      .collect()
  }

  pub(crate) fn caret_x(&self) -> f32 {
    let inner = self.inner.lock();
    inner.caret_x - inner.scroll_x
  }

  /// Whether the caret is at the left edge of its line's text box (the start
  /// of a left-aligned line), with no glyph before it.
  pub(crate) fn caret_at_line_start(&self) -> bool {
    self.inner.lock().caret_x <= 0.0
  }

  pub(crate) fn caret_y(&self) -> f32 {
    let inner = self.inner.lock();
    inner.caret_y - inner.scroll_y()
  }

  pub(crate) fn set_caret_height(&self, caret_height: f32) {
    self.inner.lock().caret_height = caret_height;
  }

  pub(crate) fn caret_height(&self) -> f32 {
    self.inner.lock().caret_height
  }

  pub(crate) fn set_text_band(&self, band: Option<(f32, f32)>) {
    self.inner.lock().text_band = band;
  }

  /// `(top, height)` of the glyphs' band within a line box: the font's ascent
  /// and descent, centered in the line height. The whole line box until the
  /// input has been laid out.
  pub(crate) fn text_band(&self) -> (f32, f32) {
    let inner = self.inner.lock();
    inner.text_band.unwrap_or((0.0, inner.caret_height))
  }

  pub(crate) fn set_caret_positions(&self, positions: CaretPositions) {
    self.inner.lock().caret_positions = positions;
  }

  pub(crate) fn set_scroll_x(&self, scroll_x: f32) {
    self.inner.lock().scroll_x = scroll_x.max(0.0);
  }

  pub(crate) fn scroll_x(&self) -> f32 {
    self.inner.lock().scroll_x
  }

  /// Records where layout put the text: the input's box, `viewport_width` by
  /// `viewport_height`, showing `content_height` of text and padding from
  /// `scroll_y`.
  pub(crate) fn set_vertical_scroll(
    &self,
    viewport_width: f32,
    viewport_height: f32,
    content_height: f32,
    scroll_y: f32,
  ) {
    self
      .inner
      .lock()
      .scroll
      .set_text_layout(viewport_width, viewport_height, content_height, scroll_y);
  }

  pub(crate) fn scroll_y(&self) -> f32 {
    self.inner.lock().scroll_y()
  }

  /// How tall the text with its padding is, as layout last recorded it: what
  /// the input's vertical scroll ranges over.
  pub(crate) fn scroll_content_height(&self) -> f32 {
    self.inner.lock().scroll.content_height()
  }

  /// The scroll a multiline input shows its text with, for the wheel and the
  /// scrollbar; a single-line input scrolls only with its caret.
  pub(crate) fn scroll_state(&self) -> Option<ScrollState> {
    let inner = self.inner.lock();
    (inner.overflow == TextInputOverflow::Multiline).then(|| inner.scroll.clone())
  }

  /// Takes a scroll by wheel or scrollbar since the last layout: from then
  /// on, layout leaves the text where it was scrolled instead of bringing
  /// the caret back, until the next edit or caret move. Returns whether the
  /// input was scrolled.
  pub(crate) fn take_user_scroll(&self) -> bool {
    let mut inner = self.inner.lock();
    let scrolled = inner.scroll.take_scroll_dirty();
    if scrolled {
      inner.follow_caret = false;
    }
    scrolled
  }

  pub(crate) fn follows_caret(&self) -> bool {
    self.inner.lock().follow_caret
  }

  pub(crate) fn set_unfocused_overflow_anchor(&self, anchor: TextInputOverflowAnchor) {
    let mut inner = self.inner.lock();
    if inner.unfocused_overflow_anchor == anchor {
      return;
    }
    inner.unfocused_overflow_anchor = anchor;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn unfocused_overflow_anchor(&self) -> TextInputOverflowAnchor {
    self.inner.lock().unfocused_overflow_anchor
  }

  pub(crate) fn set_overflow(&self, overflow: TextInputOverflow) {
    let mut inner = self.inner.lock();
    if inner.overflow == overflow {
      return;
    }
    inner.overflow = overflow;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn overflow(&self) -> TextInputOverflow {
    self.inner.lock().overflow
  }

  /// Sets whether a multiline input's lines wrap at its width.
  pub(crate) fn set_line_wrap(&self, wrap: bool) {
    let mut inner = self.inner.lock();
    if inner.line_wrap == wrap {
      return;
    }
    inner.line_wrap = wrap;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// Whether the input's lines wrap at its width: a multiline input's do unless it was told otherwise.
  pub(crate) fn wraps_lines(&self) -> bool {
    let inner = self.inner.lock();
    inner.overflow == TextInputOverflow::Multiline && inner.line_wrap
  }

  /// Sets the numbers and the bands drawn beside the lines.
  pub(crate) fn set_gutter(&self, gutter: Option<std::sync::Arc<crate::components::LineGutter>>) {
    self.inner.lock().gutter = gutter;
  }

  /// The numbers and the bands drawn beside the lines, if the input has them.
  pub(crate) fn gutter(&self) -> Option<std::sync::Arc<crate::components::LineGutter>> {
    self.inner.lock().gutter.clone()
  }

  pub(crate) fn set_rows(&self, min_rows: usize, max_rows: usize) {
    let min_rows = min_rows.max(1);
    let max_rows = max_rows.max(min_rows);
    let mut inner = self.inner.lock();
    if inner.overflow == TextInputOverflow::Multiline
      && inner.min_rows == Some(min_rows)
      && inner.max_rows == Some(max_rows)
    {
      return;
    }
    inner.overflow = TextInputOverflow::Multiline;
    inner.min_rows = Some(min_rows);
    inner.max_rows = Some(max_rows);
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn set_min_rows(&self, min_rows: usize) {
    let min_rows = min_rows.max(1);
    let mut inner = self.inner.lock();
    let next_max_rows = inner.max_rows.map(|max_rows| max_rows.max(min_rows));
    if inner.overflow == TextInputOverflow::Multiline
      && inner.min_rows == Some(min_rows)
      && inner.max_rows == next_max_rows
    {
      return;
    }
    inner.overflow = TextInputOverflow::Multiline;
    inner.min_rows = Some(min_rows);
    inner.max_rows = next_max_rows;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn set_max_rows(&self, max_rows: usize) {
    let max_rows = max_rows.max(1);
    let mut inner = self.inner.lock();
    let next_min_rows = inner.min_rows.map(|min_rows| min_rows.min(max_rows));
    if inner.overflow == TextInputOverflow::Multiline
      && inner.max_rows == Some(max_rows)
      && inner.min_rows == next_min_rows
    {
      return;
    }
    inner.overflow = TextInputOverflow::Multiline;
    inner.max_rows = Some(max_rows);
    inner.min_rows = next_min_rows;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn set_rows_exact(&self, rows: usize) {
    let rows = rows.max(1);
    let mut inner = self.inner.lock();
    if inner.overflow == TextInputOverflow::Multiline && inner.min_rows == Some(rows) && inner.max_rows == Some(rows) {
      return;
    }
    inner.overflow = TextInputOverflow::Multiline;
    inner.min_rows = Some(rows);
    inner.max_rows = Some(rows);
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  pub(crate) fn row_limits(&self) -> (Option<usize>, Option<usize>) {
    let inner = self.inner.lock();
    (inner.min_rows, inner.max_rows)
  }

  pub(crate) fn selection_ranges(&self) -> Vec<TextSelectionRange> {
    // A document draws the selection the page made in it.
    self.sync_document_selection();
    let value = self.value();
    let inner = self.inner.lock();
    // A composition is shown in place of the selection.
    if inner.composition.is_some() {
      return Vec::new();
    }
    let selected = selection_range_indices(&value, inner.selection_anchor, inner.caret);
    drop(inner);
    // What is selected of a document is its glyphs, as of any text that is read: not the room a box of code
    // keeps beside them. It may be several stretches, which a press with the platform's key held kept.
    #[cfg(feature = "markdown")]
    if self.is_document()
      && let Some(layout) = self.token_layout()
    {
      let mut ranges = self.document_kept(&value);
      ranges.extend(selected.map(|(start, end)| start..end));
      ranges.sort_by_key(|range| range.start);
      // What a document shows after a link's words is no part of its text, and is under no selection of it.
      return joined_rows(
        ranges
          .into_iter()
          .flat_map(|range| self.said(range))
          .flat_map(|range| layout.body_rows(range)),
      );
    }
    let Some((start, end)) = selected else {
      return Vec::new();
    };
    self.range_rects(start, end)
  }

  /// Where a fill behind the bytes `start..end` is drawn: as a selection of them is, and in a document over
  /// their glyphs alone, as over any text that is read.
  pub(crate) fn marked_rects(&self, start: usize, end: usize) -> Vec<TextSelectionRange> {
    #[cfg(feature = "markdown")]
    if self.is_document()
      && let Some(layout) = self.token_layout()
    {
      let len = self.value().len();
      // What a document shows after a link's words is no part of its text: no fill is behind it.
      return joined_rows(
        self
          .said(start.min(len)..end.min(len))
          .into_iter()
          .flat_map(|range| layout.body_rows(range)),
      );
    }
    self.range_rects(start, end)
  }

  /// Where the text from the byte `start` to the byte `end` is drawn: a rectangle for each row it is on, from
  /// the start of the text's box with the scroll taken off, as a selection of it would be.
  pub(crate) fn range_rects(&self, start: usize, end: usize) -> Vec<TextSelectionRange> {
    let value = self.value();
    let (start, end) = (
      clamp_to_char_boundary(&value, start.min(value.len())),
      clamp_to_char_boundary(&value, end.min(value.len())),
    );
    if start >= end {
      return Vec::new();
    }
    let decorated = self.token_layout();
    let inner = self.inner.lock();
    if let Some(layout) = decorated {
      return layout.selection(start..end, (inner.scroll_x, inner.scroll_y()));
    }
    selection_ranges_for_positions(
      &inner.caret_positions,
      None,
      start,
      end,
      inner.scroll_x,
      inner.scroll_y(),
    )
  }

  /// Sets the wavy lines drawn under ranges of the text.
  pub(crate) fn set_squiggles(&self, squiggles: Option<crate::components::InputSquiggles>) {
    let mut inner = self.inner.lock();
    if inner.squiggles == squiggles {
      return;
    }
    inner.squiggles = squiggles;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// The wavy lines to draw: none while the text is masked or an input method composes over it.
  pub(crate) fn squiggles(&self) -> Option<crate::components::InputSquiggles> {
    let inner = self.inner.lock();
    if inner.mask.is_some() || inner.composition.is_some() {
      return None;
    }
    inner.squiggles.clone()
  }

  /// Sets the fills drawn behind ranges of the text.
  pub(crate) fn set_highlights(&self, highlights: Arc<[crate::node::text_highlight::TextHighlight]>) {
    let mut inner = self.inner.lock();
    if inner.highlights == highlights {
      return;
    }
    inner.highlights = highlights;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// The fills to draw behind ranges of the text: none while the text is masked or an input method composes over
  /// it, as the ranges are of the value.
  pub(crate) fn highlights(&self) -> Arc<[crate::node::text_highlight::TextHighlight]> {
    let inner = self.inner.lock();
    if inner.mask.is_some() || inner.composition.is_some() {
      return Arc::from([]);
    }
    inner.highlights.clone()
  }

  /// How high the row is that a rectangle of [`Self::range_rects`] at `y` is in: the row's own in a layout of
  /// styled text, where a heading's rows are higher than body text's, and the input's line otherwise.
  pub(crate) fn row_height_at(&self, y: f32) -> f32 {
    match self.token_layout() {
      Some(layout) => layout.row_height(y + self.scroll_y()),
      None => self.inner.lock().caret_height,
    }
  }

  /// Sets what is drawn after the end of the text while the caret is there.
  pub(crate) fn set_ghost(&self, ghost: Option<crate::components::InputGhost>) {
    let mut inner = self.inner.lock();
    if inner.ghost == ghost {
      return;
    }
    inner.ghost = ghost;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// The suggestion to draw: while the input has the focus and holds text, with the caret at its end and
  /// nothing selected, in a plain input that is neither masked nor composed over.
  pub(crate) fn shown_ghost(&self) -> Option<crate::components::InputGhost> {
    let value = self.value();
    let inner = self.inner.lock();
    let shown = inner.focused
      && inner.mask.is_none()
      && inner.composition.is_none()
      && inner.token_layout.is_none()
      && !value.is_empty()
      && inner.caret == value.len()
      && selection_range_indices(&value, inner.selection_anchor, inner.caret).is_none();
    inner.ghost.clone().filter(|ghost| shown && !ghost.text.is_empty())
  }

  /// Sets what the empty paragraphs say.
  pub(crate) fn set_block_placeholder(&self, placeholder: Option<crate::components::InputBlockPlaceholder>) {
    let mut inner = self.inner.lock();
    if inner.block_placeholder == placeholder {
      return;
    }
    inner.block_placeholder = placeholder;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// Sets whether the placeholder is drawn after the tokens while nothing is typed after them.
  pub(crate) fn set_placeholder_after_tokens(&self, after: bool) {
    let mut inner = self.inner.lock();
    if inner.placeholder_after_tokens == after {
      return;
    }
    inner.placeholder_after_tokens = after;
    drop(inner);
    self.mark_layout_dirty_keeping_scroll();
  }

  /// The placeholder to draw after the tokens, where told: while the text holds a token and nothing but spaces
  /// after the last one, neither masked nor composed over. It is drawn where the caret at the end of the text
  /// stands, and is no part of the value.
  pub(crate) fn shown_placeholder_after_tokens(&self) -> Option<String> {
    let value = self.value();
    {
      let inner = self.inner.lock();
      if !inner.placeholder_after_tokens || inner.mask.is_some() || inner.composition.is_some() || value.is_empty() {
        return None;
      }
    }
    let tokens = self.tokens()?;
    let last = tokens.tokens.iter().map(|token| token.range.end).max()?;
    if !value.get(last..).is_some_and(|after| after.trim().is_empty()) {
      return None;
    }
    self.placeholder().filter(|placeholder| !placeholder.is_empty())
  }

  /// What the empty paragraphs say, and those it is drawn in, by their place among the paragraphs and the byte
  /// they are at: the one the caret is in while the input has the focus and nothing is selected, or every empty
  /// one where told. None while the input's own placeholder is drawn, while it is masked or an input method
  /// composes, and in an input of one line.
  pub(crate) fn shown_block_placeholder(&self) -> Option<ShownBlockPlaceholder> {
    if self.is_showing_placeholder() {
      return None;
    }
    let value = self.value();
    let inner = self.inner.lock();
    let placeholder = inner.block_placeholder.clone()?;
    if placeholder.text.is_empty()
      || inner.mask.is_some()
      || inner.composition.is_some()
      || inner.overflow != TextInputOverflow::Multiline
    {
      return None;
    }
    let caret = (inner.focused && selection_range_indices(&value, inner.selection_anchor, inner.caret).is_none())
      .then_some(inner.caret);
    drop(inner);
    // Paragraphs are a styled input's, which the `markdown` feature brings.
    #[cfg(feature = "markdown")]
    let paragraphs = crate::components::styled_text::paragraph_ranges(&value);
    #[cfg(not(feature = "markdown"))]
    let paragraphs: Vec<std::ops::Range<usize>> = Vec::new();
    let empty = paragraphs
      .into_iter()
      .enumerate()
      .filter(|(_, range)| range.is_empty())
      .filter(|(_, range)| placeholder.every || caret == Some(range.start))
      .map(|(index, range)| (index, range.start))
      .collect::<Vec<_>>();
    (!empty.is_empty()).then_some((placeholder.text, empty))
  }

  pub(crate) fn set_focused(&self, focused: bool) {
    let mut inner = self.inner.lock();
    if inner.focused == focused {
      return;
    }
    inner.focused = focused;
    // A composition belongs to the focused input; leaving it cancels it.
    if !focused {
      inner.composition = None;
    }
    // An input told so has all its text selected as the focus comes: what is typed takes its place. A press
    // that brings the focus then puts the caret where it is.
    if focused && inner.select_on_focus && inner.mask.is_none() {
      let end = self.value.with_untracked(String::len);
      inner.selection_anchor = (end > 0).then_some(0);
      inner.caret = end;
      inner.token_affinity = None;
    }
    drop(inner);
    // Taking the focus shows the caret; losing it leaves the text where it is.
    if focused {
      self.mark_layout_dirty();
    } else {
      self.mark_layout_dirty_keeping_scroll();
    }
  }

  pub(crate) fn is_focused(&self) -> bool {
    self.inner.lock().focused
  }
}

/// What the empty paragraphs say, and those it is drawn in: each by its place among the paragraphs and the byte it
/// starts at.
pub(crate) type ShownBlockPlaceholder = (std::sync::Arc<str>, Vec<(usize, usize)>);

/// `rows` with those that meet on a row as one: the parts of a text on either side of a mark that draws nothing
/// are one stretch of it.
#[cfg(feature = "markdown")]
fn joined_rows(rows: impl Iterator<Item = TextSelectionRange>) -> Vec<TextSelectionRange> {
  let mut joined: Vec<TextSelectionRange> = Vec::new();
  for row in rows {
    match joined.last_mut() {
      Some(last) if last.y == row.y && (last.x + last.width - row.x).abs() < 0.5 => {
        last.width = row.x + row.width - last.x;
      }
      _ => joined.push(row),
    }
  }
  joined
}
