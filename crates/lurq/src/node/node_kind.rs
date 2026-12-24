use std::sync::{
  Arc, Mutex,
  atomic::{AtomicBool, Ordering},
};

pub(crate) use crate::node::select_state::{SelectChangeCallback, SelectState};
use crate::{
  app::{
    events::{KeyboardEvent, TextInputEvent},
    theme::{ThemePalette, ThemeTypography, TypographyStyle},
  },
  core::Signal,
  layout::{
    layout_kind::ScrollState,
    text_style::{TextAlign, TextStyle},
  },
  node::{
    CheckboxStyle, EventHandler, IntoTextInputEventHandler, SliderPartStyle, TextColor, TextTransformMode,
    text_selection::{
      CaretPosition, CaretPositions, TextSelectionRange, caret_x_for_index, caret_y_for_index, clamp_to_char_boundary,
      closest_caret_on_adjacent_row, closest_caret_to_point, line_bounds, next_char_boundary, next_delete_boundary,
      next_word_boundary, previous_char_boundary, previous_delete_boundary, previous_word_boundary,
      selection_range_indices, selection_ranges_for_positions, trailing_break_len, trailing_break_row_y,
      word_selection_bounds,
    },
  },
};

mod checkbox;
mod slider;
pub(crate) mod text_input;

pub(crate) use checkbox::CheckboxState;
pub(crate) use slider::{SliderAxis, SliderChangeHandler, SliderPartRect, SliderState, SliderThumb};
pub(crate) use text_input::{EmptyRows, InputHistory, TextInputState, WeakTextInputState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextInputOverflow {
  Multiline,
  #[default]
  Scroll,
}

/// The on-screen keyboard a text input asks for, on a platform that has kinds of them: a phone shows digits
/// for a number and an `@` key for an email address. Elsewhere it changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardKind {
  /// Letters, with the rest a switch away.
  #[default]
  Text,
  Email,
  Url,
  /// Digits only: a PIN, a code.
  Number,
  /// Digits and a decimal point.
  Decimal,
  Phone,
  /// Letters with a key that says Search.
  Search,
  /// No keyboard on the screen: a field whose value is chosen from what a tap of it opens (a date, a time), which
  /// a keyboard over it would hide. A keyboard attached to the device types into it all the same.
  None,
}

/// What a text input holds, for a platform that fills inputs in from what it knows of the person: a phone
/// offers their email addresses above the keyboard, a saved password, the code from a message that just came.
/// Elsewhere it changes nothing.
///
/// Without one, an input that asks for an email, a phone or a URL keyboard says it holds that, and a masked
/// input that it holds a password.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentKind {
  /// Whatever the keyboard and the mask say.
  #[default]
  Auto,
  /// Nothing the platform should offer to fill in.
  None,
  Name,
  Email,
  Username,
  Password,
  /// A password being chosen: the platform may suggest a strong one.
  NewPassword,
  /// A code sent to the person to prove who they are.
  OneTimeCode,
  Phone,
  Url,
}

/// When a text input that takes the focus is scrolled into view by the scroll containers round it.
///
/// A focus the app asks for ([`Ctx::focus`](crate::app::ctx::Ctx::focus), a controller's `focus`,
/// [`ElementHandle::focus`](crate::app::ElementHandle::focus)) moves no scroll by itself: an input on a page is
/// read where the page stands, and one taller than the page would jump to its edge. On a phone the keyboard that
/// comes up may cover the input, and there it is brought over it. Tab and Shift+Tab show the input they come to
/// whatever this says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealOnFocus {
  /// Where the on-screen keyboard is up, or comes up over the input: never on a platform that has none.
  #[default]
  WithKeyboard,
  /// Every time the app gives it the focus, and with the keyboard too.
  Always,
  /// Neither by a focus nor by the keyboard: the app scrolls to it itself, where it wants to.
  Never,
}

