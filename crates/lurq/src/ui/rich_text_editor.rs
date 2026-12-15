//! A rich text editor: formatted text typed into a box under a bar of its tools.

use std::sync::{
  Arc,
  atomic::{AtomicBool, Ordering},
};

use parking_lot::Mutex;

use super::{
  alert::AlertVariant,
  button::{Button, ButtonPart, ButtonSize, ButtonVariant},
  code_block::{CodeBlock, CodePiece},
  field::{FieldControl, InField},
  icon::Icon,
  icons,
  input::{Input, InputSize},
  link_trigger::{LinkOffer, LinkTrigger, PendingTrigger, pending_trigger},
  names,
  part_style::{FontFamily, Length, PartStyle},
  picture::Picture,
  popover::{Popover, PopoverPart},
  recipe::{Interaction, Name, Recipe, ResolvedPart, ResolvedRecipe},
  select::{Select, SelectPart},
  text_box::{self, BoxStates, Judgment, TextBoxState},
  theme::{Themed, current_theme},
  toggle::{Toggle, TogglePart},
  toolbar::{Toolbar, ToolbarItem, ToolbarPart},
};
use crate::{
  app::{
    component::Component,
    ctx::{Ctx, Placement},
    events::{ClipboardImage, EditCommand, KeyboardEvent, MouseEvent, PasteEvent},
    theme::{BorderSize, IconSize, OpacityLevel, PaletteColor, RadiusSize, ShadowStyle, Theme, TypographyStyle},
  },
  components::{
    BuiltBlock, Column, Container, HeaderLabel, InlineObject, InlineObjectKind, InputBlock, InputLinks, LinkAside,
    LinkClick, LinkPresenter, LinkTooltip, LinkTooltips, LinkTooltipsProps, MarkPresence, MarkdownCode,
    MarkdownCodeBlocks, MarkdownLink, MarkdownLinkPresentation, NoteKind, ParagraphHeader, ParagraphKind,
    ParagraphMarker, ParagraphStyle, ParagraphStyles, Popup, RichText, Row, SelectionStyle, StyledChange, StyledSpan,
    StyledText, TableChange, TablePlace, TextHighlight, TextInput, TextInputController, TextMark, TooltipHover,
    styled_text::TableStep,
  },
  core::{ElementRef, Signal},
  layout::{Alignment, layout_kind::Justify, text_style::FontWeight},
  node::{CursorIcon, Element, TextColor, border::Border},
};

mod look;

pub(crate) use look::{DocumentLook, document_recipe};

/// The parts of a rich text editor a recipe styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum RichTextEditorPart {
  /// The editor's box: its width, its fill, its edge and its corners.
  Root,
  /// What the editor says of the bar of its tools: laid over a toolbar's root.
  Toolbar,
  /// What the editor says of a tool: laid over the root of a toolbar's button or toggle.
  Tool,
  /// What the editor says of a tool that is on, after `Tool`: laid over a toggle's root while it is on.
  ToolOn,
  /// What the editor says of a tool's icon: laid over the icon of a button or a toggle.
  ToolIcon,
  /// What the editor says of the control that chooses a paragraph's style: laid over a select's trigger.
  Style,
  /// What the editor says of that control's chevron: laid over a select's chevron.
  StyleChevron,
  /// What the editor says of the list of styles: laid over a select's panel.
  StyleList,
  /// The box that is typed in: its padding, the type and color of body text, and the room between two paragraphs
  /// (its gap).
  Content,
  /// What the box shows while it holds nothing: laid over the content's type.
  Placeholder,
  /// A heading of the first level: its type, over the content's. The vertical padding of this part and of every
  /// part of a kind of paragraph is the room above and under a run of the kind, besides the content's gap (and
  /// inside a quote's bar and a block of code's fill), and its gap the room between two paragraphs of the kind,
  /// in place of the content's: what a list's items are closer by. Neither is there unless told.
  Heading1,
  /// A heading of the second level. A heading's underline is a line under it, as wide as the document: the rule
  /// a document's second level has in some looks. None unless told.
  Heading2,
  /// A heading of the third level.
  Heading3,
  /// A heading of the fourth level.
  Heading4,
  /// A heading of the fifth level.
  Heading5,
  /// A heading of the sixth level.
  Heading6,
  /// An item of a bulleted list: the room before its text (its start padding).
  Bullet,
  /// The dot before an item: its width is the dot's, its gap the room to the text, its foreground the color.
  BulletMark,
  /// An item of a numbered list: the room before its text.
  Ordered,
  /// The number before an item: its gap the room to the text, its foreground the color, and its type (family,
  /// size, weight), where told, the number's in place of the item's.
  OrderedMark,
  /// A paragraph of a quote: the room before its text, and its color.
  Quote,
  /// The bar down the start of a quote: its width, and its foreground the color.
  QuoteMark,
  /// A line of a block of code: its type, the room before its text, its fill and the fill's radius.
  CodeBlock,
  /// The bar over a block of code that names its language (a fence's ```` ```rust ````), as a `CodeBlock`'s bar
  /// does: its height, its start padding the room before the name, its type and color the name's, its fill, and
  /// its underline the line under it. A block with no language has none.
  CodeBar,
  /// An item of a checklist: the room before its text.
  Checklist,
  /// An item of a checklist that is checked, after `Checklist`: its color.
  ChecklistChecked,
  /// The box before an item of a checklist: its width is its side, its gap the room to the text, its radius and
  /// its edge.
  ChecklistMark,
  /// The box of an item that is checked, after `ChecklistMark`: its fill, its edge, and its foreground the color of
  /// the tick in it.
  ChecklistMarkChecked,
  /// A divider: its height is its line's, its fill the line's color, and its vertical padding the room above and
  /// under it.
  Divider,
  /// A table: its edge is the lines between its cells and its rows and the line round it, its radius that of its
  /// corners, and its minimum width the least a column is wide. Its columns are of one width and fill the
  /// content's.
  Table,
  /// A cell of a table's head: its type and its color, the room round its text (its padding), and its fill the
  /// head's. Where it says no size, its type is the content's at the scale the theme's Markdown gives a table's
  /// head (`ThemeMarkdown::table_header`), so that a table is as high edited as it is read.
  TableHeader,
  /// A cell of a table under its head: its type and its color, the room round its text, and its fill its row's.
  /// Where it says no size, its type is the content's at the scale of `ThemeMarkdown::table_cell`.
  TableCell,
  /// Every other row under a table's head, the second first: its fill, in place of the cell's.
  TableStripe,
  /// A paragraph of a note (`> [!NOTE]`): its type, the room before its text (its horizontal padding) and above
  /// and under the note (its vertical padding), the room between two paragraphs of it (its gap), the radius of
  /// its fill. Its fill is the muted form of the color of its sort and the bar down its start the color itself,
  /// as a callout's are. Where it says no size, its type is the content's at 14 in 15, as the theme's Markdown
  /// draws what a note holds.
  Note,
  /// The title of a note, over it: its type, and its gap the room under it. Its color is the note's sort's.
  NoteTitle,
  /// The bar down the start of a note and the icon before its title: its width is the bar's, its height the
  /// icon's side, its gap the room between the icon and the title.
  NoteMark,
  /// A `<details>` block: its edge and the radius of its corners.
  Details,
  /// The summary of a `<details>` block: its type and its color, the room round its text (its padding), its fill.
  DetailsSummary,
  /// The chevron before a summary, which a press turns: its width is its side, its gap the room to the text, its
  /// foreground the color.
  DetailsMark,
  /// A paragraph of what a `<details>` block holds: its type, the room round the block's text (its padding), and
  /// its gap the room between two paragraphs.
  DetailsContent,
  /// The text of a footnote: its type, and the room before its text (its start padding), where its label stands.
  Footnote,
  /// The label before a footnote (`[^1]`): its gap the room to the text, its foreground the color, and its type.
  FootnoteMark,
  /// Code in a sentence: its fill, the fill's radius, its horizontal padding (which the text beside it is moved
  /// by), its color and its type (family, size, weight, slant), over the theme's mark of code
  /// (`ThemeTextMarks::code`). Nothing unless told: the theme's.
  InlineCode,
  /// Bold words in a sentence: their color and their type (family, size, weight, slant), over the theme's mark
  /// (`ThemeTextMarks::bold`). Nothing unless told: the theme's. As every part is, the part of a mark is styled
  /// by the editor's states and by the states an app gives a document
  /// ([`MarkdownProps::state`](crate::components::MarkdownProps::state)): the look of a mark in one kind of
  /// document.
  Bold,
  /// Words in italics in a sentence, over the theme's mark (`ThemeTextMarks::italic`): as `Bold`.
  Italic,
  /// Underlined words in a sentence, over the theme's mark (`ThemeTextMarks::underline`): as `Bold`.
  Underline,
  /// Struck words in a sentence, over the theme's mark (`ThemeTextMarks::strikethrough`): as `Bold`. Their color
  /// is the line's through them too.
  Strikethrough,
  /// The row under the box: what it says of the editor.
  Footer,
  /// A text of the footer.
  FooterText,
  /// What the editor says of the panel a link is given in: laid over a popover's panel.
  LinkPanel,
  /// The list a link trigger opens under it ([`RichTextEditor::link_trigger`]): a mentions field's list.
  OfferPanel,
  /// One offer in that list: what is pressed, and what is highlighted while it is the one Enter chooses.
  Offer,
  /// The icon of an offer, where it has one.
  OfferIcon,
  /// The label of an offer.
  OfferLabel,
  /// The line under an offer's label, where it has one.
  OfferDescription,
}

names!(RichTextEditorPart {
  Root => "root",
  Toolbar => "toolbar",
  Tool => "tool",
  ToolOn => "tool_on",
  ToolIcon => "tool_icon",
  Style => "style",
  StyleChevron => "style_chevron",
  StyleList => "style_list",
  Content => "content",
  Placeholder => "placeholder",
  Heading1 => "heading1",
  Heading2 => "heading2",
  Heading3 => "heading3",
  Heading4 => "heading4",
  Heading5 => "heading5",
  Heading6 => "heading6",
  Bullet => "bullet",
  BulletMark => "bullet_mark",
  Ordered => "ordered",
  OrderedMark => "ordered_mark",
  Quote => "quote",
  QuoteMark => "quote_mark",
  CodeBlock => "code_block",
  CodeBar => "code_bar",
  Checklist => "checklist",
  ChecklistChecked => "checklist_checked",
  ChecklistMark => "checklist_mark",
  ChecklistMarkChecked => "checklist_mark_checked",
  Divider => "divider",
  Table => "table",
  TableHeader => "table_header",
  TableCell => "table_cell",
  TableStripe => "table_stripe",
  Note => "note",
  NoteTitle => "note_title",
  NoteMark => "note_mark",
  Details => "details",
  DetailsSummary => "details_summary",
  DetailsMark => "details_mark",
  DetailsContent => "details_content",
  Footnote => "footnote",
  FootnoteMark => "footnote_mark",
  InlineCode => "inline_code",
  Bold => "bold",
  Italic => "italic",
  Underline => "underline",
  Strikethrough => "strikethrough",
  Footer => "footer",
  FooterText => "footer_text",
  LinkPanel => "link_panel",
  OfferPanel => "offer_panel",
  Offer => "offer",
  OfferIcon => "offer_icon",
  OfferLabel => "offer_label",
  OfferDescription => "offer_description",
});

/// The states of a rich text editor a recipe styles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum RichTextEditorState {
  /// The keyboard's focus is in the box that is typed in.
  Focused,
  /// What it holds is wrong: its edge is in the destructive color.
  Invalid,
  /// What it holds is allowed, with a caveat: its edge is in the warning color.
  Warning,
  /// What it holds was checked and is right: its edge is in the success color.
  Valid,
  /// It can be read, selected and copied, and not changed: its tools take no input.
  ReadOnly,
  /// It takes no input.
  Disabled,
  /// It is as wide as what holds it.
  FullWidth,
  /// The offer of a link trigger's list is the one Enter chooses: its parts are resolved in it.
  Highlighted,
  /// The offer is shown and cannot be chosen: its parts are resolved in it.
  Unavailable,
}

names!(RichTextEditorState {
  Focused => "focused",
  Invalid => "invalid",
  Warning => "warning",
  Valid => "valid",
  ReadOnly => "read_only",
  Disabled => "disabled",
  FullWidth => "full_width",
  Highlighted => "highlighted",
  Unavailable => "unavailable",
});

/// A tool of a rich text editor's bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, lurq_macros::DynEnum)]
pub enum RichTextTool {
  /// The control that says what the paragraph is and makes it something else: a paragraph, a heading of a level
  /// from 1 to 3, a block of code.
  Style,
  Bold,
  Italic,
  Underline,
  Strikethrough,
  /// A bulleted list of the paragraphs the selection touches, or plain paragraphs of them again.
  Bullet,
  /// A numbered list.
  Ordered,
  /// A quote.
  Quote,
  /// A checklist of the paragraphs the selection touches, or plain paragraphs of them again. Not among the
  /// default tools.
  Checklist,
  /// Puts a divider after the paragraph the caret is in ([`RichTextController::insert_divider`]). Not among the
  /// default tools.
  Divider,
  /// Puts a table of three columns, its head and two rows, after the paragraph the caret is in
  /// ([`RichTextController::insert_table`]). Not among the default tools.
  Table,
  /// Inline code.
  Code,
  /// Opens the panel a link's target is typed in.
  Link,
  /// Runs the app's [`RichTextEditor::on_image`], which asks for a picture and puts it in the text with
  /// [`RichTextController::insert_picture`].
  Image,
  Undo,
  Redo,
}

impl RichTextTool {
  /// The tools an editor has unless it is told: every one but the image's, in the board's order.
  pub const DEFAULT: [Self; 12] = [
    Self::Style,
    Self::Bold,
    Self::Italic,
    Self::Underline,
    Self::Strikethrough,
    Self::Bullet,
    Self::Ordered,
    Self::Quote,
    Self::Code,
    Self::Link,
    Self::Undo,
    Self::Redo,
  ];

  /// The group of the bar the tool stands in: a line stands between two groups, and the last is at the bar's end.
  fn group(self) -> u8 {
    match self {
      Self::Style => 0,
      Self::Bold | Self::Italic | Self::Underline | Self::Strikethrough => 1,
      Self::Bullet | Self::Ordered | Self::Quote | Self::Checklist | Self::Divider | Self::Table | Self::Code => 2,
      Self::Link | Self::Image => 3,
      Self::Undo | Self::Redo => 4,
    }
  }
}

/// What builds a rich text editor's nodes: a theme's in place of the default one.
pub type RichTextEditorRenderer = Arc<dyn Fn(RichTextEditorView) -> Element + Send + Sync>;

type Run = Arc<dyn Fn() + Send + Sync>;
type ChangeHandler = Arc<dyn Fn(&RichText) + Send + Sync>;
type LinkHandler = Arc<dyn Fn(&str) + Send + Sync>;
type CaretHandler = Arc<dyn Fn(&crate::components::CaretInfo) + Send + Sync>;
type PictureBuilder = Arc<dyn Fn(&InlineObject) -> Element + Send + Sync>;
type ImageKeeper = Arc<dyn Fn(&ClipboardImage) -> Option<String> + Send + Sync>;
type CountText = Arc<dyn Fn(usize) -> String + Send + Sync>;
type HeadingText = Arc<dyn Fn(u8) -> String + Send + Sync>;
type WikiTitle = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The value of an editor: the app's signal, or what the app holds itself.
#[derive(Clone)]
enum Held {
  Bound(Signal<RichText>),
  Controlled(RichText),
}

/// The words of the editor: the names of its tools and what it says.
#[derive(Clone)]
struct Words {
  label: Option<Arc<str>>,
  toolbar: Arc<str>,
  style: Arc<str>,
  paragraph: Arc<str>,
  heading: HeadingText,
  code_block: Arc<str>,
  bold: Arc<str>,
  italic: Arc<str>,
  underline: Arc<str>,
  strikethrough: Arc<str>,
  bullet: Arc<str>,
  ordered: Arc<str>,
  quote: Arc<str>,
  checklist: Arc<str>,
  divider: Arc<str>,
  table: Arc<str>,
  code: Arc<str>,
  link: Arc<str>,
  image: Arc<str>,
  undo: Arc<str>,
  redo: Arc<str>,
  more: Arc<str>,
  link_placeholder: Arc<str>,
  apply: Arc<str>,
  remove_link: Arc<str>,
  shortcuts: Arc<str>,
  count: CountText,
}

impl Default for Words {
  fn default() -> Self {
    let locale = super::current_locale();
    let words = &locale.editing;
    Self {
      label: None,
      toolbar: words.formatting.clone(),
      style: words.text_style.clone(),
      paragraph: words.paragraph.clone(),
      heading: {
        let heading = words.heading.clone();
        Arc::new(move |level| crate::core::fill(&heading, &[("level", &level.to_string())]))
      },
      code_block: words.code_block.clone(),
      bold: words.bold.clone(),
      italic: words.italic.clone(),
      underline: words.underline.clone(),
      strikethrough: words.strikethrough.clone(),
      bullet: words.bulleted_list.clone(),
      ordered: words.numbered_list.clone(),
      quote: words.quote.clone(),
      checklist: words.checklist.clone(),
      divider: words.divider.clone(),
      table: words.table.clone(),
      code: words.code.clone(),
      link: words.link.clone(),
      image: words.image.clone(),
      undo: words.undo.clone(),
      redo: words.redo.clone(),
      more: locale.common.more.clone(),
      link_placeholder: words.paste_link.clone(),
      apply: locale.common.apply.clone(),
      remove_link: words.remove_link.clone(),
      shortcuts: words.markdown_shortcuts.clone(),
      count: {
        let locale = locale.clone();
        Arc::new(move |count| locale.count(&locale.editing.words, count))
      },
    }
  }
}

/// What an app keeps to work a rich text editor from outside it: the commands of its tools, and the text put at
/// its caret. Given to the editor with [`RichTextEditor::controller`]; without one the editor keeps its own.
///
/// ```
/// use lurq::{components::{ParagraphKind, TextMark}, ui::RichTextController};
///
/// // Kept by the app from one render to the next.
/// let editor = RichTextController::new();
/// // After the editor is on the screen:
/// editor.toggle_mark(TextMark::Bold);
/// editor.set_paragraphs(ParagraphKind::Heading(2));
/// editor.insert_link("the docs", "https://ivanzaida.github.io/lurq/");
/// ```
#[derive(Clone)]
pub struct RichTextController {
  input: TextInputController,
  /// Changed to have the editor drawn again where its text did not change: the caret moved, a tool was run.
  tick: Signal<u64>,
  /// The document of an editor that takes no change, which shows it read and has no text that is typed in.
  read: Arc<Mutex<Option<RichText>>>,
}

impl Default for RichTextController {
  fn default() -> Self {
    Self::new()
  }
}

#[lurq_macros::dynamic_builder]
impl RichTextController {
  pub fn new() -> Self {
    Self {
      input: TextInputController::new(),
      tick: Signal::new(0),
      read: Arc::default(),
    }
  }

  /// The controller of the editor's text: its selection, and the engine's commands of a styled input.
  pub fn input(&self) -> TextInputController {
    self.input.clone()
  }

  fn redraw(&self) {
    self.tick.update(|tick| *tick = tick.wrapping_add(1));
  }

