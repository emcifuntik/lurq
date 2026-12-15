#![cfg(all(feature = "compiler", feature = "query"))]
//! lurq's queries from JS (design/js-bindings.md §19): data a JS function fetches, cached by its name and arguments,
//! shared, and fetched again when it is invalidated.

use std::{
  sync::{Arc, Mutex},
  time::Duration,
};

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
fn a_query_is_fetched_once_for_everyone_and_again_when_invalidated() {
  let lines = Lines::default();
  let seen = lines.clone();
  let mut app = App::new();
  Runtime::new()
    .module(
      "screen.tsx",
      r#"
        import { Button, Column, Text } from "lurq"
        let fetched = 0
        const user = async (id) => {
          fetched += 1
          console.log(`fetch ${id}`)
          return { name: `user ${id}`, fetched }
        }
        function Name(ctx) {
          return () => {
            const found = ctx.query("user", [7], user)
            return <Text>{found.loading ? "loading" : `${found.data.name} #${found.data.fetched}`}</Text>
          }
        }
        export function Screen(ctx) {
          const queries = ctx.queries()
          return () => (
            <Column>
              <Name />
              <Name />
              <Button id="again" onClick={() => queries.invalidate("user")}>again</Button>
            </Column>
          )
        }
      "#,
    )
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
    .install(&mut app);
  let mut tree = Tree::new();
  tree.set_layout_constraints_override(Some(lurq::layout::Constraints::loose(lurq::layout::Size::new(
    800.0, 600.0,
  ))));
  tree.mount_root::<Root>(&mut app, ());
  let settle = |tree: &mut Tree, app: &mut App| {
    for _ in 0..20 {
      tree.tick_timers();
      tree.tick_futures();
      tree.pass_headless(app);
      std::thread::sleep(Duration::from_millis(5));
    }
  };
  settle(&mut tree, &mut app);
  let shown = texts(&tree);
  assert_eq!(shown.iter().filter(|text| *text == "user 7 #1").count(), 2, "{shown:?}");
  assert_eq!(*lines.lock().unwrap(), ["fetch 7"], "one fetch for both");
  let bounds = tree
    .get_element_by_id_mut("again")
    .and_then(|element| element.bounds())
    .unwrap();
  let (x, y) = (bounds.x + 4.0, bounds.y + 4.0);
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  settle(&mut tree, &mut app);
  let shown = texts(&tree);
  assert_eq!(shown.iter().filter(|text| *text == "user 7 #2").count(), 2, "{shown:?}");
  assert_eq!(lines.lock().unwrap().len(), 2);
}
