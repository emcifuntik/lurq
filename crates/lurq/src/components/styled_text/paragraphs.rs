//! What each hard paragraph of a styled input is: body text, a heading, an
//! item of a list or of a checklist, a quote, a line of a code block, a divider. The kinds live in a signal
//! beside the spans ([`crate::components::TextInput::paragraphs`]), one for
//! every paragraph of the text; the input keeps them in step with its edits
//! and in its undo history, and draws each kind as a [`ParagraphStyles`] says.
use std::ops::Range;

use cosmic_text::{LineEnding, LineIter};

use crate::{
  app::{
    component::{DevtoolsFormatter, DevtoolsInspectable},
    theme::IconGlyph,
  },
  layout::text_style::{FontWeight, TextStyle},
  node::TextColor,
};

/// What a paragraph of a styled input is. A paragraph is the text between two
/// line breaks; a list is a run of items one after another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ParagraphKind {
  /// Running text.
  #[default]
  Body,
  /// A heading of a level from 1 to 6.
  Heading(u8),
  /// An item of a bulleted list, `depth` lists in: 0 for an item of the outermost list, 1 for one of a list in
  /// its item, and on ([`ParagraphKind::bullet`]).
  Bullet { depth: u8 },
  /// An item of a numbered list, `depth` lists in: its number is its place among the items of its list, counted
  /// from `start`, the number the first item of the list was written with (`5.` in Markdown; 1 for one made in an
  /// editor). Only the first item's `start` counts ([`ParagraphKind::ordered`]).
  Ordered { depth: u8, start: u32 },
  /// A paragraph of a quote.
  Quote,
  /// A line of a block of code. `language` is what its fence of Markdown says after its backticks, where it says
  /// anything: the name of a language (```` ```rust ````), which the block's header says
  /// ([`ParagraphStyle::header`], [`ParagraphKind::language`]), and whatever the fence says after the name
  /// (```` ```rust title="x" ````, [`ParagraphKind::fence_info`]), which nothing shows and Markdown writes back.
  /// Two blocks whose fences say other things and that follow one another are two runs. What a fence says is
  /// kept once for the app's life ([`ParagraphKind::code`]), so that the kind stays `Copy`.
  Code { language: Option<&'static str> },
  /// An item of a checklist, with a box before it the person checks: written `- [ ]` in Markdown, and `- [x]`
  /// checked; `depth` lists in, as a bullet's ([`ParagraphKind::checklist`]).
  Checklist { checked: bool, depth: u8 },
  /// A line across the text between what is before and after it, a thematic break: `---` in Markdown. Its
  /// paragraph holds no text: an edit that puts text in it makes it body text.
  Divider,
  /// A line of the paragraph before it, after a line break in it (a hard break: two spaces or `\` at the end of a
  /// line in Markdown, Shift+Enter in an editor): drawn as that paragraph is, with no marker and no room before
  /// it. At the start of the text it is body text. `spaces` where the break is written as two spaces, not `\`
  /// ([`ParagraphKind::line`]): it is written back as it was read.
  Line { spaces: bool },
  /// A cell of a table. `column` is its place in its row, from 0: the cell at 0 starts a row. `header` is
  /// whether it is a cell of the table's first row, its head, and `align` how the text of its column is aligned.
  /// A table is a run of cells one after another: its head, then its rows, each as many cells as the head has.
  /// The input keeps them so ([`ParagraphKind::cell`]): whatever an edit leaves, the cells after the head are
  /// counted into rows of the head's length, in its columns' alignments. Written as a table of Markdown.
  Cell { column: u8, header: bool, align: CellAlign },
  /// A paragraph of a note, a quote GitHub draws as a note, a tip, a warning: `> [!NOTE]` on its first line in
  /// Markdown. A run of paragraphs of one sort is one note, under its title.
  Note(NoteKind),
  /// The summary of a `<details>` block: the line that is always shown, which opens and closes what follows it,
  /// the paragraphs of [`ParagraphKind::Detail`]. `open` is whether the block is open to begin with where it is
  /// read (`<details open>`). Its text is plain: Markdown reads no mark in a summary.
  Summary { open: bool },
  /// A paragraph of what a `<details>` block holds, under its summary. One that follows neither a summary nor
  /// another of the kind is body text.
  Detail,
  /// The text of a footnote, which `[^label]` in the text refers to: `[^label]: text` in Markdown. A label read
  /// from a document is kept once for the app's life ([`ParagraphKind::footnote`]), so that the kind stays `Copy`.
  Footnote { label: &'static str },
  /// A line of a block of math: `$$` on a line of its own, the lines, and `$$` again in Markdown. Drawn as a
  /// block of code named `math`.
  Math,
  /// A line of a block of HTML, as it is written: Markdown reads no mark in it and writes it back as it is.
  Html,
  /// A paragraph that stands in blocks: an item of a list in a quote, a block of code in a note, what an item
  /// holds besides its first paragraph. Made by [`ParagraphKind::within`], which keeps one form of every kind:
  /// body text in a quote is [`ParagraphKind::Quote`], not this.
  Within(Nest),
}

/// A block a paragraph stands in ([`ParagraphKind::Within`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Container {
  /// A quote: `> ` before each of its lines in Markdown.
  Quote,
  /// A note of a sort: a quote under `> [!NOTE]`.
  Note(NoteKind),
  /// What a `<details>` block holds, under its summary.
  Details,
  /// A footnote, by its label: what follows its first paragraph ([`ParagraphKind::Footnote`]) in it.
  Footnote(&'static str),
  /// An item of a list, `depth` lists in: what it holds besides its first paragraph, which is the item
  /// ([`ParagraphKind::Bullet`], [`ParagraphKind::Ordered`], [`ParagraphKind::Checklist`]). A list in an item is
  /// no such block: its items are items one list deeper.
  Item { depth: u8 },
}

impl Container {
  /// The footnote `label`, the label kept once for the app's life: `None` for a label Markdown reads no
  /// footnote of ([`ParagraphKind::footnote`]).
  pub fn footnote(label: &str) -> Option<Self> {
    match ParagraphKind::footnote(label) {
      ParagraphKind::Footnote { label } => Some(Self::Footnote(label)),
      _ => None,
    }
  }
}

/// The blocks a paragraph stands in, outermost first, and what it is in them: what [`ParagraphKind::Within`]
/// holds, kept once for the app's life so that a kind stays `Copy`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Nest(&'static NestHeld);

#[derive(Debug, PartialEq, Eq, Hash)]
struct NestHeld {
  inside: Box<[Container]>,
  kind: ParagraphKind,
}

impl Nest {
  /// The blocks, outermost first: never none.
  pub fn inside(self) -> &'static [Container] {
    &self.0.inside
  }

  /// What the paragraph is in them: never [`ParagraphKind::Within`].
  pub fn kind(self) -> ParagraphKind {
    self.0.kind
  }

  /// The one copy of `inside` and `kind`, for the app's life: `None` once [`KEPT_NESTS_BYTES`] are kept and
  /// this is not among them.
  fn of(inside: Vec<Container>, kind: ParagraphKind) -> Option<Self> {
    use std::sync::{LazyLock, Mutex};
    static NESTS: LazyLock<Mutex<Interned<NestHeld>>> = LazyLock::new(Mutex::default);
    let held = NestHeld {
      inside: inside.into(),
      kind,
    };
    let mut nests = NESTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(kept) = nests.find(&held) {
      return Some(Self(kept));
    }
    let weight = std::mem::size_of::<NestHeld>() + std::mem::size_of_val(&*held.inside);
    nests
      .keep(weight, KEPT_NESTS_BYTES, || Box::leak(Box::new(held)))
      .map(Self)
  }
}