  /// Turns `mark` on over the selection unless all of it has it, then off; with nothing selected, for what is
  /// typed next. `false` where nothing changed, and while the editor is not on the screen.
  pub fn toggle_mark(&self, mark: TextMark) -> bool {
    let done = self.input.toggle_mark(mark).unwrap_or(false);
    self.redraw();
    done
  }

  /// Makes every paragraph the selection touches a `kind`.
  pub fn set_paragraphs(&self, kind: ParagraphKind) -> bool {
    let done = self.input.set_paragraphs(kind).unwrap_or(false);
    self.redraw();
    done
  }

  /// Makes every paragraph the selection touches a `kind` in the blocks it stands in: a paragraph of a quote
  /// made an item is an item of a list in the quote ([`ParagraphKind::with_leaf`]).
  pub fn set_paragraph_leaves(&self, kind: ParagraphKind) -> bool {
    let done = self.input.set_paragraph_leaves(kind).unwrap_or(false);
    self.redraw();
    done
  }

  /// Makes the paragraphs the selection touches a `kind`, or body text again where they all are one already:
  /// what the tool of a list or a quote does. Items of a checklist are one, checked or not. A kind that is no
  /// block (an item, a heading, a line of code) is made in the blocks the paragraphs stand in, and taken away
  /// in them: an item of a list in a quote is a paragraph of the quote again.
  pub fn toggle_paragraphs(&self, kind: ParagraphKind) -> bool {
    let all = self
      .input
      .selected_paragraphs()
      .ok()
      .flatten()
      .is_some_and(|kinds| kinds.iter().all(|held| held.is_like(kind)));
    if kind.containers().is_empty() {
      return self.set_paragraph_leaves(if all { ParagraphKind::Body } else { kind });
    }
    self.set_paragraphs(if all { ParagraphKind::Body } else { kind })
  }

  /// Checks the items of a checklist the selection touches, or unchecks them where they all are checked, as one
  /// step of the undo: what Ctrl+Enter does in an item, and a press on its box. `false` where it touches none.
  pub fn toggle_checks(&self) -> bool {
    let done = self.input.toggle_checks().unwrap_or(false);
    self.redraw();
    done
  }

  /// Puts a divider after the paragraph the caret is in, or makes that paragraph one where it is empty, with a
  /// paragraph after it that the caret is put in, as one step of the undo: what a `/` menu of an app runs.
  pub fn insert_divider(&self) -> bool {
    let done = self.input.insert_divider().unwrap_or(false);
    self.redraw();
    done
  }

  /// Puts a table of `rows` rows, its head among them, and `columns` columns after the paragraph the caret is
  /// in, or in its place where it is empty, and the caret in its first cell, as one step of the undo: what a
  /// `/` menu or a tool of an app runs. `false` where the caret is in a cell: a table holds no table.
  pub fn insert_table(&self, rows: usize, columns: usize) -> bool {
    let done = self.input.insert_table(rows, columns).unwrap_or(false);
    self.redraw();
    done
  }

  /// Changes the table the caret is in by the caret's cell: a row over or under it, a column before or after
  /// it, its row or its column removed, how its column is aligned, the table removed. One step of the undo.
  /// `false` where the caret is in no cell.
  pub fn change_table(&self, change: TableChange) -> bool {
    let done = self.input.change_table(change).unwrap_or(false);
    self.redraw();
    done
  }

  /// Where the caret is in a table: the row and the column of its cell and how many of each the table has, for
  /// an app's tools of a table to show. `None` where the caret is in no cell.
  pub fn caret_cell(&self) -> Option<TablePlace> {
    self.input.caret_cell().ok().flatten()
  }

  /// Links the selection to `target`, or unlinks it with `None`; with nothing selected, the link the caret is in.
  pub fn set_link(&self, target: Option<&str>) -> bool {
    let done = self.input.set_link(target).unwrap_or(false);
    self.redraw();
    done
  }

  /// Selects from `anchor` to `caret`, bytes of the text, or puts the caret at one place where they are the
  /// same. `false` where either is not at the start of a character.
  pub fn select(&self, anchor: usize, caret: usize) -> bool {
    let done = self.input.select(anchor, caret).is_ok();
    self.redraw();
    done
  }

  /// Puts `text` in place of the selection, in the style typing would give it.
  pub fn insert_text(&self, text: &str) -> bool {
    let done = self.input.replace_selection(text).unwrap_or(false);
    self.redraw();
    done
  }

  /// Puts a picture in place of the selection, or at the caret, which is left after it: `source` is where its
  /// pixels are, the path of a file or an address, and `label` what it shows, in words. What an app does with
  /// the file a person chose after the image tool ran its [`on_image`](RichTextEditor::on_image). The picture is
  /// a character of the document: it is selected, deleted, copied and pasted with the words around it, and one
  /// step of the undo takes it back. `false` in a line of a block of code, which holds no picture, in an editor
  /// that takes no change, and while the editor is not on the screen.
  ///
  /// ```
  /// use lurq::ui::RichTextController;
  ///
  /// let editor = RichTextController::new();
  /// // After the editor is on the screen, with the file a person chose:
  /// editor.insert_picture("photos/lake.jpg", "The lake at dusk");
  /// ```
  pub fn insert_picture(&self, source: &str, label: &str) -> bool {
    self.insert_object(&InlineObject::new(0, source).label(label))
  }

  /// Puts `object` in place of the selection as [`insert_picture`](Self::insert_picture) does: for a picture
  /// with a width of its own (`InlineObject::new(0, source).label(label).width(320)`). The byte it is put at is
  /// the caret's, whatever `object.at` says.
  pub fn insert_object(&self, object: &InlineObject) -> bool {
    let in_code = self
      .input
      .caret_paragraph()
      .ok()
      .flatten()
      .is_some_and(|(kind, _)| kind.is_verbatim());
    let done = !in_code && self.input.insert_object(object).unwrap_or(false);
    self.redraw();
    done
  }

  /// Puts `text` in place of the selection as a link to `target`.
  pub fn insert_link(&self, text: &str, target: &str) -> bool {
    let style = crate::components::SpanStyle::new().link(target);
    let linked = StyledText::new(text, vec![StyledSpan::new(0..text.len(), style)]);
    let done = self.input.replace_selection_styled(&linked).unwrap_or(false);
    self.redraw();
    done
  }

  /// Takes back the last edit.
  pub fn undo(&self) -> bool {
    let done = self.input.undo().unwrap_or(false);
    self.redraw();
    done
  }

  /// Makes again the edit last taken back.
  pub fn redo(&self) -> bool {
    let done = self.input.redo().unwrap_or(false);
    self.redraw();
    done
  }

  /// The document the editor holds now; `None` while it is not on the screen. An editor that takes no change
  /// gives the document it shows read.
  pub fn value(&self) -> Option<RichText> {
    if let Some(read) = self.read.lock().clone() {
      return Some(read);
    }
    self.input.rich_text().ok().flatten()
  }
}

/// A rich text editor: formatted text (headings, lists, quotes, code, and bold, italic, underlined, struck,
/// code and linked words) typed into a box, under a bar of the tools that format it. A comment, release
/// notes, the body of an article.
///
/// ```
/// use lurq::{app::ctx::Ctx, components::RichText, core::Signal, node::Element, ui::RichTextEditor};
///
/// # fn build(ctx: &mut Ctx, notes: Signal<RichText>) -> Element {
/// // Bound to the app's signal, which holds the document.
/// RichTextEditor::new(notes)
///   .placeholder("Write the release notes")
///   .on_change(|document| println!("{}", document.to_markdown()))
///   .mount(ctx)
/// # }
/// // Held by the app: it is told of each change, and the editor shows what the app answers with.
/// let held = RichTextEditor::controlled(RichText::from_markdown("## Notes"), |document| {
///   println!("{} words", document.word_count())
/// });
/// ```
///
/// Its value is a [`RichText`]: the text, the marks over it and what each of its paragraphs is, which reads
/// from Markdown and writes it ([`RichText::from_markdown`], [`RichText::to_markdown`]). The editor is the
/// engine's styled text input with kinds of paragraphs, so the caret, the selection, the clipboard and the
/// undo history are a text input's own; a copy keeps its formatting through the clipboard
/// ([`TextInput::rich_clipboard`](crate::components::TextInput::rich_clipboard)).
///
/// A document holds pictures too, each a character of its text ([`InlineObject`]): alone in a paragraph or
/// among words, as high as it is in a row that makes room for it. The caret goes past a picture as past one
/// character, a press selects it, Backspace after it selects it and the next deletes it, and it is copied and
/// pasted with the words around it, as the Markdown image it is written as. The image tool runs the app's
/// [`on_image`](Self::on_image), and the app puts the picture in with
/// [`RichTextController::insert_picture`]. A picture is drawn by a [`Picture`], which loads it and shows that it
/// is on its way or did not come; [`picture`](Self::picture) draws it another way.
///
/// A tool works on the selection: a mark over the selected words, or over what is typed next where nothing is
/// selected; a list, a quote or a style over every paragraph the selection touches. The bar shows what the
/// selection is. The keys: Ctrl+B, Ctrl+I, Ctrl+U (Cmd on a Mac), Ctrl+Shift+X to strike, Ctrl+E for code,
/// Ctrl+K for a link, Ctrl+Alt+0 to 3 for a paragraph and the headings, Ctrl+Shift+7, 8 and 9 for a numbered
/// list, a bulleted one and a quote, Ctrl+Z and Ctrl+Y. Enter in an empty item ends its list, Enter at the end
/// of a heading starts a paragraph, and Backspace at the start of anything but a paragraph makes it one. With
/// [`markdown_shortcuts`](Self::markdown_shortcuts), which are on unless told, `# `, `## `, `### `, `- `, `1. `,
/// `> ` and three backticks at the start of a paragraph make it what they say, and `**bold**`, `*italic*`,
/// `` `code` `` and `~~struck~~` become the marks as their last character is typed.
///
/// Mounted ([`mount`](Self::mount)), it keeps the text being edited, the selection its bar shows and the
/// panel of a link. Built without (`build`, or converted into an element), it is the still form of itself: the
/// document as it is drawn, with nothing kept between two renders.
#[derive(Clone)]
pub struct RichTextEditor {
  value: Held,
  on_change: Vec<ChangeHandler>,
  on_link_click: Vec<LinkHandler>,
  on_caret: Vec<CaretHandler>,
  on_image: Vec<Run>,
  picture: Option<PictureBuilder>,
  on_paste_image: Option<ImageKeeper>,
  controller: Option<RichTextController>,
  placeholder: Option<Arc<str>>,
  block_placeholder: Option<Arc<str>>,
  every_empty_block: bool,
  min_rows: usize,
  max_rows: usize,
  keep_selection: bool,
  tools: Vec<RichTextTool>,
  toolbar: bool,
  footer: bool,
  markdown_shortcuts: bool,
  boxed: BoxStates,
  full_width: bool,
  code_bar_label: Option<HeaderLabel>,
  link_triggers: Vec<LinkTrigger>,
  wiki_links: Option<WikiTitle>,
  highlights: Arc<[TextHighlight]>,
  link_presentation: Option<LinkPresenter>,
  on_link_open_aside: Option<LinkAside>,
  code_blocks: Option<MarkdownCodeBlocks>,
  words: Words,
  states: Vec<Name>,
  rules: Recipe,
  forced: Option<Interaction>,
  name: Option<Arc<str>>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
  focusable: bool,
}

/// What an editor draws for a picture unless it is told ([`RichTextEditor::picture`]), and what a document that
/// is read draws for one: a [`Picture`] of its source, which is an address where it starts as one (`http://`,
/// `https://`) and the path of a file otherwise, called by its label, as wide as the document says it is and
/// never wider than its line.
pub(crate) fn picture_of(object: &InlineObject) -> Element {
  let source = object.source.as_ref();
  let mut picture = if source.starts_with("http://") || source.starts_with("https://") {
    Picture::from_url(source)
  } else {
    Picture::from_file(source)
  };
  if !object.label.is_empty() {
    picture = picture.label(&object.label);
  }
  if let Some(width) = object.width {
    picture = picture.width(width as f32);
  }
  picture.into()
}

/// The rows of body text an editor shows while it holds less, unless it is told otherwise.
pub const RICH_TEXT_MIN_ROWS: usize = 6;
/// The rows of body text an editor grows to before its text scrolls, unless it is told otherwise.
pub const RICH_TEXT_MAX_ROWS: usize = 16;

