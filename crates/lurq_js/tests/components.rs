#![cfg(feature = "compiler")]
//! Stage 3 of design/js-bindings.md: components in both forms, `ctx`'s state on lurq's signals, components inside
//! components, and what Rust gives a JS component.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Column, Text},
  core::Signal,
  dynamic::DynValue,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, Prop, Runtime};

type Lines = Arc<Mutex<Vec<String>>>;

fn runtime(source: &str, lines: &Lines) -> Runtime {
  let seen = lines.clone();
  Runtime::new()
    .module("screen.tsx", source)
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
}

/// A Rust root that places what the test's function builds.
struct Root;

impl Component for Root {
  type Props = fn(&mut Ctx) -> Element;

  fn create(_ctx: &mut Ctx) -> Self {
    Root
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    (*ctx.props::<fn(&mut Ctx) -> Element>())(ctx)
  }
}

fn screen(_ctx: &mut Ctx) -> Element {
  Column::new().child(Js::new("screen.tsx", "Screen")).into()
}

fn show(source: &str) -> (App, Tree, Lines) {
  show_with(source, screen)
}

fn show_with(source: &str, root: fn(&mut Ctx) -> Element) -> (App, Tree, Lines) {
  let lines = Lines::default();
  let mut app = App::new();
  runtime(source, &lines).install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, root);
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

fn take(lines: &Lines) -> Vec<String> {
  std::mem::take(&mut *lines.lock().unwrap())
}

#[test]
fn a_closure_form_component_keeps_its_signals_between_renders() {
  let (mut app, mut tree, _) = show(
    r##"
      import { Column, Text, Rect } from "lurq"
      export function Screen(ctx, props) {
        const count = ctx.signal(0)
        const name = ctx.signal("Ada")
        const on = ctx.signal(false)
        const list = ctx.signal(["a"])
        return () => (
          <Column>
            <Text>{count.get()} {name.get()} {String(on.get())} {list.get().join(",")}</Text>
            <Rect id="plus" width={20} height={20} onClick={() => {
              count.update((n) => n + 1)
              name.set("Grace")
              on.set(!on.getUntracked())
              list.update((items) => { items.push("b") })
            }} />
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["0 Ada false a"]);
  click(&mut app, &mut tree, "plus");
  assert_eq!(texts(&tree), ["1 Grace true a,b"]);
  click(&mut app, &mut tree, "plus");
  assert_eq!(texts(&tree), ["2 Grace false a,b,b"]);
}

#[test]
fn a_signal_of_a_number_takes_numbers() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { Rect } from "lurq"
      export function Screen(ctx) {
        const count = ctx.signal(0)
        return () => <Rect id="wrong" width={20} height={20} onClick={() => {
          try { count.set("one") } catch (error) { console.log(error.message) }
        }} />
      }
    "##,
  );
  click(&mut app, &mut tree, "wrong");
  assert_eq!(take(&lines), ["a signal of a number is set to a number"]);
}

#[test]
fn an_object_form_component_has_its_state_props_and_lifecycle() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { component, Column, Row, Text, Rect } from "lurq"
      const Stepper = component({
        name: "Stepper",
        create: (ctx) => ({ value: ctx.signal(ctx.props.start) }),
        render: ({ value }, ctx) => (
          <Row>
            <Text>{ctx.props.label}: {value.get()}</Text>
            <Rect id="step" width={20} height={20} onClick={() => value.update((n) => n + ctx.props.step)} />
          </Row>
        ),
        onMounted: ({ value }) => console.log(`mounted at ${value.getUntracked()}`),
        onUnmounted: ({ value }) => console.log(`unmounted at ${value.getUntracked()}`),
      })
      export function Screen(ctx) {
        const shown = ctx.signal(true)
        return () => (
          <Column>
            {shown.get() && <Stepper start={5} step={2} label="Steps" />}
            <Rect id="hide" width={20} height={20} onClick={() => shown.set(false)} />
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["Steps: 5"]);
  click(&mut app, &mut tree, "step");
  assert_eq!(texts(&tree), ["Steps: 7"]);
  click(&mut app, &mut tree, "hide");
  assert_eq!(texts(&tree), Vec::<String>::new());
  assert_eq!(take(&lines), ["mounted at 5", "unmounted at 7"]);
}