impl std::fmt::Debug for Nest {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_list().entries(self.inside()).finish()?;
    write!(f, " {:?}", self.kind())
  }
}

/// What a note is: the word on its first line in Markdown (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`,
/// `[!CAUTION]`), which is its title and its color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NoteKind {
  #[default]
  Note,
  Tip,
  Important,
  Warning,
  Caution,
}

impl NoteKind {
  /// Every sort of note, in the order a [`ParagraphStyles`] keeps their looks.
  pub const ALL: [Self; 5] = [Self::Note, Self::Tip, Self::Important, Self::Warning, Self::Caution];

  /// The word Markdown writes it with: `NOTE` of `> [!NOTE]`.
  pub fn word(self) -> &'static str {
    match self {
      Self::Note => "NOTE",
      Self::Tip => "TIP",
      Self::Important => "IMPORTANT",
      Self::Warning => "WARNING",
      Self::Caution => "CAUTION",
    }
  }

  /// The sort `word` names, in any case: `note`, `Warning`.
  pub fn of_word(word: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|kind| kind.word().eq_ignore_ascii_case(word))
  }

  fn index(self) -> usize {
    Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0)
  }
}

/// How the text of a table's column is aligned: what the line under a Markdown table's head says of it (`---`,
/// `:--`, `:-:`, `--:`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellAlign {
  /// Nothing said: at the start, as the text around the table is.
  #[default]
  Start,
  Left,
  Center,
  Right,
}

impl ParagraphKind {
  /// How deep a list goes in a styled input: an item is at most this many lists in.
  pub const MAX_DEPTH: u8 = 8;

  /// How many columns a table has at most in a styled input.
  pub const MAX_COLUMNS: u8 = 64;

  /// How many blocks a paragraph stands in at most: what would be deeper stands in the innermost eight.
  pub const MAX_NEST: usize = 8;

  /// A cell of a table at `column` of its row, of the head or of a row under it, its text at the start.
  pub const fn cell(column: u8, header: bool) -> Self {
    Self::Cell {
      column,
      header,
      align: CellAlign::Start,
    }
  }

  /// The text of the footnote `label`, the label kept once for the app's life. A label that is empty, has a
  /// space in it or is longer than 64 bytes makes body text: Markdown reads no footnote of it.
  pub fn footnote(label: &str) -> Self {
    match intern_language(label) {
      Some(kept) if kept.len() == label.len() => Self::Footnote { label: kept },
      _ => Self::Body,
    }
  }

  /// `kind` in the blocks `inside`, outermost first: an item of a list in a quote is
  /// `within(&[Container::Quote], ParagraphKind::bullet())`. In no block it is `kind`, and body text in a quote,
  /// in a note or in what a `<details>` block holds is [`ParagraphKind::Quote`], [`ParagraphKind::Note`] and
  /// [`ParagraphKind::Detail`], with the blocks round that: every paragraph has one form. A line
  /// ([`ParagraphKind::Line`]) says no blocks: it goes on its paragraph.
  ///
  /// ```
  /// use lurq::components::{Container, ParagraphKind};
  ///
  /// let item = ParagraphKind::within(&[Container::Quote], ParagraphKind::bullet());
  /// assert_eq!(item.containers(), [Container::Quote]);
  /// assert_eq!(item.leaf(), ParagraphKind::bullet());
  /// assert_eq!(ParagraphKind::within(&[Container::Quote], ParagraphKind::Body), ParagraphKind::Quote);
  /// ```
  pub fn within(inside: &[Container], kind: Self) -> Self {
    let (mut path, kind) = match kind {
      Self::Within(nest) => ([inside, nest.inside()].concat(), nest.kind()),
      kind => (inside.to_vec(), kind),
    };
    let mut kind = kind.canonical();
    if kind.is_line() {
      return kind;
    }
    // The innermost are kept: what is nearest the text is what it is drawn as.
    let room = Self::MAX_NEST.saturating_sub(usize::from(kind.own_block().is_some()));
    if path.len() > room {
      path.drain(..path.len() - room);
    }
    for block in &mut path {
      if let Container::Item { depth } = block {
        *depth = (*depth).min(Self::MAX_DEPTH);
      }
    }
    if kind == Self::Body {
      kind = match path.last() {
        Some(Container::Quote) => Self::Quote,
        Some(Container::Note(sort)) => Self::Note(*sort),
        Some(Container::Details) => Self::Detail,
        _ => Self::Body,
      };
      if kind != Self::Body {
        path.pop();
      }
    }
    if path.is_empty() {
      return kind;
    }
    // Past what is kept for the app's life, a new nest is its paragraph alone: see `KEPT_NESTS_BYTES`.
    Nest::of(path, kind).map_or(kind, Self::Within)
  }

  /// The block a kind says by itself: a paragraph of a quote stands in a quote.
  fn own_block(self) -> Option<Container> {
    match self {
      Self::Quote => Some(Container::Quote),
      Self::Note(sort) => Some(Container::Note(sort)),
      Self::Summary { .. } | Self::Detail => Some(Container::Details),
      Self::Footnote { label } => Some(Container::Footnote(label)),
      _ => None,
    }
  }

  fn blocks(self) -> impl Iterator<Item = Container> {
    let (inside, kind): (&'static [Container], Self) = match self {
      Self::Within(nest) => (nest.inside(), nest.kind()),
      kind => (&[], kind),
    };
    inside.iter().copied().chain(kind.own_block())
  }

  /// The blocks the paragraph stands in, outermost first: none for body text, a quote for a paragraph of a
  /// quote. A summary stands in its `<details>` block, and a footnote's first paragraph in its footnote.
  pub fn containers(self) -> Vec<Container> {
    self.blocks().collect()
  }

  /// Whether the paragraph stands in the same blocks as `other`.
  pub fn same_blocks(self, other: Self) -> bool {
    self.blocks().eq(other.blocks())
  }

  /// What the paragraph is in the blocks it stands in: body text for a paragraph of a quote, of a note and of
  /// what a `<details>` block holds; an item for an item of a list in a quote. A summary and a footnote's first
  /// paragraph are themselves.
  pub fn leaf(self) -> Self {
    match self {
      Self::Within(nest) => nest.kind().leaf(),
      Self::Quote | Self::Note(_) | Self::Detail => Self::Body,
      kind => kind,
    }
  }

  /// The paragraph as `leaf` in the blocks this one stands in: an item for body text makes a paragraph of a
  /// quote an item of a list in the quote. What takes the place of a summary, or of a footnote's first
  /// paragraph, stands where their block does.
  pub fn with_leaf(self, leaf: Self) -> Self {
    let mut inside = self.containers();
    if matches!(self.leaf(), Self::Summary { .. } | Self::Footnote { .. }) {
      inside.pop();
    }
    Self::within(&inside, leaf)
  }