macro_rules! words {
  ($($(#[$doc:meta])* $method:ident => $field:ident),* $(,)?) => {
    $(
      $(#[$doc])*
      pub fn $method(mut self, text: &str) -> Self {
        self.words.$field = Arc::from(text);
        self
      }
    )*
  };
}

#[lurq_macros::dynamic_component]
impl RichTextEditor {
  fn of(value: Held) -> Self {
    Self {
      focusable: true,
      value,
      on_change: Vec::new(),
      on_link_click: Vec::new(),
      on_caret: Vec::new(),
      on_image: Vec::new(),
      picture: None,
      on_paste_image: None,
      controller: None,
      placeholder: None,
      block_placeholder: None,
      every_empty_block: false,
      min_rows: RICH_TEXT_MIN_ROWS,
      max_rows: RICH_TEXT_MAX_ROWS,
      keep_selection: false,
      tools: RichTextTool::DEFAULT.to_vec(),
      toolbar: true,
      footer: true,
      markdown_shortcuts: true,
      boxed: BoxStates::default(),
      full_width: false,
      code_bar_label: None,
      link_triggers: Vec::new(),
      wiki_links: None,
      highlights: Arc::from([]),
      link_presentation: None,
      on_link_open_aside: None,
      code_blocks: None,
      words: Words::default(),
      states: Vec::new(),
      rules: Recipe::new(),
      forced: None,
      name: None,
      id: None,
      key: None,
    }
  }

  /// An editor of the document `value` holds: it writes each change into the signal, and shows what the app
  /// writes there.
  pub fn new(value: Signal<RichText>) -> Self {
    Self::of(Held::Bound(value))
  }

  /// An editor of a document the app holds: each change is told to `on_change`, and the editor shows what the
  /// app answers with. A change the app does not take is taken back.
  pub fn controlled(value: RichText, on_change: impl Fn(&RichText) + Send + Sync + 'static) -> Self {
    Self::of(Held::Controlled(value)).on_change(on_change)
  }

  /// Called with the document after each change a person makes: typing, a tool, a key, undo. Not when the app
  /// sets the signal. Bound, the signal is set first. A second handler is called after the first.
  pub fn on_change(mut self, handler: impl Fn(&RichText) + Send + Sync + 'static) -> Self {
    self.on_change.push(Arc::new(handler));
    self
  }

  /// Called with a link's target when the link is followed: the app opens it. In an editor that takes changes a
  /// link is followed by a click with Ctrl held (Cmd on a Mac), and a plain click places the caret. In one that
  /// takes none ([`read_only`](Self::read_only)) a link is followed as a `Markdown` document's is: by a plain
  /// press, and by Enter while it has the focus. There each link is a stop of Tab under the pointer's cursor, and
  /// a press on it is the link's alone: it moves neither the caret nor the selection, and what is around the
  /// editor is not told of the click. The handler runs inside the input's dispatch, so
  /// [`is_synthetic_input`](crate::app::events::is_synthetic_input) tells a person's press from synthetic input.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn build(page: Signal<RichText>) -> RichTextEditor {
  /// // Read: a plain press on "the roadmap" opens it.
  /// RichTextEditor::new(page)
  ///   .read_only(true)
  ///   .on_link_click(|target| println!("open {target}"))
  /// # }
  /// ```
  pub fn on_link_click(mut self, handler: impl Fn(&str) + Send + Sync + 'static) -> Self {
    self.on_link_click.push(Arc::new(handler));
    self
  }

  /// Called when a person asks for a link beside what is open, in place of following it, in an editor that takes
  /// no change, as [`MarkdownProps::on_link_open_aside`](crate::components::MarkdownProps::on_link_open_aside) is
  /// for a document: a middle press, or a press or Enter with Ctrl (Cmd on a Mac) or Shift held. An app with tabs
  /// opens the link in a new one. It is given the link (its [`destination`](MarkdownLink::destination) is the
  /// target, its [`text`](MarkdownLink::text) the words, its [`index`](MarkdownLink::index) its place among the
  /// document's links) and the press, with its button and its keys. Such a press is its alone:
  /// [`on_link_click`](Self::on_link_click) is not called. Without it a middle press does nothing, and a press
  /// with a key follows the link. A second call takes the place of the first.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn build(page: Signal<RichText>) -> RichTextEditor {
  /// RichTextEditor::new(page)
  ///   .read_only(true)
  ///   .on_link_click(|target| println!("open {target}"))
  ///   .on_link_open_aside(|link, press| {
  ///     println!("open {} in a new tab, switched to: {}", link.destination(), press.shift)
  ///   })
  /// # }
  /// ```
  pub fn on_link_open_aside(mut self, handler: impl Fn(&MarkdownLink, &MouseEvent) + Send + Sync + 'static) -> Self {
    self.on_link_open_aside = Some(Arc::new(handler));
    self
  }

  /// Decides how each link is shown, by the link, as
  /// [`MarkdownProps::link_presentation`](crate::components::MarkdownProps::link_presentation) does for a
  /// document: one closure serves both. It is called once for each link as the editor is built, with the link's
  /// target ([`destination`](MarkdownLink::destination)), its title, its words and its place among the
  /// document's links; wiki links go through it as the others do. Without it every link is in the theme's look
  /// ([`ThemeTextMarks::link`](crate::app::theme::ThemeTextMarks)).
  ///
  /// The presentation's [`style`](MarkdownLinkPresentation::style) is the link's over its paragraph's type, in an
  /// editor that takes changes too, and [`text`](MarkdownLinkPresentation::text) draws the words as the text
  /// around them, with nothing to press. In an editor that takes no change, where a link is followed by a plain
  /// press, the rest of it holds as well: the hovered and focused looks (the words' color and a fill behind
  /// them), the focus ring, the [`cursor`](MarkdownLinkPresentation::cursor), and
  /// [`pointer_only`](MarkdownLinkPresentation::pointer_only), which takes the link out of the stops of Tab. What
  /// a presentation leaves unsaid of those is the theme's Markdown's (`link_hovered`, `link_focused`,
  /// `link_focus_ring`, `link_radius`). Trailing runs are not drawn: an editor's text is its value. An
  /// underline is in the words' color in every state.
  ///
  /// The [`tooltip`](MarkdownLinkPresentation::tooltip) is shown by a mounted editor that is not disabled,
  /// whether it takes changes or not, once the pointer has rested on the link for the theme's delay. In an editor
  /// that takes changes the link is otherwise a word like the others: the cursor over it is the text's, and a
  /// press places the caret.
  ///
  /// ```
  /// use lurq::{
  ///   app::theme::{MarkdownInlineStyle, PaletteColor},
  ///   components::{MarkdownLinkPresentation, RichText},
  ///   core::Signal,
  ///   node::{CursorIcon, TextColor},
  ///   ui::RichTextEditor,
  /// };
  ///
  /// # fn build(page: Signal<RichText>) -> RichTextEditor {
  /// RichTextEditor::new(page).read_only(true).link_presentation(|link| {
  ///   if link.destination() != "/deleted-page" {
  ///     return MarkdownLinkPresentation::link();
  ///   }
  ///   // A link that goes nowhere: muted, the same under the pointer, and no stop of Tab.
  ///   let mut muted = MarkdownInlineStyle::new();
  ///   muted.text.color = Some(TextColor::Palette(PaletteColor::MutedForeground));
  ///   MarkdownLinkPresentation::link()
  ///     .style(muted)
  ///     .tooltip("This page was deleted")
  ///     .cursor(CursorIcon::Default)
  ///     .pointer_only()
  /// })
  /// # }
  /// ```
  pub fn link_presentation(
    mut self,
    presentation: impl Fn(&MarkdownLink) -> MarkdownLinkPresentation + Send + Sync + 'static,
  ) -> Self {
    self.link_presentation = Some(Arc::new(presentation));
    self
  }

  /// Told where the caret is each time it moves or the selection changes while the editor has the focus: a click, a
  /// drag that selects, a key, select-all, a tool and the app's own [`RichTextController::select`], as
  /// [`TextInput::on_caret`](crate::components::TextInput::on_caret) tells it. What a bar of the app's that floats
  /// over the selection is drawn again on, with
  /// [`TextInputController::selection_bounds`](crate::components::TextInputController::selection_bounds).
  pub fn on_caret(mut self, handler: impl Fn(&crate::components::CaretInfo) + Send + Sync + 'static) -> Self {
    self.on_caret.push(Arc::new(handler));
    self
  }

  /// What the image tool does: with it the bar has the tool ([`RichTextTool::Image`]) unless [`Self::tools`]
  /// leaves it out. The app asks for a picture (the system's dialog for a file, a panel of its own) and puts it
  /// in the text with [`RichTextController::insert_picture`].
  pub fn on_image(mut self, handler: impl Fn() + Send + Sync + 'static) -> Self {
    if self.on_image.is_empty() && !self.tools.contains(&RichTextTool::Image) {
      let after = self
        .tools
        .iter()
        .rposition(|tool| tool.group() <= RichTextTool::Image.group())
        .map_or(0, |at| at + 1);
      self.tools.insert(after, RichTextTool::Image);
    }
    self.on_image.push(Arc::new(handler));
    self
  }

  /// What is drawn for a picture of the document, in place of a [`Picture`] of its source: `element` is given
  /// the picture's record (its source, its label, its width) and builds the element. An app whose pictures are
  /// not files or addresses (bytes it holds, a resource, a key of its own store) draws them here. The element is
  /// laid out in the room the text has and takes the room it needs in its row; the pointer and the focus do
  /// not reach what it holds.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::{Picture, RichTextEditor}};
  ///
  /// # fn build(notes: Signal<RichText>) -> RichTextEditor {
  /// // The document names its pictures by a path under the app's resources.
  /// RichTextEditor::new(notes).picture(|picture| {
  ///   Picture::from_resource(&picture.source).label(&picture.label).into()
  /// })
  /// # }
  /// ```
  pub fn picture(mut self, element: impl Fn(&InlineObject) -> Element + Send + Sync + 'static) -> Self {
    self.picture = Some(Arc::new(move |object: &InlineObject| {
      crate::node::focus_scope::app_scope(|| element(object))
    }));
    self
  }

  /// What is done with a picture pasted as pixels: a screenshot, an image copied in another app. `keep` is given
  /// the pixels, keeps them where the app keeps its pictures (a file it writes, a store of its own), and answers
  /// with the source the document is to name them by; the editor puts a picture of that source at the caret, as
  /// one step of the undo. `None` puts nothing in. Without it a paste of pixels does nothing: a document names
  /// its pictures and holds no pixels itself. A second call takes the place of the first.
  ///
  /// A clipboard that holds words is pasted as text, whatever else it holds. Files that are pictures, copied in
  /// a file manager, are put in by their paths with no handler at all, each called by its file's name.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn build(notes: Signal<RichText>) -> RichTextEditor {
  /// RichTextEditor::new(notes).on_paste_image(|image| {
  ///   // The app writes the pixels where it keeps its pictures, and says where.
  ///   let path = format!("attachments/pasted-{}x{}.png", image.width(), image.height());
  ///   std::fs::write(&path, image.to_png().ok()?).ok()?;
  ///   Some(path)
  /// })
  /// # }
  /// ```
  pub fn on_paste_image(mut self, keep: impl Fn(&ClipboardImage) -> Option<String> + Send + Sync + 'static) -> Self {
    self.on_paste_image = Some(Arc::new(keep));
    self
  }

  /// The app's handle on the editor: its tools' commands, run from outside it.
  pub fn controller(mut self, controller: &RichTextController) -> Self {
    self.controller = Some(controller.clone());
    self
  }

  /// What the box shows while it holds nothing.
  pub fn placeholder(mut self, placeholder: &str) -> Self {
    self.placeholder = Some(Arc::from(placeholder));
    self
  }

  /// What an empty block says while the caret is in it, as a block editor draws it: *Type / for blocks* in a new
  /// paragraph after Enter, or on an empty line between two others. It is in the block's own type, in the
  /// placeholder's role, where its text would stand, and changes neither the block's height nor the caret's
  /// place; nothing is selected or copied of it. While the whole document is empty the
  /// [`placeholder`](Self::placeholder) is drawn in place of it, where there is one. See
  /// [`InputBlockPlaceholder`](crate::components::InputBlockPlaceholder).
  pub fn block_placeholder(mut self, placeholder: &str) -> Self {
    self.block_placeholder = Some(Arc::from(placeholder));
    self
  }

  /// Whether the [`block_placeholder`](Self::block_placeholder) is drawn in every empty block, with the focus or
  /// without it, and not only in the one the caret is in. Off unless told.
  pub fn block_placeholder_in_every_empty_block(mut self, every: bool) -> Self {
    self.every_empty_block = every;
    self
  }

  /// What the editor is called, to what reads the tree. It draws nothing: the label a person reads is its
  /// field's, which gives the editor this name unless it has its own.
  pub fn label(mut self, label: &str) -> Self {
    self.words.label = Some(Arc::from(label));
    self.boxed.label = Some(Arc::from(label));
    self
  }

  /// Whether its selection stays painted while another element has the focus, as
  /// [`TextInput::keep_selection`](crate::components::TextInput::keep_selection) says: a toolbar of the app's over
  /// the selected words takes the focus and the words stay marked. Off unless told.
  /// [`RichTextController::input`] gives where they are ([`TextInputController::selection_bounds`]).
  pub fn keep_selection(mut self, keep: bool) -> Self {
    self.keep_selection = keep;
    self
  }

  /// The rows of body text the box shows at least, while it holds less, and at most, before its text scrolls:
  /// 6 and 16 unless told.
  pub fn rows(mut self, min: usize, max: usize) -> Self {
    self.min_rows = min.max(1);
    self.max_rows = max.max(self.min_rows);
    self
  }

  /// The tools of the bar, in the order given: a line stands between two of different groups (the style, the
  /// marks, the blocks, the link and the image, the history), and the history stands at the bar's end.
  pub fn tools(mut self, tools: impl IntoIterator<Item = RichTextTool>) -> Self {
    self.tools = tools.into_iter().collect();
    self
  }

  /// Whether the editor has its bar of tools: it has unless told. Without it the keys still format.
  pub fn toolbar(mut self, toolbar: bool) -> Self {
    self.toolbar = toolbar;
    self
  }

  /// Whether the editor has the row under its box, which says that Markdown shortcuts are on and counts the
  /// words: it has unless told.
  pub fn footer(mut self, footer: bool) -> Self {
    self.footer = footer;
    self
  }

  /// Whether what is typed as Markdown becomes what it says (`## ` a heading, `**bold**` bold): it does unless
  /// told.
  pub fn markdown_shortcuts(mut self, shortcuts: bool) -> Self {
    self.markdown_shortcuts = shortcuts;
    self
  }

  /// What the bar over a block of code says for its language, in place of the fence's word: `label` is given the
  /// word (`bash`) and answers with the name to show (*Bash*), as a [`CodeBlock`](super::CodeBlock)'s
  /// [`title`](super::CodeBlock::title) names its card. The document keeps the word. A block with no language has
  /// no bar either way.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn build(brief: Signal<RichText>) -> RichTextEditor {
  /// RichTextEditor::new(brief).code_bar_label(|language| match language {
  ///   "bash" | "sh" => "Bash".to_string(),
  ///   "ts" => "TypeScript".to_string(),
  ///   other => other.to_string(),
  /// })
  /// # }
  /// ```
  pub fn code_bar_label(mut self, label: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
    self.code_bar_label = Some(HeaderLabel::new(label));
    self
  }

  /// Draws each block of code as a [`CodeBlock`] draws it, by what the block lurq builds for it is given by
  /// `blocks`, as [`MarkdownProps::code_blocks`](crate::components::MarkdownProps::code_blocks) gives a
  /// document's: one closure serves both, and a document read in a `Markdown` and in an editor that takes no
  /// change has its blocks of code as high in the one as in the other. `blocks` is given the block (its code, its
  /// language) with the run's code and language, and what it returns is drawn:
  ///
  /// - the block's frame (its fill, its edge and its corners), its code's type and color, its
  ///   [`row_height`](CodeBlock::row_height) and the room around its lines, from the theme's recipe of a `CodeBlock`
  ///   and what `blocks` styles over it;
  /// - its bar, where it has one: the [`title`](CodeBlock::title) or the language, the
  ///   [`bar_meta`](CodeBlock::bar_meta), and the copy button, which copies the run's code and shows that it did;
  /// - its tokens' colors, by its language's tokenizer or its own, kept in step as the code is typed;
  /// - in an editor that takes no change, its [`fold`](CodeBlock::fold): the lines past it take no room, and its button
  ///   under them shows them all, and fewer again. An editor that takes changes shows every line.
  ///
  /// The lines stay the editor's text: selected, copied and typed in as any, and they wrap at its width. A
  /// block's line numbers, its picked lines, `wrap(false)` and its greatest height are a `CodeBlock`'s own and
  /// are not drawn. Without `blocks` a run of code is drawn from the editor's own parts
  /// ([`RichTextEditorPart::CodeBlock`], [`RichTextEditorPart::CodeBar`]), a bar that names its language and
  /// nothing more. `blocks` is called for each run as the editor is built.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn build(brief: Signal<RichText>) -> RichTextEditor {
  /// RichTextEditor::new(brief).read_only(true).code_blocks(|block, code| {
  ///   block
  ///     .title(if code.language == Some("bash") { "Bash" } else { code.language.unwrap_or("Code") })
  ///     .bar_meta(&format!("{} lines", code.lines()))
  ///     .fold(8)
  /// })
  /// # }
  /// ```
  pub fn code_blocks(
    mut self,
    blocks: impl Fn(CodeBlock, &MarkdownCode<'_>) -> CodeBlock + Send + Sync + 'static,
  ) -> Self {
    self.code_blocks = Some(Arc::new(blocks));
    self
  }

  /// A string that opens a list of links as it is typed (`[[`, `KON-`), anchored under it and narrowed by what is
  /// typed after it. Up and Down move the offer Enter (or Tab) chooses, a click chooses one, and Escape puts the
  /// list away while the caret stays after that trigger. A choice puts a link in place of the trigger and what was
  /// typed after it, as one step of the undo: a link of the document, which
  /// [`on_link_click`](Self::on_link_click) is told of and Markdown writes, a wiki link where the trigger or the
  /// offer says so. The list closes when the caret leaves what was typed. A trigger opens nothing in a block or a run
  /// of code, in a link, or in an editor that takes no change. Any number of triggers; a second of the same string
  /// takes the place of the first.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::{LinkOffer, LinkTrigger, RichTextEditor}};
  ///
  /// # fn build(page: Signal<RichText>) -> RichTextEditor {
  /// let pages = vec![LinkOffer::new("Roadmap 2027", "/roadmap"), LinkOffer::new("Onboarding", "/onboarding")];
  /// RichTextEditor::new(page)
  ///   .link_trigger(LinkTrigger::new("[[", pages).wiki(true).spaces(true))
  ///   .link_trigger(LinkTrigger::new("KON-", |typed: &str| {
  ///     vec![LinkOffer::new(&format!("KON-{typed}"), &format!("https://tracker.example/KON-{typed}"))]
  ///   }))
  /// # }
  /// ```
  pub fn link_trigger(mut self, trigger: LinkTrigger) -> Self {
    self.link_triggers.retain(|held| held.text() != trigger.text());
    self.link_triggers.push(trigger);
    self
  }

  /// Turns wiki links on: `title` gives the title of a link's target (a page's, by its slug), `None` where it has
  /// none. A paste of Markdown that has `[[target]]` or `[[target|words]]` in it puts them in as wiki links, each
  /// with its words or else its title. A document is read with them by
  /// [`RichText::from_markdown_with_wiki_links`], given the same `title`, and [`RichText::to_markdown`] writes them
  /// back as they were: a link whose words are still the title it was read with as `[[target]]`.
  pub fn wiki_links(mut self, title: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
    self.wiki_links = Some(Arc::new(title));
    self
  }

  /// Fills behind ranges of the document's text, as
  /// [`MarkdownProps::highlights`](crate::components::MarkdownProps::highlights) gives a document that is read: what
  /// a teammate's version changed, the matches of a search. One fill per laid-out row a range covers, each in its own
  /// color, with its padding, its radius and its edge, over a mark's own fill and a block of code's and under the
  /// selection and the glyphs; the text is not moved. Ranges are in bytes of the editor's text ([`RichText::text`]),
  /// and may run over several paragraphs. They are the app's to find again after an edit: see
  /// [`TextInput::highlights`](crate::components::TextInput::highlights).
  ///
  /// ```
  /// use lurq::{
  ///   app::theme::PaletteColor,
  ///   components::{RichText, TextHighlight},
  ///   core::Signal,
  ///   ui::RichTextEditor,
  /// };
  ///
  /// # fn build(page: Signal<RichText>) -> RichTextEditor {
  /// // The words a teammate's version added, over the document as it reads.
  /// let added = page.with(|page| page.text.find("in March").map(|at| at..at + "in March".len()));
  /// RichTextEditor::new(page)
  ///   .read_only(true)
  ///   .highlights(added.map(|range| TextHighlight::new(range, PaletteColor::Highlight).radius(3.0)).into_iter().collect::<Vec<_>>())
  /// # }
  /// ```
  pub fn highlights(mut self, highlights: impl Into<Arc<[TextHighlight]>>) -> Self {
    self.highlights = highlights.into();
    self
  }

  /// Whether what it holds is wrong. Of invalid, warning and valid, the first that is set is the one shown.
  pub fn invalid(mut self, invalid: bool) -> Self {
    self.boxed.invalid = invalid;
    self
  }

  /// Whether what it holds is allowed with a caveat.
  pub fn warning(mut self, warning: bool) -> Self {
    self.boxed.warning = warning;
    self
  }

  /// Whether what it holds was checked and is right.
  pub fn valid(mut self, valid: bool) -> Self {
    self.boxed.valid = valid;
    self
  }

  /// Whether it can be read, selected and copied, and not changed: its tools take no input.
  ///
  /// An editor that takes no change shows its document as [`Markdown`](crate::components::Markdown) draws it,
  /// by the same code: its value written as Markdown and read, in this editor's recipe and in its box. So what
  /// is in the box is a document to what reads the tree, with no caret; a drag selects through it with the texts
  /// round it; a link is followed by a plain press; a block of code is a `CodeBlock` that scrolls a long line
  /// sideways, folds and copies its code; a reference to a footnote is its number, and the footnotes stand at
  /// the end. What the app gave the editor for its links, its blocks of code, its pictures, its wiki links and
  /// its highlights is the document's. The box is a stop of Tab and takes the focus on a press, and a key
  /// pressed there is heard by what the app listens with round the editor. A press on the document is where the
  /// caret starts once the editor takes changes again, and what was typed before is undone then as it was.
  ///
  /// ```
  /// use lurq::{components::RichText, core::Signal, ui::RichTextEditor};
  ///
  /// # fn brief(notes: Signal<RichText>, editing: bool) -> RichTextEditor {
  /// // Read until the app opens it for editing: the same document, drawn from the same recipe, either way.
  /// RichTextEditor::new(notes).read_only(!editing).toolbar(false)
  /// # }
  /// ```
  pub fn read_only(mut self, read_only: bool) -> Self {
    self.boxed.read_only = read_only;
    self
  }

  /// When it is scrolled into view as it takes the focus: with the on-screen keyboard unless told otherwise, so
  /// that a focus the app asks for leaves its page where it is read. See
  /// [`RevealOnFocus`](crate::components::RevealOnFocus).
  pub fn reveal_on_focus(mut self, reveal: crate::components::RevealOnFocus) -> Self {
    self.boxed.reveal_on_focus = reveal;
    self
  }

  /// Whether it takes no input.
  pub fn disabled(mut self, disabled: bool) -> Self {
    self.boxed.disabled = disabled;
    self
  }

  /// Whether the editor is as wide as what holds it, in place of the design's 560.
  pub fn full_width(mut self, full_width: bool) -> Self {
    self.full_width = full_width;
    self
  }

  words! {
    /// What the bar of tools is called, to what reads the tree: "Formatting" by default.
    toolbar_label => toolbar,
    /// What the control of a paragraph's style is called: "Text style" by default.
    style_label => style,
    /// What the style of a plain paragraph is called: "Paragraph" by default.
    paragraph_text => paragraph,
    /// What the style of a block of code is called: "Code block" by default.
    code_block_text => code_block,
    /// What the tool of bold is called: "Bold" by default.
    bold_label => bold,
    /// What the tool of italic is called: "Italic" by default.
    italic_label => italic,
    /// What the tool of an underline is called: "Underline" by default.
    underline_label => underline,
    /// What the tool that strikes text through is called: "Strikethrough" by default.
    strikethrough_label => strikethrough,
    /// What the tool of a bulleted list is called: "Bulleted list" by default.
    bullet_label => bullet,
    /// What the tool of a numbered list is called: "Numbered list" by default.
    ordered_label => ordered,
    /// What the tool of a quote is called: "Quote" by default.
    quote_label => quote,
    /// What the tool of a checklist is called: "Checklist" by default.
    checklist_label => checklist,
    /// What the tool that puts in a divider is called: "Divider" by default.
    divider_label => divider,
    /// What the tool that puts in a table is called: "Table" by default.
    table_label => table,
    /// What the tool of inline code is called: "Code" by default.
    code_label => code,
    /// What the tool of a link is called: "Link" by default.
    link_label => link,
    /// What the tool of an image is called: "Image" by default.
    image_label => image,
    /// What the tool that takes an edit back is called: "Undo" by default.
    undo_label => undo,
    /// What the tool that makes an edit again is called: "Redo" by default.
    redo_label => redo,
    /// What the button of the tools that do not fit is called: "More" by default.
    more_label => more,
    /// What the field of a link's target shows while it is empty, and what it is called: "Paste a link" by default.
    link_placeholder => link_placeholder,
    /// What the button that gives the selection its link says: "Apply" by default.
    apply_label => apply,
    /// What the button that takes a link away says: "Remove link" by default.
    remove_link_label => remove_link,
    /// What the footer says while Markdown shortcuts are on: "Markdown shortcuts on" by default.
    shortcuts_text => shortcuts,
  }

  /// What the style of a heading is called, told its level: "Heading 2" by default.
  pub fn heading_text(mut self, text: impl Fn(u8) -> String + Send + Sync + 'static) -> Self {
    self.words.heading = Arc::new(text);
    self
  }

  /// What the footer says of the count of words, told the count: "18 words" by default.
  pub fn count_text(mut self, text: impl Fn(usize) -> String + Send + Sync + 'static) -> Self {
    self.words.count = Arc::new(text);
    self
  }

  /// The name the document has in the form the editor is in: its value there is the document as Markdown.
  #[cfg(feature = "form")]
  pub fn name(mut self, name: impl Into<Arc<str>>) -> Self {
    self.name = Some(name.into());
    self
  }

  /// Puts the editor in a state the theme's recipe names, or takes it out.
  pub fn state(mut self, state: impl Into<Name>, on: bool) -> Self {
    let state = state.into();
    self.states.retain(|held| *held != state);
    if on {
      self.states.push(state);
    }
    self
  }

  /// Styles one part of this editor over what the theme gives it.
  pub fn style(mut self, part: impl Into<Name>, style: impl FnOnce(PartStyle) -> PartStyle) -> Self {
    self.rules = self.rules.base(part, style);
    self
  }

  /// Lays rules over the theme's recipe for this editor.
  pub fn rules(mut self, rules: &Recipe) -> Self {
    self.rules = self.rules.extend(rules);
    self
  }

  /// Draws the box as it is under the pointer or focused, with nothing pointing at it: for a gallery or a test.
  pub fn force(mut self, interaction: Option<Interaction>) -> Self {
    self.forced = interaction;
    self
  }

  /// The id of the editor. The box that is typed in has this id with `-content` after it, the bar `-toolbar`,
  /// a tool `-bold`, `-italic`, `-underline`, `-strikethrough`, `-bullet`, `-ordered`, `-quote`, `-code`, `-link`,
  /// `-image`, `-undo` and `-redo`, the style's control `-style`, the footer's count `-count`, and the field of
  /// a link `-link-field`.
  pub fn id(mut self, id: impl Into<Arc<str>>) -> Self {
    self.id = Some(id.into());
    self
  }

  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  /// Puts the editor in the tree of `ctx`'s component, in the theme of what is being rendered: it keeps the
  /// text being edited, what its bar shows of the selection, and the panel of a link.
  pub fn mount(self, ctx: &mut Ctx) -> Element {
    let focusable = self.focusable;
    crate::node::focus_scope::focusable_scope(focusable, move || self.mount_focusable(ctx))
  }

  fn mount_focusable(self, ctx: &mut Ctx) -> Element {
    let key = self.key.clone();
    // Keyed, it keeps its host where what is before it comes and goes.
    let props = RichTextEditorProps { editor: self };
    match key {
      Some(key) => ctx.mount_keyed::<RichTextEditorHost>(&key, props).key(key),
      None => ctx.mount::<RichTextEditorHost>(props),
    }
  }

  /// Whether it takes the focus; it does unless told otherwise. `false` and nothing of it ever takes the focus,
  /// by a press, by Tab or by a request (`Ctx::focus`), as the engine's `focusable(false)`: a press still does
  /// what it did, and leaves the focus where it was. For a control that must leave the focus in what it acts
  /// on, as a toolbar's over an editor.
  pub fn focusable(mut self, focusable: bool) -> Self {
    self.focusable = focusable;
    self
  }

  /// Builds the editor in `theme` once, with nothing kept: the document as it is drawn. Converting an editor
  /// into an element does this in the theme of what is being rendered.
  pub fn build(self, theme: &Theme) -> Element {
    let focusable = self.focusable;
    crate::node::focus_scope::focusable_scope(focusable, move || self.build_focusable(theme))
  }

  fn build_focusable(self, theme: &Theme) -> Element {
    let document = match &self.value {
      Held::Bound(signal) => signal.get(),
      Held::Controlled(value) => value.clone(),
    };
    let document = RichText::new(document.text, document.spans, document.paragraphs).with_objects(document.objects);
    let kept = Kept {
      text: Signal::new(document.text),
      spans: Signal::new(document.spans),
      kinds: Signal::new(document.paragraphs),
      objects: Signal::new(document.objects),
      controller: self.controller.clone().unwrap_or_default(),
      last: Arc::default(),
      link_open: Signal::new(false),
      link_target: Signal::new(String::new()),
      link_anchor: ElementRef::new(),
      link_field: ElementRef::new(),
      refocus: Arc::default(),
      offers: Arc::default(),
      link_hover: None,
      link_tooltips: Arc::default(),
      code_folds: Arc::default(),
      code_lines: Arc::default(),
      read: None,
      parsed: Arc::default(),
      pressed: Arc::default(),
      history: Arc::default(),
      read_box: ElementRef::new(),
    };
    self.view(theme, kept, None)
  }

  fn view(self, theme: &Theme, kept: Kept, ctx: Option<&mut Ctx>) -> Element {
    // The focus is in the text that is typed in, or on the box of the document that is read.
    let typed = kept.controller.input.element_ref().focus_signal().get();
    let focused = typed || kept.read_box.focus_signal().get();
    let case = self
      .boxed
      .case(self.states.clone())
      .state(RichTextEditorState::Focused, focused)
      .state(RichTextEditorState::FullWidth, self.full_width);
    let recipe = theme
      .resolve::<RichTextEditor>(&case, Some(&self.rules))
      .owned_by(self.id.as_ref());
    let input = &kept.controller.input;
    let editable = !self.boxed.read_only && !self.boxed.disabled;
    let format = RichTextFormat {
      marks: input.selection_style().ok().flatten().unwrap_or_default(),
      paragraphs: input.selected_paragraphs().ok().flatten().unwrap_or_default(),
      can_undo: editable && input.can_undo(),
      can_redo: editable && input.can_redo(),
    };
    let (pending, offers, active_offer) = if focused && editable {
      offering(&kept, &self.link_triggers)
    } else {
      *kept.offers.lock() = Offering::default();
      (None, Vec::new(), 0)
    };
    // A picture is no word, and stands between two.
    let words = kept.objects.with_untracked(|objects| {
      kept.text.with_untracked(|text| {
        if objects.is_empty() {
          text.split_whitespace().count()
        } else {
          RichText::plain(text.clone()).with_objects(objects.clone()).word_count()
        }
      })
    });
    let mut view = RichTextEditorView {
      placeholder: self.placeholder,
      block_placeholder: self
        .block_placeholder
        .as_deref()
        .map(|text| crate::components::InputBlockPlaceholder::new(text).every_empty_block(self.every_empty_block)),
      min_rows: self.min_rows,
      max_rows: self.max_rows,
      keep_selection: self.keep_selection,
      tools: self.tools,
      has_toolbar: self.toolbar,
      has_footer: self.footer,
      markdown_shortcuts: self.markdown_shortcuts,
      read_only: self.boxed.read_only,
      disabled: self.boxed.disabled,
      invalid: self.boxed.judgment() == Some(Judgment::Invalid),
      focused,
      format,
      word_count: words,
      recipe,
      toolbar: None,
      reading: None,
      held: self.value,
      on_change: self.on_change,
      on_link_click: self.on_link_click,
      on_caret: self.on_caret,
      on_image: self.on_image,
      picture: self.picture,
      on_paste_image: self.on_paste_image,
      boxed: self.boxed,
      words: self.words,
      code_bar_label: self.code_bar_label,
      offers,
      active_offer,
      pending,
      link_triggers: self.link_triggers,
      wiki_links: self.wiki_links,
      highlights: self.highlights,
      link_presentation: self.link_presentation,
      on_link_open_aside: self.on_link_open_aside,
      code_blocks: self.code_blocks,
      rules: self.rules,
      forced: self.forced,
      kept,
      name: self.name,
      id: self.id,
      key: self.key,
    };
    let mut ctx = ctx;
    if view.has_toolbar {
      let bar = view.bar();
      view.toolbar = Some(match ctx.as_deref_mut() {
        Some(ctx) => bar.overflow(true).mount(ctx),
        None => bar.build(theme),
      });
    }
    // An editor that takes no change shows its document read, as `Markdown` draws it.
    if view.reads() {
      // The text that was typed in goes from the screen: its steps of undo are kept for when it is back.
      if let Some(history) = view.kept.controller.input.typed_history() {
        *view.kept.history.lock() = Some(history);
      }
      view.reading = Some(view.read(ctx));
    } else {
      if let Some(history) = view.kept.history.lock().take() {
        view.kept.controller.input.restore_once_bound(history);
      }
      view.start_where_pressed();
      *view.kept.controller.read.lock() = None;
    }
    match theme.renderer::<RichTextEditor>() {
      Some(renderer) => renderer(view),
      None => view.render(),
    }
  }
}

/// The trigger the caret is after, where it is not in code and Escape did not put its list away, the offers for
/// what was typed after it, and the one Enter chooses. A new query starts at the first offer that can be chosen.
fn offering(kept: &Kept, triggers: &[LinkTrigger]) -> (Option<PendingTrigger>, Vec<LinkOffer>, usize) {
  let input = &kept.controller.input;
  let caret = input
    .selection()
    .ok()
    .filter(|selection| selection.range().is_empty())
    .map(|selection| selection.caret);
  let in_code = || {
    input
      .caret_paragraph()
      .ok()
      .flatten()
      .is_some_and(|(kind, _)| kind.is_verbatim())
  };
  let pending = caret.filter(|_| !triggers.is_empty() && !in_code()).and_then(|caret| {
    kept.text.with_untracked(|text| {
      kept
        .spans
        .with_untracked(|spans| pending_trigger(text, caret, spans, triggers))
    })
  });
  let mut held = kept.offers.lock();
  // Escape puts the list away while the caret is after that trigger; elsewhere it is forgotten.
  if pending.as_ref().map(|pending| pending.start) != held.dismissed {
    held.dismissed = None;
  }
  let pending = pending.filter(|pending| held.dismissed != Some(pending.start));
  let Some(found) = &pending else {
    held.query = None;
    held.active = 0;
    return (None, Vec::new(), 0);
  };
  let offers = triggers[found.trigger].source().offers(&found.query);
  let query = Some((found.start, found.query.clone()));
  if held.query != query {
    held.query = query;
    held.active = 0;
  }
  let at = held.active.min(offers.len().saturating_sub(1));
  let active = (at..offers.len())
    .chain((0..at).rev())
    .find(|index| !offers[*index].is_disabled())
    .unwrap_or(at);
  held.active = active;
  (pending, offers, active)
}

/// The next offer from `at` that can be chosen, one step forward or back, round the list.
fn step_offer(choosable: &[bool], at: usize, forward: bool) -> usize {
  let count = choosable.len();
  (1..count + 1)
    .map(|step| {
      if forward {
        (at + step) % count
      } else {
        (at + count * step - step) % count
      }
    })
    .find(|index| choosable[*index])
    .unwrap_or(at)
}

impl From<RichTextEditor> for Element {
  fn from(editor: RichTextEditor) -> Self {
    editor.build(&current_theme())
  }
}

impl FieldControl for RichTextEditor {
  /// Called by the field's label unless it has a name of its own, judged as the field is unless the app judged
  /// the editor itself, and disabled where the field is. A field converted into an element holds the still form
  /// of it; a field the app mounts ([`Field::mount`](super::Field::mount)) mounts it.
  fn in_field(mut self, field: &InField) -> Element {
    self.boxed.in_field(field);
    self.into()
  }

  fn mount_in_field(mut self, field: &InField, ctx: &mut Ctx) -> Element {
    self.boxed.in_field(field);
    self.mount(ctx)
  }
}

/// What an editor keeps from one render to the next: the signals the engine's input edits, its controller, what
/// it last wrote to the app or read from it, and the panel of a link.
#[derive(Clone)]
struct Kept {
  text: Signal<String>,
  spans: Signal<Vec<StyledSpan>>,
  kinds: Signal<Vec<ParagraphKind>>,
  /// The pictures of the document, each at its character of the text.
  objects: Signal<Vec<InlineObject>>,
  controller: RichTextController,
  /// The document the app's value and the signals last agreed on.
  last: Arc<Mutex<Option<RichText>>>,
  link_open: Signal<bool>,
  link_target: Signal<String>,
  /// Where the engine puts the start of the selection: what the panel of a link hangs from.
  link_anchor: ElementRef,
  link_field: ElementRef,
  /// Set by what takes the focus away from the text and gives it back: the style's control, the panel of a
  /// link, a tool run from the menu of those that did not fit.
  refocus: Arc<AtomicBool>,
  /// The list of a link trigger: the offer Enter chooses, and whether Escape put it away.
  offers: Arc<Mutex<Offering>>,
  /// Which link's tooltip the pointer shows, where the editor is mounted: the still form shows none.
  link_hover: Option<TooltipHover>,
  /// The tooltips of the links of the box as it was last built.
  link_tooltips: Arc<Mutex<Vec<LinkTooltip>>>,
  /// Whether each block of code that folds is folded, by its place among the document's blocks: what a press of
  /// the button under it sets, where the app does not hold it itself.
  code_folds: Arc<Mutex<Vec<Option<Signal<bool>>>>>,
  /// What was tokenized of the lines of each block of code, by its place among the document's blocks.
  code_lines: Arc<Mutex<Vec<Arc<std::sync::Mutex<crate::code::LineCache>>>>>,
  /// What the document keeps while it is read, where the editor is mounted: the still form keeps nothing.
  read: Option<crate::components::ReadState>,
  /// The document as it was last read from the value, while the value is the same.
  parsed: Arc<Mutex<Option<Parsed>>>,
  /// Whether the document was pressed while it was read: the caret starts there as the editor takes changes.
  pressed: Arc<AtomicBool>,
  /// The steps of undo and of redo the text had as the editor started to show its document read: the text that
  /// is typed in is not on the screen then, and takes them again as it comes back.
  history: Arc<Mutex<Option<crate::node::node_kind::InputHistory>>>,
  /// The box of the document that is read: it takes the focus, as the text that is typed in does.
  read_box: ElementRef,
}

/// A value read as the document an editor shows while it takes no change.
struct Parsed {
  value: RichText,
  /// Whether it was read with wiki links.
  wiki: bool,
  source: Arc<str>,
  document: crate::markdown::MarkdownDocument,
}

/// The document an editor shows while it takes no change, drawn.
struct Reading {
  document: Element,
  /// The layer of the tooltips of its links.
  tooltips: Option<Element>,
}

/// What the list of a link trigger keeps from one render to the next.
#[derive(Default)]
struct Offering {
  active: usize,
  /// Where the trigger is and what was typed after it, as the list was last drawn.
  query: Option<(usize, String)>,
  /// The trigger Escape put the list away from.
  dismissed: Option<usize>,
}

#[derive(Clone)]
struct RichTextEditorProps {
  editor: RichTextEditor,
}

/// The editor is made anew by every render of what holds it, so props are never the same as before.
impl PartialEq for RichTextEditorProps {
  fn eq(&self, _: &Self) -> bool {
    false
  }
}

impl crate::app::component::DevtoolsInspectable for RichTextEditorProps {}

struct RichTextEditorHost {
  kept: Kept,
  /// Whether the panel of a link was open at the last render: it takes the focus as it opens.
  link_was_open: AtomicBool,
}

impl Component for RichTextEditorHost {
  type Props = RichTextEditorProps;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      kept: Kept {
        text: Signal::new(String::new()),
        spans: Signal::new(Vec::new()),
        kinds: Signal::new(Vec::new()),
        objects: Signal::new(Vec::new()),
        controller: RichTextController::new(),
        last: Arc::default(),
        link_open: Signal::new(false),
        link_target: Signal::new(String::new()),
        link_anchor: ElementRef::new(),
        link_field: ElementRef::new(),
        refocus: Arc::default(),
        offers: Arc::default(),
        link_hover: Some(TooltipHover::new(|fire| {
          ctx.create_timeout(std::time::Duration::ZERO, fire)
        })),
        link_tooltips: Arc::default(),
        code_folds: Arc::default(),
        code_lines: Arc::default(),
        read: Some(crate::components::ReadState::new(ctx)),
        parsed: Arc::default(),
        pressed: Arc::default(),
        history: Arc::default(),
        read_box: ElementRef::new(),
      },
      link_was_open: AtomicBool::new(false),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let RichTextEditorProps { editor } = ctx.props::<RichTextEditorProps>().clone();
    let _focus = crate::node::focus_scope::enter(editor.focusable);
    let mut kept = self.kept.clone();
    if let Some(controller) = &editor.controller {
      kept.controller = controller.clone();
    }
    // Read so that the editor is rendered again when the caret moves or a tool is run.
    kept.controller.tick.get();
    // What the app holds is what is shown: a value that is not what the editor last wrote is loaded.
    let held = match &editor.value {
      Held::Bound(signal) => signal.get(),
      Held::Controlled(value) => value.clone(),
    };
    let stale = kept.last.lock().as_ref() != Some(&held);
    if stale {
      let document = RichText::new(held.text.clone(), held.spans.clone(), held.paragraphs.clone())
        .with_objects(held.objects.clone());
      if kept.text.with_untracked(|text| *text != document.text) {
        kept.text.set(document.text);
      }
      if kept.objects.with_untracked(|objects| *objects != document.objects) {
        kept.objects.set(document.objects);
      }
      if kept.spans.with_untracked(|spans| *spans != document.spans) {
        kept.spans.set(document.spans);
      }
      if kept.kinds.with_untracked(|kinds| *kinds != document.paragraphs) {
        kept.kinds.set(document.paragraphs);
      }
      *kept.last.lock() = Some(held);
    }
    let link_open = kept.link_open.get();
    if link_open && !self.link_was_open.swap(link_open, Ordering::Relaxed) {
      ctx.focus(&kept.link_field);
    } else if !link_open {
      self.link_was_open.store(false, Ordering::Relaxed);
    }
    if kept.refocus.swap(false, Ordering::Relaxed) {
      kept.controller.input.focus(ctx);
    }
    editor.view(&current_theme(), kept, Some(ctx))
  }
}

/// What the selection is, as the bar shows it.
#[derive(Clone, Debug, Default)]
pub struct RichTextFormat {
  /// The marks over the selection, or of what is typed next.
  pub marks: SelectionStyle,
  /// What each paragraph the selection touches is.
  pub paragraphs: Vec<ParagraphKind>,
  pub can_undo: bool,
  pub can_redo: bool,
}

impl RichTextFormat {
  /// Whether every paragraph the selection touches is a `kind`: items of a checklist are one, checked or not, and
  /// lines of code, in any language.
  pub fn all(&self, kind: ParagraphKind) -> bool {
    !self.paragraphs.is_empty() && self.paragraphs.iter().all(|held| held.is_like(kind))
  }

  /// The style the control of a paragraph's style shows: the level of a heading every paragraph is, 9 for a
  /// block of code, and 0 for anything else.
  fn style(&self) -> u8 {
    match self.paragraphs.first().map(|kind| kind.leaf()) {
      Some(ParagraphKind::Heading(level)) if self.all(ParagraphKind::Heading(level)) => level.min(3),
      Some(ParagraphKind::Code { .. }) if self.all(ParagraphKind::Code { language: None }) => CODE_STYLE,
      _ => 0,
    }
  }
}

/// The value the style's control has for a block of code.
const CODE_STYLE: u8 = 9;

fn style_kind(style: u8) -> ParagraphKind {
  match style {
    0 => ParagraphKind::Body,
    CODE_STYLE => ParagraphKind::Code { language: None },
    level => ParagraphKind::Heading(level),
  }
}

/// A rich text editor as a renderer sees it: what it was given, what its selection is, the style of its parts,
/// and its pieces ready to be laid out.
pub struct RichTextEditorView {
  pub placeholder: Option<Arc<str>>,
  /// What an empty block says: in the one the caret is in, or in every one.
  pub block_placeholder: Option<crate::components::InputBlockPlaceholder>,
  pub min_rows: usize,
  pub max_rows: usize,
  /// Whether its selection stays painted while another element has the focus.
  pub keep_selection: bool,
  /// The tools of the bar, in order.
  pub tools: Vec<RichTextTool>,
  pub has_toolbar: bool,
  pub has_footer: bool,
  pub markdown_shortcuts: bool,
  pub read_only: bool,
  pub disabled: bool,
  pub invalid: bool,
  /// Whether the keyboard's focus is in the box.
  pub focused: bool,
  /// What the selection is.
  pub format: RichTextFormat,
  /// How many words the document has.
  pub word_count: usize,
  /// The style of each part of this editor.
  pub recipe: ResolvedRecipe,
  /// The bar of tools, built: `None` where the editor has none.
  pub toolbar: Option<Element>,
  /// The document as it is read, where the editor takes no change.
  reading: Option<Reading>,
  held: Held,
  on_change: Vec<ChangeHandler>,
  on_link_click: Vec<LinkHandler>,
  on_caret: Vec<CaretHandler>,
  on_image: Vec<Run>,
  picture: Option<PictureBuilder>,
  on_paste_image: Option<ImageKeeper>,
  boxed: BoxStates,
  words: Words,
  code_bar_label: Option<HeaderLabel>,
  /// What the list of a link trigger offers, in its order: none while it is closed.
  pub offers: Vec<LinkOffer>,
  /// The offer Enter chooses: never one that cannot be chosen where another can.
  pub active_offer: usize,
  pending: Option<PendingTrigger>,
  link_triggers: Vec<LinkTrigger>,
  wiki_links: Option<WikiTitle>,
  /// The fills behind ranges of the text.
  pub highlights: Arc<[TextHighlight]>,
  link_presentation: Option<LinkPresenter>,
  on_link_open_aside: Option<LinkAside>,
  code_blocks: Option<MarkdownCodeBlocks>,
  /// The rules the editor was given over the theme's recipe, which an offer is resolved with.
  rules: Recipe,
  forced: Option<Interaction>,
  kept: Kept,
  // Read only where the engine has forms.
  #[cfg_attr(not(feature = "form"), allow(dead_code))]
  name: Option<Arc<str>>,
  id: Option<Arc<str>>,
  key: Option<Arc<str>>,
}

impl RichTextEditorView {
  /// The style of a part, as this editor is to be drawn.
  pub fn part(&self, part: impl Into<Name>) -> ResolvedPart {
    self.recipe.part(part)
  }

  pub fn theme(&self) -> &Theme {
    self.recipe.theme()
  }

  /// Whether the editor shows its document read: it takes no change, and is not disabled.
  pub fn reads(&self) -> bool {
    self.read_only && !self.disabled
  }

  /// The document of an editor that takes no change, drawn as [`Markdown`](crate::components::Markdown) draws
  /// it, by the same code: the value written as Markdown and read to be shown, in this editor's recipe, with the
  /// looks of its links, its blocks of code and its pictures as the app gave them to the editor.
  fn read(&self, ctx: Option<&mut Ctx>) -> Reading {
    use crate::components::{MarkdownProps, ReadWith, ShownDocument};
    let kept = &self.kept;
    let value = RichText::new(
      kept.text.get_untracked(),
      kept.spans.get_untracked(),
      kept.kinds.get_untracked(),
    )
    .with_objects(kept.objects.get_untracked());
    *kept.controller.read.lock() = Some(value.clone());
    let wiki = self.wiki_links.is_some();
    // The source is written once for a value, and read once.
    let source = {
      let parsed = kept.parsed.lock();
      parsed
        .as_ref()
        .filter(|parsed| parsed.wiki == wiki && parsed.value == value)
        .map(|parsed| parsed.source.clone())
    };
    let fresh = source.is_none();
    let source = source.unwrap_or_else(|| Arc::from(value.to_markdown()));
    let clicked = self.on_link_click.clone();
    let select = (!clicked.is_empty()).then(|| {
      let select: crate::components::MarkdownLinkCallback = Arc::new(move |link: &MarkdownLink| {
        for handler in &clicked {
          handler(link.destination());
        }
      });
      select
    });
    let mut props = MarkdownProps::read_with(ReadWith {
      source: source.clone(),
      highlights: Arc::from([]),
      presenter: self.link_presentation.clone(),
      select,
      aside: self.on_link_open_aside.clone(),
      code_blocks: self.code_blocks.clone(),
      wiki: self.wiki_links.clone(),
      picture: self.picture.clone(),
      controller: Some(kept.controller.input.clone()),
    });
    let mut document = if fresh {
      let document = props.parsed();
      *kept.parsed.lock() = Some(Parsed {
        value: value.clone(),
        wiki,
        source,
        document: document.clone(),
      });
      document
    } else {
      kept
        .parsed
        .lock()
        .as_ref()
        .map(|parsed| parsed.document.clone())
        .unwrap_or_default()
    };
    // The titles are the app's as it renders: a page renamed is shown by its new title.
    props.titled(&mut document);
    // The highlights are told in the bytes of the value: they are drawn where the document shows those bytes.
    if !self.highlights.is_empty() {
      let shown = ShownDocument::of(&value, &MarkdownProps::shown_text(&document));
      props = props.marked(shown.highlights(&self.highlights));
    }
    let recipe = self.recipe.clone();
    match (ctx, &kept.read) {
      (Some(ctx), Some(state)) => {
        let read = state.draw(ctx, &props, &document, Some(recipe));
        Reading {
          document: read.element,
          tooltips: read.tooltips,
        }
      }
      _ => Reading {
        document: props.still_in(&document, self.theme(), recipe),
        tooltips: None,
      },
    }
  }

  /// Has the caret of an editor that starts to take changes stand where its document was pressed while it was
  /// read: the press that has an app open it for editing is where the person goes on typing.
  fn start_where_pressed(&self) {
    use crate::components::{MarkdownProps, ShownDocument};
    let kept = &self.kept;
    if !kept.pressed.swap(false, Ordering::Relaxed) || !self.editable() {
      return;
    }
    let Some(pressed) = kept.controller.input.document_press() else {
      return;
    };
    let Some(value) = kept.controller.read.lock().clone() else {
      return;
    };
    let parsed = kept.parsed.lock();
    let Some(parsed) = parsed.as_ref().filter(|parsed| parsed.value == value) else {
      return;
    };
    let mut document = parsed.document.clone();
    if let Some(title) = &self.wiki_links
      && document.has_wiki_links()
    {
      document.resolve_wiki_links(&|target| title(target));
    }
    let shown = ShownDocument::of(&value, &MarkdownProps::shown_text(&document));
    if let Some(at) = shown.back(pressed).filter(|at| value.text.is_char_boundary(*at)) {
      kept.controller.input.select_once_bound(at, at);
    }
  }

  /// The box of a document that is read: the content's box, as high as the editor's rows say, which scrolls what
  /// is higher. What it shows while it holds nothing is the placeholder.
  fn read_box(&self, document: Element) -> Element {
    let theme = self.theme();
    let part = self.part(RichTextEditorPart::Content).forced(self.forced);
    let style = part.rest();
    let text = text_box::ink(theme, &style);
    let row = (text.font_size * text.line_height).max(1.0);
    let spacing = theme.spacing();
    let [top, _, bottom, _] = style.paddings();
    let room = |side: Option<crate::node::SpacingValue>| side.map_or(0.0, |side| side.resolve(&spacing, 0.0));
    let padded = room(top) + room(bottom);
    let empty = self.kept.text.with_untracked(String::is_empty);
    let shown: Element = match (&self.placeholder, empty) {
      (Some(placeholder), true) => crate::components::Text::styled(
        placeholder,
        text_box::ink(
          theme,
          &style.clone().merged(&self.part(RichTextEditorPart::Placeholder).rest()),
        ),
      )
      .into(),
      _ => document,
    };
    // A stop of Tab, as the text that is typed in is: the keys go to what the app listens with round the editor.
    let mut held = Column::new()
      .align_items(Alignment::Stretch)
      .part(&part)
      .ref_element(self.kept.read_box.clone())
      .tab_index(0)
      .describe("a11y_readonly", "true")
      .cursor(CursorIcon::Default)
      .min_height(self.min_rows as f32 * row + padded)
      .on_mouse_down({
        let pressed = self.kept.pressed.clone();
        move |_: MouseEvent| pressed.store(true, Ordering::Relaxed)
      })
      .child(shown);
    if let Some(id) = self.sub_id("content") {
      held = held.id(id);
    }
    // Rows past the most the editor grows to are scrolled to.
    if self.max_rows >= usize::MAX / 2 {
      return held.into();
    }
    crate::components::ScrollVertical::new(held)
      .width(crate::node::dimension::Dimension::Pct(100.0))
      .max_height(self.max_rows as f32 * row + padded)
      .into()
  }

  fn sub_id(&self, suffix: &str) -> Option<String> {
    self.id.as_ref().map(|id| format!("{id}-{suffix}"))
  }

  fn editable(&self) -> bool {
    !self.read_only && !self.disabled
  }

  /// What a tool does when it is run: the command, and then the editor drawn again with the focus in its text.
  fn run(&self, command: impl Fn(&RichTextController) + Send + Sync + 'static) -> Run {
    let (controller, refocus, editable) = (self.kept.controller.clone(), self.kept.refocus.clone(), self.editable());
    Arc::new(move || {
      if !editable {
        return;
      }
      command(&controller);
      refocus.store(true, Ordering::Relaxed);
      controller.redraw();
    })
  }

  /// What opens the panel of a link: its field shows the target of the link the selection is.
  fn open_link(&self) -> Run {
    let kept = self.kept.clone();
    let editable = self.editable();
    Arc::new(move || {
      if !editable {
        return;
      }
      let target = kept
        .controller
        .input
        .selection_style()
        .ok()
        .flatten()
        .and_then(|style| style.link)
        .map(|target| target.to_string())
        .unwrap_or_default();
      kept.link_target.set(target);
      kept.link_open.set(true);
    })
  }

  /// A tool that is on or off: a toggle of the bar, its icon alone, which leaves the focus in the text.
  fn toggle(&self, label: &str, icon: &'static str, suffix: &str, on: bool, run: Run) -> Toggle {
    let lit = self.part(RichTextEditorPart::ToolOn).rest();
    let rules = self
      .recipe
      .rules_for(RichTextEditorPart::ToolIcon, TogglePart::Icon)
      .state(super::toggle::ToggleState::On, TogglePart::Root, move |s| {
        s.merged(&lit)
      });
    let mut toggle = Toggle::new(label)
      .icon(icon)
      .icon_only(true)
      .on(on)
      .rules(&rules)
      .focuses(&self.kept.controller.input.element_ref())
      .on_change(move |_| run());
    if let Some(id) = self.sub_id(suffix) {
      toggle = toggle.id(id);
    }
    toggle
  }

  /// A tool that is run: a button of the bar, its icon alone, which leaves the focus in the text.
  fn button(&self, label: &str, icon: &'static str, suffix: &str, disabled: bool, run: Run) -> Button {
    let rules = self.recipe.rules_for(RichTextEditorPart::ToolIcon, ButtonPart::Icon);
    let mut button = Button::new(label)
      .icon(icon)
      .icon_only(true)
      .disabled(disabled)
      .rules(&rules)
      .focuses(&self.kept.controller.input.element_ref())
      .on_click(move |_| run());
    if let Some(id) = self.sub_id(suffix) {
      button = button.id(id);
    }
    button
  }

  /// The control that says what the paragraph is and makes it something else: a small select of the styles.
  pub fn style_select(&self) -> Element {
    let run = {
      let (controller, refocus, editable) = (self.kept.controller.clone(), self.kept.refocus.clone(), self.editable());
      move |style: &u8| {
        if editable {
          controller.set_paragraphs(style_kind(*style));
          refocus.store(true, Ordering::Relaxed);
          controller.redraw();
        }
      }
    };
    let heading = &self.words.heading;
    let options = [
      (0, self.words.paragraph.to_string()),
      (1, heading(1)),
      (2, heading(2)),
      (3, heading(3)),
      (CODE_STYLE, self.words.code_block.to_string()),
    ];
    let rules = self
      .recipe
      .rules_for(RichTextEditorPart::Style, SelectPart::Trigger)
      .extend(
        &self
          .recipe
          .rules_for(RichTextEditorPart::StyleChevron, SelectPart::Chevron),
      )
      .extend(&self.recipe.rules_for(RichTextEditorPart::StyleList, SelectPart::Panel));
    let mut select = Select::controlled(self.format.style(), options, run)
      .label(&self.words.style)
      .disabled(!self.editable())
      // The control is as wide as the one name it shows: its list is as wide as the longest of them.
      .fit_options(true)
      .rules(&rules);
    if let Some(id) = self.sub_id("style") {
      select = select.id(id);
    }
    select.build(self.theme())
  }

  /// One tool as the bar holds it.
  fn tool(&self, tool: RichTextTool) -> ToolbarItem {
    let all = |presence: MarkPresence| presence == MarkPresence::All;
    let marks = &self.format.marks;
    let mark = |mark: TextMark| {
      self.run(move |editor| {
        editor.toggle_mark(mark);
      })
    };
    let block = |kind: ParagraphKind| {
      self.run(move |editor| {
        editor.toggle_paragraphs(kind);
      })
    };
    let command = if cfg!(target_vendor = "apple") { "Cmd" } else { "Ctrl" };
    let keys = |keys: &str| format!("{command}+{keys}");
    // Which keys are undo and redo is lurq's to know: the text in the box takes them as any input does.
    let edit_keys = |edit: EditCommand| {
      let accelerator = edit.accelerator();
      let shift = if accelerator.modifiers.shift { "Shift+" } else { "" };
      keys(&format!("{shift}{}", accelerator.key.to_uppercase()))
    };
    let words = &self.words;
    match tool {
      RichTextTool::Style => ToolbarItem::element(self.style_select()),
      RichTextTool::Bold => {
        ToolbarItem::from(self.toggle(&words.bold, icons::BOLD, "bold", all(marks.bold), mark(TextMark::Bold)))
          .shortcut(&keys("B"))
      }
      RichTextTool::Italic => ToolbarItem::from(self.toggle(
        &words.italic,
        icons::ITALIC,
        "italic",
        all(marks.italic),
        mark(TextMark::Italic),
      ))
      .shortcut(&keys("I")),
      RichTextTool::Underline => ToolbarItem::from(self.toggle(
        &words.underline,
        icons::UNDERLINE,
        "underline",
        all(marks.underline),
        mark(TextMark::Underline),
      ))
      .shortcut(&keys("U")),
      RichTextTool::Strikethrough => ToolbarItem::from(self.toggle(
        &words.strikethrough,
        icons::STRIKETHROUGH,
        "strikethrough",
        all(marks.strikethrough),
        mark(TextMark::Strikethrough),
      ))
      .shortcut(&keys("Shift+X")),
      RichTextTool::Bullet => ToolbarItem::from(self.toggle(
        &words.bullet,
        icons::LIST,
        "bullet",
        self.format.all(ParagraphKind::bullet()),
        block(ParagraphKind::bullet()),
      ))
      .shortcut(&keys("Shift+8")),
      RichTextTool::Ordered => ToolbarItem::from(self.toggle(
        &words.ordered,
        icons::LIST_NUMBERED,
        "ordered",
        self.format.all(ParagraphKind::ordered()),
        block(ParagraphKind::ordered()),
      ))
      .shortcut(&keys("Shift+7")),
      RichTextTool::Quote => ToolbarItem::from(self.toggle(
        &words.quote,
        icons::QUOTE,
        "quote",
        self.format.all(ParagraphKind::Quote),
        block(ParagraphKind::Quote),
      ))
      .shortcut(&keys("Shift+9")),
      RichTextTool::Checklist => ToolbarItem::from(self.toggle(
        &words.checklist,
        icons::LIST_CHECK,
        "checklist",
        self.format.all(ParagraphKind::checklist(false)),
        block(ParagraphKind::checklist(false)),
      )),
      RichTextTool::Divider => ToolbarItem::from(self.button(
        &words.divider,
        icons::MINUS,
        "divider",
        false,
        self.run(|editor| {
          editor.insert_divider();
        }),
      )),
      // In a cell there is no table to put in: a table holds no table.
      RichTextTool::Table => ToolbarItem::from(self.button(
        &words.table,
        icons::TABLE,
        "table",
        self.format.paragraphs.iter().any(|kind| kind.is_cell()),
        self.run(|editor| {
          editor.insert_table(3, 3);
        }),
      )),
      RichTextTool::Code => {
        ToolbarItem::from(self.toggle(&words.code, icons::CODE, "code", all(marks.code), mark(TextMark::Code)))
          .shortcut(&keys("E"))
      }
      RichTextTool::Link => {
        ToolbarItem::from(self.toggle(&words.link, icons::LINK, "link", marks.has_link, self.open_link()))
          .shortcut(&keys("K"))
      }
      RichTextTool::Image => {
        let handlers = self.on_image.clone();
        let run = self.run(move |_| {
          for handler in &handlers {
            handler();
          }
        });
        ToolbarItem::from(self.button(&words.image, icons::IMAGE, "image", false, run))
      }
      RichTextTool::Undo => ToolbarItem::from(self.button(
        &words.undo,
        icons::UNDO,
        "undo",
        !self.format.can_undo,
        self.run(|editor| {
          editor.undo();
        }),
      ))
      .shortcut(&edit_keys(EditCommand::Undo)),
      RichTextTool::Redo => ToolbarItem::from(self.button(
        &words.redo,
        icons::REDO,
        "redo",
        !self.format.can_redo,
        self.run(|editor| {
          editor.redo();
        }),
      ))
      .shortcut(&edit_keys(EditCommand::Redo)),
    }
  }

  /// The bar of tools: a toolbar in the editor's dress, a line between two groups of tools and the history at
  /// its end. Its tools take no input while the editor is read only or disabled.
  pub fn bar(&self) -> Toolbar {
    let rules = self
      .recipe
      .rules_for(RichTextEditorPart::Toolbar, ToolbarPart::Root)
      .extend(&self.recipe.rules_for(RichTextEditorPart::Tool, ToolbarPart::Item))
      .extend(&self.recipe.rules_for(RichTextEditorPart::Tool, ToolbarPart::MoreButton));
    let mut bar = Toolbar::new()
      .label(&self.words.toolbar)
      .more_label(&self.words.more)
      .size(ButtonSize::Sm)
      .disabled(!self.editable())
      .rules(&rules);
    let history = RichTextTool::Undo.group();
    let mut group = None;
    for tool in &self.tools {
      if tool.group() == history && group != Some(history) {
        bar = bar.item(Toolbar::spacer());
      } else if group.is_some_and(|before| before != tool.group()) {
        bar = bar.item(Toolbar::separator());
      }
      group = Some(tool.group());
      bar = bar.item(self.tool(*tool));
    }
    if let Some(id) = self.sub_id("toolbar") {
      bar = bar.id(id);
    }
    bar
  }

  /// How each kind of paragraph is drawn, from the parts of the recipe: the content's type with what each
  /// kind's part lays over it, the room before its text, its marker, and the room between two paragraphs. What
  /// `Markdown` draws the same document with ([`DocumentLook`]).
  pub fn paragraph_styles(&self) -> ParagraphStyles {
    self.look().paragraph_styles()
  }

  /// The look of the marks of a sentence in the box ([`DocumentLook::text_marks`]).
  fn text_marks(&self) -> crate::app::theme::ThemeTextMarks {
    self.look().text_marks()
  }

  /// The looks of the document, from the recipe as this editor is to be drawn.
  fn look(&self) -> DocumentLook<'_> {
    DocumentLook {
      recipe: &self.recipe,
      code_bar_label: self.code_bar_label.as_ref(),
    }
  }

  /// The runs of code of the document as blocks of their own, where the app gives each what a `CodeBlock` has
  /// ([`RichTextEditor::code_blocks`]): the look of the run from the block, the block's bar over it and the
  /// button of its fold under it, each a piece of the block mounted by itself, the lines past a fold hidden
  /// where the editor takes no change, and the colors of the code's tokens.
  fn code_runs(&self) -> Vec<BuiltBlock> {
    let Some(blocks) = &self.code_blocks else {
      return Vec::new();
    };
    let kept = &self.kept;
    let (text, kinds) = (kept.text.get_untracked(), kept.kinds.get_untracked());
    code_block_runs(&CodeRuns {
      theme: self.theme(),
      text: &text,
      kinds: &kinds,
      blocks: Some(blocks),
      lines: &kept.code_lines,
      folds: &kept.code_folds,
      id: self.id.as_deref(),
      folds_shown: self.read_only && !self.disabled,
    })
  }

  /// How the box shows and follows its links: each in the look the app gives its target, and, where the editor
  /// takes no change, followed by a plain press as a document's are. The tooltips of the links are kept for
  /// [`link_tooltips`](Self::link_tooltips), which shows them: in an editor that takes changes too, where a link
  /// with a tooltip is under the pointer as a link, and under a press as any other word.
  fn links(&self) -> InputLinks {
    let theme = self.theme();
    self.kept.link_tooltips.lock().clear();
    let markdown = theme.markdown().resolve(&theme.palette());
    if let Some(hover) = &self.kept.link_hover {
      hover.set_delay(markdown.link_tooltip_delay);
    }
    InputLinks {
      presenter: self.link_presentation.clone(),
      shown: None,
      follow: self.read_only && !self.disabled,
      on_open_aside: self.on_link_open_aside.clone(),
      on_activate: None,
      on_follow: None,
      theme: Arc::new(markdown),
      // A disabled editor shows no tooltip: nothing of it answers the pointer.
      tooltips: self
        .kept
        .link_hover
        .clone()
        .filter(|_| !self.disabled)
        .map(|hover| (hover, self.kept.link_tooltips.clone())),
    }
  }

  /// The tooltip of the link the pointer rests on or the focus is on, a layer of its own: nothing where no link
  /// of the box has one. Built after [`content`](Self::content), which finds the links.
  pub fn link_tooltips(&self) -> Option<Element> {
    let hover = self.kept.link_hover.as_ref()?;
    let tooltips = std::mem::take(&mut *self.kept.link_tooltips.lock());
    if tooltips.is_empty() {
      return None;
    }
    let theme = self.theme();
    let markdown = theme.markdown().resolve(&theme.palette());
    let part = self.part(RichTextEditorPart::Content);
    Some(Element::component::<LinkTooltips>(LinkTooltipsProps {
      tooltips: tooltips.into(),
      shown: hover.shown(),
      style: text_box::ink(theme, &part.rest()),
      text: markdown.link_tooltip.clone(),
      panel: markdown.link_tooltip_box.clone(),
    }))
  }

  /// The box that is typed in: the engine's styled text input with kinds of paragraphs and objects, bound to
  /// what the editor keeps, with the editor's keys. An editor that takes no change shows its document read in
  /// its place ([`reads`](Self::reads)), which [`render`](Self::render) builds. Each change it makes is written to the
  /// app's signal and told to its handlers. It is a `textbox` of several lines to what reads the tree, and each
  /// picture in it a child of it.
  pub fn content(&self) -> TextInput {
    let part = self.part(RichTextEditorPart::Content).forced(self.forced);
    let text = text_box::ink(self.theme(), &part.rest());
    let placeholder = text_box::ink(
      self.theme(),
      &part.rest().merged(&self.part(RichTextEditorPart::Placeholder).rest()),
    );
    let kept = &self.kept;
    // The panel of a link hangs from where the selection starts: read before the controller is bound to the
    // input built here, which has no selection of its own yet.
    // The list of a link trigger hangs from the trigger.
    let start = match &self.pending {
      Some(pending) => pending.start,
      None => kept
        .controller
        .input
        .selection()
        .map_or(0, |selection| selection.range().start),
    };
    let picture = self.picture.clone();
    // A block kept as it was written (a table) is drawn as a document draws it, in the editor's type.
    let (block_style, block_theme) = (text.clone(), self.theme().clone());
    let input = TextInput::styled(kept.text.clone(), text)
      .placeholder_style(placeholder)
      .spans(kept.spans.clone())
      .paragraphs(kept.kinds.clone(), self.paragraph_styles())
      .objects(kept.objects.clone(), move |object| match (&picture, object.kind) {
        (_, InlineObjectKind::Markdown) => {
          crate::components::MarkdownProps::styled(object.source.clone(), block_style.clone()).build(&block_theme)
        }
        (Some(picture), _) => picture(object),
        (None, _) => picture_of(object),
      })
      // Each link in the look its target has; where the editor takes no change, a node a plain press follows.
      .links(self.links())
      // Each block of code as the app's `CodeBlock` draws it, where the app gives one.
      .blocks(self.code_runs())
      // A selected picture is made wider or narrower by the handle on its corner.
      .resizable_objects(self.editable())
      // What is copied keeps its marks and kinds beside its text, and comes back with them.
      .rich_clipboard(true)
      .controller(kept.controller.input.clone())
      // A press on the box of a checklist's item checks it, where the editor takes changes.
      .checks_on_press(self.editable())
      // Read, a `<details>` block is folded until it is opened; edited, it is shown open.
      .folds_details(!self.editable())
      .keep_selection(self.keep_selection)
      .highlights(self.highlights.clone())
      .multiline()
      .rows(self.min_rows, self.max_rows)
      .part(&part)
      .describe("a11y_multiline", "true");
    let input = input.text_marks(self.text_marks());
    let mut input = text_box::text_box(input, &self.boxed, Vec::new());
    if let Some(placeholder) = &self.placeholder {
      input = input.placeholder(placeholder);
    }
    if let Some(placeholder) = &self.block_placeholder {
      input = input.block_placeholder(placeholder.clone());
    }
    if let Some(id) = self.sub_id("content") {
      input = input.id(id);
    }
    input = input.anchor_at(kept.link_anchor.clone(), start);
    let changed = {
      let (held, last, handlers) = (self.held.clone(), kept.last.clone(), self.on_change.clone());
      let controller = kept.controller.clone();
      move |change: &StyledChange| {
        let document = change.to_rich_text();
        *last.lock() = Some(document.clone());
        if let Held::Bound(signal) = &held
          && signal.with_untracked(|held| *held != document)
        {
          signal.set(document.clone());
        }
        for handler in &handlers {
          handler(&document);
        }
        controller.redraw();
      }
    };
    let clicked = self.on_link_click.clone();
    let (moved, pressed) = (kept.controller.clone(), kept.controller.clone());
    let keys = self.keys();
    let input = input
      .on_styled_change(changed)
      .on_link_click(move |link: &LinkClick| {
        for handler in &clicked {
          handler(&link.target);
        }
      })
      .on_key_down(move |event: KeyboardEvent| keys(&event))
      // The bar shows what the selection is: it is drawn again once a key or the pointer has moved the caret.
      .on_key_up(move |event: KeyboardEvent| {
        if event.focus_within {
          moved.redraw();
        }
      })
      .on_mouse_up(move |_: MouseEvent| pressed.redraw())
      .on_paste(self.paste_wiki_links())
      .on_paste(self.paste_pictures());
    if self.on_caret.is_empty() {
      return input;
    }
    let told = self.on_caret.clone();
    input.on_caret(move |caret: &crate::components::CaretInfo| {
      for handler in &told {
        handler(caret);
      }
    })
  }

  /// What a paste of Markdown with wiki links in it does where the editor has them on: the document it says, read
  /// with them, in place of the selection. Anything else is left to the text, and a line of code takes it as text.
  fn paste_wiki_links(&self) -> impl Fn(PasteEvent) + Send + Sync + 'static {
    let (title, input, editable) = (
      self.wiki_links.clone(),
      self.kept.controller.input.clone(),
      self.editable(),
    );
    move |event: PasteEvent| {
      let Some(title) = &title else {
        return;
      };
      if !editable || event.default_prevented() {
        return;
      }
      let Some(source) = event.markdown().or(event.text()).filter(|source| source.contains("[[")) else {
        return;
      };
      let in_code = input
        .selected_paragraphs()
        .ok()
        .flatten()
        .is_some_and(|kinds| kinds.first().is_some_and(|kind| kind.is_verbatim()));
      if in_code {
        return;
      }
      let document = RichText::from_markdown_with_wiki_links(source, |target| title(target));
      if document.has_wiki_links() && input.replace_selection_rich(&document).unwrap_or(false) {
        event.prevent_default();
      }
    }
  }

  /// What a paste that holds no words does: pixels are given to the app to keep and put in as the picture it
  /// answers with, and files that are pictures are put in by their paths. Anything else is left to the text.
  fn paste_pictures(&self) -> impl Fn(PasteEvent) + Send + Sync + 'static {
    let (keep, editor, editable) = (
      self.on_paste_image.clone(),
      self.kept.controller.clone(),
      self.editable(),
    );
    move |event: PasteEvent| {
      if !editable || event.default_prevented() || event.text().is_some_and(|text| !text.is_empty()) {
        return;
      }
      // Each picture to put in: its source, and what it is called.
      let mut pictures: Vec<(String, String)> = Vec::new();
      match (event.image(), &keep) {
        (Some(image), Some(keep)) => pictures.extend(keep(image).map(|source| (source, String::new()))),
        _ => {
          for path in event.files() {
            let extension = path
              .extension()
              .map(|extension| extension.to_string_lossy().to_lowercase());
            if extension.is_some_and(|extension| {
              crate::files::FileKind::of_extension(&extension) == crate::files::FileKind::Image
            }) {
              let name = path.file_stem().map(|name| name.to_string_lossy().into_owned());
              pictures.push((path.to_string_lossy().into_owned(), name.unwrap_or_default()));
            }
          }
        }
      }
      if pictures.is_empty() {
        return;
      }
      event.prevent_default();
      for (source, label) in pictures {
        editor.insert_picture(&source, &label);
      }
    }
  }

  /// What the keys do in the box, besides what they do in any text: the marks, the kinds of paragraphs, the
  /// link, and the Markdown shortcuts.
  fn keys(&self) -> impl Fn(&KeyboardEvent) + Send + Sync + 'static {
    let kept = self.kept.clone();
    let (editable, shortcuts) = (self.editable(), self.markdown_shortcuts);
    let open_link = self.open_link();
    let choosers: Vec<Option<Run>> = self.offers.iter().map(|offer| self.chooser(offer)).collect();
    let pending = self.pending.as_ref().map(|pending| pending.start);
    move |event: &KeyboardEvent| {
      if !event.focus_within || event.default_prevented() || event.composing || !editable {
        return;
      }
      if offer_key(&kept, event, &choosers, pending) {
        event.prevent_default();
        kept.controller.redraw();
        return;
      }
      let editor = &kept.controller;
      let command = if cfg!(target_vendor = "apple") {
        event.meta
      } else {
        event.ctrl
      };
      let handled = if command {
        command_key(editor, event, &open_link)
      } else if event.alt || event.meta || event.ctrl {
        false
      } else {
        match event.key.as_str() {
          "Enter" if !event.shift => enter_key(&kept, shortcuts),
          "Enter" => line_break_key(editor),
          "Tab" => tab_key(editor, event.shift),
          "Backspace" => backspace_key(editor),
          " " if shortcuts => block_shortcut(&kept),
          "*" | "_" | "`" | "~" if shortcuts => mark_shortcut(&kept, &event.key),
          "]" if shortcuts => footnote_shortcut(&kept),
          _ => false,
        }
      };
      if handled {
        event.prevent_default();
        editor.redraw();
      }
    }
  }

  /// What choosing `offer` does: its link in place of the trigger and what was typed after it, as one step of the
  /// undo, the list closed and the focus left in the text. None for an offer that cannot be chosen.
  fn chooser(&self, offer: &LinkOffer) -> Option<Run> {
    if offer.is_disabled() {
      return None;
    }
    let pending = self.pending.as_ref()?;
    let wiki = self
      .link_triggers
      .get(pending.trigger)
      .is_some_and(LinkTrigger::is_wiki);
    let (start, link, kept) = (pending.start, offer.link(wiki), self.kept.clone());
    Some(Arc::new(move || {
      let input = &kept.controller.input;
      let Ok(selection) = input.selection() else {
        return;
      };
      let chosen = input.select(start, selection.caret.max(start)).is_ok()
        && input.replace_selection_styled(&link).unwrap_or(false);
      if chosen {
        *kept.offers.lock() = Offering::default();
      }
      kept.refocus.store(true, Ordering::Relaxed);
      kept.controller.redraw();
    }))
  }

  /// One offer of a link trigger's list: its icon, its label and its description, in a row a click chooses by and
  /// that keeps the focus in the text. One that cannot be chosen is dimmed, and neither a click nor the pointer
  /// coming onto it does anything.
  pub fn offer(&self, index: usize, offer: &LinkOffer) -> Element {
    let disabled = offer.is_disabled();
    let active = index == self.active_offer && !disabled;
    let case = self
      .boxed
      .case(Vec::new())
      .state(RichTextEditorState::Highlighted, active)
      .state(RichTextEditorState::Unavailable, disabled);
    // An offer the app gave an id names its parts after it, one it gave a key after the editor's id and the key.
    let recipe = self
      .theme()
      .resolve::<RichTextEditor>(&case, Some(&self.rules))
      .owned_like(&self.recipe);
    let recipe = match (offer.row_id(), offer.row_key()) {
      (None, Some(key)) => recipe.keyed_item(key, RichTextEditorPart::Offer),
      (id, _) => recipe.item(id, RichTextEditorPart::Offer),
    };
    let part = recipe
      .part(RichTextEditorPart::Offer)
      .forced(self.forced.filter(|_| active));
    let mut row = Row::new()
      .align_items(Alignment::Center)
      .focusable(false)
      .describe("a11y_role", "option")
      .describe("a11y_name", offer.label())
      .describe("a11y_selected", if active { "true" } else { "false" })
      .part(&part);
    if disabled {
      // The engine passes a disabled row by: no press reaches it, and the pointer does not light it.
      row = row.disabled(true);
    }
    if let Some(id) = offer.row_id() {
      row = row.id(id.clone());
    }
    if let Some(key) = offer.row_key() {
      row = row.key(key.clone());
    }
    if let Some(name) = offer.icon_name() {
      let icon = recipe.part(RichTextEditorPart::OfferIcon);
      let side = icon.rest().width.unwrap_or(Length::Icon(IconSize::Md));
      row = row.child(
        Row::new()
          .part(&icon)
          .child(Icon::new(name.clone()).size(side).build(self.theme())),
      );
    }
    let label = recipe.part(RichTextEditorPart::OfferLabel);
    let mut words = Column::new()
      .flex(1.0)
      .min_width(0.0)
      .align_items(Alignment::Stretch)
      .child(
        label
          .text(offer.label())
          .nowrap()
          .text_overflow(crate::node::node_kind::TextOverflow::Elipsis)
          .part(&label),
      );
    if let Some(description) = offer.description_text() {
      let line = recipe.part(RichTextEditorPart::OfferDescription);
      words = words.child(
        line
          .text(description)
          .nowrap()
          .text_overflow(crate::node::node_kind::TextOverflow::Elipsis)
          .part(&line),
      );
    }
    row = row.child(words);
    if let Some(choose) = self.chooser(offer) {
      row = row.on_click(move |_| choose());
    }
    if disabled {
      return row.into();
    }
    let kept = self.kept.clone();
    row
      .on_mouse_enter(move || {
        let mut held = kept.offers.lock();
        if held.active != index {
          held.active = index;
          drop(held);
          kept.controller.redraw();
        }
      })
      .into()
  }

  /// The list of a link trigger, hung under the trigger: a panel in the style of its part, open while there are
  /// offers. It takes no focus: the keys stay in the text.
  pub fn offer_panel(&self) -> Element {
    let mut panel = Column::new()
      .align_items(Alignment::Stretch)
      .part(&self.part(RichTextEditorPart::OfferPanel))
      .describe("a11y_role", "listbox");
    for (index, offer) in self.offers.iter().enumerate() {
      panel = panel.child(self.offer(index, offer));
    }
    Popup::new(self.kept.link_anchor.clone(), panel)
      .open_when(!self.offers.is_empty())
      .placement(Placement::BottomStart)
      .offset(0.0, 4.0)
      .takes_focus(false)
      .dismiss_on_outside_click(false)
      .dismiss_on_escape(false)
      .switch_on_anchor_press(false)
      .into()
  }

  /// The panel a link's target is typed in, hung from the start of the selection: Enter and its button give
  /// the selection the link, and a link the selection has can be taken away.
  pub fn link_panel(&self) -> Element {
    let kept = self.kept.clone();
    let close = {
      let kept = kept.clone();
      move || {
        kept.link_open.set(false);
        kept.refocus.store(true, Ordering::Relaxed);
        kept.controller.redraw();
      }
    };
    let apply: Run = {
      let (kept, close) = (kept.clone(), close.clone());
      Arc::new(move || {
        let target = kept.link_target.get_untracked();
        let target = target.trim();
        kept
          .controller
          .set_link(if target.is_empty() { None } else { Some(target) });
        close();
      })
    };
    let remove: Run = {
      let (kept, close) = (kept.clone(), close.clone());
      Arc::new(move || {
        kept.controller.set_link(None);
        close();
      })
    };
    let mut field = Input::new(kept.link_target.clone())
      .size(InputSize::Sm)
      .full_width(true)
      .placeholder(&self.words.link_placeholder)
      .label(&self.words.link_placeholder);
    if let Some(id) = self.sub_id("link-field") {
      field = field.id(id);
    }
    let view = field.view(self.theme());
    let on_enter = apply.clone();
    let control = view
      .control()
      .ref_element(kept.link_field.clone())
      .on_key_down(move |event: KeyboardEvent| {
        if event.focus_within && event.key == "Enter" && !event.composing && !(event.ctrl || event.alt || event.meta) {
          event.prevent_default();
          on_enter();
        }
      });
    let mut row = Row::new()
      .align_items(Alignment::Center)
      .spacing(6.0)
      .child(
        Row::new()
          .flex(1.0)
          .min_width(0.0)
          .align_items(Alignment::Stretch)
          .child(view.render_with_end(control, None)),
      )
      .child({
        let apply = apply.clone();
        Button::new(&self.words.apply)
          .size(ButtonSize::Sm)
          .rules(&self.recipe.lend("apply"))
          .on_click(move |_| apply())
          .build(self.theme())
      });
    if self.format.marks.has_link {
      row = row.child(
        Button::new(&self.words.remove_link)
          .variant(ButtonVariant::Ghost)
          .rules(&self.recipe.lend("remove_link"))
          .size(ButtonSize::Sm)
          .on_click(move |_| remove())
          .build(self.theme()),
      );
    }
    let dismissed = close.clone();
    Popover::new(kept.link_open.clone(), kept.link_anchor.clone())
      .label(&self.words.link)
      .placement(Placement::BottomStart)
      .rules(&self.recipe.rules_for(RichTextEditorPart::LinkPanel, PopoverPart::Panel))
      .on_dismiss(move || dismissed())
      .child(row)
      .build(self.theme())
  }

  /// The row under the box: that Markdown shortcuts are on, where they are, and the count of the words.
  pub fn footer(&self) -> Row {
    let part = self.part(RichTextEditorPart::Footer);
    let text = self.part(RichTextEditorPart::FooterText);
    let line = |words: &str| {
      Row::new().flex_shrink(1.0).min_width(0.0).child(
        text
          .text(words)
          .nowrap()
          .text_overflow(crate::node::node_kind::TextOverflow::Elipsis)
          .part(&text),
      )
    };
    let mut row = Row::new()
      .part(&part)
      .align_items(Alignment::Center)
      .justify(Justify::SpaceBetween);
    row = row.child(if self.markdown_shortcuts {
      line(&self.words.shortcuts)
    } else {
      Row::new()
    });
    let mut count = Row::new()
      .describe("a11y_live", "polite")
      .child(text.text(&(self.words.count)(self.word_count)).nowrap().part(&text));
    if let Some(id) = self.sub_id("count") {
      count = count.id(id);
    }
    row.child(count)
  }

  /// The editor's box, with nothing in it yet: a group to what reads the tree, called by its label.
  pub fn root(&self) -> Column {
    let mut root = Column::new()
      .align_items(Alignment::Stretch)
      .part(&self.part(RichTextEditorPart::Root))
      .describe("a11y_role", "group");
    if let Some(label) = self.boxed.label.as_ref().or(self.words.label.as_ref()) {
      root = root.describe("a11y_name", label.clone());
    }
    // In a form the editor's value is the document as Markdown, under its name.
    #[cfg(feature = "form")]
    if let Some(name) = &self.name {
      let kept = &self.kept;
      let document = RichText::new(
        kept.text.get_untracked(),
        kept.spans.get_untracked(),
        kept.kinds.get_untracked(),
      );
      root = root
        .name(name.clone())
        .form_value(Some(Arc::from(document.to_markdown())));
    }
    if let Some(id) = &self.id {
      root = root.id(id.clone());
    }
    if let Some(key) = &self.key {
      root = root.key(key.clone());
    }
    root
  }

  /// How the default renderer builds an editor: the bar of tools, the box that is typed in, the footer, and
  /// the panel of a link, which is a layer of its own.
  pub fn render(mut self) -> Element {
    let mut root = self.root();
    if let Some(toolbar) = self.toolbar.take() {
      root = root.child(toolbar);
    }
    // Read, the document is in the box in place of the text that is typed in.
    if let Some(reading) = self.reading.take() {
      root = root.child(self.read_box(reading.document));
      if self.has_footer {
        root = root.child(self.footer());
      }
      return match reading.tooltips {
        Some(tooltips) => root.child(tooltips).into(),
        None => root.into(),
      };
    }
    root = root.child(self.content());
    if self.has_footer {
      root = root.child(self.footer());
    }
    if let Some(tooltips) = self.link_tooltips() {
      root = root.child(tooltips);
    }
    root.child(self.link_panel()).child(self.offer_panel()).into()
  }
}

