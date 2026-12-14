//! Right to left, a container lays its children out from the right: a row's first child is the rightmost, a
//! column's `Alignment::Start` and a stack's `TopStart` are the right, a grid's first column is the last from the
//! left. What is written by a side stays there: a padding of one side, an offset, a place put outright.
//!
//! The first half is one rule, checked as one: a tree that names nothing by a side, laid out right to left, is the
//! mirror of itself laid out left to right, box by box, at every depth.

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::{Column, Grid, Rect, Row, Stack},
  core::Signal,
  layout::{
    Alignment, Constraints, Direction, Size, StackAlignment, grid::GridTrack, layout_kind::Justify,
    layout_result::LayoutResult,
  },
  node::Element,
};

use super::PassLayoutExt;
use crate::support::TestSurface;

const WIDTH: f32 = 320.0;
const HEIGHT: f32 = 240.0;

/// A box: x, y, width, height, in the window.
type Box4 = (f32, f32, f32, f32);

/// Every box under the root, in the order of the tree, in the window.
fn boxes(result: &LayoutResult) -> Vec<Box4> {
  fn collect(result: &LayoutResult, x: f32, y: f32, into: &mut Vec<Box4>) {
    for child in &result.children {
      let (x, y) = (x + child.offset.x, y + child.offset.y);
      into.push((x, y, child.result.size.width, child.result.size.height));
      collect(&child.result, x, y, into);
    }
  }
  let mut all = Vec::new();
  collect(result, 0.0, 0.0, &mut all);
  all
}

/// `content` laid out in a window of [`WIDTH`] by [`HEIGHT`] that runs in `direction`: its boxes, the content's
/// own first.
fn laid_out(direction: Direction, content: impl Into<Element>) -> Vec<Box4> {
  let mut tree = Tree::new();
  tree.set_root(
    Stack::with(StackAlignment::TopStart, [content.into()])
      .width(WIDTH)
      .height(HEIGHT)
      .direction(direction),
  );
  let result = tree
    .pass_layout(Constraints::tight(Size::new(WIDTH, HEIGHT)))
    .expect("the tree is laid out");
  boxes(&result)
}

fn close(a: f32, b: f32) -> bool {
  (a - b).abs() < 0.01
}

/// Lays what `build` makes out both ways, and wants each box right to left where the mirror of the window puts
/// its box left to right.
#[track_caller]
fn assert_mirrors<E: Into<Element>>(what: &str, build: impl Fn() -> E) {
  let ltr = laid_out(Direction::Ltr, build());
  let rtl = laid_out(Direction::Rtl, build());
  assert_eq!(ltr.len(), rtl.len(), "{what}: the same boxes both ways");
  assert!(!ltr.is_empty(), "{what}: something is laid out");
  for (index, (left, right)) in ltr.iter().zip(&rtl).enumerate() {
    let mirrored = (WIDTH - left.0 - left.2, left.1, left.2, left.3);
    assert!(
      close(right.0, mirrored.0)
        && close(right.1, mirrored.1)
        && close(right.2, mirrored.2)
        && close(right.3, mirrored.3),
      "{what}: box {index} is {right:?} right to left, and the mirror of {left:?} is {mirrored:?}"
    );
  }
  // And it is another layout: a tree that is its own mirror says nothing.
  assert!(
    ltr.iter().zip(&rtl).any(|(left, right)| !close(left.0, right.0)),
    "{what}: something is somewhere else right to left"
  );
}

fn three() -> [Rect; 3] {
  [Rect::new(40.0, 20.0), Rect::new(70.0, 30.0), Rect::new(25.0, 10.0)]
}

#[test]
fn a_row_is_the_mirror_of_itself_however_it_is_justified() {
  for justify in [
    Justify::Start,
    Justify::End,
    Justify::Center,
    Justify::SpaceBetween,
    Justify::SpaceAround,
    Justify::SpaceEvenly,
  ] {
    // Only a row with no room to give is its own mirror when it is centered or spread: this one is off the
    // middle of the window.
    assert_mirrors(&format!("{justify:?}"), || {
      Row::with(8.0, Alignment::Center, three()).width(260.0).justify(justify)
    });
  }
}

