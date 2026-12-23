//! Glyphs kept as a graph of filled shapes: version 1 of a font's `COLR` table.
//!
//! swash reads the flat layers of version 0 and colour bitmaps, and gives nothing for such a glyph: a text had the room
//! of the emoji and no emoji in it. Noto Color Emoji is made so in its newer builds, Android's own among them. Here
//! skrifa walks the graph and tiny-skia paints it, into an image of the shape swash gives.
//!
//! Two things are painted simpler than the format says, for tiny-skia has no shader for them: a sweep gradient is its
//! first colour, and of a gradient between two circles that share no centre the smaller is taken for a point.

use cosmic_text::{CacheKey, Font, SwashContent, SwashImage};
use skrifa::{
  FontRef, GlyphId, MetadataProvider,
  color::{Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend, Transform as FontTransform},
  instance::{LocationRef, Size},
  metrics::BoundingBox,
  outline::{DrawSettings, OutlinePen},
};
use swash::zeno::Placement;
use tiny_skia::{
  BlendMode, Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point,
  RadialGradient, Rect, Shader, SpreadMode, Transform,
};

/// The largest side of a glyph's bitmap, in pixels.
const LARGEST: f32 = 2048.0;
/// How many layers may be open at once. A layer is a bitmap of the glyph's size.
const MOST_LAYERS: usize = 16;

/// The glyph `key` names; `None` for one with no graph, and for a font that is one of a collection.
pub(super) fn draw(font: &Font, key: CacheKey) -> Option<SwashImage> {
  draw_at(
    &FontRef::new(font.data()).ok()?,
    key.glyph_id,
    f32::from_bits(key.font_size_bits),
  )
}

/// The glyph at `size` pixels, straight RGBA; `None` when the font has no graph for it.
fn draw_at(font: &FontRef<'_>, glyph: u16, size: f32) -> Option<SwashImage> {
  let glyph = GlyphId::from(glyph);
  let graph = font.color_glyphs().get_with_format(glyph, ColorGlyphFormat::ColrV1)?;
  let units = f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em);
  let scale = size / units;
  let bounds = graph
    .bounding_box(LocationRef::default(), Size::unscaled())
    .or_else(|| font.metrics(Size::unscaled(), LocationRef::default()).bounds)?;
  let (left, top) = ((bounds.x_min * scale).floor(), (bounds.y_max * scale).ceil());
  let width = (bounds.x_max * scale).ceil() - left;
  let height = top - (bounds.y_min * scale).floor();
  if !(1.0..=LARGEST).contains(&width) || !(1.0..=LARGEST).contains(&height) {
    return None;
  }
  let (width, height) = (width as u32, height as u32);
  let palettes = font.color_palettes();
  let palette = palettes.get(0)?;
  let mut painter = Painter {
    font,
    colors: palette.colors(),
    transforms: vec![Transform::from_row(scale, 0.0, 0.0, -scale, -left, top)],
    clips: Vec::new(),
    layers: vec![(Pixmap::new(width, height)?, BlendMode::SourceOver)],
    refused: 0,
  };
  graph.paint(LocationRef::default(), &mut painter).ok()?;
  let picture = painter.layers.into_iter().next()?.0;
  let data = picture
    .pixels()
    .iter()
    .flat_map(|pixel| {
      let color = pixel.demultiply();
      [color.red(), color.green(), color.blue(), color.alpha()]
    })
    .collect();
  Some(SwashImage {
    source: swash::scale::Source::ColorOutline(0),
    content: SwashContent::Color,
    placement: Placement {
      left: left as i32,
      top: top as i32,
      width,
      height,
    },
    data,
  })
}

struct Painter<'a> {
  font: &'a FontRef<'a>,
  colors: &'a [skrifa::color::Color],
  transforms: Vec<Transform>,
  clips: Vec<Option<Mask>>,
  layers: Vec<(Pixmap, BlendMode)>,
  /// Layers asked for past [`MOST_LAYERS`]: painted into the one below.
  refused: usize,
}