/// A part's fill as the color of a fill behind text.
fn fill_of(fill: &Option<crate::node::BackgroundColor>) -> Option<TextColor> {
  match fill {
    Some(crate::node::BackgroundColor::Palette(role)) => Some(TextColor::Palette(role.clone())),
    Some(crate::node::BackgroundColor::Color(color)) => Some(TextColor::Color(*color)),
    _ => None,
  }
}

/// The radius of a part's corners, in logical pixels: its top left one's.
fn corner_of(theme: &Theme, part: &PartStyle) -> f32 {
  part
    .radius
    .as_ref()
    .map_or(0.0, |radius| radius.resolve(&theme.radii()).top_left)
}

/// The width and the color of a part's edge: no width where it has none.
fn edge_of(theme: &Theme, part: &PartStyle) -> (f32, TextColor) {
  match &part.border {
    Some(border) => (
      border.width.resolve(&theme.border_sizes()),
      fill_of(&Some(border.color.clone())).unwrap_or(TextColor::Palette(PaletteColor::Border)),
    ),
    None => (0.0, TextColor::Palette(PaletteColor::Border)),
  }
}

/// A key while the list of a link trigger is open: Up and Down move the offer Enter and Tab choose, and Escape puts
/// the list away. Whether the key was the list's.
fn offer_key(kept: &Kept, event: &KeyboardEvent, choosers: &[Option<Run>], pending: Option<usize>) -> bool {
  let choosable: Vec<bool> = choosers.iter().map(Option::is_some).collect();
  if event.ctrl || event.alt || event.meta || !choosable.contains(&true) {
    return false;
  }
  let last = choosers.len() - 1;
  let mut held = kept.offers.lock();
  match event.key.as_str() {
    "ArrowDown" if !event.shift => held.active = step_offer(&choosable, held.active.min(last), true),
    "ArrowUp" if !event.shift => held.active = step_offer(&choosable, held.active.min(last), false),
    "Enter" | "Tab" if !event.shift => {
      let chosen = choosers[held.active.min(last)].clone();
      drop(held);
      if let Some(chosen) = chosen {
        chosen();
      }
    }
    "Escape" => held.dismissed = pending,
    _ => return false,
  }
  true
}

