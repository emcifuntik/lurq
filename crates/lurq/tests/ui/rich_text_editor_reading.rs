//! A rich text editor that takes no change, where it stands in for a `Markdown` document that is read: fills behind
//! ranges of its text, links that a plain press follows and that look as their targets say, and a block of code
//! drawn as a `CodeBlock` draws it.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{
    events::MouseButton,
    theme::{MarkdownInlineStyle, MarkdownLinkState, PaletteColor, ThemePalette},
  },
  components::{Column, Markdown, MarkdownCode, MarkdownLinkPresentation, MarkdownProps, RichText, TextHighlight},
  core::Signal,
  layout::quad::{Quad, QuadContent},
  node::{CursorIcon, TextColor, color::Color},
  ui::{CodeBlock, RichTextController, RichTextEditor},
};

use super::stage::Stage;

const CONTENT: &str = "editor-content";

/// An editor of a document, as `adjust` leaves it, and what it told the app.
struct Reader {
  stage: Stage,
  value: Signal<RichText>,
  editor: RichTextController,
  heard: Arc<Mutex<Vec<String>>>,
}

impl Reader {
  fn new(markdown: &str, adjust: impl Fn(RichTextEditor) -> RichTextEditor + Send + Sync + 'static) -> Self {
    Self::telling(markdown, move |editor, _| adjust(editor))
  }

  /// An editor whose `adjust` is given what the app heard, to push to.
  fn telling(
    markdown: &str,
    adjust: impl Fn(RichTextEditor, Arc<Mutex<Vec<String>>>) -> RichTextEditor + Send + Sync + 'static,
  ) -> Self {
    let value = Signal::new(RichText::from_markdown(markdown));
    let editor = RichTextController::new();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (held, handle, told) = (value.clone(), editor.clone(), heard.clone());
    let mut stage = Stage::first_frame_in(lurq::app::App::new(), 640.0, 480.0, move |ctx| {
      let editor = RichTextEditor::new(held.clone())
        .id("editor")
        .controller(&handle)
        .toolbar(false)
        .footer(false);
      let told = told.clone();
      Column::new()
        .size(640.0, 480.0)
        .on_click({
          let told = told.clone();
          move |_| told.lock().unwrap().push("around".to_owned())
        })
        .child(adjust(editor, told).mount(ctx))
        .into()
    });
    stage.pass();
    Self {
      stage,
      value,
      editor,
      heard,
    }
  }

  fn heard(&self) -> Vec<String> {
    self.heard.lock().unwrap().clone()
  }

  /// Where the caret before the byte `at` of the text stands, from the start of the text's box, and how high it is.
  fn point(&mut self, at: usize) -> (f32, f32, f32) {
    let caret = self.editor.input().caret_point(at).unwrap();
    (caret.x, caret.y, caret.height)
  }

  /// Where the text's box starts in the window: the point [`Self::point`] counts from, found by a fill known to
  /// stand at a caret.
  fn window(&mut self, at: usize, fill: &Quad) -> (f32, f32) {
    let (x, ..) = self.point(at);
    let (left, top, ..) = self.stage.bounds(CONTENT);
    assert!(fill.x - x >= left, "the text starts inside its box");
    (fill.x - x, top)
  }

  /// The middle of the first rectangle filled with `color`: where a highlight over a link puts the link.
  fn middle_of(&self, color: Color) -> (f32, f32) {
    let fills = self.filled(color);
    let fill = fills.first().expect("a fill of the color");
    (fill.x + fill.width / 2.0, fill.y + fill.height / 2.0)
  }

  /// A press and its release at a point, with a button and with Shift or the platform's key held.
  fn press(&mut self, (x, y): (f32, f32), button: MouseButton, shift: bool, command: bool) {
    let (ctrl, meta) = if cfg!(target_vendor = "apple") {
      (false, command)
    } else {
      (command, false)
    };
    self.stage.tree.mouse_move(x, y);
    self
      .stage
      .tree
      .mouse_down_with_meta(x, y, button, shift, ctrl, false, meta);
    self
      .stage
      .tree
      .mouse_up_with_meta(x, y, button, shift, ctrl, false, meta);
    self.stage.pass();
  }

  fn click(&mut self, at: (f32, f32)) {
    self.press(at, MouseButton::Left, false, false);
  }

  /// The caret and the anchor of the selection.
  fn selection(&self) -> (usize, Option<usize>) {
    let selection = self.editor.input().selection().unwrap();
    (selection.caret, selection.anchor)
  }

  /// The color the first glyph of `words` is drawn in, where the text that is drawn says them first: the one it
  /// is laid out in, or the one the state of its link paints over that (a link under the pointer or with the
  /// focus is painted, not laid out). A document that is read shows marks round a link's words that its value
  /// does not have, so the words are found in what is drawn.
  fn ink(&self, words: &str) -> Color {
    self
      .stage
      .quads()
      .into_iter()
      .find_map(|quad| match &quad.content {
        QuadContent::DecoratedInput { layout, ink } => {
          let at = layout.text().find(words)?;
          let painted = ink
            .iter()
            .flat_map(|ink| ink.iter())
            .find(|(range, _)| range.contains(&at))
            .map(|(_, color)| *color);
          painted.or(layout.ink_at(at))
        }
        _ => None,
      })
      .expect("a glyph is drawn for the byte")
  }

  /// The id of what has the focus.
  fn focused_id(&self) -> Option<String> {
    self
      .stage
      .tree
      .focused_element()
      .and_then(|element| element.id().map(str::to_owned))
  }

