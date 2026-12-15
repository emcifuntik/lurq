//! lurq's canvas from JS (design/js-bindings.md §19): `<Canvas paint={(c) => ...} />`, where `c` is the canvas's 2D
//! context, drawn on as a browser's is: `c.fillStyle = "#f60"`, `c.fillRect(0, 0, 40, 40)`, `c.arc(..)`, `c.fill()`.

use std::cell::RefCell;

use lurq::{
  canvas::{ArcDirection, BlendMode, CanvasFont, Context2D, FillRule, LineCap, LineJoin, TextAlign, TextBaseline},
  layout::text_style::FontWeight,
  node::transform::Transform2D,
};
use rquickjs::{Class, Ctx, Exception, JsLifetime, Object, Value, class::Trace};

/// The 2D context of a canvas being painted, as JS draws through it. What it was given of its styles is kept, for JS
/// to read back as it wrote them.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "CanvasContext")]
pub(crate) struct CanvasContextObject {
  #[qjs(skip_trace)]
  context: Context2D,
  #[qjs(skip_trace)]
  written: RefCell<Written>,
}

#[derive(Default)]
struct Written {
  fill: String,
  stroke: String,
  font: String,
}

pub(crate) fn context_to_js<'js>(js: &Ctx<'js>, context: Context2D) -> rquickjs::Result<Value<'js>> {
  let written = Written {
    fill: "#000000".into(),
    stroke: "#000000".into(),
    font: "10px sans-serif".into(),
  };
  Ok(
    Class::instance(
      js.clone(),
      CanvasContextObject {
        context,
        written: RefCell::new(written),
      },
    )?
    .into_value(),
  )
}

fn rule(rule: Option<String>) -> FillRule {
  match rule.as_deref() {
    Some("evenodd") => FillRule::EvenOdd,
    _ => FillRule::NonZero,
  }
}

fn failed(js: &Ctx<'_>, what: &str, why: impl std::fmt::Debug) -> rquickjs::Error {
  Exception::throw_message(js, &format!("{what}: {why:?}"))
}

/// `"bold 16px Inter"`, `"14px sans-serif"`: a CSS font's weight, size and family.
fn font_of(text: &str) -> Option<CanvasFont> {
  let mut weight = FontWeight::Normal;
  let mut size = None;
  let mut family = Vec::new();
  for word in text.split_whitespace() {
    if size.is_some() {
      family.push(word);
      continue;
    }
    match word {
      "bold" => weight = FontWeight::Bold,
      "normal" | "italic" => {}
      word => {
        if let Some(px) = word.strip_suffix("px").and_then(|px| px.parse::<f32>().ok()) {
          size = Some(px);
        } else if let Ok(number) = word.parse::<u16>() {
          weight = FontWeight::Numeric(number);
        }
      }
    }
  }
  let family = family.join(" ");
  let family = family.trim_matches(|c| c == '"' || c == '\'');
  let mut font = CanvasFont::new(if family.is_empty() { "sans-serif" } else { family }, size?);
  font.weight = weight;
  Some(font)
}