/// A key with Ctrl (Cmd on a Mac): the marks, the link, the kinds of paragraphs.
fn command_key(editor: &RichTextController, event: &KeyboardEvent, open_link: &Run) -> bool {
  let key = event.key.to_ascii_lowercase();
  let digit = event
    .code
    .strip_prefix("Digit")
    .and_then(|digit| digit.parse::<u8>().ok());
  match (key.as_str(), event.shift, event.alt) {
    ("b", false, false) => {
      editor.toggle_mark(TextMark::Bold);
    }
    ("i", false, false) => {
      editor.toggle_mark(TextMark::Italic);
    }
    ("u", false, false) => {
      editor.toggle_mark(TextMark::Underline);
    }
    ("e", false, false) => {
      editor.toggle_mark(TextMark::Code);
    }
    ("x", true, false) => {
      editor.toggle_mark(TextMark::Strikethrough);
    }
    ("k", false, false) => open_link(),
    // In an item of a checklist, Ctrl+Enter checks it or unchecks it; anywhere else it is the text's own.
    ("enter", false, false) => {
      if !editor.toggle_checks() {
        return false;
      }
    }
    (_, false, true) if digit.is_some_and(|digit| digit <= 3) => {
      {
        editor.set_paragraphs(style_kind(digit.unwrap_or(0)));
      };
    }
    (_, true, false) if digit == Some(7) => {
      editor.toggle_paragraphs(ParagraphKind::ordered());
    }
    (_, true, false) if digit == Some(8) => {
      editor.toggle_paragraphs(ParagraphKind::bullet());
    }
    (_, true, false) if digit == Some(9) => {
      editor.toggle_paragraphs(ParagraphKind::Quote);
    }
    _ => return false,
  }
  true
}

