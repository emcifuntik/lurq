#![cfg(feature = "compiler")]
//! Stage 7 of design/js-bindings.md: every component of `lurq::ui` built from JSX by name, its props generated from
//! its own setters (`#[lurq_macros::dynamic_component]`).

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::Column,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, Runtime};

type Lines = Arc<Mutex<Vec<String>>>;

struct Root;

impl Component for Root {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Root
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new().child(Js::new("screen.tsx", "Screen"))
  }
}

fn show(source: &str) -> (App, Tree, Lines) {
  let lines = Lines::default();
  let seen = lines.clone();
  let mut app = App::new();
  Runtime::new()
    .module("screen.tsx", source)
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
    .install(&mut app);
  let mut tree = Tree::new();
  // A window's room: what a table's rows are laid in.
  tree.set_layout_constraints_override(Some(lurq::layout::Constraints::loose(lurq::layout::Size::new(
    800.0, 600.0,
  ))));
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  (app, tree, lines)
}

fn texts(tree: &Tree) -> Vec<String> {
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Text { text, .. } => Some(text),
      _ => None,
    })
    .collect()
}

fn no_error_box(texts: &[String]) {
  assert!(
    !texts
      .iter()
      .any(|text| text.contains('\u{203a}') || text.contains(" expected ")),
    "{texts:?}"
  );
}

fn click(app: &mut App, tree: &mut Tree, id: &str) {
  let bounds = tree
    .get_element_by_id_mut(id)
    .and_then(|element| element.bounds())
    .expect(id);
  let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  tree.pass_headless(app);
}

#[test]
fn the_design_systems_components_take_their_own_props_from_jsx() {
  let (_app, tree, _) = show(
    r##"
      import { Alert, Badge, Breadcrumb, Column, Tag, Text } from "lurq"
      export function Screen() {
        return (
          <Column>
            <Badge variant="success" max={99}>new</Badge>
            <Alert title="Saved" description="Your note is kept." variant="success" />
            <Breadcrumb steps={["Home", { label: "Docs" }, "Bindings"]} />
            <Tag style={["root", { background: "#fde68a", radius: 4 }]}>styled</Tag>
          </Column>
        )
      }
    "##,
  );
  let texts = texts(&tree);
  no_error_box(&texts);
  for text in [
    "new",
    "Saved",
    "Your note is kept.",
    "Home",
    "Docs",
    "Bindings",
    "styled",
  ] {
    assert!(texts.iter().any(|written| written == text), "{text} in {texts:?}");
  }
}

#[test]
fn a_components_callback_a_prop_element_and_a_mirrored_signal() {
  let (mut app, mut tree, lines) = show(
    r#"
      import { Carousel, Column, Text, Toggle } from "lurq"
      export function Screen(ctx) {
        const slide = ctx.signal(1)
        return () => (
          <Column>
            <Toggle id="bold" leading={<Text>B</Text>} onChange={(on) => console.log(`bold ${on}`)}>Bold</Toggle>
            <Carousel slides={[<Text>first</Text>, <Text>second</Text>]} index={slide} />
            <Text>{`slide ${slide.get()}`}</Text>
          </Column>
        )
      }
    "#,
  );
  let texts = texts(&tree);
  no_error_box(&texts);
  assert!(
    texts.contains(&"B".to_owned()),
    "the leading element is drawn: {texts:?}"
  );
  assert!(texts.contains(&"slide 1".to_owned()));
  click(&mut app, &mut tree, "bold");
  assert_eq!(*lines.lock().unwrap(), ["bold true"], "the toggle told JS its value");
}

#[test]
fn a_prop_the_component_has_not_is_named_with_it() {
  let (_app, tree, _) = show(
    r#"
      import { Badge } from "lurq"
      export function Screen() { return <Badge colour="red">x</Badge> }
    "#,
  );
  let texts = texts(&tree);
  assert!(
    texts.iter().any(|text| text.contains("colour")),
    "the error box names the prop: {texts:?}"
  );
}

