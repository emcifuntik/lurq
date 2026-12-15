#![cfg(feature = "compiler")]
//! Stage 5 of design/js-bindings.md, §3.8: what a JS component throws is drawn in its place, at the lines of the
//! `.tsx`, and an `ErrorBoundary` draws what it is given instead.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Column, Text},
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
    Column::new()
      .child(Js::new("screen.tsx", "Screen"))
      .child(Text::new("Rust goes on"))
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
  tree.mount_root::<Root>(&mut app, ());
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

#[test]
fn a_throwing_render_draws_the_error_box_at_the_lines_of_the_tsx() {
  // The throw is on line 7 of the source, after a type and JSX the compiler takes away or rewrites.
  let (_app, tree, _) = show(
    r#"import { Text } from "lurq"
type Props = { name: string }
export function Screen(ctx: unknown, props: Props) {
  const greeting = <Text>Hello</Text>
  const parts: string[] = []
  if (parts.length === 0)
      throw new RangeError("no parts")
  return greeting
}
"#,
  );
  let texts = texts(&tree);
  assert_eq!(texts[0], "screen.tsx \u{203a} Screen");
  assert_eq!(texts[1], "RangeError: no parts");
  assert!(
    texts[2].contains("screen.tsx:7:"),
    "the stack is at the source's line: {texts:?}"
  );
  assert_eq!(texts.last().map(String::as_str), Some("Rust goes on"));
}

#[test]
fn an_error_boundary_draws_its_fallback_and_tries_again_on_reset() {
  let (mut app, mut tree, _) = show(
    r#"
      import { Column, ErrorBoundary, Text } from "lurq"
      let broken = true
      function Fragile() {
        if (broken) throw new Error("not yet")
        return <Text>works now</Text>
      }
      export function Screen() {
        return (
          <Column>
            <ErrorBoundary
              fallback={(error, reset) => (
                <Text id="retry" onClick={() => { broken = false; reset() }}>
                  {`${error.component}: ${error.message}`}
                </Text>
              )}
            >
              <Fragile />
            </ErrorBoundary>
            <Text>beside it</Text>
          </Column>
        )
      }
    "#,
  );
  tree.pass_headless(&mut app);
  assert_eq!(texts(&tree), ["<Fragile>: not yet", "beside it", "Rust goes on"]);
  click(&mut app, &mut tree, "retry");
  assert_eq!(texts(&tree), ["works now", "beside it", "Rust goes on"]);
}

#[test]
fn an_error_boundary_catches_what_a_create_throws_and_takes_an_element() {
  let (mut app, mut tree, _) = show(
    r#"
      import { ErrorBoundary, Text, component } from "lurq"
      const Broken = component({
        create() { throw new TypeError("no state") },
        render() { return <Text>never</Text> },
      })
      export function Screen() {
        return <ErrorBoundary fallback={<Text>it broke</Text>}><Broken /></ErrorBoundary>
      }
    "#,
  );
  tree.pass_headless(&mut app);
  assert_eq!(texts(&tree), ["it broke", "Rust goes on"]);
}

#[test]
fn a_handler_that_throws_is_shown_in_its_components_place_and_the_app_goes_on() {
  let (mut app, mut tree, lines) = show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const clicks = ctx.signal(0)
        const click = () => {
          clicks.update((n) => n + 1)
          if (clicks.getUntracked() === 2) throw new Error("second click")
          console.log("first click")
        }
        return () => <Text id="go" onClick={click}>{`clicks ${clicks.get()}`}</Text>
      }
    "#,
  );
  click(&mut app, &mut tree, "go");
  assert_eq!(texts(&tree), ["clicks 1", "Rust goes on"]);
  click(&mut app, &mut tree, "go");
  assert_eq!(*lines.lock().unwrap(), ["first click"]);
  // In a development build, as what a render throws; in a release build it is only logged.
  let texts = texts(&tree);
  assert_eq!(texts[0], "screen.tsx \u{203a} Screen");
  assert_eq!(texts[1], "second click");
  assert!(texts[2].contains("screen.tsx:"), "the stack: {texts:?}");
  assert_eq!(texts.last().map(String::as_str), Some("Rust goes on"));
}

#[test]
fn an_error_boundary_catches_what_a_handler_and_a_timer_below_it_throw() {
  let (mut app, mut tree, _) = show(
    r#"
      import { Column, ErrorBoundary, Text } from "lurq"
      let armed = true
      function Fragile() {
        const fail = () => { if (armed) throw new Error("from a handler") }
        return <Text id="fail" onClick={fail}>fragile</Text>
      }
      function Late() {
        return <Text id="late" onClick={() => setTimeout(() => { throw new Error("from a timer") }, 0)}>late</Text>
      }
      export function Screen() {
        return (
          <Column>
            <ErrorBoundary
              fallback={(error, reset) => (
                <Text id="retry" onClick={() => { armed = false; reset() }}>
                  {`${error.component}: ${error.message}`}
                </Text>
              )}
            >
              <Fragile />
              <Late />
            </ErrorBoundary>
          </Column>
        )
      }
    "#,
  );
  click(&mut app, &mut tree, "fail");
  assert_eq!(texts(&tree), ["<Fragile>: from a handler", "Rust goes on"]);
  click(&mut app, &mut tree, "retry");
  assert_eq!(texts(&tree), ["fragile", "late", "Rust goes on"]);
  click(&mut app, &mut tree, "late");
  tree.tick_timers();
  tree.pass_headless(&mut app);
  assert_eq!(
    texts(&tree),
    ["<Late>: from a timer", "Rust goes on"],
    "a timer set by a handler belongs to the handler's component"
  );
}
