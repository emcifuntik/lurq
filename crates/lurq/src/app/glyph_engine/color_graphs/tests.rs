use cosmic_text::{FontSystem, Shaping, fontdb::Weight};
use swash::scale::ScaleContext;

use super::*;
use crate::{
  app::glyph_engine::{GlyphEngine, direction::ShapeMarked, render_glyph_image},
  layout::text_style::TextStyle,
};

/// Letters of a square em, graphs but for `E`:
///
/// - `A` is a red square with a blue one over its top right quarter;
/// - `B` runs from red on the left to blue on the right, `C` from red in the middle to blue at the edge;
/// - `D` is green where the quarter of `A` is, by a layer;
/// - `E` is an outline, the whole square, and has no graph;
/// - `F` is the whole square in the text's colour;
/// - `G` is a sweep from red to blue;
/// - `H` is the blue quarter, and has the outline of `E` beside its graph;
/// - `I` is red in layers, clipped to a shape with an edge inside a pixel;
/// - `J` is rings from red to blue, 200 units wide, the first from 100 units off the middle;
/// - `K` is a red bar, a quarter wide at the weight 400 and three quarters at 900.
///
/// Made by `generate.py` beside it.
const COLOR_PROBE: &[u8] = include_bytes!("../../../../tests/assets/color_probe/LurqColorProbe-Regular.ttf");
const SIDE: usize = 40;

struct Probe {
  fonts: FontSystem,
  context: ScaleContext,
}

impl Probe {
  fn new() -> Self {
    let mut fonts = FontSystem::new_with_locale_and_db("en-US".into(), Default::default());
    fonts.db_mut().load_font_data(COLOR_PROBE.to_vec());
    Self {
      fonts,
      context: ScaleContext::new(),
    }
  }

  fn key(&self, letter: char, at: (f32, f32), weight: Weight, flags: CacheKeyFlags) -> CacheKey {
    let glyph = FontRef::new(COLOR_PROBE).unwrap().charmap().map(letter).unwrap();
    let font = self.fonts.db().faces().next().unwrap().id;
    CacheKey::new(font, glyph.to_u32() as u16, SIDE as f32, at, weight, flags).0
  }

  /// The glyph as a text draws it: from its graph or by swash.
  fn drawn(&mut self, key: CacheKey) -> SwashImage {
    let font = self.fonts.get_font(key.font_id, key.font_weight).unwrap();
    render_glyph_image(&mut self.context, &font, key).unwrap()
  }

  fn letter(&mut self, letter: char) -> SwashImage {
    self.drawn(self.key(letter, (0.0, 0.0), Weight::NORMAL, CacheKeyFlags::empty()))
  }
}

/// The pixel `x` from the left and `y` from the top.
fn pixel(image: &SwashImage, x: usize, y: usize) -> [u8; 4] {
  let at = (y * image.placement.width as usize + x) * 4;
  image.data[at..at + 4].try_into().unwrap()
}

/// `graph` lies where `outline` does, and covers each pixel as much.
fn assert_covers_alike(graph: &SwashImage, outline: &SwashImage, what: &str) {
  assert_eq!(graph.content, SwashContent::Color, "{what}");
  assert_eq!(outline.content, SwashContent::Mask, "{what}");
  let place = |image: &SwashImage| {
    let placement = image.placement;
    (placement.left, placement.top, placement.width, placement.height)
  };
  assert_eq!(place(graph), place(outline), "{what}");
  for (at, (pixel, mask)) in graph.data.chunks_exact(4).zip(&outline.data).enumerate() {
    // tiny-skia counts an edge in quarters of a pixel and rounds down, swash as it is.
    assert!(
      pixel[3].abs_diff(*mask) <= 72,
      "{what}: pixel {at} is {} and {mask}",
      pixel[3]
    );
  }
}

#[test]
fn layers_lie_over_each_other_upright_in_the_fonts_colours() {
  let image = Probe::new().letter('A');
  let placement = image.placement;
  assert_eq!((placement.left, placement.top), (0, SIDE as i32));
  assert_eq!((placement.width, placement.height), (SIDE as u32, SIDE as u32));
  assert_eq!(pixel(&image, 30, 10), [0, 0, 255, 255], "the top right quarter");
  for (x, y) in [(10, 10), (10, 30), (30, 30)] {
    assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "at {x}, {y}");
  }
}

#[test]
fn a_graph_is_placed_and_slanted_as_an_outline_is() {
  let mut probe = Probe::new();
  let flags = [CacheKeyFlags::empty(), CacheKeyFlags::FAKE_ITALIC];
  for at in [(0.0, 0.0), (0.25, 0.0), (0.5, 0.25), (0.75, 0.5)] {
    for flags in flags {
      let [graph, outline] = ['F', 'E'].map(|letter| probe.drawn(probe.key(letter, at, Weight::NORMAL, flags)));
      assert_covers_alike(&graph, &outline, &format!("{at:?} {flags:?}"));
    }
  }
}

