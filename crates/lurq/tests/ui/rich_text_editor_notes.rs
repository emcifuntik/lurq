//! A note, a `<details>` block and a footnote in a rich text editor: each is text of the editor that is typed in,
//! drawn as a document draws it, and a `<details>` block folds where the editor is read.

use lurq::{
  app::{
    events::MouseButton,
    theme::{PaletteColor, TypographyStyle},
  },
  components::{Column, Markdown, MarkdownProps, NoteKind, ParagraphKind, RichText},
  core::Signal,
  layout::quad::{Quad, QuadContent},
  ui::{RichTextController, RichTextEditor, RichTextEditorPart},
};

use super::stage::Stage;

const CONTENT: &str = "editor-content";
const SUMMARY: ParagraphKind = ParagraphKind::Summary { open: false };

/// An editor of a document in a window of 640 by 480, with the focus in it.
struct Page {
  stage: Stage,
  value: Signal<RichText>,
  editor: RichTextController,
}

impl Page {
  fn new(markdown: &str) -> Self {
    Self::with(markdown, |editor| editor)
  }

  fn with(markdown: &str, adjust: impl Fn(RichTextEditor) -> RichTextEditor + Send + Sync + 'static) -> Self {
    let value = Signal::new(RichText::from_markdown(markdown));
    let editor = RichTextController::new();
    let (held, handle) = (value.clone(), editor.clone());
    let mut stage = Stage::first_frame_in(lurq::app::App::new(), 640.0, 480.0, move |ctx| {
      let editor = RichTextEditor::new(held.clone())
        .id("editor")
        .controller(&handle)
        .toolbar(false)
        .footer(false);
      Column::new().size(640.0, 480.0).child(adjust(editor).mount(ctx)).into()
    });
    stage.pass();
    stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
    stage.pass();
    Self { stage, value, editor }
  }

  fn text(&self) -> String {
    self.value.get().text
  }

  fn markdown(&self) -> String {
    self.value.get().to_markdown()
  }

  fn kinds(&self) -> Vec<ParagraphKind> {
    self.value.get().paragraphs
  }

  fn paragraphs(&self) -> Vec<String> {
    self.text().split('\n').map(str::to_owned).collect()
  }

  fn at(&self, word: &str) -> usize {
    self
      .text()
      .find(word)
      .unwrap_or_else(|| panic!("{word:?} is in the text"))
  }

  /// Puts the caret `into` bytes into `word`.
  fn put(&mut self, word: &str, into: usize) {
    let at = self.at(word) + into;
    assert!(self.editor.select(at, at));
    self.stage.pass();
  }

  fn type_text(&mut self, text: &str) {
    for character in text.chars() {
      let key = character.to_string();
      self.stage.tree.key_down(key.clone(), "Key".into(), false, false, false);
      self.stage.tree.key_up(key, "Key".into(), false, false, false);
    }
    self.stage.pass();
  }

  fn key(&mut self, key: &str) {
    self.stage.key(key);
  }

  /// Where the caret before the byte `at` stands, from the start of the text's box.
  fn point(&mut self, at: usize) -> (f32, f32) {
    let caret = self.editor.input().caret_point(at).unwrap();
    (caret.x, caret.y)
  }

  /// Where the text's box starts in the window: the content's box inside its padding of 18 by 16.
  fn origin(&mut self) -> (f32, f32) {
    let (left, top, ..) = self.stage.bounds(CONTENT);
    (left + 18.0, top + 16.0)
  }

  fn click(&mut self, x: f32, y: f32) {
    self.stage.tree.mouse_move(x, y);
    self
      .stage
      .tree
      .mouse_down_with_meta(x, y, MouseButton::Left, false, false, false, false);
    self
      .stage
      .tree
      .mouse_up_with_meta(x, y, MouseButton::Left, false, false, false, false);
    self.stage.pass();
  }

  /// The rectangles filled with a color of the palette, in the order they are painted.
  fn filled(&self, color: PaletteColor) -> Vec<Quad> {
    let color = self.stage.app.theme().palette_color(color);
    self
      .stage
      .quads()
      .into_iter()
      .filter(|quad| matches!(&quad.content, QuadContent::Rect { color: fill, .. } if *fill == color))
      .collect()
  }

