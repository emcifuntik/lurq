#![cfg(feature = "compiler")]
//! Stage 4 of design/js-bindings.md: controls on signals and on `value` / `onChange`, the design system's components,
//! and element refs with the focus.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::Column,
  core::Signal,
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
    Column::new().width(400.0).child(Js::new("screen.tsx", "Screen"))
  }
}

struct Stage {
  app: App,
  tree: Tree,
  lines: Lines,
}

impl Stage {
  fn new(source: &str) -> Self {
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
    Self { app, tree, lines }
  }

  fn pass(&mut self) {
    self.tree.pass_headless(&mut self.app);
  }

  fn texts(&self) -> Vec<String> {
    self
      .tree
      .painted_quads()
      .into_iter()
      .filter_map(|quad| match quad.content {
        QuadContent::Text { text, .. } => Some(text),
        _ => None,
      })
      .collect()
  }

  fn has(&self, text: &str) -> bool {
    self.texts().iter().any(|drawn| drawn == text)
  }

  fn click(&mut self, id: &str) {
    let bounds = self
      .tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.bounds())
      .expect(id);
    let (x, y) = (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0);
    self.tree.mouse_down(x, y, MouseButton::Left);
    self.tree.mouse_up(x, y, MouseButton::Left);
    self.pass();
  }

  fn type_text(&mut self, text: &str) {
    for character in text.chars() {
      let key = character.to_string();
      self.tree.key_down(key.clone(), "Key".into(), false, false, false);
      self.tree.key_up(key, "Key".into(), false, false, false);
      self.pass();
    }
  }

  fn key(&mut self, key: &str) {
    self.tree.key_down(key.into(), key.into(), false, false, false);
    self.tree.key_up(key.into(), key.into(), false, false, false);
    self.pass();
  }

  fn value(&mut self, id: &str) -> String {
    self
      .tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.as_text_input())
      .expect(id)
      .value()
  }

  fn lines(&self) -> Vec<String> {
    std::mem::take(&mut *self.lines.lock().unwrap())
  }
}

#[test]
fn an_input_bound_to_a_signal_edits_it() {
  let mut stage = Stage::new(
    r##"
      import { Column, Input, Text } from "lurq"
      export function Screen(ctx) {
        const name = ctx.signal("")
        return () => (
          <Column>
            <Input id="name" value={name} placeholder="Your name" />
            <Text>Hello, {name.get()}</Text>
          </Column>
        )
      }
    "##,
  );
  assert!(stage.has("Your name"));
  stage.click("name");
  stage.type_text("Ada");
  assert_eq!(stage.value("name"), "Ada");
  assert!(stage.has("Hello, Ada"), "{:?}", stage.texts());
}

#[test]
fn an_input_with_a_value_and_on_change_is_controlled() {
  let mut stage = Stage::new(
    r##"
      import { Column, Input, Text } from "lurq"
      export function Screen(ctx) {
        const code = ctx.signal("")
        return () => (
          <Column>
            <Input id="code" value={code.get()} onChange={(text) => code.set(text.toUpperCase())} />
            <Text>code {code.get()}</Text>
          </Column>
        )
      }
    "##,
  );
  stage.click("code");
  stage.type_text("ab");
  assert_eq!(stage.value("code"), "AB");
  assert!(stage.has("code AB"), "{:?}", stage.texts());
}

#[test]
fn an_input_with_a_default_value_keeps_what_is_typed() {
  let mut stage = Stage::new(
    r##"
      import { Input } from "lurq"
      export const Screen = () => <Input id="note" defaultValue="hi" />
    "##,
  );
  stage.click("note");
  stage.type_text("!");
  assert_eq!(stage.value("note"), "hi!");
}

#[test]
fn checkboxes_and_switches_take_a_signal_or_a_value_with_on_change() {
  let mut stage = Stage::new(
    r##"
      import { Column, Checkbox, Switch, Text } from "lurq"
      export function Screen(ctx) {
        const agreed = ctx.signal(false)
        const wifi = ctx.signal(true)
        return () => (
          <Column>
            <Checkbox id="agree" checked={agreed}>I agree</Checkbox>
            <Switch id="wifi" on={wifi.get()} onChange={(on) => { console.log(`wifi ${on}`); wifi.set(on) }}>Wi-Fi</Switch>
            <Text>agreed {String(agreed.get())}, wifi {String(wifi.get())}</Text>
          </Column>
        )
      }
    "##,
  );
  assert!(stage.has("I agree") && stage.has("Wi-Fi"));
  assert!(stage.has("agreed false, wifi true"));
  stage.click("agree");
  stage.click("wifi");
  assert!(stage.has("agreed true, wifi false"), "{:?}", stage.texts());
  assert_eq!(stage.lines(), ["wifi false"]);
}