/// What the on-screen keyboard's Return key says, on a platform that labels it. The key sends Enter whatever
/// it says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReturnKey {
  #[default]
  Default,
  Done,
  Go,
  Next,
  Search,
  Send,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextInputOverflowAnchor {
  #[default]
  Start,
  End,
}

/// What a text that does not fit its room on its one line does: cut where its room ends, or end in an ellipsis
/// where it gives way. With an ellipsis it is cut at its end, keeping its start (`module/customer-billing-…`), at its
/// start, keeping its end (`…-billing-portal-v2-2`), or in its middle, keeping both (`module/cust…portal-v2-2`): a
/// path whose last folder tells it apart, a numbered name, a file name with its extension read whole at their ends.
/// The start and the end are those of the text's order: on the right and the left of a text that runs right to left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextOverflow {
  #[default]
  Clip,
  /// Cut at its end, in an ellipsis.
  Elipsis,
  /// Cut at its start: an ellipsis, then as much of its end as fits.
  ElipsisStart,
  /// Cut in its middle: as much of its start and its end as fit, about as much of each, an ellipsis between them.
  ElipsisMiddle,
}

impl TextOverflow {
  /// Whether a text that does not fit ends in an ellipsis, at its end, its start or its middle: it keeps to one line.
  pub fn is_ellipsis(self) -> bool {
    self != Self::Clip
  }
}

/// An image a node waits for from the decoded-image cache.
#[cfg(feature = "image")]
pub(crate) struct LoadingImage {
  pub(crate) key: crate::images::ImageKey,
  pub(crate) cap: Option<crate::images::ImageSizeCap>,
  pub(crate) source: crate::images::ImageSource,
  pub(crate) fit: crate::node::BackgroundSize,
  pub(crate) error_view: Option<crate::node::node_kind::ErrorViewCallback>,
  /// What builds the placeholder again, for an image asked for anew after it failed: the node's children were
  /// the error view meanwhile.
  pub(crate) placeholder_view: Option<crate::node::node_kind::PlaceholderViewCallback>,
  /// The error view was built: the decode failed and the children show it.
  pub(crate) failed: bool,
}

/// A clone is a new node that waits for the cache (a retained child put
/// back into a re-rendered parent), so it counts as built for the walk that
/// resolves loading images.
#[cfg(feature = "image")]
impl Clone for LoadingImage {
  fn clone(&self) -> Self {
    crate::app::runtime::note_loading_image_built();
    Self {
      key: self.key,
      cap: self.cap,
      source: self.source.clone(),
      fit: self.fit,
      error_view: self.error_view.clone(),
      placeholder_view: self.placeholder_view.clone(),
      failed: self.failed,
    }
  }
}

/// Builds what an image node shows once its decode failed.
#[cfg(feature = "image")]
pub(crate) type ErrorViewCallback = Arc<dyn Fn(&crate::images::ImageDecodeError) -> crate::node::Element + Send + Sync>;

/// Builds what an image node shows while its decode runs.
#[cfg(feature = "image")]
pub(crate) type PlaceholderViewCallback = Arc<dyn Fn() -> crate::node::Element + Send + Sync>;