  /// The paragraph out of the innermost of what it is in: an item of a list in an item is an item of the list
  /// round it; any other item, a heading, a line of code is body text where it stands; body text in blocks
  /// stands in one block less. Body text in no block stays what it is.
  pub fn outer(self) -> Self {
    let leaf = self.leaf();
    if leaf.is_item() && leaf.depth() > 0 {
      return self.with_leaf(leaf.with_depth(leaf.depth() - 1));
    }
    let mut inside = self.containers();
    if matches!(leaf, Self::Body | Self::Summary { .. } | Self::Footnote { .. }) {
      inside.pop();
    }
    Self::within(&inside, Self::Body)
  }

  /// The paragraph as the blocks around it see it.
  pub(crate) fn placed(self) -> Placed {
    Placed {
      path: self.containers(),
      leaf: self.leaf(),
    }
  }

  /// Whether this is a paragraph of a `<details>` block: its summary, or one of what it holds.
  pub fn is_details(self) -> bool {
    self.blocks().any(|block| block == Container::Details)
  }

  /// Whether this is a cell of a table.
  pub fn is_cell(self) -> bool {
    matches!(self.leaf(), Self::Cell { .. })
  }

  /// Whether this is the cell that starts a table: the first of its head.
  pub fn starts_table(self) -> bool {
    matches!(
      self.leaf(),
      Self::Cell {
        column: 0,
        header: true,
        ..
      }
    )
  }

  /// An item of the outermost bulleted list.
  pub const fn bullet() -> Self {
    Self::Bullet { depth: 0 }
  }

  /// A line of the paragraph before it, its break written `\` in Markdown.
  pub const fn line() -> Self {
    Self::Line { spaces: false }
  }

  /// Whether it is a line of the paragraph before it: see [`ParagraphKind::Line`].
  pub fn is_line(self) -> bool {
    matches!(self, Self::Line { .. })
  }

  /// An item of the outermost numbered list, its list counted from 1.
  pub const fn ordered() -> Self {
    Self::Ordered { depth: 0, start: 1 }
  }

  /// An item of the outermost checklist, `checked` or not.
  pub const fn checklist(checked: bool) -> Self {
    Self::Checklist { checked, depth: 0 }
  }

  /// Whether this is an item of a list: bulleted, numbered or a checklist, in whatever blocks.
  pub fn is_item(self) -> bool {
    matches!(
      self.leaf(),
      Self::Bullet { .. } | Self::Ordered { .. } | Self::Checklist { .. }
    )
  }

  /// How many lists in an item is: 0 for the outermost, and for what is no item.
  pub fn depth(self) -> u8 {
    match self.leaf() {
      Self::Bullet { depth } | Self::Ordered { depth, .. } | Self::Checklist { depth, .. } => depth,
      _ => 0,
    }
  }

  /// The item `depth` lists in, up to [`Self::MAX_DEPTH`]; what is no item stays what it is.
  pub fn with_depth(self, depth: u8) -> Self {
    let depth = depth.min(Self::MAX_DEPTH);
    match self {
      Self::Within(nest) => Self::within(nest.inside(), nest.kind().with_depth(depth)),
      Self::Bullet { .. } => Self::Bullet { depth },
      Self::Ordered { start, .. } => Self::Ordered { depth, start },
      Self::Checklist { checked, .. } => Self::Checklist { checked, depth },
      kind => kind,
    }
  }

  /// A line of a block of code whose fence says `language`: the name of a language, and what a fence says after
  /// it (`rust` and `ignore` of `rust ignore`), kept once for the app's life: what the fences of the documents an
  /// app reads say. A name that is empty or longer than 64 bytes is none, and what follows a name is dropped
  /// where the whole is longer than 256 bytes. What is kept is bounded: once 4 MiB of fences and footnote labels
  /// are kept, a fence that says what none said before keeps only its language's name, where that is kept.
  pub fn code(language: Option<&str>) -> Self {
    Self::Code {
      language: language.and_then(intern_fence),
    }
  }

  /// The language of a line of a block of code, where its fence named one: the first word of what the fence
  /// says.
  pub fn language(self) -> Option<&'static str> {
    match self.leaf() {
      Self::Code { language } => language.and_then(|said| said.split_whitespace().next()),
      _ => None,
    }
  }

  /// What the fence of a line of a block of code says after its language, where it says more.
  ///
  /// ```
  /// use lurq::components::ParagraphKind;
  ///
  /// let line = ParagraphKind::code(Some("rust title=\"main.rs\""));
  /// assert_eq!(line.language(), Some("rust"));
  /// assert_eq!(line.fence_info(), Some("title=\"main.rs\""));
  /// assert_eq!(ParagraphKind::code(Some("rust")).fence_info(), None);
  /// ```
  pub fn fence_info(self) -> Option<&'static str> {
    match self.leaf() {
      Self::Code { language } => language
        .and_then(|said| said.split_once(char::is_whitespace))
        .map(|(_, info)| info.trim_start())
        .filter(|info| !info.is_empty()),
      _ => None,
    }
  }

  /// Whether this is a line of a block of code, in any language.
  pub fn is_code(self) -> bool {
    matches!(self.leaf(), Self::Code { .. })
  }

  /// Whether this is a line of a block of math.
  pub fn is_math(self) -> bool {
    self.leaf() == Self::Math
  }

  /// Whether this is a line Markdown reads no mark in: of a block of code, of math or of HTML.
  pub fn is_verbatim(self) -> bool {
    matches!(self.leaf(), Self::Code { .. } | Self::Math | Self::Html)
  }

  /// The kind as an input keeps it: a heading's level within 1 to 6, an item at most [`Self::MAX_DEPTH`] lists in.
  pub(crate) fn canonical(self) -> Self {
    match self {
      Self::Within(nest) => {
        let kind = nest.kind().canonical();
        if kind == nest.kind() {
          self
        } else {
          Self::within(nest.inside(), kind)
        }
      }
      Self::Heading(level) => Self::Heading(level.clamp(1, 6)),
      Self::Cell { column, header, align } => Self::Cell {
        column: column.min(Self::MAX_COLUMNS - 1),
        header,
        align,
      },
      kind if kind.depth() > Self::MAX_DEPTH => kind.with_depth(Self::MAX_DEPTH),
      kind => kind,
    }
  }

  /// Whether a paragraph of this kind goes on from one of `other` as one run: a list, a quote, a block of code.
  /// The two stand in the same blocks. The items of a checklist are one run, checked or not; the items of a
  /// numbered list whatever their `start`; an item of a list in an item, and the item after it, go on the list
  /// it is in; a line after a line break goes on its paragraph.
  pub fn continues(self, other: Self) -> bool {
    let (kind, other) = (self.canonical(), other.canonical());
    if kind.is_line() {
      return true;
    }
    if !kind.same_blocks(other) {
      return false;
    }
    match (kind.leaf(), other.leaf()) {
      // The cells of a table are one run; the first cell of a head starts another table.
      (kind, Self::Cell { .. }) if kind.is_cell() => !kind.starts_table(),
      // A summary starts a block, and a footnote's first paragraph a footnote; what they hold goes on from them.
      (Self::Summary { .. } | Self::Footnote { .. }, _) => false,
      (Self::Body, Self::Summary { .. } | Self::Footnote { .. }) => true,
      (kind, other) if kind.is_item() && other.is_item() && (kind.depth() > 0 || other.depth() > 0) => true,
      (Self::Checklist { .. }, Self::Checklist { .. }) | (Self::Ordered { .. }, Self::Ordered { .. }) => true,
      (kind, other) => kind == other,
    }
  }

  /// Whether this is a paragraph of the same sort as `other`, what a tool shows on: a heading of its level, an
  /// item of a list of its sort however deep, of a checklist checked or not, a line of code in any language, in
  /// whatever blocks it stands. A paragraph in a quote, in a note or in a `<details>` block, whatever it is
  /// there, is like the block's own.
  pub fn is_like(self, other: Self) -> bool {
    let (kind, other) = (self.canonical(), other.canonical());
    if kind == other {
      return true;
    }
    match other {
      Self::Quote => kind.blocks().any(|block| block == Container::Quote),
      Self::Note(sort) => kind.blocks().any(|block| block == Container::Note(sort)),
      Self::Detail => kind.is_details() && !matches!(kind.leaf(), Self::Summary { .. }),
      Self::Body | Self::Within(_) => false,
      other => match (kind.leaf(), other) {
        (Self::Bullet { .. }, Self::Bullet { .. })
        | (Self::Ordered { .. }, Self::Ordered { .. })
        | (Self::Checklist { .. }, Self::Checklist { .. })
        | (Self::Code { .. }, Self::Code { .. })
        | (Self::Cell { .. }, Self::Cell { .. })
        | (Self::Summary { .. }, Self::Summary { .. })
        | (Self::Footnote { .. }, Self::Footnote { .. })
        | (Self::Line { .. }, Self::Line { .. }) => true,
        (kind, other) => kind == other,
      },
    }
  }

  /// The kind of a paragraph an edit splits off one of this kind, in the blocks it stands in: an item of a
  /// checklist is not checked, what follows a divider or a footnote's first paragraph is body text, and what
  /// follows a summary is what its block holds.
  pub(crate) fn split_off(self) -> Self {
    match self {
      Self::Within(nest) => Self::within(nest.inside(), nest.kind().split_off()),
      Self::Checklist { depth, .. } => Self::Checklist { checked: false, depth },
      Self::Divider | Self::Footnote { .. } => Self::Body,
      Self::Summary { .. } => Self::Detail,
      kind => kind,
    }
  }
}

