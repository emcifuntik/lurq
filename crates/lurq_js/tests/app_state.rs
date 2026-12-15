#![cfg(feature = "compiler")]
//! What a JS component reads of the app and asks of it through `ctx` (design/js-bindings.md §19): words, the
//! theme, the screen, the window, a press outside, a value kept on the disk.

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

fn show(app: &mut App, source: &str) -> (Tree, Lines) {
  let lines = Lines::default();
  let seen = lines.clone();
  Runtime::new()
    .module("screen.tsx", source)
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
    .install(app);
  let mut tree = Tree::new();
  tree.set_layout_constraints_override(Some(lurq::layout::Constraints::loose(lurq::layout::Size::new(
    800.0, 600.0,
  ))));
  tree.mount_root::<Root>(app, ());
  tree.pass_headless(app);
  tree.pass_headless(app);
  (tree, lines)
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

#[test]
fn a_render_reads_the_words_the_theme_and_the_screen() {
  let mut app = App::new();
  let (tree, _) = show(
    &mut app,
    r#"
      import { Column, Text } from "lurq"
      export function Screen(ctx) {
        return () => (
          <Column>
            <Text>{`words ${ctx.t("no.such.key")}`}</Text>
            <Text>{`appearance ${ctx.appearance()}`}</Text>
            <Text>{`primary ${ctx.paletteColor("primary").length > 0}`}</Text>
            <Text>{`motion ${ctx.reducedMotion()}`}</Text>
            <Text>{`top ${ctx.safeArea().top}`}</Text>
            <Text>{`window ${typeof ctx.window().setTitle}`}</Text>
          </Column>
        )
      }
    "#,
  );
  let shown = texts(&tree);
  for text in [
    "appearance light",
    "primary true",
    "motion false",
    "top 0",
    "window function",
  ] {
    assert!(shown.contains(&text.to_owned()), "{text} in {shown:?}");
  }
  assert!(shown.iter().any(|text| text.starts_with("words ")), "{shown:?}");
}

#[test]
fn a_press_outside_an_element_is_told() {
  let mut app = App::new();
  let (mut tree, lines) = show(
    &mut app,
    r#"
      import { Column, Text } from "lurq"
      export function Screen(ctx) {
        const box = ctx.elementRef()
        return () => {
          ctx.onClickOutside(box, () => console.log("outside"))
          return (
            <Column spacing={40}>
              <Text id="inside" ref={box}>inside</Text>
              <Text id="other">other</Text>
            </Column>
          )
        }
      }
    "#,
  );
  let press = |tree: &mut Tree, app: &mut App, id: &str| {
    let bounds = tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.bounds())
      .expect(id);
    let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    tree.mouse_down(x, y, MouseButton::Left);
    tree.mouse_up(x, y, MouseButton::Left);
    tree.pass_headless(app);
  };
  press(&mut tree, &mut app, "inside");
  assert!(lines.lock().unwrap().is_empty(), "{:?}", lines.lock().unwrap());
  press(&mut tree, &mut app, "other");
  assert_eq!(*lines.lock().unwrap(), ["outside"]);
}

#[cfg(feature = "storage")]
#[test]
fn a_persistent_value_is_kept_for_the_next_run() {
  let mut app = App::new();
  let source = r#"
    import { Button, Column, Text } from "lurq"
    export function Screen(ctx) {
      const notes = ctx.persistent("notes", { count: 1 })
      return () => (
        <Column>
          <Text>{`count ${notes.get().count}`}</Text>
          <Button id="more" onClick={() => notes.update((kept) => ({ count: kept.count + 1 }))}>more</Button>
        </Column>
      )
    }
  "#;
  let (mut tree, _) = show(&mut app, source);
  assert!(texts(&tree).contains(&"count 1".to_owned()), "{:?}", texts(&tree));
  let bounds = tree
    .get_element_by_id_mut("more")
    .and_then(|element| element.bounds())
    .unwrap();
  let (x, y) = (bounds.x + 4.0, bounds.y + 4.0);
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  tree.pass_headless(&mut app);
  assert!(texts(&tree).contains(&"count 2".to_owned()), "{:?}", texts(&tree));
  // The app's storage holds it: another tree of the same app starts at it.
  let mut again = Tree::new();
  again.mount_root::<Root>(&mut app, ());
  again.pass_headless(&mut app);
  again.pass_headless(&mut app);
  assert!(texts(&again).contains(&"count 2".to_owned()), "{:?}", texts(&again));
}