#[test]
fn memo_effect_and_watch_follow_the_signals_they_read() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { Column, Text, Rect } from "lurq"
      export function Screen(ctx) {
        const count = ctx.signal(1)
        let computed = 0
        const double = ctx.memo(() => { computed += 1; return count.get() * 2 })
        ctx.onEffect(() => {
          const seen = count.get()
          console.log(`effect ${seen}`)
          return () => console.log(`cleanup ${seen}`)
        })
        ctx.watch(count, (value) => console.log(`watch ${value}`))
        return () => (
          <Column>
            <Text>{double.get()} computed {computed}</Text>
            <Rect id="plus" width={20} height={20} onClick={() => count.update((n) => n + 1)} />
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["2 computed 1"]);
  assert_eq!(take(&lines), ["effect 1"]);
  click(&mut app, &mut tree, "plus");
  assert_eq!(texts(&tree), ["4 computed 2"]);
  let mut seen = take(&lines);
  seen.sort();
  assert_eq!(seen, ["cleanup 1", "effect 2", "watch 2"]);
}

#[test]
fn a_state_method_in_a_render_throws_and_says_so() {
  let (_app, tree, _) = show(
    r##"
      export function Screen(ctx) {
        return () => { ctx.signal(1); return "never" }
      }
    "##,
  );
  let drawn = texts(&tree);
  assert_eq!(drawn[0], "screen.tsx \u{203a} Screen");
  assert_eq!(drawn[1], "ctx.signal is called in create, not in a render", "{drawn:?}");
}

#[test]
fn a_child_renders_again_only_when_its_props_change() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { Column, Text, Rect } from "lurq"
      function Label(ctx) {
        return (props) => {
          console.log(`render ${props.text}`)
          return <Text>{props.text}</Text>
        }
      }
      export function Screen(ctx) {
        const count = ctx.signal(0)
        const other = ctx.signal(0)
        return () => (
          <Column>
            <Label text={`count ${count.get()}`} />
            <Label text="fixed" />
            <Text>{other.get()}</Text>
            <Rect id="count" width={20} height={20} onClick={() => count.update((n) => n + 1)} />
            <Rect id="other" width={20} height={20} onClick={() => other.update((n) => n + 1)} />
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["count 0", "fixed", "0"]);
  assert_eq!(take(&lines), ["render count 0", "render fixed"]);
  click(&mut app, &mut tree, "other");
  assert_eq!(texts(&tree), ["count 0", "fixed", "1"]);
  assert_eq!(
    take(&lines),
    Vec::<String>::new(),
    "equal props: neither label rendered again"
  );
  click(&mut app, &mut tree, "count");
  assert_eq!(texts(&tree), ["count 1", "fixed", "1"]);
  assert_eq!(take(&lines), ["render count 1"]);
}

#[test]
fn keyed_children_keep_their_state_when_they_reorder() {
  let (mut app, mut tree, _) = show(
    r##"
      import { Column, Text, Rect } from "lurq"
      function Item(ctx, props) {
        const clicks = ctx.signal(0)
        return (props) => (
          <Column>
            <Text>{props.name} {clicks.get()}</Text>
            <Rect id={`bump-${props.name}`} width={20} height={10} onClick={() => clicks.update((n) => n + 1)} />
          </Column>
        )
      }
      export function Screen(ctx) {
        const order = ctx.signal(["a", "b"])
        return () => (
          <Column>
            {order.get().map((name) => <Item key={name} name={name} />)}
            <Rect id="flip" width={20} height={10} onClick={() => order.set([...order.getUntracked()].reverse())} />
          </Column>
        )
      }
    "##,
  );
  click(&mut app, &mut tree, "bump-a");
  assert_eq!(texts(&tree), ["a 1", "b 0"]);
  click(&mut app, &mut tree, "flip");
  assert_eq!(texts(&tree), ["b 0", "a 1"]);
}