#[test]
fn a_rows_first_child_is_at_the_right() {
  let boxes = laid_out(Direction::Rtl, Row::with(8.0, Alignment::Start, three()).width(WIDTH));
  let (first, second, third) = (boxes[1], boxes[2], boxes[3]);
  assert_eq!(first.0 + first.2, WIDTH, "the first child ends where the row starts");
  assert_eq!(
    second.0 + second.2,
    first.0 - 8.0,
    "the next is before it, the gap between them"
  );
  assert_eq!(third.0 + third.2, second.0 - 8.0);
}

#[test]
fn a_row_that_is_as_wide_as_its_children_stands_at_the_start() {
  // The row hugs its three boxes: it is put at the window's start, and its children in it from its own.
  assert_mirrors("a hugging row", || Row::with(4.0, Alignment::End, three()));
  let boxes = laid_out(Direction::Rtl, Row::with(4.0, Alignment::End, three()));
  assert_eq!(boxes[0].0 + boxes[0].2, WIDTH);
}

#[test]
fn growing_children_share_a_row_from_its_start() {
  assert_mirrors("growing children", || {
    Row::new()
      .width(300.0)
      .spacing(6.0)
      .child(Rect::new(50.0, 20.0))
      .child(Column::new().height(20.0).flex(1.0))
      .child(Rect::new(30.0, 20.0))
      .child(Column::new().height(20.0).flex(3.0))
  });
}

#[test]
fn children_that_do_not_fit_a_row_run_out_of_it_at_its_end() {
  assert_mirrors("an overfull row", || {
    Row::with(0.0, Alignment::Start, [Rect::new(90.0, 20.0), Rect::new(90.0, 20.0)])
      .width(120.0)
      .overflow_visible()
  });
  let boxes = laid_out(
    Direction::Rtl,
    Row::with(0.0, Alignment::Start, [Rect::new(90.0, 20.0), Rect::new(90.0, 20.0)])
      .width(120.0)
      .overflow_visible(),
  );
  let row = boxes[0];
  assert!(
    boxes[2].0 < row.0,
    "the last child is past the row's left edge: {:?} in {row:?}",
    boxes[2]
  );
}

#[test]
fn a_wrapped_rows_lines_each_start_at_the_right() {
  let build = || {
    Row::new()
      .width(200.0)
      .spacing(10.0)
      .wrap()
      .with_children((0..5).map(|index| Rect::new(60.0 + 5.0 * index as f32, 20.0)))
  };
  assert_mirrors("a wrapped row", build);
  let boxes = laid_out(Direction::Rtl, build());
  let row = boxes[0];
  assert_eq!(
    boxes[1].0 + boxes[1].2,
    row.0 + row.2,
    "the first line starts at the right"
  );
  assert!(boxes[3].1 > boxes[1].1, "the row did wrap");
  assert_eq!(boxes[3].0 + boxes[3].2, row.0 + row.2, "and so does the next");
}

#[test]
fn a_column_aligns_its_children_from_the_right() {
  let all = [
    ("start", Alignment::Start),
    ("center", Alignment::Center),
    ("end", Alignment::End),
    ("stretch", Alignment::Stretch),
  ];
  for (name, align) in all {
    assert_mirrors(name, || Column::with(5.0, align, three()).width(200.0));
  }
  let boxes = laid_out(
    Direction::Rtl,
    Column::with(5.0, Alignment::Start, three()).width(200.0),
  );
  let column = boxes[0];
  for child in &boxes[1..] {
    assert_eq!(
      child.0 + child.2,
      column.0 + column.2,
      "a child at the start ends at the column's right"
    );
  }
}