#[rquickjs::methods]
impl CanvasContextObject {
  /// The canvas's size in logical pixels.
  pub fn size<'js>(&self, js: Ctx<'js>) -> rquickjs::Result<Object<'js>> {
    let size = self.context.canvas().size();
    let object = Object::new(js)?;
    object.set("width", size.width)?;
    object.set("height", size.height)?;
    Ok(object)
  }

  pub fn save(&self) {
    self.context.save();
  }

  pub fn restore(&self) {
    self.context.restore();
  }

  pub fn reset(&self) {
    self.context.reset();
  }

  pub fn clear(&self) {
    self.context.clear();
  }

  #[qjs(get, rename = "fillStyle")]
  pub fn fill_style(&self) -> String {
    self.written.borrow().fill.clone()
  }

  #[qjs(set, rename = "fillStyle")]
  pub fn set_fill_style(&self, style: String) {
    self.context.set_fill_style(style.as_str());
    self.written.borrow_mut().fill = style;
  }

  #[qjs(get, rename = "strokeStyle")]
  pub fn stroke_style(&self) -> String {
    self.written.borrow().stroke.clone()
  }

  #[qjs(set, rename = "strokeStyle")]
  pub fn set_stroke_style(&self, style: String) {
    self.context.set_stroke_style(style.as_str());
    self.written.borrow_mut().stroke = style;
  }

  #[qjs(get, rename = "globalAlpha")]
  pub fn global_alpha(&self) -> f32 {
    self.context.global_alpha()
  }

  #[qjs(set, rename = "globalAlpha")]
  pub fn set_global_alpha(&self, alpha: f32) {
    self.context.set_global_alpha(alpha);
  }

  #[qjs(set, rename = "globalCompositeOperation")]
  pub fn set_global_composite_operation(&self, operation: String) {
    let blend = match operation.as_str() {
      "darken" => BlendMode::Darken,
      "multiply" => BlendMode::Multiply,
      "lighten" => BlendMode::Lighten,
      "screen" => BlendMode::Screen,
      "overlay" => BlendMode::Overlay,
      "color-dodge" => BlendMode::ColorDodge,
      "color-burn" => BlendMode::ColorBurn,
      "hard-light" => BlendMode::HardLight,
      "soft-light" => BlendMode::SoftLight,
      "difference" => BlendMode::Difference,
      "exclusion" => BlendMode::Exclusion,
      "hue" => BlendMode::Hue,
      "saturation" => BlendMode::Saturation,
      "color" => BlendMode::Color,
      "luminosity" => BlendMode::Luminosity,
      _ => BlendMode::Normal,
    };
    self.context.set_global_composite_operation(blend);
  }

  #[qjs(get, rename = "lineWidth")]
  pub fn line_width(&self) -> f32 {
    self.context.line_width()
  }

  #[qjs(set, rename = "lineWidth")]
  pub fn set_line_width(&self, width: f32) {
    self.context.set_line_width(width);
  }

  #[qjs(set, rename = "lineCap")]
  pub fn set_line_cap(&self, cap: String) {
    self.context.set_line_cap(match cap.as_str() {
      "round" => LineCap::Round,
      "square" => LineCap::Square,
      _ => LineCap::Butt,
    });
  }

  #[qjs(set, rename = "lineJoin")]
  pub fn set_line_join(&self, join: String) {
    self.context.set_line_join(match join.as_str() {
      "round" => LineJoin::Round,
      "bevel" => LineJoin::Bevel,
      _ => LineJoin::Miter,
    });
  }

  #[qjs(get, rename = "miterLimit")]
  pub fn miter_limit(&self) -> f32 {
    self.context.miter_limit()
  }

  #[qjs(set, rename = "miterLimit")]
  pub fn set_miter_limit(&self, limit: f32) {
    self.context.set_miter_limit(limit);
  }

  #[qjs(rename = "setLineDash")]
  pub fn set_line_dash(&self, dash: Vec<f32>) {
    self.context.set_line_dash(&dash);
  }

  #[qjs(rename = "getLineDash")]
  pub fn get_line_dash(&self) -> Vec<f32> {
    self.context.line_dash()
  }

  #[qjs(set, rename = "lineDashOffset")]
  pub fn set_line_dash_offset(&self, offset: f32) {
    self.context.set_line_dash_offset(offset);
  }

  #[qjs(get, rename = "font")]
  pub fn font(&self) -> String {
    self.written.borrow().font.clone()
  }

  #[qjs(set, rename = "font")]
  pub fn set_font(&self, font: String) {
    if let Some(parsed) = font_of(&font) {
      self.context.set_font(parsed);
      self.written.borrow_mut().font = font;
    }
  }

  #[qjs(set, rename = "textAlign")]
  pub fn set_text_align(&self, align: String) {
    self.context.set_text_align(match align.as_str() {
      "center" => TextAlign::Center,
      "right" | "end" => TextAlign::Right,
      _ => TextAlign::Left,
    });
  }

  #[qjs(set, rename = "textBaseline")]
  pub fn set_text_baseline(&self, baseline: String) {
    self.context.set_text_baseline(match baseline.as_str() {
      "top" | "hanging" => TextBaseline::Top,
      "middle" => TextBaseline::Middle,
      "bottom" | "ideographic" => TextBaseline::Bottom,
      _ => TextBaseline::Alphabetic,
    });
  }

  #[qjs(rename = "setTransform")]
  pub fn set_transform(&self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
    self.context.set_transform(Transform2D {
      a,
      b,
      c,
      d,
      tx: e,
      ty: f,
    });
  }

  #[qjs(rename = "resetTransform")]
  pub fn reset_transform(&self) {
    self.context.reset_transform();
  }

  pub fn transform(&self, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32) {
    self.context.transform(Transform2D {
      a,
      b,
      c,
      d,
      tx: e,
      ty: f,
    });
  }

  pub fn translate(&self, x: f32, y: f32) {
    self.context.translate(x, y);
  }

  pub fn scale(&self, x: f32, y: f32) {
    self.context.scale(x, y);
  }

  pub fn rotate(&self, radians: f32) {
    self.context.rotate(radians);
  }

  #[qjs(rename = "beginPath")]
  pub fn begin_path(&self) {
    self.context.begin_path();
  }

  #[qjs(rename = "closePath")]
  pub fn close_path(&self) {
    self.context.close_path();
  }

  #[qjs(rename = "moveTo")]
  pub fn move_to(&self, x: f32, y: f32) {
    self.context.move_to(x, y);
  }

  #[qjs(rename = "lineTo")]
  pub fn line_to(&self, x: f32, y: f32) {
    self.context.line_to(x, y);
  }

  #[qjs(rename = "quadraticCurveTo")]
  pub fn quadratic_curve_to(&self, cx: f32, cy: f32, x: f32, y: f32) {
    self.context.quadratic_curve_to(cx, cy, x, y);
  }

  #[qjs(rename = "bezierCurveTo")]
  pub fn bezier_curve_to(&self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
    self.context.bezier_curve_to(ax, ay, bx, by, x, y);
  }

  pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) {
    self.context.rect(x, y, w, h);
  }

  #[qjs(rename = "roundRect")]
  pub fn round_rect(&self, js: Ctx<'_>, x: f32, y: f32, w: f32, h: f32, r: f32) -> rquickjs::Result<()> {
    self
      .context
      .round_rect(x, y, w, h, r)
      .map_err(|why| failed(&js, "roundRect", why))
  }

  pub fn arc(
    &self,
    js: Ctx<'_>,
    x: f32,
    y: f32,
    r: f32,
    start: f32,
    end: f32,
    counter: rquickjs::function::Opt<bool>,
  ) -> rquickjs::Result<()> {
    let direction = if counter.0.unwrap_or(false) {
      ArcDirection::CounterClockwise
    } else {
      ArcDirection::Clockwise
    };
    self
      .context
      .arc(x, y, r, start, end, direction)
      .map_err(|why| failed(&js, "arc", why))
  }

  #[allow(clippy::too_many_arguments)]
  pub fn ellipse(
    &self,
    js: Ctx<'_>,
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    rotation: f32,
    start: f32,
    end: f32,
    counter: rquickjs::function::Opt<bool>,
  ) -> rquickjs::Result<()> {
    let direction = if counter.0.unwrap_or(false) {
      ArcDirection::CounterClockwise
    } else {
      ArcDirection::Clockwise
    };
    self
      .context
      .ellipse(x, y, rx, ry, rotation, start, end, direction)
      .map_err(|why| failed(&js, "ellipse", why))
  }

  #[qjs(rename = "arcTo")]
  pub fn arc_to(&self, js: Ctx<'_>, x1: f32, y1: f32, x2: f32, y2: f32, r: f32) -> rquickjs::Result<()> {
    self
      .context
      .arc_to(x1, y1, x2, y2, r)
      .map_err(|why| failed(&js, "arcTo", why))
  }

  #[qjs(rename = "fillRect")]
  pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32) {
    self.context.fill_rect(x, y, w, h);
  }

  #[qjs(rename = "strokeRect")]
  pub fn stroke_rect(&self, x: f32, y: f32, w: f32, h: f32) {
    self.context.stroke_rect(x, y, w, h);
  }

  #[qjs(rename = "clearRect")]
  pub fn clear_rect(&self, x: f32, y: f32, w: f32, h: f32) {
    self.context.clear_rect(x, y, w, h);
  }

  /// Fills the path: `"nonzero"` (the default) or `"evenodd"`.
  pub fn fill(&self, rule_given: rquickjs::function::Opt<String>) {
    self.context.fill_with_rule(rule(rule_given.0));
  }

  pub fn stroke(&self) {
    self.context.stroke();
  }

  pub fn clip(&self, rule_given: rquickjs::function::Opt<String>) {
    self.context.clip_with_rule(rule(rule_given.0));
  }

  #[qjs(rename = "isPointInPath")]
  pub fn is_point_in_path(&self, x: f32, y: f32, rule_given: rquickjs::function::Opt<String>) -> bool {
    self.context.is_point_in_path(x, y, rule(rule_given.0))
  }

  #[qjs(rename = "isPointInStroke")]
  pub fn is_point_in_stroke(&self, x: f32, y: f32) -> bool {
    self.context.is_point_in_stroke(x, y)
  }

  #[qjs(rename = "fillText")]
  pub fn fill_text(&self, js: Ctx<'_>, text: String, x: f32, y: f32) -> rquickjs::Result<()> {
    self
      .context
      .fill_text(&text, x, y)
      .map_err(|why| failed(&js, "fillText", why))
  }

  /// The text's width as it would be drawn, and how far it reaches above and below its baseline.
  #[qjs(rename = "measureText")]
  pub fn measure_text<'js>(&self, js: Ctx<'js>, text: String) -> rquickjs::Result<Object<'js>> {
    let metrics = self
      .context
      .measure_text(&text)
      .map_err(|why| failed(&js, "measureText", why))?;
    let object = Object::new(js)?;
    object.set("width", metrics.width)?;
    object.set("actualBoundingBoxAscent", metrics.actual_bounding_box_ascent)?;
    object.set("actualBoundingBoxDescent", metrics.actual_bounding_box_descent)?;
    object.set("actualBoundingBoxLeft", metrics.actual_bounding_box_left)?;
    object.set("actualBoundingBoxRight", metrics.actual_bounding_box_right)?;
    Ok(object)
  }
}
