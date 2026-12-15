//! Things in a styled text that are not text: a picture among its words. Each is one character of the text,
//! [`OBJECT_CHARACTER`], and a record beside it ([`InlineObject`]) that says what it is. The records live in a
//! signal beside the spans ([`crate::components::TextInput::objects`]); the input keeps them in step with its edits
//! and in its undo history, and draws each as the element the app gives for it.
use std::{ops::Range, sync::Arc};

use crate::app::component::{DevtoolsFormatter, DevtoolsInspectable};
pub use crate::components::text::OBJECT_CHARACTER;

/// An object in a styled text: the [`OBJECT_CHARACTER`] at the byte `at`, and what it is. The caret goes past it
/// as past one character; it is selected, deleted, copied and pasted with the words around it, and undo brings
/// it back as it was.
///
/// A document's Markdown writes it as an image, `![label](source)`, and with a width as
/// `<img src="source" alt="label" width="320">`.
///
/// ```
/// use lurq::components::{InlineObject, RichText};
///
/// let notes = RichText::from_markdown("The lake: ![at dusk](photos/lake.jpg)");
/// assert_eq!(notes.text, "The lake: \u{FFFC}");
/// assert_eq!(notes.objects, [InlineObject::new(10, "photos/lake.jpg").label("at dusk")]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct InlineObject {
  /// What it is: a picture, or a block of Markdown the document keeps as it was written.
  pub kind: InlineObjectKind,
  /// The byte of the text its character starts at.
  pub at: usize,
  /// What it shows, as the app reads it: where a picture's pixels are, a path or an address.
  pub source: Arc<str>,
  /// What it is in words: a picture's alternative text, which stands for it in plain text.
  pub label: Arc<str>,
  /// Its width as the document holds it, in logical pixels; with none it is as large as it is by itself, and
  /// never wider than its line.
  pub width: Option<u32>,
  /// A picture's title, which Markdown writes after its source: `![label](source "title")`.
  pub title: Option<Arc<str>>,
}

impl InlineObject {
  /// An object at the byte `at` that shows `source`, with no label and no width of its own.
  pub fn new(at: usize, source: impl Into<Arc<str>>) -> Self {
    Self {
      kind: InlineObjectKind::Picture,
      at,
      source: source.into(),
      label: Arc::from(""),
      width: None,
      title: None,
    }
  }

  /// A block of Markdown at the byte `at` that the document keeps as it was written and does not edit, as a
  /// table: `source` is its Markdown, written back as it is ([`InlineObjectKind::Markdown`]). Its label is its
  /// Markdown too, which a plain text shows of it.
  pub fn markdown(at: usize, source: impl Into<Arc<str>>) -> Self {
    let source = source.into();
    Self {
      kind: InlineObjectKind::Markdown,
      at,
      label: source.clone(),
      source,
      width: None,
      title: None,
    }
  }

  /// What it is in words.
  pub fn label(mut self, label: impl Into<Arc<str>>) -> Self {
    self.label = label.into();
    self
  }

  /// A picture's title in the document.
  pub fn title(mut self, title: impl Into<Arc<str>>) -> Self {
    self.title = Some(title.into());
    self
  }

  /// Its width in the document, in logical pixels.
  pub fn width(mut self, width: u32) -> Self {
    self.width = Some(width);
    self
  }

  /// The bytes of its character.
  pub fn range(&self) -> Range<usize> {
    self.at..self.at + OBJECT_CHARACTER.len_utf8()
  }

  /// Whether it shows the same thing as `other`, wherever each is and however wide: what tells the element
  /// built for one from the element built for another, and stays the same while one is made wider.
  pub(crate) fn same_thing(&self, other: &Self) -> bool {
    self.kind == other.kind && self.source == other.source && self.label == other.label && self.title == other.title
  }
}