  /// What has the focus: its tag and its text.
  fn focused(&self) -> Option<(String, String)> {
    self.stage.tree.focused_element().map(|element| {
      (
        element.tag_name().to_owned(),
        element.text_content().unwrap_or_default().to_owned(),
      )
    })
  }

  /// The frame of the block of code: the box of its edge, x, y, width and height.
  fn code_frame(&mut self) -> (f32, f32, f32, f32) {
    code_frame(&mut self.stage, CONTENT)
  }

  /// The rectangles filled with `color`, in the order they are painted.
  fn filled(&self, color: Color) -> Vec<Quad> {
    self
      .stage
      .quads()
      .into_iter()
      .filter(|quad| matches!(&quad.content, QuadContent::Rect { color: fill, .. } if *fill == color))
      .collect()
  }
}

const MARK: Color = Color::new(255, 200, 0, 255);

#[test]
fn a_highlight_is_a_fill_behind_its_words_that_does_not_move_them() {
  let source = "The plan ships in March.\n\nA second paragraph.";
  let mut plain = Reader::new(source, |editor| editor.read_only(true));
  let text = plain.value.get().text;
  let at = text.find("in March").unwrap();
  let range = at..at + "in March".len();
  let (start, end) = (plain.point(range.start), plain.point(range.end));

  let marked = range.clone();
  let mut reader = Reader::new(source, move |editor| {
    editor
      .read_only(true)
      .highlights([TextHighlight::new(marked.clone(), MARK).radius(3.0)])
  });
  assert_eq!(reader.point(range.start), start, "the words stand where they stood");
  assert_eq!(reader.point(range.end), end);
  let fills = reader.filled(MARK);
  assert_eq!(fills.len(), 1, "one fill for a range on one row");
  let fill = &fills[0];
  assert!(
    (fill.width - (end.0 - start.0)).abs() < 1.0,
    "{} wide over words {} wide",
    fill.width,
    end.0 - start.0
  );
  let (left, top) = reader.window(range.start, fill);
  let (.., width, height) = reader.stage.bounds(CONTENT);
  assert!(
    left < 40.0 + reader.stage.bounds(CONTENT).0,
    "by the box's start padding"
  );
  assert!(fill.x + fill.width <= left + width && fill.y >= top && fill.y + fill.height <= top + height);
  // As high as its row: about as high as the caret, and no more than a row's room over its letters higher (the
  // caret is as high as the font's letters, which is the row's height with Segoe UI and less with macOS's font).
  // With Segoe UI the caret stands a part of a pixel over the row (18.62 by a row of 18), so the row may be up to a
  // pixel lower than the caret.
  assert!(
    fill.height >= start.2 - 1.0 && fill.height < start.2 * 1.25,
    "as high as its row: {} by a caret of {}",
    fill.height,
    start.2
  );
  assert!(fill.border_radius.is_some());
  // Under the glyphs: painted before the text.
  let quads = reader.stage.quads();
  let fill_at = quads
    .iter()
    .position(|quad| matches!(&quad.content, QuadContent::Rect { color, .. } if *color == MARK))
    .unwrap();
  let text_at = quads
    .iter()
    .position(|quad| matches!(&quad.content, QuadContent::DecoratedInput { .. }))
    .unwrap();
  assert!(fill_at < text_at, "the fill is under the glyphs");
}

#[test]
fn a_highlight_over_two_paragraphs_fills_a_row_of_each_and_is_under_the_selection() {
  let source = "First paragraph.\n\nSecond paragraph.";
  let mut reader = Reader::new(source, |editor| {
    editor.highlights([TextHighlight::new(6..24, MARK).padding(2.0, 0.0)])
  });
  let fills = reader.filled(MARK);
  assert_eq!(fills.len(), 2, "a fill for each row the range covers");
  assert!(fills[0].y < fills[1].y);
  let words = reader.point(16).0 - reader.point(6).0;
  assert!(
    (fills[0].width - (words + 4.0)).abs() < 1.0,
    "the padding reaches past the words: {} over {words}",
    fills[0].width
  );
  // A selection over the same words is painted over the fill.
  reader.stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
  reader.stage.pass();
  assert!(reader.editor.select(0, 10));
  reader.stage.pass();
  let selection = lurq::app::theme::ThemePalette::light().get(lurq::app::theme::PaletteColor::Selection);
  let quads = reader.stage.quads();
  let fill_at = quads
    .iter()
    .position(|quad| matches!(&quad.content, QuadContent::Rect { color, .. } if *color == MARK))
    .unwrap();
  let selection_at = quads
    .iter()
    .position(|quad| matches!(&quad.content, QuadContent::Rect { color, .. } if *color == selection))
    .expect("the selection is painted");
  assert!(fill_at < selection_at, "the fill is under the selection");
}

#[test]
fn a_text_input_takes_highlights_by_itself() {
  use lurq::components::TextInput;
  let mut stage = Stage::first_frame(400.0, 200.0, |_| {
    TextInput::new(Signal::new("one two three".to_owned()))
      .id("plain")
      .width(300.0)
      .highlights(vec![TextHighlight::new(4..7, MARK), TextHighlight::new(100..200, MARK)])
      .into()
  });
  stage.pass();
  let fills: Vec<Quad> = stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Rect { color, .. } if *color == MARK))
    .collect();
  assert_eq!(fills.len(), 1, "a range past the text's end draws nothing");
  let (x, _, width, _) = stage.bounds("plain");
  assert!(fills[0].x > x && fills[0].x + fills[0].width < x + width);
}