#[test]
fn a_generic_component_takes_keys_and_a_signal_of_one() {
  let (mut app, mut tree, _) = show(
    r#"
      import { Column, Tabs, Text } from "lurq"
      export function Screen(ctx) {
        const tab = ctx.signal("b")
        return () => (
          <Column>
            <Tabs value={tab} tabs={[{ value: "a", label: "Alpha", id: "tab-a" }, { value: "b", label: "Beta" }]} />
            <Text>{`tab ${tab.get()}`}</Text>
          </Column>
        )
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(
    shown.contains(&"Alpha".to_owned()) && shown.contains(&"tab b".to_owned()),
    "{shown:?}"
  );
  click(&mut app, &mut tree, "tab-a");
  tree.pass_headless(&mut app);
  assert!(
    texts(&tree).contains(&"tab a".to_owned()),
    "the tabs set JS's signal: {:?}",
    texts(&tree)
  );
}

#[test]
fn a_list_of_keys_a_nothing_and_a_date_bind_as_signals_of_data() {
  let (_app, tree, _) = show(
    r#"
      import { Column, DateFieldOptional, ListboxMultiple, Text, TimePicker } from "lurq"
      export function Screen(ctx) {
        const picked = ctx.signal(["pear"])
        const day = ctx.signal(null)
        return () => (
          <Column>
            <ListboxMultiple values={picked} options={[{ value: "pear", label: "Pear" }, { value: 7, label: "Seven" }]} label="Fruit" />
            <DateFieldOptional value={day} />
            <TimePicker value="09:30" label="Time" />
            <Text>{`picked ${picked.get().join(",")}`}</Text>
          </Column>
        )
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(
    shown.contains(&"Pear".to_owned()) && shown.contains(&"Seven".to_owned()),
    "{shown:?}"
  );
  assert!(shown.contains(&"picked pear".to_owned()), "{shown:?}");
}

#[test]
fn a_table_of_js_rows_draws_its_columns_by_their_functions() {
  let (mut app, mut tree, _) = show(
    r#"
      import { Table, Text } from "lurq"
      export function Screen() {
        return (
          <Table
            label="Fruit"
            columns={[
              { id: "name", title: "Name", text: (row) => row.name },
              { id: "n", title: "Count", cell: (row) => <Text>{`#${row.n}`}</Text>, sortKey: (row) => row.n },
            ]}
            rows={[{ name: "pear", n: 2 }, { name: "fig", n: 5 }]}
          />
        )
      }
    "#,
  );
  for _ in 0..3 {
    tree.pass_headless(&mut app);
  }
  let shown = texts(&tree);
  no_error_box(&shown);
  for text in ["Name", "Count", "pear", "fig", "#2", "#5"] {
    assert!(shown.iter().any(|written| written == text), "{text} in {shown:?}");
  }
}

#[test]
fn a_scroll_state_js_holds_is_followed_by_a_back_to_top_button() {
  let (_app, tree, _) = show(
    r#"
      import { BackToTop, Column, ScrollArea, Text } from "lurq"
      export function Screen(ctx) {
        const scroll = ctx.scrollState()
        return () => (
          <Column>
            <ScrollArea scrollState={scroll} height={100}>
              <Column>{Array.from({ length: 40 }, (_, row) => <Text>{`row ${row}`}</Text>)}</Column>
            </ScrollArea>
            <BackToTop scroll={scroll} />
          </Column>
        )
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(shown.contains(&"row 0".to_owned()), "{shown:?}");
}

#[test]
fn a_virtualized_list_mounts_the_rows_in_view() {
  let (_app, tree, _) = show(
    r#"
      import { Column, Text, VirtualizedList } from "lurq"
      function Row(ctx, props) {
        return () => <Text>{`row ${props.item.n} at ${props.index}`}</Text>
      }
      export function Screen() {
        const items = Array.from({ length: 1000 }, (_, n) => ({ n }))
        return <VirtualizedList items={items} item={Row} keyOf={(item) => item.n} height={200} />
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(shown.contains(&"row 0 at 0".to_owned()), "{shown:?}");
  assert!(
    !shown.iter().any(|text| text == "row 999 at 999"),
    "only the rows in view: {} drawn",
    shown.len()
  );
}

#[cfg(feature = "svg")]
#[test]
fn a_canvas_is_drawn_by_its_paint_function() {
  let (_app, tree, lines) = show(
    r##"
      import { Canvas } from "lurq"
      export function Screen() {
        return (
          <Canvas
            width={120}
            height={80}
            paint={(c) => {
              c.fillStyle = "#ff6600"
              c.fillRect(0, 0, 60, 40)
              c.beginPath()
              c.arc(90, 40, 20, 0, Math.PI * 2)
              c.lineWidth = 3
              c.strokeStyle = "#222"
              c.stroke()
              c.font = "bold 14px sans-serif"
              const { width, height } = c.size()
              console.log(`painted ${width}x${height} ${c.fillStyle} ${c.font} ${c.measureText("lurq").width > 0}`)
            }}
          />
        )
      }
    "##,
  );
  no_error_box(&texts(&tree));
  let lines = lines.lock().unwrap();
  assert!(
    lines
      .iter()
      .any(|line| line == "painted 120x80 #ff6600 bold 14px sans-serif true"),
    "{lines:?}"
  );
}

#[test]
fn an_offstage_component_keeps_its_state_while_hidden() {
  let (mut app, mut tree, _) = show(
    r#"
      import { Button, Column, Offstage, Text } from "lurq"
      function Counter(ctx) {
        const count = ctx.signal(0)
        return () => <Button id="more" onClick={() => count.update((n) => n + 1)}>{`count ${count.get()}`}</Button>
      }
      export function Screen(ctx) {
        const shown = ctx.signal(true)
        return () => (
          <Column>
            <Button id="toggle" onClick={() => shown.update((on) => !on)}>toggle</Button>
            <Offstage component={Counter} active={shown.get()} />
          </Column>
        )
      }
    "#,
  );
  click(&mut app, &mut tree, "more");
  click(&mut app, &mut tree, "more");
  assert!(texts(&tree).contains(&"count 2".to_owned()), "{:?}", texts(&tree));
  click(&mut app, &mut tree, "toggle");
  assert!(
    !texts(&tree).contains(&"count 2".to_owned()),
    "hidden: {:?}",
    texts(&tree)
  );
  click(&mut app, &mut tree, "toggle");
  assert!(
    texts(&tree).contains(&"count 2".to_owned()),
    "back as it was: {:?}",
    texts(&tree)
  );
}

#[test]
fn a_link_preview_shows_what_a_js_fetcher_tells_of_the_page() {
  let (mut app, mut tree, _) = show(
    r#"
      import { LinkPreview } from "lurq"
      export function Screen(ctx) {
        const fetcher = ctx.linkFetcher(async (url) => ({ title: `Title of ${url}`, description: "What it says" }))
        return () => <LinkPreview url="https://example.com/a" sharedFetcher={fetcher} />
      }
    "#,
  );
  let mut shown = texts(&tree);
  for _ in 0..40 {
    if shown.iter().any(|text| text == "Title of https://example.com/a") {
      break;
    }
    std::thread::sleep(std::time::Duration::from_millis(10));
    tree.tick_timers();
    tree.tick_futures();
    tree.pass_headless(&mut app);
    shown = texts(&tree);
  }
  no_error_box(&shown);
  assert!(
    shown.iter().any(|text| text == "Title of https://example.com/a"),
    "{shown:?}"
  );
}

#[test]
fn a_code_block_is_colored_by_a_js_tokenizer() {
  let (_app, tree, lines) = show(
    r#"
      import { CodeBlock } from "lurq"
      export function Screen(ctx) {
        const tokenizer = ctx.tokenizer((code) => {
          console.log(`tokens of ${code}`)
          const at = code.indexOf("let")
          return at < 0 ? [] : [{ start: at, end: at + 3, kind: "keyword" }]
        })
        return () => <CodeBlock code="let x = 1" tokenizer={tokenizer} />
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(
    lines.lock().unwrap().iter().any(|line| line == "tokens of let x = 1"),
    "{:?}",
    lines.lock().unwrap()
  );
}

#[test]
fn a_pagination_takes_a_select_of_its_page_size() {
  let (_app, tree, _) = show(
    r#"
      import { Pagination } from "lurq"
      export function Screen(ctx) {
        const size = ctx.signal(20)
        return () => (
          <Pagination
            page={1}
            pages={10}
            pageSize={["Rows", { value: size, options: [{ value: 10, label: "10" }, { value: 20, label: "20" }] }]}
          />
        )
      }
    "#,
  );
  let shown = texts(&tree);
  no_error_box(&shown);
  assert!(shown.contains(&"Rows".to_owned()), "{shown:?}");
}