/// A paragraph as the blocks around it see it: the blocks it stands in, outermost first
/// ([`ParagraphKind::containers`]), and what it is in them ([`ParagraphKind::leaf`]).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placed {
  pub(crate) path: Vec<Container>,
  pub(crate) leaf: ParagraphKind,
}

impl Placed {
  /// Whether the paragraph starts a block of its own, its innermost: a summary its `<details>` block, a
  /// footnote's first paragraph its footnote.
  pub(crate) fn starts_block(&self) -> bool {
    matches!(
      self.leaf,
      ParagraphKind::Summary { .. } | ParagraphKind::Footnote { .. }
    )
  }

  /// Whether the block at `level` of its path is the one the paragraph before it, `before`, stands in there: the
  /// same blocks down to it, and the paragraph does not start it.
  pub(crate) fn goes_on(&self, before: Option<&Placed>, level: usize) -> bool {
    let Some(before) = before else {
      return false;
    };
    if before.path.len() <= level || self.path.len() <= level || before.path[..=level] != self.path[..=level] {
      return false;
    }
    !(level + 1 == self.path.len() && self.starts_block())
  }

  /// Whether the block at `level` of its path is one the paragraph may stand in after `before`: what a
  /// `<details>` block holds stands under its summary, what a footnote holds after its first paragraph, and what
  /// an item holds after the item, after an item of a list in it, or after what one of those holds.
  fn stands(&self, before: Option<&Placed>, level: usize) -> bool {
    match self.path[level] {
      Container::Quote | Container::Note(_) => true,
      Container::Details | Container::Footnote(_) => {
        (level + 1 == self.path.len() && self.starts_block()) || self.goes_on(before, level)
      }
      Container::Item { depth } => {
        self.goes_on(before, level)
          || before.is_some_and(|before| {
            before.path.len() >= level
              && before.path[..level] == self.path[..level]
              && match before.path.get(level) {
                None => before.leaf.is_item() && before.leaf.depth() >= depth,
                Some(Container::Item { depth: held }) => *held > depth,
                Some(_) => false,
              }
          })
      }
    }
  }

  /// The kind that says it.
  pub(crate) fn kind(&self) -> ParagraphKind {
    let inside = if self.starts_block() {
      &self.path[..self.path.len().saturating_sub(1)]
    } else {
      &self.path[..]
    };
    ParagraphKind::within(inside, self.leaf)
  }
}

/// The most bytes of what fences say and of footnote labels that are kept for the app's life, so that a kind
/// stays `Copy`. What a document says is kept once however often it is read, so only text that keeps changing
/// adds to it: a fence's line typed in an editor whose Markdown is read again at each key. 4 MiB is thousands of
/// fences typed out in full; past it, a fence that says what none said before is read as its language's name
/// where that is kept already and with none where not, and a new footnote label as body text.
const KEPT_NAMES_BYTES: usize = 4 * 1024 * 1024;

/// The most bytes of the blocks paragraphs stand in ([`Nest`]) that are kept for the app's life, as
/// [`KEPT_NAMES_BYTES`] are for names: a nest is kept once for each other path of blocks and kind in them, and
/// a document has few; a numbered list in a quote typed in an editor adds one for each number it starts from.
/// Past it, a paragraph in a new nest is read as what it is, in no block.
const KEPT_NESTS_BYTES: usize = 4 * 1024 * 1024;

/// What is kept once for the app's life, and how much of it, so that no more than a budget of it is ever kept.
pub(crate) struct Interned<T: ?Sized + 'static> {
  kept: std::collections::HashSet<&'static T>,
  bytes: usize,
}

impl<T: ?Sized + 'static> Default for Interned<T> {
  fn default() -> Self {
    Self {
      kept: std::collections::HashSet::new(),
      bytes: 0,
    }
  }
}

impl<T: ?Sized + Eq + std::hash::Hash + 'static> Interned<T> {
  /// The copy of `value` kept, where there is one.
  pub(crate) fn find(&self, value: &T) -> Option<&'static T> {
    self.kept.get(value).copied()
  }

  /// Keeps what `make` leaks, of `bytes`, where that keeps no more than `budget` in all: `None` (and nothing
  /// made) where it would.
  pub(crate) fn keep(&mut self, bytes: usize, budget: usize, make: impl FnOnce() -> &'static T) -> Option<&'static T> {
    if self.bytes.saturating_add(bytes) > budget {
      return None;
    }
    let kept = make();
    self.kept.insert(kept);
    self.bytes += bytes;
    Some(kept)
  }

  /// How many bytes are kept.
  #[cfg(test)]
  pub(crate) fn bytes(&self) -> usize {
    self.bytes
  }
}

