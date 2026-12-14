mod blocks;
mod code_font;
mod code_scroll;
mod details;
mod fit_content;
mod foreground;
mod highlights;
mod link_activation;
mod link_bidi;
mod link_blocks;
mod link_direction;
mod link_geometry;
mod link_input;
mod link_layout_settles;
mod link_pointer_only;
mod link_tooltip;
mod link_tooltip_scroll;
mod links;
mod marks;
mod outer_id;
mod parse;
mod right_to_left;
mod selection;
mod speed;
mod strikethrough;
mod table_cells;
mod text;
mod theme_scope;
mod wiki_and_tags;

/// `quads` with the words a document paints as runs of rich text. A document is one text set by the engine a text
/// input sets its text with, and painted from that layout: here its quad says what it paints as a rich text's
/// does, each run in its style, so that a test reads the words and their type in one way. The marks the document
/// puts round a link to keep its words in their order, and the joiners in it, draw nothing and are in no run: a
/// test of the marks themselves reads the layout's text.
pub(crate) fn as_rich(quads: Vec<lurq::layout::quad::Quad>) -> Vec<lurq::layout::quad::Quad> {
  use lurq::layout::quad::QuadContent;
  let is_mark = |ch: char| matches!(ch, '\u{200E}' | '\u{200F}' | '\u{2060}' | '\u{2066}'..='\u{2069}');
  quads
    .into_iter()
    .map(|mut quad| {
      if let Some(spans) = quad
        .content
        .rich_spans()
        .filter(|_| matches!(quad.content, QuadContent::DecoratedInput { .. }))
      {
        let spans = spans
          .into_iter()
          .filter_map(|mut span| {
            if span.text.chars().any(is_mark) {
              span.text = span.text.chars().filter(|ch| !is_mark(*ch)).collect();
            }
            (!span.text.is_empty()).then_some(span)
          })
          .collect();
        quad.content = QuadContent::RichText {
          spans,
          wrap: true,
          vertical_align: lurq::layout::text_style::VerticalAlign::LineBox,
          transform_mode: Default::default(),
        };
      }
      quad
    })
    .collect()
}
