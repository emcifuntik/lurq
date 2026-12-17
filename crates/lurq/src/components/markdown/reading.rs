//! A document that is read, as what holds it keeps it over its renders: the `Markdown` component, and a rich text
//! editor that takes no change, which shows its document by the same code.

use std::{cell::RefCell, ops::Range, sync::Arc};

use parking_lot::Mutex;

use super::{
  LinkTooltip, LinkTooltips, LinkTooltipsProps, MarkdownCodeBlocks, MarkdownJump, MarkdownLinkActivator,
  MarkdownLinkCallback, MarkdownLinkPresenter, MarkdownProps, TooltipHover, WikiTitle, document,
};
use crate::{
  app::{ctx::Ctx, theme::Theme},
  components::{
    InlineObject, InlineObjectKind, OBJECT_CHARACTER, ParagraphKind, RichText, styled_text::paragraph_ranges,
  },
  core::{ElementRef, Signal},
  markdown::MarkdownDocument,
  node::{Element, text_highlight::TextHighlight},
  ui::ResolvedRecipe,
};

/// What draws a picture of a document in place of lurq's own.
pub(crate) type PictureDrawer = Arc<dyn Fn(&InlineObject) -> Element + Send + Sync>;

/// What a rich text editor that takes no change gives the document it shows: its value as Markdown, and what
/// the app gave the editor for its links, its blocks of code and its pictures.
pub(crate) struct ReadWith {
  pub(crate) source: Arc<str>,
  /// Fills behind ranges of the text the document shows ([`MarkdownProps::rendered_text`]).
  pub(crate) highlights: Arc<[TextHighlight]>,
  pub(crate) presenter: Option<MarkdownLinkPresenter>,
  /// What a plain press on a link and Enter do. Without it a link to a path of the app navigates the router.
  pub(crate) select: Option<MarkdownLinkCallback>,
  pub(crate) aside: Option<MarkdownLinkActivator>,
  pub(crate) code_blocks: Option<MarkdownCodeBlocks>,
  pub(crate) wiki: Option<WikiTitle>,
  pub(crate) picture: Option<PictureDrawer>,
  /// The controller of the editor's text, which the document's input is bound to while it is read.
  pub(crate) controller: Option<crate::components::TextInputController>,
}

impl MarkdownProps {
  /// The props of the document a rich text editor shows while it takes no change: selectable, as wide as its
  /// box.
  pub(crate) fn read_with(with: ReadWith) -> Self {
    let mut props = Self::new(with.source).selectable(true);
    props.highlights = with.highlights;
    props.link_presentation = with.presenter;
    props.on_link_select = with.select;
    props.on_link_open_aside = with.aside;
    props.code_block = with.code_blocks;
    props.wiki_title = with.wiki;
    props.picture = with.picture;
    props.reader = with.controller;
    props
  }

  /// The source of these props read, its wiki links not yet titled ([`Self::titled`]): what is kept while the
  /// source is the same.
  pub(crate) fn parsed(&self) -> MarkdownDocument {
    let options = crate::markdown::MarkdownOptions::new().wiki_links(self.wiki_title.is_some());
    crate::markdown::parse_markdown_with(&self.source, options)
  }

  /// The text `document` shows, which the highlights of these props index.
  pub(crate) fn shown_text(document: &MarkdownDocument) -> String {
    document::shown_words(document)
  }

  /// These props with fills behind `highlights`, ranges of the text the document shows.
  pub(crate) fn marked(mut self, highlights: Vec<TextHighlight>) -> Self {
    self.highlights = highlights.into();
    self
  }

  /// The document built in `theme` with nothing kept, from the `RichTextEditor` recipe `recipe` as an editor
  /// resolved it: its element alone, in no root of its own.
  pub(crate) fn still_in(&self, document: &MarkdownDocument, ui: &Theme, recipe: ResolvedRecipe) -> Element {
    self.still_of(document, ui, Some(recipe)).0
  }
}

/// What a document keeps while it is on the screen: which of its `<details>` blocks a person turned, a jump to a
/// footnote that was asked for, the tooltips of its links, and the signals its input reads.
#[derive(Clone)]
pub(crate) struct ReadState {
  hover: TooltipHover,
  /// The `<details>` a person turned from how they began, by ordinal.
  details: Signal<Vec<usize>>,
  /// A jump asked for (a footnote, the way back from one): the anchor, and the render that takes it.
  pending_jump: Arc<Mutex<Option<String>>>,
  jumps: Signal<u64>,
  /// What the document's input reads, kept over its renders.
  held: document::Held,
  /// Where a jump lands: an element placed at a byte of the document's text.
  landing: ElementRef,
  /// The tooltips of the document's links, as its input found them.
  tooltips: Arc<Mutex<Vec<LinkTooltip>>>,
}