/// What an [`InlineObject`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum InlineObjectKind {
  /// A picture: its `source` is where its pixels are, and Markdown writes it as an image.
  #[default]
  Picture,
  /// A block of Markdown the document keeps as it was written and does not edit, in a paragraph of its own: a
  /// table, a block of HTML. Its `source` is its Markdown, which the document's Markdown writes back as it is,
  /// and an editor draws it as [`Markdown`](crate::components::Markdown) does. It has no width of its own.
  Markdown,
  /// A block of code of a document that is read, in a paragraph of its own: its `source` is its code and its
  /// `label` the language its fence names. Drawn as a `CodeBlock` draws it, which scrolls a long line and folds
  /// a long block; what its element holds takes the pointer and the focus. An editor has none: its code is
  /// lines of its text.
  Code,
  /// What an app draws in place of a list of a document that is read
  /// ([`MarkdownProps::list_view`](crate::components::MarkdownProps::list_view)), in a paragraph of its own: its
  /// `source` is the text the app's element says, which a copy of the document over it takes. It is as wide as
  /// the room, and what its element holds takes the pointer and the focus. An editor has none.
  View,
}

impl DevtoolsInspectable for InlineObject {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.value_debug(self);
  }
}

/// `objects` as an input keeps them over `text`: in the order of the text, each at an [`OBJECT_CHARACTER`], one
/// for a character; of two at one byte the later is kept.
pub(crate) fn normalize_objects(text: &str, mut objects: Vec<InlineObject>) -> Vec<InlineObject> {
  let in_order = objects.windows(2).all(|pair| pair[0].at < pair[1].at);
  if !in_order {
    // A stable sort keeps two at one byte in the order they were given.
    objects.sort_by_key(|object| object.at);
  }
  let mut out: Vec<InlineObject> = Vec::with_capacity(objects.len());
  for object in objects {
    if !text
      .get(object.at..)
      .is_some_and(|rest| rest.starts_with(OBJECT_CHARACTER))
    {
      continue;
    }
    match out.last_mut() {
      Some(last) if last.at == object.at => *last = object,
      _ => out.push(object),
    }
  }
  out
}

/// The objects after an edit that replaced the bytes `range` with `inserted` bytes: those in what was replaced
/// are gone, those after it moved by the difference.
pub(crate) fn splice_objects(objects: &[InlineObject], range: Range<usize>, inserted: usize) -> Vec<InlineObject> {
  objects
    .iter()
    .filter(|object| object.at < range.start || object.at >= range.end)
    .map(|object| InlineObject {
      at: if object.at >= range.end {
        object.at - (range.end - range.start) + inserted
      } else {
        object.at
      },
      ..object.clone()
    })
    .collect()
}

/// The objects inside `range`, with their bytes counted from its start.
pub(crate) fn slice_objects(objects: &[InlineObject], range: Range<usize>) -> Vec<InlineObject> {
  objects
    .iter()
    .filter(|object| range.start <= object.at && object.at < range.end)
    .map(|object| InlineObject {
      at: object.at - range.start,
      ..object.clone()
    })
    .collect()
}

/// `objects` with `added`, whose bytes are counted from `start`, put among them.
pub(crate) fn place_objects(mut objects: Vec<InlineObject>, start: usize, added: &[InlineObject]) -> Vec<InlineObject> {
  objects.extend(added.iter().map(|object| InlineObject {
    at: object.at + start,
    ..object.clone()
  }));
  objects.sort_by_key(|object| object.at);
  objects
}

/// `text` with the label of each of `objects` in place of its character: what a plain text shows of them.
pub(crate) fn text_with_labels(text: &str, objects: &[InlineObject]) -> String {
  let mut out = String::with_capacity(text.len());
  let mut at = 0;
  for object in objects {
    let range = object.range();
    if range.start < at || !text.is_char_boundary(range.start) || range.end > text.len() {
      continue;
    }
    out.push_str(&text[at..range.start]);
    out.push_str(&object.label);
    at = range.end;
  }
  out.push_str(&text[at..]);
  out
}

#[cfg(test)]
#[path = "../../../tests/input/text_input/object_ops.rs"]
mod tests;