  /// The box with an edge that starts where the text does: a `<details>` block's.
  fn edged(&mut self) -> Option<Quad> {
    let origin = self.origin();
    self
      .stage
      .quads()
      .into_iter()
      .find(|quad| quad.border.is_some() && near(quad.x, origin.0) && quad.y > origin.1 - 1.0 && quad.width > 400.0)
  }
}

fn near(a: f32, b: f32) -> bool {
  (a - b).abs() < 0.51
}

const NOTED: &str = "Before.\n\n> [!WARNING]\n> Restart both after a change.\n\nAfter.";

#[test]
fn a_note_is_typed_in_on_its_fill_with_a_bar_down_its_start() {
  let mut page = Page::new(NOTED);
  let warning = ParagraphKind::Note(NoteKind::Warning);
  assert_eq!(page.kinds(), [ParagraphKind::Body, warning, ParagraphKind::Body]);
  let origin = page.origin();
  // The fill of the note, across the text's box, in the muted form of a warning's color.
  let fills = page.filled(PaletteColor::WarningMuted);
  let fill = fills.first().expect("the note's fill");
  let (_, _, content, _) = page.stage.bounds(CONTENT);
  assert!(
    near(fill.x, origin.0) && near(fill.width, content - 36.0),
    "{} {}",
    fill.x,
    fill.width
  );
  // The bar down its start, as high as the note, in the color itself.
  let bars = page.filled(PaletteColor::Warning);
  let bar = bars.iter().find(|bar| near(bar.width, 3.0)).expect("the note's bar");
  assert!(
    near(bar.x, origin.0) && near(bar.height, fill.height),
    "{} {}",
    bar.height,
    fill.height
  );
  // Its text stands 14 in, under the room of its title; what follows the note is under its fill.
  let at = page.at("Restart");
  let (x, y) = page.point(at);
  assert!(near(x, 14.0), "{x}");
  assert!(
    origin.1 + y > fill.y + 28.0,
    "the text is under the title: {y} in a fill from {}",
    fill.y
  );
  let after = page.at("After.");
  assert!(origin.1 + page.point(after).1 >= fill.y + fill.height);

  // Typed in, it stays the note; Enter goes on in it, and Enter in an empty paragraph of it ends it.
  page.put("change.", 7);
  page.type_text("!");
  page.key("Enter");
  page.type_text("Then check.");
  assert_eq!(
    page.kinds(),
    [ParagraphKind::Body, warning, warning, ParagraphKind::Body]
  );
  assert_eq!(
    page.markdown(),
    "Before.\n\n> [!WARNING]\n> Restart both after a change.!\n>\n> Then check.\n\nAfter."
  );
  page.key("Enter");
  page.key("Enter");
  page.type_text("Out.");
  assert_eq!(
    page.kinds(),
    [
      ParagraphKind::Body,
      warning,
      warning,
      ParagraphKind::Body,
      ParagraphKind::Body
    ]
  );
  // Backspace at the start of a paragraph of the note takes it out of the note.
  page.put("Then", 0);
  page.key("Backspace");
  assert_eq!(page.kinds()[2], ParagraphKind::Body);
}

#[test]
fn a_note_and_a_footnote_are_typed_as_markdown_writes_them() {
  let mut page = Page::new("");
  page.type_text("> [!tip] Save often.");
  assert_eq!(page.kinds(), [ParagraphKind::Note(NoteKind::Tip)]);
  assert_eq!(page.markdown(), "> [!TIP]\n> Save often.");
  page.key("Enter");
  page.key("Enter");
  page.type_text("Water boils[^1].");
  page.key("Enter");
  page.type_text("[^1]: At sea level.");
  assert_eq!(
    page.kinds(),
    [
      ParagraphKind::Note(NoteKind::Tip),
      ParagraphKind::Body,
      ParagraphKind::footnote("1")
    ]
  );
  assert_eq!(
    page.markdown(),
    "> [!TIP]\n> Save often.\n\nWater boils[^1].\n\n[^1]: At sea level."
  );
  // The footnote's text stands in from its label, and Enter after it starts body text.
  let at = page.at("At sea");
  assert!(near(page.point(at).0, 40.0), "{}", page.point(at).0);
  page.key("Enter");
  page.type_text("x");
  assert_eq!(page.kinds().last(), Some(&ParagraphKind::Body));
}