#[test]
fn a_child_aligned_by_itself_follows_the_direction_too() {
  assert_mirrors("a child's own alignment", || {
    Column::with(
      0.0,
      Alignment::Start,
      [
        Element::from(Rect::new(40.0, 20.0)),
        Rect::new(40.0, 20.0).align(Alignment::End).into(),
        Rect::new(40.0, 20.0).align(Alignment::Center).into(),
      ],
    )
    .width(200.0)
  });
}

#[test]
fn a_stack_aligns_its_children_from_the_right() {
  let all = [
    StackAlignment::TopStart,
    StackAlignment::TopCenter,
    StackAlignment::TopEnd,
    StackAlignment::CenterStart,
    StackAlignment::Center,
    StackAlignment::CenterEnd,
    StackAlignment::BottomStart,
    StackAlignment::BottomCenter,
    StackAlignment::BottomEnd,
  ];
  for align in all {
    assert_mirrors(&format!("{align:?}"), || {
      Stack::with(align, [Rect::new(40.0, 20.0), Rect::new(90.0, 50.0)])
        .width(200.0)
        .height(100.0)
    });
  }
  let boxes = laid_out(
    Direction::Rtl,
    Stack::with(StackAlignment::TopStart, [Rect::new(40.0, 20.0)])
      .width(200.0)
      .height(100.0),
  );
  assert_eq!(
    boxes[1].0 + boxes[1].2,
    boxes[0].0 + boxes[0].2,
    "the top start is the top right"
  );
  let boxes = laid_out(
    Direction::Rtl,
    Stack::with(StackAlignment::BottomEnd, [Rect::new(40.0, 20.0)])
      .width(200.0)
      .height(100.0),
  );
  assert_eq!(boxes[1].0, boxes[0].0, "the bottom end is the bottom left");
}

#[test]
fn a_grids_first_column_is_at_the_right() {
  let build = || {
    Grid::new()
      .width(260.0)
      .columns([GridTrack::Px(50.0), GridTrack::Fr(1.0), GridTrack::Px(30.0)])
      .gap(4.0)
      .with_children((0..5).map(|index| Rect::new(20.0 + index as f32, 16.0)))
  };
  assert_mirrors("a grid", build);
  let boxes = laid_out(Direction::Rtl, build());
  let grid = boxes[0];
  assert!(
    boxes[1].0 >= grid.0 + grid.2 - 50.0,
    "the first item is in the first column, the rightmost 50: {:?} in {grid:?}",
    boxes[1]
  );
  assert!(
    boxes[3].0 < grid.0 + 30.0,
    "the third is in the last column, the leftmost 30: {:?}",
    boxes[3]
  );
}

#[test]
fn a_tree_of_containers_is_the_mirror_of_itself_at_every_depth() {
  assert_mirrors("containers in containers", || {
    Column::new()
      .width(300.0)
      .padding(12.0)
      .spacing(8.0)
      .child(
        Row::new()
          .spacing(6.0)
          .padding(4.0)
          .child(Rect::new(30.0, 30.0))
          .child(
            Column::with(2.0, Alignment::End, [Rect::new(80.0, 10.0), Rect::new(50.0, 10.0)])
              .padding(3.0)
              .flex(1.0),
          )
          .child(Rect::new(20.0, 20.0)),
      )
      .child(
        Stack::with(
          StackAlignment::BottomStart,
          [
            Element::from(Rect::new(120.0, 40.0)),
            Row::with(2.0, Alignment::Start, [Rect::new(10.0, 10.0), Rect::new(14.0, 10.0)]).into(),
          ],
        )
        .align(Alignment::End),
      )
      .child(
        Row::with(0.0, Alignment::Start, three())
          .justify(Justify::SpaceBetween)
          .width(200.0),
      )
  });
}