/// What the blocks of code of a text are drawn from, as `CodeBlock` draws them: see [`code_block_runs`].
pub(crate) struct CodeRuns<'a> {
  pub(crate) theme: &'a Theme,
  pub(crate) text: &'a str,
  pub(crate) kinds: &'a [ParagraphKind],
  /// What gives each block what a `CodeBlock` has.
  pub(crate) blocks: Option<&'a crate::components::MarkdownCodeBlocks>,
  /// What was tokenized of each block's lines, kept over the renders.
  pub(crate) lines: &'a Mutex<Vec<Arc<std::sync::Mutex<crate::code::LineCache>>>>,
  /// Whether each block is folded, as the person left it.
  pub(crate) folds: &'a Mutex<Vec<Option<Signal<bool>>>>,
  /// What the keys of the blocks' pieces start with.
  pub(crate) id: Option<&'a str>,
  /// Whether a fold hides lines: where the text is read, never where it is edited.
  pub(crate) folds_shown: bool,
}

/// The blocks of code of a text, and of math, each as a `CodeBlock` draws it: the look of the run from the block,
/// the block's bar over it and the button of its fold under it, each a piece of the block mounted by itself, the
/// lines past a fold hidden, and the colors of the code's tokens.
pub(crate) fn code_block_runs(of: &CodeRuns<'_>) -> Vec<BuiltBlock> {
  let (theme, text, kinds, blocks) = (of.theme, of.text, of.kinds, of.blocks);
  let ranges = crate::components::styled_text::paragraph_ranges(&text);
  let kind_at = |index: usize| kinds.get(index).copied().unwrap_or_default();
  let mut runs = Vec::new();
  let mut first = 0;
  while first < ranges.len() {
    let kind = kind_at(first);
    if !kind.is_code() && !kind.is_math() {
      first += 1;
      continue;
    }
    // The run: the lines of code that follow one another in one language, in the same blocks.
    let mut end = first + 1;
    while end < ranges.len() && kind_at(end) == kind {
      end += 1;
    }
    let ordinal = runs.len();
    let code = &text[ranges[first].start..ranges[end - 1].end];
    // A block of math is a block of code named `math`, as a document draws it.
    let language = if kind.is_math() { Some("math") } else { kind.language() };
    let mut block = CodeBlock::new(code);
    if let Some(language) = language {
      block = block.language(language);
    }
    if let Some(blocks) = blocks {
      block = blocks(block, &MarkdownCode { code, language });
    }
    // What was tokenized of the run's lines is kept: a keystroke tokenizes again from the line it changed.
    let lines = {
      let mut kept = of.lines.lock();
      if kept.len() <= ordinal {
        kept.resize_with(ordinal + 1, Arc::default);
      }
      kept[ordinal].clone()
    };
    block = block.kept_lines(lines);
    // Folded as the app holds it, or as the person left it here.
    if !block.holds_fold() {
      let folded = {
        let mut folds = of.folds.lock();
        if folds.len() <= ordinal {
          folds.resize(ordinal + 1, None);
        }
        folds[ordinal]
          .get_or_insert_with(|| Signal::new(!block.starts_unfolded()))
          .clone()
      };
      block = block.folded(folded);
    }
    let look = block.look(theme);
    // A fold hides lines that are read, never lines that are edited.
    let fold = look.fold.filter(|_| of.folds_shown);
    let (radius, (edge_width, edge)) = (corner_of(theme, &look.root), edge_of(theme, &look.root));
    let mut style = ParagraphStyle::new()
      .font_family(look.text.font_family.clone())
      .font_size(look.text.font_size)
      .weight(look.text.weight)
      .line_height(look.text.line_height)
      .color(look.text.color)
      .indent(look.padding.0)
      .padding_y(look.padding.2, look.padding.3)
      .joined(true);
    if let Some(fill) = fill_of(&look.root.background) {
      style = style.background(fill, radius);
    }
    if edge_width > 0.0 {
      style = style.edge(edge_width, edge);
    }
    // A piece of the block over the run or under it, cut by the corners of the block's frame at that end.
    let piece = |piece: CodePiece, name: &str, corners: [f32; 4]| {
      let mut held = Column::new().align_items(Alignment::Stretch).clip();
      held.update_node(|node| {
        node
          .border_radius
          .set(Some(crate::node::border::ThemedBorderRadius::new(
            corners[0], corners[1], corners[2], corners[3],
          )));
      });
      let key = match of.id {
        Some(id) => format!("{id}-code-{name}-{ordinal}"),
        None => format!("code-{name}-{ordinal}"),
      };
      Element::from(held.child(block.clone().piece(piece, key)))
    };
    let header = look
      .header
      .map(|height| (height, piece(CodePiece::Bar, "bar", [radius, radius, 0.0, 0.0])));
    let footer = fold.map(|(_, _, height)| (height, piece(CodePiece::Fold, "fold", [0.0, 0.0, radius, radius])));
    runs.push((
      InputBlock {
        paragraphs: first..end,
        style,
        header: header.as_ref().map(|(height, _)| (*height, 0)),
        footer: footer.as_ref().map(|(height, _)| (*height, 0)),
        shown: fold.filter(|(_, folded, _)| *folded).map(|(lines, ..)| lines),
        tokens: look.tokens.into(),
        len: code.len(),
      },
      header.map(|(_, element)| element),
      footer.map(|(_, element)| element),
    ));
    first = end;
  }
  runs
}