/// The one copy of what a fence says, for the app's life: its language's name and, where the whole is not too
/// long, what it says after it, on one line. Past [`KEPT_NAMES_BYTES`], a fence that says what none said before is
/// its name alone, where that is kept.
fn intern_fence(said: &str) -> Option<&'static str> {
  let said = said.trim();
  let name = said.split_whitespace().next()?;
  if name.len() > 64 {
    return None;
  }
  if said.len() > 256 || said.contains(['\n', '\r']) {
    return intern(name);
  }
  intern(said).or_else(|| intern(name))
}

/// The one copy of a language's name, for the app's life.
fn intern_language(name: &str) -> Option<&'static str> {
  let name = name.split_whitespace().next()?;
  if name.len() > 64 {
    return None;
  }
  intern(name)
}

/// The one copy of `name`, for the app's life: `None` once [`KEPT_NAMES_BYTES`] are kept and `name` is not among
/// them.
fn intern(name: &str) -> Option<&'static str> {
  use std::sync::{LazyLock, Mutex};
  static NAMES: LazyLock<Mutex<Interned<str>>> = LazyLock::new(Mutex::default);
  let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
  if let Some(kept) = names.find(name) {
    return Some(kept);
  }
  names.keep(name.len(), KEPT_NAMES_BYTES, || Box::leak(name.into()))
}

impl DevtoolsInspectable for ParagraphKind {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.value_debug(self);
  }
}

/// What is drawn before a paragraph, in the room its indent leaves.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum ParagraphMarker {
  #[default]
  None,
  /// A dot `size` across, centred on the first row's text, `gap` before the text.
  Dot { size: f32, gap: f32, color: TextColor },
  /// The item's number and a full stop, in the paragraph's type, ending `gap` before the text.
  Number { gap: f32, color: TextColor },
  /// A bar `width` wide down the start of the paragraph, as high as all its rows: one bar down a run of
  /// paragraphs of the kind.
  Bar { width: f32, color: TextColor },
  /// The box of an item of a checklist, `size` square, centred on the first row's text, `gap` before the text:
  /// its corners of `radius`, an edge `edge_width` wide in `edge`. Checked, it is filled with `fill` and shows
  /// `icon` in `tick`.
  Check {
    size: f32,
    gap: f32,
    radius: f32,
    edge_width: f32,
    edge: TextColor,
    fill: TextColor,
    tick: TextColor,
    icon: Option<IconGlyph>,
  },
  /// A line `thickness` high across the input, in the middle of the paragraph's row: a divider's.
  Rule { thickness: f32, color: TextColor },
  /// The chevron of a summary, `size` square, centred on the first row's text, `gap` before the text: `open`
  /// while its block is shown open and `closed` while it is not. A press on it turns the block.
  Fold {
    size: f32,
    gap: f32,
    color: TextColor,
    open: IconGlyph,
    closed: IconGlyph,
  },
  /// The label of a footnote as Markdown writes it where the text refers to it (`[^1]`), in the paragraph's
  /// type, ending `gap` before the text.
  Label { gap: f32, color: TextColor },
  /// What a footnote's label says, as it is, ending `gap` before the text: the number of a footnote of a
  /// document that is read (`1.`).
  Mark { gap: f32, color: TextColor },
}

/// How the paragraphs of one kind are drawn: their type where it is not the
/// input's own, the room before their text, and what stands in that room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphStyle {
  /// Multiplies the input's font size.
  pub font_size_scale: Option<f32>,
  /// The size of the type in logical pixels, in place of a scale.
  pub font_size: Option<f32>,
  pub weight: Option<FontWeight>,
  pub line_height: Option<f32>,
  pub font_family: Option<std::sync::Arc<str>>,
  /// Upright or italic, in place of the input's: a quote's text.
  pub font_style: Option<crate::layout::text_style::FontStyle>,
  pub color: Option<TextColor>,
  /// A line under the paragraph, across its room, under the room it keeps under its text: its thickness in
  /// logical pixels and its color. What a document draws under a heading of the second level.
  pub rule_under: Option<(f32, TextColor)>,
  /// The room before the text, in logical pixels.
  pub indent: f32,
  /// The room after what a block of the kind holds, in logical pixels: a note's, inside its fill. Paragraphs
  /// that are no block keep none.
  pub indent_end: f32,
  pub marker: ParagraphMarker,
  /// A fill behind the paragraph, across the input: one fill behind a run of paragraphs of the kind.
  pub background: Option<TextColor>,
  /// The radius of the fill's corners, in logical pixels.
  pub background_radius: f32,
  /// An edge inside the run's box, in the fill's corners: its width in logical pixels and its color. Drawn over
  /// the band that names the run, as a code card's edge is.
  pub edge: Option<(f32, TextColor)>,
  /// Whether paragraphs of the kind that follow one another stand with no room between them, as the lines of a
  /// block of code do.
  pub joined: bool,
  /// The room between two paragraphs of the kind that follow one another, in place of the styles' gap: the
  /// items of a list, closer than the blocks around them. `None` is the gap.
  pub item_gap: Option<f32>,
  /// The room above a run of paragraphs of the kind, inside its fill and its bar, besides the gap before it.
  pub padding_top: f32,
  /// The room under a run of paragraphs of the kind, inside its fill and its bar, besides the gap after it.
  pub padding_bottom: f32,
  /// The family of the type of the marker's text (a numbered item's number), in place of the paragraph's.
  pub marker_font_family: Option<std::sync::Arc<str>>,
  /// The size of the marker's text in logical pixels, in place of the paragraph's.
  pub marker_font_size: Option<f32>,
  /// The weight of the marker's text, in place of the paragraph's.
  pub marker_weight: Option<FontWeight>,
  /// A band over a run of paragraphs of the kind that names it, inside its fill: a block of code's language. Drawn
  /// where the run has a name, the language of its first line.
  pub header: Option<ParagraphHeader>,
}

/// The band over a run of paragraphs that names it, as a code block's bar names its language: as high as told,
/// its name at its start in a type of its own, over a fill and a line under it where told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphHeader {
  /// Its height, in logical pixels: the room the run keeps above its first paragraph's text for it.
  pub height: f32,
  /// The room before the name, from the start of the run's fill.
  pub padding_x: f32,
  /// The family of the name's type, in place of the paragraph's.
  pub font_family: Option<std::sync::Arc<str>>,
  /// The size of the name's type in logical pixels, in place of the paragraph's.
  pub font_size: Option<f32>,
  pub weight: Option<FontWeight>,
  /// The color of the name, in place of the paragraph's.
  pub color: Option<TextColor>,
  /// A fill behind the band, across the input.
  pub background: Option<TextColor>,
  /// A line under the band, across the input: its thickness and its color.
  pub line: Option<(f32, TextColor)>,
  /// What the band says for a language, in place of the language's own word: `Bash` for `bash`.
  pub label: Option<HeaderLabel>,
  /// What the band says where its run has no name of its own: a note's title. A band with a title is drawn over
  /// every run of the kind.
  pub title: Option<std::sync::Arc<str>>,
  /// An icon before the name, `size` square, the name `gap` after it: its glyph, its size, the gap, and its
  /// color where it is not the name's.
  pub icon: Option<(IconGlyph, f32, f32, Option<TextColor>)>,
  /// The room over the name and under it inside the band: the name stands in the middle of what is left.
  pub padding_y: (f32, f32),
}

