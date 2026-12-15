//! Links in a Markdown document: what the app is told about each link and
//! how it asks for a link to be shown ([`MarkdownLinkPresentation`]). What
//! puts them into the document's text is `presented`.

use std::sync::Arc;

use crate::{
  app::theme::{MarkdownFocusRing, MarkdownInlineStyle, MarkdownLinkState, ThemeMarkdown},
  node::{CursorIcon, border::BorderRadius, inline_link::InlineLinkLook},
};

/// A jump to an anchor of the document: a footnote, or the way back from it.
pub(crate) type MarkdownJump = Arc<dyn Fn(&str) + Send + Sync>;
pub(crate) type MarkdownLinkCallback = Arc<dyn Fn(&MarkdownLink) + Send + Sync>;
pub(crate) type MarkdownLinkActivator = Arc<dyn Fn(&MarkdownLink, &crate::app::events::MouseEvent) + Send + Sync>;
pub(crate) type MarkdownLinkPresenter = Arc<dyn Fn(&MarkdownLink) -> MarkdownLinkPresentation + Send + Sync>;

/// Whether a link leads to a place of the app: a path, an anchor or a query, which a router is navigated to.
#[cfg(feature = "router")]
pub(super) fn is_router_link(destination: &str) -> bool {
  destination.starts_with('/') || destination.starts_with('#') || destination.starts_with('?')
}

/// A link of a Markdown document, as the document's presentation hook
/// ([`MarkdownProps::link_presentation`](super::MarkdownProps::link_presentation))
/// and [`MarkdownProps::on_link_select`](super::MarkdownProps::on_link_select)
/// see it. Both are given the same link: the words a link shows come from the
/// destination it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownLink {
  pub(crate) destination: Arc<str>,
  pub(super) title: Arc<str>,
  pub(super) text: Arc<str>,
  pub(super) index: usize,
}

impl MarkdownLink {
  /// A link to `destination` with its title and the words it shows, the `index`th of what draws it: what a rich
  /// text editor tells its hooks of a link of its document, as a document tells its own.
  pub(crate) fn new(destination: Arc<str>, title: &str, text: &str, index: usize) -> Self {
    Self {
      destination,
      title: Arc::from(title),
      text: Arc::from(text),
      index,
    }
  }

  /// The destination as the source gives it (a reference link's definition
  /// resolved), not checked or normalized.
  pub fn destination(&self) -> &str {
    &self.destination
  }

  pub fn title(&self) -> &str {
    &self.title
  }

  /// The link's words as drawn, without their formatting (inline HTML as
  /// its text, an image as its alt text) and without directional controls.
  pub fn text(&self) -> &str {
    &self.text
  }

  /// The link's position among the document's links, from 0, in the order
  /// the document draws them: source order, unless a list view
  /// ([`MarkdownProps::list_view`](super::MarkdownProps::list_view)) draws
  /// its items' content in another order.
  pub fn index(&self) -> usize {
    self.index
  }
}

/// Text the presentation puts after a link's words: a host, an icon glyph, an
/// address. Its style applies over the text around the link, not over the
/// link's style.
///
/// Trailing runs are presentation, like CSS `::after` content: they are not
/// part of the paragraph's text when it is copied or read by inspection
/// tools, and a selection does not highlight them. A run is drawn without
/// directional controls or line breaks, in its own bidi isolate where its
/// text could reorder, so neither the words before it nor its own text can
/// reorder it.
#[derive(Clone, Default, PartialEq)]
pub struct MarkdownRun {
  pub(super) text: Arc<str>,
  pub(super) style: MarkdownInlineStyle,
}

impl std::fmt::Debug for MarkdownRun {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("MarkdownRun")
      .field("text", &self.text)
      .finish_non_exhaustive()
  }
}

impl MarkdownRun {
  pub fn new(text: impl Into<Arc<str>>, style: MarkdownInlineStyle) -> Self {
    Self {
      text: text.into(),
      style,
    }
  }

  /// A run in the style of the text around the link.
  pub fn plain(text: impl Into<Arc<str>>) -> Self {
    Self::new(text, MarkdownInlineStyle::default())
  }
}