impl Painter<'_> {
  fn transform(&self) -> Transform {
    self.transforms.last().copied().unwrap_or_default()
  }

  fn outline(&self, glyph: GlyphId) -> Option<Path> {
    let mut pen = Pen(PathBuilder::new());
    let outline = self.font.outline_glyphs().get(glyph)?;
    outline
      .draw(
        DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
        &mut pen,
      )
      .ok()?;
    pen.0.finish()?.transform(self.transform())
  }

  /// Clips to `path` within the clip there is. No path is an empty clip.
  fn clip(&mut self, path: Option<Path>) {
    let Some((picture, _)) = self.layers.last() else {
      return;
    };
    let within = self.clips.last().cloned().flatten();
    let mask = Mask::new(picture.width(), picture.height()).map(|empty| match (path, within) {
      (Some(path), Some(mut mask)) => {
        mask.intersect_path(&path, FillRule::Winding, true, Transform::identity());
        mask
      }
      (Some(path), None) => {
        let mut mask = empty;
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        mask
      }
      (None, _) => empty,
    });
    self.clips.push(mask);
  }

  fn color(&self, index: u16, alpha: f32) -> Color {
    let Some(color) = self.colors.get(usize::from(index)) else {
      // The index 0xFFFF is the text's colour, which an emoji has no use for.
      return Color::from_rgba(0.0, 0.0, 0.0, alpha.clamp(0.0, 1.0)).unwrap_or(Color::BLACK);
    };
    let mut color = Color::from_rgba8(color.red, color.green, color.blue, color.alpha);
    color.apply_opacity(alpha.clamp(0.0, 1.0));
    color
  }

  fn stops(&self, stops: &[ColorStop], place: impl Fn(f32) -> f32) -> Vec<GradientStop> {
    stops
      .iter()
      .map(|stop| GradientStop::new(place(stop.offset), self.color(stop.palette_index, stop.alpha)))
      .collect()
  }

  fn shader(&self, brush: &Brush<'_>, transform: Transform) -> Option<Shader<'static>> {
    let point = |point: skrifa::raw::types::Point<f32>| Point::from_xy(point.x, point.y);
    let first = |stops: &[ColorStop]| {
      let stop = stops.first()?;
      Some(Shader::SolidColor(self.color(stop.palette_index, stop.alpha)))
    };
    match brush {
      Brush::Solid { palette_index, alpha } => Some(Shader::SolidColor(self.color(*palette_index, *alpha))),
      Brush::LinearGradient {
        p0,
        p1,
        color_stops,
        extend,
      } => LinearGradient::new(
        point(*p0),
        point(*p1),
        self.stops(color_stops, |at| at),
        spread(*extend),
        transform,
      ),
      Brush::RadialGradient {
        c0,
        r0,
        c1,
        r1,
        color_stops,
        extend,
      } => {
        // The colours run from the larger circle's centre: those between the circles start at the smaller's edge.
        let (inner, outer) = (r0.max(0.0), r1.max(0.0));
        if inner <= outer {
          let place = |at: f32| (inner + at * (outer - inner)) / outer.max(f32::EPSILON);
          let stops = self.stops(color_stops, place);
          RadialGradient::new(point(*c0), point(*c1), outer, stops, spread(*extend), transform)
        } else {
          let place = |at: f32| (inner + at * (outer - inner)) / inner;
          let mut stops = self.stops(color_stops, place);
          stops.reverse();
          RadialGradient::new(point(*c1), point(*c0), inner, stops, spread(*extend), transform)
        }
      }
      Brush::SweepGradient { color_stops, .. } => first(color_stops),
    }
  }

  fn paint(&mut self, path: Option<Path>, shader: Option<Shader<'static>>) {
    let (Some(path), Some(shader)) = (path, shader) else {
      return;
    };
    let clip = self.clips.last().and_then(Option::as_ref);
    if let Some((picture, _)) = self.layers.last_mut() {
      let paint = Paint {
        shader,
        ..Paint::default()
      };
      picture.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), clip);
    }
  }
}

