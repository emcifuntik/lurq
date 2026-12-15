#![cfg(all(feature = "compiler", feature = "form"))]
//! lurq's forms from JS (design/js-bindings.md §19): a form's defaults, checks and submit, its fields' inputs.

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

fn show(name: &str) -> (App, Tree, Lines) {
  let lines = Lines::default();
  let seen = lines.clone();
  let mut app = App::new();
  Runtime::new()
    .module(
      "screen.tsx",
      format!(
        r#"
          import {{ Button, Column, Form, FormCheckboxInput, FormPrimaryButton, FormTextInput }} from "lurq"
          export function Screen(ctx) {{
            const form = ctx.form({{
              defaults: {{ name: {name:?}, agree: true }},
              validate: {{ name: (value) => (value ? null : "A name is needed") }},
              onSubmit: (values) => console.log(`submitted ${{JSON.stringify(values)}}`),
              onInvalid: (errors) => console.log(`invalid ${{JSON.stringify(errors)}}`),
            }})
            return () => (
              <Column>
                <Form form={{form}}>
                  <Column>
                    <FormTextInput control={{form.text("name")}} label="Name" />
                    <FormCheckboxInput control={{form.flag("agree")}} label="Agree" />
                    <FormPrimaryButton label="Send" submit />
                  </Column>
                </Form>
                <Button id="send" onClick={{() => form.submit()}}>send</Button>
              </Column>
            )
          }}
        "#
      ),
    )
    .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
    .install(&mut app);
  let mut tree = Tree::new();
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

fn send(app: &mut App, tree: &mut Tree) {
  let bounds = tree
    .get_element_by_id_mut("send")
    .and_then(|element| element.bounds())
    .unwrap();
  let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
  tree.mouse_down(x, y, MouseButton::Left);
  tree.mouse_up(x, y, MouseButton::Left);
  tree.pass_headless(app);
}

#[test]
fn a_valid_form_is_submitted_with_its_values() {
  let (mut app, mut tree, lines) = show("Ada");
  let shown = texts(&tree);
  for text in ["Name", "Agree", "Send"] {
    assert!(shown.contains(&text.to_owned()), "{text} in {shown:?}");
  }
  send(&mut app, &mut tree);
  assert_eq!(*lines.lock().unwrap(), [r#"submitted {"agree":true,"name":"Ada"}"#]);
}

#[test]
fn an_invalid_form_tells_why_and_draws_it() {
  let (mut app, mut tree, lines) = show("");
  send(&mut app, &mut tree);
  assert_eq!(*lines.lock().unwrap(), [r#"invalid {"name":["A name is needed"]}"#]);
  tree.pass_headless(&mut app);
  assert!(
    texts(&tree).contains(&"A name is needed".to_owned()),
    "{:?}",
    texts(&tree)
  );
}