/// A document with a link, and where the link's words are in its text.
const LINKED: &str = "See [the roadmap](/roadmap) for what comes next.";

fn link_range(reader: &Reader, words: &str) -> std::ops::Range<usize> {
  let text = reader.value.get().text;
  let at = text.find(words).unwrap();
  at..at + words.len()
}

/// An editor of [`LINKED`] that tells what it follows, with a fill over the link to find it by.
fn linked(adjust: impl Fn(RichTextEditor) -> RichTextEditor + Send + Sync + 'static) -> Reader {
  Reader::telling(LINKED, move |editor, told| {
    adjust(
      editor
        .highlights([TextHighlight::new(4..15, MARK)])
        .on_link_click(move |target| told.lock().unwrap().push(format!("follow {target}"))),
    )
  })
}

#[test]
fn a_plain_press_follows_a_link_of_an_editor_that_takes_no_change() {
  let mut reader = linked(|editor| editor.read_only(true));
  assert_eq!(link_range(&reader, "the roadmap"), 4..15);
  let link = reader.middle_of(MARK);
  // A press beside the link is heard around the editor: a document that is read has no caret to put.
  reader.click((link.0 + 160.0, link.1));
  assert_eq!(reader.heard(), ["around"]);
  assert_eq!(
    reader.focused_id().as_deref(),
    Some(CONTENT),
    "the box of the document takes the focus"
  );
  // A press on the link follows it, and what is around is not told.
  reader.click(link);
  assert_eq!(reader.heard(), ["around", "follow /roadmap"]);
  // The pointer over a link is the hand, and the text's elsewhere.
  reader.stage.tree.mouse_move(link.0, link.1);
  assert_eq!(reader.stage.tree.cursor(), CursorIcon::Pointer);
  reader.stage.tree.mouse_move(link.0 + 160.0, link.1);
  assert_ne!(reader.stage.tree.cursor(), CursorIcon::Pointer);
}

#[test]
fn an_editor_that_takes_changes_keeps_the_plain_press_for_the_caret() {
  let mut reader = linked(|editor| editor);
  let link = reader.middle_of(MARK);
  reader.click(link);
  assert_eq!(reader.heard(), ["around"], "a plain press follows nothing");
  let (caret, _) = reader.selection();
  assert!((4..=15).contains(&caret), "the caret is in the link: {caret}");
  // With the platform's key the link is followed, as before.
  reader.press(link, MouseButton::Left, false, true);
  assert!(
    reader.heard().contains(&"follow /roadmap".to_owned()),
    "{:?}",
    reader.heard()
  );
}

#[test]
fn a_middle_press_or_a_press_with_a_key_asks_for_the_link_beside() {
  let mut reader = Reader::telling(LINKED, |editor, told| {
    let aside = told.clone();
    editor
      .read_only(true)
      .highlights([TextHighlight::new(4..15, MARK)])
      .on_link_click(move |target| told.lock().unwrap().push(format!("follow {target}")))
      .on_link_open_aside(move |link, press| {
        aside.lock().unwrap().push(format!(
          "aside {} {:?} shift={} words={} index={}",
          link.destination(),
          press.button,
          press.shift,
          link.text(),
          link.index()
        ))
      })
  });
  let link = reader.middle_of(MARK);
  reader.press(link, MouseButton::Middle, false, false);
  reader.press(link, MouseButton::Left, false, true);
  reader.press(link, MouseButton::Left, true, false);
  assert_eq!(
    reader.heard(),
    [
      "aside /roadmap Middle shift=false words=the roadmap index=0",
      "aside /roadmap Left shift=false words=the roadmap index=0",
      "aside /roadmap Left shift=true words=the roadmap index=0",
    ],
    "none of them follows the link, and none is heard around"
  );
  // Without the handler a middle press does nothing, and a press with a key follows.
  let mut reader = linked(|editor| editor.read_only(true));
  let link = reader.middle_of(MARK);
  reader.press(link, MouseButton::Middle, false, false);
  assert!(reader.heard().is_empty(), "{:?}", reader.heard());
  reader.press(link, MouseButton::Left, false, true);
  assert_eq!(reader.heard(), ["follow /roadmap"]);
}

#[test]
fn a_link_is_a_stop_of_tab_that_enter_follows() {
  let mut reader = Reader::telling(
    "[first](/one) and [second](/two) and [third](/three).",
    |editor, told| {
      editor
        .read_only(true)
        .on_link_click(move |target| told.lock().unwrap().push(format!("follow {target}")))
        .link_presentation(|link| match link.destination() {
          "/two" => MarkdownLinkPresentation::link().pointer_only(),
          _ => MarkdownLinkPresentation::link(),
        })
    },
  );
  reader.stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
  reader.stage.pass();
  reader.stage.key("Tab");
  assert_eq!(reader.focused(), Some(("Link".to_owned(), "first".to_owned())));
  reader.stage.key("Enter");
  assert_eq!(reader.heard(), ["follow /one"]);
  // A link of the pointer alone is no stop.
  reader.stage.key("Tab");
  assert_eq!(reader.focused(), Some(("Link".to_owned(), "third".to_owned())));
  reader.stage.key("Enter");
  assert_eq!(reader.heard(), ["follow /one", "follow /three"]);
}

const MUTED: Color = Color::new(120, 121, 122, 255);
const HOVERED: Color = Color::new(10, 120, 200, 255);
const BEHIND: Color = Color::new(200, 230, 255, 255);