/// A document drawn by what keeps it: its element, and the layer of its links' tooltips where it has any.
pub(crate) struct Read {
  pub(crate) element: Element,
  pub(crate) tooltips: Option<Element>,
}

impl ReadState {
  /// The state of a document of the component being created: a `<details>` block turned and a jump asked for
  /// render it again.
  pub(crate) fn new(ctx: &mut Ctx) -> Self {
    Self {
      hover: TooltipHover::new(|fire| ctx.create_timeout(std::time::Duration::ZERO, fire)),
      details: ctx.signal(Vec::new()),
      pending_jump: Arc::default(),
      jumps: ctx.signal(0),
      // Signals of its own, and no state of the component: a render writes them, and is not asked for again.
      held: document::Held::new(),
      landing: ElementRef::new(),
      tooltips: Arc::default(),
    }
  }

  /// Draws `document` as `props` say, in the theme of what is rendered. `recipe` is the `RichTextEditor` recipe
  /// as an editor resolved it, where an editor shows the document: the document's own otherwise, in the states
  /// and under the rules of its props.
  pub(crate) fn draw(
    &self,
    ctx: &mut Ctx,
    props: &MarkdownProps,
    document: &MarkdownDocument,
    recipe: Option<ResolvedRecipe>,
  ) -> Read {
    let ui = ctx.theme().clone();
    // The document's colors are the palette's roles: drawn in the theme it is in.
    let theme = props
      .theme
      .clone()
      .unwrap_or_else(|| ui.markdown().clone())
      .resolve(&ui.palette());
    self.hover.set_delay(theme.link_tooltip_delay);
    // A jump to a footnote or back: the render it asks for scrolls to the anchor.
    let _ = self.jumps.get();
    let jump: MarkdownJump = {
      let (pending, jumps) = (self.pending_jump.clone(), self.jumps.clone());
      Arc::new(move |target: &str| {
        *pending.lock() = Some(target.to_owned());
        jumps.update(|count| *count += 1);
      })
    };
    self.tooltips.lock().clear();
    // A jump to a footnote lands where its text starts.
    let target = self.pending_jump.lock().take();
    let follow = document::Follow {
      activate: props.on_link_activate.clone(),
      aside: props.on_link_open_aside.clone(),
      select: Some(props.follows(
        #[cfg(feature = "router")]
        ctx.use_context::<crate::router::Navigator>(),
        Some(jump),
      )),
      tooltips: Some((self.hover.clone(), self.tooltips.clone())),
      jumps: true,
      // A person's press turns a `<details>` block from how it began: the document keeps which, and is rendered
      // again as it was turned.
      turn: Some({
        let details = self.details.clone();
        Arc::new(move |ordinal: usize| {
          details.update(|turned| match turned.iter().position(|at| *at == ordinal) {
            Some(index) => {
              turned.remove(index);
            }
            None => turned.push(ordinal),
          })
        })
      }),
    };
    let turned = self.details.get();
    // Where a jump lands is an element at a byte of the document's text: the document's, which an editor's
    // controller refers to where one is bound to it.
    let landing = props
      .reader
      .as_ref()
      .map_or_else(|| self.landing.clone(), |reader| reader.element_ref());
    let drawn = {
      let mount = RefCell::new(&mut *ctx);
      let landing = target.as_deref().map(|target| (landing.clone(), target));
      document::draw(
        props,
        document,
        &ui,
        &theme,
        &self.held,
        follow,
        landing,
        Some(&mount),
        &turned,
        recipe,
      )
    };
    if let Some(byte) = drawn.landed {
      ctx.scroll_range_into_view(&landing, byte..byte + 1);
    }
    let tooltips = std::mem::take(&mut *self.tooltips.lock());
    // The anchors of links that are gone are forgotten.
    self.hover.keep_anchors(&tooltips);
    let tooltips = (!tooltips.is_empty()).then(|| {
      ctx.mount::<LinkTooltips>(LinkTooltipsProps {
        tooltips: tooltips.into(),
        shown: self.hover.shown(),
        style: drawn.style.clone(),
        text: theme.link_tooltip.clone(),
        panel: theme.link_tooltip_box.clone(),
      })
    });
    Read {
      element: drawn.element,
      tooltips,
    }
  }
}