impl ColorPainter for Painter<'_> {
  fn push_transform(&mut self, transform: FontTransform) {
    self.transforms.push(self.transform().pre_concat(row(transform)));
  }

  fn pop_transform(&mut self) {
    self.transforms.pop();
  }

  fn push_clip_glyph(&mut self, glyph: GlyphId) {
    let path = self.outline(glyph);
    self.clip(path);
  }

  fn push_clip_box(&mut self, clip: BoundingBox) {
    let path = Rect::from_ltrb(clip.x_min, clip.y_min, clip.x_max, clip.y_max)
      .and_then(|area| PathBuilder::from_rect(area).transform(self.transform()));
    self.clip(path);
  }

  fn pop_clip(&mut self) {
    self.clips.pop();
  }

  fn fill(&mut self, brush: Brush<'_>) {
    let all = self
      .layers
      .last()
      .and_then(|(picture, _)| Rect::from_xywh(0.0, 0.0, picture.width() as f32, picture.height() as f32))
      .map(PathBuilder::from_rect);
    let shader = self.shader(&brush, self.transform());
    self.paint(all, shader);
  }

  fn fill_glyph(&mut self, glyph: GlyphId, brush_transform: Option<FontTransform>, brush: Brush<'_>) {
    let transform = brush_transform.map_or(self.transform(), |brush| self.transform().pre_concat(row(brush)));
    let (path, shader) = (self.outline(glyph), self.shader(&brush, transform));
    self.paint(path, shader);
  }

  fn push_layer(&mut self, mode: CompositeMode) {
    let below = self
      .layers
      .last()
      .map(|(picture, _)| (picture.width(), picture.height()));
    match below.and_then(|(width, height)| Pixmap::new(width, height)) {
      Some(picture) if self.layers.len() < MOST_LAYERS => self.layers.push((picture, blend(mode))),
      _ => self.refused += 1,
    }
  }

  fn pop_layer(&mut self) {
    if self.refused > 0 {
      self.refused -= 1;
      return;
    }
    if self.layers.len() < 2 {
      return;
    }
    let clip = self.clips.last().and_then(Option::as_ref);
    if let Some((picture, blend_mode)) = self.layers.pop()
      && let Some((below, _)) = self.layers.last_mut()
    {
      let paint = PixmapPaint {
        blend_mode,
        ..PixmapPaint::default()
      };
      below.draw_pixmap(0, 0, picture.as_ref(), &paint, Transform::identity(), clip);
    }
  }
}

struct Pen(PathBuilder);

impl OutlinePen for Pen {
  fn move_to(&mut self, x: f32, y: f32) {
    self.0.move_to(x, y);
  }

  fn line_to(&mut self, x: f32, y: f32) {
    self.0.line_to(x, y);
  }

  fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
    self.0.quad_to(cx, cy, x, y);
  }

  fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
    self.0.cubic_to(cx0, cy0, cx1, cy1, x, y);
  }

  fn close(&mut self) {
    self.0.close();
  }
}

fn row(transform: FontTransform) -> Transform {
  Transform::from_row(
    transform.xx,
    transform.yx,
    transform.xy,
    transform.yy,
    transform.dx,
    transform.dy,
  )
}

fn spread(extend: Extend) -> SpreadMode {
  match extend {
    Extend::Repeat => SpreadMode::Repeat,
    Extend::Reflect => SpreadMode::Reflect,
    _ => SpreadMode::Pad,
  }
}

fn blend(mode: CompositeMode) -> BlendMode {
  match mode {
    CompositeMode::Clear => BlendMode::Clear,
    CompositeMode::Src => BlendMode::Source,
    CompositeMode::Dest => BlendMode::Destination,
    CompositeMode::DestOver => BlendMode::DestinationOver,
    CompositeMode::SrcIn => BlendMode::SourceIn,
    CompositeMode::DestIn => BlendMode::DestinationIn,
    CompositeMode::SrcOut => BlendMode::SourceOut,
    CompositeMode::DestOut => BlendMode::DestinationOut,
    CompositeMode::SrcAtop => BlendMode::SourceAtop,
    CompositeMode::DestAtop => BlendMode::DestinationAtop,
    CompositeMode::Xor => BlendMode::Xor,
    CompositeMode::Plus => BlendMode::Plus,
    CompositeMode::Screen => BlendMode::Screen,
    CompositeMode::Overlay => BlendMode::Overlay,
    CompositeMode::Darken => BlendMode::Darken,
    CompositeMode::Lighten => BlendMode::Lighten,
    CompositeMode::ColorDodge => BlendMode::ColorDodge,
    CompositeMode::ColorBurn => BlendMode::ColorBurn,
    CompositeMode::HardLight => BlendMode::HardLight,
    CompositeMode::SoftLight => BlendMode::SoftLight,
    CompositeMode::Difference => BlendMode::Difference,
    CompositeMode::Exclusion => BlendMode::Exclusion,
    CompositeMode::Multiply => BlendMode::Multiply,
    CompositeMode::HslHue => BlendMode::Hue,
    CompositeMode::HslSaturation => BlendMode::Saturation,
    CompositeMode::HslColor => BlendMode::Color,
    CompositeMode::HslLuminosity => BlendMode::Luminosity,
    _ => BlendMode::SourceOver,
  }
}

