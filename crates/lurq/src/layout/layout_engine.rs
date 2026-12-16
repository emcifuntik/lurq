use std::{
  cell::{Cell, RefCell},
  sync::Arc,
};

#[cfg(feature = "perf_profile")]
use crate::time::{Duration, Instant};
use crate::{
  app::{
    ctx::{ModalSpec, OverlaySpec},
    glyph_engine::GlyphEngine,
    theme::{
      CaretHeight, CaretMode, PaletteColor, Theme, ThemeBorderSizes, ThemeCaret, ThemePalette, ThemeRadii,
      ThemeShadows, ThemeSpacing, ThemeTypography,
    },
  },
  core::{ElementRect, ElementRef, NodeId},
  layout::{
    Alignment, Constraints, Offset, Size, StackAlignment,
    layout_kind::{
      FlexWrap, FrameConstraints, Justify, LayoutKind, Overflow, Position, ScrollAxis, ScrollDirection, ScrollState,
      ShrinkLimit,
    },
    layout_result::{ChildLayout, LayoutResult, Reach, SubtreeHolds},
    quad::{ClipRect, Quad, QuadContent},
    scrollbar::{ScrollBarPlacement, ScrollBarStyle, ScrollBarVisibility},
    text_style::TextStyle,
  },
  node::{
    CheckboxStyle,
    border::{BorderPlacement, BorderRadius, ResolvedBorder, ResolvedBorders},
    color::Color,
    dimension::Dimension,
    node::{Node, SyntheticNodeRole},
    node_kind::{NodeKind, SelectState, SliderPartRect, TextInputOverflow, TextInputState, TextOverflow},
    padding::Padding,
    slider_style::{SliderOrientation, SliderPartStyle},
    transform::Transform2D,
  },
};

mod box_shadow_quads;
pub(crate) mod control_fill;
pub(crate) mod direction_scope;
mod flex_shrink;
mod foreground;
mod glass_quads;
mod grid_layout;
pub(crate) mod inline_links;
mod input_gutter;
mod input_layout;
mod input_marks;
#[cfg(feature = "markdown")]
mod input_objects;
pub(crate) mod input_token_layout;
mod input_token_quads;
#[cfg(feature = "perf_profile")]
mod layout_trace;
mod line_limit;
mod opacity_groups;
mod outline_quads;
mod scrollbar_quads;
mod select_quads;
mod selection_layout;
#[cfg(feature = "screenshot")]
mod sensitive_quads;
mod shrink_distribution;
mod shrink_floors;
mod shrink_sharing;
#[cfg(feature = "markdown")]
mod styled_input_layout;
mod text_decorations;
mod text_highlights;
mod text_input_quads;
mod text_layout_output;
pub(crate) mod text_objects;
mod theme_scope;
mod track_layout;
mod typeset_text;

use direction_scope::{LayerScope, from_left};
use flex_shrink::{
  DroppedRoom, FlexShrinkLine, FreeRoom, GROWN_TOLERANCE, LineOverflow, give_way_factor, grows_and_gives_way,
  main_size, occupies_line, others_give_way, placed_over_line, takes_no_room,
};
pub(crate) use selection_layout::painted_max_width;
pub(crate) use text_layout_output::TextLayoutOutput;
use text_layout_output::{TextInputOutput, TextOutput};

const DEFAULT_CHECKBOX_WIDTH: f32 = 18.0;
const DEFAULT_CHECKBOX_HEIGHT: f32 = 18.0;
const DEFAULT_SLIDER_WIDTH: f32 = 120.0;
const DEFAULT_SLIDER_HEIGHT: f32 = 20.0;
const DEFAULT_SLIDER_THUMB_MIN_SIZE: f32 = 12.0;
const DEFAULT_TEXT_INPUT_WIDTH: f32 = 120.0;
const DEFAULT_SELECT_WIDTH: f32 = 160.0;
const DEFAULT_SELECT_HEIGHT: f32 = 32.0;
#[cfg(feature = "raster")]
const DEFAULT_RESOURCE_WIDTH: f32 = 0.0;
#[cfg(feature = "raster")]
const DEFAULT_RESOURCE_HEIGHT: f32 = 0.0;
const DEFAULT_QUAD_OPACITY: f32 = 1.0;
#[cfg(feature = "perf_profile")]
const SLOW_LAYOUT_NODE_THRESHOLD: Duration = Duration::from_millis(4);

#[cfg(feature = "perf_profile")]
fn layout_kind_profile_name(kind: &LayoutKind) -> &'static str {
  match kind {
    LayoutKind::Leaf => "leaf",
    LayoutKind::Row { .. } => "row",
    LayoutKind::Column { .. } => "column",
    LayoutKind::Stack { .. } => "stack",
    LayoutKind::Grid(_) => "grid",
    LayoutKind::LogicalModifier => "logical_modifier",
    LayoutKind::ScrollModifier { .. } => "scroll_modifier",
  }
}

const DEFAULT_TRANSPARENT_COLOR: Color = Color::new(0, 0, 0, 0);
const DEFAULT_TEXT_SELECTION_COLOR: Color = Color::new(191, 219, 254, 255);
/// The room a text input keeps for its caret where it is as wide as its text, and the width of what stands for
/// the caret to an overlay, in logical pixels. The caret itself is as wide as the theme says
/// ([`ThemeCaret::width`]).
const TEXT_INPUT_CARET_WIDTH: f32 = 1.0;
fn text_input_display_style<'a>(
  state: &crate::node::node_kind::TextInputState,
  style: &'a TextStyle,
  placeholder_style: Option<&'a TextStyle>,
) -> &'a TextStyle {
  if state.is_showing_placeholder() {
    placeholder_style.unwrap_or(style)
  } else {
    style
  }
}

fn text_input_vertical_offset(state: &TextInputState, height: f32) -> f32 {
  if state.overflow() == TextInputOverflow::Scroll {
    ((height - state.caret_height()).max(0.0)) * 0.5
  } else if state.is_document() {
    // A document in a box higher than its text stands in the middle of it, as a text that is read does.
    state
      .token_layout()
      .map_or(0.0, |layout| ((height - layout.size.height).max(0.0)) * 0.5)
  } else {
    0.0
  }
}

fn bounded_text_width(width: f32) -> bool {
  width.is_finite() && width < f32::MAX
}

