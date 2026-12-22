//! A rich text whose runs are of one style is drawn as the plain text of its words in that style is, at a scale of
//! 1.5, turned or not, with its shadow.

use std::sync::{Arc, Mutex};

use raw_window_handle::{DisplayHandle, WindowHandle};

use super::Tree;
use crate::{
  app::{App, capture_test_engine::TestSurface, render_engine::RenderEngine},
  components::{Column, Text},
  layout::{
    quad::RichTextSpan,
    render_list::{GlyphCmd, RenderList},
    text_style::{TextShadow, TextStyle},
  },
  node::{color::Color, transform::Transform2D},
};

/// Keeps the glyphs of the last list it drew.
struct GlyphRecorder(Arc<Mutex<Vec<GlyphCmd>>>);

impl RenderEngine for GlyphRecorder {
  fn resize(&mut self, _: u32, _: u32) {}

  fn render(&mut self, list: &RenderList, _: WindowHandle<'_>, _: DisplayHandle<'_>) -> bool {
    *self.0.lock().unwrap() = list.glyphs.clone();
    true
  }
}

fn glyphs(text: Text, degrees: f32) -> Vec<GlyphCmd> {
  let glyphs = Arc::new(Mutex::new(Vec::new()));
  let recorded = glyphs.clone();
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.set_render_engine_factory(move || Box::new(GlyphRecorder(recorded.clone())) as Box<dyn RenderEngine>);
  tree.set_scale_factor(1.5);
  tree.resize(900, 600);
  tree.set_root(
    Column::new()
      .padding(80.0)
      .child(text.transform(Transform2D::rotate(degrees.to_radians()))),
  );
  assert!(tree.pass(&mut app, &TestSurface).rendered, "the pass draws");
  let drawn = glyphs.lock().unwrap().clone();
  drawn
}

#[test]
fn a_rich_text_is_drawn_as_the_plain_text_of_its_words() {
  let style = TextStyle {
    font_size: 16.0,
    letter_spacing: 0.5,
    color: Color::new(10, 200, 30, 255),
    shadow: Some(TextShadow::new(1.0, 2.0, 0.0, Color::new(255, 0, 0, 255))),
    ..TextStyle::default()
  };
  for degrees in [0.0, 30.0] {
    let plain = glyphs(Text::styled("Saved files", style.clone()), degrees);
    let rich = glyphs(
      Text::rich([
        RichTextSpan::new("Saved ", style.clone()),
        RichTextSpan::new("files", style.clone()),
      ]),
      degrees,
    );
    // Ten letters, and the shadow of each.
    assert_eq!((plain.len(), rich.len()), (20, 20), "turned by {degrees}");
    for (plain, rich) in plain.iter().zip(&rich) {
      assert_eq!((plain.width, plain.height), (rich.width, rich.height));
      assert_eq!(plain.color, rich.color);
      // From the first letter of each: a rich text may stand elsewhere in the height of its box.
      assert!((plain.x - rich.x).abs() <= 1.0, "{} and {}", plain.x, rich.x);
    }
  }
}