#[derive(Clone)]
pub(crate) enum NodeKind {
  Empty,
  #[cfg(feature = "canvas")]
  Canvas {
    canvas: crate::canvas::CanvasHandle,
    /// What draws it, and the key it draws for: called when the key changes and when its size or scale does.
    painter: Option<crate::canvas::CanvasPainter>,
  },
  Text {
    state: TextState,
    style: TextStyleSource,
    transform_mode: TextTransformMode,
  },
  RichText {
    state: TextState,
    spans: Vec<crate::layout::quad::RichTextSpan>,
    transform_mode: TextTransformMode,
    /// Spans drawn as presentation, not part of the text (a link's isolate
    /// marks and trailing runs): left out of copied and inspected text and
    /// of selection highlights. Sorted span index ranges.
    generated: std::sync::Arc<[std::ops::Range<usize>]>,
  },
  /// A link inside its parent `RichText` paragraph; see
  /// [`crate::node::inline_link`].
  #[cfg(feature = "markdown")]
  InlineLink {
    link: crate::node::inline_link::InlineLink,
  },
  TextInput {
    state: TextInputState,
    style: TextStyle,
    /// Boxed: most inputs have none, and every node is as large as its
    /// largest kind (see `size_budget`).
    placeholder_style: Option<Box<TextStyle>>,
  },
  Checkbox {
    state: CheckboxState,
  },
  Slider {
    state: SliderState,
  },
  Select {
    state: SelectState,
  },
  #[cfg(feature = "raster")]
  Image {
    data: crate::images::ImageData,
    /// How the pixels fill the node's box; `Stretch` fills it as the box
    /// is sized.
    fit: crate::node::BackgroundSize,
  },
  /// An image decoded at runtime that has not been resolved yet: the
  /// runtime asks the decoded-image cache each pass and turns the node into
  /// an `Image` once the pixels are there. Its children are the placeholder
  /// while loading, or the error view once failed.
  #[cfg(feature = "image")]
  LoadingImage {
    request: Box<LoadingImage>,
  },
  #[cfg(feature = "raster")]
  Video {
    data: crate::images::ImageData,
    fit: crate::node::BackgroundSize,
  },
  #[cfg(feature = "image")]
  ResourceImage {
    path: Arc<str>,
    /// How the pixels fill the node's box once they are loaded.
    fit: crate::node::BackgroundSize,
  },
  #[cfg(feature = "canvas")]
  Svg {
    data: crate::svg::SvgData,
  },
  #[cfg(all(feature = "canvas", feature = "http"))]
  ResourceSvg {
    path: Arc<str>,
  },
}

impl NodeKind {
  /// Whether a node of this kind is painted differently under the pointer, whatever `hovered` style it has: a
  /// checkbox's box, a slider's parts, a select's trigger, a link's look in its paragraph. A hover that shows
  /// nothing draws no frame, so every kind is listed and a new one has to say which it is.
  pub(crate) fn paints_hover(&self) -> bool {
    match self {
      Self::Checkbox { .. } | Self::Slider { .. } | Self::Select { .. } => true,
      #[cfg(feature = "markdown")]
      Self::InlineLink { .. } => true,
      Self::Empty | Self::Text { .. } | Self::TextInput { .. } => false,
      #[cfg(feature = "canvas")]
      Self::Canvas { .. } => false,
      Self::RichText { .. } => false,
      #[cfg(feature = "raster")]
      Self::Image { .. } | Self::Video { .. } => false,
      #[cfg(feature = "image")]
      Self::LoadingImage { .. } | Self::ResourceImage { .. } => false,
      #[cfg(feature = "canvas")]
      Self::Svg { .. } => false,
      #[cfg(all(feature = "canvas", feature = "http"))]
      Self::ResourceSvg { .. } => false,
    }
  }
}

#[derive(Clone, PartialEq)]
pub(crate) struct TextStyleSource {
  base: TextStyleBase,
  color: Option<TextColor>,
  text_align: Option<TextAlign>,
  /// What few texts set. Boxed: a text's style is part of every node, whose size is budgeted
  /// (`size_budget.rs`).
  rare: Option<Box<RareTextStyle>>,
}

#[derive(Clone, Default, PartialEq)]
struct RareTextStyle {
  letter_spacing: Option<f32>,
  font_features: Option<crate::layout::text_style::FontFeatures>,
  shadow: Option<crate::layout::text_style::TextShadow>,
  underline: Option<crate::layout::text_style::TextUnderline>,
  strikethrough: Option<crate::layout::text_style::TextStrikethrough>,
  /// The most lines the text is laid out in; see `Text::max_lines`.
  max_lines: Option<u32>,
}

#[derive(Clone, PartialEq)]
enum TextStyleBase {
  Default,
  Typography(TypographyStyle),
  Explicit(TextStyle),
}

impl TextStyleSource {
  pub(crate) fn default_style() -> Self {
    Self {
      base: TextStyleBase::Default,
      color: None,
      text_align: None,
      rare: None,
    }
  }