/// Where a line of an editor's text is in the text its document shows.
#[derive(Clone, Copy)]
enum Line {
  /// The same words, from this byte.
  Same(usize),
  /// Words that differ in the middle (a reference to a footnote is its number there): from this byte, so many
  /// bytes long, with so many bytes alike at the start and at the end.
  Like {
    start: usize,
    len: usize,
    head: usize,
    tail: usize,
  },
  /// A line of HTML, which is shown as the words it says: they are these bytes of the line, shown from this
  /// byte.
  Part { start: usize, from: usize, len: usize },
  /// Not in what is shown as it is here: a block kept as it was written.
  Gone,
}

/// How many lines of what is shown a line of the text is looked for in, from where the last one was found: a
/// line that is not among them is not shown as it is written.
const NEAR: usize = 64;

/// The bytes at the start that two texts share, on a boundary of both.
fn shared_head(left: &str, right: &str) -> usize {
  let mut shared = 0;
  for ((at, a), b) in left.char_indices().zip(right.chars()) {
    if a != b {
      break;
    }
    shared = at + a.len_utf8();
  }
  shared
}

/// The bytes at the end that two texts share past `head` bytes of each, on a boundary of both.
fn shared_tail(left: &str, right: &str, head: usize) -> usize {
  let mut shared = 0;
  for (a, b) in left[head..].chars().rev().zip(right[head..].chars().rev()) {
    if a != b {
      break;
    }
    shared += a.len_utf8();
  }
  shared
}

/// What tells where the bytes of an editor's text are in the text its document shows. The two say the same words
/// in the same order, a line of the one for a line of the other: but a footnote stands at the end of what is
/// shown, a reference to one is its number there, and a block kept as it was written is read into its own lines.
pub(crate) struct Shown {
  /// Where each line of the editor's text is.
  lines: Vec<Range<usize>>,
  found: Vec<Line>,
  /// The lines that are shown apart from where they are written: the footnotes, at the end.
  apart: Vec<bool>,
}

impl Shown {
  /// Finds the lines of `value` in `shown`, the text the document of `value` shows.
  pub(crate) fn of(value: &RichText, shown: &str) -> Self {
    let lines = paragraph_ranges(&value.text);
    let there: Vec<Range<usize>> = paragraph_ranges(shown);
    let object = OBJECT_CHARACTER.to_string();
    let kept = |range: &Range<usize>| {
      value.text[range.clone()] == object
        && value
          .objects
          .iter()
          .any(|held| held.at == range.start && held.kind == InlineObjectKind::Markdown)
    };
    let footnote = |index: usize| {
      matches!(
        value.paragraphs.get(index).map(|kind| kind.leaf()),
        Some(ParagraphKind::Footnote { .. })
      )
    };
    let html = |index: usize| {
      matches!(
        value.paragraphs.get(index).map(|kind| kind.leaf()),
        Some(ParagraphKind::Html)
      )
    };
    let mut found = vec![Line::Gone; lines.len()];
    let mut taken = vec![false; there.len()];
    // The lines of the text in their order, each at the first line after the last one found that says the same.
    let mut next = 0;
    for (index, range) in lines.iter().enumerate() {
      if footnote(index) || kept(range) {
        continue;
      }
      let words = &value.text[range.clone()];
      // A line that says nothing stands for no line of what is shown.
      if words.is_empty() {
        continue;
      }
      let near = next..there.len().min(next + NEAR);
      if let Some(at) = near.into_iter().find(|at| &shown[there[*at].clone()] == words) {
        found[index] = Line::Same(there[at].start);
        taken[at] = true;
        next = at + 1;
        continue;
      }
      // No line says the same: the next one says it with a difference, where the two are alike at their ends.
      let Some(like) = there.get(next) else {
        continue;
      };
      let other = &shown[like.clone()];
      let head = shared_head(words, other);
      let tail = shared_tail(words, other, head);
      if (head + tail) * 2 >= words.len().min(other.len()).max(1) {
        found[index] = Line::Like {
          start: like.start,
          len: other.len(),
          head,
          tail,
        };
        taken[next] = true;
        next += 1;
        continue;
      }
      // A line of HTML is shown as the words it says, which stand in it among its tags.
      if html(index)
        && !other.is_empty()
        && let Some(from) = words.find(other)
      {
        found[index] = Line::Part {
          start: like.start,
          from,
          len: other.len(),
        };
        taken[next] = true;
        next += 1;
      }
    }
    // The footnotes stand at the end of what is shown, in the order they are referred to.
    for (index, range) in lines.iter().enumerate() {
      if !footnote(index) {
        continue;
      }
      let words = &value.text[range.clone()];
      if let Some(at) = (0..there.len())
        .rev()
        .find(|at| !taken[*at] && &shown[there[*at].clone()] == words)
      {
        found[index] = Line::Same(there[at].start);
        taken[at] = true;
      }
    }
    let apart = (0..lines.len()).map(footnote).collect();
    Self { lines, found, apart }
  }