#[test]
fn a_component_places_the_children_it_is_given() {
  let (_app, tree, _) = show(
    r##"
      import { Column, Text } from "lurq"
      const Card = (ctx, props) => <Column padding={8}><Text>{props.title}</Text>{props.children}</Column>
      export function Screen() {
        return <Card title="Card"><Text>inside</Text><Text>and more</Text></Card>
      }
    "##,
  );
  assert_eq!(texts(&tree), ["Card", "inside", "and more"]);
}

#[test]
fn a_context_reaches_the_components_below_its_provider() {
  let (_app, tree, _) = show(
    r##"
      import { createContext, Column, Text } from "lurq"
      const Theme = createContext("light")
      const Unit = createContext("px")
      function Leaf(ctx) {
        const theme = ctx.useContext(Theme)
        const unit = ctx.useContext(Unit)
        return () => <Text>{theme} {unit}</Text>
      }
      const Middle = () => <Leaf />
      function Provider(ctx) {
        ctx.provide(Theme, "dark")
        return () => <Middle />
      }
      export function Screen() {
        return <Column><Provider /><Leaf /></Column>
      }
    "##,
  );
  assert_eq!(texts(&tree), ["dark px", "light px"]);
}

fn from_rust(_ctx: &mut Ctx) -> Element {
  Column::new()
    .child(
      Js::new("screen.tsx", "Screen")
        .prop("count", 3)
        .prop("name", "Ada")
        .prop("tags", vec!["a", "b"])
        .prop("point", Prop::Map(vec![("x".into(), 1.into()), ("y".into(), 2.into())])),
    )
    .into()
}

#[test]
fn rust_gives_values_lists_and_objects() {
  let (_app, tree, _) = show_with(
    r##"
      import { Text } from "lurq"
      export const Screen = (ctx, props) =>
        <Text>{props.count} {props.name} {props.tags.join("+")} {props.point.x},{props.point.y}</Text>
    "##,
    from_rust,
  );
  assert_eq!(texts(&tree), ["3 Ada a+b 1,2"]);
}

/// A Rust component that shares a signal with the JS component it places.
struct Shared {
  name: Signal<String>,
}

static SAVED: Mutex<Vec<String>> = Mutex::new(Vec::new());

impl Component for Shared {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Shared {
      name: ctx.signal(String::from("Ada")),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .child(Text::new(&format!("Rust sees {}", self.name.get())))
      .child(
        Js::new("screen.tsx", "Screen")
          .signal("name", self.name.clone())
          .on("saved", |note| SAVED.lock().unwrap().push(format!("{note:?}"))),
      )
  }
}

#[test]
fn rust_and_js_share_a_signal_and_js_calls_rust() {
  let lines = Lines::default();
  let mut app = App::new();
  runtime(
    r##"
      import { Column, Text, Rect } from "lurq"
      export function Screen(ctx, props) {
        return (props) => (
          <Column>
            <Text>JS sees {props.name.get()}</Text>
            <Rect id="rename" width={20} height={20} onClick={() => props.name.set("Grace")} />
            <Rect id="save" width={20} height={20} onClick={() => props.saved({ noteTitle: props.name.get(), lines: 2 })} />
          </Column>
        )
      }
    "##,
    &lines,
  )
  .install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Shared>(&mut app, ());
  tree.pass_headless(&mut app);
  assert_eq!(texts(&tree), ["Rust sees Ada", "JS sees Ada"]);

  click(&mut app, &mut tree, "rename");
  assert_eq!(texts(&tree), ["Rust sees Grace", "JS sees Grace"]);

  click(&mut app, &mut tree, "save");
  assert_eq!(
    *SAVED.lock().unwrap(),
    [format!(
      "{:?}",
      DynValue::map([
        ("note_title", DynValue::string("Grace")),
        ("lines", DynValue::Number(2.0)),
      ])
    )]
  );
}