  pub(crate) fn explicit(style: TextStyle) -> Self {
    Self {
      base: TextStyleBase::Explicit(style),
      color: None,
      text_align: None,
      rare: None,
    }
  }

  pub(crate) fn set_variant(&mut self, style: impl Into<TypographyStyle>) {
    self.base = TextStyleBase::Typography(style.into());
  }

  pub(crate) fn set_color(&mut self, color: impl Into<TextColor>) {
    self.color = Some(color.into());
  }

  /// Whether the text names its color: one set on it, or the color of the
  /// style it was built from where that is not the default text color. A
  /// style that keeps the default color names none, as a typography style
  /// that keeps it names none for the theme's foreground. A text that names
  /// no color takes the foreground above it.
  pub(crate) fn names_color(&self) -> bool {
    self.color.is_some()
      || matches!(&self.base, TextStyleBase::Explicit(style) if style.color != crate::layout::text_style::DEFAULT_TEXT_COLOR)
  }

  pub(crate) fn set_text_align(&mut self, align: impl Into<TextAlign>) {
    self.text_align = Some(align.into());
  }

  pub(crate) fn set_letter_spacing(&mut self, letter_spacing: f32) {
    self.rare_mut().letter_spacing = Some(letter_spacing);
  }

  pub(crate) fn set_font_features(&mut self, font_features: crate::layout::text_style::FontFeatures) {
    self.rare_mut().font_features = Some(font_features);
  }

  pub(crate) fn set_shadow(&mut self, shadow: crate::layout::text_style::TextShadow) {
    self.rare_mut().shadow = Some(shadow);
  }

  fn rare_mut(&mut self) -> &mut RareTextStyle {
    self.rare.get_or_insert_with(Box::default)
  }

  pub(crate) fn set_underline(&mut self, underline: crate::layout::text_style::TextUnderline) {
    self.rare_mut().underline = Some(underline);
  }

  pub(crate) fn set_strikethrough(&mut self, strikethrough: crate::layout::text_style::TextStrikethrough) {
    self.rare_mut().strikethrough = Some(strikethrough);
  }

  pub(crate) fn set_max_lines(&mut self, max_lines: u32) {
    self.rare_mut().max_lines = Some(max_lines);
  }

  pub(crate) fn max_lines(&self) -> Option<u32> {
    self.rare.as_ref().and_then(|rare| rare.max_lines)
  }

  pub(crate) fn resolve(&self, typography: &ThemeTypography, palette: &ThemePalette) -> TextStyle {
    let mut style = match &self.base {
      TextStyleBase::Default => typography.default_style().clone(),
      TextStyleBase::Typography(style) => typography.resolve_or_default(*style),
      TextStyleBase::Explicit(style) => style.clone(),
    };
    // A style that keeps the default text color names none: the theme's foreground is its color.
    style.color = palette.text_color(&style);
    if let Some(color) = self.color.as_ref().and_then(|color| color.resolve(palette)) {
      style.color = color;
    }
    if let Some(text_align) = self.text_align {
      style.text_align = text_align;
    }
    if let Some(rare) = &self.rare {
      if let Some(letter_spacing) = rare.letter_spacing {
        style.letter_spacing = letter_spacing;
      }
      if let Some(font_features) = &rare.font_features {
        style.font_features = font_features.clone();
      }
      if let Some(shadow) = rare.shadow {
        style.shadow = Some(shadow);
      }
      if let Some(underline) = rare.underline {
        style.underline = Some(underline);
      }
      if let Some(strikethrough) = rare.strikethrough {
        style.strikethrough = Some(strikethrough);
      }
    }
    style
  }
}

#[derive(Clone)]
pub(crate) struct TextState {
  inner: Arc<Mutex<TextInner>>,
}