/// How the links of the tests look: one that goes nowhere muted, with a tooltip, the pointer's alone; one shown as
/// text; the others in the theme's look, in a color and over a fill of their own under the pointer.
fn presented(link: &lurq::components::MarkdownLink) -> MarkdownLinkPresentation {
  match link.destination() {
    "/deleted-page" => {
      let mut muted = MarkdownInlineStyle::new();
      muted.text.color = Some(TextColor::Color(MUTED));
      MarkdownLinkPresentation::link()
        .style(muted)
        .tooltip("This page was deleted")
        .cursor(CursorIcon::Default)
        .pointer_only()
    }
    "/plain" => MarkdownLinkPresentation::text(),
    _ => MarkdownLinkPresentation::link().hovered(MarkdownLinkState {
      color: Some(TextColor::Color(HOVERED)),
      background: Some(TextColor::Color(BEHIND)),
      ..MarkdownLinkState::default()
    }),
  }
}

const PRESENTED: &str = "[here](/roadmap) and [gone](/deleted-page) and [words](/plain).";

#[test]
fn a_link_looks_as_its_target_says() {
  let palette = ThemePalette::light();
  let (primary, foreground) = (
    palette.get(PaletteColor::Primary),
    palette.get(PaletteColor::Foreground),
  );
  for read_only in [true, false] {
    let reader = Reader::new(PRESENTED, move |editor| {
      editor.read_only(read_only).link_presentation(presented)
    });
    assert_eq!(reader.ink("here"), primary, "a link in the theme's look");
    assert_eq!(
      reader.ink("gone"),
      MUTED,
      "the look its target has, read only: {read_only}"
    );
    assert_eq!(
      reader.ink("words"),
      foreground,
      "a link shown as text is the text around it"
    );
    assert_eq!(reader.ink("and"), foreground);
  }
}

#[test]
fn a_link_under_the_pointer_takes_its_hovered_look_and_shows_its_tooltip() {
  let mut reader = Reader::telling(PRESENTED, |editor, told| {
    editor
      .read_only(true)
      .link_presentation(presented)
      .highlights([TextHighlight::new(0..4, MARK), TextHighlight::new(9..13, MARK)])
      .on_link_click(move |target| told.lock().unwrap().push(format!("follow {target}")))
  });
  let text = reader.value.get().text;
  assert_eq!((&text[0..4], &text[9..13]), ("here", "gone"));
  let fills = reader.filled(MARK);
  let middle = |fill: &Quad| (fill.x + fill.width / 2.0, fill.y + fill.height / 2.0);
  let (here, gone) = (middle(&fills[0]), middle(&fills[1]));
  assert!(reader.filled(BEHIND).is_empty());
  reader.stage.tree.mouse_move(here.0, here.1);
  reader.stage.pass();
  assert_eq!(
    reader.ink("here"),
    HOVERED,
    "the words in the color of the link under the pointer"
  );
  assert_eq!(reader.filled(BEHIND).len(), 1, "a fill behind its words");
  assert!(!reader.stage.paints("This page was deleted"));
  // The link that goes nowhere: its own cursor, its tooltip, and still pressed by the pointer.
  reader.stage.tree.mouse_move(gone.0, gone.1);
  reader.stage.pass();
  // The pointer has rested on it for the theme's delay.
  reader
    .stage
    .tree
    .tick_timers_at(std::time::Instant::now() + std::time::Duration::from_secs(2));
  reader.stage.pass();
  assert_eq!(
    reader.ink("here"),
    ThemePalette::light().get(PaletteColor::Primary),
    "left, it is as it was"
  );
  assert!(reader.filled(BEHIND).is_empty());
  assert_eq!(reader.stage.tree.cursor(), CursorIcon::Default);
  assert!(reader.stage.paints("This page was deleted"), "its tooltip says why");
  reader.click(gone);
  assert_eq!(reader.heard(), ["follow /deleted-page"]);
  // A link shown as text is nothing to press: the press is the text's, and is heard around.
  let words = reader.point(text.find("words").unwrap() + 2).0;
  let start = here.0 - (reader.point(0).0 + reader.point(4).0) / 2.0;
  reader.click((start + words, here.1));
  assert_eq!(reader.heard(), ["follow /deleted-page", "around"]);
}

