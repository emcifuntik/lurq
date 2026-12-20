use lurq::{
  app::{Tree, component::Component, ctx::Ctx},
  core::Signal,
  node::Element,
};

use crate::support::run_pass;

/// The signal the rows read, compared by identity: the owner is given the same one on every pass.
#[derive(Clone, Debug, lurq::DevtoolsInspectable)]
struct Value(Signal<i32>);

impl PartialEq for Value {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

/// Lists three rows with `for_each`; each row reads `value` in its closure. The owner itself reads nothing.
struct Rows;

impl Component for Rows {
  type Props = Value;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let value = ctx.props::<Value>().0.clone();
    let rows = ctx.for_each(
      [1, 2, 3],
      |row| *row,
      move |_ctx, row| lurq::components::Text::new(&format!("row {row}: {}", value.get())).into(),
    );
    lurq::components::Column::new().with_children(rows)
  }
}

fn row_texts(tree: &Tree) -> Vec<Option<String>> {
  tree
    .root()
    .unwrap()
    .children()
    .iter()
    .map(|row| row.text_content().map(str::to_owned))
    .collect()
}

#[test]
fn a_for_each_row_that_reads_a_signal_shows_its_new_value() {
  let value = Signal::new(0);
  let mut tree = Tree::new();
  tree.mount_root::<Rows>(&mut lurq::app::App::new(), Value(value.clone()));
  assert_eq!(
    row_texts(&tree),
    vec![
      Some("row 1: 0".to_owned()),
      Some("row 2: 0".to_owned()),
      Some("row 3: 0".to_owned())
    ]
  );

  value.set(7);
  run_pass(&mut tree);

  assert_eq!(
    row_texts(&tree),
    vec![
      Some("row 1: 7".to_owned()),
      Some("row 2: 7".to_owned()),
      Some("row 3: 7".to_owned())
    ]
  );
}

/// What the test shares with a component: how many times it rendered.
#[derive(Clone, Debug, lurq::DevtoolsInspectable)]
struct Renders(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl PartialEq for Renders {
  fn eq(&self, other: &Self) -> bool {
    std::sync::Arc::ptr_eq(&self.0, &other.0)
  }
}

/// Counts its renders; its rows read `value`, and it does not.
struct CountedRows;

impl Component for CountedRows {
  type Props = (Value, Renders);

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let (value, renders) = ctx.props::<(Value, Renders)>().clone();
    renders.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let value = value.0;
    let rows = ctx.for_each(
      [1, 2, 3],
      |row| *row,
      move |_ctx, row| lurq::components::Text::new(&format!("row {row}: {}", value.get())).into(),
    );
    lurq::components::Column::new().with_children(rows)
  }
}

#[test]
fn a_write_read_by_the_rows_alone_renders_their_owner_once() {
  let value = Signal::new(0);
  let renders = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
  let mut tree = Tree::new();
  tree.mount_root::<CountedRows>(
    &mut lurq::app::App::new(),
    (Value(value.clone()), Renders(renders.clone())),
  );
  assert_eq!(renders.load(std::sync::atomic::Ordering::Relaxed), 1);

  value.set(1);
  run_pass(&mut tree);
  assert_eq!(renders.load(std::sync::atomic::Ordering::Relaxed), 2);

  // Nothing written: nothing renders.
  run_pass(&mut tree);
  assert_eq!(renders.load(std::sync::atomic::Ordering::Relaxed), 2);
}

/// Groups of rows, each a `for_each` inside a `for_each` item; only the inner rows read `value`.
struct Groups;

impl Component for Groups {
  type Props = Value;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let value = ctx.props::<Value>().0.clone();
    let groups = ctx.for_each(
      ["a", "b"],
      |group| *group,
      move |ctx, group| {
        let value = value.clone();
        let rows = ctx.for_each(
          [1, 2],
          |row| *row,
          move |_ctx, row| lurq::components::Text::new(&format!("{group}{row}: {}", value.get())).into(),
        );
        lurq::components::Column::new().with_children(rows).into()
      },
    );
    lurq::components::Column::new().with_children(groups)
  }
}

fn group_texts(tree: &Tree) -> Vec<Option<String>> {
  tree
    .root()
    .unwrap()
    .children()
    .iter()
    .flat_map(|group| group.children().iter().map(|row| row.text_content().map(str::to_owned)))
    .collect()
}

#[test]
fn a_row_of_a_list_inside_a_list_item_shows_its_new_value() {
  let value = Signal::new(0);
  let mut tree = Tree::new();
  tree.mount_root::<Groups>(&mut lurq::app::App::new(), Value(value.clone()));
  assert_eq!(
    group_texts(&tree),
    ["a1: 0", "a2: 0", "b1: 0", "b2: 0"]
      .map(|text| Some(text.to_owned()))
      .to_vec()
  );

  value.set(3);
  run_pass(&mut tree);

  assert_eq!(
    group_texts(&tree),
    ["a1: 3", "a2: 3", "b1: 3", "b2: 3"]
      .map(|text| Some(text.to_owned()))
      .to_vec()
  );
}
