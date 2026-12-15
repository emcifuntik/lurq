//! lurq's building blocks that are components of props (`Draggable::mount(ctx, props, child)`), built by name: their
//! props read as their builder's (`#[dynamic_builder]`), their content given as their children, and the component
//! declared where the element is placed (`Element::component`).

use super::{Children, DynApply, DynError, DynProps, Intrinsic};
use crate::{
  components::{
    ActivityIndicatorProps, DragContainer, DragContainerProps, Draggable, DraggableProps, PullToRefresh,
    PullToRefreshProps, SwipeRow, SwipeRowProps, ZoomScroll, ZoomScrollProps,
  },
  node::Element,
};

/// The one element of `children`: what a component of one child is given; more than one in a column.
fn one(children: Vec<Element>) -> Option<Element> {
  match children.len() {
    0 => None,
    1 => children.into_iter().next(),
    _ => Some(crate::components::Column::new().with_children(children).into()),
  }
}

fn draggable(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let mut made = DraggableProps::dynamic_make(props)?;
  made.child = one(children);
  Ok(Element::component::<Draggable>(made))
}

fn drag_container(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let mut made = DragContainerProps::dynamic_make(props)?;
  made.child = one(children);
  Ok(Element::component::<DragContainer>(made))
}

fn activity_indicator(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  Ok(Element::component::<crate::components::refresh::ActivityIndicator>(
    ActivityIndicatorProps::dynamic_make(props)?,
  ))
}

fn pull_to_refresh(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = PullToRefreshProps::dynamic_make(props)?;
  Ok(Element::component_with::<PullToRefresh>(
    made,
    one(children).into_iter().collect(),
  ))
}

fn swipe_row(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = SwipeRowProps::dynamic_make(props)?;
  Ok(Element::component_with::<SwipeRow>(
    made,
    one(children).into_iter().collect(),
  ))
}

fn zoom_scroll(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = ZoomScrollProps::dynamic_make(props)?;
  Ok(Element::component_with::<ZoomScroll>(
    made,
    one(children).into_iter().collect(),
  ))
}

#[cfg(feature = "markdown")]
fn markdown(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let made = crate::components::MarkdownProps::dynamic_make(props)?;
  Ok(Element::component::<crate::components::Markdown>(made))
}

pub(super) fn intrinsics() -> Vec<Intrinsic> {
  #[allow(unused_mut)]
  let mut all = vec![
    Intrinsic::generated(
      "Draggable",
      "lurq's Draggable: its child moved by a drag, told its start, its moves and its end.",
      Children::Elements,
      <DraggableProps as DynApply>::dynamic_props(),
      draggable,
    ),
    Intrinsic::generated(
      "DragContainer",
      "lurq's DragContainer: the bounds its draggable children are kept in.",
      Children::Elements,
      <DragContainerProps as DynApply>::dynamic_props(),
      drag_container,
    ),
    Intrinsic::generated(
      "ActivityIndicator",
      "lurq's ActivityIndicator: a spinner of the platform's look.",
      Children::None,
      <ActivityIndicatorProps as DynApply>::dynamic_props(),
      activity_indicator,
    ),
    Intrinsic::generated(
      "PullToRefresh",
      "lurq's PullToRefresh: its list refreshed by a pull past its top.",
      Children::Elements,
      <PullToRefreshProps as DynApply>::dynamic_props(),
      pull_to_refresh,
    ),
    Intrinsic::generated(
      "SwipeRow",
      "lurq's SwipeRow: its content swiped aside to show its actions.",
      Children::Elements,
      <SwipeRowProps as DynApply>::dynamic_props(),
      swipe_row,
    ),
    Intrinsic::generated(
      "ZoomScroll",
      "lurq's ZoomScroll: its content zoomed by a pinch, a wheel or a double tap, and scrolled.",
      Children::Elements,
      <ZoomScrollProps as DynApply>::dynamic_props(),
      zoom_scroll,
    ),
  ];
  #[cfg(feature = "markdown")]
  all.push(Intrinsic::generated(
    "Markdown",
    "lurq's Markdown: a document of Markdown, drawn.",
    Children::None,
    <crate::components::MarkdownProps as DynApply>::dynamic_props(),
    markdown,
  ));
  all
}

/// The setters of each building block's props a binding cannot give yet: for the coverage test.
pub(super) fn coverage() -> Vec<(&'static str, Vec<&'static str>)> {
  #[allow(unused_mut)]
  let mut all = vec![
    ("Draggable", DraggableProps::dynamic_left_out()),
    ("DragContainer", DragContainerProps::dynamic_left_out()),
    ("ActivityIndicator", ActivityIndicatorProps::dynamic_left_out()),
    ("PullToRefresh", PullToRefreshProps::dynamic_left_out()),
    ("SwipeRow", SwipeRowProps::dynamic_left_out()),
    ("ZoomScroll", ZoomScrollProps::dynamic_left_out()),
  ];
  #[cfg(feature = "markdown")]
  all.push(("Markdown", crate::components::MarkdownProps::dynamic_left_out()));
  all
}
