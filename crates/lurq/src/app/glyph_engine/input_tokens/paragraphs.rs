//! Canonical hard paragraphs retain actual endings and whole-paragraph attrs.
use cosmic_text::{AttrsList, Buffer, Shaping};

use super::{GlyphEngine, InputConfig};
use crate::app::glyph_engine::{attrs_for_style, text_metrics};

impl GlyphEngine {
  pub(super) fn input_paragraphs(&mut self, config: &InputConfig, presentation: &str) -> Buffer {
    let families: Vec<_> = config
      .styles
      .iter()
      .map(|token| self.resolve_family(&token.text))
      .collect();
    let attrs: Vec<_> = config
      .styles
      .iter()
      .zip(&families)
      .enumerate()
      .map(|(index, (token, family))| {
        let text = &token.text;
        attrs_for_style(text, family, self.face_weight(family, text), text.font_size)
          .metrics(text_metrics(text.font_size, text.line_height))
          .metadata(index + 1)
      })
      .collect();
    let base = &config.base;
    let family = self.resolve_family(base);
    let defaults = attrs_for_style(base, &family, self.face_weight(&family, base), base.font_size)
      .metrics(text_metrics(base.font_size, base.line_height));
    // acquire_buffer clears old lines. set_text uses cosmic LineIter, keeps
    // CRLF/LFCR lengths, and supplies exactly one final empty paragraph.
    let mut buffer = self.acquire_buffer(base, f32::MAX, false);
    buffer.set_text(presentation, &defaults, Shaping::Advanced, None);
    let mut offset = 0;
    let mut first = 0;
    for line in &mut buffer.lines {
      let end = offset + line.text().len();
      while first < config.styles.len() && config.styles[first].range.end <= offset {
        first += 1;
      }
      let mut list = AttrsList::new(&defaults);
      // What no token styles is given the defaults as a span of its own: cosmic-text shapes a word whose spans
      // agree with its first one's face as one run in that face, and a word's text after a token it starts with
      // is no span of the list without it, so a comma after inline code would be shaped in the code's face and
      // take its width (#274).
      let mut cursor = offset;
      for (token, attrs) in config.styles.iter().zip(&attrs).skip(first) {
        let range = &token.range;
        if range.start >= end {
          break;
        }
        let start = range.start.max(offset);
        let stop = range.end.min(end);
        if start < stop {
          if cursor < start {
            list.add_span(cursor - offset..start - offset, &defaults);
          }
          list.add_span(start - offset..stop - offset, attrs);
          cursor = cursor.max(stop);
        }
      }
      if cursor > offset && cursor < end {
        list.add_span(cursor - offset..end - offset, &defaults);
      }
      line.set_attrs_list(list);
      offset = end + line.ending().as_str().len();
    }
    buffer
  }
}