#[test]
fn a_padding_of_one_side_stays_on_that_side() {
  let row = |direction| {
    laid_out(
      direction,
      Row::with(0.0, Alignment::Start, [Rect::new(40.0, 20.0)])
        .width(WIDTH)
        .padding_left(30.0)
        .padding_right(10.0),
    )
  };
  let (ltr, rtl) = (row(Direction::Ltr), row(Direction::Rtl));
  assert_eq!(ltr[1].0, 30.0, "left to right the child starts after the left padding");
  assert_eq!(
    rtl[1].0 + rtl[1].2,
    WIDTH - 10.0,
    "right to left it starts before the right padding"
  );
}

#[test]
fn an_offset_moves_a_child_the_way_it_is_written() {
  let moved = |direction| {
    laid_out(
      direction,
      Row::with(0.0, Alignment::Start, [Rect::new(40.0, 20.0).offset(7.0, 3.0)]).width(WIDTH),
    )
  };
  assert_eq!(moved(Direction::Ltr)[1], (7.0, 3.0, 40.0, 20.0));
  assert_eq!(
    moved(Direction::Rtl)[1],
    (WIDTH - 40.0 + 7.0, 3.0, 40.0, 20.0),
    "to the right, in both"
  );
}

#[test]
fn a_child_put_outright_is_where_it_says() {
  let put = |direction| {
    laid_out(
      direction,
      Stack::with(
        StackAlignment::TopStart,
        [
          Element::from(Rect::new(40.0, 20.0)),
          Rect::new(10.0, 10.0).absolute_position(15.0, 25.0).into(),
        ],
      )
      .width(WIDTH)
      .height(100.0),
    )
  };
  assert_eq!(put(Direction::Ltr)[2], (15.0, 25.0, 10.0, 10.0));
  assert_eq!(put(Direction::Rtl)[2], (15.0, 25.0, 10.0, 10.0));
  let in_row = |direction| {
    laid_out(
      direction,
      Row::with(
        0.0,
        Alignment::Start,
        [
          Element::from(Rect::new(40.0, 20.0)),
          Rect::new(10.0, 10.0).absolute_position(15.0, 5.0).into(),
        ],
      )
      .width(WIDTH),
    )
  };
  assert_eq!(in_row(Direction::Rtl)[2], in_row(Direction::Ltr)[2], "over a row too");
}

#[test]
fn a_part_held_left_to_right_is_placed_from_the_right_and_laid_out_from_the_left() {
  let boxes = laid_out(
    Direction::Rtl,
    Row::new()
      .width(WIDTH)
      .spacing(10.0)
      .child(Rect::new(50.0, 20.0))
      .child(
        Row::with(0.0, Alignment::Start, [Rect::new(30.0, 20.0), Rect::new(20.0, 20.0)]).direction(Direction::Ltr),
      ),
  );
  let (first, held, inner_first, inner_second) = (boxes[1], boxes[2], boxes[3], boxes[4]);
  assert_eq!(first.0, WIDTH - 50.0);
  assert_eq!(
    held.0 + held.2,
    first.0 - 10.0,
    "the held row follows the first child, to its left"
  );
  assert_eq!(inner_first.0, held.0, "in it the first child is at the left");
  assert_eq!(inner_second.0, inner_first.0 + 30.0);
}

thread_local! {
  /// Whether the box of [`Grows`] is the wide one: set by the test, read by the box's render.
  static WIDE: Signal<bool> = Signal::new(false);
}

/// A box at the top start of a stack that is as wide as the window, which a signal widens: the box's component
/// alone is rendered again, and the stack is not built again for it.
struct Widened;

impl Component for Widened {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    Stack::with(
      StackAlignment::TopStart,
      [Element::from(Rect::new(40.0, 20.0)), ctx.mount::<Grows>(()).into()],
    )
    .width(WIDTH)
    .height(HEIGHT)
    .direction(Direction::Rtl)
  }
}

/// A component of its own, so that its render is the only one a change of the signal runs.
struct Grows;

impl Component for Grows {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    let wide = WIDE.with(|wide| wide.get());
    // A row as wide as what it holds: the row is the one it was, and only what is in it changed.
    Row::new()
      .id("grows")
      .child(Rect::new(if wide { 90.0 } else { 30.0 }, 10.0))
  }
}

