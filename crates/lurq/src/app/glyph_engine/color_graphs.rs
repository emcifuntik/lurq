//! Glyphs kept as a graph of filled shapes: version 1 of a font's `COLR` table.
//!
//! swash reads the flat layers of version 0 and colour bitmaps, and gives nothing for such a glyph: a text had the room
//! of the emoji and no emoji in it. Noto Color Emoji is made so in its newer builds, Android's own among them. Here
//! skrifa walks the graph and tiny-skia paints it, into an image of the shape swash gives.
//!
//! Two things are painted simpler than the format says, for tiny-skia has no shader for them: a sweep gradient is the
//! mean of its colours, and of a gradient between two circles that share no centre the smaller is taken for a point.

use cosmic_text::{CacheKey, CacheKeyFlags, Font, SwashContent, SwashImage};
use skrifa::{
  FontRef, GlyphId, MetadataProvider,
  color::{Brush, ColorGlyphFormat, ColorPainter, ColorStop, CompositeMode, Extend, Transform as FontTransform},
  instance::{Location, LocationRef, Size},
  metrics::BoundingBox,
  outline::{DrawSettings, OutlinePen},
  raw::types::Tag,
};
use swash::zeno::{Angle, Placement, Transform as SwashTransform};
use tiny_skia::{
  BlendMode, Color, FillRule, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Point,
  RadialGradient, Rect, Shader, SpreadMode, Transform,
};

/// The largest side of a glyph's bitmap, in pixels.
const LARGEST: f32 = 2048.0;
/// How many layers may be open at once. A layer is a bitmap of the glyph's size.
const MOST_LAYERS: usize = 16;

/// What the palette index 0xFFFF, the text's own colour, is painted with. The picture is kept for texts of every
/// colour, so it is one that is seen on a light and on a dark ground.
const TEXT_COLOR: (u8, u8, u8) = (128, 128, 128);
const WGHT: Tag = Tag::new(b"wght");

/// The glyph `key` names, at its place between the pixels, slanted when the key says so and then transformed as an
/// outline of swash is. `None` for one with no graph, and for a font that is one of a collection.
pub(crate) fn draw(font: &Font, key: CacheKey, transform: Option<SwashTransform>) -> Option<SwashImage> {
  let transform = transform.unwrap_or(SwashTransform::IDENTITY);
  let placed = if key.flags.contains(CacheKeyFlags::FAKE_ITALIC) {
    SwashTransform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0)).then(&transform)
  } else {
    transform
  };
  let placed = Transform::from_row(placed.xx, placed.xy, placed.yx, placed.yy, placed.x, placed.y)
    .post_translate(key.x_bin.as_float(), key.y_bin.as_float());
  let font = FontRef::new(font.data()).ok()?;
  // Only the weight is set, as in `scaler::unhinted_scaler`.
  let location = font.axes().location([(WGHT, f32::from(key.font_weight.0))]);
  draw_at(
    &font,
    key.glyph_id,
    f32::from_bits(key.font_size_bits),
    &location,
    placed,
  )
}