/// How a document shows one of its links, returned by the presentation hook
/// ([`MarkdownProps::link_presentation`](super::MarkdownProps::link_presentation)).
///
/// [`link`](Self::link) shows a link: its words in the link style, a Tab
/// stop that a click and Enter follow; [`pointer_only`](Self::pointer_only)
/// leaves it to the pointer. Every look not set here is the theme's
/// (`ThemeMarkdown::link`, `link_hovered`, `link_focused`, `link_focus_ring`,
/// `link_radius`). [`text`](Self::text) shows the words as the text around
/// them: nothing to press, nothing to focus.
///
/// Either way, [`trailing`](Self::trailing) runs follow the words in the
/// same paragraph, so they wrap with it: a host after a web link, an address
/// after a link the app does not follow. After a link, the pointer takes them
/// as part of the link, and its hovered and focused looks can recolor them.
///
/// The words and trailing runs are stripped of directional controls and
/// marks (see [`crate::markdown::isolate_bidi`]) and laid out between
/// invisible bidi marks: a right-to-left override in the words or before
/// them cannot reverse a host or an address drawn after them, and on every
/// laid-out line, in a right-to-left paragraph too, the runs follow the
/// words, left to right, and nothing else does. A link stays on one line
/// where it fits. A link whose words draw nothing (none, or only spaces,
/// invisible characters such as U+200B and combining marks with no letter)
/// is not presented: lurq draws its words as text, without runs, and it is
/// nothing to press.
#[derive(Clone, Default, PartialEq)]
pub struct MarkdownLinkPresentation {
  pub(crate) as_text: bool,
  pub(crate) style: Option<MarkdownInlineStyle>,
  pub(crate) hovered: Option<MarkdownLinkState>,
  pub(crate) focused: Option<MarkdownLinkState>,
  pub(super) focus_ring: Option<Option<MarkdownFocusRing>>,
  pub(super) radius: Option<BorderRadius>,
  pub(super) trailing: Vec<MarkdownRun>,
  pub(crate) tooltip: Option<Arc<str>>,
  pub(crate) pointer_only: bool,
  pub(crate) cursor: Option<CursorIcon>,
}

impl std::fmt::Debug for MarkdownLinkPresentation {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("MarkdownLinkPresentation")
      .field("as_text", &self.as_text)
      .field("has_style", &self.style.is_some())
      .field("hovered", &self.hovered)
      .field("focused", &self.focused)
      .field("focus_ring", &self.focus_ring)
      .field("radius", &self.radius)
      .field("trailing", &self.trailing)
      .field("tooltip", &self.tooltip)
      .field("pointer_only", &self.pointer_only)
      .field("cursor", &self.cursor)
      .finish()
  }
}

#[lurq_macros::dynamic_builder(new = link)]
impl MarkdownLinkPresentation {
  /// A link in the theme's link looks.
  pub fn link() -> Self {
    Self::default()
  }

  /// Not a link: the words in the style of the text around them.
  pub fn text() -> Self {
    Self {
      as_text: true,
      ..Self::default()
    }
  }

  /// The words' style over the text around them, instead of the theme's
  /// `link`. An underline goes here (`MarkdownTextStyle::underline`).
  pub fn style(mut self, style: MarkdownInlineStyle) -> Self {
    self.style = Some(style);
    self
  }

  /// The look while the pointer is on the link.
  pub fn hovered(mut self, state: MarkdownLinkState) -> Self {
    self.hovered = Some(state);
    self
  }

  /// The look while the link has keyboard focus.
  pub fn focused(mut self, state: MarkdownLinkState) -> Self {
    self.focused = Some(state);
    self
  }

  /// The ring around the link while it has keyboard focus; `None` draws
  /// none.
  pub fn focus_ring(mut self, ring: Option<MarkdownFocusRing>) -> Self {
    self.focus_ring = Some(ring);
    self
  }

  /// Corner radii of the hovered and focused fills.
  pub fn radius(mut self, radius: BorderRadius) -> Self {
    self.radius = Some(radius);
    self
  }

  /// Runs after the words, in the same paragraph.
  pub fn trailing(mut self, runs: impl IntoIterator<Item = MarkdownRun>) -> Self {
    self.trailing = runs.into_iter().collect();
    self
  }

  /// A tooltip shown while the pointer rests on the link or the link has
  /// keyboard focus. Ignored for [`text`](Self::text).
  pub fn tooltip(mut self, text: impl Into<Arc<str>>) -> Self {
    self.tooltip = Some(text.into());
    self
  }

  /// A link only the pointer follows: not a Tab stop, a press on it leaves
  /// the focus where it was, and so Enter never reaches it and it never shows
  /// its focused look, its ring or, for the keyboard, its tooltip. A click
  /// follows it and the pointer over it shows its hovered look and tooltip as
  /// on any link. For an app whose reading text is not part of its Tab
  /// order. Ignored for [`text`](Self::text).
  pub fn pointer_only(mut self) -> Self {
    self.pointer_only = true;
    self
  }

  /// The cursor over the link: the pointer where none is given. A link shown as going nowhere, muted with a
  /// tooltip that says so, takes [`CursorIcon::Default`] and keeps its tooltip. Ignored for [`text`](Self::text).
  pub fn cursor(mut self, cursor: CursorIcon) -> Self {
    self.cursor = Some(cursor);
    self
  }

  pub(crate) fn look(&self, theme: &ThemeMarkdown) -> Arc<InlineLinkLook> {
    Arc::new(InlineLinkLook {
      hovered: self.hovered.clone().unwrap_or_else(|| theme.link_hovered.clone()),
      focused: self.focused.clone().unwrap_or_else(|| theme.link_focused.clone()),
      focus_ring: self.focus_ring.clone().unwrap_or_else(|| theme.link_focus_ring.clone()),
      radius: self.radius.unwrap_or(theme.link_radius),
    })
  }
}