#[test]
fn a_child_that_grows_by_itself_grows_away_from_the_start() {
  let wide = WIDE.with(|wide| wide.clone());
  wide.set(false);
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.resize(WIDTH as u32, HEIGHT as u32);
  tree.mount_root::<Widened>(&mut app, ());
  let mut edges = |tree: &mut Tree| {
    tree.request_redraw();
    tree.pass(&mut app, &TestSurface);
    let bounds = tree
      .get_element_by_id_mut("grows")
      .and_then(|element| element.bounds())
      .expect("the box is laid out");
    (bounds.x, bounds.x + bounds.width)
  };
  assert_eq!(edges(&mut tree), (WIDTH - 30.0, WIDTH));
  wide.set(true);
  assert_eq!(
    edges(&mut tree),
    (WIDTH - 90.0, WIDTH),
    "its start stays at the right, and it grows to the left"
  );
  wide.set(false);
  assert_eq!(edges(&mut tree), (WIDTH - 30.0, WIDTH));
}

#[test]
fn a_padding_by_start_and_end_follows_the_direction() {
  let row = |direction| {
    laid_out(
      direction,
      Row::with(0.0, Alignment::Start, [Rect::new(40.0, 20.0)])
        .width(WIDTH)
        .padding_start(30.0)
        .padding_end(10.0),
    )
  };
  let (ltr, rtl) = (row(Direction::Ltr), row(Direction::Rtl));
  assert_eq!(ltr[1].0, 30.0, "left to right the start is the left");
  assert_eq!(rtl[1].0 + rtl[1].2, WIDTH - 30.0, "right to left it is the right");
  // What is left for the child is the row less both: a child that takes it all ends 10 from the row's end.
  let filled = |direction| {
    laid_out(
      direction,
      Row::new()
        .width(WIDTH)
        .padding_start(30.0)
        .padding_end(10.0)
        .child(Column::new().height(20.0).flex(1.0)),
    )
  };
  assert_eq!(filled(Direction::Ltr)[1], (30.0, 0.0, WIDTH - 40.0, 20.0));
  assert_eq!(filled(Direction::Rtl)[1], (10.0, 0.0, WIDTH - 40.0, 20.0));
}

#[test]
fn a_padding_by_start_stands_in_place_of_the_side_it_is() {
  let row = |direction| {
    laid_out(
      direction,
      Row::with(0.0, Alignment::Start, [Rect::new(40.0, 20.0)])
        .width(WIDTH)
        .padding_horizontal(6.0)
        .padding_start(24.0),
    )
  };
  assert_eq!(row(Direction::Ltr)[1].0, 24.0);
  let rtl = row(Direction::Rtl);
  assert_eq!(rtl[1].0 + rtl[1].2, WIDTH - 24.0);
}

#[test]
fn a_tree_padded_by_start_and_end_is_the_mirror_of_itself() {
  assert_mirrors("paddings by start and end", || {
    Column::new()
      .width(280.0)
      .padding_start(20.0)
      .padding_end(4.0)
      .spacing(6.0)
      .child(
        Row::with(4.0, Alignment::Center, three())
          .padding_start(12.0)
          .padding_end(2.0),
      )
      .child(
        Stack::with(StackAlignment::CenterStart, [Rect::new(50.0, 20.0)])
          .width(160.0)
          .height(40.0)
          .padding_end(30.0),
      )
  });
}

#[test]
fn a_part_held_left_to_right_has_its_start_at_the_left() {
  // The padding is the held row's own, and the row's direction is the one it says.
  let boxes = laid_out(
    Direction::Rtl,
    Row::with(0.0, Alignment::Start, [Rect::new(40.0, 20.0)])
      .width(200.0)
      .padding_start(30.0)
      .direction(Direction::Ltr),
  );
  assert_eq!(boxes[1].0 - boxes[0].0, 30.0);
}