/// The glyph at `size` pixels, straight RGBA; `None` when the font has no graph for it. `placed` moves it in pixels,
/// up from the baseline.
fn draw_at(font: &FontRef<'_>, glyph: u16, size: f32, location: &Location, placed: Transform) -> Option<SwashImage> {
  let glyph = GlyphId::from(glyph);
  let graph = font.color_glyphs().get_with_format(glyph, ColorGlyphFormat::ColrV1)?;
  let location = LocationRef::from(location);
  let metrics = font.metrics(Size::unscaled(), location);
  let scale = size / f32::from(metrics.units_per_em);
  let placed = placed.pre_scale(scale, scale);
  let bounds = graph.bounding_box(location, Size::unscaled()).or(metrics.bounds)?;
  let bounds = Rect::from_ltrb(bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max)?.transform(placed)?;
  // The axis goes up here: the bottom of this rectangle is the picture's top.
  let (left, top) = (bounds.left().floor(), bounds.bottom().ceil());
  let width = bounds.right().ceil() - left;
  let height = top - bounds.top().floor();
  if !(1.0..=LARGEST).contains(&width) || !(1.0..=LARGEST).contains(&height) {
    return None;
  }
  let (width, height) = (width as u32, height as u32);
  let palettes = font.color_palettes();
  let palette = palettes.get(0)?;
  let mut painter = Painter {
    font,
    location,
    colors: palette.colors(),
    transforms: vec![placed.post_concat(Transform::from_row(1.0, 0.0, 0.0, -1.0, -left, top))],
    clips: Vec::new(),
    layers: vec![(Pixmap::new(width, height)?, BlendMode::SourceOver)],
    refused: 0,
  };
  graph.paint(location, &mut painter).ok()?;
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
  location: LocationRef<'a>,
  colors: &'a [skrifa::color::Color],
  transforms: Vec<Transform>,
  /// `None` is no clip: outside every shape, and at the start of a layer, which is clipped as it is laid down.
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
      .draw(DrawSettings::unhinted(Size::unscaled(), self.location), &mut pen)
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
    let mut color = match self.colors.get(usize::from(index)) {
      Some(color) => Color::from_rgba8(color.red, color.green, color.blue, color.alpha),
      None => Color::from_rgba8(TEXT_COLOR.0, TEXT_COLOR.1, TEXT_COLOR.2, u8::MAX),
    };
    color.apply_opacity(alpha.clamp(0.0, 1.0));
    color
  }

  fn stops(&self, stops: &[ColorStop], place: impl Fn(f32) -> f32) -> Vec<GradientStop> {
    stops
      .iter()
      .map(|stop| GradientStop::new(place(stop.offset), self.color(stop.palette_index, stop.alpha)))
      .collect()
  }

  /// The mean of the stops' colours. It is the same whichever way round the stops are.
  fn mean(&self, stops: &[ColorStop]) -> Option<Color> {
    let share = 1.0 / stops.len() as f32;
    let sum = stops.iter().fold([0.0; 4], |sum, stop| {
      let color = self.color(stop.palette_index, stop.alpha);
      let parts = [color.red(), color.green(), color.blue(), color.alpha()];
      std::array::from_fn(|part| sum[part] + parts[part] * share)
    });
    let [red, green, blue, alpha] = sum.map(|part: f32| part.clamp(0.0, 1.0));
    if stops.is_empty() {
      return None;
    }
    Color::from_rgba(red, green, blue, alpha)
  }

  /// The gradient between two circles of one centre that goes on past them: the radius after which its colours come
  /// again, and the colours from the centre to there.
  fn rings(&self, stops: &[ColorStop], inner: f32, outer: f32, extend: Extend) -> (Vec<GradientStop>, f32) {
    let mut colors: Vec<_> = stops
      .iter()
      .map(|stop| (stop.offset.clamp(0.0, 1.0), self.color(stop.palette_index, stop.alpha)))
      .collect();
    if inner > outer {
      colors.reverse();
      colors.iter_mut().for_each(|(at, _)| *at = 1.0 - *at);
    }
    if let (Some(&(_, first)), Some(&(_, last))) = (colors.first(), colors.last()) {
      colors.insert(0, (0.0, first));
      colors.push((1.0, last));
    }
    let mut period = (outer - inner).abs();
    if extend == Extend::Reflect {
      let back: Vec<_> = colors.iter().rev().map(|&(at, color)| (2.0 - at, color)).collect();
      colors.extend(back);
      colors.iter_mut().for_each(|(at, _)| *at /= 2.0);
      period *= 2.0;
    }
    // The pattern starts at the smaller circle, so the centre is somewhere inside of it.
    let shift = (inner.min(outer) / period).fract();
    let laid: Vec<_> = [shift - 1.0, shift]
      .into_iter()
      .flat_map(|start| colors.iter().map(move |&(at, color)| (start + at, color)))
      .collect();
    let holds = |place: f32| move |pair: &&[(f32, Color)]| pair[0].0 <= place && place <= pair[1].0;
    let first = laid.windows(2).rfind(holds(0.0)).map(|pair| between(pair, 0.0));
    let last = laid.windows(2).find(holds(1.0)).map(|pair| between(pair, 1.0));
    let inside = laid.iter().copied().filter(|(at, _)| (0.0..=1.0).contains(at));
    let stops = (first.map(|color| (0.0, color)).into_iter())
      .chain(inside)
      .chain(last.map(|color| (1.0, color)))
      .map(|(at, color)| GradientStop::new(at, color))
      .collect();
    (stops, period)
  }

  fn shader(&self, brush: &Brush<'_>, transform: Transform) -> Option<Shader<'static>> {
    let point = |point: skrifa::raw::types::Point<f32>| Point::from_xy(point.x, point.y);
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
        let (inner, outer) = (r0.max(0.0), r1.max(0.0));
        if c0 == c1 && *extend != Extend::Pad && (outer - inner).abs() > f32::EPSILON {
          let (stops, period) = self.rings(color_stops, inner, outer, *extend);
          return RadialGradient::new(point(*c0), point(*c0), period, stops, SpreadMode::Repeat, transform);
        }
        // The colours run from the larger circle's centre: those between the circles start at the smaller's edge.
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
      Brush::SweepGradient { color_stops, .. } => self.mean(color_stops).map(Shader::SolidColor),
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
      Some(picture) if self.layers.len() < MOST_LAYERS => {
        self.layers.push((picture, blend(mode)));
        self.clips.push(None);
      }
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
    self.clips.pop();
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

/// The colour at `place` between two stops.
fn between(pair: &[(f32, Color)], place: f32) -> Color {
  let [(from, start), (to, end)] = [pair[0], pair[1]];
  if to <= from {
    return end;
  }
  let part = (place - from) / (to - from);
  let mix = |start: f32, end: f32| (start + (end - start) * part).clamp(0.0, 1.0);
  Color::from_rgba(
    mix(start.red(), end.red()),
    mix(start.green(), end.green()),
    mix(start.blue(), end.blue()),
    mix(start.alpha(), end.alpha()),
  )
  .unwrap_or(end)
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
mod tests;