/// The paragraph the caret is in where nothing is selected: its kind, where its text is, and the caret.
fn caret_paragraph(input: &TextInputController) -> Option<(ParagraphKind, std::ops::Range<usize>, usize)> {
  let selection = input.selection().ok()?;
  if !selection.range().is_empty() {
    return None;
  }
  let (kind, range) = input.caret_paragraph().ok()??;
  Some((kind, range, selection.caret))
}

/// Enter: in an empty item or quote it ends the list, at the end of a heading it starts a paragraph, and after
/// three backticks it starts a block of code. Anywhere else it is the text input's own.
fn enter_key(kept: &Kept, shortcuts: bool) -> bool {
  let input = &kept.controller.input;
  // In a cell of a table Enter goes to the cell under, and from the last row out of the table.
  if input.step_in_table(TableStep::Down).unwrap_or(false) {
    return true;
  }
  // A picture selected alone is not what Enter takes the place of: the paragraph starts after it.
  if let Ok(selection) = input.selection() {
    let range = selection.range();
    let pictured = kept
      .objects
      .with_untracked(|objects| objects.iter().any(|object| object.range() == range));
    if pictured {
      let _ = input.select(range.end, range.end);
    }
  }
  let Some((kind, range, caret)) = caret_paragraph(input) else {
    return false;
  };
  // What the paragraph is in the blocks it stands in: the keys are the same in a quote as out of one.
  match kind.leaf() {
    // An empty item of a list in a list goes out to the list it is in.
    leaf if leaf.is_item() && leaf.depth() > 0 && range.is_empty() => input.indent_items(false).unwrap_or(false),
    // An empty item ends its list, and an empty paragraph of a quote, of a note, of what a `<details>` block or
    // an item holds leaves it: the innermost of the blocks it stands in.
    leaf if range.is_empty() && (leaf.is_item() || leaf == ParagraphKind::Body && kind != ParagraphKind::Body) => {
      input.set_paragraphs(kind.outer()).unwrap_or(false)
    }
    // After a line break, Enter starts a paragraph of what the line goes on: the next item of a list.
    ParagraphKind::Line { .. } => {
      let owner = kept.kinds.with_untracked(|kinds| {
        let at = kept
          .text
          .with_untracked(|text| text[..range.start].matches('\n').count());
        kinds[..at.min(kinds.len())]
          .iter()
          .rev()
          .find(|kind| !kind.is_line())
          .copied()
          .unwrap_or_default()
      });
      input.replace_selection("\n").unwrap_or(false) && {
        let _ = input.set_paragraphs(match owner.leaf() {
          ParagraphKind::Checklist { depth, .. } => owner.with_leaf(ParagraphKind::Checklist { checked: false, depth }),
          ParagraphKind::Heading(_) | ParagraphKind::Divider => owner.with_leaf(ParagraphKind::Body),
          _ => owner,
        });
        true
      }
    }
    ParagraphKind::Heading(_) if caret == range.end && !range.is_empty() => {
      input.replace_selection("\n").unwrap_or(false) && {
        let _ = input.set_paragraphs(kind.with_leaf(ParagraphKind::Body));
        true
      }
    }
    // Three hyphens alone in a paragraph are a divider, with a paragraph after it.
    ParagraphKind::Body if shortcuts && kept.text.with_untracked(|text| text.get(range.clone()) == Some("---")) => {
      input.select(range.start, range.end).is_ok()
        && input.replace_selection("").unwrap_or(false)
        && input.insert_divider().unwrap_or(false)
    }
    // Three backticks and a language's name, or none, and Enter: a block of code in it.
    ParagraphKind::Body if shortcuts => match fence(kept, &range) {
      Some(language) => {
        input.select(range.start, range.end).is_ok() && input.replace_selection("").unwrap_or(false) && {
          let _ = input.set_paragraphs(kind.with_leaf(ParagraphKind::code(Some(&language))));
          true
        }
      }
      None => false,
    },
    _ => false,
  }
}

/// The language a paragraph that is three backticks and a name, or none, opens a block of code in: `rust` of
/// `` ```rust ``, empty for three backticks alone.
fn fence(kept: &Kept, range: &std::ops::Range<usize>) -> Option<String> {
  kept.text.with_untracked(|text| {
    text
      .get(range.clone())
      .and_then(|line| line.strip_prefix("```"))
      .filter(|name| !name.contains(char::is_whitespace) && !name.contains('`'))
      .map(str::to_owned)
  })
}

/// Backspace at the start of an item of a list in a list takes it out to the list it is in, and at the start of
/// anything else but a paragraph of body text or a line after a line break (which it joins to its paragraph) takes
/// it out of the innermost of what it is in ([`ParagraphKind::outer`]): an item, a heading, a line of code is body
/// text where it stands, and body text in a quote stands out of the quote.
fn backspace_key(editor: &RichTextController) -> bool {
  match caret_paragraph(&editor.input) {
    Some((kind, range, caret)) if kind.is_item() && kind.depth() > 0 && caret == range.start => {
      editor.input.indent_items(false).unwrap_or(false)
    }
    Some((kind, range, caret)) if kind != ParagraphKind::Body && !kind.is_line() && caret == range.start => {
      editor.input.set_paragraphs(kind.outer()).unwrap_or(false)
    }
    _ => false,
  }
}

/// Tab in an item of a list moves the items the selection touches one list in, and Shift+Tab one list out.
/// Anywhere else Tab moves the focus, as it does in any field.
fn tab_key(editor: &RichTextController, out: bool) -> bool {
  // In a cell of a table Tab goes to the next cell and Shift+Tab to the one before.
  let step = if out { TableStep::Previous } else { TableStep::Next };
  if editor.input.step_in_table(step).unwrap_or(false) {
    return true;
  }
  let touches_item = editor
    .input
    .selected_paragraphs()
    .ok()
    .flatten()
    .is_some_and(|kinds| kinds.iter().any(|kind| kind.is_item()));
  touches_item && {
    // An item that cannot go further still keeps the key, which would move the focus out of the list.
    let _ = editor.input.indent_items(!out);
    true
  }
}

/// Shift+Enter: a line break in the paragraph, which goes on in a line of its own ([`ParagraphKind::Line`]). In a
/// block of code, a heading or a divider it is the text input's own.
fn line_break_key(editor: &RichTextController) -> bool {
  let Ok(Some((kind, _))) = editor.input.caret_paragraph() else {
    return false;
  };
  // A cell is one line: the key is taken and breaks none.
  if kind.is_cell() {
    return true;
  }
  if kind.is_verbatim() || matches!(kind.leaf(), ParagraphKind::Heading(_) | ParagraphKind::Divider) {
    return false;
  }
  editor.input.replace_selection("\n").unwrap_or(false) && {
    let _ = editor.input.set_paragraphs(ParagraphKind::line());
    true
  }
}