#[test]
fn a_slider_moves_its_signal_by_its_step() {
  let mut stage = Stage::new(
    r##"
      import { Column, Slider, Text } from "lurq"
      export function Screen(ctx) {
        const volume = ctx.signal(40)
        return () => (
          <Column>
            <Slider id="volume" value={volume} min={0} max={100} step={10} label="Volume" />
            <Text>volume {volume.get()}</Text>
          </Column>
        )
      }
    "##,
  );
  assert!(stage.has("volume 40"));
  stage.click("volume");
  stage.key("ArrowRight");
  assert!(
    stage
      .texts()
      .iter()
      .any(|text| text.starts_with("volume ") && text != "volume 40"),
    "{:?}",
    stage.texts()
  );
}

#[test]
fn a_select_shows_the_label_of_its_value() {
  let stage = Stage::new(
    r##"
      import { Column, Select } from "lurq"
      export function Screen(ctx) {
        const size = ctx.signal("m")
        return () => (
          <Column>
            <Select value={size} options={[{ value: "s", label: "Small" }, { value: "m", label: "Medium" }]} />
            <Select value="b" options={["a", "b"]} onChange={(value) => console.log(value)} />
          </Column>
        )
      }
    "##,
  );
  assert!(stage.has("Medium"), "{:?}", stage.texts());
  assert!(stage.has("b"), "{:?}", stage.texts());
}

#[test]
fn a_field_a_button_and_a_card_draw_what_they_are_given() {
  let mut stage = Stage::new(
    r##"
      import { Card, Field, Input, Button, Text } from "lurq"
      export function Screen(ctx) {
        const email = ctx.signal("")
        return () => (
          <Card title="Sign up" description="It takes a minute">
            <Field label="Email" description="We write rarely" error={email.get().includes("@") ? undefined : "Not an address"}>
              <Input id="email" value={email} />
            </Field>
            <Button id="send" variant="primary" onClick={() => console.log(`send ${email.get()}`)}>Send</Button>
          </Card>
        )
      }
    "##,
  );
  // A field's error stands in its description's place while there is one.
  for text in ["Sign up", "It takes a minute", "Email", "Not an address", "Send"] {
    assert!(stage.has(text), "{text} in {:?}", stage.texts());
  }
  stage.click("email");
  stage.type_text("a@b");
  assert!(!stage.has("Not an address"));
  assert!(stage.has("We write rarely"), "{:?}", stage.texts());
  stage.click("send");
  assert_eq!(stage.lines(), ["send a@b"]);
}

#[test]
fn an_element_ref_gives_the_bounds_and_takes_the_focus() {
  let mut stage = Stage::new(
    r##"
      import { Column, Input, Button } from "lurq"
      export function Screen(ctx) {
        const field = ctx.elementRef()
        const text = ctx.signal("")
        return () => (
          <Column>
            <Input id="field" value={text} ref={field} />
            <Button id="go" onClick={() => {
              const box = field.bounds()
              console.log(`${box.width > 0} ${field.focused()}`)
              field.focus()
            }}>Go</Button>
          </Column>
        )
      }
    "##,
  );
  stage.click("go");
  assert_eq!(stage.lines(), ["true false"]);
  stage.type_text("x");
  assert_eq!(stage.value("field"), "x", "the focus went to the input");
}

/// A Rust component whose signal a JS input edits.
struct Shared {
  name: Signal<String>,
}

impl Component for Shared {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Shared {
      name: ctx.signal(String::new()),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .child(lurq::components::Text::new(&format!("Rust has {}", self.name.get())))
      .child(Js::new("screen.tsx", "Screen").signal("name", self.name.clone()))
  }
}

#[test]
fn a_js_input_edits_a_rust_signal() {
  let mut app = App::new();
  Runtime::new()
    .module(
      "screen.tsx",
      r#"import { Input } from "lurq"; export const Screen = (ctx, props) => <Input id="name" value={props.name} />"#,
    )
    .install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Shared>(&mut app, ());
  tree.pass_headless(&mut app);
  let mut stage = Stage {
    app,
    tree,
    lines: Lines::default(),
  };
  stage.click("name");
  stage.type_text("Ivan");
  assert!(stage.has("Rust has Ivan"), "{:?}", stage.texts());
}