const DETAILED: &str =
  "Before.\n\n<details>\n<summary>How it works</summary>\n\nFirst, this.\n\nThen that.\n\n</details>\n\nAfter.";

#[test]
fn a_details_block_that_is_edited_is_shown_open_and_its_chevron_turns_the_document() {
  let mut page = Page::new(DETAILED);
  assert_eq!(
    page.kinds(),
    [
      ParagraphKind::Body,
      SUMMARY,
      ParagraphKind::Detail,
      ParagraphKind::Detail,
      ParagraphKind::Body
    ]
  );
  let origin = page.origin();
  let frame = page.edged().expect("the block's edge");
  // The summary stands after its chevron, and what the block holds under it, inside the edge.
  let (summary, first, last, after) = (
    page.at("How it works"),
    page.at("First"),
    page.at("Then that"),
    page.at("After."),
  );
  let (x, y) = page.point(summary);
  assert!(near(x, 36.0), "{x}");
  assert!(origin.1 + y > frame.y);
  let (x, shown) = page.point(first);
  assert!(near(x, 12.0), "{x}");
  assert!(
    shown > y + 20.0,
    "what it holds is under its summary: {shown} after {y}"
  );
  assert!(origin.1 + page.point(last).1 < frame.y + frame.height);
  assert!(origin.1 + page.point(after).1 >= frame.y + frame.height);

  // A press on the chevron turns what the document says of the block, and hides nothing.
  page.click(origin.0 + 12.0 + 8.0, origin.1 + y + 9.0);
  assert_eq!(page.kinds()[1], ParagraphKind::Summary { open: true });
  assert!(page.markdown().contains("<details open>"), "{}", page.markdown());
  assert!(near(page.point(first).1, shown));
  page.stage.shortcut("z");
  assert_eq!(page.markdown(), DETAILED);

  // Enter in the summary starts what the block holds; Enter in an empty paragraph of it ends the block.
  page.put("How it works", 12);
  page.key("Enter");
  page.type_text("New.");
  assert_eq!(page.kinds()[1..3], [SUMMARY, ParagraphKind::Detail]);
  assert_eq!(page.paragraphs()[2], "New.");
  page.put("Then that.", 10);
  page.key("Enter");
  page.key("Enter");
  page.type_text("Out.");
  let kinds = page.kinds();
  assert_eq!(kinds[kinds.len() - 2..], [ParagraphKind::Body, ParagraphKind::Body]);
  assert!(
    page.markdown().ends_with("Then that.\n\n</details>\n\nOut.\n\nAfter."),
    "{}",
    page.markdown()
  );
}