/// What a band says for the name of its run: a language's display name for the word of its fence. Two are equal
/// where they are the same function.
#[derive(Clone)]
pub struct HeaderLabel(std::sync::Arc<dyn Fn(&str) -> String + Send + Sync>);

impl HeaderLabel {
  pub fn new(label: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
    Self(std::sync::Arc::new(label))
  }

  /// What the band says for `name`.
  pub fn of(&self, name: &str) -> String {
    (self.0)(name)
  }
}

impl PartialEq for HeaderLabel {
  fn eq(&self, other: &Self) -> bool {
    std::sync::Arc::ptr_eq(&self.0, &other.0)
  }
}

impl std::fmt::Debug for HeaderLabel {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("HeaderLabel(..)")
  }
}

impl ParagraphHeader {
  /// A band `height` high, its name `padding_x` in.
  pub fn new(height: f32, padding_x: f32) -> Self {
    Self {
      height,
      padding_x,
      ..Self::default()
    }
  }

  pub fn font_family(mut self, family: impl Into<std::sync::Arc<str>>) -> Self {
    self.font_family = Some(family.into());
    self
  }

  pub fn font_size(mut self, size: f32) -> Self {
    self.font_size = Some(size);
    self
  }

  pub fn weight(mut self, weight: FontWeight) -> Self {
    self.weight = Some(weight);
    self
  }

  pub fn color(mut self, color: impl Into<TextColor>) -> Self {
    self.color = Some(color.into());
    self
  }

  pub fn background(mut self, color: impl Into<TextColor>) -> Self {
    self.background = Some(color.into());
    self
  }

  /// What the band says over a run that has no name of its own.
  pub fn title(mut self, title: impl Into<std::sync::Arc<str>>) -> Self {
    self.title = Some(title.into());
    self
  }

  /// An icon before the name, `size` square, the name `gap` after it.
  pub fn icon(mut self, icon: IconGlyph, size: f32, gap: f32) -> Self {
    self.icon = Some((icon, size, gap, None));
    self
  }

  /// The room over the name and under it inside the band.
  pub fn padding_y(mut self, top: f32, bottom: f32) -> Self {
    self.padding_y = (top, bottom);
    self
  }

  /// A line `thickness` high under the band.
  pub fn line(mut self, thickness: f32, color: impl Into<TextColor>) -> Self {
    self.line = Some((thickness, color.into()));
    self
  }

  /// What the band says for a language, in place of its word: `Bash` for `bash`. A run with no language has no
  /// band either way.
  pub fn label(mut self, label: HeaderLabel) -> Self {
    self.label = Some(label);
    self
  }
}

impl ParagraphStyle {
  pub fn new() -> Self {
    Self::default()
  }

  /// The size of the type in logical pixels.
  pub fn font_size(mut self, size: f32) -> Self {
    self.font_size = Some(size);
    self
  }

  /// The size of the type as a multiple of the input's.
  pub fn font_size_scale(mut self, scale: f32) -> Self {
    self.font_size_scale = Some(scale);
    self
  }

  pub fn weight(mut self, weight: FontWeight) -> Self {
    self.weight = Some(weight);
    self
  }

  pub fn line_height(mut self, line_height: f32) -> Self {
    self.line_height = Some(line_height);
    self
  }

  pub fn font_family(mut self, family: impl Into<std::sync::Arc<str>>) -> Self {
    self.font_family = Some(family.into());
    self
  }

  pub fn color(mut self, color: impl Into<TextColor>) -> Self {
    self.color = Some(color.into());
    self
  }

  /// A band over a run of paragraphs of the kind that names it: a block of code's language
  /// ([`ParagraphKind::language`]). A run with no name has none.
  pub fn header(mut self, header: ParagraphHeader) -> Self {
    self.header = Some(header);
    self
  }

  /// The room before the text.
  pub fn indent(mut self, indent: f32) -> Self {
    self.indent = indent;
    self
  }

  /// The room after what a block of the kind holds, inside its fill: a note's.
  pub fn indent_end(mut self, indent: f32) -> Self {
    self.indent_end = indent;
    self
  }

  pub fn marker(mut self, marker: ParagraphMarker) -> Self {
    self.marker = marker;
    self
  }

  /// A fill behind the paragraph, across the input, with corners of `radius`.
  pub fn background(mut self, color: impl Into<TextColor>, radius: f32) -> Self {
    self.background = Some(color.into());
    self.background_radius = radius;
    self
  }

  /// An edge `width` wide inside the run's box, in the corners of its fill: a code card's 1 px edge.
  pub fn edge(mut self, width: f32, color: impl Into<TextColor>) -> Self {
    self.edge = Some((width, color.into()));
    self
  }

  /// Whether paragraphs of the kind that follow one another stand with no room between them.
  pub fn joined(mut self, joined: bool) -> Self {
    self.joined = joined;
    self
  }

  /// The room between two paragraphs of the kind that follow one another, in place of the styles' gap.
  pub fn item_gap(mut self, gap: f32) -> Self {
    self.item_gap = Some(gap);
    self
  }

  /// The room above and under a run of paragraphs of the kind, inside its fill and its bar.
  pub fn padding_y(mut self, top: f32, bottom: f32) -> Self {
    self.padding_top = top;
    self.padding_bottom = bottom;
    self
  }

  /// The family of the type the marker's text is drawn in: a numbered item's number in a mono face.
  pub fn marker_font_family(mut self, family: impl Into<std::sync::Arc<str>>) -> Self {
    self.marker_font_family = Some(family.into());
    self
  }

  /// The size of the marker's text in logical pixels.
  pub fn marker_font_size(mut self, size: f32) -> Self {
    self.marker_font_size = Some(size);
    self
  }

  /// The weight of the marker's text.
  pub fn marker_weight(mut self, weight: FontWeight) -> Self {
    self.marker_weight = Some(weight);
    self
  }

  /// The type of the marker's text over the paragraph's `text`: `None` where the style says nothing of it, and
  /// the marker is in the paragraph's type.
  pub(crate) fn marker_text(&self, text: &TextStyle) -> Option<TextStyle> {
    let size = self.marker_font_size.filter(|size| size.is_finite() && *size > 0.0);
    if self.marker_font_family.is_none() && size.is_none() && self.marker_weight.is_none() {
      return None;
    }
    let mut marker = text.clone();
    if let Some(family) = &self.marker_font_family {
      marker.font_family = family.clone();
    }
    if let Some(size) = size {
      marker.font_size = size;
    }
    if let Some(weight) = self.marker_weight {
      marker.weight = weight;
    }
    Some(marker)
  }

