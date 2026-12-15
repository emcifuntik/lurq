#![cfg(feature = "compiler")]
//! Stage 2 of design/js-bindings.md: JSX builds lurq's intrinsics through its dynamic builder API, with their
//! properties in camel case and handlers in JS.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::Column,
  layout::quad::QuadContent,
  node::{Element, color::Color},
};
use lurq_js::{Js, Runtime};

struct Screen;

impl Component for Screen {
  type Props = Js;

  fn create(_ctx: &mut Ctx) -> Self {
    Screen
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    Column::new().child(ctx.props::<Js>().clone())
  }
}

type Lines = Arc<Mutex<Vec<String>>>;

fn show(source: &str) -> (App, Tree, Lines) {
  let lines = Lines::default();
  let seen = lines.clone();
  let mut app = App::new();
  Runtime::new()
    .module("screen.tsx", source)
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
    .install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Screen>(&mut app, Js::new("screen.tsx", "Screen"));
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

fn fills(tree: &Tree) -> Vec<(f32, f32, f32, f32, Color)> {
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Rect { color, .. } => Some((quad.x, quad.y, quad.width, quad.height, color)),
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
fn jsx_builds_intrinsics_with_their_properties() {
  let (_app, mut tree, _) = show(
    r##"
      import { Column, Row, Text, Rect, Spacer } from "lurq"
      export function Screen() {
        return (
          <Column id="panel" spacing={10} padding={[8, 16]} background="#336699" width={240} cornerRadius={6}>
            <Text variant="title">Title</Text>
            <Row justify="spaceBetween" alignItems="center">
              <Text>left</Text>
              <Spacer flex={1} />
              <Rect width={20} height={10} background="#ff0000" />
            </Row>
          </Column>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["Title", "left"]);
  let fills = fills(&tree);
  assert!(
    fills
      .iter()
      .any(|fill| fill.0 == 0.0 && fill.2 == 240.0 && fill.4 == Color::from_hex("#336699")),
    "{fills:?}"
  );
  let red = fills
    .iter()
    .find(|fill| fill.4 == Color::from_hex("#ff0000"))
    .expect("the rect");
  assert_eq!(
    (red.0 + red.2, red.2, red.3),
    (240.0 - 16.0, 20.0, 10.0),
    "the spacer pushed it to the right edge"
  );
  assert!(tree.get_element_by_id("panel").is_some());
}

#[test]
fn fragments_lists_and_conditions_are_what_jsx_writers_expect() {
  let (_app, tree, _) = show(
    r##"
      import { Column, Text } from "lurq"
      const items = ["b", "c"]
      export function Screen() {
        const hidden = false
        return (
          <>
            <Text>a</Text>
            {items.map((item) => <Text key={item}>{item}</Text>)}
            {hidden && <Text>never</Text>}
            {null}
            <Text>{1 + 1} items, {0.5} done</Text>
          </>
        )
      }
    "##,
  );
  assert_eq!(texts(&tree), ["a", "b", "c", "2 items, 0.5 done"]);
}

#[test]
fn a_handler_gets_the_event_and_can_stop_it() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { Column, Rect } from "lurq"
      export function Screen() {
        return (
          <Column onClick={() => console.log("outer")}>
            <Rect id="inner" width={50} height={20} onClick={(event) => {
              console.log(`inner ${event.button} ${event.x} ${event.pointer} ${event.fromKeyboard}`)
              event.stopPropagation()
            }} />
            <Rect id="other" width={50} height={20} onClick={() => console.log("other")} />
          </Column>
        )
      }
    "##,
  );
  click(&mut app, &mut tree, "inner");
  click(&mut app, &mut tree, "other");
  assert_eq!(*lines.lock().unwrap(), ["inner left 25 mouse false", "other", "outer"]);
}

#[test]
fn states_take_their_look_from_a_style_object_in_camel_case() {
  let (mut app, mut tree, _) = show(
    r##"
      import { Rect } from "lurq"
      export function Screen() {
        return <Rect id="box" width={40} height={40} background="#111111" cursor="notAllowed"
          hoveredStyle={{ background: "#eeeeee", cornerRadius: 4 }} />
      }
    "##,
  );
  assert_eq!(fills(&tree)[0].4, Color::from_hex("#111111"));
  tree.mouse_move(20.0, 20.0);
  tree.pass_headless(&mut app);
  assert_eq!(fills(&tree)[0].4, Color::from_hex("#eeeeee"));
}

fn error_of(tree: &Tree) -> String {
  texts(tree).join("\n")
}

#[test]
fn a_wrong_property_is_drawn_in_the_components_place_with_the_element_and_property() {
  let (_app, tree, _) = show(
    r##"
      import { Column, Text } from "lurq"
      export function Screen() {
        return <Column><Text>fine</Text><Column padding="wide" /></Column>
      }
    "##,
  );
  let error = error_of(&tree);
  assert!(
    error.starts_with("screen.tsx \u{203a} Screen\n<Column>: <Column>: padding takes a number"),
    "{error}"
  );

  let (_app, tree, _) = show(
    r##"
      import { Row } from "lurq"
      export function Screen() { return <Row colour="#fff" /> }
    "##,
  );
  assert!(
    error_of(&tree).ends_with("<Row>: Row has no property colour"),
    "{}",
    error_of(&tree)
  );

  let (_app, tree, _) = show(
    r##"
      import { Text, Rect } from "lurq"
      export function Screen() { return <Text>a <Rect /></Text> }
    "##,
  );
  assert!(
    error_of(&tree).ends_with("<Text>: <Text> takes text: strings and numbers, not elements"),
    "{}",
    error_of(&tree)
  );
}

#[test]
fn a_handler_that_throws_is_shown_in_its_components_place() {
  let (mut app, mut tree, lines) = show(
    r##"
      import { Column, Rect } from "lurq"
      export function Screen() {
        return (
          <Column>
            <Rect id="bad" width={20} height={20} onClick={() => { throw new Error("broken handler") }} />
            <Rect id="good" width={20} height={20} onClick={() => console.log("still here")} />
          </Column>
        )
      }
    "##,
  );
  click(&mut app, &mut tree, "good");
  click(&mut app, &mut tree, "bad");
  assert_eq!(*lines.lock().unwrap(), ["still here"]);
  // In a development build, as what a render throws: the error box in the component's place.
  let texts = texts(&tree);
  assert!(
    texts.iter().any(|text| text.contains("broken handler")),
    "the error box tells what the handler threw: {texts:?}"
  );
  assert!(tree.get_element_by_id_mut("good").is_none());
}

#[test]
fn the_lurq_module_exports_every_intrinsic() {
  let (_app, tree, _) = show(
    r##"
      import * as lurq from "lurq"
      export function Screen() {
        return lurq.Text ? <lurq.Text>{Object.keys(lurq).sort().join(" ")}</lurq.Text> : null
      }
    "##,
  );
  let mut expected: Vec<&str> = lurq::dynamic::intrinsics()
    .iter()
    .map(|intrinsic| intrinsic.name)
    .collect();
  expected.extend([
    "Dynamic",
    "ErrorBoundary",
    "Fragment",
    "Offstage",
    "Outlet",
    "Router",
    "VirtualizedList",
    "component",
    "createContext",
    "register",
    "registry",
    "unregister",
  ]);
  expected.sort_unstable();
  assert_eq!(texts(&tree), [expected.join(" ")]);
}