  /// Where the byte `at` of the editor's text is in what is shown: `None` in a line that is not there.
  fn byte(&self, at: usize) -> Option<usize> {
    let index = self.lines.partition_point(|line| line.start <= at).checked_sub(1)?;
    let line = &self.lines[index];
    let within = at.saturating_sub(line.start).min(line.len());
    match self.found[index] {
      Line::Same(start) => Some(start + within),
      Line::Like { start, len, head, tail } => {
        let from_end = line.len() - within;
        Some(if within <= head {
          start + within
        } else if from_end <= tail {
          start + len - from_end
        } else {
          // In what differs: at the end of what is alike before it.
          start + head
        })
      }
      Line::Part { start, from, len } => Some(start + within.saturating_sub(from).min(len)),
      Line::Gone => None,
    }
  }

  /// The range `range` of the editor's text in what is shown: a stretch for each run of its lines that follow
  /// one another there. Lines that are shown apart (a footnote, at the end) are stretches apart, so that nothing
  /// between them is taken for a part of the range. None where none of it is shown.
  pub(crate) fn ranges(&self, range: Range<usize>) -> Vec<Range<usize>> {
    let first = self.lines.partition_point(|line| line.end < range.start);
    let last = self.lines.partition_point(|line| line.start < range.end);
    let mut shown: Vec<Range<usize>> = Vec::new();
    for index in first..last.min(self.lines.len()) {
      let line = &self.lines[index];
      let (from, to) = (range.start.max(line.start), range.end.min(line.end));
      if from > to {
        continue;
      }
      let (Some(from), Some(to)) = (self.byte(from), self.byte(to)) else {
        continue;
      };
      match shown.last_mut() {
        // The line after the last one, a line break on: one stretch goes on.
        Some(last) if from >= last.end && from <= last.end + 1 => last.end = to.max(last.end),
        _ => shown.push(from..to),
      }
    }
    shown.retain(|range| range.start < range.end);
    shown
  }

  /// Where the byte `at` of what is shown is in the editor's text: in the line that is shown there. Where what is
  /// shown there is no line of the text as it is written (a block kept as it was written, a line of HTML that
  /// shows other words than it says), it is the start of the first such line after the last line shown before
  /// `at`: the block's source. `None` where the text has nothing there.
  pub(crate) fn back(&self, at: usize) -> Option<usize> {
    let exact = self
      .lines
      .iter()
      .zip(&self.found)
      .find_map(|(line, found)| match *found {
        Line::Same(start) if (start..=start + line.len()).contains(&at) => Some(line.start + (at - start)),
        Line::Like { start, len, head, tail } if (start..=start + len).contains(&at) => {
          let (within, from_end) = (at - start, start + len - at);
          Some(if within <= head {
            line.start + within
          } else if from_end <= tail {
            line.end - from_end
          } else {
            line.start + head
          })
        }
        Line::Part { start, from, len } if (start..=start + len).contains(&at) => {
          Some(line.start + from + (at - start))
        }
        _ => None,
      });
    if exact.is_some() {
      return exact;
    }
    // The line that is shown last before `at`.
    let shown_at = |found: &Line| match *found {
      Line::Same(start) | Line::Like { start, .. } | Line::Part { start, .. } => Some(start),
      Line::Gone => None,
    };
    let before = (0..self.lines.len())
      .filter_map(|index| Some((shown_at(&self.found[index]).filter(|start| *start <= at)?, index)))
      .max()
      .map(|(_, index)| index);
    // What is shown apart from where it is written has nothing of the text after it.
    if let Some(index) = before.filter(|index| self.apart[*index]) {
      return Some(self.lines[index].end);
    }
    let after = before.map_or(0, |index| index + 1);
    match (after..self.lines.len()).find(|index| !self.lines[*index].is_empty()) {
      Some(index) if matches!(self.found[index], Line::Gone) && !self.apart[index] => Some(self.lines[index].start),
      _ => before.map(|index| self.lines[index].end),
    }
  }