  /// The paragraph's type over the input's own.
  pub(crate) fn text(&self, base: &TextStyle) -> TextStyle {
    let mut text = base.clone();
    if let Some(size) = self.font_size.filter(|size| size.is_finite() && *size > 0.0) {
      text.font_size = size;
    } else if let Some(scale) = self.font_size_scale.filter(|scale| scale.is_finite() && *scale > 0.0) {
      text.font_size *= scale;
    }
    if let Some(weight) = self.weight {
      text.weight = weight;
    }
    if let Some(line_height) = self.line_height.filter(|height| height.is_finite() && *height > 0.0) {
      text.line_height = line_height;
    }
    if let Some(family) = &self.font_family {
      text.font_family = family.clone();
    }
    if let Some(style) = self.font_style {
      text.style = style;
    }
    text
  }
}

/// How a styled input draws each kind of paragraph, and the room it leaves
/// between one paragraph and the next. The default draws every kind as body
/// text with no room between.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParagraphStyles {
  /// The room between two paragraphs, in logical pixels.
  pub gap: f32,
  pub body: ParagraphStyle,
  /// Headings of the levels 1 to 6.
  pub headings: [ParagraphStyle; 6],
  pub bullet: ParagraphStyle,
  pub ordered: ParagraphStyle,
  pub quote: ParagraphStyle,
  pub code: ParagraphStyle,
  /// Items of a checklist.
  pub checklist: ParagraphStyle,
  /// Items of a checklist that are checked, in place of `checklist`: `None` draws them as the others.
  pub checked: Option<ParagraphStyle>,
  pub divider: ParagraphStyle,
  /// The cells of a table: their type, the room round their text (`indent` before and after it, `padding_top`
  /// above and under it) and the fill of their rows (`background`). What it says of the table: the lines
  /// between the cells and the rows, and round the table (`edge`), and the radius of the table's corners
  /// (`background_radius`).
  pub cell: ParagraphStyle,
  /// The cells of a table's head, in place of `cell`: their type, the room round their text and the fill of the
  /// head. `None` draws them as the others.
  pub header_cell: Option<ParagraphStyle>,
  /// The paragraphs of a note, of each sort in the order of [`NoteKind::ALL`]: its fill, the bar down its start,
  /// and the band over it that says its title ([`ParagraphStyle::header`], with a title and an icon).
  pub notes: [ParagraphStyle; 5],
  /// The summary of a `<details>` block: its marker is the chevron a press turns ([`ParagraphMarker::Fold`]).
  pub summary: ParagraphStyle,
  /// The paragraphs a `<details>` block holds.
  pub detail: ParagraphStyle,
  /// The text of a footnote: its marker is its label ([`ParagraphMarker::Label`]).
  pub footnote: ParagraphStyle,
  /// The lines of a block of HTML, in place of `body`: `None` draws them as body text, so that a block is as
  /// high written as the text it says is where the document is read.
  pub html: Option<ParagraphStyle>,
  /// The fill of every other row under a table's head, the second first, in place of the cells' own.
  pub stripe: Option<TextColor>,
  /// The line over the footnotes a document shows at its end, numbered: its thickness, its color, how wide it
  /// is and the room under it. Over the first of them, which is numbered `1.`.
  pub footnotes_rule: Option<(f32, TextColor, f32, f32)>,
  /// The least a column of a table is wide, in logical pixels. The columns of a table are of one width and fill
  /// the input's; a table of more columns than there is room for is wider than the input.
  pub column_min_width: f32,
}

impl ParagraphStyles {
  pub fn new() -> Self {
    Self::default()
  }

  /// The room between two paragraphs.
  pub fn gap(mut self, gap: f32) -> Self {
    self.gap = gap;
    self
  }

  /// The fill of every other row under a table's head.
  pub fn stripe(mut self, stripe: impl Into<TextColor>) -> Self {
    self.stripe = Some(stripe.into());
    self
  }

  /// The least a column of a table is wide.
  pub fn column_min_width(mut self, width: f32) -> Self {
    self.column_min_width = width;
    self
  }

  /// How paragraphs of `kind` are drawn: lines of code in every language for any `Code`. A kind in blocks
  /// ([`ParagraphKind::Within`]) has no style of its own: it is drawn as what it is in them, in the room and
  /// under the look its blocks' kinds give (`Quote`, `Note`, `Summary` and `Detail`, `Footnote`).
  pub fn with(mut self, kind: ParagraphKind, style: ParagraphStyle) -> Self {
    match kind.canonical() {
      ParagraphKind::Body => self.body = style,
      ParagraphKind::Heading(level) => self.headings[usize::from(level) - 1] = style,
      ParagraphKind::Bullet { .. } => self.bullet = style,
      ParagraphKind::Ordered { .. } => self.ordered = style,
      ParagraphKind::Quote => self.quote = style,
      ParagraphKind::Code { .. } => self.code = style,
      ParagraphKind::Checklist { checked: false, .. } => self.checklist = style,
      ParagraphKind::Checklist { checked: true, .. } => self.checked = Some(style),
      ParagraphKind::Divider => self.divider = style,
      ParagraphKind::Cell { header: false, .. } => self.cell = style,
      ParagraphKind::Cell { header: true, .. } => self.header_cell = Some(style),
      ParagraphKind::Note(kind) => self.notes[kind.index()] = style,
      ParagraphKind::Summary { .. } => self.summary = style,
      ParagraphKind::Detail => self.detail = style,
      ParagraphKind::Footnote { .. } => self.footnote = style,
      // A block of math is drawn as a block of code.
      ParagraphKind::Math => self.code = style,
      ParagraphKind::Html => self.html = Some(style),
      // A line is drawn as the paragraph it goes on, and a paragraph in blocks as what it is in them.
      ParagraphKind::Line { .. } | ParagraphKind::Within(_) => {}
    }
    self
  }

  /// The style of paragraphs of `kind`.
  pub fn of(&self, kind: ParagraphKind) -> &ParagraphStyle {
    match kind.canonical() {
      ParagraphKind::Body => &self.body,
      ParagraphKind::Heading(level) => &self.headings[usize::from(level) - 1],
      ParagraphKind::Bullet { .. } => &self.bullet,
      ParagraphKind::Ordered { .. } => &self.ordered,
      ParagraphKind::Quote => &self.quote,
      ParagraphKind::Code { .. } => &self.code,
      ParagraphKind::Checklist { checked: false, .. } => &self.checklist,
      ParagraphKind::Checklist { checked: true, .. } => self.checked.as_ref().unwrap_or(&self.checklist),
      ParagraphKind::Divider => &self.divider,
      ParagraphKind::Cell { header: false, .. } => &self.cell,
      ParagraphKind::Cell { header: true, .. } => self.header_cell.as_ref().unwrap_or(&self.cell),
      ParagraphKind::Note(kind) => &self.notes[kind.index()],
      ParagraphKind::Summary { .. } => &self.summary,
      ParagraphKind::Detail => &self.detail,
      ParagraphKind::Footnote { .. } => &self.footnote,
      ParagraphKind::Math => &self.code,
      ParagraphKind::Html => self.html.as_ref().unwrap_or(&self.body),
      ParagraphKind::Within(nest) => self.of(nest.kind()),
      // A line by itself, at the start of the text, is body text.
      ParagraphKind::Line { .. } => &self.body,
    }
  }
}