#[derive(Clone)]
struct Theme(&'static str);

struct Themed;

impl Component for Themed {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    ctx.provide(Theme("dark"));
    Themed
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Js::new("screen.tsx", "Screen")
  }
}

#[test]
fn js_reads_a_context_the_rust_app_provides() {
  let lines = Lines::default();
  let mut app = App::new();
  runtime(
    r##"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const theme = ctx.useContext("theme")
        return () => <Text>{theme}</Text>
      }
    "##,
    &lines,
  )
  .context::<Theme>("theme", |theme| theme.0.into())
  .install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Themed>(&mut app, ());
  tree.pass_headless(&mut app);
  assert_eq!(texts(&tree), ["dark"]);
}

#[test]
fn every_handle_is_freed_when_nested_components_unmount() {
  let (mut app, mut tree, _) = show(
    r##"
      import { Column, Text, Rect } from "lurq"
      function Item(ctx, props) {
        const n = ctx.signal({ deep: [1, 2] })
        const twice = ctx.memo(() => n.get().deep.length * 2)
        ctx.onEffect(() => { n.get() })
        return (props) => <Text>{props.name} {twice.get()}</Text>
      }
      export function Screen(ctx) {
        const shown = ctx.signal(true)
        return () => (
          <Column>
            {shown.get() && ["a", "b", "c"].map((name) => <Item key={name} name={name} />)}
            <Rect id="hide" width={20} height={20} onClick={() => shown.set(false)} />
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["a 4", "b 4", "c 4"]);
  let mounted = lurq_js::live_handles();
  click(&mut app, &mut tree, "hide");
  assert!(texts(&tree).is_empty());
  let after = lurq_js::live_handles();
  assert!(after < mounted, "{after} of {mounted}");
  tree.set_root(Text::new("gone"));
  tree.pass_headless(&mut app);
  assert_eq!(lurq_js::live_handles(), 0);
}

#[test]
fn a_js_component_is_named_in_the_tree_by_its_js_name() {
  fn tags(element: lurq::node::ElementRef<'_>, into: &mut Vec<String>) {
    into.push(element.tag_name().to_owned());
    for child in element.children() {
      tags(child, into);
    }
  }
  let mut app = lurq::app::App::new();
  lurq_js::Runtime::new()
    .module(
      "screen.tsx",
      r#"
        import { Column, Text, component } from "lurq"
        function Greeting() { return <Text>hi</Text> }
        const Counter = component({ name: "Counter", render() { return <Text>0</Text> } })
        export function Screen() { return <Column><Greeting /><Counter /></Column> }
      "#,
    )
    .install(&mut app);
  let mut tree = lurq::app::Tree::new();
  tree.mount_root::<NamedRoot>(&mut app, ());
  tree.pass_headless(&mut app);
  let mut found = Vec::new();
  tags(tree.root().expect("a root"), &mut found);
  for name in ["Screen", "Greeting", "Counter"] {
    assert!(found.iter().any(|tag| tag == name), "{name} in {found:?}");
  }
  assert!(!found.iter().any(|tag| tag == "JsComponent"), "{found:?}");
}

struct NamedRoot;

impl lurq::app::component::Component for NamedRoot {
  type Props = ();

  fn create(_ctx: &mut lurq::app::ctx::Ctx) -> Self {
    NamedRoot
  }

  fn render(&self, _ctx: &mut lurq::app::ctx::Ctx) -> impl Into<lurq::node::Element> {
    lurq::components::Column::new().child(lurq_js::Js::new("screen.tsx", "Screen"))
  }
}