#[test]
fn a_details_block_that_is_read_is_folded_until_a_press_opens_it() {
  let mut page = Page::with(DETAILED, |editor| editor.read_only(true));
  let origin = page.origin();
  let (summary, first, after) = (page.at("How it works"), page.at("First"), page.at("After."));
  let closed = page.edged().expect("the block's edge");
  let (_, y) = page.point(summary);
  // Each press a press of its own, not the second of a double one.
  page.stage.presses_at(std::time::Duration::from_secs(1));
  let folded = page.point(after).1;
  // What it holds takes no room: the paragraph after it stands right under the block.
  assert!(closed.height < 50.0, "the summary alone: {}", closed.height);
  assert!(origin.1 + folded >= closed.y + closed.height && origin.1 + folded < closed.y + closed.height + 20.0);

  page.click(origin.0 + 12.0 + 8.0, origin.1 + y + 9.0);
  let open = page.edged().expect("the block's edge");
  assert!(
    open.height > closed.height + 40.0,
    "{} after {}",
    open.height,
    closed.height
  );
  assert!(page.point(after).1 > folded + 40.0);
  assert!(origin.1 + page.point(first).1 < open.y + open.height);
  // The document is as it was: the press is how this editor shows it.
  assert_eq!(page.markdown(), DETAILED);
  page.stage.presses_at(std::time::Duration::from_secs(3));
  page.click(origin.0 + 12.0 + 8.0, origin.1 + y + 9.0);
  assert!(near(page.point(after).1, folded));

  // An editor that was edited and is read now folds its blocks, and shows them open again when it is edited.
  let reading = Signal::new(false);
  let turned = reading.clone();
  let mut both = Page::with(DETAILED, move |editor| editor.read_only(turned.get()));
  let after = both.at("After.");
  let shown = both.point(after).1;
  reading.set(true);
  both.stage.pass();
  assert!(
    near(both.point(after).1, folded),
    "{} read, {folded} folded",
    both.point(after).1
  );
  reading.set(false);
  both.stage.pass();
  assert!(near(both.point(after).1, shown));

  // One that is open to begin with is shown open.
  let mut open = Page::with(&DETAILED.replace("<details>", "<details open>"), |editor| {
    editor.read_only(true)
  });
  let after = open.at("After.");
  assert!(open.point(after).1 > folded + 40.0);
}

/// How far the paragraph after a block stands under the block's first row in a document and in an editor, both on
/// the lines of the theme's body: from the top of the first row's glyphs to the top of the last row's, as each draws
/// them. A caret's point is not asked: its band is the input's, which in a note is not the paragraph's after it.
fn heights(source: &'static str, last: &str) -> (f32, f32) {
  let app = lurq::app::App::new();
  let line = app.theme().typography_style(TypographyStyle::Body).line_height;
  app
    .theme()
    .patch_recipe::<RichTextEditor>(move |rules| rules.base(RichTextEditorPart::Content, move |s| s.line_height(line)));
  let written = format!("{source}\n\n{last}");
  let value = Signal::new(RichText::from_markdown(&written));
  let editor = RichTextController::new();
  let (held, handle) = (value.clone(), editor.clone());
  let mut stage = Stage::first_frame_in(app, 900.0, 600.0, move |ctx| {
    let body = ctx.theme().typography_style(TypographyStyle::Body);
    Column::new()
      .size(400.0, 600.0)
      .child(
        Column::new()
          .id("document")
          .width(364.0)
          .child(Markdown::mount(ctx, MarkdownProps::styled(written.clone(), body))),
      )
      .child(
        RichTextEditor::new(held.clone())
          .id("editor")
          .controller(&handle)
          .toolbar(false)
          .footer(false)
          .mount(ctx),
      )
      .into()
  });
  stage.pass();
  let (_, editor_top, ..) = stage.bounds("editor");
  let snapshot = crate::support::render_pass_with_app(&mut stage.tree, &mut stage.app);
  // The tops of the first and the last rows of glyphs above `editor_top` (the document) or under it.
  let span = |editor: bool| {
    let mut rows: Vec<(f32, f32)> = Vec::new();
    for glyph in snapshot.glyphs.iter().filter(|glyph| (glyph.y >= editor_top) == editor) {
      let bottom = glyph.y + glyph.height;
      match rows.iter_mut().find(|(row, _)| (row - bottom).abs() < 4.0) {
        Some((_, top)) => *top = top.min(glyph.y),
        None => rows.push((bottom, glyph.y)),
      }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.last().expect("the paragraph after").1 - rows.first().expect("the block's first row").1
  };
  (span(false), span(true))
}

#[test]
fn a_note_and_an_open_details_block_are_as_high_in_the_editor_as_in_the_document() {
  for source in [
    "> [!NOTE]\n> One line of a note.",
    "<details open>\n<summary>Summary</summary>\n\nOne line of it.\n\n</details>",
  ] {
    let (read, written) = heights(source, "After.");
    assert!(
      (read - written).abs() <= 1.5,
      "{read} high as read and {written} as edited: {source:?}"
    );
  }
}