  /// `highlights`, told in bytes of the editor's text, in bytes of what is shown.
  pub(crate) fn highlights(&self, highlights: &[TextHighlight]) -> Vec<TextHighlight> {
    highlights
      .iter()
      .flat_map(|highlight| {
        self
          .ranges(highlight.range.clone())
          .into_iter()
          .map(move |range| TextHighlight {
            range,
            ..highlight.clone()
          })
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A value, the text its document shows, and what finds the one in the other.
  fn shown_of(source: &str) -> (RichText, String, Shown) {
    let value = RichText::from_markdown(source);
    let document = crate::markdown::parse_markdown(&value.to_markdown());
    let text = MarkdownProps::shown_text(&document);
    let shown = Shown::of(&value, &text);
    (value, text, shown)
  }

  const MIXED: &str = "See [the roadmap](/roadmap) first[^n].\n\n[^n]: A note.\n\n```rust\nlet x = 1;\nlet y = \
                       2;\n```\n\nThen type here.";

  #[test]
  fn the_words_of_a_value_are_found_where_its_document_shows_them() {
    let (value, text, shown) = shown_of(MIXED);
    for words in [
      "See",
      "the roadmap",
      "first",
      "A note.",
      "let x = 1;",
      "y = 2",
      "Then type here.",
    ] {
      let at = value.text.find(words).expect(words);
      let ranges = shown.ranges(at..at + words.len());
      assert_eq!(ranges.len(), 1, "{words:?} is one stretch: {ranges:?}");
      assert_eq!(&text[ranges[0].clone()], words);
      assert_eq!(shown.back(ranges[0].start), Some(at), "and {words:?} is found back");
    }
  }

  #[test]
  fn a_range_over_lines_that_are_shown_apart_is_a_stretch_for_each() {
    let (value, text, shown) = shown_of(MIXED);
    // From the first paragraph, over the footnote that is written after it, into the code: the footnote is
    // shown at the end, after the last paragraph, which is no part of the range.
    let from = value.text.find("first").unwrap();
    let to = value.text.find("let x").unwrap() + "let".len();
    let ranges = shown.ranges(from..to);
    let said: Vec<&str> = ranges.iter().map(|range| &text[range.clone()]).collect();
    assert!(said.iter().any(|words| words.starts_with("first")), "{said:?}");
    assert!(said.contains(&"A note."), "{said:?}");
    assert!(said.contains(&"let"), "{said:?}");
    assert!(
      !said.iter().any(|words| words.contains("Then type here")),
      "what stands between two stretches is in neither: {said:?}"
    );
  }

  #[test]
  fn a_press_on_what_a_line_of_html_shows_is_in_that_line() {
    // Issue #306: a block of HTML shows the words it says, not its tags.
    let (value, text, shown) = shown_of("First.\n\n<div class=\"note\">An HTML block.</div>\n\nLast.");
    let line = value.text.find("<div").unwrap();
    let words = text.find("An HTML block.").expect("the block shows its words");
    assert_eq!(
      shown.back(words + "An ".len()),
      Some(value.text.find("HTML block.").unwrap()),
      "the byte pressed, among the tags"
    );
    assert!(value.text[line..].starts_with("<div"));
    // What the line says round its words is shown where they start and end.
    assert_eq!(shown.ranges(line..line + 4), Vec::<std::ops::Range<usize>>::new());
    let all = value.text.find("An HTML block.").unwrap();
    assert_eq!(shown.ranges(all..all + 14), vec![words..words + 14]);
  }

  #[test]
  fn a_press_on_a_block_shown_in_other_words_is_at_the_start_of_its_source() {
    // Entities: the words shown are not in the line as it is written.
    let (value, text, shown) = shown_of("First.\n\n<p>Fish &amp; chips</p>\n\nLast.");
    let block = value.text.find("<p>").unwrap();
    let pressed = text.find("chips").expect("the block shows its words");
    assert_eq!(shown.back(pressed), Some(block));
    // And never the document's end.
    assert_ne!(shown.back(pressed), Some(value.text.len()));
  }

  #[test]
  fn two_lines_that_say_the_same_are_each_found_at_their_own() {
    let (value, text, shown) = shown_of("Again.\n\nAgain.\n\nAgain.");
    let places: Vec<usize> = value.text.match_indices("Again.").map(|(at, _)| at).collect();
    let there: Vec<usize> = text.match_indices("Again.").map(|(at, _)| at).collect();
    assert_eq!(places.len(), 3);
    for (at, shown_at) in places.into_iter().zip(there) {
      assert_eq!(shown.ranges(at..at + 6), vec![shown_at..shown_at + 6]);
    }
  }
}