fn constraints_are_tight(constraints: Constraints) -> bool {
  constraints.min_width == constraints.max_width && constraints.min_height == constraints.max_height
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ResolvedPadding {
  pub(crate) left: f32,
  pub(crate) top: f32,
  pub(crate) right: f32,
  pub(crate) bottom: f32,
}

#[derive(Clone)]
struct ChildLayoutOverride {
  constraints: Constraints,
  result: Arc<LayoutResult>,
}

#[derive(Default)]
pub(crate) struct OverlayLayoutIndex {
  pub(crate) elements: Vec<ElementLayoutRecord>,
  pub(crate) overlays: Vec<OverlayLayoutRecord>,
  /// The anchors of the dropdowns declared in the tree, open or closed.
  pub(crate) dropdown_anchors: Vec<ElementRef>,
}

#[derive(Clone)]
pub(crate) struct ElementLayoutRecord {
  pub(crate) element_ref: ElementRef,
  pub(crate) rect: ElementRect,
  /// Whether any of the element shows through the clips of its scroll
  /// containers and `clip()`ped ancestors. An element scrolled out of its
  /// container's viewport is laid out, but not visible.
  pub(crate) visible: bool,
}

/// A layer the overlay host draws over the tree. `origin` is the node that
/// declares it, once that node has an id: the layer of the same declaration
/// in the next pass is the same layer.
pub(crate) enum OverlayLayoutRecord {
  SelectMenu {
    reuse_key: Option<Arc<str>>,
    origin: Option<NodeId>,
    state: SelectState,
    bounds: ElementRect,
    /// Whether the select shows through its ancestors' clips; see
    /// [`ElementLayoutRecord::visible`].
    visible: bool,
    /// The theme of the subtree the select is in, if that has one of its
    /// own: its menu is laid out and painted with it.
    theme: Option<Box<Theme>>,
    /// The direction of the subtree the select is in, if that says its own: its menu is laid out in it.
    direction: Option<crate::layout::Direction>,
  },
  Overlay {
    reuse_key: Option<Arc<str>>,
    origin: Option<NodeId>,
    spec: OverlaySpec,
  },
  Modal {
    reuse_key: Option<Arc<str>>,
    origin: Option<NodeId>,
    /// The declaration as the layer is built from it: shared with the passes before while the declaration keeps its
    /// revision, so that it is copied once and not at each pass (issue #386).
    spec: Arc<ModalSpec>,
    parent: ElementRect,
  },
}

thread_local! {
  /// The copies of the modals' declarations the layers are built from, by revision: see [`modal_copy`].
  static MODAL_COPIES: RefCell<std::collections::HashMap<u64, ModalCopy>> = RefCell::new(std::collections::HashMap::new());
}

/// A copy of a modal's declaration in the scope it was declared in.
struct ModalCopy {
  theme: Option<crate::app::theme::Theme>,
  direction: Option<crate::layout::Direction>,
  spec: Arc<ModalSpec>,
}

/// The declaration `spec` as its layer is built from it, in `scope`: the copy made at a pass before, while the
/// declaration keeps its revision and its scope, and a new one otherwise. The declaration stays in the tree; a
/// copy of a modal of thousands of nodes made at every pass cost as much as all the rest of it (issue #386).
fn modal_copy(spec: &ModalSpec, scope: LayerScope<'_>) -> Arc<ModalSpec> {
  MODAL_COPIES.with(|copies| {
    let mut copies = copies.borrow_mut();
    if let Some(copy) = copies.get(&spec.revision)
      && copy.direction == scope.direction
      && match (&copy.theme, scope.theme) {
        (Some(kept), Some(theme)) => kept.same(theme),
        (None, None) => true,
        _ => false,
      }
    {
      return copy.spec.clone();
    }
    let mut copy = spec.clone_for_reuse();
    scope.put_on(&mut copy.node);
    let copy = Arc::new(copy);
    copies.insert(
      spec.revision,
      ModalCopy {
        theme: scope.theme.cloned(),
        direction: scope.direction,
        spec: copy.clone(),
      },
    );
    copy
  })
}

/// The id of `node`, if it has one yet.
fn assigned_id(node: &Node) -> Option<NodeId> {
  let id = node.node_id();
  id.is_assigned().then_some(id)
}

impl Clone for OverlayLayoutIndex {
  fn clone(&self) -> Self {
    Self {
      elements: self.elements.clone(),
      overlays: self.overlays.clone(),
      dropdown_anchors: self.dropdown_anchors.clone(),
    }
  }
}

impl Clone for OverlayLayoutRecord {
  fn clone(&self) -> Self {
    match self {
      Self::SelectMenu {
        reuse_key,
        origin,
        state,
        bounds,
        visible,
        theme,
        direction,
      } => Self::SelectMenu {
        reuse_key: reuse_key.clone(),
        origin: *origin,
        state: state.clone(),
        bounds: *bounds,
        visible: *visible,
        theme: theme.clone(),
        direction: *direction,
      },
      Self::Overlay {
        reuse_key,
        origin,
        spec,
      } => Self::Overlay {
        reuse_key: reuse_key.clone(),
        origin: *origin,
        spec: spec.clone_for_reuse(),
      },
      Self::Modal {
        reuse_key,
        origin,
        spec,
        parent,
      } => Self::Modal {
        reuse_key: reuse_key.clone(),
        origin: *origin,
        spec: spec.clone(),
        parent: *parent,
      },
    }
  }
}

/// The scroll container a node is in, while its layout is synced with the
/// scroll: the container's viewport, and the box what sticks may not leave,
/// each as `[x, y, width, height]` from the node's own corner.
#[derive(Clone, Copy)]
struct StickyScope {
  viewport: [f32; 4],
  block: [f32; 4],
}

impl StickyScope {
  /// The scope seen from a child at `offset`.
  fn moved_into(self, offset: Offset) -> Self {
    let moved = |rect: [f32; 4]| [rect[0] - offset.x, rect[1] - offset.y, rect[2], rect[3]];
    Self {
      viewport: moved(self.viewport),
      block: moved(self.block),
    }
  }
}

pub(crate) struct LayoutEngine {
  last_recalculated: Cell<bool>,
  text_input_caret_visible: Cell<bool>,
  /// The platform draws the focused input's caret (`set_native_text_selection`).
  native_text_selection: Cell<bool>,
  /// Where the platform shows the focused input's selection (`set_native_selection_rects`).
  native_selection_rects: RefCell<Vec<(f32, f32, f32, f32)>>,
  /// Where the focused text input was last painted (`text_input_quads`).
  text_input_frame: Cell<Option<text_input_quads::TextInputFrame>>,
  /// The time of the frame being painted (`begin_scrollbar_frame`).
  scrollbar_frame_at: Cell<crate::time::Instant>,
  /// When a bar painted in this frame next changes (`take_scrollbar_change`).
  scrollbar_change_at: Cell<Option<crate::time::Instant>>,
  /// The theme the values below were copied from, and its version then
  /// (`set_theme`). `None` until a theme is set: the values are the defaults.
  theme_seen: RefCell<Option<(Theme, u64)>>,
  /// The themes that elements of the tree carry (`Node::theme_scope`), each with the version it was last
  /// laid out at: see `theme_scope`.
  theme_scopes: RefCell<Vec<(Theme, u64)>>,
  /// Which way a line runs where the engine is: see `direction_scope`.
  direction: Cell<crate::layout::Direction>,
  /// The direction the last pass started in.
  direction_laid_out: Cell<crate::layout::Direction>,
  palette: RefCell<ThemePalette>,
  /// What a checkbox and a slider node fill with when nothing styles them: see `control_fill`.
  control_fills: RefCell<control_fill::ControlFills>,
  border_sizes: RefCell<ThemeBorderSizes>,
  spacing: RefCell<ThemeSpacing>,
  radii: RefCell<ThemeRadii>,
  caret: RefCell<ThemeCaret>,
  scrollbar: RefCell<ScrollBarStyle>,
  typography: RefCell<ThemeTypography>,
  shadows: RefCell<Arc<ThemeShadows>>,
  /// How the marks of styled text inputs look.
  #[cfg(feature = "markdown")]
  text_marks: RefCell<Arc<crate::app::theme::ThemeTextMarks>>,
  /// Open state of the `Select` whose trigger is being painted, if any.
  select_open: Cell<Option<bool>>,
  /// The foreground the node being painted inherits, if an ancestor set one.
  foreground: Cell<Option<Color>>,
  /// The scroll viewports the node being painted is in, and the window: the
  /// clips that cut a node's outline where they cut the node. The bounds a
  /// plain container clips its content to let an outline past by its reach.
  scroll_clip: Cell<ClipRect>,
  /// Outlines of the nodes painted so far that are not painted yet: an
  /// outline is painted over what follows its node, at the end of the scope
  /// the node is in. See `outline_quads`.
  pending_outlines: RefCell<Vec<Quad>>,
  /// The quad of the glass container the node being painted is in, by its
  /// index among the quads: the glass nodes under it add their shapes to
  /// it. See `Node::glass_container`.
  glass_scope: Cell<Option<usize>>,
  /// How dark what lies behind each glass is, by its node's id: see
  /// `glass_quads`.
  glass_tones: RefCell<std::collections::HashMap<u64, f32>>,
  /// Whether the theme is in its dark appearance: what a glass not painted yet is taken to be over.
  dark_appearance: Cell<bool>,
  /// The glasses that answer a press and are held down or springing back, by their node's id.
  glass_presses: RefCell<std::collections::HashMap<u64, glass_quads::GlassPress>>,
  /// The time of the frame being painted, where the pointer is in it, and when a glass in it next looks
  /// different with nothing else happening.
  glass_frame_at: Cell<Option<crate::time::Instant>>,
  glass_pointer: Cell<Option<[f32; 2]>>,
  glass_change_at: Cell<Option<crate::time::Instant>>,
  /// Caret of the focused text input recorded by the last quad resolution,
  /// where an input method places its candidate window.
  ime_cursor_area: Cell<Option<crate::app::events::ImeCursorArea>>,
  /// Opacity groups recorded by the last quad resolution.
  opacity_groups: RefCell<Vec<crate::layout::opacity_layer::OpacityGroup>>,
  /// Indices of the sensitive text quads of the last quad resolution, in
  /// ascending order (`sensitive_quads`).
  #[cfg(feature = "screenshot")]
  sensitive_quads: RefCell<Vec<usize>>,
  /// The lines being laid out collapsed by their parent's shrink step
  /// (`flex_shrink::is_collapsed`).
  collapsed_lines: RefCell<Vec<usize>>,
  /// What a flex child holds in its line's `child_layouts` until the line
  /// knows its share of the free room (`layout_flex`). Told apart by address;
  /// never left in a finished result.
  awaiting_room: Arc<LayoutResult>,
  /// Device pixels per logical pixel of the paint, for geometry that must
  /// match painted glyphs (rich-text links and underlines).
  paint_scale: Cell<f32>,
  /// What each pass lays out from scratch, when `LURQ_LAYOUT_TRACE` asks
  /// (`layout_trace.rs`).
  #[cfg(feature = "perf_profile")]
  trace: layout_trace::LayoutTrace,
}

#[cfg(feature = "raster")]
struct BackgroundImagePlacement {
  x: f32,
  y: f32,
  width: f32,
  height: f32,
  uv_min: [f32; 2],
  uv_max: [f32; 2],
}

#[cfg(feature = "raster")]
fn background_image_placement(
  size_mode: crate::node::BackgroundSize,
  anchor: (f32, f32),
  box_width: f32,
  box_height: f32,
  image_width: f32,
  image_height: f32,
) -> BackgroundImagePlacement {
  let full = BackgroundImagePlacement {
    x: 0.0,
    y: 0.0,
    width: box_width,
    height: box_height,
    uv_min: [0.0, 0.0],
    uv_max: [1.0, 1.0],
  };

  if box_width <= 0.0 || box_height <= 0.0 || image_width <= 0.0 || image_height <= 0.0 {
    return full;
  }

  // One axis of an image `shown` long in a box `room` long, held at `anchor`: where it starts in the box, how
  // much of the box it takes, and the part of it that is drawn. What is longer than the box is cut at both
  // ends by the anchor's shares; what is shorter leaves the box's room at both ends by the same shares.
  let axis = |shown: f32, room: f32, anchor: f32| {
    if shown > room {
      let visible = room / shown;
      let start = (1.0 - visible) * anchor;
      (0.0, room, start, start + visible)
    } else {
      ((room - shown) * anchor, shown, 0.0, 1.0)
    }
  };
  let placed = |width: f32, height: f32| {
    let (x, shown_width, u_min, u_max) = axis(width, box_width, anchor.0);
    let (y, shown_height, v_min, v_max) = axis(height, box_height, anchor.1);
    BackgroundImagePlacement {
      x,
      y,
      width: shown_width,
      height: shown_height,
      uv_min: [u_min, v_min],
      uv_max: [u_max, v_max],
    }
  };

  match size_mode {
    crate::node::BackgroundSize::Stretch => full,
    crate::node::BackgroundSize::Contain => {
      let scale = (box_width / image_width).min(box_height / image_height);
      placed(image_width * scale, image_height * scale)
    }
    crate::node::BackgroundSize::Cover => {
      let scale = (box_width / image_width).max(box_height / image_height);
      // The axis the scale comes from fills the box exactly: said so, where a rounding would cut a hair of it.
      let width = if box_width / image_width >= box_height / image_height {
        box_width
      } else {
        image_width * scale
      };
      let height = if box_width / image_width >= box_height / image_height {
        image_height * scale
      } else {
        box_height
      };
      placed(width, height)
    }
    crate::node::BackgroundSize::Natural => placed(image_width, image_height),
  }
}

fn push_slider_part_quads(
  quads: &mut Vec<Quad>,
  mut rect: SliderPartRect,
  style: &SliderPartStyle,
  color: Color,
  border_radius: Option<BorderRadius>,
  border: Option<ResolvedBorders>,
  opacity: f32,
  transform: Transform2D,
  clip: ClipRect,
) {
  if transform.is_identity() {
    rect.x = rect.x.round();
    rect.y = rect.y.round();
  }

  #[cfg(not(feature = "raster"))]
  let _ = style;
  #[cfg(feature = "raster")]
  let has_image = style.background_image.is_some();
  #[cfg(not(feature = "raster"))]
  let has_image = false;

  let (rect_x, rect_y, rect_transform, rect_transform_origin) = transformed_quad_frame(rect.x, rect.y, transform);
  quads.push(Quad {
    x: rect_x,
    y: rect_y,
    width: rect.width,
    height: rect.height,
    opacity,
    transform: rect_transform,
    transform_origin: rect_transform_origin,
    content: QuadContent::Rect { color, gradient: None },
    border_radius,
    border: if has_image { None } else { border },
    clip,
  });

  #[cfg(feature = "raster")]
  if let Some(ref bg_image) = style.background_image {
    let placement = background_image_placement(
      style.background_size,
      (0.5, 0.5),
      rect.width,
      rect.height,
      bg_image.width() as f32,
      bg_image.height() as f32,
    );
    let image_x = rect.x + placement.x;
    let image_y = rect.y + placement.y;
    let (image_x, image_y, image_transform, image_transform_origin) =
      transformed_quad_frame(image_x, image_y, transform);
    quads.push(Quad {
      x: image_x,
      y: image_y,
      width: placement.width,
      height: placement.height,
      opacity,
      transform: image_transform,
      transform_origin: image_transform_origin,
      content: QuadContent::Image {
        data: bg_image.clone(),
        uv_min: placement.uv_min,
        uv_max: placement.uv_max,
      },
      border_radius,
      border: None,
      clip,
    });
  }

  if has_image && border.is_some() {
    let (rect_x, rect_y, rect_transform, rect_transform_origin) = transformed_quad_frame(rect.x, rect.y, transform);
    quads.push(Quad {
      x: rect_x,
      y: rect_y,
      width: rect.width,
      height: rect.height,
      opacity,
      transform: rect_transform,
      transform_origin: rect_transform_origin,
      content: QuadContent::Rect {
        color: DEFAULT_TRANSPARENT_COLOR,
        gradient: None,
      },
      border_radius,
      border,
      clip,
    });
  }
}

fn push_checkbox_quads(
  quads: &mut Vec<Quad>,
  rect: SliderPartRect,
  style: &CheckboxStyle,
  color: Color,
  border_radius: Option<BorderRadius>,
  border: Option<ResolvedBorders>,
  checked: bool,
  opacity: f32,
  transform: Transform2D,
  clip: ClipRect,
) {
  #[cfg(not(feature = "raster"))]
  let _ = (style, checked);

  let (rect_x, rect_y, rect_transform, rect_transform_origin) = transformed_quad_frame(rect.x, rect.y, transform);
  quads.push(Quad {
    x: rect_x,
    y: rect_y,
    width: rect.width,
    height: rect.height,
    opacity,
    transform: rect_transform,
    transform_origin: rect_transform_origin,
    content: QuadContent::Rect { color, gradient: None },
    border_radius,
    border,
    clip,
  });

  #[cfg(feature = "raster")]
  if checked && let Some(ref indicator_image) = style.indicator_image {
    let indicator_width = style
      .indicator_width
      .unwrap_or(rect.width * 0.65)
      .min(rect.width)
      .max(0.0);
    let indicator_height = style
      .indicator_height
      .unwrap_or(rect.height * 0.65)
      .min(rect.height)
      .max(0.0);
    let indicator_x = rect.x + (rect.width - indicator_width) * 0.5;
    let indicator_y = rect.y + (rect.height - indicator_height) * 0.5;
    let placement = background_image_placement(
      style.indicator_size,
      (0.5, 0.5),
      indicator_width,
      indicator_height,
      indicator_image.width() as f32,
      indicator_image.height() as f32,
    );
    let image_x = indicator_x + placement.x;
    let image_y = indicator_y + placement.y;
    let (image_x, image_y, image_transform, image_transform_origin) =
      transformed_quad_frame(image_x, image_y, transform);
    quads.push(Quad {
      x: image_x,
      y: image_y,
      width: placement.width,
      height: placement.height,
      opacity,
      transform: image_transform,
      transform_origin: image_transform_origin,
      content: QuadContent::Image {
        data: indicator_image.clone(),
        uv_min: placement.uv_min,
        uv_max: placement.uv_max,
      },
      border_radius: None,
      border: None,
      clip,
    });
  }
}

fn quad_transform(transform: Transform2D) -> Transform2D {
  transform.linear_part()
}

fn transformed_quad_frame(x: f32, y: f32, transform: Transform2D) -> (f32, f32, Transform2D, Option<[f32; 2]>) {
  if transform.is_identity() {
    return (x, y, Transform2D::IDENTITY, None);
  }

  let (x, y) = transform.transform_point(x, y);
  let linear = quad_transform(transform);
  let origin = if linear.is_identity() { None } else { Some([0.0, 0.0]) };
  (x, y, linear, origin)
}

impl LayoutEngine {
  pub(crate) fn new() -> Self {
    Self {
      last_recalculated: Cell::new(false),
      text_input_caret_visible: Cell::new(true),
      native_text_selection: Cell::new(false),
      native_selection_rects: RefCell::new(Vec::new()),
      text_input_frame: Cell::new(None),
      scrollbar_frame_at: Cell::new(crate::time::Instant::now()),
      scrollbar_change_at: Cell::new(None),
      theme_seen: RefCell::new(None),
      theme_scopes: RefCell::new(Vec::new()),
      direction: Cell::new(crate::layout::Direction::Ltr),
      direction_laid_out: Cell::new(crate::layout::Direction::Ltr),
      palette: RefCell::new(ThemePalette::default()),
      control_fills: RefCell::new(control_fill::ControlFills::default()),
      border_sizes: RefCell::new(ThemeBorderSizes::default()),
      spacing: RefCell::new(ThemeSpacing::default()),
      radii: RefCell::new(ThemeRadii::default()),
      caret: RefCell::new(ThemeCaret::default()),
      scrollbar: RefCell::new(ScrollBarStyle::default()),
      typography: RefCell::new(ThemeTypography::default()),
      shadows: RefCell::new(Arc::new(ThemeShadows::default())),
      #[cfg(feature = "markdown")]
      text_marks: RefCell::new(Arc::new(crate::app::theme::ThemeTextMarks::default())),
      select_open: Cell::new(None),
      foreground: Cell::new(None),
      scroll_clip: Cell::new(ClipRect::default()),
      pending_outlines: RefCell::new(Vec::new()),
      glass_scope: Cell::new(None),
      glass_tones: RefCell::new(std::collections::HashMap::new()),
      dark_appearance: Cell::new(false),
      glass_presses: RefCell::new(std::collections::HashMap::new()),
      glass_frame_at: Cell::new(None),
      glass_pointer: Cell::new(None),
      glass_change_at: Cell::new(None),
      ime_cursor_area: Cell::new(None),
      opacity_groups: RefCell::new(Vec::new()),
      #[cfg(feature = "screenshot")]
      sensitive_quads: RefCell::new(Vec::new()),
      collapsed_lines: RefCell::new(Vec::new()),
      awaiting_room: Arc::new(LayoutResult {
        size: Size::default(),
        children: Vec::new(),
        text_layout: None,
        dropped: false,
        holds: SubtreeHolds::UNKNOWN,
        generation: 0,
        sticky_shifts: None,
        reach: crate::layout::layout_result::Reach::UNKNOWN,
      }),
      paint_scale: Cell::new(1.0),
      #[cfg(feature = "perf_profile")]
      trace: layout_trace::LayoutTrace::from_env(),
    }
  }

  /// Device pixels per logical pixel the paint draws at. Laid-out link and
  /// underline geometry depends on it; changing it needs a full relayout.
  pub(crate) fn set_paint_scale(&self, scale: f32) {
    self.paint_scale.set(scale);
  }

  /// Where a scroll's content is laid out relative to its viewport: the scroll's offset on a whole device pixel.
  /// A text is painted on whole device pixels and a box where it is, so at a scale that is no whole number
  /// (150%) an offset of half a device pixel moved every label a pixel against its box, and back at the next
  /// step of the wheel. The scroll keeps the offset it was given: only where its content is drawn is rounded.
  fn content_offset(&self, state: &ScrollState) -> Offset {
    let offset = state.content_offset();
    let scale = self.paint_scale.get();
    if !(scale.is_finite() && scale > 0.0) {
      return offset;
    }
    Offset {
      x: (offset.x * scale).round() / scale,
      y: (offset.y * scale).round() / scale,
    }
  }

  /// The theme's corner radii, which the nodes' radii resolve against: hit
  /// testing cuts a clipping node's rounded corners with them, as painting
  /// does.
  pub(crate) fn radii(&self) -> std::cell::Ref<'_, ThemeRadii> {
    self.radii.borrow()
  }

  /// Takes the theme values layout and paint read until the next call. They
  /// are copied only when `theme` is another theme, or the same one at
  /// another version, than the last call's: a pass on an unchanged theme
  /// copies nothing. Changing the values does not mark any node dirty; a
  /// caller that switches themes lays out with `force_dirty`.
  pub(crate) fn set_theme(&self, theme: &Theme) {
    let version = theme.version();
    if self
      .theme_seen
      .borrow()
      .as_ref()
      .is_some_and(|(seen, seen_version)| *seen_version == version && seen.same_theme(theme))
    {
      return;
    }
    *self.palette.borrow_mut() = theme.palette().clone();
    self
      .dark_appearance
      .set(crate::layout::glass_tone::dark_page(theme.palette().background));
    *self.control_fills.borrow_mut() = control_fill::ControlFills::of(theme);
    *self.border_sizes.borrow_mut() = theme.border_sizes().clone();
    *self.spacing.borrow_mut() = theme.spacing().clone();
    *self.radii.borrow_mut() = theme.radii().clone();
    *self.caret.borrow_mut() = *theme.caret();
    *self.scrollbar.borrow_mut() = theme.scrollbar().clone();
    *self.typography.borrow_mut() = theme.typography().clone();
    *self.shadows.borrow_mut() = theme.shared_shadows();
    #[cfg(feature = "markdown")]
    {
      *self.text_marks.borrow_mut() = theme.shared_text_marks();
    }
    // The version read before the copies: a change made meanwhile shows as
    // a newer version next call and is copied then.
    *self.theme_seen.borrow_mut() = Some((theme.clone(), version));
  }

  /// Counts, from now until [`Self::take_component_layouts`], the nodes the
  /// computes lay out from scratch per nearest component and reason (a pass
  /// of a detailed profiling recording).
  #[cfg(feature = "perf_profile")]
  pub(crate) fn count_component_layouts(&mut self) {
    self.trace.start_counting();
  }

  /// The counts since [`Self::count_component_layouts`], which stops.
  #[cfg(feature = "perf_profile")]
  pub(crate) fn take_component_layouts(&mut self) -> layout_trace::ComponentLayoutCounts {
    self.trace.take_counts()
  }

  /// Lays `node` out under the theme of the last [`Self::set_theme`] (the
  /// defaults before any).
  pub(crate) fn compute(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    force_dirty: bool,
  ) -> Arc<LayoutResult> {
    self.compute_inner(glyph_engine, node, constraints, force_dirty)
  }

  pub(crate) fn compute_with_overlay_index(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    force_dirty: bool,
  ) -> (Arc<LayoutResult>, OverlayLayoutIndex) {
    let result = {
      crate::app::profile_support::frame_section!("compute:inner");
      self.compute_inner(glyph_engine, node, constraints, force_dirty)
    };
    let index = {
      crate::app::profile_support::frame_section!("compute:overlay_index_walk");
      Self::collect_overlay_index(node, &result)
    };
    (result, index)
  }

  fn compute_inner(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    force_dirty: bool,
  ) -> Arc<LayoutResult> {
    self.last_recalculated.set(false);
    self.note_direction_laid_out();
    #[cfg(feature = "perf_profile")]
    self.trace.begin_pass();
    {
      crate::app::profile_support::frame_section!("compute:mark_dirty_walk");
      Self::mark_layout_dirty(node, force_dirty);
    }
    let result = {
      crate::app::profile_support::frame_section!("compute:layout_node");
      self.layout_node(glyph_engine, node, constraints)
    };
    {
      crate::app::profile_support::frame_section!("compute:clear_guards_walk");
      node.clear_guards();
    }
    #[cfg(feature = "perf_profile")]
    self.trace.end_pass(node);
    result
  }

  fn collect_overlay_index(node: &Node, layout: &LayoutResult) -> OverlayLayoutIndex {
    // A copy no layer holds any more is let go.
    MODAL_COPIES.with(|copies| copies.borrow_mut().retain(|_, copy| Arc::strong_count(&copy.spec) > 1));
    let mut index = OverlayLayoutIndex::default();
    Self::collect_overlay_index_recursive(
      node,
      layout,
      0.0,
      0.0,
      0.0,
      0.0,
      ClipRect::default(),
      LayerScope::default(),
      &mut index,
    );
    index
  }

  fn collect_overlay_index_recursive(
    node: &Node,
    layout: &LayoutResult,
    abs_x: f32,
    abs_y: f32,
    parent_x: f32,
    parent_y: f32,
    clip: ClipRect,
    scope: LayerScope<'_>,
    index: &mut OverlayLayoutIndex,
  ) {
    let rect = ElementRect {
      x: abs_x,
      y: abs_y,
      relative_x: abs_x - parent_x,
      relative_y: abs_y - parent_y,
      width: layout.size.width,
      height: layout.size.height,
    };
    let visible = !clip.active || rect_intersects_clip(rect.x, rect.y, rect.width, rect.height, clip);
    // A layer is drawn over the tree, outside the element it is declared
    // in: it is given the theme and the direction of the subtree it is
    // declared in, to be laid out and painted with as what is around its
    // declaration is.
    let scope = scope.within(node);

    Self::index_node_layout(node, rect, visible, scope, index);
    Self::index_input_anchor(node, layout, rect, visible, index);
    let child_clip = intersect_clip(clip, children_clip(node, rect));

    for (child_layout, child) in layout.children.iter().zip(node.children()) {
      // A subtree with no ref, no layer, no input and no select has nothing to index.
      if !child.layout_cache.subtree().indexed() {
        continue;
      }
      if child.modal_declaration().is_some() {
        Self::index_child_modal(child, rect, scope.within(child), index);
      }

      Self::collect_overlay_index_recursive(
        child,
        &child_layout.result,
        abs_x + child_layout.offset.x,
        abs_y + child_layout.offset.y,
        abs_x,
        abs_y,
        child_clip,
        scope,
        index,
      );
    }
  }

  /// Records a node's element ref, dropdown anchor, open select menu and
  /// overlay. Split from the recursion in
  /// [`Self::collect_overlay_index_recursive`] so that the records, which
  /// carry whole nodes, are not held in every level's frame in an unoptimized
  /// build (lurq#25).
  #[inline(never)]
  fn index_node_layout(
    node: &Node,
    rect: ElementRect,
    visible: bool,
    scope: LayerScope<'_>,
    index: &mut OverlayLayoutIndex,
  ) {
    index.dropdown_anchors.extend(node.dropdown_anchor().cloned());
    if let Some(element_ref) = node.element_ref.as_ref() {
      index.elements.push(ElementLayoutRecord {
        element_ref: element_ref.clone(),
        rect,
        visible,
      });
    }

    if let NodeKind::Select { state } = node.node_kind()
      && state.is_open()
    {
      index.overlays.push(OverlayLayoutRecord::SelectMenu {
        reuse_key: node
          .node_id()
          .is_assigned()
          .then(|| Arc::<str>::from(format!("select:{}", node.node_id().value()))),
        origin: assigned_id(node),
        state: state.clone(),
        bounds: rect,
        visible,
        theme: scope.theme.map(|theme| Box::new(theme.clone())),
        direction: scope.direction,
      });
    }

    if let Some(spec) = node.overlay_declaration() {
      let mut spec = spec.clone_for_reuse();
      scope.put_on(&mut spec.node);
      index.overlays.push(OverlayLayoutRecord::Overlay {
        reuse_key: spec
          .node
          .component_key()
          .map(|key| Arc::<str>::from(format!("overlay:{key}"))),
        origin: assigned_id(node),
        spec,
      });
    }
  }

  #[inline(never)]
  fn index_child_modal(child: &Node, parent: ElementRect, scope: LayerScope<'_>, index: &mut OverlayLayoutIndex) {
    if let Some(spec) = child.modal_declaration() {
      let spec = modal_copy(spec, scope);
      index.overlays.push(OverlayLayoutRecord::Modal {
        reuse_key: spec
          .node
          .component_key()
          .map(|key| Arc::<str>::from(format!("modal:{key}"))),
        origin: assigned_id(child),
        spec,
        parent,
      });
    }
  }

  #[cfg_attr(not(feature = "perf_profile"), allow(dead_code))]
  pub(crate) fn last_recalculated(&self) -> bool {
    self.last_recalculated.get()
  }

  pub(crate) fn set_text_input_caret_visible(&self, visible: bool) {
    self.text_input_caret_visible.set(visible);
  }

  /// Leaves the focused text input's caret to the platform, which draws its own over the window: a phone's,
  /// with handles to drag at a selection's ends. The input paints no caret while this is on; the selection's
  /// highlight stays the input's, under its text.
  pub(crate) fn set_native_text_selection(&self, native: bool) {
    self.native_text_selection.set(native);
  }

  /// The theme's colors, as the frame is painted with them.
  pub(crate) fn palette(&self) -> std::cell::Ref<'_, crate::app::theme::ThemePalette> {
    self.palette.borrow()
  }

  /// Whether the platform draws the focused input's caret and its handles; see `set_native_text_selection`.
  pub(crate) fn native_text_selection(&self) -> bool {
    self.native_text_selection.get()
  }

  /// The rectangles the platform shows the focused input's selection as, in the window. While the
  /// platform draws the caret the input paints its highlight over these and not over its own selection: a
  /// handle being dragged moves the platform's selection, and the input's only when it is let go.
  pub(crate) fn set_native_selection_rects(&self, rects: Vec<(f32, f32, f32, f32)>) {
    *self.native_selection_rects.borrow_mut() = rects;
  }

  fn should_render_text_input_caret(&self, node: &Node) -> bool {
    if self.native_text_selection.get() {
      return false;
    }
    match node.caret_mode_value().unwrap_or_else(|| self.caret.borrow().mode()) {
      CaretMode::Persistent => true,
      CaretMode::Blinking => self.text_input_caret_visible.get(),
    }
  }

  fn mark_layout_dirty(node: &Node, force_dirty: bool) -> bool {
    node.prepare_layout_tracking();
    if !force_dirty && !node.layout_cache.needs_dirty_scan() {
      return node.layout_cache.is_dirty();
    }
    #[cfg(test)]
    crate::core::layout_dirty::visit();
    // Overlay/modal declaration nodes are invisible to layout: flex/stack
    // walks skip them and their content is laid out inside the overlay host
    // instead. They never receive a cached result, so any dirt attributed to
    // them here could never be cleared by a store — it would wedge every
    // screen containing a popup (open or closed) into full relayout forever.
    if node.is_overlay_declaration() {
      return false;
    }
    // A node without a cached result has either never been laid out or had its
    // cache invalidated by a layout-affecting change (e.g. a reconciled subtree
    // patched in via a component slot replacement). It must be laid out, and its
    // ancestors must recompute to reposition it, so propagate dirtiness upward.
    let generation = node.layout_cache.watch().generation();
    let text_input_dirty = match node.node_kind() {
      // A multiline input scrolled by wheel or scrollbar lays out again to
      // keep its offset in its text, and stops following its caret.
      NodeKind::TextInput { state, .. } => state.take_layout_dirty() | state.take_user_scroll(),
      NodeKind::Select { state } => state.take_layout_dirty(),
      _ => false,
    };
    // Shared handles can be measured by a second tree first. Its walk may
    // consume the handle's flag, but cannot consume this node's notification.
    let local_changed = node.layout_cache.inspected_generation.get() != 0
      && node
        .layout_cache
        .watch()
        .local_changed_since(node.layout_cache.inspected_generation.get());
    let mut local_dirty = force_dirty
      || local_changed
      || node.text_content.is_changed()
      || text_input_dirty
      || !node.layout_cache.has_cached_result();

    // A cached result that contradicts the node's own fixed frame is stale no
    // matter how it got there (observed in production: retained-tree diffs can
    // transplant a cache across a frame change, leaving a clean-flagged node
    // laid at an old size — e.g. a virtualized list's spacer holding a
    // previous window's height, which blanks the viewport). Only sizes the
    // cached constraints would have permitted count as conflicts, so nodes
    // legitimately clamped by their parent are left alone.
    if !local_dirty && let Some((cached_constraints, cached_size)) = node.layout_cache.cached_entry() {
      let (fixed_width, fixed_height) = node.fixed_frame_size();
      let width_conflicts = matches!(
        fixed_width,
        Some(Dimension::Px(px))
          if (cached_size.width - px).abs() > 0.5
            && px <= cached_constraints.max_width + 0.5
            && px >= cached_constraints.min_width - 0.5
      );
      let height_conflicts = matches!(
        fixed_height,
        Some(Dimension::Px(px))
          if (cached_size.height - px).abs() > 0.5
            && px <= cached_constraints.max_height + 0.5
            && px >= cached_constraints.min_height - 0.5
      );
      if width_conflicts || height_conflicts {
        local_dirty = true;
      }
    }

    let scroll_offset_dirty = matches!(
      node.layout_kind(),
      LayoutKind::ScrollModifier { state, .. } if state.take_scroll_dirty()
    );

    if node
      .element_ref
      .as_ref()
      .is_some_and(|element_ref| element_ref.take_layout_dirty())
    {
      local_dirty = true;
    }

    if node.take_style_layout_dirty() {
      local_dirty = true;
    }

    // A base/overlay compute may already have consumed a child's marks.
    // Its revision still asks this parent to repair its own older snapshot.
    let mut child_dirty = node.layout_cache.inspected_generation.get() != 0 && node.layout_cache.needs_dirty_scan();
    for child in node.children() {
      child_dirty |= Self::mark_layout_dirty(child, force_dirty);
    }

    node
      .layout_cache
      .record_dirty_scan(generation, local_dirty, child_dirty || scroll_offset_dirty);

    node.layout_cache.is_dirty()
  }

  pub(crate) fn resolve_quads(&self, node: &Node, result: &LayoutResult) -> Vec<Quad> {
    self.resolve_quads_with_viewport(node, result, ClipRect::default())
  }

  pub(crate) fn resolve_quads_with_viewport(
    &self,
    node: &Node,
    result: &LayoutResult,
    viewport: ClipRect,
  ) -> Vec<Quad> {
    let mut quads = Vec::new();
    self.resolve_quads_with_viewport_into(node, result, viewport, &mut quads);
    quads
  }

  pub(crate) fn resolve_quads_with_viewport_into(
    &self,
    node: &Node,
    result: &LayoutResult,
    viewport: ClipRect,
    quads: &mut Vec<Quad>,
  ) {
    let root_offset = node.offset_position().unwrap_or_default();
    self.opacity_groups.borrow_mut().clear();
    #[cfg(feature = "screenshot")]
    self.sensitive_quads.borrow_mut().clear();
    self.ime_cursor_area.set(None);
    self.text_input_frame.set(None);
    self.foreground.set(None);
    self.scroll_clip.set(viewport);
    self.pending_outlines.borrow_mut().clear();
    self.collect_quads(
      node,
      result,
      root_offset.x,
      root_offset.y,
      0.0,
      0.0,
      Transform2D::IDENTITY,
      viewport,
      viewport,
      true,
      quads,
    );
    self.paint_pending_outlines(0, quads);
  }

  // The paint state inherited down the tree, one argument per piece.
  #[allow(clippy::too_many_arguments)]
  fn collect_quads(
    &self,
    node: &Node,
    result: &LayoutResult,
    abs_x: f32,
    abs_y: f32,
    parent_x: f32,
    parent_y: f32,
    inherited_transform: Transform2D,
    clip: ClipRect,
    cull_clip: ClipRect,
    culling_enabled: bool,
    quads: &mut Vec<Quad>,
  ) {
    if result.dropped || self.is_hidden_select_chevron(node) {
      return;
    }
    if node_is_plain_logical_wrapper(node) {
      if let Some(ref element_ref) = node.element_ref {
        element_ref.update(
          abs_x,
          abs_y,
          abs_x - parent_x,
          abs_y - parent_y,
          result.size.width,
          result.size.height,
        );
      }

      let (child_clip, child_cull_clip, child_culling_enabled) =
        if node.overflow == Overflow::Hidden && inherited_transform.is_axis_aligned() {
          let overflow_clip = intersect_clip(
            clip,
            ClipRect::rect(abs_x, abs_y, result.size.width, result.size.height).transformed(inherited_transform),
          );
          let child_cull_clip = if culling_enabled {
            intersect_clip(cull_clip, overflow_clip)
          } else {
            ClipRect::default()
          };
          (overflow_clip, child_cull_clip, culling_enabled)
        } else {
          (clip, cull_clip, culling_enabled)
        };

      let outlines = self.pending_outlines.borrow().len();
      let layers = node.has_synthetic_role(SyntheticNodeRole::OverlayHost);
      // What sticks is painted after its siblings, which scroll under it.
      for stuck in [false, true] {
        let mut sticks_later = false;
        for (child_layout, child_node) in result.children.iter().zip(node.children().iter()) {
          if child_node.is_sticky() != stuck {
            sticks_later |= !stuck;
            continue;
          }
          let child_abs_x = abs_x + child_layout.offset.x;
          let child_abs_y = abs_y + child_layout.offset.y;
          if child_culling_enabled
            && clipped_subtree_is_hidden(
              child_node,
              &child_layout.result,
              child_abs_x,
              child_abs_y,
              inherited_transform,
              child_cull_clip,
              self.paint_outset(child_node),
            )
          {
            continue;
          }

          self.collect_quads(
            child_node,
            &child_layout.result,
            child_abs_x,
            child_abs_y,
            abs_x,
            abs_y,
            inherited_transform,
            child_clip,
            child_cull_clip,
            child_culling_enabled,
            quads,
          );
          // The page, and each layer over it, is painted whole before the next.
          if layers {
            self.paint_pending_outlines(outlines, quads);
          }
        }
        if !sticks_later {
          break;
        }
        // The outlines of what scrolls under what sticks are under it too.
        self.paint_pending_outlines(outlines, quads);
      }
      return;
    }

    // A plain wrapper never carries opacity or a blur (the fast path above
    // requires the defaults), so only here can a node open an opacity group.
    let group_start = quads.len();
    // The radius is in the node's own units: on screen it is scaled by the
    // transforms the node is under, its own included.
    let blur = node.effective_blur();
    let blur = if blur > 0.0 {
      blur
        * opacity_groups::transform_scale(inherited_transform)
        * opacity_groups::transform_scale(node.effective_transform())
    } else {
      blur
    };
    let group_clip = clip;
    let (clip, cull_clip) = if blur > 0.0 {
      (
        opacity_groups::blur_content_clip(clip, blur),
        opacity_groups::blur_content_clip(cull_clip, blur),
      )
    } else {
      (clip, cull_clip)
    };
    let theme_scope = self.enter_theme_scope(node);
    let direction_scope = self.enter_direction_scope(node);
    let foreground_scope = self.enter_foreground_scope(node);
    let frame = self.push_node_quads(
      node,
      result,
      abs_x,
      abs_y,
      parent_x,
      parent_y,
      inherited_transform,
      clip,
      cull_clip,
      culling_enabled,
      quads,
    );
    let NodeQuadFrame {
      transform,
      child_clip,
      child_cull_clip,
      child_culling_enabled,
      ..
    } = frame;
    // The node's backdrop blur is painted into the target the node's layer
    // is composited into, before that layer: the blur reads what is behind
    // the node, and the node's opacity is the blur's own (its quad's).
    let glass_scope = self.enter_glass_scope(node, group_start, quads);
    let group_start = group_start
      + quads[group_start.min(quads.len())..]
        .iter()
        .take_while(|quad| matches!(quad.content, QuadContent::Backdrop { .. }))
        .count();

    let select_scope = self.enter_select_scope(node);
    let scroll_scope = frame.scroll_viewport.map(|viewport| self.scroll_clip.replace(viewport));
    let outlines = self.pending_outlines.borrow().len();
    let layers = node.has_synthetic_role(SyntheticNodeRole::OverlayHost);
    // What a repeating node holds is its first tile, collected whole wherever it is, then painted again where the
    // tiles can be seen.
    let repeat = node.repeat_spec();
    let child_culling_enabled = child_culling_enabled && repeat.is_none();
    let tile_start = (quads.len(), self.opacity_groups.borrow().len());
    // What sticks is painted after its siblings, which scroll under it.
    for stuck in [false, true] {
      let mut sticks_later = false;
      for (child_layout, child_node) in result.children.iter().zip(node.children().iter()) {
        if child_node.is_sticky() != stuck {
          sticks_later |= !stuck;
          continue;
        }
        let child_abs_x = abs_x + child_layout.offset.x;
        let child_abs_y = abs_y + child_layout.offset.y;
        if child_culling_enabled
          && clipped_subtree_is_hidden(
            child_node,
            &child_layout.result,
            child_abs_x,
            child_abs_y,
            transform,
            child_cull_clip,
            self.paint_outset(child_node),
          )
        {
          continue;
        }

        self.collect_quads(
          child_node,
          &child_layout.result,
          child_abs_x,
          child_abs_y,
          abs_x,
          abs_y,
          transform,
          child_clip,
          child_cull_clip,
          child_culling_enabled,
          quads,
        );
        // The page, and each layer over it, is painted whole before the next.
        if layers {
          self.paint_pending_outlines(outlines, quads);
        }
      }
      if !sticks_later {
        break;
      }
      // The outlines of what scrolls under what sticks are under it too.
      self.paint_pending_outlines(outlines, quads);
    }
    if let Some(repeat) = repeat {
      let seen = (culling_enabled && cull_clip.active).then_some(cull_clip);
      self.repeat_tile(repeat, result, (abs_x, abs_y), tile_start, seen, quads);
    }
    self.leave_select_scope(select_scope);
    self.leave_glass_scope(glass_scope);
    if let Some(outer) = scroll_scope {
      self.scroll_clip.set(outer);
      // What scrolls is painted whole, outlines and all, under the border and the bars of its container.
      self.paint_pending_outlines(outlines, quads);
    }

    self.push_node_overlay_quads(node, result, abs_x, abs_y, &frame, clip, quads);
    self.leave_foreground_scope(foreground_scope);
    self.leave_direction_scope(direction_scope);
    self.leave_theme_scope(theme_scope);
    if node.snaps_to_pixels() {
      self.snap_quads_to_pixels(&mut quads[group_start..]);
    }
    let opacity = node.effective_opacity();
    if opacity < DEFAULT_QUAD_OPACITY || blur > 0.0 {
      // A layer holds the outlines of what is in it, and its own.
      self.paint_pending_outlines(outlines, quads);
      self.close_opacity_group(opacity, blur, group_clip, group_start, quads);
    }
  }

  /// Paints the tile a repeating node's children made (the quads from `tile.0`, and the opacity groups from
  /// `tile.1`) again at every place of the pattern that `seen` (the scroll's view, where the node is culled by
  /// one) and the node's box let be seen: the first child's box with the gap after it, across and down both
  /// ways, every other row moved by the stagger. The groups of the tile are made again for each copy.
  fn repeat_tile(
    &self,
    repeat: crate::layout::Repeat,
    result: &LayoutResult,
    (abs_x, abs_y): (f32, f32),
    (tile_start, groups_start): (usize, usize),
    seen: Option<ClipRect>,
    quads: &mut Vec<Quad>,
  ) {
    // No more copies than this in a frame, whatever the box: a pattern of tiles of a pixel over a window.
    const MOST: usize = 4096;
    let Some(first) = result.children.first() else {
      return;
    };
    let (pitch_x, pitch_y) = (
      first.result.size.width + repeat.gap_x,
      first.result.size.height + repeat.gap_y,
    );
    let copyable = quads[tile_start..]
      .iter()
      .all(|quad| quad.moved_copy(0.0, 0.0).is_some());
    if quads.len() == tile_start || !(pitch_x >= 1.0 && pitch_y >= 1.0) || !copyable {
      return;
    }
    let tile: Vec<Quad> = quads.drain(tile_start..).collect();
    let groups: Vec<crate::layout::opacity_layer::OpacityGroup> =
      self.opacity_groups.borrow_mut().drain(groups_start..).collect();
    #[cfg(feature = "screenshot")]
    let sensitive: Vec<usize> = {
      let mut held = self.sensitive_quads.borrow_mut();
      let kept = held.iter().take_while(|index| **index < tile_start).count();
      held.drain(kept..).map(|index| index - tile_start).collect()
    };
    // Where the tile reaches: the corners of each quad, turned as it is about its top left.
    let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for quad in &tile {
      let [a, b, c, d] = quad.transform.matrix_2x2();
      for (u, v) in [
        (0.0, 0.0),
        (quad.width, 0.0),
        (0.0, quad.height),
        (quad.width, quad.height),
      ] {
        let (x, y) = (quad.x + a * u + c * v, quad.y + b * u + d * v);
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
      }
    }
    let (mut from_x, mut from_y) = (abs_x, abs_y);
    let (mut to_x, mut to_y) = (abs_x + result.size.width, abs_y + result.size.height);
    if let Some(clip) = seen {
      from_x = from_x.max(clip.x);
      from_y = from_y.max(clip.y);
      to_x = to_x.min(clip.x + clip.width);
      to_y = to_y.min(clip.y + clip.height);
    }
    if to_x <= from_x || to_y <= from_y {
      return;
    }
    let mut copies = 0;
    let first_row = ((from_y - bottom) / pitch_y).floor() as i64;
    let last_row = ((to_y - top) / pitch_y).ceil() as i64;
    for row in first_row..=last_row {
      let dy = row as f32 * pitch_y;
      let shift = if row.rem_euclid(2) == 1 { repeat.stagger } else { 0.0 };
      let first_column = ((from_x - right - shift) / pitch_x).floor() as i64;
      let last_column = ((to_x - left - shift) / pitch_x).ceil() as i64;
      for column in first_column..=last_column {
        let dx = column as f32 * pitch_x + shift;
        if right + dx <= from_x || left + dx >= to_x || bottom + dy <= from_y || top + dy >= to_y {
          continue;
        }
        if copies == MOST {
          return;
        }
        copies += 1;
        let start = quads.len();
        quads.extend(tile.iter().filter_map(|quad| quad.moved_copy(dx, dy)));
        let mut held = self.opacity_groups.borrow_mut();
        for group in &groups {
          held.push(crate::layout::opacity_layer::OpacityGroup {
            start: group.start - tile_start + start,
            end: group.end - tile_start + start,
            opacity: group.opacity,
            blur: group.blur,
            clip: group.clip,
          });
        }
        #[cfg(feature = "screenshot")]
        self
          .sensitive_quads
          .borrow_mut()
          .extend(sensitive.iter().map(|index| index + start));
      }
    }
  }

  /// Moves each edge of the fills and borders among `quads` that are not turned to the device pixel nearest it
  /// (`Node::snaps_to_pixels`). An edge half way between two pixels goes to the lower one, whichever box it is
  /// the edge of, so two boxes that meet on it still meet, where the float sums that placed them differ by a hair.
  fn snap_quads_to_pixels(&self, quads: &mut [Quad]) {
    let scale = self.paint_scale.get();
    if !(scale.is_finite() && scale > 0.0) {
      return;
    }
    // Under a hair of a pixel past the half, an edge is taken as on the half.
    const HALF: f32 = 0.5 - 1.0 / 64.0;
    let snap = |value: f32| (value * scale + HALF).floor() / scale;
    for quad in quads {
      if !matches!(quad.content, QuadContent::Rect { .. }) || !quad.transform.is_identity() {
        continue;
      }
      let (left, top) = (snap(quad.x), snap(quad.y));
      let (right, bottom) = (snap(quad.x + quad.width), snap(quad.y + quad.height));
      quad.x = left;
      quad.y = top;
      quad.width = (right - left).max(0.0);
      quad.height = (bottom - top).max(0.0);
    }
  }

  /// The quads a node paints under its children, and what its children
  /// inherit. Split from [`Self::collect_quads`], which recurses once per tree
  /// level: an unoptimized build gives every temporary of this body its own
  /// stack slot, and keeping them out of the recursive frame keeps deep trees
  /// within the main thread's stack (lurq#25).
  #[inline(never)]
  #[allow(clippy::too_many_arguments)]
  fn push_node_quads(
    &self,
    node: &Node,
    result: &LayoutResult,
    abs_x: f32,
    abs_y: f32,
    parent_x: f32,
    parent_y: f32,
    inherited_transform: Transform2D,
    clip: ClipRect,
    cull_clip: ClipRect,
    culling_enabled: bool,
    quads: &mut Vec<Quad>,
  ) -> NodeQuadFrame {
    if let Some(ref element_ref) = node.element_ref {
      element_ref.set_text_cut(node.text_is_cut());
      element_ref.set_text_drawn_width(node.text_drawn_width());
      element_ref.update(
        abs_x,
        abs_y,
        abs_x - parent_x,
        abs_y - parent_y,
        result.size.width,
        result.size.height,
      );
    }

    let background_color = node.painted_color(&self.palette.borrow(), self.foreground.get());
    let background_gradient = node
      .resolved_gradient()
      .and_then(|gradient| crate::layout::render_list::RenderGradient::resolve(&gradient, &self.palette.borrow()));
    let resolved_border = node.get_resolved_border(&self.palette.borrow(), &self.border_sizes.borrow());
    let has_visual = background_color.is_some() || background_gradient.is_some() || resolved_border.is_some();
    #[cfg(feature = "canvas")]
    let canvas_content = matches!(node.node_kind(), NodeKind::Canvas { .. });
    #[cfg(not(feature = "canvas"))]
    let canvas_content = false;
    // Inset shadows paint between the background and the border, so a border
    // that would share the background's quad moves after them.
    let has_inset_shadow = self.has_inset_box_shadow(node);
    let defer_border_to_overlay =
      resolved_border.is_some() && has_visual && (!node.children().is_empty() || canvas_content || has_inset_shadow);
    let content = match node.node_kind() {
      NodeKind::Text {
        state,
        style,
        transform_mode,
      } => {
        let resolved_style = self.text_by_side(node, self.painted_text_style(style));
        let vertical_align = resolved_style.vertical_align;
        QuadContent::Text {
          text: state.display_text().map_or_else(
            || node.text_content().unwrap_or_default().to_owned(),
            |display_text| display_text.to_string(),
          ),
          style: resolved_style,
          wrap: state.render_wrap(),
          vertical_align,
          transform_mode: *transform_mode,
        }
      }
      // Set by the engine of a text input, it is painted from the layout that engine made.
      NodeKind::RichText { .. } if Self::typeset_layout(result).is_some() => {
        self.typeset_content(node, result).expect("checked by the guard")
      }
      NodeKind::RichText {
        spans, transform_mode, ..
      } => QuadContent::RichText {
        // Drawn by sides, as it was laid out.
        spans: Self::spans_turned(
          self.painted_spans(if node.children().is_empty() {
            spans.clone()
          } else {
            self.painted_rich_text_spans(node, spans, result)
          }),
          node.layout_cache.laid_out_in(),
        ),
        wrap: node.text_wrap && node.text_overflow == TextOverflow::Clip,
        // Text that paints underlines or links is drawn from the top of its
        // laid-out lines, which `inline_text_frame` centers in its box.
        vertical_align: if Self::inline_text_frame(result).is_some() {
          crate::layout::text_style::VerticalAlign::LineBox
        } else {
          crate::layout::text_style::VerticalAlign::Center
        },
        transform_mode: *transform_mode,
      },
      NodeKind::TextInput {
        state,
        style,
        placeholder_style,
      } => {
        let (style, placeholder_style) = self.input_styles_by_side(node, style, placeholder_style.as_deref());
        self.input_content(node, state, &style, placeholder_style.as_ref())
      }
      NodeKind::Checkbox { .. } => QuadContent::None,
      #[cfg(feature = "canvas")]
      NodeKind::Canvas { canvas, .. } => canvas.image_data().map_or_else(
        || {
          if has_visual {
            QuadContent::Rect {
              color: background_color.unwrap_or(DEFAULT_TRANSPARENT_COLOR),
              gradient: background_gradient.clone(),
            }
          } else {
            QuadContent::None
          }
        },
        |data| QuadContent::Image {
          data,
          uv_min: [0.0, 0.0],
          uv_max: [1.0, 1.0],
        },
      ),
      #[cfg(feature = "raster")]
      NodeKind::Image { data, fit } => {
        let placement = background_image_placement(
          *fit,
          node.image_anchor(),
          result.size.width,
          result.size.height,
          data.width() as f32,
          data.height() as f32,
        );
        QuadContent::Image {
          data: data.clone(),
          uv_min: placement.uv_min,
          uv_max: placement.uv_max,
        }
      }
      #[cfg(feature = "raster")]
      NodeKind::Video { data, fit } => {
        let placement = background_image_placement(
          *fit,
          node.image_anchor(),
          result.size.width,
          result.size.height,
          data.width() as f32,
          data.height() as f32,
        );
        QuadContent::Video {
          data: data.clone(),
          uv_min: placement.uv_min,
          uv_max: placement.uv_max,
        }
      }
      #[cfg(feature = "image")]
      NodeKind::ResourceImage { .. } => QuadContent::None,
      #[cfg(feature = "canvas")]
      NodeKind::Svg { data } if data.paints_current_color() => {
        let foreground = self
          .foreground
          .get()
          .or_else(|| {
            self
              .palette
              .borrow()
              .try_get(&crate::app::theme::PaletteColor::Foreground)
          })
          .unwrap_or(crate::layout::text_style::DEFAULT_TEXT_COLOR);
        QuadContent::Svg {
          data: data.in_foreground(foreground),
        }
      }
      #[cfg(feature = "canvas")]
      NodeKind::Svg { data } => QuadContent::Svg { data: data.clone() },
      #[cfg(all(feature = "canvas", feature = "http"))]
      NodeKind::ResourceSvg { .. } => QuadContent::None,
      NodeKind::Slider { .. } => QuadContent::None,
      _ if has_visual => QuadContent::Rect {
        color: background_color.unwrap_or(DEFAULT_TRANSPARENT_COLOR),
        gradient: background_gradient.clone(),
      },
      _ => QuadContent::None,
    };

    // Quads paint at full opacity within their opacity group: a node with
    // `opacity < 1` fades its whole subtree as one layer, or folds its opacity
    // into its only quad (see `close_opacity_group`).
    let opacity = DEFAULT_QUAD_OPACITY;
    let local_transform = node.effective_transform();
    // A glass that is held down is a little larger, with all that is on it.
    let local_transform = match self.glass_press_scale(node, result) {
      Some(scale) => local_transform.then(&Transform2D::scale_uniform(scale)),
      None => local_transform,
    };
    let local_transform_origin_abs = [abs_x + result.size.width * 0.5, abs_y + result.size.height * 0.5];
    let local_affine = if local_transform.is_identity() {
      Transform2D::IDENTITY
    } else {
      local_transform.around_origin(local_transform_origin_abs)
    };
    let transform = if inherited_transform.is_identity() {
      local_affine
    } else if local_affine.is_identity() || local_transform.is_identity() {
      inherited_transform
    } else {
      inherited_transform.then(&local_affine)
    };

    // A backdrop blur comes first: it is under everything the node paints,
    // and outside the node's own opacity group (see `collect_quads`).
    // Under a background of one opaque color the blurred backdrop shows nowhere but in the half-covered pixels of
    // the box's edge: a bar with a solid fill and the blur of the platform's glass is not blurred, which spares a
    // copy of what is behind it and the blur's passes in every frame that changes it.
    let backdrop_hidden = node.effective_opacity() >= 1.0
      && matches!(&content, QuadContent::Rect { color, gradient: None } if color.a() == 255);
    let backdrop_blur = node.effective_backdrop_blur();
    if backdrop_blur > 0.0 && !backdrop_hidden {
      let (backdrop_x, backdrop_y, backdrop_transform, backdrop_transform_origin) =
        transformed_quad_frame(abs_x, abs_y, transform);
      quads.push(Quad {
        x: backdrop_x,
        y: backdrop_y,
        width: result.size.width,
        height: result.size.height,
        opacity: node.effective_opacity().clamp(0.0, 1.0),
        transform: backdrop_transform,
        transform_origin: backdrop_transform_origin,
        content: QuadContent::Backdrop {
          blur: backdrop_blur,
          glass: None,
          group: node.backdrop_group_key(),
        },
        border_radius: node.get_border_radius(&self.radii.borrow()),
        border: None,
        clip,
      });
    }
    self.push_glass_quad(node, result, abs_x, abs_y, transform, clip, quads);

    let content_is_background = matches!(content, QuadContent::Rect { .. } | QuadContent::None);
    self.push_box_shadow_quads(node, result, abs_x, abs_y, false, opacity, transform, clip, quads);

    match &content {
      QuadContent::None => {}
      _ => {
        if (matches!(
          content,
          QuadContent::Text { .. } | QuadContent::RichText { .. } | QuadContent::DecoratedInput { .. }
        ) || (canvas_content && !matches!(content, QuadContent::Rect { .. })))
          && has_visual
        {
          let (visual_x, visual_y, visual_transform, visual_transform_origin) =
            transformed_quad_frame(abs_x, abs_y, transform);
          quads.push(Quad {
            x: visual_x,
            y: visual_y,
            width: result.size.width,
            height: result.size.height,
            opacity,
            transform: visual_transform,
            transform_origin: visual_transform_origin,
            content: QuadContent::Rect {
              color: background_color.unwrap_or(DEFAULT_TRANSPARENT_COLOR),
              gradient: background_gradient,
            },
            border_radius: node.get_border_radius(&self.radii.borrow()),
            border: if defer_border_to_overlay { None } else { resolved_border },
            clip,
          });
        }

        if has_inset_shadow && matches!(content, QuadContent::DecoratedInput { .. }) {
          self.push_box_shadow_quads(node, result, abs_x, abs_y, true, opacity, transform, clip, quads);
        }

        if let NodeKind::TextInput { state, .. } = node.node_kind() {
          self.push_text_input_gutter(node, state, result, (abs_x, abs_y), transform, clip, opacity, quads);
          self.push_input_tokens(
            node,
            state,
            result,
            (abs_x, abs_y),
            transform,
            clip,
            opacity,
            false,
            quads,
          );
          self.push_text_input_highlights(node, state, result, (abs_x, abs_y), transform, clip, opacity, quads);
        }

        self.push_typeset_fills(result, (abs_x, abs_y), transform, clip, opacity, quads);
        self.push_text_highlights(node, result, (abs_x, abs_y), transform, clip, opacity, quads);

        #[cfg(feature = "markdown")]
        let inline_paint = inline_links::InlinePaint {
          x: abs_x,
          y: abs_y,
          transform,
          clip,
          opacity,
        };
        #[cfg(feature = "markdown")]
        self.push_inline_link_fills(node, result, inline_paint, quads);

        if let NodeKind::Text { state, style, .. } = node.node_kind()
          && state.selectable()
        {
          let style = self.text_by_side(node, style.resolve(&self.typography.borrow(), &self.palette.borrow()));
          let palette = self.palette.borrow();
          let selection_color = node
            .selection_color_value()
            .and_then(|color| color.resolve(&palette))
            .or_else(|| palette.try_get(&PaletteColor::Selection))
            .unwrap_or(DEFAULT_TEXT_SELECTION_COLOR);
          let selection_height = (style.font_size * style.line_height).min(result.size.height).max(1.0);
          let selection_clip = clip;
          for selection in state.selection_ranges(node.text_content().unwrap_or_default()) {
            let selection_x = abs_x + selection.x;
            let selection_y = abs_y + selection.y;
            let (selection_x, selection_y, selection_transform, selection_transform_origin) =
              transformed_quad_frame(selection_x, selection_y, transform);
            quads.push(Quad {
              x: selection_x,
              y: selection_y,
              width: selection.width,
              height: selection_height,
              opacity,
              transform: selection_transform,
              transform_origin: selection_transform_origin,
              content: QuadContent::Rect {
                color: selection_color,
                gradient: None,
              },
              border_radius: None,
              border: None,
              clip: selection_clip,
            });
          }
        }
        if let NodeKind::RichText { state, spans, .. } = node.node_kind()
          && state.selectable()
        {
          let palette = self.palette.borrow();
          let selection_color = node
            .selection_color_value()
            .and_then(|color| color.resolve(&palette))
            .or_else(|| palette.try_get(&PaletteColor::Selection))
            .unwrap_or(DEFAULT_TEXT_SELECTION_COLOR);
          let style = spans.first().map(|span| &span.style);
          let selection_height = style
            .map(|style| style.font_size * style.line_height)
            .unwrap_or(16.0)
            .min(result.size.height)
            .max(1.0);
          let selection_clip = clip;
          let generated = Self::generated_span_rects(node, result);
          let value = node.rich_text_value().unwrap_or_default();
          // A paragraph set by the engine of a text input is selected where that layout drew its glyphs.
          let selected = state
            .selected_range(&value)
            .and_then(|range| Self::typeset_rows(result, range))
            .unwrap_or_else(|| state.selection_ranges(&value));
          let pieces = selected.into_iter().flat_map(|selection| {
            inline_links::without_rects(selection.x, selection.y, selection.width, selection_height, &generated)
              .into_iter()
              .map(move |(x, width)| (x, selection.y, width))
          });
          for (x, y, width) in pieces {
            let selection_x = abs_x + x;
            let selection_y = abs_y + y;
            let (selection_x, selection_y, selection_transform, selection_transform_origin) =
              transformed_quad_frame(selection_x, selection_y, transform);
            quads.push(Quad {
              x: selection_x,
              y: selection_y,
              width,
              height: selection_height,
              opacity,
              transform: selection_transform,
              transform_origin: selection_transform_origin,
              content: QuadContent::Rect {
                color: selection_color,
                gradient: None,
              },
              border_radius: None,
              border: None,
              clip: selection_clip,
            });
          }
        }

        if let NodeKind::TextInput { state, .. } = node.node_kind()
          && let focused = state.is_focused()
          && let kept = (!focused).then(|| state.kept_selection()).flatten()
          && (focused || kept.is_some())
        {
          let palette = self.palette.borrow();
          let selection_color = node
            .selection_color_value()
            .and_then(|color| color.resolve(&palette))
            .or_else(|| palette.try_get(&PaletteColor::Selection))
            .unwrap_or(DEFAULT_TEXT_SELECTION_COLOR);
          // Without the focus, a selection kept painted is in its own color, or the selection's at half its
          // opacity.
          let selection_color = match &kept {
            Some(Some(color)) => color.resolve(&palette).unwrap_or(selection_color),
            Some(None) => selection_color.with_alpha(selection_color.a() / 2),
            None => selection_color,
          };
          let padding = self.resolved_padding_for_size(node, result.size);
          let content_height = (result.size.height - padding.top - padding.bottom).max(0.0);
          // Selections cover the glyphs' band in each line box (the font's
          // ascent and descent), not the leading around it.
          let (band_top, band_height) = state.text_band();
          let vertical_offset = padding.top + text_input_vertical_offset(state, content_height) + band_top;
          let selection_clip = intersect_clip(
            clip,
            self
              .text_input_viewport(node, state, result, (abs_x, abs_y), padding)
              .transformed(transform),
          );
          let selections = state.selection_ranges();
          let native = focused && self.native_text_selection.get();
          if native && !selections.is_empty() {
            for (x, y, width, height) in self.native_selection_rects.borrow().iter().copied() {
              let (x, y, transform, transform_origin) = transformed_quad_frame(x, y, transform);
              quads.push(Quad {
                x,
                y,
                width,
                height,
                opacity,
                transform,
                transform_origin,
                content: QuadContent::Rect {
                  color: selection_color,
                  gradient: None,
                },
                border_radius: None,
                border: None,
                clip: selection_clip,
              });
            }
          }
          for selection in selections.into_iter().filter(|_| !native) {
            let (row_top, row_height) = state.selection_band_for_row(selection.y, (band_top, band_height));
            let selection_height = row_height.min(content_height).max(1.0);
            let selection_x = abs_x + padding.left + selection.x;
            let selection_y = abs_y + vertical_offset + selection.y + row_top - band_top;
            let (selection_x, selection_y, selection_transform, selection_transform_origin) =
              transformed_quad_frame(selection_x, selection_y, transform);
            quads.push(Quad {
              x: selection_x,
              y: selection_y,
              width: selection.width,
              height: selection_height,
              opacity,
              transform: selection_transform,
              transform_origin: selection_transform_origin,
              content: QuadContent::Rect {
                color: selection_color,
                gradient: None,
              },
              border_radius: None,
              border: None,
              clip: selection_clip,
            });
          }
        }
        // The tokens the selection covers in a look of their own, over its highlight: an input that lost the
        // focus draws no highlight and keeps its selection, and its tokens their look.
        if let NodeKind::TextInput { state, .. } = node.node_kind() {
          self.push_input_tokens(
            node,
            state,
            result,
            (abs_x, abs_y),
            transform,
            clip,
            opacity,
            true,
            quads,
          );
        }

        let (content_x, content_y, content_width, content_height, content_clip) = match node.node_kind() {
          #[cfg(feature = "canvas")]
          NodeKind::Canvas { .. } => {
            let padding = self.resolved_padding_for_size(node, result.size);
            (
              abs_x + padding.left,
              abs_y + padding.top,
              (result.size.width - padding.left - padding.right).max(0.0),
              (result.size.height - padding.top - padding.bottom).max(0.0),
              clip,
            )
          }
          NodeKind::TextInput { state, .. } => {
            let padding = self.resolved_padding_for_size(node, result.size);
            let content_width = (result.size.width - padding.left - padding.right).max(0.0);
            let content_height = (result.size.height - padding.top - padding.bottom).max(0.0);
            let scroll_x = state.scroll_x();
            let scroll_y = state.scroll_y();
            // The glyph run is vertically aligned by the render path (via the
            // quad's `vertical_align`), so the content box starts at the top of
            // the padding box here — no metric centering offset is baked in.
            if matches!(
              state.overflow(),
              TextInputOverflow::Scroll | TextInputOverflow::Multiline
            ) {
              // The text is drawn down to the bottom of the box that shows
              // it: a multiline input's bottom padding scrolls with its text.
              // Its box runs on to the end of the text, past the box that
              // shows it when lines are scrolled under its bottom edge: what
              // paints the text then tells a line the edge cuts from one
              // that only rounds past its box.
              let viewport = self.text_input_viewport(node, state, result, (abs_x, abs_y), padding);
              let text_top = abs_y + padding.top - scroll_y;
              let text_bottom =
                (text_top - padding.top + state.scroll_content_height()).max(viewport.y + viewport.height);
              (
                abs_x + padding.left - scroll_x,
                text_top
                  + if state.painted_layout().is_some() {
                    text_input_vertical_offset(state, content_height)
                  } else {
                    0.0
                  },
                content_width + scroll_x,
                (text_bottom - text_top).max(0.0),
                intersect_clip(clip, viewport.transformed(transform)),
              )
            } else {
              (
                abs_x + padding.left,
                abs_y + padding.top,
                content_width,
                content_height,
                clip,
              )
            }
          }
          #[cfg(feature = "raster")]
          NodeKind::Image { data, fit } | NodeKind::Video { data, fit } => {
            let placement = background_image_placement(
              *fit,
              node.image_anchor(),
              result.size.width,
              result.size.height,
              data.width() as f32,
              data.height() as f32,
            );
            (
              abs_x + placement.x,
              abs_y + placement.y,
              placement.width,
              placement.height,
              clip,
            )
          }
          NodeKind::RichText { .. } => match Self::inline_text_frame(result) {
            Some((top, text_height)) => (abs_x, abs_y + top, result.size.width, text_height, clip),
            None => (abs_x, abs_y, result.size.width, result.size.height, clip),
          },
          _ => (abs_x, abs_y, result.size.width, result.size.height, clip),
        };

        let content_uses_separate_visual_rect = (matches!(
          content,
          QuadContent::Text { .. } | QuadContent::RichText { .. } | QuadContent::DecoratedInput { .. }
        ) || (canvas_content && !matches!(content, QuadContent::Rect { .. })))
          && has_visual;
        let (content_x, content_y, content_transform, content_transform_origin) =
          transformed_quad_frame(content_x, content_y, transform);
        if has_inset_shadow && !content_is_background && !matches!(content, QuadContent::DecoratedInput { .. }) {
          self.push_box_shadow_quads(node, result, abs_x, abs_y, true, opacity, transform, clip, quads);
        }
        #[cfg(feature = "screenshot")]
        self.record_sensitive_quad(node, quads.len());
        #[cfg(feature = "markdown")]
        let underlines = match &content {
          QuadContent::RichText { spans, .. } => Self::inline_underlines(result, spans, inline_paint),
          // A paragraph set by the input's engine draws its lines from its spans as any does, in the colors of
          // its links' states.
          QuadContent::DecoratedInput { .. } => match node.node_kind() {
            NodeKind::RichText { spans, .. } => {
              let painted = self.painted_rich_text_spans(node, spans, result);
              Self::inline_underlines(result, &painted, inline_paint)
            }
            _ => Vec::new(),
          },
          _ => Vec::new(),
        };
        let text_lines = match &content {
          QuadContent::Text { style, .. } => {
            Self::text_decoration_quads(result, style, (abs_x, abs_y), transform, clip, opacity)
          }
          _ => Vec::new(),
        };
        quads.push(Quad {
          x: content_x,
          y: content_y,
          width: content_width,
          height: content_height,
          opacity,
          transform: content_transform,
          transform_origin: content_transform_origin,
          content,
          border_radius: if content_uses_separate_visual_rect && !canvas_content {
            None
          } else {
            node.get_border_radius(&self.radii.borrow())
          },
          border: if content_uses_separate_visual_rect || defer_border_to_overlay {
            None
          } else {
            resolved_border
          },
          clip: content_clip,
        });
        quads.extend(text_lines);
        #[cfg(feature = "markdown")]
        {
          quads.extend(underlines);
          self.push_inline_link_rings(node, result, inline_paint, quads);
        }
      }
    }

    #[cfg(feature = "raster")]
    if let Some(bg_image) = node.background_image.as_deref() {
      let placement = background_image_placement(
        node.background_size,
        node.image_anchor(),
        result.size.width,
        result.size.height,
        bg_image.width() as f32,
        bg_image.height() as f32,
      );
      let image_x = abs_x + placement.x;
      let image_y = abs_y + placement.y;
      let (image_x, image_y, image_transform, image_transform_origin) =
        transformed_quad_frame(image_x, image_y, transform);
      quads.push(Quad {
        x: image_x,
        y: image_y,
        width: placement.width,
        height: placement.height,
        opacity,
        transform: image_transform,
        transform_origin: image_transform_origin,
        content: QuadContent::Image {
          data: bg_image.clone(),
          uv_min: placement.uv_min,
          uv_max: placement.uv_max,
        },
        border_radius: node.get_border_radius(&self.radii.borrow()),
        border: None,
        clip,
      });
    }

    if has_inset_shadow && content_is_background {
      self.push_box_shadow_quads(node, result, abs_x, abs_y, true, opacity, transform, clip, quads);
    }

    if let NodeKind::TextInput { state, style, .. } = node.node_kind()
      && state.is_focused()
    {
      let style = &self.text_by_side(node, style.clone());
      self.push_focused_text_input_ime_quads(node, state, style, result, (abs_x, abs_y), transform, clip, quads);
    }
    if let NodeKind::TextInput {
      state,
      style,
      placeholder_style,
    } = node.node_kind()
    {
      let (style, placeholder_style) = self.input_styles_by_side(node, style, placeholder_style.as_deref());
      let (style, placeholder_style) = (&style, placeholder_style.as_ref());
      self.push_text_input_marks(
        node,
        state,
        style,
        placeholder_style,
        result,
        (abs_x, abs_y),
        transform,
        clip,
        opacity,
        quads,
      );
    }

    match node.node_kind() {
      // The caret of an input with children is drawn over them: see `push_node_overlay_quads`.
      NodeKind::TextInput { state, style, .. }
        if node.children().is_empty() && state.is_focused() && self.should_render_text_input_caret(node) =>
      {
        self.push_text_input_caret(
          node,
          state,
          style,
          result,
          (abs_x, abs_y),
          transform,
          clip,
          opacity,
          quads,
        );
      }
      NodeKind::Checkbox { state } => {
        let checked = state.is_checked();
        let hovered = node.is_style_hovered();
        let style = state.style(checked, hovered, node.is_style_focus_visible());
        let width = style.width.unwrap_or(result.size.width).min(result.size.width).max(0.0);
        let height = style
          .height
          .unwrap_or(result.size.height)
          .min(result.size.height)
          .max(0.0);
        let rect = SliderPartRect {
          x: abs_x + (result.size.width - width) * 0.5,
          y: abs_y + (result.size.height - height) * 0.5,
          width,
          height,
        };
        let color = if checked {
          style
            .color
            .unwrap_or_else(|| self.default_control_fill(state.part_styled(true), |fills| fills.checked.clone()))
        } else {
          style
            .color
            .or_else(|| node.resolved_color(&self.palette.borrow()))
            .unwrap_or_else(|| self.default_control_fill(state.part_styled(false), |fills| fills.checkbox.clone()))
        };
        push_checkbox_quads(
          quads,
          rect,
          &style,
          color,
          style
            .border_radius
            .map(|radius| radius.resolve(&self.radii.borrow()))
            .or_else(|| node.get_border_radius(&self.radii.borrow())),
          style
            .border
            .as_ref()
            .and_then(|border| border.resolve_with_sizes(&self.palette.borrow(), &self.border_sizes.borrow()))
            .or_else(|| node.get_resolved_border(&self.palette.borrow(), &self.border_sizes.borrow())),
          checked,
          opacity,
          transform,
          clip,
        );
      }
      NodeKind::Slider { state } => {
        let hovered = node.is_style_hovered() || state.is_hovered() || state.is_dragging();
        let track_style = state.track_style(hovered);
        let fill_style = state.fill_style(hovered);
        let focus_visible = node.is_style_focus_visible();
        let active_thumb = state.active_thumb();
        let parts = state.part_rects(
          abs_x,
          abs_y,
          result.size.width,
          result.size.height,
          hovered,
          DEFAULT_SLIDER_THUMB_MIN_SIZE,
        );
        let track_rect = parts.track;
        let track_color = track_style
          .color
          .or_else(|| node.resolved_color(&self.palette.borrow()))
          .unwrap_or_else(|| self.default_control_fill(state.track_styled(), |fills| fills.track.clone()));
        let track_radius = track_style
          .border_radius
          .map(|radius| radius.resolve(&self.radii.borrow()))
          .or_else(|| node.get_border_radius(&self.radii.borrow()));
        let track_border = track_style
          .border
          .as_ref()
          .and_then(|border| border.resolve_with_sizes(&self.palette.borrow(), &self.border_sizes.borrow()))
          .or_else(|| node.get_resolved_border(&self.palette.borrow(), &self.border_sizes.borrow()));
        // A part's ring, kept with the outlines: over the slider and what is painted after it.
        let ring = |style: &SliderPartStyle, rect: SliderPartRect, radius: Option<BorderRadius>| {
          let Some(outline) = style
            .outline
            .as_ref()
            .and_then(|outline| outline.resolve(&self.palette.borrow(), &self.border_sizes.borrow()))
          else {
            return;
          };
          let (x, y) = if transform.is_identity() {
            (rect.x.round(), rect.y.round())
          } else {
            (rect.x, rect.y)
          };
          self.push_ring(
            outline,
            (x, y, rect.width, rect.height),
            radius,
            opacity,
            transform,
            clip,
          );
        };
        ring(&track_style, track_rect, track_radius);
        push_slider_part_quads(
          quads,
          track_rect,
          &track_style,
          track_color,
          track_radius,
          track_border,
          opacity,
          transform,
          clip,
        );
        if let Some(fill_style) = fill_style {
          // The fill's thickness is across the track: its height on a horizontal slider, its width on a vertical one.
          let thickness = match state.orientation() {
            SliderOrientation::Horizontal => fill_style.height,
            SliderOrientation::Vertical => fill_style.width,
          };
          let fill_rect = parts.fill(thickness);
          let fill_color = fill_style.color.unwrap_or(track_color);
          let fill_radius = fill_style
            .border_radius
            .map(|radius| radius.resolve(&self.radii.borrow()))
            .or(track_radius);
          let fill_border = fill_style
            .border
            .as_ref()
            .and_then(|border| border.resolve_with_sizes(&self.palette.borrow(), &self.border_sizes.borrow()));
          ring(&fill_style, fill_rect, fill_radius);
          push_slider_part_quads(
            quads,
            fill_rect,
            &fill_style,
            fill_color,
            fill_radius,
            fill_border,
            opacity,
            transform,
            clip,
          );
        }
        // Each thumb, the low one first; of a range only the active one shows the focus.
        for (thumb, thumb_rect) in parts.thumbs() {
          let thumb_style = state.thumb_style(hovered, focus_visible && thumb == active_thumb);
          let thumb_radius = thumb_style
            .border_radius
            .map(|radius| radius.resolve(&self.radii.borrow()))
            .unwrap_or_else(|| BorderRadius::all(thumb_rect.width.min(thumb_rect.height) * 0.5));
          ring(&thumb_style, thumb_rect, Some(thumb_radius));
          push_slider_part_quads(
            quads,
            thumb_rect,
            &thumb_style,
            thumb_style
              .color
              .unwrap_or_else(|| self.default_control_fill(state.thumb_styled(), |fills| fills.thumb.clone())),
            Some(thumb_radius),
            thumb_style
              .border
              .as_ref()
              .and_then(|border| border.resolve_with_sizes(&self.palette.borrow(), &self.border_sizes.borrow())),
            opacity,
            transform,
            clip,
          );
        }
      }
      NodeKind::Select { state } => {
        self.push_select_trigger_quads(node, state, result, (abs_x, abs_y), opacity, transform, clip, quads);
      }
      _ => {}
    }

    let (child_clip, child_cull_clip, child_culling_enabled) =
      if let LayoutKind::ScrollModifier { state, culling, .. } = node.layout_kind() {
        let viewport = ClipRect::rounded_rect(
          abs_x + state.viewport_left(),
          abs_y,
          state.viewport_width(),
          state.viewport_height(),
          node
            .get_border_radius(&self.radii.borrow())
            .map(|radius| radius.clamped_to_rect(state.viewport_width(), state.viewport_height())),
        );
        let child_clip = content_clip(clip, viewport, resolved_border, transform);
        let child_cull_clip = if *culling {
          content_clip(intersect_clip(cull_clip, clip), viewport, resolved_border, transform)
        } else {
          ClipRect::default()
        };
        (child_clip, child_cull_clip, *culling)
      } else if node.overflow == Overflow::Hidden && hidden_overflow_creates_clip(has_visual, transform) {
        let bounds = ClipRect::rounded_rect(
          abs_x,
          abs_y,
          result.size.width,
          result.size.height,
          node
            .get_border_radius(&self.radii.borrow())
            .map(|radius| radius.clamped_to_rect(result.size.width, result.size.height)),
        );
        let child_clip = content_clip(clip, bounds, resolved_border, transform);
        let child_cull_clip = if culling_enabled {
          content_clip(intersect_clip(cull_clip, clip), bounds, resolved_border, transform)
        } else {
          ClipRect::default()
        };
        (child_clip, child_cull_clip, culling_enabled)
      } else {
        (clip, cull_clip, culling_enabled)
      };

    let scroll_viewport = match node.layout_kind() {
      LayoutKind::ScrollModifier { state, .. } => Some(content_clip(
        self.scroll_clip.get(),
        ClipRect::rect(
          abs_x + state.viewport_left(),
          abs_y,
          state.viewport_width(),
          state.viewport_height(),
        ),
        resolved_border,
        transform,
      )),
      _ => None,
    };

    NodeQuadFrame {
      transform,
      opacity,
      child_clip,
      child_cull_clip,
      child_culling_enabled,
      scroll_viewport,
      deferred_border: resolved_border.filter(|_| defer_border_to_overlay),
    }
  }

  /// The caret of a focused text input, at `origin`.
  #[allow(clippy::too_many_arguments)]
  fn push_text_input_caret(
    &self,
    node: &Node,
    state: &TextInputState,
    style: &TextStyle,
    result: &LayoutResult,
    (abs_x, abs_y): (f32, f32),
    transform: Transform2D,
    clip: ClipRect,
    opacity: f32,
    quads: &mut Vec<Quad>,
  ) {
    let padding = self.resolved_padding_for_size(node, result.size);
    let content_height = (result.size.height - padding.top - padding.bottom).max(0.0);
    let viewport = self.text_input_viewport(node, state, result, (abs_x, abs_y), padding);
    let caret_line_height = state.caret_height();
    let theme_caret = *self.caret.borrow();
    let caret_width = theme_caret.width();
    // Line height controls row pitch, but the insertion caret tracks the type: a share of the font size where
    // the caret stands, or the band of the text in its line, as the theme says. Otherwise readable multiline
    // leading produces a visually oversized caret. It is centred in its line. Among the rows of a multiline
    // input it is never higher than its row; in a single line it may be, up to the box the text is in.
    let caret_room = if state.overflow() == crate::node::node_kind::TextInputOverflow::Multiline {
      caret_line_height.min(content_height)
    } else {
      content_height
    };
    let (caret_height, caret_leading) = match theme_caret.height() {
      CaretHeight::FontSize(share) => {
        let share = if share.is_finite() && share > 0.0 { share } else { 1.0 };
        let height = (state.caret_font_size(style.font_size) * share)
          .min(caret_room)
          .max(1.0);
        (height, (caret_line_height - height) * 0.5)
      }
      CaretHeight::TextBand => {
        let (band_top, band_height) = state.selection_band_for_row(state.caret_y(), state.text_band());
        let height = band_height.min(caret_room).max(1.0);
        // A row with no text in it has no band of its own: the caret is centred in it.
        let top = if band_top + height > caret_line_height + 0.01 || band_height >= caret_line_height {
          ((caret_line_height - height) * 0.5).max(0.0)
        } else {
          band_top.max(0.0)
        };
        (height, top)
      }
    };
    let vertical_offset = padding.top + text_input_vertical_offset(state, content_height);
    // The caret starts at its insertion point, after the glyph before it.
    // At the start of a line nothing precedes it, so it ends there
    // instead: drawn from the line's left edge it covered the first
    // glyph (of the value or the placeholder), whose side bearing is
    // about zero. Where an ancestor clips right at that edge it stays at
    // the edge rather than disappear.
    let insertion_x = abs_x + padding.left + state.caret_x();
    let before_x = insertion_x - caret_width;
    let room_before = transform.is_identity() && (!clip.active || before_x >= clip.x);
    let caret_x = if state.caret_at_line_start() && room_before {
      before_x
    } else {
      insertion_x
    };
    let caret_y = abs_y + vertical_offset + state.caret_y() + caret_leading;
    let palette = self.palette.borrow();
    let caret_color = node
      .caret_color_value()
      .and_then(|color| color.resolve(&palette))
      .or_else(|| style.caret_color.as_ref().and_then(|color| color.resolve(&palette)))
      .unwrap_or_else(|| palette.text_color(style));
    let (caret_x, caret_y, caret_transform, caret_transform_origin) =
      transformed_quad_frame(caret_x, caret_y, transform);
    quads.push(Quad {
      x: caret_x,
      y: caret_y,
      width: caret_width,
      height: caret_height,
      opacity,
      transform: caret_transform,
      transform_origin: caret_transform_origin,
      content: QuadContent::Rect {
        color: caret_color,
        gradient: None,
      },
      border_radius: None,
      border: None,
      clip: intersect_clip(
        clip,
        ClipRect {
          // Room for a caret at the start of a line.
          x: viewport.x - caret_width,
          width: viewport.width + caret_width,
          ..viewport
        }
        .transformed(transform),
      ),
    });
  }

  /// The quads a node paints over its children: a border deferred past them
  /// and scrollbars. See [`Self::push_node_quads`].
  #[inline(never)]
  fn push_node_overlay_quads(
    &self,
    node: &Node,
    result: &LayoutResult,
    abs_x: f32,
    abs_y: f32,
    frame: &NodeQuadFrame,
    clip: ClipRect,
    quads: &mut Vec<Quad>,
  ) {
    let NodeQuadFrame {
      transform,
      opacity,
      deferred_border,
      ..
    } = *frame;
    #[cfg(feature = "markdown")]
    self.push_input_object_veils(node, result, (abs_x, abs_y), transform, clip, quads);
    self.push_input_run_edges(node, result, (abs_x, abs_y), transform, clip, opacity, quads);
    // An input's children, the objects of its text, stand where a caret can: it is drawn over them.
    if let NodeKind::TextInput { state, style, .. } = node.node_kind()
      && !node.children().is_empty()
      && state.is_focused()
      && self.should_render_text_input_caret(node)
    {
      self.push_text_input_caret(
        node,
        state,
        style,
        result,
        (abs_x, abs_y),
        transform,
        clip,
        opacity,
        quads,
      );
    }
    if deferred_border.is_some() {
      let (border_x, border_y, border_transform, border_transform_origin) =
        transformed_quad_frame(abs_x, abs_y, transform);
      quads.push(Quad {
        x: border_x,
        y: border_y,
        width: result.size.width,
        height: result.size.height,
        opacity,
        transform: border_transform,
        transform_origin: border_transform_origin,
        content: QuadContent::Rect {
          color: DEFAULT_TRANSPARENT_COLOR,
          gradient: None,
        },
        border_radius: node.get_border_radius(&self.radii.borrow()),
        border: deferred_border,
        clip,
      });
    }
    self.push_outline_quad(node, result, abs_x, abs_y, opacity, transform, clip);

    if let Some((state, direction)) = node.scroll_container() {
      state.set_viewport_position(abs_x, abs_y);
      let sb_style = node.scrollbar_style(self.scrollbar.borrow().clone());
      state.set_style(sb_style.clone());
      self.push_scrollbar_quads(&state, direction, &sb_style, clip, quads);
    }
  }

  fn layout_node(&self, glyph_engine: &mut GlyphEngine, node: &Node, constraints: Constraints) -> Arc<LayoutResult> {
    if node.theme_scope.is_some() || node.direction_scope.is_some() {
      return self.layout_node_in_theme(glyph_engine, node, constraints);
    }
    self.layout_node_in_scope(glyph_engine, node, constraints)
  }

  /// [`Self::layout_node`] for an element that carries a theme or says a
  /// direction: it and what is in it are laid out with that theme's values,
  /// in that direction. Out of line, so the recursion of every other node
  /// keeps its frame.
  #[inline(never)]
  fn layout_node_in_theme(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
  ) -> Arc<LayoutResult> {
    let scope = self.enter_theme_scope(node);
    let direction = self.enter_direction_scope(node);
    let result = self.layout_node_in_scope(glyph_engine, node, constraints);
    self.leave_direction_scope(direction);
    self.leave_theme_scope(scope);
    result
  }

  #[inline(always)]
  fn layout_node_in_scope(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
  ) -> Arc<LayoutResult> {
    #[cfg(feature = "perf_profile")]
    if self.trace.is_on() {
      return self.layout_node_traced(glyph_engine, node, constraints);
    }
    // A collapsed line's cache holds layouts its parent did not collapse.
    if !self.is_collapsed(node)
      && let Some(cached) = self.layout_node_from_cache(glyph_engine, node, constraints)
    {
      return cached;
    }

    self.layout_node_uncached_with_child_overrides(glyph_engine, node, constraints, None)
  }

  /// [`Self::layout_node`] while `LURQ_LAYOUT_TRACE` records the pass: the
  /// same steps, with what the trace needs around them. Out of line, so the
  /// untraced recursion keeps its frames.
  #[cfg(feature = "perf_profile")]
  #[inline(never)]
  fn layout_node_traced(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
  ) -> Arc<LayoutResult> {
    let entered = self.trace.enter(node);
    let collapsed = self.is_collapsed(node);
    // Read before the cache is asked, which may store a repaired result.
    let cache = &node.layout_cache;
    let reason = if collapsed {
      "collapsed"
    } else if cache.is_local_dirty() {
      "local-dirty"
    } else if cache.is_descendant_dirty() {
      "descendant-dirty"
    } else if !cache.has_cached_result() {
      "no-cached-result"
    } else if cache.laid_out_in() != self.direction.get() {
      "other-direction"
    } else if !cache.contains(constraints) {
      "other-constraints"
    } else {
      "cached-tree-mismatch"
    };
    let cached = if collapsed {
      None
    } else {
      self.layout_node_from_cache(glyph_engine, node, constraints)
    };
    let result = match cached {
      Some(cached) => cached,
      None => {
        self.trace.set_reason(reason);
        self.layout_node_uncached_with_child_overrides(glyph_engine, node, constraints, None)
      }
    };
    self.trace.leave(entered);
    result
  }

  fn layout_node_from_cache(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
  ) -> Option<Arc<LayoutResult>> {
    // What is kept was laid out in the direction it is kept with (`direction_scope`): in another one the node is
    // laid out again, and what is in it with it.
    if node.layout_cache.laid_out_in() != self.direction.get() {
      return None;
    }
    if !node.layout_cache.is_dirty() {
      return node.layout_cache.get_shared(constraints).and_then(|cached| {
        if !Self::cached_result_matches_node_tree(node, &cached) {
          return None;
        }
        let prepared = self.prepare_cached_result(node, cached);
        node.layout_cache.record_validation(constraints, prepared.generation);
        #[cfg(feature = "perf_profile")]
        self.trace.hit();
        Some(prepared)
      });
    }

    if node.layout_cache.is_local_dirty() || !node.layout_cache.is_descendant_dirty() {
      return None;
    }
    // A paragraph places its links itself: a link laid out on its own has no
    // box, so a changed link lays its paragraph out again.
    if matches!(node.node_kind(), NodeKind::RichText { .. }) {
      return None;
    }
    // An input lays its text out around its objects: one that changed its size lays the input out again.
    #[cfg(feature = "markdown")]
    if matches!(node.node_kind(), NodeKind::TextInput { .. }) && !node.children().is_empty() {
      return None;
    }

    // `align-items: stretch` gives an intrinsically sized child a second,
    // cross-axis-tight layout pass while preserving its measured main-axis
    // size. That tight main-axis constraint is an output of the previous
    // parent layout, not an author constraint. Repairing changed descendants
    // under it can therefore clamp the child to its old height/width and hide
    // the intrinsic size change from this flex parent. Re-run the parent from
    // its original constraints so the child is measured naturally before it
    // is stretched again.
    if Self::has_dirty_stretched_intrinsic_child(node) || Self::has_dirty_shrunk_child(node) {
      return None;
    }
    // A grid sizes its tracks from its items and lays each item out in its cell: one that changed is
    // measured again by the grid, not under the cell it had.
    if matches!(node.layout_kind(), LayoutKind::Grid(_)) {
      return None;
    }
    // What holds the rows of a table measures the cells of the rows it holds when it is laid out: a row that
    // changed or came into it is measured, not patched in at the widths it had.
    if node.measured_column_tracks().is_some() {
      return None;
    }

    // A descendant changed, but this node may still be able to keep its own
    // geometry. Patch dirty child results into the cached tree and only force
    // this parent to relayout if the child no longer fits the cached parent or
    // the parent layout kind needs to reposition siblings around the new size.
    let cached = node.layout_cache.get_repairable(constraints)?;
    if !Self::cached_result_matches_node_tree(node, &cached) {
      return None;
    }
    // The entry as it was last prepared, with no text's layout written anywhere since: what did not change in it
    // holds what it was prepared with, and is not prepared again (see below).
    let unchanged_hold = node
      .layout_cache
      .prepared_from(&cached, crate::node::node_kind::text_state_writes());

    let mut cached = cached.as_ref().clone();
    let mut child_overrides = vec![None; cached.children.len()];
    for (index, child) in node.children().iter().enumerate() {
      if !child.layout_cache.is_dirty()
        && cached.children[index].result.generation == child.layout_cache.watch().generation()
      {
        continue;
      }

      // A child the line dropped was laid out at no size by the line's shrink step, which alone marks it dropped:
      // laid out again on its own it comes back unmarked, its content drawn at its own size where nothing makes room
      // for it, over what the line shows. The line decides again what fits.
      if cached.children[index].result.dropped {
        #[cfg(feature = "perf_profile")]
        self.trace.set_reason("repair-dropped-child");
        return None;
      }
      let child_constraints = child.layout_cache.constraints()?;
      let repaired = self.layout_node(glyph_engine, child, child_constraints);
      let original_offset = cached.children[index].offset;
      child_overrides[index] = Some(ChildLayoutOverride {
        constraints: child_constraints,
        result: repaired.clone(),
      });
      if let Some(rect) = child.element_override_rect()
        && (rect.relative_x != original_offset.x || rect.relative_y != original_offset.y)
      {
        #[cfg(feature = "perf_profile")]
        self.trace.set_reason("repair-child-moved");
        return Some(self.layout_node_uncached_with_child_overrides(
          glyph_engine,
          node,
          constraints,
          Some(&child_overrides),
        ));
      }
      // A cleared bounds override leaves the override baked into the cached
      // offset — only a full relayout recovers the child's natural position.
      if child.take_element_override_cleared() {
        #[cfg(feature = "perf_profile")]
        self.trace.set_reason("repair-override-cleared");
        return Some(self.layout_node_uncached_with_child_overrides(
          glyph_engine,
          node,
          constraints,
          Some(&child_overrides),
        ));
      }
      let size_changed = repaired.size != cached.children[index].result.size;
      if size_changed
        && !Self::can_patch_child_size_change(
          node,
          constraints,
          child,
          &cached,
          index,
          repaired.size,
          self.starts_at_right(),
        )
      {
        #[cfg(feature = "perf_profile")]
        self.trace.set_reason("repair-child-resized");
        return Some(self.layout_node_uncached_with_child_overrides(
          glyph_engine,
          node,
          constraints,
          Some(&child_overrides),
        ));
      }
      cached.children[index].result = repaired;
    }

    let prepared = if unchanged_hold {
      // Patched where it changed: each child laid out again comes prepared from `layout_node`, and the others hold
      // what they held. It is prepared as a parent laid out fresh is, its own scroll state and what sticks in it,
      // not walked again through what did not change: a column of 3,000 blocks costs the block that changed.
      self.prepare_layout_result_tree(node, &mut cached, false, None);
      let result = Arc::new(cached);
      node
        .layout_cache
        .prepared_now(&result, crate::node::node_kind::text_state_writes());
      result
    } else {
      cached.reach = self.reach_of(node, &cached);
      self.prepare_cached_result(node, Arc::new(cached))
    };
    node.layout_cache.store_shared(constraints, prepared.clone());
    #[cfg(feature = "perf_profile")]
    self.trace.repaired();
    Some(prepared)
  }

  fn cached_result_matches_node_tree(node: &Node, result: &Arc<LayoutResult>) -> bool {
    if result.generation == node.layout_cache.watch().generation() || node.layout_cache.matches_validated(result) {
      return true;
    }
    #[cfg(test)]
    crate::core::layout_dirty::visit();
    // A cached subtree whose geometry contradicts any node's fixed frame is
    // stale no matter how clean its flags are — observed in production as a
    // virtualized list's rows column serving a previous window's result
    // (old spacer heights inside), shifting every row off the viewport. The
    // per-node frame/cache check in `mark_layout_dirty` cannot catch this:
    // the stale geometry lives in the PARENT's cached tree, not in the
    // mismatched child's own cache.
    let (fixed_width, fixed_height) = node.fixed_frame_size();
    if let Some(Dimension::Px(px)) = fixed_width
      && (result.size.width - px).abs() > 0.5
    {
      return false;
    }
    if let Some(Dimension::Px(px)) = fixed_height
      && (result.size.height - px).abs() > 0.5
    {
      return false;
    }
    let matches = result.children.len() == node.children().len()
      && node
        .children()
        .iter()
        .zip(&result.children)
        .all(|(child, child_layout)| {
          // A cached offset that contradicts a live bounds override is stale
          // the same way: consumed dirty flags don't protect a parent cache
          // that predates the override (observed with the overlay-host double
          // compute — the second pass served the root's pre-drag snapshot,
          // pinning dragged elements to their declared position).
          if let Some(rect) = child.element_override_rect()
            && ((child_layout.offset.x - rect.relative_x).abs() > 0.01
              || (child_layout.offset.y - rect.relative_y).abs() > 0.01)
          {
            return false;
          }
          // Likewise a cached offset that contradicts the child's DECLARED
          // absolute position: a position-only change (e.g. an editor undo
          // moving a widget back) doesn't set any dirty flag, so a preserved
          // node cache keeps the parent serving the old offset until an
          // unrelated invalidation. Only absolutely-positioned children have
          // a self-declared offset to check against.
          if let Position::Absolute { x, y, .. } = child.position() {
            let expected = Self::apply_relative_position(child, Offset::new(x, y), child_layout.result.size);
            if (child_layout.offset.x - expected.x).abs() > 0.01 || (child_layout.offset.y - expected.y).abs() > 0.01 {
              return false;
            }
          }
          Self::cached_result_matches_node_tree(child, &child_layout.result)
        });
    if matches {
      // Remember this exact snapshot too: a rebuilt parent can still hold
      // the old generation of an otherwise unchanged descendant.
      node.layout_cache.remember_validation(result);
    }
    matches
  }

  fn child_fits_cached_parent(offset: Offset, child_size: Size, parent_size: Size) -> bool {
    const EPSILON: f32 = 0.5;
    offset.x >= -EPSILON
      && offset.y >= -EPSILON
      && offset.x + child_size.width <= parent_size.width + EPSILON
      && offset.y + child_size.height <= parent_size.height + EPSILON
  }

  /// Whether `node` laid out again would be its cached layout with the child at `index` in it at its new `size`:
  /// the node keeps its own size, and the child stays where it is. A row, a column and a grid place their other
  /// children around the child, and are laid out again.
  fn can_patch_child_size_change(
    node: &Node,
    constraints: Constraints,
    child: &Node,
    cached: &LayoutResult,
    index: usize,
    size: Size,
    rtl: bool,
  ) -> bool {
    let placed = &cached.children[index];
    if !Self::child_fits_cached_parent(placed.offset, size, cached.size) {
      return false;
    }
    // Under constraints that leave it one size the node has that size whatever it holds. Under any other a scroll
    // container and a wrapper are as large as what they hold, and a stack as the largest of its children.
    let keeps_size = constraints_are_tight(constraints);
    match node.layout_kind() {
      LayoutKind::LogicalModifier | LayoutKind::ScrollModifier { .. } => keeps_size,
      LayoutKind::Stack { align } => {
        // An absolutely placed child does not size the stack. One laid out only at some sizes of the stack is the
        // stack's to decide.
        let sizes_stack = !matches!(child.position(), Position::Absolute { .. });
        child.drop_outside_bounds().is_none()
          && (keeps_size || !sizes_stack)
          // A stack places a child by the child's size, unless it is aligned to the top and the start.
          && Self::stack_child_offset(child, *align, cached.size, size, rtl)
            == Self::stack_child_offset(child, *align, cached.size, placed.result.size, rtl)
      }
      _ => false,
    }
  }

  fn has_dirty_stretched_intrinsic_child(node: &Node) -> bool {
    let vertical = match node.layout_kind() {
      LayoutKind::Column {
        align: Alignment::Stretch,
        ..
      } => true,
      LayoutKind::Row {
        align: Alignment::Stretch,
        ..
      } => false,
      _ => return false,
    };
    node.children().iter().any(|child| {
      if child.is_overlay_declaration() || !child.layout_cache.is_dirty() {
        return false;
      }

      let is_intrinsic_main_size = child
        .state_flex()
        .is_none_or(|params| params.grow == 0.0 && params.basis.is_none());
      let has_explicit_main_size = child.state_frame().is_some_and(|frame| {
        if vertical {
          frame.height.is_some()
        } else {
          frame.width.is_some()
        }
      });
      let cached_main_axis_is_tight = child.layout_cache.constraints().is_some_and(|constraints| {
        if vertical {
          constraints.min_height == constraints.max_height
        } else {
          constraints.min_width == constraints.max_width
        }
      });
      is_intrinsic_main_size && !has_explicit_main_size && cached_main_axis_is_tight
    })
  }

  /// Serving a cached result skips text layout, so the text output of every
  /// text leaf in it is written back as well: the node's text state otherwise
  /// keeps what the last real layout, possibly at other constraints, wrote.
  fn prepare_cached_result(&self, node: &Node, cached: Arc<LayoutResult>) -> Arc<LayoutResult> {
    // The entry served last time, prepared then, with no text's layout changed since anywhere: its texts hold what
    // it wrote back and its scroll containers what it synced (one that scrolled is dirty, and not served whole).
    // A long document scrolled in its container is served so every frame; it is not walked again.
    let served = Arc::as_ptr(&cached) as usize;
    let generation = node.layout_cache.watch().generation();
    if let Some(prepared) = node.layout_cache.take_prepared() {
      if prepared.served == served
        && prepared.text_writes == crate::node::node_kind::text_state_writes()
        && prepared.result.generation == generation
      {
        let result = prepared.result.clone();
        node.layout_cache.set_prepared(Some(prepared));
        return result;
      }
    }
    let mut result = cached;
    if !result.holds.scroll {
      if result.holds.text {
        Self::restore_text_layout_tree(node, &result);
      }
      if result.generation != generation {
        Arc::make_mut(&mut result).generation = generation;
      }
    } else {
      self.prepare_layout_result_tree(node, Arc::make_mut(&mut result), true, None);
    }
    // Only a tree worth keeping: one that holds texts or scroll containers to walk.
    if result.holds.scroll || result.holds.text {
      node
        .layout_cache
        .set_prepared(Some(Box::new(crate::node::layout_cache::PreparedServe {
          served,
          text_writes: crate::node::node_kind::text_state_writes(),
          result: result.clone(),
        })));
    }
    result
  }

  /// Syncs the scroll containers in `result` with it and, for a served cache
  /// entry, restores its text outputs. Only the subtrees holding either are
  /// visited, and only those holding a scroll container are copied: the
  /// rest stay shared with the caches that hold them. Serving a cached tree
  /// would otherwise copy all of it, and preparing every freshly laid-out
  /// parent would walk and copy its whole subtree again.
  /// `sticky` is the scroll container the node is in, for placing what
  /// sticks in it: `None` outside any, and for a caller that only syncs the
  /// node's own subtree.
  fn prepare_layout_result_tree(
    &self,
    node: &Node,
    result: &mut LayoutResult,
    restore_text_layout: bool,
    sticky: Option<StickyScope>,
  ) {
    result.generation = node.layout_cache.watch().generation();
    if restore_text_layout {
      Self::restore_text_layout_output(node, result);
    }

    // A scroll container is synced before what is in it: what sticks there is placed against its viewport
    // as it is scrolled now.
    let mut sticky = sticky;
    if let LayoutKind::ScrollModifier { state, direction, .. } = node.layout_kind() {
      let content_width = result.children.first().map(|c| c.result.size.width).unwrap_or(0.0);
      let content_height = result.children.first().map(|c| c.result.size.height).unwrap_or(0.0);
      let style = node.scrollbar_style(self.scrollbar.borrow().clone());
      let reserve_vertical = should_reserve_scrollbar(&style, *direction, ScrollAxis::Vertical);
      let mut reserve_horizontal = should_reserve_scrollbar(&style, *direction, ScrollAxis::Horizontal);
      // The container's own padding is around what scrolls: the content is seen in the room inside it, and
      // starts at its inner corner.
      let padding = self.resolved_padding_for_size(node, result.size);
      let inner = Size::new(
        (result.size.width - padding.left - padding.right).max(0.0),
        (result.size.height - padding.top - padding.bottom).max(0.0),
      );
      let across_room = reserved_viewport(inner, &style, reserve_vertical, reserve_horizontal).width;
      let across = !reserve_horizontal && reserves_across(node, &style, *direction, content_width, across_room);
      reserve_horizontal |= across;
      state.set_reserved_across(across);
      let viewport = reserved_viewport(inner, &style, reserve_vertical, reserve_horizontal);
      state.update_layout_with_container(
        content_width,
        content_height,
        viewport.width,
        viewport.height,
        result.size.width,
        result.size.height,
      );
      if let Some(child) = result.children.first_mut() {
        let offset = self.content_offset(state);
        child.offset = Offset {
          x: offset.x + padding.left,
          y: offset.y + padding.top,
        };
      }
      // The viewport starts after the lane of a bar down that is at the left.
      let viewport = [
        padding.left + state.viewport_left(),
        padding.top,
        viewport.width,
        viewport.height,
      ];
      sticky = Some(StickyScope {
        viewport,
        block: viewport,
      });
    }

    // What sticks stays in the box of the element it is in. A logical wrapper has no box of its own.
    let scope = sticky.map(|scope| {
      if matches!(node.layout_kind(), LayoutKind::LogicalModifier) {
        return scope;
      }
      StickyScope {
        viewport: scope.viewport,
        block: self.content_box(node, result.size),
      }
    });
    let mut shifts = result.sticky_shifts.take();
    let mut holds_sticky = false;
    for (index, (child_node, child_layout)) in node.children().iter().zip(result.children.iter_mut()).enumerate() {
      let place = child_node.sticky();
      holds_sticky |= place.is_some();
      // A child that stuck and no longer does goes back to its place in flow, wherever the node is.
      let shifted = shifts
        .as_deref()
        .and_then(|shifts| shifts.iter().find(|(shifted, _)| *shifted == index))
        .map(|(_, shift)| *shift);
      if let Some(scope) = scope.filter(|_| place.is_some() || shifted.is_some()) {
        let shifted = shifted.unwrap_or_default();
        let natural = Offset {
          x: child_layout.offset.x - shifted.x,
          y: child_layout.offset.y - shifted.y,
        };
        let placed = place.map_or(natural, |place| {
          place.place(natural, child_layout.result.size, scope.viewport, scope.block)
        });
        let shift = Offset {
          x: placed.x - natural.x,
          y: placed.y - natural.y,
        };
        child_layout.offset = placed;
        let shifts = shifts.get_or_insert_with(Box::default);
        shifts.retain(|(shifted, _)| *shifted != index);
        if shift != Offset::default() {
          shifts.push((index, shift));
        }
      }
      let child_scope = scope.map(|scope| scope.moved_into(child_layout.offset));
      // A child's result comes from `layout_node` prepared for its own subtree: its scroll containers synced. A
      // fresh parent visits it again only to place what sticks in the scroll container the parent is in. A cached
      // tree served again is prepared whole, its scroll containers and its text, which may have moved since.
      let sticks_here = child_scope.is_some() && child_layout.result.holds.sticky;
      if sticks_here || (restore_text_layout && child_layout.result.holds.scroll) {
        self.prepare_layout_result_tree(
          child_node,
          Arc::make_mut(&mut child_layout.result),
          restore_text_layout,
          child_scope,
        );
      } else if restore_text_layout && child_layout.result.holds.text {
        Self::restore_text_layout_tree(child_node, &child_layout.result);
      }
    }
    result.sticky_shifts = shifts.filter(|shifts| !shifts.is_empty());
    result.reach = self.reach_of(node, result);
    result.holds = result.children.iter().fold(
      SubtreeHolds {
        scroll: matches!(node.layout_kind(), LayoutKind::ScrollModifier { .. }),
        text: result.text_layout.is_some(),
        sticky: holds_sticky || result.sticky_shifts.is_some(),
      },
      |holds, child| SubtreeHolds {
        scroll: holds.scroll || child.result.holds.scroll,
        text: holds.text || child.result.holds.text,
        sticky: holds.sticky || child.result.holds.sticky,
      },
    );
  }

  /// Where `node`, laid out as `result`, may paint: see [`Reach`]. A node that clips its children paints in its own
  /// box; one that does not, in its children's too.
  fn reach_of(&self, node: &Node, result: &LayoutResult) -> Reach {
    // A border outside its box is a width of the theme's: it is not known here how far it reaches.
    if may_move_without_layout(node) || base_border_can_paint_outside(node) {
      return Reach::UNKNOWN;
    }
    let own = Reach::of_box(result.size.width, result.size.height, self.base_paint_outset(node));
    if node.overflow == Overflow::Hidden || matches!(node.layout_kind(), LayoutKind::ScrollModifier { .. }) {
      return own;
    }
    let mut reach = own;
    for (child_layout, child) in result.children.iter().zip(node.children()) {
      // A dropped child is not painted, and a layer is painted over the tree, not here.
      if child_layout.result.dropped || child.is_overlay_declaration() {
        continue;
      }
      reach = reach.union_at(child_layout.result.reach, child_layout.offset);
      if !reach.known {
        break;
      }
    }
    reach
  }

  /// How far `node` paints past its box as its own style says, its shadows and its outline: not a state's
  /// (a hover's shadow, a focus ring), which layout does not read and culling leaves room for.
  fn base_paint_outset(&self, node: &Node) -> f32 {
    let shadow = node.rare_style.box_shadow.as_ref().map_or(0.0, |value| {
      let palette = self.palette.borrow();
      value
        .shadows(&self.shadows.borrow())
        .iter()
        .filter_map(|shadow| shadow.resolve(&palette))
        .map(|shadow| shadow.outset())
        .fold(0.0, f32::max)
    });
    let outline = node.rare_style.outline.as_ref().map_or(0.0, |outline| {
      outline
        .resolve(&self.palette.borrow(), &self.border_sizes.borrow())
        .map_or(0.0, |outline| outline.outset())
    });
    shadow.max(outline)
  }

  /// The box of `node` inside its padding, as `[x, y, width, height]` from its own corner.
  fn content_box(&self, node: &Node, size: Size) -> [f32; 4] {
    let padding = self.resolved_padding_for_size(node, size);
    [
      padding.left,
      padding.top,
      (size.width - padding.left - padding.right).max(0.0),
      (size.height - padding.top - padding.bottom).max(0.0),
    ]
  }

  fn layout_node_uncached_with_child_overrides(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> Arc<LayoutResult> {
    #[cfg(feature = "perf_profile")]
    let profile_start = Instant::now();
    #[cfg(feature = "perf_profile")]
    let profile_local_dirty = node.layout_cache.is_local_dirty();
    #[cfg(feature = "perf_profile")]
    let profile_descendant_dirty = node.layout_cache.is_descendant_dirty();
    #[cfg(feature = "perf_profile")]
    let profile_override_count = child_overrides
      .map(|overrides| {
        overrides
          .iter()
          .filter(|override_result| override_result.is_some())
          .count()
      })
      .unwrap_or(0);

    self.last_recalculated.set(true);
    // Said before anything of the node is laid out: what asks the node for its direction on the way (a padding
    // by start and end) is told this one.
    node.layout_cache.lay_out_in(self.direction.get());
    #[cfg(test)]
    crate::core::layout_dirty::LAYOUTS.with(|layouts| layouts.set(layouts.get() + 1));
    #[cfg(feature = "perf_profile")]
    self.trace.laid_out(node, constraints);
    let mut result = self.layout_node_box(glyph_engine, node, constraints, child_overrides);
    Self::apply_runtime_rect(node, &mut result);
    self.prepare_layout_result_tree(node, &mut result, false, None);
    let result = Arc::new(result);
    node.layout_cache.store_shared(constraints, result.clone());
    #[cfg(feature = "perf_profile")]
    {
      let elapsed = profile_start.elapsed();
      if elapsed >= SLOW_LAYOUT_NODE_THRESHOLD {
        tracing::trace!(
          target: "layout-profile",
          "[layout-profile] kind={} tag={} children={} overrides={} local_dirty={} descendant_dirty={} constraints={:.1}..{:.1}x{:.1}..{:.1} size={:.1}x{:.1} ms={:.3}",
          layout_kind_profile_name(node.layout_kind()),
          node.tag_name(),
          node.children().len(),
          profile_override_count,
          profile_local_dirty,
          profile_descendant_dirty,
          constraints.min_width,
          constraints.max_width,
          constraints.min_height,
          constraints.max_height,
          result.size.width,
          result.size.height,
          elapsed.as_secs_f64() * 1000.0,
        );
      }
    }
    result
  }

  fn layout_node_box(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let frame = node.effective_frame(FrameConstraints::default());
    // A padding by start and end is one of a side from here on, in the direction the node is laid out in.
    let padding = node.padding_by_side(self.direction.get());
    let frame_is_flat = frame != FrameConstraints::default();
    let padding_is_flat = padding != Padding::default() || self.text_input_scrollbar_lane(node) > 0.0;

    let mut result = if frame_is_flat || padding_is_flat {
      self.layout_flat_box(glyph_engine, node, constraints, &frame, &padding, child_overrides)
    } else {
      self.layout_node_content(
        glyph_engine,
        node,
        constraints,
        ResolvedPadding::default(),
        child_overrides,
      )
    };
    // On its way between a height in pixels and its content's, the node was laid out as high as its content and is
    // cut to the mix of the two: what is in it stays where it was laid out, and the rest is clipped.
    if let Some((px, content)) = node.fit_height() {
      result.size.height = (px + content * result.size.height)
        .max(constraints.min_height)
        .min(constraints.max_height);
    }
    self.lay_out_text_selection(glyph_engine, node, &mut result);
    self.lay_out_text_decorations(glyph_engine, node, &mut result);
    self.lay_out_inline_text(glyph_engine, node, &mut result);
    #[cfg(feature = "markdown")]
    self.lay_out_input_objects(glyph_engine, node, &mut result);
    result
  }

  /// Lays out what `node` holds inside `padding`, which `constraints` already
  /// leave out.
  fn layout_node_content(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    padding: ResolvedPadding,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    // What holds the rows of a table measures their cells before they are laid out at the widths that gives.
    if let Some(tracks) = node.measured_column_tracks() {
      self.measure_column_tracks(glyph_engine, node, tracks);
    }
    if let (Some(tracks), LayoutKind::Row { spacing, align, .. }) = (node.column_tracks(), node.layout_kind()) {
      let gap = spacing.resolve(&self.spacing.borrow(), constraints.max_width);
      return self.layout_track_row(glyph_engine, node, constraints, tracks, gap, *align, child_overrides);
    }
    match node.layout_kind() {
      LayoutKind::Leaf => self.layout_leaf(glyph_engine, node, constraints, padding),
      LayoutKind::Row {
        spacing,
        align,
        justify,
        wrap,
      } => {
        let spacing = spacing.resolve(&self.spacing.borrow(), constraints.max_width);
        self.layout_flex(
          glyph_engine,
          node,
          constraints,
          spacing,
          *align,
          *justify,
          *wrap,
          false,
          child_overrides,
        )
      }
      LayoutKind::Column {
        spacing,
        align,
        justify,
        wrap,
      } => {
        let spacing = spacing.resolve(&self.spacing.borrow(), constraints.max_height);
        self.layout_flex(
          glyph_engine,
          node,
          constraints,
          spacing,
          *align,
          *justify,
          *wrap,
          true,
          child_overrides,
        )
      }
      LayoutKind::Stack { align } => self.layout_stack(glyph_engine, node, constraints, *align, child_overrides),
      LayoutKind::Grid(spec) => self.layout_grid(glyph_engine, node, constraints, spec, child_overrides),
      LayoutKind::LogicalModifier => self.layout_passthrough(glyph_engine, node, constraints, child_overrides),
      LayoutKind::ScrollModifier { state, direction, .. } => {
        self.layout_scroll(glyph_engine, node, constraints, state, *direction, child_overrides)
      }
    }
  }

  fn apply_runtime_rect(node: &Node, result: &mut LayoutResult) {
    if let Some(rect) = node.element_override_rect() {
      result.size.width = rect.width;
      result.size.height = rect.height;
    }

    for (child_layout, child_node) in result.children.iter_mut().zip(node.children()) {
      if let Some(rect) = child_node.element_override_rect() {
        child_layout.offset.x = rect.relative_x;
        child_layout.offset.y = rect.relative_y;
      }
    }
  }

  // Leaf controls and scroll layout have large temporaries. Keep them out of
  // the dispatch frame that stays on the stack while containers recurse.
  #[inline(never)]
  fn layout_leaf(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    padding: ResolvedPadding,
  ) -> LayoutResult {
    match node.node_kind() {
      NodeKind::Text { state, style, .. } => {
        let source = node.text_content().unwrap_or_default();
        let resolved = self.text_by_side(node, style.resolve(&self.typography.borrow(), &self.palette.borrow()));
        let (content, force_display_text) = (source, false);
        return self.layout_text_node(
          glyph_engine,
          content,
          state,
          &resolved,
          constraints,
          node.text_wrap,
          node.text_overflow,
          style.max_lines(),
          force_display_text,
        );
      }
      NodeKind::RichText { state, spans, .. } => {
        // Its runs say where its lines start: by sides, in the direction the paragraph is laid out in.
        let spans = self.spans_by_side(node, spans);
        let spans: &[crate::layout::quad::RichTextSpan] = &spans;
        // Set by the engine of a text input, it breaks its rows where an input does.
        if let Some(typeset) = Self::typeset_of(node) {
          return self.layout_typeset_text(glyph_engine, node, spans, state, &typeset, constraints);
        }
        // A paragraph's objects take the width of their elements in its lines.
        if let Some((spans, _)) = self.object_spans(glyph_engine, node, spans, constraints.max_width) {
          return self.layout_rich_text_node(
            glyph_engine,
            &spans,
            state,
            constraints,
            node.text_wrap,
            node.text_overflow,
          );
        }
        return self.layout_rich_text_node(
          glyph_engine,
          spans,
          state,
          constraints,
          node.text_wrap,
          node.text_overflow,
        );
      }
      NodeKind::TextInput {
        state,
        style,
        placeholder_style,
      } => {
        let content = state.rendered_text_for_layout();
        // A multiline input's bar is at the end of a line, as a scroll container's is.
        if let Some((scroll, _)) = node.scroll_container() {
          scroll.set_starts_at_right(self.starts_at_right());
        }
        let (style, placeholder_style) = self.input_styles_by_side(node, style, placeholder_style.as_deref());
        let (style, placeholder_style) = (&style, placeholder_style.as_ref());
        // The room each object of a styled input takes in its text is the size of its child node.
        #[cfg(feature = "markdown")]
        let objects = {
          let room = Self::decorated_input_width(state, constraints);
          self.measure_input_objects(glyph_engine, node, state, room)
        };
        #[cfg(not(feature = "markdown"))]
        let objects: Vec<Option<Size>> = Vec::new();
        return self.layout_text_input(
          glyph_engine,
          state,
          &content,
          style,
          placeholder_style,
          constraints,
          padding,
          &objects,
        );
      }
      NodeKind::Checkbox { .. } => {
        let preferred = if let NodeKind::Checkbox { state } = node.node_kind() {
          let (width, height) = state.preferred_size(DEFAULT_CHECKBOX_WIDTH, DEFAULT_CHECKBOX_HEIGHT);
          node.intrinsic_size.unwrap_or(Size::new(width, height))
        } else {
          node
            .intrinsic_size
            .unwrap_or(Size::new(DEFAULT_CHECKBOX_WIDTH, DEFAULT_CHECKBOX_HEIGHT))
        };
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      NodeKind::Slider { .. } => {
        let preferred = if let NodeKind::Slider { state } = node.node_kind() {
          // A slider across has its least value where its line starts.
          state.set_starts_at_right(self.starts_at_right());
          let (width, height) = state.preferred_size(
            DEFAULT_SLIDER_WIDTH,
            DEFAULT_SLIDER_HEIGHT,
            DEFAULT_SLIDER_THUMB_MIN_SIZE,
          );
          node.intrinsic_size.unwrap_or(Size::new(width, height))
        } else {
          node
            .intrinsic_size
            .unwrap_or(Size::new(DEFAULT_SLIDER_WIDTH, DEFAULT_SLIDER_HEIGHT))
        };
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      NodeKind::Select { state } => {
        let trigger = state.style().resolved_trigger(false, false, false);
        let width = node
          .intrinsic_size
          .map(|size| size.width)
          .or(trigger.min_width)
          .unwrap_or(DEFAULT_SELECT_WIDTH);
        let height = node
          .intrinsic_size
          .map(|size| size.height)
          .or(trigger.min_height)
          .unwrap_or(DEFAULT_SELECT_HEIGHT);
        return LayoutResult {
          size: constraints.constrain(Size::new(width, height)),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(feature = "canvas")]
      NodeKind::Canvas { .. } => {
        return LayoutResult {
          size: constraints.constrain(node.intrinsic_size.unwrap_or(Size::new(300.0, 150.0))),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(feature = "raster")]
      NodeKind::Image { data, .. } => {
        let preferred = node
          .intrinsic_size
          .unwrap_or(Size::new(data.width() as f32, data.height() as f32));
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(feature = "raster")]
      NodeKind::Video { data, .. } => {
        let preferred = node
          .intrinsic_size
          .unwrap_or(Size::new(data.width() as f32, data.height() as f32));
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(feature = "image")]
      NodeKind::ResourceImage { .. } => {
        let preferred = node
          .intrinsic_size
          .unwrap_or(Size::new(DEFAULT_RESOURCE_WIDTH, DEFAULT_RESOURCE_HEIGHT));
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(feature = "canvas")]
      NodeKind::Svg { data } => {
        let preferred = node
          .intrinsic_size
          .unwrap_or(Size::new(data.viewbox_width(), data.viewbox_height()));
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      #[cfg(all(feature = "canvas", feature = "http"))]
      NodeKind::ResourceSvg { .. } => {
        let preferred = node
          .intrinsic_size
          .unwrap_or(Size::new(DEFAULT_RESOURCE_WIDTH, DEFAULT_RESOURCE_HEIGHT));
        return LayoutResult {
          size: constraints.constrain(preferred),
          children: vec![],
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        };
      }
      // Its paragraph places it (`inline_links`); on its own it has no box.
      #[cfg(feature = "markdown")]
      NodeKind::InlineLink { .. } => {}
      // Laid out as a stack of its placeholder until resolved; a leaf only
      // when the runtime turned it into an `Image`.
      #[cfg(feature = "image")]
      NodeKind::LoadingImage { .. } => {}
      NodeKind::Empty => {}
    }

    let preferred = node.intrinsic_size.unwrap_or_default();
    LayoutResult {
      size: constraints.constrain(preferred),
      children: vec![],
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  fn layout_text(
    &self,
    glyph_engine: &mut GlyphEngine,
    text: &str,
    style: &TextStyle,
    constraints: Constraints,
    wrap: bool,
  ) -> LayoutResult {
    let max_width = if wrap && bounded_text_width(constraints.max_width) {
      constraints.max_width
    } else {
      f32::MAX
    };
    let measured = glyph_engine.measure_text(text, style, max_width);
    let size = if wrap {
      constraints.constrain(measured)
    } else {
      Size::new(
        measured.width.max(constraints.min_width),
        measured.height.max(constraints.min_height),
      )
    };
    LayoutResult {
      size,
      children: vec![],
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  fn layout_text_node(
    &self,
    glyph_engine: &mut GlyphEngine,
    text: &str,
    state: &crate::node::node_kind::TextState,
    style: &TextStyle,
    constraints: Constraints,
    wrap: bool,
    overflow: TextOverflow,
    max_lines: Option<u32>,
    force_display_text: bool,
  ) -> LayoutResult {
    let effective_wrap = wrap && overflow == TextOverflow::Clip;
    let overflow_display_text = match overflow {
      // A wrapped text with a limit of lines ends in an ellipsis on the last line it may take.
      TextOverflow::Clip => max_lines
        .filter(|_| effective_wrap && bounded_text_width(constraints.max_width))
        .and_then(|lines| self.text_cut_to_lines(glyph_engine, text, style, constraints, lines as usize)),
      cut => self.ellipsize_text(glyph_engine, text, style, constraints.max_width, cut),
    };
    let layout_text = overflow_display_text.as_deref().unwrap_or(text);
    // What is drawn of a text cut on its one line ends at its ellipsis, short of its box.
    let drawn_width = overflow_display_text
      .as_deref()
      .filter(|_| overflow.is_ellipsis())
      .map(|drawn| self.text_width(glyph_engine, drawn, style));
    let display_text = (force_display_text || overflow_display_text.is_some()).then(|| Arc::from(layout_text));
    let render_wrap = effective_wrap && bounded_text_width(constraints.max_width);
    let mut size = if !state.selectable() && overflow_display_text.is_none() && constraints_are_tight(constraints) {
      Size::new(constraints.max_width, constraints.max_height)
    } else {
      self
        .layout_text(glyph_engine, layout_text, style, constraints, effective_wrap)
        .size
    };
    // A text cut on its one line keeps the room it was cut to, as `text-overflow: ellipsis` does: its alignment
    // places the cut run in it, and an end-aligned one ends at the room's end (issue #381).
    if drawn_width.is_some() && constraints.max_width.is_finite() {
      size.width = size.width.max(constraints.max_width);
    }
    // Selectable text gets its carets from the painted layout once its box
    // is known (`lay_out_text_selection`).
    let output = TextOutput {
      display_text,
      render_wrap,
      carets: None,
      text_top: 0.0,
      drawn_width,
      decoration: None,
      inline: None,
      typeset: None,
    };
    Self::text_result(state, size, output)
  }

  fn layout_rich_text_node(
    &self,
    glyph_engine: &mut GlyphEngine,
    spans: &[crate::layout::quad::RichTextSpan],
    state: &crate::node::node_kind::TextState,
    constraints: Constraints,
    wrap: bool,
    overflow: TextOverflow,
  ) -> LayoutResult {
    let effective_wrap = wrap && overflow == TextOverflow::Clip;
    let render_wrap = effective_wrap && bounded_text_width(constraints.max_width);
    let max_width = if render_wrap { constraints.max_width } else { f32::MAX };
    let display_text = state
      .selectable()
      .then(|| Arc::from(spans.iter().map(|span| span.text.as_str()).collect::<String>()));
    let measured = glyph_engine.measure_rich_text(spans, 1.0, max_width);
    let size = if effective_wrap {
      constraints.constrain(measured)
    } else {
      Size::new(
        measured.width.max(constraints.min_width),
        measured.height.max(constraints.min_height),
      )
    };
    // Selectable text gets its carets from the painted layout once its box
    // is known (`lay_out_text_selection`).
    let output = TextOutput {
      display_text,
      render_wrap,
      carets: None,
      text_top: 0.0,
      drawn_width: None,
      decoration: None,
      inline: None,
      typeset: None,
    };
    Self::text_result(state, size, output)
  }

  fn text_width(&self, glyph_engine: &mut GlyphEngine, text: &str, style: &TextStyle) -> f32 {
    glyph_engine.measure_text(text, style, f32::MAX).width
  }

  /// `text` cut to `max_width` with an ellipsis where `cut` says: at its end, its start or its middle. `None` where
  /// it fits.
  fn ellipsize_text(
    &self,
    glyph_engine: &mut GlyphEngine,
    text: &str,
    style: &TextStyle,
    max_width: f32,
    cut: TextOverflow,
  ) -> Option<String> {
    if text.is_empty() || !max_width.is_finite() {
      return None;
    }
    if max_width <= 0.0 {
      return Some(String::new());
    }
    if self.text_width(glyph_engine, text, style) <= max_width {
      return None;
    }

    const ELLIPSIS: &str = "…";
    let ellipsis_width = self.text_width(glyph_engine, ELLIPSIS, style);
    if ellipsis_width > max_width {
      return Some(String::new());
    }

    let boundaries: Vec<usize> = text
      .char_indices()
      .map(|(index, _)| index)
      .chain(std::iter::once(text.len()))
      .collect();
    let chars = boundaries.len() - 1;
    // The text with `kept` of its letters, the rest given way to the ellipsis where `cut` says. White space beside
    // the ellipsis is dropped: "schema…", never "schema …".
    let cut_to = |kept: usize| -> String {
      match cut {
        TextOverflow::ElipsisStart => format!("{ELLIPSIS}{}", text[boundaries[chars - kept]..].trim_start()),
        TextOverflow::ElipsisMiddle => {
          // The start keeps the odd letter.
          let (head, tail) = (kept.div_ceil(2), kept / 2);
          format!(
            "{}{ELLIPSIS}{}",
            text[..boundaries[head]].trim_end(),
            text[boundaries[chars - tail]..].trim_start()
          )
        }
        _ => format!("{}{ELLIPSIS}", text[..boundaries[kept]].trim_end()),
      }
    };
    let mut low = 0usize;
    let mut high = chars;
    while low < high {
      let mid = (low + high).div_ceil(2);
      if self.text_width(glyph_engine, &cut_to(mid), style) <= max_width {
        low = mid;
      } else {
        high = mid - 1;
      }
    }

    Some(cut_to(low))
  }

  fn layout_flex(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    spacing: f32,
    align: Alignment,
    justify: Justify,
    wrap: FlexWrap,
    vertical: bool,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let children = node.children();
    if children.is_empty() {
      return LayoutResult {
        size: constraints.constrain(Size::default()),
        children: vec![],
        text_layout: None,
        dropped: false,
        holds: SubtreeHolds::UNKNOWN,
        generation: 0,
        sticky_shifts: None,
        reach: crate::layout::layout_result::Reach::UNKNOWN,
      };
    }

    if wrap == FlexWrap::Wrap {
      return self.layout_flex_wrap(
        glyph_engine,
        node,
        constraints,
        spacing,
        align,
        justify,
        vertical,
        child_overrides,
      );
    }

    let layout_child_count = children.iter().filter(|child| !takes_no_room(child)).count();
    let total_spacing = spacing * (layout_child_count as f32 - 1.0).max(0.0);
    let max_main = if vertical {
      constraints.max_height
    } else {
      constraints.max_width
    };

    let mut grow_total = 0.0_f32;
    let mut shrink_total = 0.0_f32;
    // The one Vec of this line, kept as the result's children. The first pass
    // lays out the children sized on their own; a child that waits for its
    // share of the free room holds `self.awaiting_room` until the second.
    let mut child_layouts: Vec<ChildLayout> = Vec::with_capacity(children.len());

    for child in children {
      // What takes no room in the line: an overlay's declaration, and a child placed over the line, which is laid
      // out once the line's size is known.
      let result = if takes_no_room(child) {
        Arc::new(LayoutResult {
          size: Size::default(),
          children: Vec::new(),
          text_layout: None,
          dropped: false,
          holds: SubtreeHolds::UNKNOWN,
          generation: 0,
          sticky_shifts: None,
          reach: crate::layout::layout_result::Reach::UNKNOWN,
        })
      } else {
        let flex_params = child.state_flex();
        if let Some(params) = flex_params {
          grow_total += params.grow;
          shrink_total += give_way_factor(child);
        }
        if flex_params.is_some_and(|params| params.grow != 0.0 || params.basis.is_some()) {
          self.awaiting_room.clone()
        } else {
          let child_constraints = Self::non_flex_child_constraints(child, constraints, vertical);
          self.layout_child_node(
            glyph_engine,
            child_overrides,
            child_layouts.len(),
            child,
            child_constraints,
          )
        }
      };
      child_layouts.push(ChildLayout {
        offset: Offset::default(),
        result,
      });
    }

    let non_flex_main: f32 = child_layouts
      .iter()
      .filter(|layout| !Arc::ptr_eq(&layout.result, &self.awaiting_room))
      .map(|layout| main_size(&layout.result, vertical))
      .sum();

    let remaining = max_main - total_spacing - non_flex_main;
    // The bases of the children that wait for room come out of it first, as on the web: a growing child is its
    // basis and its share of what the bases leave.
    let bases: f32 = children
      .iter()
      .zip(&child_layouts)
      .filter(|(_, layout)| Arc::ptr_eq(&layout.result, &self.awaiting_room))
      .filter_map(|(child, _)| child.state_flex().and_then(|params| params.basis))
      .sum();
    // A line that fits without its drop marker drops it (`shrink_outcomes`): the marker's room, its size and the
    // spacing beside it, is the growing children's, or it would be left empty once the marker is gone.
    let marker_room = children
      .iter()
      .zip(&child_layouts)
      .find(|(child, _)| !takes_no_room(child) && child.shrink_rule().marker)
      .filter(|(_, layout)| !Arc::ptr_eq(&layout.result, &self.awaiting_room))
      .map(|(_, layout)| {
        let gap = if layout_child_count > 1 { spacing } else { 0.0 };
        main_size(&layout.result, vertical) + gap
      })
      .unwrap_or(0.0);
    let free = if marker_room > 0.0 && remaining.is_finite() && remaining - bases + marker_room >= 0.0 {
      remaining - bases + marker_room
    } else {
      remaining - bases
    };
    // A line of unbounded room that is to be at least so long (the content of a scroll container that fills its
    // viewport's width) grows its children into what that least length leaves, as a flex container with a least
    // size does on the web, where every child that waits for room has a basis to grow from. Nothing shrinks: the
    // line may be longer than that.
    let least_main = if vertical {
      constraints.min_height
    } else {
      constraints.min_width
    };
    let all_based = children
      .iter()
      .zip(&child_layouts)
      .filter(|(_, layout)| Arc::ptr_eq(&layout.result, &self.awaiting_room))
      .all(|(child, _)| child.state_flex().is_some_and(|params| params.basis.is_some()));
    let free = if !remaining.is_finite() && all_based && least_main.is_finite() {
      let floor = least_main - total_spacing - non_flex_main - bases;
      if floor > 0.0 { floor } else { free }
    } else {
      free
    };

    let mut overflow = LineOverflow::new(
      FreeRoom {
        remaining,
        free,
        grow_total,
      },
      vertical,
    );
    for (i, child) in children.iter().enumerate() {
      if !Arc::ptr_eq(&child_layouts[i].result, &self.awaiting_room) {
        continue;
      }
      // Only a flex child waits for free room, but its flex params are read
      // again here: a state style that changed since the first pass (its
      // interaction state is shared across clones) may have taken them away.
      // Such a child is laid out as the first pass would have laid it out
      // now; the change marks its layout dirty, so the next pass agrees.
      let Some(params) = child.state_flex() else {
        let child_constraints = Self::non_flex_child_constraints(child, constraints, vertical);
        child_layouts[i].result = self.layout_child_node(glyph_engine, child_overrides, i, child, child_constraints);
        continue;
      };
      // An unbounded main axis has no free space to grow into: a growing
      // child gets its basis, or its natural size without one. Growing by
      // an infinite remainder would lay it out at an infinite size.
      if !remaining.is_finite() && params.basis.is_none() {
        let child_constraints = Self::non_flex_child_constraints(child, constraints, vertical);
        child_layouts[i].result = self.layout_child_node(glyph_engine, child_overrides, i, child, child_constraints);
        continue;
      }
      let basis_size = params.basis.unwrap_or(0.0);
      let flex_size = if free.is_finite() && free > 0.0 && grow_total > 0.0 {
        basis_size + free * (params.grow / grow_total)
      } else {
        basis_size
      };
      // A growing child that gives way by the line's rules is not squeezed into the room the others leave before
      // any of them gives way: where that room is less than its own size, it is its own size, and what the line
      // is then short of is shared by the rules, by order and by size, among all that give way, it among them.
      if grows_and_gives_way(child) && others_give_way(children, i) {
        let own = Self::non_flex_child_constraints(child, constraints, vertical);
        let natural = self.layout_child_node(glyph_engine, child_overrides, i, child, own);
        if main_size(&natural, vertical) > flex_size + GROWN_TOLERANCE {
          overflow.add_granted(&natural, flex_size);
          child_layouts[i].result = natural;
          continue;
        }
      }
      let child_constraints = if vertical {
        Constraints {
          min_width: 0.0,
          max_width: constraints.max_width,
          min_height: flex_size,
          max_height: flex_size,
        }
      } else {
        Constraints {
          min_width: flex_size,
          max_width: flex_size,
          min_height: 0.0,
          max_height: constraints.max_height,
        }
      };
      let result = self.layout_child_node(glyph_engine, child_overrides, i, child, child_constraints);
      overflow.add_granted(&result, flex_size);
      child_layouts[i].result = result;
    }

    // A line with no bound on its main axis but a least length (a row that fills the viewport of a scroll across)
    // grows its growing children into the room that length leaves past what they need, as a flex container with a
    // least width does on the web. Nothing shrinks: a line that needs more than its least length keeps its size.
    let least_main = if vertical {
      constraints.min_height
    } else {
      constraints.min_width
    };
    if !remaining.is_finite() && least_main.is_finite() && grow_total > 0.0 {
      let used: f32 = child_layouts
        .iter()
        .map(|layout| main_size(&layout.result, vertical))
        .sum::<f32>()
        + total_spacing;
      let spare = least_main - used;
      if spare > 0.0 {
        for (i, child) in children.iter().enumerate() {
          if takes_no_room(child) {
            continue;
          }
          let Some(params) = child.state_flex().filter(|params| params.grow > 0.0) else {
            continue;
          };
          let size = main_size(&child_layouts[i].result, vertical) + spare * (params.grow / grow_total);
          let child_constraints = if vertical {
            Constraints {
              min_width: 0.0,
              max_width: constraints.max_width,
              min_height: size,
              max_height: size,
            }
          } else {
            Constraints {
              min_width: size,
              max_width: size,
              min_height: 0.0,
              max_height: constraints.max_height,
            }
          };
          child_layouts[i].result = self.layout_child_node(glyph_engine, child_overrides, i, child, child_constraints);
        }
      }
    }

    let collapsed = self.shrink_flex_line(
      glyph_engine,
      &FlexShrinkLine {
        children,
        constraints,
        max_main,
        overflow: overflow.total(),
        spacing,
        shrink_total,
        vertical,
        collapsed: self.is_collapsed(node),
      },
      &mut child_layouts,
      child_overrides,
    );
    self.grow_into_dropped_room(
      glyph_engine,
      children,
      &mut child_layouts,
      child_overrides,
      &collapsed,
      DroppedRoom {
        constraints,
        max_main,
        spacing,
        vertical,
      },
    );

    // Dropped children take no spacing.
    let line_main = |child_layouts: &[ChildLayout]| -> f32 {
      let line_child_count = child_layouts
        .iter()
        .zip(children.iter())
        .filter(|(layout, child)| occupies_line(child, &layout.result))
        .count();
      let total_spacing = spacing * (line_child_count as f32 - 1.0).max(0.0);
      child_layouts
        .iter()
        .zip(children.iter())
        .filter(|(layout, child)| occupies_line(child, &layout.result))
        .map(|(layout, _)| main_size(&layout.result, vertical))
        .sum::<f32>()
        + total_spacing
    };
    let mut total_main = line_main(&child_layouts);
    // A child that dropped can free more than the line needed. What is left is the growing children's, as free room
    // is: a spacer between two groups keeps the second at the end of the line once a child of the first has dropped.
    let left = max_main - total_main;
    let dropped_any = child_layouts.iter().any(|layout| layout.result.dropped);
    if dropped_any && left.is_finite() && left > 0.5 && grow_total > 0.0 {
      for (i, child) in children.iter().enumerate() {
        let Some(params) = child.state_flex().filter(|params| params.grow > 0.0) else {
          continue;
        };
        if !occupies_line(child, &child_layouts[i].result) {
          continue;
        }
        let size = main_size(&child_layouts[i].result, vertical) + left * (params.grow / grow_total);
        let child_constraints = if vertical {
          Constraints {
            min_width: 0.0,
            max_width: constraints.max_width,
            min_height: size,
            max_height: size,
          }
        } else {
          Constraints {
            min_width: size,
            max_width: size,
            min_height: 0.0,
            max_height: constraints.max_height,
          }
        };
        child_layouts[i].result = self.layout_child_node(glyph_engine, child_overrides, i, child, child_constraints);
      }
      total_main = line_main(&child_layouts);
    }

    let max_cross: f32 = child_layouts
      .iter()
      .zip(children.iter())
      .filter(|(layout, child)| occupies_line(child, &layout.result))
      .map(|(layout, _)| {
        let r = &layout.result;
        if vertical { r.size.width } else { r.size.height }
      })
      .fold(0.0_f32, f32::max);

    let size = if vertical {
      constraints.constrain(Size::new(max_cross, total_main))
    } else {
      constraints.constrain(Size::new(total_main, max_cross))
    };

    let container_cross = if vertical { size.width } else { size.height };

    if matches!(align, Alignment::Stretch) {
      for (i, child) in children.iter().enumerate() {
        if !occupies_line(child, &child_layouts[i].result) {
          continue;
        }
        let r = &child_layouts[i].result;
        let child_cross = if vertical { r.size.width } else { r.size.height };
        if child_cross < container_cross {
          let stretch_constraints = Self::stretch_constraints(child, constraints, r.size, container_cross, vertical);
          child_layouts[i].result = if collapsed.get(i) == Some(&true) {
            self.layout_collapsed(glyph_engine, child, stretch_constraints)
          } else {
            self.layout_child_node(glyph_engine, child_overrides, i, child, stretch_constraints)
          };
        }
      }
    }

    self.position_flex_line(children, &mut child_layouts, &size, spacing, align, justify, vertical);
    self.place_over_line(glyph_engine, children, &mut child_layouts, size, child_overrides);

    LayoutResult {
      size,
      children: child_layouts,
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  /// Lays out the children of a line that are placed over it (`.absolute_position(x, y)`): out of the line's
  /// flow, sized against the line as it came out, and put at their own place in it, as a stack and a grid place
  /// theirs. They take no room and no spacing, and what follows them stands where it would without them.
  fn place_over_line(
    &self,
    glyph_engine: &mut GlyphEngine,
    children: &[Node],
    child_layouts: &mut [ChildLayout],
    size: Size,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) {
    let laid_out = Constraints::loose(size);
    for (index, child) in children.iter().enumerate() {
      if !placed_over_line(child) {
        continue;
      }
      let Position::Absolute { x, y, width, height } = child.position() else {
        continue;
      };
      let positioned = Self::absolute_child_constraints(child, laid_out);
      let mut result = self.layout_child_node(glyph_engine, child_overrides, index, child, positioned);
      if let Some(width) = width.and_then(|width| Self::resolve_dimension(width, size.width)) {
        Arc::make_mut(&mut result).size.width = width;
      }
      if let Some(height) = height.and_then(|height| Self::resolve_dimension(height, size.height)) {
        Arc::make_mut(&mut result).size.height = height;
      }
      child_layouts[index] = ChildLayout {
        offset: Self::apply_relative_position(child, Offset::new(x, y), result.size),
        result,
      };
    }
  }

  /// The constraints a line of `line` stretches `child` across it with: as long as it was `measured`, and `cross`
  /// wide in a column, high in a row. A child whose length is a share of the line (a width, or a most width, in
  /// percent) keeps the line's room to take its share of: held at the length it was measured at, it would take
  /// the share again, of itself, and a quarter of the line would be a sixteenth of it.
  fn stretch_constraints(child: &Node, line: Constraints, measured: Size, cross: f32, vertical: bool) -> Constraints {
    let shares = child.state_flex().is_none() && Self::has_percent_main_length(child, vertical);
    if vertical {
      Constraints {
        min_width: cross,
        max_width: cross,
        min_height: if shares { 0.0 } else { measured.height },
        max_height: if shares { line.max_height } else { measured.height },
      }
    } else {
      Constraints {
        min_width: if shares { 0.0 } else { measured.width },
        max_width: if shares { line.max_width } else { measured.width },
        min_height: cross,
        max_height: cross,
      }
    }
  }

  /// Whether the length of `child` along its line, or the most it may be, is a share of the line.
  fn has_percent_main_length(child: &Node, vertical: bool) -> bool {
    let own = child.state_frame().is_some_and(|frame| {
      let dimensions = if vertical {
        [frame.height, frame.max_height]
      } else {
        [frame.width, frame.max_width]
      };
      dimensions
        .into_iter()
        .flatten()
        .any(|dimension| matches!(dimension, Dimension::Pct(_)))
    });
    own
      || (matches!(child.layout_kind(), LayoutKind::LogicalModifier)
        && child
          .children()
          .first()
          .is_some_and(|child| Self::has_percent_main_length(child, vertical)))
  }

  /// The constraints of a child of a line that is sized on its own: no bound on the line's axis, the line's own
  /// across it.
  fn non_flex_child_constraints(child: &Node, constraints: Constraints, vertical: bool) -> Constraints {
    let bounds_percent_main = Self::has_percent_main_frame(child, vertical);
    // A single-line ellipsized Text needs the row's finite width during its
    // first layout pass. Without it, the text measures at intrinsic width and
    // an enclosing flex/clip cell only clips the glyphs after layout, so the
    // requested ellipsis is never produced.
    // A shrinking text that drops out whole (`ShrinkLimit::Drop`) is
    // measured at its full width: measured inside the row it would ellipsize
    // instead of dropping. Without a shrink factor it never drops, so it
    // ellipsizes like any other text.
    let drops_whole =
      child.shrink_rule().limit == ShrinkLimit::Drop && child.state_flex().is_some_and(|params| params.shrink > 0.0);
    let bounds_ellipsized_text =
      !vertical && child.text_overflow.is_ellipsis() && constraints.max_width.is_finite() && !drops_whole;

    if vertical {
      Constraints {
        min_width: 0.0,
        max_width: constraints.max_width,
        min_height: 0.0,
        max_height: if bounds_percent_main {
          constraints.max_height
        } else {
          f32::INFINITY
        },
      }
    } else {
      Constraints {
        min_width: 0.0,
        max_width: if bounds_percent_main || bounds_ellipsized_text {
          constraints.max_width
        } else {
          f32::INFINITY
        },
        min_height: 0.0,
        max_height: constraints.max_height,
      }
    }
  }

  fn has_percent_main_frame(child: &Node, vertical: bool) -> bool {
    let has_own_percent_frame = child.state_frame().is_some_and(|frame| {
      let dimensions = if vertical {
        [frame.height, frame.min_height, frame.max_height]
      } else {
        [frame.width, frame.min_width, frame.max_width]
      };

      dimensions
        .into_iter()
        .flatten()
        .any(|dimension| matches!(dimension, Dimension::Pct(_)))
    });

    has_own_percent_frame
      || (matches!(child.layout_kind(), LayoutKind::LogicalModifier)
        && child
          .children()
          .first()
          .is_some_and(|child| Self::has_percent_main_frame(child, vertical)))
  }

  fn position_flex_line(
    &self,
    children: &[Node],
    child_layouts: &mut [ChildLayout],
    container_size: &Size,
    spacing: f32,
    align: Alignment,
    justify: Justify,
    vertical: bool,
  ) {
    let container_main = if vertical {
      container_size.height
    } else {
      container_size.width
    };
    let container_cross = if vertical {
      container_size.width
    } else {
      container_size.height
    };
    let children_main: f32 = child_layouts
      .iter()
      .zip(children.iter())
      .filter(|(layout, child)| occupies_line(child, &layout.result))
      .map(|(layout, _)| main_size(&layout.result, vertical))
      .sum();
    let free_space = (container_main - children_main).max(0.0);
    let layout_child_count = child_layouts
      .iter()
      .zip(children.iter())
      .filter(|(layout, child)| occupies_line(child, &layout.result))
      .count();
    let n = layout_child_count as f32;

    let (leading, gap) = match justify {
      Justify::Start => (0.0, spacing),
      Justify::End => (free_space - spacing * (n - 1.0), spacing),
      Justify::Center => ((free_space - spacing * (n - 1.0)) / 2.0, spacing),
      Justify::SpaceBetween => {
        if n > 1.0 {
          (0.0, free_space / (n - 1.0))
        } else {
          (0.0, 0.0)
        }
      }
      Justify::SpaceAround => {
        let g = if n > 0.0 { free_space / n } else { 0.0 };
        (g / 2.0, g)
      }
      Justify::SpaceEvenly => {
        let g = if n > 0.0 { free_space / (n + 1.0) } else { 0.0 };
        (g, g)
      }
    };

    let mut main_cursor = leading;
    let mut positioned_layout_children = 0usize;
    // A row's children follow one another from its start, and a column's are aligned from it.
    let rtl = self.starts_at_right();
    let width = container_size.width;

    for (layout, child) in child_layouts.iter_mut().zip(children.iter()) {
      let result = &layout.result;
      if !occupies_line(child, result) {
        // A dropped child sits, at zero size, where the next child starts.
        layout.offset = match (result.dropped, vertical) {
          (false, _) => Offset::default(),
          (true, true) => Offset::new(from_left(rtl, 0.0, 0.0, width), main_cursor),
          (true, false) => Offset::new(from_left(rtl, main_cursor, 0.0, width), 0.0),
        };
        continue;
      }

      let child_main = if vertical {
        result.size.height
      } else {
        result.size.width
      };
      let child_cross = if vertical {
        result.size.width
      } else {
        result.size.height
      };
      let cross_offset = align.cross_offset(container_cross, child_cross);

      let offset = if vertical {
        Offset::new(from_left(rtl, cross_offset, child_cross, width), main_cursor)
      } else {
        Offset::new(from_left(rtl, main_cursor, child_main, width), cross_offset)
      };
      layout.offset = Self::apply_relative_position(child, offset, layout.result.size);

      positioned_layout_children += 1;
      main_cursor += child_main
        + if positioned_layout_children < layout_child_count {
          gap
        } else {
          0.0
        };
    }
  }

  fn layout_flex_wrap(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    spacing: f32,
    align: Alignment,
    justify: Justify,
    vertical: bool,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let children = node.children();
    let max_main = if vertical {
      constraints.max_height
    } else {
      constraints.max_width
    };

    // The children the lines are made of, by their place among all of them: a child placed over the row
    // (`.absolute_position(x, y)`) is in no line, and is laid out once the row's size is known.
    let flow = LineFlow::of(children);
    let mut child_layouts: Vec<ChildLayout> = Vec::with_capacity(flow.len());
    for index in (0..flow.len()).map(|placed| flow.at(placed)) {
      let child = &children[index];
      // Keep natural children intrinsic, but resolve percentage frames
      // against the finite content constraints, as in the non-wrap path.
      // The container's min cross-constraint must not stretch wrapped items.
      // A growing child with a basis is its basis long when the lines are broken, and one without is its own size;
      // either grows into what is left of its line after: an input after the tags of a box, which keeps a least
      // room on their line.
      let c = match wrap_basis(child) {
        Some(basis) => main_tight(constraints, basis, vertical),
        None => Self::non_flex_child_constraints(child, constraints, vertical),
      };
      child_layouts.push(ChildLayout {
        offset: Offset::default(),
        result: self.layout_child_node(glyph_engine, child_overrides, index, child, c),
      });
    }

    // The lines are broken, grown and stretched first: the row is as long as its longest line, and each line is
    // placed in the row as it then is.
    struct WrapLine {
      start: usize,
      end: usize,
      /// Where the line starts across the row, and how much of it the line takes.
      cross_start: f32,
      cross: f32,
    }
    let mut lines: Vec<WrapLine> = Vec::new();
    let mut cross_cursor = 0.0_f32;
    let mut max_main_used = 0.0_f32;
    let mut line_start = 0;

    while line_start < child_layouts.len() {
      let line_end = wrap_line_end(&child_layouts, line_start, spacing, max_main, vertical);
      let used = child_layouts[line_start..line_end]
        .iter()
        .map(|layout| main_size(&layout.result, vertical))
        .sum::<f32>()
        + spacing * (line_end - line_start).saturating_sub(1) as f32;
      // A growing child takes its share of the room its line has left, over what it was when the lines were broken:
      // its basis, or its own size without one. A line it is alone on and longer than is all it gets, as the room
      // of a row of one line is.
      let grow_total: f32 = (line_start..line_end)
        .filter_map(|placed| wrap_grow(&children[flow.at(placed)]))
        .sum();
      if max_main.is_finite() && grow_total > 0.0 && (max_main > used || line_end - line_start == 1) {
        for placed in line_start..line_end {
          let index = flow.at(placed);
          let child = &children[index];
          let Some(grow) = wrap_grow(child) else {
            continue;
          };
          let grown = main_size(&child_layouts[placed].result, vertical) + (max_main - used) * grow / grow_total;
          let c = main_tight(constraints, grown.max(0.0), vertical);
          child_layouts[placed].result = self.layout_child_node(glyph_engine, child_overrides, index, child, c);
        }
      }
      let line = &mut child_layouts[line_start..line_end];

      let line_cross: f32 = line
        .iter()
        .map(|layout| {
          let r = &layout.result;
          if vertical { r.size.width } else { r.size.height }
        })
        .fold(0.0_f32, f32::max);

      // Stretched, each item of a line is as high (or, in a column, as wide) as the highest of its line, as CSS
      // stretches the items of a wrapping flex line.
      if matches!(align, Alignment::Stretch) {
        for (j, layout) in line.iter_mut().enumerate() {
          let r = &layout.result;
          let child_cross = if vertical { r.size.width } else { r.size.height };
          if child_cross >= line_cross {
            continue;
          }
          let index = flow.at(line_start + j);
          let c = Self::stretch_constraints(&children[index], constraints, r.size, line_cross, vertical);
          layout.result = self.layout_child_node(glyph_engine, child_overrides, index, &children[index], c);
        }
      }

      let children_main: f32 = line
        .iter()
        .map(|layout| main_size(&layout.result, vertical))
        .sum::<f32>();
      let line_main_total = children_main + spacing * (line.len() as f32 - 1.0).max(0.0);
      max_main_used = max_main_used.max(line_main_total);

      lines.push(WrapLine {
        start: line_start,
        end: line_end,
        cross_start: cross_cursor,
        cross: line_cross,
      });
      cross_cursor += line_cross + spacing;
      line_start = line_end;
    }

    let total_cross = (cross_cursor - spacing).max(0.0);
    let size = if vertical {
      constraints.constrain(Size::new(total_cross, max_main_used))
    } else {
      constraints.constrain(Size::new(max_main_used, total_cross))
    };

    // Each line is justified in the row's own box, as the line of a row that does not wrap is: in the room the row
    // was given, a line shorter than the longest was put past the row's end.
    let container_main = if vertical { size.height } else { size.width };
    let rtl = self.starts_at_right();
    for WrapLine {
      start,
      end,
      cross_start,
      cross: line_cross,
    } in lines
    {
      let line = &mut child_layouts[start..end];
      let children_main: f32 = line
        .iter()
        .map(|layout| main_size(&layout.result, vertical))
        .sum::<f32>();
      let free_space = (container_main - children_main).max(0.0);
      let n = line.len() as f32;
      let (leading, gap) = match justify {
        Justify::Start => (0.0, spacing),
        Justify::End => (free_space - spacing * (n - 1.0), spacing),
        Justify::Center => ((free_space - spacing * (n - 1.0)) / 2.0, spacing),
        Justify::SpaceBetween => {
          if n > 1.0 {
            (0.0, free_space / (n - 1.0))
          } else {
            (0.0, 0.0)
          }
        }
        Justify::SpaceAround => {
          let g = free_space / n;
          (g / 2.0, g)
        }
        Justify::SpaceEvenly => {
          let g = free_space / (n + 1.0);
          (g, g)
        }
      };

      let mut main_cursor = leading;
      for (j, layout) in line.iter_mut().enumerate() {
        let child_main = main_size(&layout.result, vertical);
        let child_cross = if vertical {
          layout.result.size.width
        } else {
          layout.result.size.height
        };
        let cross_offset = align.cross_offset(line_cross, child_cross) + cross_start;
        // A line's children follow one another from the row's start, and a column's lines do.
        let offset = if vertical {
          Offset::new(from_left(rtl, cross_offset, child_cross, size.width), main_cursor)
        } else {
          Offset::new(from_left(rtl, main_cursor, child_main, size.width), cross_offset)
        };
        layout.offset = Self::apply_relative_position(&children[flow.at(start + j)], offset, layout.result.size);
        main_cursor += child_main + if j < (n as usize - 1) { gap } else { 0.0 };
      }
    }

    // Every child has its place in the result: those of the lines as they were laid out, and those placed over
    // the row, which are laid out in its size.
    let child_layouts = if flow.is_whole() {
      child_layouts
    } else {
      let mut all: Vec<ChildLayout> = Vec::with_capacity(children.len());
      let mut lined = child_layouts.into_iter();
      for child in children {
        all.push(match placed_over_line(child) {
          true => ChildLayout {
            offset: Offset::default(),
            result: Self::unplaced_child(),
          },
          false => lined.next().expect("a child of the lines was laid out"),
        });
      }
      self.place_over_line(glyph_engine, children, &mut all, size, child_overrides);
      all
    };

    LayoutResult {
      size,
      children: child_layouts,
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  fn layout_stack(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    align: StackAlignment,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let children = node.children();
    let child_constraints = constraints.loosen_width().loosen_height();
    let mut child_layouts: Vec<ChildLayout> = Vec::with_capacity(children.len());
    // A child laid out only at some sizes of the stack waits for that size: it is placed once the others made it.
    let mut bounded = false;
    for (index, child) in children.iter().enumerate() {
      if child.drop_outside_bounds().is_some() {
        bounded = true;
        child_layouts.push(ChildLayout {
          offset: Offset::default(),
          result: Self::unplaced_child(),
        });
        continue;
      }
      let result = match child.position() {
        Position::Absolute { width, height, .. } => {
          let resolved_width = width.and_then(|size| Self::resolve_dimension(size, constraints.max_width));
          let resolved_height = height.and_then(|size| Self::resolve_dimension(size, constraints.max_height));
          let positioned_constraints = Self::absolute_child_constraints(child, constraints);
          let mut result = self.layout_child_node(glyph_engine, child_overrides, index, child, positioned_constraints);
          if let Some(width) = resolved_width {
            Arc::make_mut(&mut result).size.width = width;
          }
          if let Some(height) = resolved_height {
            Arc::make_mut(&mut result).size.height = height;
          }
          result
        }
        _ => self.layout_child_node(glyph_engine, child_overrides, index, child, child_constraints),
      };
      child_layouts.push(ChildLayout {
        offset: Offset::default(),
        result,
      });
    }

    let (max_width, max_height) = children
      .iter()
      .zip(child_layouts.iter())
      .filter(|(child, _)| {
        !matches!(child.position(), Position::Absolute { .. }) && child.drop_outside_bounds().is_none()
      })
      .fold((0.0_f32, 0.0_f32), |(width, height), (_, layout)| {
        (
          width.max(layout.result.size.width),
          height.max(layout.result.size.height),
        )
      });
    let size = constraints.constrain(Size::new(max_width, max_height));

    if bounded {
      let laid_out = Constraints::loose(size);
      for (index, (layout, child)) in child_layouts.iter_mut().zip(children.iter()).enumerate() {
        let Some(bounds) = child.drop_outside_bounds() else {
          continue;
        };
        layout.result = if !bounds.holds(size) {
          let zero = Constraints::tight(Size::default());
          let mut dropped = self.layout_child_node(glyph_engine, child_overrides, index, child, zero);
          Arc::make_mut(&mut dropped).size = Size::default();
          Arc::make_mut(&mut dropped).dropped = true;
          dropped
        } else if let Position::Absolute { width, height, .. } = child.position() {
          let positioned_constraints = Self::absolute_child_constraints(child, laid_out);
          let mut result = self.layout_child_node(glyph_engine, child_overrides, index, child, positioned_constraints);
          if let Some(width) = width.and_then(|width| Self::resolve_dimension(width, size.width)) {
            Arc::make_mut(&mut result).size.width = width;
          }
          if let Some(height) = height.and_then(|height| Self::resolve_dimension(height, size.height)) {
            Arc::make_mut(&mut result).size.height = height;
          }
          result
        } else {
          self.layout_child_node(glyph_engine, child_overrides, index, child, laid_out)
        };
      }
    }

    // A share of the stack that its constraints left unbounded is a share of the stack as its other children make
    // it, as an absolutely placed box's is of its container's: a layer over what a stack holds, as high as that.
    let unbounded = (!constraints.max_width.is_finite(), !constraints.max_height.is_finite());
    if unbounded.0 || unbounded.1 {
      let laid_out = Constraints::loose(size);
      for (index, (layout, child)) in child_layouts.iter_mut().zip(children.iter()).enumerate() {
        let Position::Absolute { width, height, .. } = child.position() else {
          continue;
        };
        let share = |dimension: Option<Dimension>| matches!(dimension, Some(Dimension::Pct(_)));
        if !((unbounded.0 && share(width)) || (unbounded.1 && share(height))) {
          continue;
        }
        let positioned_constraints = Self::absolute_child_constraints(child, laid_out);
        let mut result = self.layout_child_node(glyph_engine, child_overrides, index, child, positioned_constraints);
        if let Some(width) = width.and_then(|width| Self::resolve_dimension(width, size.width)) {
          Arc::make_mut(&mut result).size.width = width;
        }
        if let Some(height) = height.and_then(|height| Self::resolve_dimension(height, size.height)) {
          Arc::make_mut(&mut result).size.height = height;
        }
        layout.result = result;
      }
    }

    let rtl = self.starts_at_right();
    for (layout, child) in child_layouts.iter_mut().zip(children.iter()) {
      layout.offset = Self::stack_child_offset(child, align, size, layout.result.size, rtl);
    }

    LayoutResult {
      size,
      children: child_layouts,
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  /// Where a stack of `size` that aligns its children by `align` puts `child`, laid out at `child_size`: from
  /// the right where `rtl` says its start is there. A child put outright is where it says.
  fn stack_child_offset(child: &Node, align: StackAlignment, size: Size, child_size: Size, rtl: bool) -> Offset {
    match child.position() {
      Position::Absolute { x, y, .. } => Self::apply_relative_position(child, Offset::new(x, y), child_size),
      _ => {
        let child_align = child
          .align_self()
          .map(|align| align.to_stack_alignment())
          .unwrap_or(align);
        let aligned = child_align.resolve_offset(size, child_size);
        let aligned = Offset::new(from_left(rtl, aligned.x, child_size.width, size.width), aligned.y);
        Self::apply_relative_position(child, aligned, child_size)
      }
    }
  }

  /// What stands in a stack's results for a child with `.drop_outside(...)` until the stack's size is known.
  fn unplaced_child() -> Arc<LayoutResult> {
    Arc::new(LayoutResult {
      size: Size::default(),
      children: Vec::new(),
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    })
  }

  /// Where a child of `size` is, laid out at `offset`: moved by its own offset and by the shares of its size
  /// it asks for.
  fn apply_relative_position(node: &Node, offset: Offset, size: Size) -> Offset {
    node
      .offset_for_size(size)
      .map(|relative| Offset::new(offset.x + relative.x, offset.y + relative.y))
      .unwrap_or(offset)
  }

  /// The node's padding at `size`, with a multiline text input's scrollbar
  /// lane ([`Self::text_input_scrollbar_lane`]) counted in its right side as
  /// layout counts it: inside it is the box the content is laid out and
  /// painted in.
  pub(crate) fn resolved_padding_for_size(&self, node: &Node, size: Size) -> ResolvedPadding {
    // Asked while the node is laid out and long after (a paint, a press): its direction is the one its layouts
    // are kept in, which the layout says as it begins.
    let direction = node.layout_cache.laid_out_in();
    let padding = node.padding_by_side(direction);
    let scrollbar_lane = self.text_input_scrollbar_lane(node);
    if padding == Padding::default() && scrollbar_lane == 0.0 {
      return ResolvedPadding::default();
    }

    // The lane is at the end of a line, where the bar is: the right, and the left right to left.
    let (lane_left, lane_right) = if direction.is_rtl() {
      (scrollbar_lane, 0.0)
    } else {
      (0.0, scrollbar_lane)
    };
    let spacing = self.spacing.borrow();
    ResolvedPadding {
      left: padding.get_left().resolve(&spacing, size.width) + lane_left,
      top: padding.get_top().resolve(&spacing, size.height),
      right: padding.get_right().resolve(&spacing, size.width) + lane_right,
      bottom: padding.get_bottom().resolve(&spacing, size.height),
    }
  }

  fn layout_flat_box(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    frame: &FrameConstraints,
    padding: &Padding,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let outer_constraints = self.frame_constraints_for_node(node, constraints, frame);
    let parent_w = outer_constraints.max_width;
    let parent_h = outer_constraints.max_height;
    // The theme's spacing is read here and let go: what is in the box may carry a theme of its own, whose
    // values take the place of these while it is laid out (`theme_scope.rs`).
    let (left, right, top, bottom) = {
      // A multiline input's bar has its lane at the end of a line: the right, and the left right to left.
      let lane = self.text_input_scrollbar_lane(node);
      let (lane_left, lane_right) = if self.starts_at_right() {
        (lane, 0.0)
      } else {
        (0.0, lane)
      };
      let spacing = self.spacing.borrow();
      (
        padding.get_left().resolve(&spacing, parent_w) + lane_left,
        padding.get_right().resolve(&spacing, parent_w) + lane_right,
        padding.get_top().resolve(&spacing, parent_h),
        padding.get_bottom().resolve(&spacing, parent_h),
      )
    };
    let h_pad = left + right;
    let v_pad = top + bottom;

    let inner_constraints = Constraints {
      min_width: (outer_constraints.min_width - h_pad).max(0.0),
      max_width: (outer_constraints.max_width - h_pad).max(0.0),
      min_height: (outer_constraints.min_height - v_pad).max(0.0),
      max_height: (outer_constraints.max_height - v_pad).max(0.0),
    };

    let resolved = ResolvedPadding {
      left,
      top,
      right,
      bottom,
    };
    let mut result = self.layout_node_content(glyph_engine, node, inner_constraints, resolved, child_overrides);
    result.size = outer_constraints.constrain(Size::new(result.size.width + h_pad, result.size.height + v_pad));

    if left != 0.0 || top != 0.0 {
      for child in &mut result.children {
        child.offset.x += left;
        child.offset.y += top;
      }
    }

    result
  }

  fn frame_constraints_for_node(&self, node: &Node, constraints: Constraints, frame: &FrameConstraints) -> Constraints {
    let resolved_width = frame
      .width
      .and_then(|size| Self::resolve_dimension(size, constraints.max_width));
    let resolved_height = frame
      .height
      .and_then(|size| Self::resolve_dimension(size, constraints.max_height));
    let resolved_min_width = frame
      .min_width
      .and_then(|size| Self::resolve_dimension(size, constraints.max_width));
    let resolved_max_width = frame
      .max_width
      .and_then(|size| Self::resolve_dimension(size, constraints.max_width));
    let resolved_min_height = frame
      .min_height
      .and_then(|size| Self::resolve_dimension(size, constraints.max_height));
    let resolved_max_height = frame
      .max_height
      .and_then(|size| Self::resolve_dimension(size, constraints.max_height));

    let flex_child = node.state_flex().is_some();
    let tight_width = constraints.min_width == constraints.max_width;
    let tight_height = constraints.min_height == constraints.max_height;

    let mut c = constraints;
    if let Some(w) = resolved_width {
      let width = if flex_child && tight_width {
        constraints.max_width
      } else {
        Self::clamp_resolved_dimension(w, resolved_min_width, resolved_max_width)
      };
      c.min_width = width;
      c.max_width = width;
    }
    if let Some(h) = resolved_height {
      let height = if flex_child && tight_height {
        constraints.max_height
      } else {
        Self::clamp_resolved_dimension(h, resolved_min_height, resolved_max_height)
      };
      c.min_height = height;
      c.max_height = height;
    }

    // A ratio the box is given stands for the one its pixels have.
    let aspect_ratio = frame.aspect_ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0);
    if let Some(ratio) = aspect_ratio {
      Self::apply_aspect_ratio(
        node,
        &mut c,
        ratio,
        (resolved_min_width, resolved_max_width),
        (resolved_min_height, resolved_max_height),
      );
    }

    #[cfg(feature = "raster")]
    if aspect_ratio.is_none()
      && match node.node_kind() {
        // A `GpuViewport` has no picture whose shape it keeps: the app draws its texture to the box's size, and
        // a side it is given leaves the other as a canvas's is.
        #[cfg(feature = "wgpu")]
        NodeKind::Image { data, .. }
          if data
            .native()
            .is_some_and(|native| native.backend() == crate::images::NativeImageBackend::WgpuExternalRgba) =>
        {
          false
        }
        NodeKind::Image { .. } | NodeKind::Video { .. } => true,
        #[cfg(feature = "image")]
        NodeKind::ResourceImage { .. } => true,
        _ => false,
      }
    {
      Self::apply_intrinsic_aspect_ratio(node, &mut c, resolved_width, resolved_height);
    }

    #[cfg(all(feature = "canvas", feature = "http"))]
    let is_svg_media = matches!(node.node_kind(), NodeKind::Svg { .. } | NodeKind::ResourceSvg { .. });
    #[cfg(all(feature = "canvas", not(feature = "http")))]
    let is_svg_media = matches!(node.node_kind(), NodeKind::Svg { .. });

    #[cfg(feature = "canvas")]
    if is_svg_media && aspect_ratio.is_none() {
      Self::apply_intrinsic_aspect_ratio(node, &mut c, resolved_width, resolved_height);
    }

    if resolved_width.is_none()
      && let Some(v) = resolved_min_width
    {
      c.min_width = c.min_width.max(v);
    }
    if resolved_width.is_none()
      && let Some(v) = resolved_max_width
    {
      c.max_width = c.max_width.min(v);
    }
    if resolved_height.is_none()
      && let Some(v) = resolved_min_height
    {
      c.min_height = c.min_height.max(v);
    }
    if resolved_height.is_none()
      && let Some(v) = resolved_max_height
    {
      c.max_height = c.max_height.min(v);
    }

    c.min_width = c.min_width.min(c.max_width);
    c.min_height = c.min_height.min(c.max_height);
    c
  }

  fn clamp_resolved_dimension(value: f32, min: Option<f32>, max: Option<f32>) -> f32 {
    let mut value = value;
    if let Some(min) = min {
      value = value.max(min);
    }
    if let Some(max) = max {
      value = value.min(max);
    }
    value
  }

  /// Fixes the axis of `constraints` that is not known yet from the one that is, by `ratio` (width over
  /// height): a node's `.aspect_ratio(...)`. An axis is known where the constraints are tight on it, which a
  /// size the node says and a size its parent fixes both make them. With neither known the box takes the
  /// width of its own pixels where it has some, or else the width it is offered, and where that has no
  /// bound the height it is offered. `min` and `max` of each axis are the node's own bounds.
  fn apply_aspect_ratio(
    node: &Node,
    constraints: &mut Constraints,
    ratio: f32,
    width_bounds: (Option<f32>, Option<f32>),
    height_bounds: (Option<f32>, Option<f32>),
  ) {
    let width_known = constraints.min_width == constraints.max_width && constraints.max_width.is_finite();
    let height_known = constraints.min_height == constraints.max_height && constraints.max_height.is_finite();
    let bound = |value: f32, (min, max): (Option<f32>, Option<f32>)| Self::clamp_resolved_dimension(value, min, max);
    let (width, height) = match (width_known, height_known) {
      (true, true) => return,
      (true, false) => (
        constraints.max_width,
        bound(constraints.max_width / ratio, height_bounds),
      ),
      (false, true) => (
        bound(constraints.max_height * ratio, width_bounds),
        constraints.max_height,
      ),
      (false, false) => {
        let own_width = node.intrinsic_size.map(|size| size.width).filter(|width| *width > 0.0);
        if constraints.max_width.is_finite() {
          let width = bound(
            own_width.map_or(constraints.max_width, |own| own.min(constraints.max_width)),
            width_bounds,
          );
          (width, bound(width / ratio, height_bounds))
        } else if let Some(own) = own_width {
          let width = bound(own, width_bounds);
          (width, bound(width / ratio, height_bounds))
        } else if constraints.max_height.is_finite() {
          let height = bound(constraints.max_height, height_bounds);
          (bound(height * ratio, width_bounds), height)
        } else {
          return;
        }
      }
    };
    constraints.min_width = width;
    constraints.max_width = width;
    constraints.min_height = height;
    constraints.max_height = height;
  }

  #[cfg(feature = "raster")]
  fn apply_intrinsic_aspect_ratio(
    node: &Node,
    constraints: &mut Constraints,
    resolved_width: Option<f32>,
    resolved_height: Option<f32>,
  ) {
    if let Some(intrinsic) = node.intrinsic_size
      && intrinsic.width > 0.0
      && intrinsic.height > 0.0
    {
      if let (Some(w), None) = (resolved_width, resolved_height) {
        let h = w * intrinsic.height / intrinsic.width;
        constraints.min_height = h;
        constraints.max_height = h;
      } else if let (None, Some(h)) = (resolved_width, resolved_height) {
        let w = h * intrinsic.width / intrinsic.height;
        constraints.min_width = w;
        constraints.max_width = w;
      }
    }
  }

  /// The constraints a stack lays out its absolutely positioned `child` with, under its own `constraints`: the
  /// child's width and height where it names them, and the stack's room where it does not. What lays out an
  /// overlay host's layer on its own gives it these, so that it is as wide as the host draws it.
  pub(crate) fn absolute_child_constraints(child: &Node, constraints: Constraints) -> Constraints {
    let loose = constraints.loosen_width().loosen_height();
    let Position::Absolute { width, height, .. } = child.position() else {
      return loose;
    };
    let resolved_width = width.and_then(|size| Self::resolve_dimension(size, constraints.max_width));
    let resolved_height = height.and_then(|size| Self::resolve_dimension(size, constraints.max_height));
    Constraints {
      min_width: resolved_width.unwrap_or(0.0),
      max_width: resolved_width.unwrap_or(loose.max_width),
      min_height: resolved_height.unwrap_or(0.0),
      max_height: resolved_height.unwrap_or(loose.max_height),
    }
  }

  fn resolve_dimension(dimension: Dimension, parent_size: f32) -> Option<f32> {
    match dimension {
      Dimension::Auto => None,
      Dimension::Px(value) => Some(value),
      Dimension::Pct(percent) if parent_size.is_finite() => Some(parent_size * percent / 100.0),
      Dimension::Pct(_) => None,
    }
  }

  #[inline(never)]
  fn layout_scroll(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    state: &ScrollState,
    direction: ScrollDirection,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let child = &node.children()[0];
    let style = node.scrollbar_style(self.scrollbar.borrow().clone());

    if style.placement != ScrollBarPlacement::Reserved {
      let child_result = self.layout_child_node(
        glyph_engine,
        child_overrides,
        0,
        child,
        scroll_child_constraints(direction, constraints, constraints.max_width, constraints.max_height),
      );
      let size = scroll_container_size(constraints, &child_result, &style, false, false);
      let viewport = reserved_viewport(size, &style, false, false);
      let loose = scroll_child_constraints(direction, constraints, constraints.max_width, constraints.max_height);
      let child_result = self.fit_in_viewport(
        glyph_engine,
        node,
        direction,
        child_overrides,
        loose,
        viewport.width,
        child_result,
      );
      // Content that fills the viewport's width is laid out again at it, where it is narrower.
      let child_result = if fills_viewport_width(node, direction) && child_result.size.width < viewport.width {
        let mut filled =
          scroll_child_constraints(direction, constraints, constraints.max_width, constraints.max_height);
        filled.min_width = viewport.width.min(filled.max_width);
        self.layout_child_node(glyph_engine, child_overrides, 0, child, filled)
      } else {
        child_result
      };
      // Content wider than the viewport, in a container that asks: the bar across has a lane of its own under
      // it, and the viewport ends above the lane. The width does not change, so the content is not laid out again.
      let across = reserves_across(node, &style, direction, child_result.size.width, viewport.width);
      let (size, viewport) = if across {
        let size = scroll_container_size(constraints, &child_result, &style, false, true);
        (size, reserved_viewport(size, &style, false, true))
      } else {
        (size, viewport)
      };
      state.set_reserved_across(across);
      state.set_starts_at_right(self.starts_at_right());
      state.update_layout_with_container(
        child_result.size.width,
        child_result.size.height,
        viewport.width,
        viewport.height,
        size.width,
        size.height,
      );
      clear_bars_of_sticky(node, child, &child_result, state);
      state.set_scrolls(
        scroll_direction_has_axis(direction, ScrollAxis::Horizontal),
        scroll_direction_has_axis(direction, ScrollAxis::Vertical),
      );

      return LayoutResult {
        size,
        children: vec![ChildLayout {
          offset: self.content_offset(state),
          result: child_result,
        }],
        text_layout: None,
        dropped: false,
        holds: SubtreeHolds::UNKNOWN,
        generation: 0,
        sticky_shifts: None,
        reach: crate::layout::layout_result::Reach::UNKNOWN,
      };
    }

    let reserve_vertical = should_reserve_scrollbar(&style, direction, ScrollAxis::Vertical);
    let mut reserve_horizontal = should_reserve_scrollbar(&style, direction, ScrollAxis::Horizontal);
    // First pass sizes the container from the child's natural extent (only
    // relevant when the constraints leave an axis content-sized); the second
    // lays the child inside the gutter-reduced viewport.
    let child_result = self.layout_child_node(
      glyph_engine,
      child_overrides,
      0,
      child,
      scroll_child_constraints(direction, constraints, constraints.max_width, constraints.max_height),
    );
    let size = scroll_container_size(constraints, &child_result, &style, reserve_vertical, reserve_horizontal);
    let viewport = reserved_viewport(size, &style, reserve_vertical, reserve_horizontal);
    let across =
      !reserve_horizontal && reserves_across(node, &style, direction, child_result.size.width, viewport.width);
    reserve_horizontal |= across;
    let viewport = reserved_viewport(size, &style, reserve_vertical, reserve_horizontal);
    let mut within = scroll_child_constraints(direction, constraints, viewport.width, viewport.height);
    if fills_viewport_width(node, direction) {
      within.min_width = viewport.width.min(within.max_width);
    }
    let child_result = self.layout_child_node(glyph_engine, child_overrides, 0, child, within);
    let child_result = self.fit_in_viewport(
      glyph_engine,
      node,
      direction,
      child_overrides,
      within,
      viewport.width,
      child_result,
    );
    let size = scroll_container_size(constraints, &child_result, &style, reserve_vertical, reserve_horizontal);
    let viewport = reserved_viewport(size, &style, reserve_vertical, reserve_horizontal);
    state.set_reserved_across(across);
    state.set_starts_at_right(self.starts_at_right());

    state.update_layout_with_container(
      child_result.size.width,
      child_result.size.height,
      viewport.width,
      viewport.height,
      size.width,
      size.height,
    );
    clear_bars_of_sticky(node, child, &child_result, state);
    state.set_scrolls(
      scroll_direction_has_axis(direction, ScrollAxis::Horizontal),
      scroll_direction_has_axis(direction, ScrollAxis::Vertical),
    );

    LayoutResult {
      size,
      children: vec![ChildLayout {
        offset: self.content_offset(state),
        result: child_result,
      }],
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  /// The content of a scroll container that fits its content in the viewport's width
  /// (`ScrollHorizontal::fit_width`), where `natural`, the content at its natural width, is wider than the
  /// viewport: laid out again in the viewport's width, so that its line gives way there by its own rules, and
  /// where something of it still ends past the viewport, as wide as that. What is returned is what the
  /// container scrolls over.
  #[allow(clippy::too_many_arguments)]
  fn fit_in_viewport(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    direction: ScrollDirection,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
    loose: Constraints,
    viewport_width: f32,
    natural: Arc<LayoutResult>,
  ) -> Arc<LayoutResult> {
    if direction == ScrollDirection::Vertical || !node.fits_viewport_width() || !viewport_width.is_finite() {
      return natural;
    }
    let child = &node.children()[0];
    let at = |width: f32| Constraints {
      min_width: width,
      max_width: width,
      ..loose
    };
    if natural.size.width <= viewport_width + 0.5 {
      // Content that fits and fills the viewport is laid out in exactly its width: a line that is given a width
      // knows that it dropped nothing, and gives what stands for the dropped no room.
      return if node.fills_viewport_width() {
        self.layout_child_node(glyph_engine, child_overrides, 0, child, at(viewport_width))
      } else {
        natural
      };
    }
    let fitted = self.layout_child_node(glyph_engine, child_overrides, 0, child, at(viewport_width));
    // Where the last thing the line kept ends, with the line's own padding after it.
    let reach = fitted
      .children
      .iter()
      .filter(|held| !held.result.dropped)
      .map(|held| held.offset.x + held.result.size.width)
      .fold(0.0, f32::max)
      + self.resolved_padding_for_size(child, fitted.size).right;
    if reach <= viewport_width + 0.5 {
      return fitted;
    }
    // The line stays as it gave way in the viewport, and is as wide as what it kept: laid out again in that
    // width, it would take back what it gave up into the room of what stands for it.
    // That may be wider than the content was at its natural width, by what stands for the dropped.
    let mut kept = (*fitted).clone();
    kept.size.width = reach;
    Arc::new(kept)
  }

  fn layout_passthrough(
    &self,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
  ) -> LayoutResult {
    let Some(child) = node.children().first() else {
      return LayoutResult {
        size: Size::new(0.0, 0.0),
        children: Vec::new(),
        text_layout: None,
        dropped: false,
        holds: SubtreeHolds::UNKNOWN,
        generation: 0,
        sticky_shifts: None,
        reach: crate::layout::layout_result::Reach::UNKNOWN,
      };
    };
    let child_result = self.layout_child_node(glyph_engine, child_overrides, 0, child, constraints);
    let size = child_result.size;

    LayoutResult {
      size,
      children: vec![ChildLayout {
        offset: Offset::default(),
        result: child_result,
      }],
      text_layout: None,
      dropped: false,
      holds: SubtreeHolds::UNKNOWN,
      generation: 0,
      sticky_shifts: None,
      reach: crate::layout::layout_result::Reach::UNKNOWN,
    }
  }

  fn layout_child_node(
    &self,
    glyph_engine: &mut GlyphEngine,
    child_overrides: Option<&[Option<ChildLayoutOverride>]>,
    index: usize,
    child: &Node,
    constraints: Constraints,
  ) -> Arc<LayoutResult> {
    if let Some(Some(child_override)) = child_overrides.and_then(|overrides| overrides.get(index))
      && child_override.constraints == constraints
    {
      // The override was laid out before this parent layout began, which
      // may have laid the child out again under other constraints since.
      Self::restore_text_layout_tree(child, &child_override.result);
      child.layout_cache.record_reuse(constraints, &child_override.result);
      return child_override.result.clone();
    }

    self.layout_node(glyph_engine, child, constraints)
  }
}

/// The basis of a child of a wrapping row or column that grows into what is left of its line: what it is long when
/// the lines are broken. A growing child without one is its own size then.
fn wrap_basis(child: &Node) -> Option<f32> {
  child
    .state_flex()
    .filter(|params| params.grow > 0.0)
    .and_then(|params| params.basis)
}

/// The grow factor of a child of a wrapping row or column that grows into what is left of its line.
fn wrap_grow(child: &Node) -> Option<f32> {
  child.state_flex().map(|params| params.grow).filter(|grow| *grow > 0.0)
}

/// `constraints` with the main axis held at `main`.
fn main_tight(constraints: Constraints, main: f32, vertical: bool) -> Constraints {
  if vertical {
    Constraints {
      min_width: 0.0,
      max_width: constraints.max_width,
      min_height: main,
      max_height: main,
    }
  } else {
    Constraints {
      min_width: main,
      max_width: main,
      min_height: 0.0,
      max_height: constraints.max_height,
    }
  }
}

/// Where the wrapped line starting at child `start` ends: a line takes at least
/// one child, and then every child that still fits on it.
fn wrap_line_end(child_layouts: &[ChildLayout], start: usize, spacing: f32, max_main: f32, vertical: bool) -> usize {
  let mut line_main = main_size(&child_layouts[start].result, vertical);
  for (index, layout) in child_layouts.iter().enumerate().skip(start + 1) {
    let needed = spacing + main_size(&layout.result, vertical);
    if line_main + needed > max_main {
      return index;
    }
    line_main += needed;
  }
  child_layouts.len()
}

fn multiline_preferred_height(
  state: &crate::node::node_kind::TextInputState,
  content_height: f32,
  line_height: f32,
) -> f32 {
  let (min_rows, max_rows) = state.row_limits();
  let min_height = min_rows
    .map(|rows| rows.max(1) as f32 * line_height)
    .unwrap_or(line_height);
  let preferred_height = content_height.max(min_height);

  max_rows
    .map(|rows| preferred_height.min((rows.max(1) as f32 * line_height).max(min_height)))
    .unwrap_or(preferred_height)
}

fn explicit_multiline_height(text: &str, line_height: f32) -> f32 {
  text.split('\n').count().max(1) as f32 * line_height
}

/// Tells the bars of a scroll container that keeps them clear of what sticks (`scrollbars_clear_of_sticky`) how
/// far in from the start of each axis their tracks begin: the reach of what sticks at the top and at the left, as
/// a revealed element is kept clear of it.
fn clear_bars_of_sticky(node: &Node, content: &Node, content_layout: &LayoutResult, state: &ScrollState) {
  if !node.scrollbars_clear_of_sticky() {
    state.set_bar_clearance(0.0, 0.0, 0.0, 0.0);
    return;
  }
  let reach = crate::layout::sticky_reach::sticky_reach(content, content_layout, None, None);
  state.set_bar_clearance(reach.left, reach.top, reach.right, reach.bottom);
}

/// Whether a scroll container gives its bar across a lane of its own under the content now: one that asks
/// (`reserve_bar_across`), scrolls across and shows that bar, while its content is wider than its viewport.
fn reserves_across(
  node: &Node,
  style: &ScrollBarStyle,
  direction: ScrollDirection,
  content_width: f32,
  viewport_width: f32,
) -> bool {
  node.reserves_bar_across()
    && scroll_direction_has_axis(direction, ScrollAxis::Horizontal)
    && style.visible != ScrollBarVisibility::Never
    && content_width > viewport_width + 0.5
}

/// Whether a scroll container lays its content out at least as wide as its viewport: one that scrolls sideways
/// and is told to (`ScrollBoth::fill_width`). One that scrolls only up and down does so already.
fn fills_viewport_width(node: &Node, direction: ScrollDirection) -> bool {
  direction != ScrollDirection::Vertical && node.fills_viewport_width()
}

fn scroll_child_constraints(
  direction: ScrollDirection,
  constraints: Constraints,
  viewport_width: f32,
  viewport_height: f32,
) -> Constraints {
  match direction {
    ScrollDirection::Vertical => Constraints {
      min_width: constraints.min_width.min(viewport_width),
      max_width: viewport_width,
      min_height: 0.0,
      max_height: f32::INFINITY,
    },
    ScrollDirection::Horizontal => Constraints {
      min_width: 0.0,
      max_width: f32::INFINITY,
      min_height: constraints.min_height.min(viewport_height),
      max_height: viewport_height,
    },
    ScrollDirection::Both => Constraints {
      min_width: 0.0,
      max_width: f32::INFINITY,
      min_height: 0.0,
      max_height: f32::INFINITY,
    },
  }
}

fn scroll_container_size(
  constraints: Constraints,
  child_result: &LayoutResult,
  style: &ScrollBarStyle,
  reserve_vertical: bool,
  reserve_horizontal: bool,
) -> Size {
  let reserved_width = if reserve_vertical {
    reserved_scrollbar_size(style)
  } else {
    0.0
  };
  let reserved_height = if reserve_horizontal {
    reserved_scrollbar_size(style)
  } else {
    0.0
  };
  constraints.constrain(Size::new(
    child_result.size.width.max(constraints.min_width) + reserved_width,
    child_result.size.height.max(constraints.min_height) + reserved_height,
  ))
}

fn reserved_viewport(
  container_size: Size,
  style: &ScrollBarStyle,
  reserve_vertical: bool,
  reserve_horizontal: bool,
) -> Size {
  Size::new(
    (container_size.width
      - if reserve_vertical {
        reserved_scrollbar_size(style)
      } else {
        0.0
      })
    .max(0.0),
    (container_size.height
      - if reserve_horizontal {
        reserved_scrollbar_size(style)
      } else {
        0.0
      })
    .max(0.0),
  )
}

fn should_reserve_scrollbar(style: &ScrollBarStyle, direction: ScrollDirection, axis: ScrollAxis) -> bool {
  // Reserved placement keeps a stable gutter (CSS `scrollbar-gutter: stable`):
  // Auto visibility only decides whether the thumb is drawn, never whether the
  // gutter exists — otherwise content width toggles with overflow, oscillating
  // the child between two constraint sets across settle passes.
  style.placement == ScrollBarPlacement::Reserved
    && scroll_direction_has_axis(direction, axis)
    && style.visible != ScrollBarVisibility::Never
}

fn reserved_scrollbar_size(style: &ScrollBarStyle) -> f32 {
  style.width + style.resolved_edge_inset() * 2.0
}

fn scroll_direction_has_axis(direction: ScrollDirection, axis: ScrollAxis) -> bool {
  matches!(
    (direction, axis),
    (ScrollDirection::Horizontal, ScrollAxis::Horizontal)
      | (ScrollDirection::Vertical, ScrollAxis::Vertical)
      | (ScrollDirection::Both, _)
  )
}

/// The clip of content under `parent` and, inside it, `child`: see
/// [`ClipRect::intersect`].
fn intersect_clip(parent: ClipRect, child: ClipRect) -> ClipRect {
  parent.intersect(child)
}

/// What [`LayoutEngine::push_node_quads`] hands back to the recursion in
/// `collect_quads`: the transform, opacity and clips a node's children inherit,
/// and a border to paint after them.
#[derive(Clone, Copy)]
struct NodeQuadFrame {
  transform: Transform2D,
  opacity: f32,
  child_clip: ClipRect,
  child_cull_clip: ClipRect,
  child_culling_enabled: bool,
  /// For a scroll container: its viewport within the scroll viewports it is in.
  scroll_viewport: Option<ClipRect>,
  deferred_border: Option<ResolvedBorders>,
}

/// A node's own clip (its box, see [`content_clip`]) without the part of
/// its border that is inside the box: its rectangle and its rounded corners
/// inset by the border, as CSS clips content to the padding box.
fn inset_clip_for_border(clip: ClipRect, border: Option<ResolvedBorders>) -> ClipRect {
  if !clip.active {
    return clip;
  }
  let Some(border) = border else {
    return clip;
  };

  let left = border_clip_inset(border.left);
  let top = border_clip_inset(border.top);
  let right = border_clip_inset(border.right);
  let bottom = border_clip_inset(border.bottom);
  if left == 0.0 && top == 0.0 && right == 0.0 && bottom == 0.0 {
    return clip;
  }

  let inset = |x: f32, y: f32, width: f32, height: f32| {
    (
      x + left,
      y + top,
      (width - left - right).max(0.0),
      (height - top - bottom).max(0.0),
    )
  };
  let (x, y, width, height) = inset(clip.x, clip.y, clip.width, clip.height);
  ClipRect {
    x,
    y,
    width,
    height,
    active: true,
    rounded: clip.rounded.map(|rounded| {
      rounded
        .map(|rounded| {
          let (x, y, width, height) = inset(rounded.x, rounded.y, rounded.width, rounded.height);
          crate::layout::quad::RoundedClip {
            x,
            y,
            width,
            height,
            radius: inset_border_radius(rounded.radius, left, top, right, bottom),
          }
        })
        .filter(crate::layout::quad::RoundedClip::has_corners)
    }),
  }
}

fn inset_border_radius(
  radius: crate::node::border::BorderRadius,
  left: f32,
  top: f32,
  right: f32,
  bottom: f32,
) -> crate::node::border::BorderRadius {
  crate::node::border::BorderRadius {
    top_left: (radius.top_left - left.max(top)).max(0.0),
    top_right: (radius.top_right - right.max(top)).max(0.0),
    bottom_right: (radius.bottom_right - right.max(bottom)).max(0.0),
    bottom_left: (radius.bottom_left - left.max(bottom)).max(0.0),
  }
}

fn border_clip_inset(border: Option<ResolvedBorder>) -> f32 {
  let Some(border) = border else {
    return 0.0;
  };
  match border.placement {
    BorderPlacement::Inside => border.width,
    BorderPlacement::Center => border.width * 0.5,
    BorderPlacement::Outside => 0.0,
  }
}

fn clipped_subtree_is_hidden(
  node: &Node,
  result: &LayoutResult,
  abs_x: f32,
  abs_y: f32,
  inherited_transform: Transform2D,
  clip: ClipRect,
  shadow_outset: f32,
) -> bool {
  if !clip.active || !inherited_transform.is_identity() || !node.effective_transform().is_identity() {
    return false;
  }
  // A subtree that does not clip what is in it is hidden where all it may paint is: with room for what draws past
  // the boxes the layout knows (a focus ring, a mark's padding, a glyph that leans out of its line).
  if node.overflow == Overflow::Visible || border_can_paint_outside(node) {
    let reach = result.reach;
    return reach.known
      && !rect_intersects_clip(
        abs_x + reach.left - REACH_ROOM,
        abs_y + reach.top - REACH_ROOM,
        reach.right - reach.left + 2.0 * REACH_ROOM,
        reach.bottom - reach.top + 2.0 * REACH_ROOM,
        clip,
      );
  }

  !rect_intersects_clip(
    abs_x - shadow_outset,
    abs_y - shadow_outset,
    result.size.width + 2.0 * shadow_outset,
    result.size.height + 2.0 * shadow_outset,
    clip,
  )
}

/// What a subtree may paint past the boxes its layout knows, which culling leaves it: a focus ring, the padding of a
/// text's mark, a glyph that leans out of its line, a shadow that grows on hover.
const REACH_ROOM: f32 = 32.0;

/// Whether `node` may be painted elsewhere than its layout put it, with no layout in between: a transform, a
/// transition or an animation of where it is, a canvas, which draws what it likes.
fn may_move_without_layout(node: &Node) -> bool {
  use crate::animation::{AnimatableProperty, TransitionProperty};
  if !node.effective_transform().is_identity()
    || node.playing_animation().is_some()
    || !node.animation_overrides.is_empty()
  {
    return true;
  }
  #[cfg(feature = "canvas")]
  if matches!(node.node_kind(), NodeKind::Canvas { .. }) {
    return true;
  }
  node.transitions.iter().any(|transition| {
    matches!(
      transition.property,
      TransitionProperty::All
        | TransitionProperty::Single(
          AnimatableProperty::Transform | AnimatableProperty::OffsetX | AnimatableProperty::OffsetY
        )
    )
  })
}

fn node_is_plain_logical_wrapper(node: &Node) -> bool {
  matches!(node.layout_kind(), LayoutKind::LogicalModifier)
    && matches!(node.node_kind(), NodeKind::Empty)
    // A wrapper that begins a theme for a subtree (a form's root in `Ctx::in_theme`) has what is in it painted
    // with that theme's values: the path that enters the scope.
    && node.theme_scope.is_none()
    && node.direction_scope.is_none()
    && node.color.as_ref().is_none()
    && node.rare_style.gradient.is_none()
    && node.border_radius.as_ref().is_none()
    && node.border.as_ref().is_none()
    && node.rare_style.box_shadow.is_none()
    && node.rare_style.foreground.is_none()
    && node.rare_style.outline.is_none()
    && node.rare_style.glass.is_none()
    && node.rare_style.glass_merge.is_none()
    && node.rare_style.caret_color.is_none()
    && node.rare_style.caret_mode.is_none()
    && node.scrollbar_style.as_ref().is_none()
    && node.state_styles.hovered.is_none()
    && node.state_styles.active.is_none()
    && node.state_styles.focused.is_none()
    && node.state_styles.focus_visible.is_none()
    && node.state_styles.drag_over.is_none()
    && node.state_styles.disabled.is_none()
    && node.state_styles.within.is_none()
    && node.state_styles.within_hovered.is_none()
    && node.state_styles.within_pressed.is_none()
    && node.effective_opacity() == DEFAULT_QUAD_OPACITY
    && node.effective_blur() == 0.0
    && node.effective_backdrop_blur() == 0.0
    // A fade that ended at full opacity and holds it fills forwards with an opacity override; nothing else may
    // be overridden.
    && node
      .animation_overrides
      .iter()
      .all(|(prop, _)| *prop == crate::animation::AnimatableProperty::Opacity)
    && node.effective_transform().is_identity()
    && !node.snaps_to_pixels()
    && node.repeat_spec().is_none()
    && node.intrinsic_size.is_none()
    && {
      #[cfg(feature = "raster")]
      {
        node.background_image.as_ref().is_none()
      }
      #[cfg(not(feature = "raster"))]
      {
        true
      }
    }
}

/// Under a rotation or skew a clip can only be the bounding box of the
/// transformed rect, so a node without a visual of its own (a transformed text
/// node, for example) does not clip there.
fn hidden_overflow_creates_clip(has_visual: bool, transform: Transform2D) -> bool {
  transform.is_axis_aligned() || has_visual
}

/// The clip a node's `bounds` (in layout coordinates) give its children: inset
/// by the node's border, mapped into screen space through the node's
/// `transform`, and intersected with the inherited `parent` clip.
fn content_clip(
  parent: ClipRect,
  bounds: ClipRect,
  border: Option<ResolvedBorders>,
  transform: Transform2D,
) -> ClipRect {
  intersect_clip(parent, inset_clip_for_border(bounds, border).transformed(transform))
}

/// As [`border_can_paint_outside`], of the node's own border alone: not a state's, which layout does not read.
fn base_border_can_paint_outside(node: &Node) -> bool {
  node.border.as_deref().is_some_and(|borders| {
    [&borders.top, &borders.right, &borders.bottom, &borders.left]
      .into_iter()
      .flatten()
      .any(|border| {
        matches!(
          border.placement,
          crate::node::border::BorderPlacement::Outside | crate::node::border::BorderPlacement::Center
        )
      })
  })
}

fn border_can_paint_outside(node: &Node) -> bool {
  let Some(borders) = node.get_border() else {
    return false;
  };

  [borders.top, borders.right, borders.bottom, borders.left]
    .into_iter()
    .flatten()
    .any(|border| {
      matches!(
        border.placement,
        crate::node::border::BorderPlacement::Outside | crate::node::border::BorderPlacement::Center
      )
    })
}

/// The clip `node`, laid out at `rect`, puts on its children for the overlay
/// index: a scroll container's viewport or a `clip()`ped node's bounds. It
/// leaves out what the paint clip adds (border insets, transforms), as the
/// index does.
fn children_clip(node: &Node, rect: ElementRect) -> ClipRect {
  let (left, width, height) = match node.layout_kind() {
    LayoutKind::ScrollModifier { state, .. } => {
      (state.viewport_left(), state.viewport_width(), state.viewport_height())
    }
    _ if node.overflow == Overflow::Hidden => (0.0, rect.width, rect.height),
    _ => return ClipRect::default(),
  };
  ClipRect::rect(rect.x + left, rect.y, width, height)
}

fn rect_intersects_clip(x: f32, y: f32, width: f32, height: f32, clip: ClipRect) -> bool {
  width > 0.0
    && height > 0.0
    && x < clip.x + clip.width
    && x + width > clip.x
    && y < clip.y + clip.height
    && y + height > clip.y
}

/// The children of a wrapping row or column that its lines are made of, by their place among all of them: a
/// child placed over it (`.absolute_position(x, y)`) is in none. Where every child is in a line, as nearly
/// always, it is every child, and allocates nothing.
struct LineFlow {
  /// The places of the children in a line, where some child is not.
  lined: Option<Vec<usize>>,
  len: usize,
}

impl LineFlow {
  fn of(children: &[Node]) -> Self {
    if !children.iter().any(placed_over_line) {
      return Self {
        lined: None,
        len: children.len(),
      };
    }
    let lined: Vec<usize> = (0..children.len())
      .filter(|index| !placed_over_line(&children[*index]))
      .collect();
    Self {
      len: lined.len(),
      lined: Some(lined),
    }
  }

  fn len(&self) -> usize {
    self.len
  }

  /// Whether every child is in a line.
  fn is_whole(&self) -> bool {
    self.lined.is_none()
  }

  /// The place among all the children of the `placed`th child of the lines.
  fn at(&self, placed: usize) -> usize {
    match &self.lined {
      Some(lined) => lined[placed],
      None => placed,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{
    app::glyph_engine::GlyphEngine,
    core::Signal,
    node::{Node, dsl::scroll_vertical},
  };

  #[test]
  fn layout_does_not_build_state_styles() {
    use crate::node::{Style, style::STYLE_OPERATIONS};

    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(200.0, 100.0));
    for node in [
      Node::column(0.0, Alignment::Start, vec![]).width(20.0).height(10.0),
      Node::column(0.0, Alignment::Start, vec![])
        .width(20.0)
        .height(10.0)
        .hovered_style(Style::new().width(60.0).padding(5.0).flex(2.0)),
    ] {
      for hovered in [false, true] {
        node.set_style_hovered(hovered);
        let operations = STYLE_OPERATIONS.with(|counts| counts.get());
        let result = engine.layout_node_uncached_with_child_overrides(&mut glyph_engine, &node, constraints, None);
        assert_eq!(STYLE_OPERATIONS.with(|counts| counts.get()), operations);
        assert_eq!(result.size.height, 10.0);
      }
    }
  }

  #[test]
  fn interaction_state_styles_relayout_frame_padding_and_flex() {
    use crate::node::Style;

    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let setters: [fn(&Node, bool) -> bool; 5] = [
      Node::set_style_focused,
      Node::set_style_focus_visible,
      Node::set_style_hovered,
      Node::set_style_active,
      Node::set_style_drag_over,
    ];
    for (index, set_state) in setters.into_iter().enumerate() {
      let styled = |node: Node, style: Style| match index {
        0 => node.focused_style(style),
        1 => node.focus_visible_style(style),
        2 => node.hovered_style(style),
        3 => node.active_style(style),
        _ => node.drag_over_style(style),
      };
      let node = Node::row(
        0.0,
        Alignment::Start,
        vec![
          styled(
            Node::column(0.0, Alignment::Start, vec![]).width(20.0).height(10.0),
            Style::new().width(40.0),
          ),
          styled(
            Node::column(
              0.0,
              Alignment::Start,
              vec![Node::column(0.0, Alignment::Start, vec![]).width(10.0).height(10.0)],
            )
            .padding(1.0),
            Style::new().padding(5.0),
          ),
          styled(
            Node::column(0.0, Alignment::Start, vec![]).height(10.0),
            Style::new().flex(1.0),
          ),
        ],
      );
      if index == 1 {
        for child in node.children() {
          child.set_style_focused(true);
        }
      }
      for enabled in [false, true, false] {
        for child in node.children() {
          set_state(child, enabled);
        }
        LayoutEngine::mark_layout_dirty(&node, false);
        let result = engine.layout_node(&mut glyph_engine, &node, Constraints::tight(Size::new(200.0, 100.0)));
        assert_eq!(result.children[0].result.size.width, if enabled { 40.0 } else { 20.0 });
        assert_eq!(result.children[1].result.size.width, if enabled { 20.0 } else { 12.0 });
        assert_eq!(
          result.children[1].result.children[0].offset.x,
          if enabled { 5.0 } else { 1.0 }
        );
        assert_eq!(result.children[2].result.size.width, if enabled { 140.0 } else { 0.0 });
      }
    }
  }

  fn dirty_child_with_cached_constraints(child: Node, constraints: Constraints) -> Node {
    child.layout_cache.store(
      constraints,
      LayoutResult {
        size: constraints.constrain(Size::new(10.0, 10.0)),
        children: Vec::new(),
        text_layout: None,
        dropped: false,
        holds: SubtreeHolds::UNKNOWN,
        generation: 0,
        sticky_shifts: None,
        reach: crate::layout::layout_result::Reach::UNKNOWN,
      },
    );
    child.layout_cache.mark_local_dirty();
    child
  }

  #[test]
  fn stretch_relayout_guard_only_matches_intrinsic_main_axis_children() {
    let tight = Constraints::tight(Size::new(100.0, 24.0));
    let intrinsic = dirty_child_with_cached_constraints(Node::text("changed"), tight);
    let stretched = Node::column(0.0, Alignment::Stretch, vec![intrinsic]);
    assert!(LayoutEngine::has_dirty_stretched_intrinsic_child(&stretched));

    let non_stretched = Node::column(
      0.0,
      Alignment::Start,
      vec![dirty_child_with_cached_constraints(Node::text("changed"), tight)],
    );
    assert!(!LayoutEngine::has_dirty_stretched_intrinsic_child(&non_stretched));

    let flex_grow = Node::column(
      0.0,
      Alignment::Stretch,
      vec![dirty_child_with_cached_constraints(
        Node::text("changed").flex(1.0),
        tight,
      )],
    );
    assert!(!LayoutEngine::has_dirty_stretched_intrinsic_child(&flex_grow));

    let fixed_height = Node::column(
      0.0,
      Alignment::Stretch,
      vec![dirty_child_with_cached_constraints(
        Node::text("changed").height(24.0),
        tight,
      )],
    );
    assert!(!LayoutEngine::has_dirty_stretched_intrinsic_child(&fixed_height));

    let loose_main_axis = Node::column(
      0.0,
      Alignment::Stretch,
      vec![dirty_child_with_cached_constraints(
        Node::text("changed"),
        Constraints::loose(Size::new(100.0, 24.0)),
      )],
    );
    assert!(!LayoutEngine::has_dirty_stretched_intrinsic_child(&loose_main_axis));
  }

  #[test]
  fn unchanged_stretched_intrinsic_tree_reuses_cached_layout() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let node = Node::column(0.0, Alignment::Stretch, vec![Node::text("unchanged")]);
    let constraints = Constraints::loose(Size::new(320.0, 180.0));
    let compute = |glyph_engine: &mut GlyphEngine| {
      engine.compute(glyph_engine, &node, constraints, false);
    };

    compute(&mut glyph_engine);
    assert!(engine.last_recalculated());

    compute(&mut glyph_engine);
    assert!(!engine.last_recalculated());
  }

  /// `set_theme` copies the theme only when it changed. A change between two
  /// computes still lays out and paints with the new spacing, typography and
  /// palette; another theme at the same version is a change too; and a pass
  /// on the unchanged theme serves the cache, painting with the values it
  /// already holds.
  #[test]
  fn theme_change_between_computes_takes_effect_and_unchanged_theme_serves_cache() {
    use crate::{
      app::theme::SpacingSize,
      components::{Rect, Row, Text},
      node::Element,
    };

    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 200.0));
    let node: Node = Element::from(
      Row::new()
        .spacing(SpacingSize::Md)
        .child(Rect::new(10.0, 10.0).background(PaletteColor::Primary))
        .child(Text::new("label")),
    )
    .into_node();
    let style = |font_size: f32| TextStyle {
      font_size,
      ..TextStyle::default()
    };
    let themed = |spacing: f32, font_size: f32, accent: &str| {
      let theme = Theme::new();
      theme.set_spacing_value(SpacingSize::Md, spacing);
      theme.set_default_text_style(style(font_size));
      theme.set_palette_color(PaletteColor::Primary, Color::from_hex(accent));
      theme
    };
    // A pass as the runtime runs it: a changed theme forces a relayout.
    let pass = |glyph_engine: &mut GlyphEngine, theme: &Theme, force_dirty: bool| {
      engine.set_theme(theme);
      let result = engine.compute(glyph_engine, &node, constraints, force_dirty);
      let quads = engine.resolve_quads(&node, &result);
      let accent = quads.iter().find_map(|quad| match quad.content {
        QuadContent::Rect { color, .. } => Some(color.to_hex()),
        _ => None,
      });
      let font_size = quads.iter().find_map(|quad| match &quad.content {
        QuadContent::Text { style, .. } => Some(style.font_size),
        _ => None,
      });
      (result.children[1].offset.x, result.size.height, accent, font_size)
    };

    let theme = themed(4.0, 12.0, "#112233");
    let (gap, small_height, accent, font_size) = pass(&mut glyph_engine, &theme, true);
    assert_eq!(gap, 14.0);
    assert_eq!(accent.as_deref(), Some("#112233"));
    assert_eq!(font_size, Some(12.0));

    theme.set_spacing_value(SpacingSize::Md, 9.0);
    theme.set_default_text_style(style(30.0));
    theme.set_palette_color(PaletteColor::Primary, Color::from_hex("#445566"));
    let (gap, height, accent, font_size) = pass(&mut glyph_engine, &theme, true);
    assert_eq!(gap, 19.0, "the new spacing lays out");
    assert!(height > small_height, "the new typography lays out");
    assert_eq!(accent.as_deref(), Some("#445566"), "the new palette paints");
    assert_eq!(font_size, Some(30.0), "the new typography paints");

    let (gap, cached_height, accent, font_size) = pass(&mut glyph_engine, &theme, false);
    assert!(!engine.last_recalculated(), "an unchanged theme serves the cache");
    assert_eq!((gap, cached_height), (19.0, height));
    assert_eq!(accent.as_deref(), Some("#445566"));
    assert_eq!(font_size, Some(30.0));

    // Versions count each theme's own changes, so a separate theme can
    // match this one's version with other values.
    let other = themed(2.0, 12.0, "#778899");
    for _ in 0..3 {
      other.set_spacing_value(SpacingSize::Md, 2.0);
    }
    assert_eq!(other.version(), theme.version());
    let (gap, _, accent, font_size) = pass(&mut glyph_engine, &other, true);
    assert_eq!(gap, 12.0);
    assert_eq!(accent.as_deref(), Some("#778899"));
    assert_eq!(font_size, Some(12.0));
  }

  #[test]
  fn clipped_subtree_culling_keeps_partially_visible_rects() {
    let clip = ClipRect::rect(0.0, 0.0, 100.0, 100.0);

    assert!(rect_intersects_clip(90.0, 90.0, 20.0, 20.0, clip));
    assert!(!rect_intersects_clip(120.0, 0.0, 20.0, 20.0, clip));
  }

  #[test]
  fn frame_conflicting_cached_result_is_recomputed() {
    // Production repro (PW-studio text preview): a retained-tree diff can
    // transplant a laid cache onto a node whose fixed frame has since changed,
    // leaving clean flags — a virtualized list's spacer then keeps serving a
    // previous window's height and the viewport goes blank. The layout walk
    // must treat a cache that contradicts the node's own fixed frame as dirty.
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 10_000.0));
    let compute = |engine: &LayoutEngine, glyph_engine: &mut GlyphEngine, node: &Node| {
      engine.compute(glyph_engine, node, constraints, false)
    };

    let old: Node = crate::node::Element::from(crate::components::Spacer::new().height(2000.0)).into_node();
    let laid = compute(&engine, &mut glyph_engine, &old);
    assert_eq!(laid.size.height, 2000.0);

    let new: Node = crate::node::Element::from(crate::components::Spacer::new().height(3000.0)).into_node();
    // The transplant: previously laid cache adopted across a frame change,
    // flags cleared (what `preserve_from` does). Guards are cleared like the
    // retained diff does for unchanged content.
    new.layout_cache.preserve_from(&old.layout_cache);
    new.clear_guards();
    assert!(new.layout_cache.has_cached_result());
    assert!(!new.layout_cache.is_dirty());

    let result = compute(&engine, &mut glyph_engine, &new);
    assert_eq!(
      result.size.height, 3000.0,
      "stale transplanted cache must not override the node's fixed frame"
    );
  }

  /// A `Reserved` scroll container lays its content out at its full width,
  /// then at the width left beside the gutter. When a repaired content's
  /// size changes, the container lays out again and reuses the repaired
  /// result for the gutter width; the content's cache must then name the
  /// gutter width, not the full width it was measured at in between, or the
  /// next repair lays it out across the gutter.
  #[test]
  fn reused_child_override_becomes_the_childs_current_constraints() {
    fn scroll_content(node: &Node) -> &Node {
      if matches!(node.layout_kind(), LayoutKind::ScrollModifier { .. }) {
        return &node.children()[0];
      }
      scroll_content(&node.children()[0])
    }
    fn text_leaf(node: &mut Node) -> &mut Node {
      if node.children.is_empty() {
        return node;
      }
      text_leaf(&mut node.children[0])
    }

    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(300.0, 1000.0));
    let compute = |glyph_engine: &mut GlyphEngine, node: &Node| engine.compute(glyph_engine, node, constraints, false);
    let mut root: Node = crate::node::Element::from(
      crate::components::ScrollVertical::new(
        crate::components::Column::new()
          .width(crate::node::dimension::Dimension::Pct(100.0))
          .child(crate::components::Text::new("short")),
      )
      .scrollbar(ScrollBarStyle {
        visible: crate::layout::scrollbar::ScrollBarVisibility::Always,
        placement: crate::layout::scrollbar::ScrollBarPlacement::Reserved,
        width: 8.0,
        padding: 0.0,
        ..Default::default()
      }),
    )
    .into_node();
    compute(&mut glyph_engine, &root);
    let gutter_width = scroll_content(&root).layout_cache.constraints().unwrap().max_width;
    assert_eq!(gutter_width, 292.0, "the content is laid out beside the gutter");

    text_leaf(&mut root)
      .text_content
      .set(Some("a longer line that changes the content's size".repeat(8)));
    compute(&mut glyph_engine, &root);

    assert_eq!(
      scroll_content(&root).layout_cache.constraints().unwrap().max_width,
      gutter_width,
      "the reused override's constraints are the content's current ones"
    );
  }

  #[test]
  fn stale_parent_cache_with_conflicting_child_frame_is_recomputed() {
    // Production repro v2 (PW-studio text preview): the virtualized list's
    // rows COLUMN kept serving a clean-flagged cached result from a previous
    // window build — its spacer child's fixed frame said one height while the
    // column's cached tree still contained the old height, shifting every row
    // off the viewport. The child's own cache was fine, so the per-node
    // frame/cache check didn't fire; the parent's cached tree must be
    // validated against descendant frames.
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 100_000.0));
    let compute = |engine: &LayoutEngine, glyph_engine: &mut GlyphEngine, node: &Node| {
      engine.compute(glyph_engine, node, constraints, false)
    };
    let column = |spacer_height: f32| -> Node {
      crate::node::Element::from(
        crate::components::Column::new()
          .spacing(0.0)
          .child(crate::components::Spacer::new().height(spacer_height))
          .child(crate::components::Spacer::new().height(50.0)),
      )
      .into_node()
    };

    let old = column(2000.0);
    let laid = compute(&engine, &mut glyph_engine, &old);
    assert_eq!(laid.size.height, 2050.0);

    let new = column(3000.0);
    // Lay the new tree once so every child's own cache is fresh and correct…
    compute(&engine, &mut glyph_engine, &new);
    // …then transplant the OLD column result onto the column node with clean
    // flags (what a retained-diff `preserve_from` chain does).
    new.layout_cache.preserve_from(&old.layout_cache);
    new.clear_guards();
    assert!(!new.layout_cache.is_dirty());

    let result = compute(&engine, &mut glyph_engine, &new);
    assert_eq!(
      result.size.height, 3050.0,
      "a stale parent cache conflicting with a child's fixed frame must be recomputed"
    );
    assert_eq!(result.children[0].result.size.height, 3000.0);
  }

  #[test]
  fn overlay_declaration_child_never_reports_pending_dirt() {
    // Production repro (PW-studio map screen): a popup — open or closed —
    // renders as a childless layout-neutral overlay-declaration node. Layout
    // skips such nodes entirely, so they never receive a cached result; the
    // dirty walk must not count that as dirt, or every frame after the first
    // recomputes the full tree forever (the layout fast path never engages).
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 400.0));

    let mut root: Node =
      crate::node::Element::from(crate::components::Row::new().child(crate::components::Rect::new(40.0, 40.0)))
        .into_node();
    let mut anchor = Node::logical();
    anchor.set_layout_neutral(true);
    root.children.push(anchor);
    // Guards start "changed" on a fresh tree; the runtime clears them during
    // reconcile, which this engine-only test mimics.
    root.clear_guards();

    engine.compute(&mut glyph_engine, &root, constraints, false);

    assert!(
      !root.children[1].layout_cache.is_dirty(),
      "layout must not flag the never-laid-out overlay declaration as dirty"
    );
    assert!(
      !LayoutEngine::mark_layout_dirty(&root, false),
      "a laid-out tree with an overlay declaration must report clean"
    );
  }

  #[test]
  fn stale_parent_cache_with_conflicting_bounds_override_is_recomputed() {
    // Production repro (PW-studio move drag under an overlay-host root): the
    // overlay flow lays the base subtree first (consuming every dirty flag
    // and repairing the drag's bounds override), then computes the ROOT — the
    // second pass finds nothing dirty and serves the root's cached tree from
    // before the drag, pinning the dragged element to its declared position.
    // A cached offset contradicting a live override must invalidate the tree.
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(400.0, 300.0));
    let compute = |engine: &LayoutEngine, glyph_engine: &mut GlyphEngine, node: &Node| {
      engine.compute(glyph_engine, node, constraints, false)
    };

    let element_ref = crate::core::ElementRefMut::new();
    let root = crate::node::Element::from(
      crate::components::Row::new().child(
        crate::components::Stack::new().size(400.0, 300.0).child(
          crate::components::Rect::new(50.0, 50.0)
            .absolute_position(10.0, 20.0)
            .ref_element(element_ref.clone()),
        ),
      ),
    )
    .node;

    let laid = compute(&engine, &mut glyph_engine, &root);
    let widget_offset = laid.children[0].result.children[0].offset;
    assert_eq!((widget_offset.x, widget_offset.y), (10.0, 20.0));

    // The drag moves the element through its bounds override…
    element_ref.set_bounds(crate::core::ElementRect {
      x: 30.0,
      y: 40.0,
      relative_x: 30.0,
      relative_y: 40.0,
      width: 50.0,
      height: 50.0,
    });
    // …and the base compute (overlay flow's first pass) consumes the dirty
    // flags and repairs the stack subtree.
    let stack = &root.children()[0];
    let repaired = compute(&engine, &mut glyph_engine, stack);
    let repaired_offset = repaired.children[0].offset;
    assert_eq!((repaired_offset.x, repaired_offset.y), (30.0, 40.0));

    // The second, root-level compute must not serve the pre-drag snapshot.
    let result = compute(&engine, &mut glyph_engine, &root);
    let widget_offset = result.children[0].result.children[0].offset;
    assert_eq!(
      (widget_offset.x, widget_offset.y),
      (30.0, 40.0),
      "a cached tree contradicting a live bounds override must be recomputed"
    );
  }

  #[test]
  fn stale_parent_cache_with_conflicting_absolute_position_is_recomputed() {
    // Production repro (PW-studio editor undo): a widget's declared absolute
    // position changes (an edit reverts it) but no dirty flag is set — a
    // retained-diff that preserves the node's cache leaves the parent stack
    // serving the old child offset, so the widget stays put on screen until
    // an unrelated invalidation (a selection click). A cached offset that
    // contradicts the child's declared absolute position must be recomputed.
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(400.0, 300.0));
    let compute = |engine: &LayoutEngine, glyph_engine: &mut GlyphEngine, node: &Node| {
      engine.compute(glyph_engine, node, constraints, false)
    };
    let stack = |x: f32, y: f32| -> Node {
      crate::node::Element::from(
        crate::components::Stack::new()
          .size(400.0, 300.0)
          .child(crate::components::Rect::new(50.0, 50.0).absolute_position(x, y)),
      )
      .into_node()
    };

    let old = stack(10.0, 20.0);
    let laid = compute(&engine, &mut glyph_engine, &old);
    assert_eq!((laid.children[0].offset.x, laid.children[0].offset.y), (10.0, 20.0));

    let new = stack(30.0, 40.0);
    // Lay the new tree once so the child's own cache is fresh…
    compute(&engine, &mut glyph_engine, &new);
    // …then transplant the OLD stack cache (old child offset baked in) with
    // clean flags, as a retained-diff `preserve_from` chain would.
    new.layout_cache.preserve_from(&old.layout_cache);
    new.clear_guards();
    assert!(!new.layout_cache.is_dirty());

    let result = compute(&engine, &mut glyph_engine, &new);
    assert_eq!(
      (result.children[0].offset.x, result.children[0].offset.y),
      (30.0, 40.0),
      "a cached offset contradicting the child's declared absolute position must be recomputed"
    );
  }

  #[test]
  fn unchanged_text_input_reuses_cached_layout() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let node = Node::text_input(Signal::new("Hello".to_owned()));
    let constraints = Constraints::loose(Size::new(400.0, 400.0));

    engine.compute(&mut glyph_engine, &node, constraints, false);
    assert!(engine.last_recalculated());

    engine.compute(&mut glyph_engine, &node, constraints, false);
    assert!(!engine.last_recalculated());
  }

  #[test]
  fn moved_text_input_caret_invalidates_cached_layout() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let node = Node::text_input(Signal::new("Hello".to_owned()));
    let constraints = Constraints::loose(Size::new(400.0, 400.0));

    engine.compute(&mut glyph_engine, &node, constraints, false);

    let NodeKind::TextInput { state, .. } = node.node_kind() else {
      panic!("expected text input node");
    };
    state.move_left(false);

    engine.compute(&mut glyph_engine, &node, constraints, false);
    assert!(engine.last_recalculated());
  }

  #[test]
  fn unchanged_rebuilt_text_input_setters_reuse_cached_layout() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 400.0));
    let value = Signal::new(String::new());
    let old = Node::text_input(value.clone())
      .placeholder("Display name")
      .text_input_overflow(TextInputOverflow::Scroll);

    engine.compute(&mut glyph_engine, &old, constraints, false);

    let mut new = Node::text_input(value)
      .placeholder("Display name")
      .text_input_overflow(TextInputOverflow::Scroll);
    new.preserve_runtime_state_from(&old);

    engine.compute(&mut glyph_engine, &new, constraints, false);

    assert!(!engine.last_recalculated());
  }

  #[test]
  fn dirty_child_that_still_fits_patches_cached_parent_layout() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(200.0, 40.0));
    let old = Node::stack(StackAlignment::TopStart, vec![Node::text("1")]);

    engine.compute(&mut glyph_engine, &old, constraints, false);

    let mut new = Node::stack(StackAlignment::TopStart, vec![Node::text("22")]);
    new.preserve_runtime_state_from(&old);

    let result = engine.compute(&mut glyph_engine, &new, constraints, false);

    assert!(new.layout_cache.has_cached_result());
    assert_eq!(result.size.width, 200.0);
    assert_eq!(result.size.height, 40.0);
    assert!(result.children[0].result.size.width > 0.0);
    assert!(result.children[0].result.size.width <= result.size.width);
  }

  #[test]
  fn dirty_child_that_no_longer_fits_relayouts_parent() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(20.0, 20.0));
    let old = Node::stack(StackAlignment::TopStart, vec![Node::text("1")]);

    engine.compute(&mut glyph_engine, &old, constraints, false);

    let mut new = Node::stack(StackAlignment::TopStart, vec![Node::text("this is too wide")]);
    new.preserve_runtime_state_from(&old);

    engine.compute(&mut glyph_engine, &new, constraints, false);

    assert!(engine.last_recalculated());
  }

  #[test]
  fn row_child_size_change_reflows_sibling_offsets() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::loose(Size::new(400.0, 40.0));
    let old = Node::row(8.0, Alignment::Start, vec![Node::text("1"), Node::text("tail")]);

    engine.compute(&mut glyph_engine, &old, constraints, false);

    let mut new = Node::row(
      8.0,
      Alignment::Start,
      vec![Node::text("longer label"), Node::text("tail")],
    );
    new.preserve_runtime_state_from(&old);

    let result = engine.compute(&mut glyph_engine, &new, constraints, false);

    let first = &result.children[0];
    let second = &result.children[1];
    assert!(second.offset.x >= first.offset.x + first.result.size.width + 8.0);
  }

  /// The size of `result` and of all under it, and where each is in its parent.
  fn geometry(result: &LayoutResult) -> Vec<[f32; 4]> {
    fn collect(result: &LayoutResult, offset: Offset, into: &mut Vec<[f32; 4]>) {
      into.push([offset.x, offset.y, result.size.width, result.size.height]);
      for child in &result.children {
        collect(&child.result, child.offset, into);
      }
    }
    let mut boxes = Vec::new();
    collect(result, Offset::default(), &mut boxes);
    boxes
  }

  /// Lays `first` out, then what `then` builds in its place, and holds that against the same tree laid out with
  /// nothing before it.
  fn assert_rebuilt_as_laid_out_new(constraints: Constraints, build: impl Fn(&str) -> Node, first: &str, then: &str) {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let old = build(first);
    engine.compute(&mut glyph_engine, &old, constraints, false);
    let mut new = build(then);
    new.preserve_runtime_state_from(&old);
    let rebuilt = engine.compute(&mut glyph_engine, &new, constraints, false);

    let fresh = LayoutEngine::new().compute(&mut GlyphEngine::new(), &build(then), constraints, false);
    assert_eq!(geometry(&rebuilt), geometry(&fresh), "{first:?} then {then:?}");
  }

  /// A text in a row: the row keeps its layout cache when the text changes, and is laid out again on its own.
  fn in_row(text: &str) -> Node {
    Node::row(0.0, Alignment::Start, vec![Node::text(text)])
  }

  const SHORT: &str = "1";
  const LONG: &str = "a value that is much longer";

  /// A stack is as large as the largest of its children: when that one shrinks it would still fit in the stack as
  /// it was, and the stack is sized again all the same (#317: an input over the text that sizes it).
  #[test]
  fn a_stack_follows_the_child_that_sizes_it() {
    let sized_by_text = |text: &str| {
      Node::row(
        0.0,
        Alignment::Start,
        vec![
          Node::stack(
            StackAlignment::TopStart,
            vec![
              in_row(text),
              Node::stack(StackAlignment::TopStart, vec![]).absolute(
                0.0,
                0.0,
                Dimension::Pct(100.0),
                Dimension::Pct(100.0),
              ),
            ],
          ),
          Node::text("tail"),
        ],
      )
    };
    for constraints in [
      Constraints::loose(Size::new(400.0, 40.0)),
      Constraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
    ] {
      assert_rebuilt_as_laid_out_new(constraints, sized_by_text, LONG, SHORT);
      assert_rebuilt_as_laid_out_new(constraints, sized_by_text, SHORT, LONG);
    }
  }

  /// A stack places a child by the child's size: one that changed size in a stack that keeps its own is placed
  /// again.
  #[test]
  fn a_stack_places_the_child_that_changed_size_again() {
    let constraints = Constraints::tight(Size::new(400.0, 40.0));
    let centered = |text: &str| Node::stack(StackAlignment::Center, vec![in_row(text)]);
    assert_rebuilt_as_laid_out_new(constraints, centered, LONG, SHORT);
    assert_rebuilt_as_laid_out_new(constraints, centered, SHORT, LONG);
  }

  /// A wrapper with no box of its own is as large as what it holds.
  #[test]
  fn a_logical_wrapper_follows_what_it_holds() {
    let constraints = Constraints::loose(Size::new(400.0, 40.0));
    let wrapped = |text: &str| {
      Node::row(
        0.0,
        Alignment::Start,
        vec![Node::logical().child(in_row(text)), Node::text("tail")],
      )
    };
    assert_rebuilt_as_laid_out_new(constraints, wrapped, LONG, SHORT);
    assert_rebuilt_as_laid_out_new(constraints, wrapped, SHORT, LONG);
  }

  /// A scroll container with a size of its own keeps it, and its content is as large as it is.
  #[test]
  fn a_sized_scroll_container_holds_content_that_changed_size() {
    let constraints = Constraints::tight(Size::new(400.0, 40.0));
    let scrolled = |text: &str| scroll_vertical(Node::column(0.0, Alignment::Start, vec![Node::text(text)]));
    assert_rebuilt_as_laid_out_new(constraints, scrolled, LONG, SHORT);
    assert_rebuilt_as_laid_out_new(constraints, scrolled, SHORT, LONG);
  }

  #[test]
  fn shared_handle_change_survives_another_tree_consuming_its_dirty_flag() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let reference = crate::core::ElementRefMut::new();
    let build = || {
      Node::stack(
        StackAlignment::TopStart,
        vec![fixed(50.0, 50.0).ref_element(reference.clone())],
      )
    };
    let first = build();
    let second = build();
    let constraints = Constraints::tight(Size::new(400.0, 300.0));
    compute_at(&engine, &mut glyph_engine, &first, constraints, false);
    compute_at(&engine, &mut glyph_engine, &second, constraints, false);
    reference.set_relative_bounds(30.0, 40.0, 80.0, 70.0);
    compute_at(&engine, &mut glyph_engine, &first, constraints, false);

    let result = compute_at(&engine, &mut glyph_engine, &second, constraints, false);

    assert_eq!(result.children[0].result.size, Size::new(80.0, 70.0));
    assert_eq!((result.children[0].offset.x, result.children[0].offset.y), (30.0, 40.0));
  }

  #[test]
  fn unchanged_large_tree_skips_layout_walks() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let root = Node::column(0.0, Alignment::Start, (0..10_000).map(|_| fixed(10.0, 1.0)).collect());
    let constraints = Constraints::tight(Size::new(400.0, 20_000.0));
    compute_at(&engine, &mut glyph_engine, &root, constraints, false);
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));

    compute_at(&engine, &mut glyph_engine, &root, constraints, false);

    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    assert!(visits < 20, "unchanged layout visited {visits} nodes");
  }

  #[test]
  fn one_deep_leaf_change_only_visits_its_path_and_reflows_its_siblings() {
    fn branch(depth: usize) -> Node {
      if depth == 0 {
        return fixed(10.0, 1.0);
      }
      Node::column(0.0, Alignment::Start, (0..10).map(|_| branch(depth - 1)).collect())
    }
    fn same_geometry(actual: &LayoutResult, expected: &LayoutResult) {
      assert_eq!(actual.size, expected.size);
      assert_eq!(actual.children.len(), expected.children.len());
      for (actual, expected) in actual.children.iter().zip(&expected.children) {
        assert_eq!(
          (actual.offset.x, actual.offset.y),
          (expected.offset.x, expected.offset.y)
        );
        same_geometry(&actual.result, &expected.result);
      }
    }

    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let mut root = branch(4);
    let constraints = Constraints::loose(Size::new(400.0, 20_000.0));
    let old = compute_at(&engine, &mut glyph_engine, &root, constraints, false);
    // Start from carried caches as well: checking the rebuilt snapshot once
    // must not make later changes walk its unaffected branches again.
    let mut rebuilt = branch(4);
    rebuilt.preserve_runtime_state_from(&root);
    root = rebuilt;
    let before = compute_at(&engine, &mut glyph_engine, &root, constraints, false);
    same_geometry(&before, &old);
    let leaf = &mut root.children[0].children[0].children[0].children[0];
    crate::node::node::NodeUpdate::height(leaf, 2.0);
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));
    crate::core::layout_dirty::LAYOUTS.with(|layouts| layouts.set(0));

    let repaired = compute_at(&engine, &mut glyph_engine, &root, constraints, false);

    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    let layouts = crate::core::layout_dirty::LAYOUTS.with(|layouts| layouts.get());
    assert!(visits < 100, "one changed leaf visited {visits} nodes");
    assert_eq!(layouts, 5, "only the leaf and its four ancestors need layout");
    assert_eq!(repaired.children[1].offset.y, before.children[1].offset.y + 1.0);
    assert!(Arc::ptr_eq(
      &repaired.children[1].result.children[0].result,
      &before.children[1].result.children[0].result,
    ));
    let fresh = compute_at(&engine, &mut glyph_engine, &root, constraints, true);
    same_geometry(&repaired, &fresh);
  }

  #[test]
  fn validated_rebuilt_tree_skips_later_layout_walks() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let build = || Node::column(0.0, Alignment::Start, (0..1000).map(|_| fixed(10.0, 1.0)).collect());
    let old = build();
    let constraints = Constraints::tight(Size::new(400.0, 2000.0));
    compute_at(&engine, &mut glyph_engine, &old, constraints, false);
    let mut new = build();
    new.preserve_runtime_state_from(&old);
    compute_at(&engine, &mut glyph_engine, &new, constraints, false);
    crate::core::layout_dirty::VISITS.with(|visits| visits.set(0));

    compute_at(&engine, &mut glyph_engine, &new, constraints, false);

    let visits = crate::core::layout_dirty::VISITS.with(|visits| visits.get());
    assert!(visits < 20, "validated rebuilt tree visited {visits} nodes");
  }

  /// A first layout attaches every node to its parent's watch, which marks
  /// the parent and its ancestors. One mark per parent covers all its
  /// children: a mark per child walked up the ancestors for every node, and
  /// made the first layout of a wide wrapping row cost more than a forced one.
  #[test]
  fn first_layout_notifies_each_parent_once_for_all_its_children() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let row = || Node::row(4.0, Alignment::Start, (0..1000).map(|_| fixed(50.0, 30.0)).collect()).wrap();
    let root = Node::column(0.0, Alignment::Start, vec![row(), row()]);
    let constraints = Constraints::tight(Size::new(1200.0, 800.0));
    crate::core::layout_dirty::NOTIFIED.with(|notified| notified.set(0));

    let result = compute_at(&engine, &mut glyph_engine, &root, constraints, false);

    let notified = crate::core::layout_dirty::NOTIFIED.with(|notified| notified.get());
    // The root's mark, and each row's, which reaches the root as well.
    assert_eq!(notified, 5, "a first layout of 2003 nodes notified {notified} watches");
    // 22 items of 50 with gaps of 4 fit in 1200.
    let line_start = &result.children[0].result.children[22];
    assert_eq!((line_start.offset.x, line_start.offset.y), (0.0, 34.0));
    assert_eq!(result.children[1].offset.y, result.children[0].result.size.height);
  }

  /// The setters and styles of the interaction states that can move layout
  /// on their own (focus-visible needs focus, which creates the state first).
  // A table of setter pairs for one test; an alias would only add a name.
  #[allow(clippy::type_complexity)]
  fn interaction_states() -> [(fn(&Node, bool) -> bool, fn(Node, crate::node::Style) -> Node); 4] {
    [
      (Node::set_style_hovered, Node::hovered_style),
      (Node::set_style_focused, Node::focused_style),
      (Node::set_style_active, Node::active_style),
      (Node::set_style_drag_over, Node::drag_over_style),
    ]
  }

  fn nested_in_columns(node: Node) -> Node {
    Node::column(
      0.0,
      Alignment::Start,
      vec![Node::column(0.0, Alignment::Start, vec![node])],
    )
  }

  /// Layout tracks a node before anything creates its interaction state, so
  /// the state binds the watch when it is created. A lost binding would serve
  /// the root's clean cached layout through the update fast path.
  #[test]
  fn interaction_state_created_after_tracking_marks_its_node_dirty() {
    use crate::node::Style;

    for (set_state, styled) in interaction_states() {
      let engine = LayoutEngine::new();
      let mut glyph_engine = GlyphEngine::new();
      let root = nested_in_columns(styled(fixed(20.0, 10.0), Style::new().width(40.0)));
      let constraints = Constraints::loose(Size::new(200.0, 100.0));
      let width = |result: &LayoutResult| result.children[0].result.children[0].result.size.width;
      let target = &root.children[0].children[0];
      assert_eq!(
        width(&compute_at(&engine, &mut glyph_engine, &root, constraints, false)),
        20.0
      );
      assert!(
        !target.style_state.has_shared_storage(),
        "layout left the state unallocated"
      );

      assert!(set_state(target, true));

      assert!(
        root.layout_cache.needs_dirty_scan(),
        "the change reached the root's watch"
      );
      assert_eq!(
        width(&compute_at(&engine, &mut glyph_engine, &root, constraints, false)),
        40.0
      );
      assert!(set_state(target, false));
      assert_eq!(
        width(&compute_at(&engine, &mut glyph_engine, &root, constraints, false)),
        20.0
      );
    }
  }

  /// A clone shares the state, so a change through it must still reach the
  /// original node even though cloning came after the original's tracking.
  #[test]
  fn interaction_state_cloned_after_tracking_marks_the_original_node_dirty() {
    use crate::node::Style;

    for (set_state, styled) in interaction_states() {
      let engine = LayoutEngine::new();
      let mut glyph_engine = GlyphEngine::new();
      let root = nested_in_columns(styled(fixed(20.0, 10.0), Style::new().width(40.0)));
      let constraints = Constraints::loose(Size::new(200.0, 100.0));
      compute_at(&engine, &mut glyph_engine, &root, constraints, false);
      let clone = root.children[0].children[0].clone_for_reuse();

      assert!(set_state(&clone, true));

      let result = compute_at(&engine, &mut glyph_engine, &root, constraints, false);
      assert_eq!(result.children[0].result.children[0].result.size.width, 40.0);
    }
  }

  #[test]
  fn revalidating_a_rebuilt_tree_leaves_interaction_states_unallocated() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let build = || Node::column(0.0, Alignment::Start, (0..10).map(|_| fixed(10.0, 1.0)).collect());
    let old = build();
    let constraints = Constraints::tight(Size::new(400.0, 200.0));
    compute_at(&engine, &mut glyph_engine, &old, constraints, false);
    let mut new = build();
    new.preserve_runtime_state_from(&old);

    compute_at(&engine, &mut glyph_engine, &new, constraints, false);

    assert!(!engine.last_recalculated());
    assert!(!new.style_state.has_shared_storage());
    assert!(
      new
        .children()
        .iter()
        .all(|child| !child.style_state.has_shared_storage())
    );
  }

  /// Each rebuild takes the layouts of the tree before it. The tree it
  /// replaced has none left, so nothing can be reading them: every rebuilt
  /// tree in the chain still lays out nothing.
  #[test]
  fn a_chain_of_rebuilds_serves_the_layouts_taken_from_the_old_trees() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let build = || Node::column(0.0, Alignment::Start, (0..10).map(|_| fixed(10.0, 1.0)).collect());
    let constraints = Constraints::tight(Size::new(400.0, 200.0));
    let mut old = build();
    let laid = compute_at(&engine, &mut glyph_engine, &old, constraints, false);

    for _ in 0..3 {
      let mut new = build();
      new.preserve_runtime_state_from(&old);
      assert!(!old.layout_cache.has_cached_result());
      assert!(
        old
          .children()
          .iter()
          .all(|child| !child.layout_cache.has_cached_result())
      );

      let result = compute_at(&engine, &mut glyph_engine, &new, constraints, false);

      assert!(!engine.last_recalculated(), "the rebuilt tree serves the old layout");
      assert_eq!(result.size, laid.size);
      assert_eq!(result.children.len(), laid.children.len());
      assert_eq!(result.children[9].offset.y, laid.children[9].offset.y);
      old = new;
    }
  }

  fn fixed(width: f32, height: f32) -> Node {
    Node::new().frame(FrameConstraints {
      width: Some(Dimension::Px(width)),
      height: Some(Dimension::Px(height)),
      ..FrameConstraints::default()
    })
  }

  fn compute_at(
    engine: &LayoutEngine,
    glyph_engine: &mut GlyphEngine,
    node: &Node,
    constraints: Constraints,
    force_dirty: bool,
  ) -> Arc<LayoutResult> {
    engine.compute(glyph_engine, node, constraints, force_dirty)
  }

  #[test]
  fn serving_an_unchanged_tree_shares_its_cached_subtrees() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(400.0, 300.0));
    let node = Node::column(
      4.0,
      Alignment::Start,
      (0..3)
        .map(|_| Node::row(2.0, Alignment::Start, vec![fixed(20.0, 10.0), fixed(30.0, 10.0)]))
        .collect(),
    );

    let first = compute_at(&engine, &mut glyph_engine, &node, constraints, false);
    let served = compute_at(&engine, &mut glyph_engine, &node, constraints, false);

    assert!(!engine.last_recalculated());
    assert!(Arc::ptr_eq(&first, &served));
    assert_eq!(
      first.holds,
      SubtreeHolds {
        scroll: false,
        text: false,
        sticky: false,
      }
    );
    for (row, served_row) in first.children.iter().zip(&served.children) {
      assert!(Arc::ptr_eq(&row.result, &served_row.result));
    }
  }

  #[test]
  fn holds_record_the_scroll_containers_and_texts_below() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let node = Node::column(
      0.0,
      Alignment::Start,
      vec![
        fixed(10.0, 10.0),
        Node::text("label"),
        Node::column(0.0, Alignment::Start, vec![scroll_vertical(fixed(10.0, 500.0))]),
      ],
    );

    let result = compute_at(
      &engine,
      &mut glyph_engine,
      &node,
      Constraints::tight(Size::new(200.0, 100.0)),
      false,
    );

    assert_eq!(
      result.holds,
      SubtreeHolds {
        scroll: true,
        text: true,
        sticky: false,
      }
    );
    let holds: Vec<_> = result.children.iter().map(|child| child.result.holds).collect();
    assert_eq!(
      holds,
      [
        SubtreeHolds {
          scroll: false,
          text: false,
          sticky: false,
        },
        SubtreeHolds {
          scroll: false,
          text: true,
          sticky: false,
        },
        SubtreeHolds {
          scroll: true,
          text: false,
          sticky: false,
        },
      ]
    );
  }

  #[test]
  fn nested_scroll_container_follows_its_scroll_through_cached_and_fresh_layouts() {
    let engine = LayoutEngine::new();
    let mut glyph_engine = GlyphEngine::new();
    let constraints = Constraints::tight(Size::new(200.0, 300.0));
    let scroll = scroll_vertical(Node::column(
      0.0,
      Alignment::Start,
      (0..10).map(|_| fixed(50.0, 20.0)).collect(),
    ))
    .frame(FrameConstraints {
      height: Some(Dimension::Px(50.0)),
      ..FrameConstraints::default()
    });
    let node = Node::column(
      0.0,
      Alignment::Start,
      vec![
        fixed(10.0, 10.0),
        Node::column(
          0.0,
          Alignment::Start,
          vec![Node::row(0.0, Alignment::Start, vec![scroll])],
        ),
      ],
    );
    let content_offset = |result: &LayoutResult| {
      let scroll = &result.children[1].result.children[0].result.children[0].result;
      scroll.children[0].offset.y
    };
    let state = match node.children()[1].children()[0].children()[0].layout_kind() {
      LayoutKind::ScrollModifier { state, .. } => state.clone(),
      _ => unreachable!(),
    };

    compute_at(&engine, &mut glyph_engine, &node, constraints, false);
    state.set_scroll(0.0, 30.0);
    let scrolled = compute_at(&engine, &mut glyph_engine, &node, constraints, false);
    assert_eq!(content_offset(&scrolled), -30.0);

    // Served from the cache: nothing changed.
    let served = compute_at(&engine, &mut glyph_engine, &node, constraints, false);
    assert!(!engine.last_recalculated());
    assert_eq!(content_offset(&served), -30.0);

    // Every node laid out again.
    let fresh = compute_at(&engine, &mut glyph_engine, &node, constraints, true);
    assert_eq!(content_offset(&fresh), -30.0);

    state.set_scroll(0.0, 10.0);
    let rescrolled = compute_at(&engine, &mut glyph_engine, &node, constraints, false);
    assert_eq!(content_offset(&rescrolled), -10.0);
  }
}