/// The text of each hard paragraph of `text`, without its line break, as the
/// input lays them out: one more after a last line break, and one for no text.
pub(crate) fn paragraph_ranges(text: &str) -> Vec<Range<usize>> {
  let mut ranges = Vec::new();
  let mut open = true;
  for (range, ending) in LineIter::new(text) {
    ranges.push(range);
    open = ending != LineEnding::None;
  }
  if open {
    ranges.push(text.len()..text.len());
  }
  ranges
}

/// The paragraph the caret at `byte` stands in.
pub(crate) fn paragraph_of(ranges: &[Range<usize>], byte: usize) -> usize {
  ranges.partition_point(|range| range.start <= byte).saturating_sub(1)
}

/// `kinds` as an input keeps them over a text of `count` paragraphs: one for each, body where none was given. A
/// paragraph that says a block it cannot stand in where it is stands out of it: what a `<details>` block holds
/// that is under no summary, what a footnote holds after no footnote, what an item holds after no item.
pub(crate) fn normalize_kinds(mut kinds: Vec<ParagraphKind>, count: usize) -> Vec<ParagraphKind> {
  kinds.resize(count, ParagraphKind::Body);
  // The paragraph the one being read follows, past the lines that go on it.
  let mut before: Option<Placed> = None;
  for kind in &mut kinds {
    *kind = kind.canonical();
    if kind.is_line() {
      // A line after a summary is the first of what the block holds: a summary is one line.
      if let Some(owner) = before
        .as_ref()
        .filter(|owner| matches!(owner.leaf, ParagraphKind::Summary { .. }))
      {
        *kind = ParagraphKind::within(&owner.path, ParagraphKind::Body);
        before = Some(kind.placed());
      }
      continue;
    }
    let mut placed = kind.placed();
    let (mut level, mut moved) = (0, false);
    while level < placed.path.len() {
      if placed.stands(before.as_ref(), level) {
        level += 1;
      } else {
        placed.path.remove(level);
        moved = true;
      }
    }
    if moved {
      *kind = placed.kind();
      placed = kind.placed();
    }
    before = Some(placed);
  }
  normalize_tables(&mut kinds);
  kinds
}

/// Makes the cells among `kinds` the tables they are, whatever an edit left of them: the cells of a run in the
/// same blocks, from its first to the last that is of the head (`header`, and not at column 0 after the first),
/// are the table's head, numbered from 0; the cells after them are its rows, as many cells a row as the head has,
/// each in the alignment of its column. A cell of a head at column 0 starts another table.
fn normalize_tables(kinds: &mut [ParagraphKind]) {
  let cell_of = |kind: ParagraphKind| match kind.leaf() {
    ParagraphKind::Cell { column, header, align } => Some((column, header, align)),
    _ => None,
  };
  // A cell is one paragraph: a line that would go on it is body text where the table stands.
  for index in 1..kinds.len() {
    if kinds[index].is_line() && kinds[index - 1].is_cell() {
      kinds[index] = kinds[index - 1].with_leaf(ParagraphKind::Body);
    }
  }
  let mut index = 0;
  while index < kinds.len() {
    if !kinds[index].is_cell() {
      index += 1;
      continue;
    }
    let (start, home) = (index, kinds[index]);
    let mut columns = 1;
    while columns < usize::from(ParagraphKind::MAX_COLUMNS)
      && kinds
        .get(start + columns)
        .is_some_and(|next| next.same_blocks(home) && matches!(cell_of(*next), Some((column, true, _)) if column != 0))
    {
      columns += 1;
    }
    let aligns: Vec<CellAlign> = kinds[start..start + columns]
      .iter()
      .map(|kind| cell_of(*kind).map_or(CellAlign::Start, |(.., align)| align))
      .collect();
    for (column, align) in aligns.iter().enumerate() {
      kinds[start + column] = home.with_leaf(ParagraphKind::Cell {
        column: column as u8,
        header: true,
        align: *align,
      });
    }
    let mut at = start + columns;
    let mut place = 0;
    while at < kinds.len() && kinds[at].is_cell() && kinds[at].same_blocks(home) && !kinds[at].starts_table() {
      kinds[at] = home.with_leaf(ParagraphKind::Cell {
        column: (place % columns) as u8,
        header: false,
        align: aligns[place % columns],
      });
      place += 1;
      at += 1;
    }
    index = at;
  }
}

/// The kinds after an edit that replaced the bytes `replaced` of the text
/// whose paragraphs were `before` with text that left the paragraphs `after`,
/// `inserted` bytes long: a paragraph the edit split gives its kind to both
/// halves, and paragraphs it joined take the kind of the first. What is split
/// off an item of a checklist is not checked, and what is split off a divider
/// is body text ([`ParagraphKind::split_off`]).
pub(crate) fn splice_kinds(
  kinds: &[ParagraphKind],
  before: &[Range<usize>],
  after: &[Range<usize>],
  replaced: Range<usize>,
  inserted: usize,
) -> Vec<ParagraphKind> {
  let kinds = normalize_kinds(kinds.to_vec(), before.len());
  let first = paragraph_of(before, replaced.start);
  let last = paragraph_of(before, replaced.end);
  let added = paragraph_of(after, replaced.start + inserted) - paragraph_of(after, replaced.start);
  let mut out = Vec::with_capacity(after.len());
  out.extend_from_slice(&kinds[..=first]);
  out.extend(std::iter::repeat_n(kinds[first].split_off(), added));
  out.extend_from_slice(&kinds[(last + 1).min(kinds.len())..]);
  normalize_kinds(out, after.len())
}

/// The kinds after text that brought kinds of its own was inserted at `start`, `inserted` bytes long: `kinds` are
/// those of the text as it is now, moved over the edit ([`splice_kinds`]), `after` its paragraphs, and `pasted`
/// one kind for each paragraph of what was inserted.
///
/// A single paragraph goes into the line it is put in and leaves it what it was, unless the line held nothing
/// else. Of several, the first goes on from the text before it and takes its own kind only where there is none;
/// those between come with their kinds; the last gives its kind to the text after it, unless it is empty (text
/// that ended in a line break), which leaves that text what it was.
pub(crate) fn place_kinds(
  mut kinds: Vec<ParagraphKind>,
  after: &[Range<usize>],
  start: usize,
  inserted: usize,
  pasted: &[ParagraphKind],
) -> Vec<ParagraphKind> {
  let first = paragraph_of(after, start);
  let last = paragraph_of(after, start + inserted);
  if kinds.len() != after.len() || pasted.len() != last - first + 1 {
    return kinds;
  }
  let nothing_before = after[first].start == start;
  let nothing_after = after[last].end == start + inserted;
  if first == last {
    if nothing_before && nothing_after {
      kinds[first] = pasted[0].canonical();
    }
    return kinds;
  }
  if nothing_before {
    kinds[first] = pasted[0].canonical();
  }
  for index in first + 1..last {
    kinds[index] = pasted[index - first].canonical();
  }
  if after[last].start != start + inserted {
    kinds[last] = pasted[last - first].canonical();
  }
  kinds
}

#[cfg(test)]
#[path = "../../../tests/input/text_input/paragraph_ops.rs"]
mod tests;