#[test]
fn a_transformed_graph_is_packed_where_an_outline_is() {
  let mut engine = GlyphEngine::new();
  engine.load_font(COLOR_PROBE.to_vec());
  let style = TextStyle {
    font_family: "Lurq Color Probe".into(),
    font_size: SIDE as f32,
    ..TextStyle::default()
  };
  let mut buffer = engine.acquire_buffer(&style, 100.0, true);
  let resolved = engine.resolve_family(&style);
  let attrs = engine.style_attrs(&style, &resolved);
  buffer.set_text("FE", &attrs, Shaping::Advanced, None);
  buffer.shape_marked(&mut engine.font_system);
  let keys: Vec<_> = (buffer.layout_runs())
    .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.physical((0.0, 0.0), 1.0).cache_key))
    .collect();
  let turned = SwashTransform::rotation(Angle::from_degrees(-22.0));
  for flags in [CacheKeyFlags::empty(), CacheKeyFlags::FAKE_ITALIC] {
    let [graph, outline] = [keys[0], keys[1]].map(|mut key| {
      key.flags |= flags;
      engine
        .get_or_pack_transformed_glyph(key, turned)
        .expect("the glyph is drawn")
    });
    let place = |glyph: &crate::app::glyph_engine::PackedGlyph| (glyph.left, glyph.top, glyph.width, glyph.height);
    assert_eq!(place(&graph), place(&outline), "{flags:?}");
    assert!(graph.is_color && !outline.is_color);
  }
  engine.buffer_pool.push(buffer);
}

#[test]
fn a_graph_comes_before_the_outline_beside_it() {
  let image = Probe::new().letter('H');
  assert_eq!(image.content, SwashContent::Color);
  assert_eq!(pixel(&image, 30, 10), [0, 0, 255, 255], "the graph's quarter");
  assert_eq!(pixel(&image, 10, 30), [0, 0, 0, 0], "where only the outline is");
}

#[test]
fn an_outline_has_no_graph() {
  assert_eq!(Probe::new().letter('E').content, SwashContent::Mask);
}

#[test]
fn a_graph_has_the_weight_its_text_was_shaped_with() {
  let mut probe = Probe::new();
  for (weight, width) in [(Weight::NORMAL, 10), (Weight::BLACK, 30)] {
    let image = probe.drawn(probe.key('K', (0.0, 0.0), weight, CacheKeyFlags::empty()));
    let row = (0..SIDE).filter(|&x| pixel(&image, x, 20)[3] > 127).count();
    assert_eq!(row, width, "{weight:?}");
  }
}

#[test]
fn gradients_run_the_way_the_font_says() {
  let mut probe = Probe::new();
  let along = probe.letter('B');
  let [left, right] = [pixel(&along, 2, 20), pixel(&along, 37, 20)];
  assert!(left[0] > 220 && left[2] < 35, "red on the left: {left:?}");
  assert!(right[2] > 220 && right[0] < 35, "blue on the right: {right:?}");
  let around = probe.letter('C');
  let [middle, edge] = [pixel(&around, 20, 20), pixel(&around, 1, 20)];
  assert!(middle[0] > 220 && middle[2] < 35, "red in the middle: {middle:?}");
  assert!(edge[2] > 220 && edge[0] < 35, "blue at the edge: {edge:?}");
}

#[test]
fn rings_come_again_with_the_period_between_the_circles() {
  // A pixel is 25 units: the rings start 4, 12 and 20 pixels off the middle, 8 apart.
  let image = Probe::new().letter('J');
  for start in [4, 12] {
    let [first, last] = [pixel(&image, 20 + start, 20), pixel(&image, 20 + start + 7, 20)];
    assert!(
      first[0] > 220 && first[2] < 35,
      "red where the ring at {start} starts: {first:?}"
    );
    assert!(last[2] > 220 && last[0] < 35, "blue where it ends: {last:?}");
  }
  let within = pixel(&image, 23, 20);
  assert!(within[2] > 220, "the end of the ring before it: {within:?}");
}

#[test]
fn a_sweep_is_the_mean_of_its_colours_and_the_texts_colour_a_grey() {
  let mut probe = Probe::new();
  let sweep = pixel(&probe.letter('G'), 5, 5);
  assert!(sweep[0].abs_diff(128) <= 1 && sweep[2].abs_diff(128) <= 1, "{sweep:?}");
  assert_eq!((sweep[1], sweep[3]), (0, 255));
  assert_eq!(pixel(&probe.letter('F'), 20, 20), [128, 128, 128, 255]);
}

#[test]
fn a_layer_is_composited_with_what_is_below_it() {
  let image = Probe::new().letter('D');
  assert_eq!(pixel(&image, 30, 10), [0, 255, 0, 255], "inside the shape below");
  assert_eq!(pixel(&image, 10, 30), [0, 0, 0, 0], "outside it");
}

#[test]
fn a_clip_around_layers_is_applied_once() {
  // The shape's edge is at 20.4 pixels, half a pixel in the quarters tiny-skia counts by.
  let image = Probe::new().letter('I');
  let edge = pixel(&image, 20, 20)[3];
  assert!(edge.abs_diff(128) <= 2, "twice would be a quarter: {edge}");
  assert_eq!((pixel(&image, 19, 20)[3], pixel(&image, 21, 20)[3]), (0, 255));
}