/// What was left of issue #290: in an editor that takes changes a link is a word like the others, and still shows
/// the tooltip its target has.
#[test]
fn a_link_of_an_editor_that_takes_changes_shows_its_tooltip_and_is_pressed_as_a_word() {
  let mut reader = Reader::telling(PRESENTED, |editor, told| {
    editor
      .link_presentation(presented)
      .highlights([TextHighlight::new(0..4, MARK), TextHighlight::new(9..13, MARK)])
      .on_link_click(move |target| told.lock().unwrap().push(format!("follow {target}")))
  });
  let text = reader.value.get().text;
  assert_eq!((&text[0..4], &text[9..13]), ("here", "gone"));
  let fills = reader.filled(MARK);
  let middle = |fill: &Quad| (fill.x + fill.width / 2.0, fill.y + fill.height / 2.0);
  let (here, gone) = (middle(&fills[0]), middle(&fills[1]));
  let rest = |reader: &mut Reader, at: (f32, f32)| {
    reader.stage.tree.mouse_move(at.0, at.1);
    reader.stage.pass();
    // The pointer has rested there for the theme's delay.
    reader
      .stage
      .tree
      .tick_timers_at(std::time::Instant::now() + std::time::Duration::from_secs(2));
    reader.stage.pass();
  };

  // A link with no tooltip: nothing of it answers the pointer.
  rest(&mut reader, here);
  assert_eq!(reader.ink("here"), ThemePalette::light().get(PaletteColor::Primary));
  assert!(reader.filled(BEHIND).is_empty(), "no look under the pointer");
  assert_eq!(reader.stage.tree.cursor(), CursorIcon::Text);
  assert!(!reader.stage.paints("This page was deleted"));

  // The link that goes nowhere shows why, under the text's cursor and in the look it had.
  rest(&mut reader, gone);
  assert!(reader.stage.paints("This page was deleted"), "its tooltip says why");
  assert_eq!(
    reader.stage.tree.cursor(),
    CursorIcon::Text,
    "the cursor stays the text's"
  );
  assert_eq!(reader.ink("gone"), MUTED);

  // A press on it places the caret in its words and follows nothing.
  reader.click(gone);
  let (caret, anchor) = reader.selection();
  assert!((10..=12).contains(&caret), "the caret is in the link: {caret}");
  assert_eq!(anchor, None);
  assert!(
    reader.heard().iter().all(|told| !told.starts_with("follow")),
    "{:?}",
    reader.heard()
  );

  // Away from it the tooltip goes.
  rest(&mut reader, here);
  assert!(!reader.stage.paints("This page was deleted"));

  // A disabled editor shows none.
  let mut disabled = Reader::new(PRESENTED, |editor| {
    editor
      .disabled(true)
      .link_presentation(presented)
      .highlights([TextHighlight::new(9..13, MARK)])
  });
  let gone = middle(&disabled.filled(MARK)[0]);
  rest(&mut disabled, gone);
  assert!(!disabled.stage.paints("This page was deleted"));
}

/// The box of the edge of the block of code drawn in the element `within`: an empty rectangle with an edge and
/// round corners, narrower than what it is in.
fn code_frame(stage: &mut Stage, within: &str) -> (f32, f32, f32, f32) {
  let (x, y, width, height) = stage.bounds(within);
  stage
    .quads()
    .into_iter()
    .filter(|quad| {
      matches!(&quad.content, QuadContent::Rect { color, .. } if color.a() == 0)
        && quad.border.is_some()
        && quad.border_radius.is_some()
        && quad.x >= x
        && quad.y >= y
        && quad.x + quad.width <= x + width
        && quad.y + quad.height <= y + height
        && quad.width < width
        && quad.height > 40.0
    })
    .map(|quad| (quad.x, quad.y, quad.width, quad.height))
    .next()
    .expect("the block's frame is painted")
}

const SCRIPT: &str =
  "Run it:\n\n```bash\ncargo build\n# a comment\nexport FLAG=1\ncargo test\ncargo doc\n```\n\nThen read on.";

/// What the tests give a block of code: a title for its language, how many lines it has, and an id to find its
/// parts by.
fn carded(block: CodeBlock, code: &MarkdownCode<'_>) -> CodeBlock {
  block
    .id("snippet")
    .title(if code.language == Some("bash") { "Bash" } else { "Code" })
    .bar_meta(&format!("{} lines", code.lines()))
}