/// How many times a text's state took another layout than it held: a cached tree prepared after it last moved
/// holds what its texts show while this stays where it was.
static TEXT_STATE_WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Counts a text state that took another layout.
pub(crate) fn note_text_state_write() {
  TEXT_STATE_WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// How many times a text state took another layout, so far.
pub(crate) fn text_state_writes() -> u64 {
  TEXT_STATE_WRITES.load(std::sync::atomic::Ordering::Relaxed)
}

/// The carets of a text's painted layout: in device pixels, `scale` of
/// them per logical pixel. The paint shapes a text at the display scale,
/// and the carets stay in its pixels; a point is scaled into them and a
/// highlight out of them when asked, so a relayout of a large text at a
/// fractional scale copies nothing.
#[derive(Clone)]
pub(crate) struct PaintedCarets {
  pub(crate) positions: CaretPositions,
  pub(crate) scale: f32,
}

impl PaintedCarets {
  /// The carets of a text that was not laid out yet: one at its start.
  fn unmeasured() -> Self {
    Self {
      positions: vec![CaretPosition {
        index: 0,
        x: 0.0,
        y: 0.0,
      }]
      .into(),
      scale: 1.0,
    }
  }
}

struct TextInner {
  selectable: bool,
  /// Inspectors show `REDACTED` instead of the content (`Text::sensitive`).
  sensitive: bool,
  caret: usize,
  selection_anchor: Option<usize>,
  /// The selections made before the one that is being made, which a press with the platform's key held kept:
  /// their bytes, in the order they were made.
  kept: Vec<(usize, usize)>,
  carets: PaintedCarets,
  /// Where the text's first line sits below the top of its box, as painted,
  /// in logical pixels.
  text_top: f32,
  display_text: Option<Arc<str>>,
  render_wrap: bool,
  /// How wide what is drawn of a text cut with an ellipsis is: see `TextOutput::drawn_width`.
  drawn_width: Option<f32>,
  /// Fills behind ranges of the text (`Text::highlights`).
  highlights: Arc<[crate::node::text_highlight::TextHighlight]>,
  /// How a rich text is set by the engine of a text input, where it is: see [`crate::node::typeset`].
  typeset: Option<Arc<crate::node::typeset::Typeset>>,
  /// What says the byte of the text at a point of its box, in place of the painted carets: the text is drawn by
  /// something that knows its own rows, a text input that is a document.
  locator: Option<TextLocator>,
}

/// The byte of a text at a point of its box, where what draws the text can say it.
pub(crate) type TextLocator = Arc<dyn Fn(f32, f32) -> Option<usize> + Send + Sync>;

impl TextInner {
  /// The parts of the lines that bytes `start..end` of `value` cover, in
  /// logical pixels in the text's box.
  fn line_ranges(&self, value: &str, start: usize, end: usize) -> Vec<TextSelectionRange> {
    let scale = self.carets.scale;
    selection_ranges_for_positions(&self.carets.positions, Some(value), start, end, 0.0, 0.0)
      .into_iter()
      .map(|range| TextSelectionRange {
        x: range.x / scale,
        y: range.y / scale + self.text_top,
        width: range.width / scale,
      })
      .collect()
  }
}

impl TextState {
  pub(crate) fn new() -> Self {
    Self {
      inner: Arc::new(Mutex::new(TextInner {
        selectable: false,
        sensitive: false,
        caret: 0,
        selection_anchor: None,
        kept: Vec::new(),
        carets: PaintedCarets::unmeasured(),
        text_top: 0.0,
        display_text: None,
        render_wrap: false,
        drawn_width: None,
        highlights: Arc::from([]),
        typeset: None,
        locator: None,
      })),
    }
  }

  /// What says the byte at a point of the text's box, in place of the painted carets.
  pub(crate) fn set_locator(&self, locator: Option<TextLocator>) {
    self.inner.lock().unwrap().locator = locator;
  }

  /// Takes the selection `old` has, where this text is selectable: the text drawn again keeps what was selected.
  pub(crate) fn copy_selection_from(&self, old: &Self) {
    if Arc::ptr_eq(&self.inner, &old.inner) {
      return;
    }
    let (caret, anchor, kept) = {
      let old = old.inner.lock().unwrap();
      (old.caret, old.selection_anchor, old.kept.clone())
    };
    let mut inner = self.inner.lock().unwrap();
    if inner.selectable {
      (inner.caret, inner.selection_anchor, inner.kept) = (caret, anchor, kept);
    }
  }

  /// Keeps the selection that is made beside the one that is made next: what a press with the platform's key
  /// held does in a text that has one, so that two stretches of one text are selected at once.
  pub(crate) fn keep_selection(&self, value: &str) {
    let mut inner = self.inner.lock().unwrap();
    if let Some(selected) = selection_range_indices(value, inner.selection_anchor, inner.caret) {
      inner.kept.push(selected);
    }
  }

  /// Forgets the selections kept beside the one that is made: a press without the key starts over.
  pub(crate) fn forget_kept(&self) {
    self.inner.lock().unwrap().kept.clear();
  }

  /// The selections kept beside the one that is made, as bytes of `value`.
  pub(crate) fn kept_ranges(&self, value: &str) -> Vec<std::ops::Range<usize>> {
    let inner = self.inner.lock().unwrap();
    inner
      .kept
      .iter()
      .map(|(start, end)| clamp_to_char_boundary(value, *start)..clamp_to_char_boundary(value, *end))
      .filter(|range| range.start < range.end)
      .collect()
  }

  /// Every selected stretch of `value`, in the order of the text: those kept and the one that is made, joined
  /// where they meet.
  pub(crate) fn selected_ranges(&self, value: &str) -> Vec<std::ops::Range<usize>> {
    let mut ranges = self.kept_ranges(value);
    ranges.extend(self.selected_range(value));
    ranges.sort_by_key(|range| range.start);
    let mut joined: Vec<std::ops::Range<usize>> = Vec::new();
    for range in ranges {
      match joined.last_mut() {
        Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
        _ => joined.push(range),
      }
    }
    joined
  }

  /// The caret and where the selection started, as they are.
  pub(crate) fn selection_ends(&self) -> (usize, Option<usize>) {
    let inner = self.inner.lock().unwrap();
    (inner.caret, inner.selection_anchor)
  }

  /// Sets the rich text by the engine of a text input, or by the glyph engine's rich text again.
  pub(crate) fn set_typeset(&self, typeset: Option<Arc<crate::node::typeset::Typeset>>) {
    self.inner.lock().unwrap().typeset = typeset;
  }

  /// How the rich text is set by the engine of a text input, where it is.
  pub(crate) fn typeset(&self) -> Option<Arc<crate::node::typeset::Typeset>> {
    self.inner.lock().unwrap().typeset.clone()
  }

  pub(crate) fn set_selectable(&self, selectable: bool) {
    let mut inner = self.inner.lock().unwrap();
    inner.selectable = selectable;
    if !selectable {
      inner.selection_anchor = None;
      inner.caret = 0;
    }
  }

  pub(crate) fn selectable(&self) -> bool {
    self.inner.lock().unwrap().selectable
  }

  pub(crate) fn set_highlights(&self, highlights: Arc<[crate::node::text_highlight::TextHighlight]>) {
    self.inner.lock().unwrap().highlights = highlights;
  }

  /// Whether layout measures the carets of the painted text: a selection
  /// and highlights are drawn from them.
  pub(crate) fn measures_carets(&self) -> bool {
    let inner = self.inner.lock().unwrap();
    inner.selectable || !inner.highlights.is_empty()
  }

  pub(crate) fn set_sensitive(&self) {
    self.inner.lock().unwrap().sensitive = true;
  }

  pub(crate) fn is_sensitive(&self) -> bool {
    self.inner.lock().unwrap().sensitive
  }

  pub(crate) fn update_selection_to_point(&self, value: &str, x: f32, y: f32) {
    if !self.selectable() {
      return;
    }
    let caret = self.caret_index_at_point(value, x, y);
    self.inner.lock().unwrap().caret = caret;
  }

  /// The byte the selection ends at: where the text was last pressed, or dragged to.
  #[cfg_attr(not(feature = "markdown"), allow(dead_code))]
  pub(crate) fn caret(&self) -> usize {
    self.inner.lock().unwrap().caret
  }

  pub(crate) fn clear_selection_at_point(&self, value: &str, x: f32, y: f32) {
    let caret = self.caret_index_at_point(value, x, y);
    let mut inner = self.inner.lock().unwrap();
    inner.caret = caret;
    inner.selection_anchor = None;
    inner.kept.clear();
  }

  pub(crate) fn clear_selection(&self) {
    let mut inner = self.inner.lock().unwrap();
    inner.selection_anchor = None;
    inner.kept.clear();
  }

  pub(crate) fn set_selection_indices(&self, value: &str, anchor: usize, caret: usize) {
    if !self.selectable() {
      return;
    }
    let mut inner = self.inner.lock().unwrap();
    inner.selection_anchor = Some(clamp_to_char_boundary(value, anchor));
    inner.caret = clamp_to_char_boundary(value, caret);
  }

  pub(crate) fn select_word_at_point(&self, value: &str, x: f32, y: f32) {
    if !self.selectable() {
      return;
    }
    let caret = self.caret_index_at_point(value, x, y);
    let (start, end) = word_selection_bounds(value, caret);
    let mut inner = self.inner.lock().unwrap();
    inner.selection_anchor = Some(start);
    inner.caret = end;
  }

  pub(crate) fn select_line_at_point(&self, value: &str, x: f32, y: f32) {
    if !self.selectable() {
      return;
    }
    let caret = self.caret_index_at_point(value, x, y);
    let (start, end) = line_bounds(value, caret);
    let mut inner = self.inner.lock().unwrap();
    inner.selection_anchor = Some(start);
    inner.caret = end;
  }

  pub(crate) fn has_selection(&self, value: &str) -> bool {
    let inner = self.inner.lock().unwrap();
    !inner.kept.is_empty() || selection_range_indices(value, inner.selection_anchor, inner.caret).is_some()
  }

  /// Where the selection started, if one is in progress or made.
  pub(crate) fn selection_anchor(&self) -> Option<usize> {
    self.inner.lock().unwrap().selection_anchor
  }

  /// What is selected of `value`: each selected stretch on a line of its own.
  pub(crate) fn selected_text(&self, value: &str) -> Option<String> {
    let ranges = self.selected_ranges(value);
    (!ranges.is_empty()).then(|| {
      ranges
        .into_iter()
        .map(|range| &value[range])
        .collect::<Vec<_>>()
        .join("\n")
    })
  }

  /// The selected bytes of `value`.
  pub(crate) fn selected_range(&self, value: &str) -> Option<std::ops::Range<usize>> {
    let inner = self.inner.lock().unwrap();
    let (start, end) = selection_range_indices(value, inner.selection_anchor, inner.caret)?;
    Some(start..end)
  }

  pub(crate) fn selection_ranges(&self, value: &str) -> Vec<TextSelectionRange> {
    if !self.selectable() {
      return Vec::new();
    }
    let ranges = self.selected_ranges(value);
    let inner = self.inner.lock().unwrap();
    ranges
      .into_iter()
      .flat_map(|range| inner.line_ranges(value, range.start, range.end))
      .collect()
  }

  /// Each highlight with the parts of the lines it covers, in logical pixels
  /// in the text's box, in the order given.
  pub(crate) fn highlight_ranges(
    &self,
    value: &str,
  ) -> Vec<(crate::node::text_highlight::TextHighlight, Vec<TextSelectionRange>)> {
    let inner = self.inner.lock().unwrap();
    inner
      .highlights
      .iter()
      .filter_map(|highlight| {
        let start = clamp_to_char_boundary(value, highlight.range.start);
        let end = clamp_to_char_boundary(value, highlight.range.end);
        (start < end).then(|| (highlight.clone(), inner.line_ranges(value, start, end)))
      })
      .collect()
  }

  /// The parts of the lines that bytes `range` of `value` cover, in logical
  /// pixels in the text's box: where a range is drawn, to scroll it into view.
  pub(crate) fn range_lines(&self, value: &str, range: std::ops::Range<usize>) -> Vec<TextSelectionRange> {
    let start = clamp_to_char_boundary(value, range.start);
    let end = clamp_to_char_boundary(value, range.end);
    if start >= end {
      return Vec::new();
    }
    self.inner.lock().unwrap().line_ranges(value, start, end)
  }

  /// Writes what laying the text out under one set of constraints produced:
  /// the string to draw instead of the content, whether the renderer wraps,
  /// and, for selectable text, the carets of the painted layout (`None`
  /// keeps the current ones) and where its first line sits in the box.
  pub(crate) fn set_layout_output(
    &self,
    display_text: Option<&Arc<str>>,
    render_wrap: bool,
    carets: Option<&PaintedCarets>,
    text_top: f32,
    drawn_width: Option<f32>,
  ) {
    let mut inner = self.inner.lock().unwrap();
    let mut changed = inner.render_wrap != render_wrap || inner.text_top != text_top;
    inner.drawn_width = drawn_width;
    // Serving a cached layout usually writes back what the state already
    // holds; skip the reference-count traffic then.
    if inner.display_text.as_ref().map(Arc::as_ptr) != display_text.map(Arc::as_ptr) {
      inner.display_text = display_text.cloned();
      changed = true;
    }
    inner.render_wrap = render_wrap;
    inner.text_top = text_top;
    if let Some(carets) = carets {
      changed |= !inner.carets.positions.same(&carets.positions) || inner.carets.scale != carets.scale;
      inner.carets = carets.clone();
    }
    if changed {
      note_text_state_write();
    }
  }

  /// How wide what the last layout drew of a text cut with an ellipsis is; `None` for one drawn whole.
  pub(crate) fn drawn_width(&self) -> Option<f32> {
    self.inner.lock().unwrap().drawn_width
  }

  pub(crate) fn display_text(&self) -> Option<Arc<str>> {
    self.inner.lock().unwrap().display_text.clone()
  }

  pub(crate) fn render_wrap(&self) -> bool {
    self.inner.lock().unwrap().render_wrap
  }

  pub(crate) fn copy_runtime_state_from(&self, old: &Self, value: &str, preserve_display_text: bool) {
    if Arc::ptr_eq(&self.inner, &old.inner) {
      return;
    }
    let old_inner = old.inner.lock().unwrap();
    let selectable = self.selectable();
    let len = value.len();
    let mut inner = self.inner.lock().unwrap();
    inner.selectable = selectable;
    (inner.display_text, inner.drawn_width) = if preserve_display_text {
      (old_inner.display_text.clone(), old_inner.drawn_width)
    } else {
      (None, None)
    };
    inner.render_wrap = old_inner.render_wrap;
    inner.text_top = old_inner.text_top;
    if selectable {
      inner.caret = old_inner.caret.min(len);
      inner.selection_anchor = old_inner.selection_anchor.map(|anchor| anchor.min(len));
    } else {
      inner.caret = 0;
      inner.selection_anchor = None;
    }
    if selectable || !inner.highlights.is_empty() {
      inner.carets = old_inner.carets.clone();
    }
  }

  /// The caret nearest to `(x, y)` in the text's box, in logical pixels.
  pub(crate) fn caret_index_at_point(&self, value: &str, x: f32, y: f32) -> usize {
    // Asked with the state unlocked: what draws the text reads its own.
    let locator = self.inner.lock().unwrap().locator.clone();
    if let Some(byte) = locator.and_then(|locate| locate(x, y)) {
      return clamp_to_char_boundary(value, byte.min(value.len()));
    }
    let inner = self.inner.lock().unwrap();
    let scale = inner.carets.scale;
    clamp_to_char_boundary(
      value,
      closest_caret_to_point(&inner.carets.positions, x * scale, (y - inner.text_top) * scale),
    )
  }
}