#[cfg(test)]
mod tests {
  use cosmic_text::Shaping;
  use swash::scale::ScaleContext;

  use super::*;
  use crate::{
    app::glyph_engine::{GlyphEngine, direction::ShapeMarked, render_glyph_image},
    layout::text_style::TextStyle,
  };

  /// Letters of a square em: `A` is a red square with a blue one over its top right quarter, `B` runs from red on the
  /// left to blue on the right, `C` from red in the middle to blue at the edge, `D` is green where that quarter is, and
  /// `E` is an outline with no graph. Made by `generate.py` beside it.
  const COLOR_PROBE: &[u8] = include_bytes!("../../../tests/assets/color_probe/LurqColorProbe-Regular.ttf");
  const SIDE: usize = 40;

  fn letter(letter: char) -> Option<SwashImage> {
    let font = FontRef::new(COLOR_PROBE).unwrap();
    let glyph = font.charmap().map(letter).unwrap();
    draw_at(&font, glyph.to_u32() as u16, SIDE as f32)
  }

  /// The pixel `x` from the left and `y` from the top.
  fn pixel(image: &SwashImage, x: usize, y: usize) -> [u8; 4] {
    let at = (y * SIDE + x) * 4;
    image.data[at..at + 4].try_into().unwrap()
  }

  #[test]
  fn layers_lie_over_each_other_upright_in_the_fonts_colours() {
    let image = letter('A').unwrap();
    let placement = image.placement;
    assert_eq!((placement.left, placement.top), (0, SIDE as i32));
    assert_eq!((placement.width, placement.height), (SIDE as u32, SIDE as u32));
    assert_eq!(pixel(&image, 30, 10), [0, 0, 255, 255], "the top right quarter");
    for (x, y) in [(10, 10), (10, 30), (30, 30)] {
      assert_eq!(pixel(&image, x, y), [255, 0, 0, 255], "at {x}, {y}");
    }
  }

  #[test]
  fn gradients_run_the_way_the_font_says() {
    let along = letter('B').unwrap();
    let [left, right] = [pixel(&along, 2, 20), pixel(&along, 37, 20)];
    assert!(left[0] > 220 && left[2] < 35, "red on the left: {left:?}");
    assert!(right[2] > 220 && right[0] < 35, "blue on the right: {right:?}");
    let around = letter('C').unwrap();
    let [middle, edge] = [pixel(&around, 20, 20), pixel(&around, 1, 20)];
    assert!(middle[0] > 220 && middle[2] < 35, "red in the middle: {middle:?}");
    assert!(edge[2] > 220 && edge[0] < 35, "blue at the edge: {edge:?}");
  }

  #[test]
  fn a_layer_is_composited_with_what_is_below_it() {
    let image = letter('D').unwrap();
    assert_eq!(pixel(&image, 30, 10), [0, 255, 0, 255], "inside the shape below");
    assert_eq!(pixel(&image, 10, 30), [0, 0, 0, 0], "outside it");
  }

  #[test]
  fn a_text_of_the_font_is_drawn_in_colour() {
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
    buffer.set_text("AE", &attrs, Shaping::Advanced, None);
    buffer.shape_marked(&mut engine.font_system);
    let keys: Vec<_> = buffer
      .layout_runs()
      .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.physical((0.0, 0.0), 1.0).cache_key))
      .collect();
    let mut context = ScaleContext::new();
    let contents: Vec<_> = keys
      .iter()
      .map(|key| {
        let font = engine.font_system.get_font(key.font_id, key.font_weight).unwrap();
        render_glyph_image(&mut context, &font, *key).unwrap().content
      })
      .collect();
    assert_eq!(contents, [SwashContent::Color, SwashContent::Mask]);
    engine.buffer_pool.push(buffer);
  }

  #[test]
  fn an_outline_has_no_graph() {
    assert!(letter('E').is_none());
  }
}