/// What a paragraph that starts with `prefix` and a space is made.
fn block_of(prefix: &str) -> Option<ParagraphKind> {
  let number = prefix.strip_suffix(['.', ')']);
  match prefix {
    "#" => Some(ParagraphKind::Heading(1)),
    "##" => Some(ParagraphKind::Heading(2)),
    "###" => Some(ParagraphKind::Heading(3)),
    "-" | "*" | "+" => Some(ParagraphKind::bullet()),
    ">" => Some(ParagraphKind::Quote),
    "```" => Some(ParagraphKind::Code { language: None }),
    "[]" | "[ ]" => Some(ParagraphKind::checklist(false)),
    "[x]" | "[X]" => Some(ParagraphKind::checklist(true)),
    // The summary of a `<details>` block: Enter in it starts what the block holds.
    "<details>" => Some(ParagraphKind::Summary { open: false }),
    // `[^1]:` is the footnote 1.
    _ if prefix.starts_with("[^") && prefix.ends_with("]:") => {
      Some(ParagraphKind::footnote(&prefix[2..prefix.len() - 2])).filter(|kind| *kind != ParagraphKind::Body)
    }
    // A list counted from the number typed: `5. ` starts one at 5.
    _ if number
      .is_some_and(|digits| !digits.is_empty() && digits.len() <= 3 && digits.bytes().all(|b| b.is_ascii_digit())) =>
    {
      Some(ParagraphKind::Ordered {
        depth: 0,
        start: number.and_then(|digits| digits.parse().ok()).unwrap_or(1),
      })
    }
    _ => None,
  }
}

/// A space after `#`, `-`, `1.`, `>`, `[ ]` at the start of a paragraph of body text: the mark is taken away and
/// the paragraph is what it said. `[ ]` and `[x]` at the start of an item make it one of a checklist, as `- [ ]`
/// is typed, and `[!NOTE]` (or `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, `[!CAUTION]`) at the start of a quote's
/// paragraph makes it a note, as `> [!NOTE]` is typed.
fn block_shortcut(kept: &Kept) -> bool {
  let input = &kept.controller.input;
  let Some((held, range, caret)) = caret_paragraph(input) else {
    return false;
  };
  let typed = kept
    .text
    .with_untracked(|text| text.get(range.start..caret).map(str::to_owned));
  // What the paragraph is in the blocks it stands in: a mark typed in a quote makes a block of the quote.
  let leaf = held.leaf();
  let mut blocks = held.containers();
  let quoted = leaf == ParagraphKind::Body && blocks.last() == Some(&Container::Quote);
  let note = typed
    .as_deref()
    .filter(|_| quoted)
    .and_then(|typed| typed.strip_prefix("[!")?.strip_suffix(']'))
    .and_then(NoteKind::of_word);
  let made = match note {
    // The quote it is in is the note.
    Some(sort) => {
      blocks.pop();
      blocks.push(Container::Note(sort));
      ParagraphKind::within(&blocks, ParagraphKind::Body)
    }
    None => {
      let Some(kind) = typed.as_deref().and_then(block_of) else {
        return false;
      };
      match (leaf, kind) {
        (ParagraphKind::Body, kind) => held.with_leaf(kind),
        // `[ ]` at the start of an item makes it one of a checklist, as deep as it is.
        (ParagraphKind::Bullet { depth }, ParagraphKind::Checklist { checked, .. }) => {
          held.with_leaf(ParagraphKind::Checklist { checked, depth })
        }
        _ => return false,
      }
    }
  };
  input.select(range.start, caret).is_ok() && input.replace_selection("").unwrap_or(false) && {
    let _ = input.set_paragraphs(made);
    true
  }
}

/// The delimiters a mark is typed between, the longest first: what closes one that `key` is the last character of.
fn mark_delimiters(key: &str) -> &'static [(&'static str, TextMark)] {
  match key {
    "*" => &[("**", TextMark::Bold), ("*", TextMark::Italic)],
    "_" => &[("__", TextMark::Bold), ("_", TextMark::Italic)],
    "`" => &[("`", TextMark::Code)],
    "~" => &[("~~", TextMark::Strikethrough)],
    _ => &[],
  }
}

/// Where the text between a pair of `delimiter` ends at the end of `typed`: the start of the opening one. The
/// text is not empty, has no space at its edges, and has none of the delimiter's character in it.
fn delimited(typed: &str, delimiter: &str) -> Option<usize> {
  let inner = typed.strip_suffix(delimiter)?;
  let open = inner.rfind(delimiter)?;
  let text = &inner[open + delimiter.len()..];
  let mark = delimiter.chars().next()?;
  let clean = !text.is_empty()
    && !text.contains(mark)
    && !text.starts_with(char::is_whitespace)
    && !text.ends_with(char::is_whitespace);
  // A longer run of the character before the opening is another delimiter's: `**bold*` is not italic.
  let alone = !inner[..open].ends_with(mark);
  (clean && alone).then_some(open)
}

/// The bracket that closes `[^label]`: what was typed is where the text refers to the footnote `label`, written
/// to Markdown as it stands and not as the brackets of plain text. What is typed next is plain.
fn footnote_shortcut(kept: &Kept) -> bool {
  let input = &kept.controller.input;
  let Some((kind, range, caret)) = caret_paragraph(input) else {
    return false;
  };
  if kind.is_verbatim() {
    return false;
  }
  let Some(open) = kept.text.with_untracked(|text| {
    let before = text.get(range.start..caret)?;
    let open = before.rfind("[^")?;
    let label = &before[open + 2..];
    let named = !label.is_empty() && !label.contains(|ch: char| ch.is_whitespace() || matches!(ch, '[' | ']' | '^'));
    named.then_some(range.start + open)
  }) else {
    return false;
  };
  let reference = kept.text.with_untracked(|text| format!("{}]", &text[open..caret]));
  let source = crate::components::SpanStyle::new().code_form(crate::components::CodeForm::Source);
  let marked = StyledText::new(reference.clone(), vec![StyledSpan::new(0..reference.len(), source)]);
  if input.select(open, caret).is_err() || !input.replace_selection_styled(&marked).unwrap_or(false) {
    return false;
  }
  let _ = input.set_pending_style(Some(crate::components::SpanStyle::default()));
  true
}

/// The last character of `**bold**`, `*italic*`, `` `code` `` or `~~struck~~`: the delimiters are taken away
/// and what was between them has the mark, as one edit. What is typed next has it no more.
fn mark_shortcut(kept: &Kept, key: &str) -> bool {
  let input = &kept.controller.input;
  let Some((kind, range, caret)) = caret_paragraph(input) else {
    return false;
  };
  if kind.is_verbatim() {
    return false;
  }
  let Some(typed) = kept
    .text
    .with_untracked(|text| text.get(range.start..caret).map(|before| format!("{before}{key}")))
  else {
    return false;
  };
  let Some((delimiter, mark, open)) = mark_delimiters(key)
    .iter()
    .find_map(|(delimiter, mark)| delimited(&typed, delimiter).map(|open| (*delimiter, *mark, open)))
  else {
    return false;
  };
  let start = range.start + open;
  let inner = start + delimiter.len()..caret + key.len() - delimiter.len();
  if input.select(inner.start, inner.end).is_err() {
    return false;
  }
  let Ok(Some(between)) = input.selected_styled_text() else {
    return false;
  };
  let mut spans = Vec::new();
  let mut at = 0;
  let mut after = crate::components::SpanStyle::default();
  for (run, style) in between.runs() {
    after = style.clone().with(mark, false);
    spans.push(StyledSpan::new(at..at + run.len(), style.with(mark, true)));
    at += run.len();
  }
  let marked = StyledText::new(between.text.clone(), spans);
  if input.select(start, caret).is_err() || !input.replace_selection_styled(&marked).unwrap_or(false) {
    return false;
  }
  // The link of what was marked does not go on either: what follows is plain text of the marks before.
  after.link = None;
  after.link_title = None;
  let _ = input.set_pending_style(Some(after));
  true
}

impl crate::ui::Styled for RichTextEditor {
  type Component = Self;

  fn rules(self, rules: &crate::ui::Recipe) -> Self {
    Self::rules(self, rules)
  }

  fn state(self, state: impl Into<crate::ui::Name>, on: bool) -> Self {
    Self::state(self, state, on)
  }
}

impl Themed for RichTextEditor {
  const NAME: &'static str = "rich_text_editor";
  type Renderer = RichTextEditorRenderer;

  fn parts() -> crate::ui::Declared {
    RichTextEditorPart::declared()
  }

  fn states() -> crate::ui::Declared {
    RichTextEditorState::declared()
  }

  /// The design's rich text editor (`pencil/lurq-design-system.pen`, Rich Text Editor): a box 560 wide in the
  /// background's color, with an edge of 1 in the border's color and the large radius. Its bar is 40 high on
  /// the bar's fill over a line of 1, padded 6, its tools 2 apart: each 28 square with the small radius and an
  /// icon of 15, one that is on filled with the background; the style's control is 28 high with the small
  /// radius, padded 10 before its text of 12 and 6 after its chevron of 12. The box is padded 18 across and 16
  /// down, its text the body's 14 on lines of 1.3, its paragraphs 10 apart. A heading of the second level is
  /// 22 semibold (the first 28 bold, the third 18 semibold) on lines of 1.2. An item's text starts 21 in, after
  /// a dot of 5 in the muted foreground and 10 of room; a numbered item's 24 in, 6 after its number; a quote's
  /// 14 in, in the muted foreground, after a bar of 3 in the border's color; a block of code is the mono
  /// family at 13 on the muted fill, 12 in. The footer is 28 high over a line of 1, padded 12, its texts the
  /// mono family at 11 in the muted foreground. Read only, the box is on the muted fill; disabled, the editor
  /// is at half its opacity; a judgment's color is its edge's.
  fn recipe() -> Recipe {
    use PaletteColor::{Background, Foreground, Muted, MutedForeground};
    use RichTextEditorPart::*;
    let edge = |color: PaletteColor| Border::inside(BorderSize::Sm, color);
    let recipe = Recipe::new()
      .base(Root, |s| {
        s.width(560.0)
          .max_width(Length::Fill)
          .background(Background)
          .border(edge(PaletteColor::Border))
          .radius(RadiusSize::Lg)
      })
      .state(RichTextEditorState::FullWidth, Root, |s| s.width(Length::Fill))
      .base(Toolbar, |s| {
        s.height(40.0)
          .padding_x(6.0)
          .padding_y(0.0)
          .gap(2.0)
          .radius(0.0)
          .background(PaletteColor::Bar)
          .underline(edge(PaletteColor::Border))
      })
      .base(Tool, |s| s.square(28.0).padding_x(0.0).radius(RadiusSize::Sm))
      // The board fills a tool that is on with what is picked out, which is the bar's own fill in the dark palette:
      // it is filled with the background, as the style's control beside it is, and edged by a line of the border,
      // which is what shows it on the light palette's white bar (on the dark one the line is the bar's color).
      .base(ToolOn, |s| s.background(Background).border(edge(PaletteColor::Border)))
      .base(ToolIcon, |s| s.square(15.0))
      // As wide as the name of the style it shows, as the board's is.
      .base(Style, |s| {
        s.width(Length::Auto)
          .height(28.0)
          .padding_start(10.0)
          .padding_end(6.0)
          .gap(6.0)
          .radius(RadiusSize::Sm)
          .font_size(12.0)
      })
      .base(StyleChevron, |s| s.square(12.0))
      .base(Content, |s| {
        s.width(Length::Fill)
          .padding_x(18.0)
          .padding_y(16.0)
          .gap(10.0)
          .typography(TypographyStyle::Body)
          // Rows of 18 in type of 14, the caret's height: a line in pixels, whatever the font's own line is.
          .line_height(18.0 / 14.0)
          .foreground(Foreground)
          .cursor(CursorIcon::Text)
      })
      .base(Placeholder, |s| s.foreground(MutedForeground))
      .base(Heading1, |s| {
        s.font_size(28.0).weight(FontWeight::Bold).line_height(34.0 / 28.0)
      })
      .base(Heading2, |s| {
        s.font_size(22.0).weight(FontWeight::SemiBold).line_height(26.0 / 22.0)
      })
      .base(Heading3, |s| {
        s.font_size(18.0).weight(FontWeight::SemiBold).line_height(22.0 / 18.0)
      })
      // The levels a document that is read may have under the third: 16, the text's 14 and 12 in the muted
      // foreground, all at 600.
      .base(Heading4, |s| {
        s.font_size(16.0).weight(FontWeight::SemiBold).line_height(20.0 / 16.0)
      })
      .base(Heading5, |s| {
        s.font_size(14.0).weight(FontWeight::SemiBold).line_height(18.0 / 14.0)
      })
      .base(Heading6, |s| {
        s.font_size(12.0)
          .weight(FontWeight::SemiBold)
          .line_height(16.0 / 12.0)
          .foreground(MutedForeground)
      })
      .base(Bullet, |s| s.padding_start(21.0))
      .base(BulletMark, |s| s.width(5.0).gap(10.0).foreground(MutedForeground))
      .base(Ordered, |s| s.padding_start(24.0))
      .base(OrderedMark, |s| s.gap(6.0).foreground(MutedForeground))
      .base(Quote, |s| s.padding_start(14.0).foreground(MutedForeground))
      .base(QuoteMark, |s| s.width(3.0).foreground(PaletteColor::Border))
      .base(CodeBlock, |s| {
        s.padding_start(12.0)
          .font_family(FontFamily::Mono)
          .font_size(13.0)
          .line_height(21.0 / 13.0)
          .background(Muted)
          .radius(RadiusSize::Sm)
      })
      // The bar over a block of code in a language: 28 high, its name 12 in, in the mono face at 11 in the muted
      // foreground, a line of `Border` under it.
      .base(CodeBar, |s| {
        s.height(28.0)
          .padding_start(12.0)
          .font_family(FontFamily::Mono)
          .font_size(11.0)
          .foreground(MutedForeground)
          .underline(Border::inside(BorderSize::Sm, PaletteColor::Border))
      })
      .base(Checklist, |s| s.padding_start(24.0))
      .base(ChecklistChecked, |s| s.foreground(MutedForeground))
      .base(ChecklistMark, |s| {
        s.width(14.0).gap(10.0).radius(4.0).border(edge(PaletteColor::Border))
      })
      .base(ChecklistMarkChecked, |s| {
        s.background(PaletteColor::Primary)
          .border(edge(PaletteColor::Primary))
          .foreground(PaletteColor::PrimaryForeground)
      })
      .base(Divider, |s| s.height(1.0).background(PaletteColor::Border))
      // A document's table, as `Markdown` draws it: an edge of `Border` with corners of 6, a line between two
      // cells and two rows, the head at 600 on the bar's fill, the cells in the mono face, each padded 12 by 8,
      // and every other row on the muted fill. The sizes of the two are the theme's Markdown's (14 and 13 in a
      // document of 15).
      .base(Table, |s| {
        s.border(edge(PaletteColor::Border)).radius(6.0).min_width(40.0)
      })
      .base(TableHeader, |s| {
        s.padding_x(12.0)
          .padding_y(8.0)
          .weight(FontWeight::SemiBold)
          .background(PaletteColor::Bar)
      })
      .base(TableCell, |s| s.padding_x(12.0).padding_y(8.0).font_family(FontFamily::Mono))
      .base(TableStripe, |s| s.background(Muted))
      // A note, as a callout with a bar draws it: padded 14 by 12 on the muted form of its color, a bar of 3 down
      // its start, its title 14 at 600 with an icon of 16 before it, 8 apart, its text 4 under the title on
      // lines of 1.5, in the size the theme's Markdown gives it (14 in a document of 15).
      .base(Note, |s| {
        s.padding_x(14.0)
          .padding_y(12.0)
          .gap(8.0)
          .line_height(1.5)
          .radius(RadiusSize::Md)
      })
      .base(NoteTitle, |s| {
        s.typography(TypographyStyle::Body)
          .font_size(14.0)
          .weight(FontWeight::SemiBold)
          .gap(4.0)
      })
      .base(NoteMark, |s| s.width(3.0).height(16.0).gap(8.0))
      // A `<details>` block, as `Markdown` draws it: an edge of `Border` with corners of 6, its summary at 500
      // on the bar's fill, padded 12 by 10, a chevron of 16 before it, 8 apart, and what it holds padded 12 on
      // lines of 1.5.
      .base(Details, |s| s.border(edge(PaletteColor::Border)).radius(6.0))
      .base(DetailsSummary, |s| {
        s.padding_x(12.0)
          .padding_y(10.0)
          .weight(FontWeight::Medium)
          .background(PaletteColor::Bar)
      })
      .base(DetailsMark, |s| s.width(16.0).gap(8.0).foreground(Foreground))
      .base(DetailsContent, |s| s.padding_x(12.0).padding_y(12.0).gap(8.0).line_height(1.5))
      // A footnote: its label in the color of a link, 8 before its text, which starts 40 in.
      .base(Footnote, |s| s.padding_start(40.0))
      .base(FootnoteMark, |s| s.gap(8.0).foreground(PaletteColor::Info))
      .base(Footer, |s| {
        s.height(28.0)
          .padding_x(12.0)
          .gap(12.0)
          .top_line(edge(PaletteColor::Border))
      })
      .base(FooterText, |s| {
        s.font_family(FontFamily::Mono)
          .font_size(11.0)
          .foreground(MutedForeground)
      })
      .base(LinkPanel, |s| {
        s.width(340.0).max_width(Length::Fill).padding_x(8.0).padding_y(8.0)
      })
      // The list of a link trigger is a mentions field's: 4 under the trigger, in the popover's color with the
      // large radius, an edge of 1 and the medium shadow, padded 4; its offers at least 36 high, padded 8 with the
      // small radius and 8 between the icon of 16 and the label, the active one filled with the highlight. It is
      // 280 wide, where a mentions field's is 220, for a title and the line under it.
      .base(OfferPanel, |s| {
        s.width(280.0)
          .max_width(Length::Fill)
          .padding_x(4.0)
          .padding_y(4.0)
          .radius(RadiusSize::Lg)
          .background(PaletteColor::Popover)
          .foreground(PaletteColor::PopoverForeground)
          .border(edge(PaletteColor::Border))
          .shadow(ShadowStyle::Md)
      })
      .base(Offer, |s| {
        s.min_height(36.0)
          .padding_x(8.0)
          .padding_y(4.0)
          .gap(8.0)
          .radius(RadiusSize::Sm)
          .cursor(CursorIcon::Pointer)
      })
      .base(OfferIcon, |s| s.square(IconSize::Md).foreground(MutedForeground))
      .base(OfferLabel, |s| s.typography(TypographyStyle::Body).foreground(Foreground))
      .base(OfferDescription, |s| {
        s.typography(TypographyStyle::Caption).foreground(MutedForeground)
      })
      .hovered(Offer, |s| s.background(PaletteColor::Highlight))
      .state(RichTextEditorState::Highlighted, Offer, |s| s.background(PaletteColor::Highlight))
      // An offer that cannot be chosen is dimmed and lit by nothing.
      .state(RichTextEditorState::Unavailable, Offer, |s| {
        s.opacity(OpacityLevel::Disabled).cursor(CursorIcon::Default)
      })
      .state(TextBoxState::ReadOnly, Content, |s| s.background(Muted))
      .state(TextBoxState::Disabled, Root, |s| s.opacity(OpacityLevel::Disabled))
      .state(TextBoxState::Disabled, Content, |s| s.cursor(CursorIcon::Default));
    [Judgment::Invalid, Judgment::Warning, Judgment::Valid]
      .into_iter()
      .fold(recipe, |recipe, judgment| {
        recipe.state(TextBoxState::from(judgment), Root, |s| s.border(edge(judgment.color())))
      })
  }
}