/// The alignment the text of what `build` makes is drawn by, in a window that runs in `direction`.
fn drawn_align(
  direction: Direction,
  build: impl Fn() -> lurq::components::Text,
) -> lurq::layout::text_style::TextAlign {
  let mut tree = Tree::new();
  tree.set_root(
    Column::new()
      .width(WIDTH)
      .height(HEIGHT)
      .direction(direction)
      .child(build().width(200.0)),
  );
  let result = tree
    .pass_layout(Constraints::tight(Size::new(WIDTH, HEIGHT)))
    .expect("the tree is laid out");
  tree
    .resolve_quads(&result)
    .into_iter()
    .find_map(|quad| match quad.content {
      lurq::layout::quad::QuadContent::Text { style, .. } => Some(style.text_align),
      _ => None,
    })
    .expect("the text is drawn")
}

#[test]
fn a_text_is_at_the_start_of_its_box_unless_told_a_side() {
  use lurq::{components::Text, layout::text_style::TextAlign};
  assert_eq!(drawn_align(Direction::Ltr, || Text::new("Saved")), TextAlign::Left);
  assert_eq!(drawn_align(Direction::Rtl, || Text::new("Saved")), TextAlign::Right);
  // Its end is the other side, and a side is a side.
  let ended = || Text::new("Saved").text_align(TextAlign::End);
  assert_eq!(drawn_align(Direction::Ltr, ended), TextAlign::Right);
  assert_eq!(drawn_align(Direction::Rtl, ended), TextAlign::Left);
  assert_eq!(
    drawn_align(Direction::Rtl, || Text::new("Saved").text_align(TextAlign::Left)),
    TextAlign::Left
  );
  assert_eq!(
    drawn_align(Direction::Rtl, || Text::new("Saved").text_align(TextAlign::Center)),
    TextAlign::Center
  );
  // A text is what it was told where nothing says otherwise.
  assert_eq!(TextAlign::default(), TextAlign::Start);
  assert_eq!(TextAlign::from(Alignment::End).by_side(Direction::Rtl), TextAlign::Left);
}

#[test]
fn a_text_of_several_styles_is_at_the_start_of_its_box_too() {
  use lurq::{
    components::Text,
    layout::{
      quad::{QuadContent, RichTextSpan},
      text_style::{FontWeight, TextAlign, TextStyle},
    },
  };
  // The alignment each run of "Saved twice" is drawn by, the paragraph told `align`.
  let drawn = |direction: Direction, align: TextAlign| {
    let style = || TextStyle {
      text_align: align,
      ..TextStyle::default()
    };
    let mut tree = Tree::new();
    tree.set_root(
      Column::new().width(WIDTH).height(HEIGHT).direction(direction).child(
        Text::rich([
          RichTextSpan::new("Saved ", style()),
          RichTextSpan::new(
            "twice",
            TextStyle {
              weight: FontWeight::Bold,
              ..style()
            },
          ),
        ])
        .width(200.0),
      ),
    );
    let result = tree
      .pass_layout(Constraints::tight(Size::new(WIDTH, HEIGHT)))
      .expect("the tree is laid out");
    tree
      .resolve_quads(&result)
      .into_iter()
      .find_map(|quad| match quad.content {
        QuadContent::RichText { spans, .. } => Some(spans.iter().map(|span| span.style.text_align).collect::<Vec<_>>()),
        _ => None,
      })
      .expect("the paragraph is drawn")
  };
  use TextAlign::{Center, End, Left, Right, Start};
  // Left to right the runs are as they are written, which the glyph engine reads from the left.
  assert_eq!(drawn(Direction::Ltr, Start), [Start, Start]);
  assert_eq!(drawn(Direction::Rtl, Start), [Right, Right]);
  assert_eq!(drawn(Direction::Rtl, End), [Left, Left]);
  assert_eq!(drawn(Direction::Rtl, Left), [Left, Left]);
  assert_eq!(drawn(Direction::Rtl, Center), [Center, Center]);
}
