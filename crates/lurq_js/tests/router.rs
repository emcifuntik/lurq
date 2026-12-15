#![cfg(all(feature = "compiler", feature = "router"))]
//! lurq's router from JS (design/js-bindings.md §19): routes of JS components, a layout and its outlet, a guard,
//! and what a route's component reads of where it is.

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::Column,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, Runtime};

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
fn routes_of_js_components_are_drawn_where_the_router_is() {
  let mut app = App::new();
  Runtime::new()
    .module(
      "screen.tsx",
      r#"
        import { Button, Column, Outlet, Router, Text } from "lurq"
        function Home(ctx) {
          return () => <Text>{`home at ${ctx.routePath()}`}</Text>
        }
        function Note(ctx) {
          return () => <Text>{`note ${ctx.routeParams().id}`}</Text>
        }
        function Settings(ctx) {
          return () => <Column><Text>settings</Text><Outlet /></Column>
        }
        function Profile() {
          return <Text>profile</Text>
        }
        function Missing() {
          return <Text>nothing here</Text>
        }
        export function Screen(ctx) {
          const router = ctx.router([
            { path: "/", component: Home },
            { path: "/notes/:id", component: Note },
            { path: "/secret", component: Note, guard: () => "/" },
            { path: "/settings", component: Settings, children: [{ path: "profile", component: Profile }] },
            { fallback: true, component: Missing },
          ])
          const to = (id, path) => <Button id={id} onClick={() => router.push(path)}>{id}</Button>
          return () => (
            <Column>
              {to("note", "/notes/3")}
              {to("profile", "/settings/profile")}
              {to("secret", "/secret")}
              {to("lost", "/no/such")}
              <Router router={router} />
            </Column>
          )
        }
      "#,
    )
    .install(&mut app);
  let mut tree = Tree::new();
  tree.set_layout_constraints_override(Some(lurq::layout::Constraints::loose(lurq::layout::Size::new(
    800.0, 600.0,
  ))));
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);
  tree.pass_headless(&mut app);
  let home = |shown: &[String]| shown.iter().any(|text| text.starts_with("home at"));
  assert!(home(&texts(&tree)), "{:?}", texts(&tree));
  let mut visit = |id: &str| {
    let bounds = tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.bounds())
      .expect(id);
    let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    tree.mouse_down(x, y, lurq::app::events::MouseButton::Left);
    tree.mouse_up(x, y, lurq::app::events::MouseButton::Left);
    tree.pass_headless(&mut app);
    tree.pass_headless(&mut app);
    texts(&tree)
  };
  assert!(visit("note").contains(&"note 3".to_owned()), "{:?}", texts(&tree));
  let settings = visit("profile");
  assert!(
    settings.contains(&"settings".to_owned()) && settings.contains(&"profile".to_owned()),
    "{settings:?}"
  );
  assert!(home(&visit("secret")), "the guard sent it home");
  assert!(visit("lost").contains(&"nothing here".to_owned()));
}