/// How high a `Markdown` document draws the block of code of `source`, given what `blocks` gives it.
fn document_block_height(
  source: &'static str,
  blocks: impl Fn(CodeBlock, &MarkdownCode<'_>) -> CodeBlock + Send + Sync + Clone + 'static,
) -> f32 {
  let mut stage = Stage::first_frame_in(lurq::app::App::new(), 640.0, 480.0, move |ctx| {
    let document = Markdown::mount(ctx, MarkdownProps::new(source).code_blocks(blocks.clone()));
    Column::new().size(640.0, 480.0).child(document).into()
  });
  stage.pass();
  stage.bounds("snippet").3
}

#[test]
fn a_block_of_code_is_as_high_as_a_document_draws_it_from_the_same_values() {
  let document = document_block_height(SCRIPT, carded);
  for read_only in [true, false] {
    let mut reader = Reader::new(SCRIPT, move |editor| editor.read_only(read_only).code_blocks(carded));
    let (.., height) = reader.code_frame();
    assert!(
      (height - document).abs() < 0.5,
      "the editor's block is {height} high, the document's {document} (read only: {read_only})"
    );
    assert!(reader.stage.paints("Bash"), "the bar names it by its title");
    assert!(reader.stage.paints("5 lines"), "and says what the app says of it");
    // The bar stands at the top of the frame, as wide as it.
    let (x, y, width, _) = reader.code_frame();
    let (title_x, title_y, ..) = reader.stage.bounds("snippet-title");
    let (copy_x, copy_y, copy_width, copy_height) = reader.stage.bounds("snippet-copy");
    assert!(
      title_x > x && title_y > y && title_y < y + 36.0,
      "the title is in the bar"
    );
    assert!(copy_x + copy_width <= x + width && copy_y >= y && copy_y + copy_height <= y + 36.0);
  }
  // Without the hook the editor draws its own bar, with no button.
  let reader = Reader::new(SCRIPT, |editor| editor);
  assert!(!reader.stage.paints("Bash"));
  assert!(!reader.stage.ids().iter().any(|id| id == "snippet-copy"));
}

#[test]
fn the_button_of_the_bar_copies_the_code_and_leaves_the_caret() {
  let mut reader = Reader::telling(SCRIPT, |editor, told| {
    editor.code_blocks(move |block, code| {
      let told = told.clone();
      carded(block, code).on_copy(move |code| told.lock().unwrap().push(code.to_owned()))
    })
  });
  reader.stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
  reader.stage.pass();
  assert!(reader.editor.select(3, 3));
  reader.stage.pass();
  let before = reader.selection();
  reader.stage.click("snippet-copy");
  assert!(
    reader
      .heard()
      .contains(&"cargo build\n# a comment\nexport FLAG=1\ncargo test\ncargo doc".to_owned()),
    "the whole of the run is copied: {:?}",
    reader.heard()
  );
  assert_eq!(
    reader.selection(),
    before,
    "a press on the bar is not a press on the text"
  );
}

#[test]
fn the_tokens_of_a_block_are_colored_as_the_code_is_typed() {
  // A paragraph before the block: the bytes of its code are no bytes of its bar's name.
  const SNIPPET: &str = "Sum:\n\n```rust\nlet x = 1;\n```";
  let mut reader = Reader::new(SNIPPET, |editor| editor.code_blocks(|block, _| block));
  let text = reader.value.get().text;
  let keyword = reader.ink("let");
  assert_ne!(keyword, reader.ink("x"), "a word of the language is in its own color");
  // Typed, the code is colored again.
  reader.stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
  reader.stage.pass();
  let end = text.find(';').unwrap() + 1;
  assert!(reader.editor.select(end, end));
  reader.stage.pass();
  for key in [" ", "f", "n"] {
    reader.stage.key(key);
  }
  let text = reader.value.get().text;
  assert!(text.contains("; fn"), "typed into the block: {text:?}");
  assert_eq!(reader.ink("fn"), keyword, "the word typed is colored as it is");
  // Without the hook the code is in one color.
  let plain = Reader::new(SNIPPET, |editor| editor);
  assert_eq!(plain.ink("let"), plain.ink("x"));
}

/// A block that folds past two lines, with a button that says how many it has.
fn folded(block: CodeBlock, code: &MarkdownCode<'_>) -> CodeBlock {
  carded(block, code)
    .fold(2)
    .show_all_text(&format!("Show all {} lines", code.lines()))
}

#[test]
fn a_block_folds_where_the_editor_takes_no_change() {
  let whole = document_block_height(SCRIPT, carded);
  let short = document_block_height(SCRIPT, folded);
  assert!(short < whole);
  let mut reader = Reader::new(SCRIPT, |editor| editor.read_only(true).code_blocks(folded));
  let (.., height) = reader.code_frame();
  assert!(
    (height - short).abs() < 0.5,
    "folded, the block is {height} high, the document's {short}"
  );
  assert!(reader.stage.paints("Show all 5 lines"));
  let after = reader.point(reader.value.get().text.find("Then").unwrap());
  // Its button shows every line, and the text after the block moves down by them.
  reader.stage.click("snippet-fold");
  let (.., height) = reader.code_frame();
  assert!(
    height > whole,
    "unfolded, it has every line and the button under them: {height} over {whole}"
  );
  assert!(reader.stage.paints("Show less"));
  let moved = reader.point(reader.value.get().text.find("Then").unwrap());
  assert!(
    (moved.1 - after.1 - 3.0 * 21.0).abs() < 0.5,
    "three rows more: from {} to {}",
    after.1,
    moved.1
  );
  // Folded again by the same button.
  reader.stage.click("snippet-fold");
  assert!((reader.code_frame().3 - short).abs() < 0.5);
  // An editor that takes changes shows every line and has no such button.
  let mut editor = Reader::new(SCRIPT, |editor| editor.code_blocks(folded));
  assert!(
    (editor.code_frame().3 - whole).abs() < 0.5,
    "every line is shown where they are edited"
  );
  assert!(!editor.stage.paints("Show all 5 lines"));
}

/// A document whose text is not what it shows byte for byte: a link has marks round its words where it is
/// read, a reference to a footnote is its number, a block of code is one thing, and the footnote stands at the end.
const MIXED: &str =
  "See [the roadmap](/roadmap) first[^n].\n\n[^n]: A note.\n\n```rust\nlet x = 1;\n```\n\nThen type here.";

/// Where the document that is read draws the bytes `words` of its own text first: the box round them, in the
/// window.
fn drawn_at(reader: &Reader, words: &str) -> (f32, f32, f32, f32) {
  reader
    .stage
    .quads()
    .into_iter()
    .find_map(|quad| match &quad.content {
      QuadContent::DecoratedInput { layout, .. } => {
        let at = layout.text().find(words)?;
        let [x, y, width, height] = layout.range_box(at..at + words.len())?;
        Some((quad.x + x, quad.y + y, width, height))
      }
      _ => None,
    })
    .expect("the words are drawn")
}

#[test]
fn a_highlight_told_in_the_bytes_of_the_value_is_behind_its_words_where_the_document_shows_them() {
  let value = RichText::from_markdown(MIXED);
  let range = |words: &str| {
    let at = value.text.find(words).unwrap();
    at..at + words.len()
  };
  // Words after a link and a reference, words of the footnote, words of the code and words after it.
  for words in ["first", "A note.", "x = 1", "type"] {
    let marked = range(words);
    let reader = Reader::new(MIXED, move |editor| {
      editor
        .read_only(true)
        .highlights([TextHighlight::new(marked.clone(), MARK)])
    });
    let fills = reader.filled(MARK);
    assert_eq!(fills.len(), 1, "one fill behind {words:?}");
    if words == "x = 1" {
      // The code is drawn by its block, which takes the fill.
      continue;
    }
    let (x, y, width, height) = drawn_at(&reader, words);
    let fill = &fills[0];
    assert!(
      (fill.x - x).abs() < 1.0 && (fill.width - width).abs() < 1.0,
      "{words:?} at {x} for {width}, its fill at {} for {}",
      fill.x,
      fill.width
    );
    assert!(
      fill.y < y + height && fill.y + fill.height > y,
      "on the row of {words:?}: {} for {}, the words at {y} for {height}",
      fill.y,
      fill.height
    );
  }
}

#[test]
fn the_controller_of_an_editor_that_is_read_gives_its_document() {
  let reader = Reader::new(MIXED, |editor| editor.read_only(true));
  let value = reader.editor.value().expect("the document, while it is read");
  assert_eq!(value, reader.value.get());
  assert_eq!(value.to_markdown(), RichText::from_markdown(MIXED).to_markdown());
}

#[test]
fn a_press_where_a_document_is_read_is_where_the_caret_starts_as_the_editor_takes_changes() {
  let reading = Signal::new(true);
  let read = reading.clone();
  let mut reader = Reader::new(MIXED, move |editor| editor.read_only(read.get()));
  let text = reader.value.get().text;
  // A press in the last paragraph, in the middle of a word.
  let (x, y, width, height) = drawn_at(&reader, "type");
  reader.click((x + width / 2.0, y + height / 2.0));
  assert_eq!(
    reader.focused_id().as_deref(),
    Some(CONTENT),
    "the box of the document takes the focus"
  );
  reading.set(false);
  reader.stage.pass();
  reader.stage.pass();
  let (caret, anchor) = reader.selection();
  let word = text.find("type").unwrap();
  assert_eq!(anchor, None);
  assert!(
    (word..=word + "type".len()).contains(&caret),
    "the caret is in the word that was pressed, {word} to {}: {caret}",
    word + 4
  );
  // An editor that was never pressed while it was read starts as any editor does.
  let reading = Signal::new(true);
  let read = reading.clone();
  let mut untouched = Reader::new(MIXED, move |editor| editor.read_only(read.get()));
  reading.set(false);
  untouched.stage.pass();
  untouched.stage.pass();
  let fresh = Reader::new(MIXED, |editor| editor);
  assert_eq!(untouched.selection(), fresh.selection());
}

#[test]
fn a_double_and_a_triple_press_on_a_document_that_is_opened_by_its_press_select_a_word_and_its_paragraph() {
  // Issue #305: the first press is on the document that is read, the next ones on the text that took its place.
  let reading = Signal::new(true);
  let read = reading.clone();
  let mut reader = Reader::new(MIXED, move |editor| editor.read_only(read.get()));
  let text = reader.value.get().text;
  let (x, y, width, height) = drawn_at(&reader, "type");
  let at = (x + width / 2.0, y + height / 2.0);
  reader.click(at);
  // The app opens the document for editing by the press.
  reading.set(false);
  reader.stage.pass();
  reader.stage.pass();
  reader.click(at);
  let word = text.find("type").unwrap();
  let (caret, anchor) = reader.selection();
  let chosen = anchor.map(|anchor| anchor.min(caret)..anchor.max(caret));
  assert_eq!(
    chosen.as_ref().map(|range| &text[range.clone()]),
    Some("type"),
    "the second press selects the word: {chosen:?}, the word at {word}"
  );
  reader.click(at);
  let (caret, anchor) = reader.selection();
  let chosen = anchor.map(|anchor| anchor.min(caret)..anchor.max(caret));
  assert_eq!(
    chosen.as_ref().map(|range| text[range.clone()].trim_end_matches('\n')),
    Some("Then type here."),
    "the third press selects its paragraph: {chosen:?}"
  );
}

#[test]
fn a_press_on_a_block_of_html_of_a_document_that_is_read_is_where_the_caret_starts() {
  // Issue #306: the block shows the words it says, and the caret starts among them in its source.
  const HTML: &str = "First.\n\n<div class=\"note\">An HTML block.</div>\n\nThe last paragraph.";
  let reading = Signal::new(true);
  let read = reading.clone();
  let mut reader = Reader::new(HTML, move |editor| editor.read_only(read.get()));
  let text = reader.value.get().text;
  let (x, y, width, height) = drawn_at(&reader, "HTML");
  reader.click((x + width / 2.0, y + height / 2.0));
  reading.set(false);
  reader.stage.pass();
  reader.stage.pass();
  let (caret, anchor) = reader.selection();
  let word = text.find("HTML").unwrap();
  assert_eq!(anchor, None);
  assert!(
    (word..=word + "HTML".len()).contains(&caret),
    "the caret is in the word that was pressed, {word} to {}: {caret} of {}",
    word + 4,
    text.len()
  );
}

#[test]
fn a_mark_of_a_sentence_is_in_the_look_its_part_says_read_and_typed_in() {
  // Issue #308: struck words in a color of their own, by the part of the recipe, in both.
  let muted = Color::new(120, 121, 122, 255);
  for read_only in [true, false] {
    let reader = Reader::new("Keep ~~old~~ words.", move |editor| {
      editor
        .read_only(read_only)
        .style(lurq::ui::RichTextEditorPart::Strikethrough, move |s| {
          s.foreground(muted)
        })
    });
    assert_eq!(reader.ink("old"), muted, "read only: {read_only}");
    assert_ne!(reader.ink("Keep"), muted, "the words beside them are the text's");
  }
}

#[test]
fn a_document_that_is_read_is_a_document_to_what_reads_the_tree_and_scrolls_past_its_rows() {
  let long: String = (0..60).map(|line| format!("Paragraph {line}.\n\n")).collect();
  let source: &'static str = Box::leak(long.into_boxed_str());
  let mut reader = Reader::new(source, |editor| editor.read_only(true).rows(2, 6));
  // The box is as high as its six rows and what is round them, not as its sixty paragraphs.
  let (.., height) = reader.stage.bounds(CONTENT);
  let (.., whole) = reader.stage.bounds("editor");
  assert!(whole < 200.0, "the editor is as high as its rows say: {whole}");
  assert!(height > whole, "and its document is higher, and scrolls: {height}");
}

#[test]
fn a_highlight_in_a_role_of_the_palette_with_room_round_it_is_drawn_where_the_document_is_read() {
  const DEPLOY: &str = "## Deploy\n\nFollow [the runbook](/runbook) for a release; the page of [the old \
                        pipeline](/deleted-page) is gone. The script grew to eight lines in this \
                        version:\n\n```bash\nset -euo pipefail\ncargo build --release\n```\n\nThen watch the board.";
  let value = RichText::from_markdown(DEPLOY);
  let at = value.text.find("eight lines").unwrap();
  let reader = Reader::new(DEPLOY, move |editor| {
    editor
      .read_only(true)
      .toolbar(false)
      .link_presentation(presented)
      .code_blocks(folded)
      .highlights([
        TextHighlight::new(at..at + "eight lines".len(), PaletteColor::Highlight)
          .radius(3.0)
          .padding(2.0, 0.0),
      ])
  });
  let (x, _, width, height) = drawn_at(&reader, "eight lines");
  // The light palette's highlight is its muted fill, which the box of an editor that takes no change is on: the
  // fill behind the words is the one as high as their row.
  let fills: Vec<Quad> = reader
    .filled(ThemePalette::light().get(PaletteColor::Highlight))
    .into_iter()
    .filter(|fill| fill.height <= height + 1.0)
    .collect();
  assert_eq!(fills.len(), 1, "the fill behind the words that changed");
  assert!(
    (fills[0].x - (x - 2.0)).abs() < 1.0 && (fills[0].width - (width + 4.0)).abs() < 1.0,
    "2 past the words at each end: {} for {}, the words at {x} for {width}",
    fills[0].x,
    fills[0].width
  );
}

#[test]
fn the_box_of_a_document_that_is_read_is_a_stop_of_tab_and_its_keys_are_heard_round_it() {
  let keys = Arc::new(Mutex::new(Vec::new()));
  let heard = keys.clone();
  let value = Signal::new(RichText::from_markdown("Read [the roadmap](/roadmap) first."));
  let mut stage = Stage::first_frame_in(lurq::app::App::new(), 640.0, 480.0, move |ctx| {
    let heard = heard.clone();
    Column::new()
      .size(640.0, 480.0)
      .on_key_down(move |event: lurq::app::events::KeyboardEvent| heard.lock().unwrap().push(event.key.to_string()))
      .child(
        RichTextEditor::new(value.clone())
          .id("editor")
          .read_only(true)
          .toolbar(false)
          .footer(false)
          .mount(ctx),
      )
      .into()
  });
  stage.pass();
  let focused = |stage: &Stage| {
    stage
      .tree
      .focused_element()
      .and_then(|element| element.id().map(str::to_owned))
  };
  stage.key("Tab");
  assert_eq!(
    focused(&stage).as_deref(),
    Some(CONTENT),
    "Tab comes to the box of the document"
  );
  // A key pressed there is heard by what the app listens with round the editor.
  stage.key("Enter");
  assert!(
    keys.lock().unwrap().iter().any(|key| key == "Enter"),
    "{:?}",
    keys.lock().unwrap()
  );
  // Tab goes on to what the document holds: its link.
  stage.key("Tab");
  let link = stage
    .tree
    .focused_element()
    .map(|element| element.text_content().unwrap_or_default().to_owned());
  assert_eq!(
    link.as_deref(),
    Some("the roadmap"),
    "and on to the link of the document"
  );
}

#[test]
fn the_steps_of_undo_outlive_a_time_the_editor_is_read() {
  let reading = Signal::new(false);
  let read = reading.clone();
  let mut reader = Reader::new("First words.", move |editor| editor.read_only(read.get()));
  // Typed at the end of the text.
  reader.stage.tree.get_element_by_id_mut(CONTENT).unwrap().focus();
  reader.stage.pass();
  let end = reader.value.get().text.len();
  assert!(reader.editor.select(end, end));
  reader.stage.pass();
  for key in [" ", "M", "o", "r", "e"] {
    reader.stage.key(key);
  }
  assert_eq!(reader.value.get().text, "First words. More");
  // Read, and edited again.
  reading.set(true);
  reader.stage.pass();
  reader.stage.pass();
  assert_eq!(
    reader.editor.value().map(|value| value.text),
    Some("First words. More".to_owned()),
    "read, the editor gives its document"
  );
  assert!(!reader.editor.undo(), "a document that is read takes no change");
  reading.set(false);
  reader.stage.pass();
  reader.stage.pass();
  // What was typed before the document was read is undone.
  assert!(reader.editor.undo(), "the steps of undo are there again");
  reader.stage.pass();
  assert_ne!(reader.value.get().text, "First words. More", "and take the text back");
  assert!(reader.value.get().text.starts_with("First words."));
  assert!(reader.editor.redo(), "and what was undone is done again");
  reader.stage.pass();
  assert_eq!(reader.value.get().text, "First words. More");
}
