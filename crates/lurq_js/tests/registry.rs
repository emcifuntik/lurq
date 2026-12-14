#![cfg(feature = "compiler")]
//! Stage 6 of design/js-bindings.md, §4.6: names registered and removed while the app runs, from Rust and from JS;
//! `<Dynamic>`, `registry`, `Js::named` and extension points; modules loaded and unloaded; plugins isolated in their
//! own runtimes, with grants and limits.

use std::{
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Column, Text},
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, JsRuntimeHandle, Plugin, Runtime};

type Lines = Arc<Mutex<Vec<String>>>;

/// A JS screen, and beside it what Rust places by name.
struct Root;

impl Component for Root {
  type Props = ();

  fn create(_ctx: &mut Ctx) -> Self {
    Root
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new().child(Js::new("screen.tsx", "Screen")).child(
      Js::named("notes.panel")
        .prop("who", "rust")
        .fallback(|| Text::new("rust waits").into()),
    )
  }
}

struct Screen {
  app: App,
  tree: Tree,
  lines: Lines,
  js: JsRuntimeHandle,
}

impl Screen {
  fn show(runtime: Runtime, source: &str) -> Self {
    let lines = Lines::default();
    let seen = lines.clone();
    let mut app = App::new();
    let js = runtime
      .module("screen.tsx", source)
      .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
      .install(&mut app);
    let mut tree = Tree::new();
    tree.mount_root::<Root>(&mut app, ());
    tree.pass_headless(&mut app);
    Self { app, tree, lines, js }
  }

  fn pass(&mut self) {
    self.tree.tick_timers();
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

  fn take(&self) -> Vec<String> {
    std::mem::take(&mut *self.lines.lock().unwrap())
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

  /// Turns on the wall clock until `done` holds of the texts, for what another thread does.
  fn until(&mut self, done: impl Fn(&[String]) -> bool) -> Vec<String> {
    let started = Instant::now();
    loop {
      self.pass();
      let texts = self.texts();
      if done(&texts) || started.elapsed() > Duration::from_secs(5) {
        return texts;
      }
      std::thread::sleep(Duration::from_millis(2));
    }
  }
}

#[test]
fn js_registers_a_component_that_dynamic_registry_and_rust_find_by_name() {
  let mut screen = Screen::show(
    Runtime::new(),
    r#"
      import { Column, Dynamic, Text, register, unregister, registry } from "lurq"
      function Panel(ctx, props) {
        ctx.onUnmounted(() => console.log(`unmounted ${props.who}`))
        return () => <Text>{`panel ${ctx.props.who}`}</Text>
      }
      export function Screen(ctx) {
        const on = ctx.signal(false)
        const toggle = () => {
          if (on.get()) unregister("notes.panel")
          else register("notes.panel", Panel)
          on.set(!on.get())
        }
        return () => (
          <Column>
            <Dynamic name="notes.panel" who="dynamic" fallback={<Text>js waits</Text>} />
            <Text>{registry.component("notes.panel") === Panel ? "found" : "not found"}</Text>
            <Text id="toggle" onClick={toggle}>toggle</Text>
          </Column>
        )
      }
    "#,
  );
  assert_eq!(screen.texts(), ["js waits", "not found", "toggle", "rust waits"]);
  screen.click("toggle");
  screen.pass();
  assert_eq!(screen.texts(), ["panel dynamic", "found", "toggle", "panel rust"]);
  screen.click("toggle");
  screen.pass();
  assert_eq!(screen.texts(), ["js waits", "not found", "toggle", "rust waits"]);
  let mut lines = screen.take();
  lines.sort();
  assert_eq!(
    lines,
    ["unmounted dynamic", "unmounted rust"],
    "removing it unmounted its instances"
  );
}

#[test]
fn the_app_gives_and_takes_away_while_it_runs() {
  let mut screen = Screen::show(
    Runtime::new(),
    r#"
      import { Text } from "lurq"
      export function Screen() { return <Text>screen</Text> }
    "#,
  );
  let js = screen.js.clone();
  js.function("double", |value: f64| value * 2.0);
  js.load_source(
    "uses.double",
    r#"
      import { register, Text } from "lurq"
      import { double } from "app"
      globalThis.keptDouble = double
      console.log(`double: ${double(21)}`)
      register("notes.panel", (ctx, props) => <Text>{`panel ${props.who}`}</Text>)
    "#,
  )
  .expect("a module that imports what was given loads");
  screen.pass();
  assert_eq!(screen.take(), ["double: 42"]);
  assert!(
    screen.texts().contains(&"panel rust".to_owned()),
    "{:?}",
    screen.texts()
  );

  js.unregister("double");
  let late = js.load_source(
    "uses.kept",
    r#"
      try { globalThis.keptDouble(1) } catch (error) { console.log(error.message) }
    "#,
  );
  assert!(late.is_ok());
  assert_eq!(screen.take(), ["double was removed"]);
  let error = js
    .load_source("imports.gone", r#"import { double } from "app"; console.log(double)"#)
    .expect_err("a module that imports what was taken away does not load");
  assert!(error.0.contains("double"), "{error}");
}

#[test]
fn a_name_has_one_owner_and_a_point_has_many() {
  let mut screen = Screen::show(
    Runtime::new(),
    r#"
      import { Column, Text, registry } from "lurq"
      export function Screen() {
        return () => {
          const buttons = registry.list("toolbar.button")
          return (
            <Column>
              <Text>{`${buttons.length} buttons`}</Text>
              {buttons.map((Button, index) => <Button key={index} label={`b${index}`} />)}
            </Column>
          )
        }
      }
    "#,
  );
  let js = screen.js.clone();
  js.extension_point("toolbar.button");
  let first = js
    .load_source(
      "first",
      r#"
        import { register, Text } from "lurq"
        register("toolbar.button", (ctx, props) => {
          ctx.onUnmounted(() => console.log(`gone ${ctx.props.label}`))
          return () => <Text>{`first ${ctx.props.label}`}</Text>
        })
        register("notes.panel", () => <Text>first's panel</Text>)
      "#,
    )
    .unwrap();
  js.load_source(
    "second",
    r#"
      import { register, Text } from "lurq"
      register("toolbar.button", (ctx, props) => <Text>{`second ${props.label}`}</Text>)
      try { register("notes.panel", () => null) } catch (error) { console.log(error.message) }
    "#,
  )
  .unwrap();
  screen.pass();
  assert_eq!(screen.take(), ["notes.panel is registered by module #1"]);
  assert_eq!(screen.texts(), ["2 buttons", "first b0", "second b1", "first's panel"]);
  js.unload(&first);
  screen.pass();
  screen.pass();
  assert_eq!(screen.texts(), ["1 buttons", "second b0", "rust waits"]);
  assert_eq!(
    screen.take(),
    ["gone b0"],
    "what the module registered went with it, unmounted"
  );
}

#[test]
fn a_call_from_another_thread_is_done_on_the_ui_thread_at_its_next_turn() {
  let mut screen = Screen::show(
    Runtime::new(),
    r#"
      import { Text } from "lurq"
      export function Screen() { return <Text>screen</Text> }
    "#,
  );
  let js = screen.js.clone();
  std::thread::spawn(move || {
    js.component::<Badge>("notes.panel");
  })
  .join()
  .unwrap();
  let texts = screen.until(|texts| texts.contains(&"[badge rust]".to_owned()));
  assert!(texts.contains(&"[badge rust]".to_owned()), "{texts:?}");
}

/// A Rust component the app registers by name while it runs.
#[derive(Clone, PartialEq, lurq_js::FromJs)]
struct BadgeProps {
  who: String,
}

struct Badge;

impl Component for Badge {
  type Props = BadgeProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Badge
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    Text::new(&format!("[badge {}]", ctx.props::<BadgeProps>().who))
  }
}

mod plugins {
  use super::*;

  #[derive(Clone)]
  struct Notes {
    saved: Arc<Mutex<Vec<String>>>,
  }

  #[lurq_js::methods]
  impl Notes {
    fn save(&self, text: String) {
      self.saved.lock().unwrap().push(text);
    }
  }

  type Said = Arc<Mutex<Vec<String>>>;

  /// The app's screen, what its notes saved, and what it heard of its plugins.
  fn app() -> (Screen, Said, Said) {
    let saved: Arc<Mutex<Vec<String>>> = Arc::default();
    let screen = Screen::show(
      Runtime::new()
        .object("notes", Notes { saved: saved.clone() })
        .function("secret", || "the app's own")
        .module("shared.ts", "export const shared = 'from the app'"),
      r#"
        import { Column, Text, registry } from "lurq"
        globalThis.appOnly = "the app's global"
        export function Screen() {
          return () => (
            <Column>
              {registry.list("toolbar.button").map((Button, index) => <Button key={index} />)}
            </Column>
          )
        }
      "#,
    );
    let errors: Arc<Mutex<Vec<String>>> = Arc::default();
    let told = errors.clone();
    screen
      .js
      .on_plugin_error(move |plugin, why| told.lock().unwrap().push(format!("{plugin}: {why}")));
    screen.js.extension_point("toolbar.button");
    (screen, saved, errors)
  }

  #[test]
  fn a_plugin_sees_what_it_was_granted_and_nothing_else() {
    let (mut screen, saved, _) = app();
    let js = screen.js.clone();
    js.load_source_with(
      "acme",
      r#"
        import { register, Text } from "lurq"
        import { notes } from "app"
        console.log(`globals apart: ${typeof globalThis.appOnly}`)
        console.log(`no fetch: ${typeof fetch}`)
        notes.save("from acme")
        register("acme.panel", (ctx, props) => <Text>{`acme ${props.who}`}</Text>)
        register("toolbar.button", () => <Text>acme's button</Text>)
        try { register("notes.panel", () => null) } catch (error) { console.log(error.message.split(":")[0]) }
      "#,
      Plugin::new("acme")
        .grant_object("notes")
        .grant_extension_point("toolbar.button"),
    )
    .expect("the plugin loads");
    screen.pass();
    assert_eq!(
      screen.take(),
      [
        "globals apart: undefined",
        "no fetch: undefined",
        "notes.panel is not the plugin's to register"
      ]
    );
    assert_eq!(
      *saved.lock().unwrap(),
      ["from acme"],
      "a granted object is the app's own value"
    );
    assert!(
      screen.texts().contains(&"acme's button".to_owned()),
      "{:?}",
      screen.texts()
    );

    let refused = js
      .load_source_with(
        "snoop",
        r#"import { secret } from "app"; console.log(secret())"#,
        Plugin::new("snoop"),
      )
      .expect_err("what was not granted is not in its \"app\"");
    assert!(refused.0.contains("secret"), "{refused}");
  }

  #[test]
  fn a_plugin_that_runs_too_long_is_stopped_and_the_app_hears_of_it() {
    let (mut screen, _, errors) = app();
    let js = screen.js.clone();
    let plugin = js
      .load_source_with(
        "loop",
        r#"
          import { register, Text } from "lurq"
          register("toolbar.button", () => <Text id="spin" onClick={() => { for (;;) {} }}>spin</Text>)
        "#,
        Plugin::new("loop")
          .grant_extension_point("toolbar.button")
          .time_limit(Duration::from_millis(50)),
      )
      .unwrap();
    screen.pass();
    let started = Instant::now();
    screen.click("spin");
    assert!(started.elapsed() < Duration::from_secs(5), "the loop was stopped");
    let told = errors.lock().unwrap().clone();
    assert!(
      told
        .iter()
        .any(|error| error.starts_with("loop: ") && error.contains("interrupted")),
      "{told:?}"
    );
    js.unload(&plugin);
    screen.pass();
    screen.pass();
    assert!(
      screen.tree.get_element_by_id_mut("spin").is_none(),
      "its button went with it"
    );
  }

  #[test]
  fn a_plugin_past_its_memory_fails_in_itself() {
    let (mut screen, _, errors) = app();
    let js = screen.js.clone();
    let failed = js
      .load_source_with(
        "hog",
        r#"
          const kept = []
          for (let i = 0; i < 1e6; i += 1) kept.push(new Array(1e4).fill(i))
        "#,
        Plugin::new("hog").memory_limit(8 << 20),
      )
      .expect_err("an allocation past its limit throws in it");
    assert!(failed.0.contains("out of memory"), "{failed}");
    assert!(
      errors.lock().unwrap().iter().any(|error| error.starts_with("hog: ")),
      "the app hears of it"
    );
    screen.pass();
    assert!(screen.texts().contains(&"rust waits".to_owned()), "the app goes on");
  }

  #[test]
  fn an_unloaded_plugin_unmounts_its_components_and_its_timers_stop() {
    let (mut screen, _, _) = app();
    let js = screen.js.clone();
    let plugin = js
      .load_source_with(
        "acme",
        r#"
          import { register, Text } from "lurq"
          setInterval(() => console.log("tick"), 5)
          register("toolbar.button", (ctx) => {
            ctx.onUnmounted(() => console.log("acme unmounted"))
            return () => <Text>acme</Text>
          })
        "#,
        Plugin::new("acme").grant_extension_point("toolbar.button"),
      )
      .unwrap();
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(40) {
      screen.pass();
      std::thread::sleep(Duration::from_millis(5));
    }
    assert!(screen.texts().contains(&"acme".to_owned()));
    assert!(
      screen.take().contains(&"tick".to_owned()),
      "its timer runs while it is loaded"
    );
    js.unload(&plugin);
    screen.pass();
    screen.pass();
    assert!(!screen.texts().contains(&"acme".to_owned()));
    assert!(screen.take().contains(&"acme unmounted".to_owned()));
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(60) {
      screen.pass();
      std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
      screen.take(),
      Vec::<String>::new(),
      "its engine went, and its timer with it"
    );
  }

  #[cfg(feature = "fetch")]
  #[test]
  fn a_plugin_fetches_from_its_hosts_alone() {
    let (mut screen, _, _) = app();
    let js = screen.js.clone();
    js.load_source_with(
      "net",
      r#"
        fetch("http://127.0.0.1:9/").catch((error) => console.log(`${error.constructor.name}: ${error.message}`))
      "#,
      Plugin::new("net").fetch(["api.acme.com"]),
    )
    .unwrap();
    screen.pass();
    assert_eq!(
      screen.take(),
      ["TypeError: fetch: http://127.0.0.1:9/ is not on a host this plugin may fetch from (api.acme.com)"]
    );
  }
}

#[test]
fn a_module_loaded_again_runs_again() {
  let mut screen = Screen::show(
    Runtime::new().module("counter.ts", r#"console.log("ran")"#),
    r#"
      import { Text } from "lurq"
      export function Screen() { return <Text>screen</Text> }
    "#,
  );
  let js = screen.js.clone();
  let first = js.load("counter.ts").unwrap();
  js.unload(&first);
  js.load("counter.ts").unwrap();
  screen.pass();
  assert_eq!(screen.take(), ["ran", "ran"]);
}

#[test]
fn an_unloaded_module_takes_its_timers_with_it() {
  let mut screen = Screen::show(
    Runtime::new(),
    r#"
      import { Text } from "lurq"
      export function Screen() { return <Text>screen</Text> }
    "#,
  );
  let js = screen.js.clone();
  let ticking = js
    .load_source(
      "ticking",
      r#"
        setInterval(() => console.log("tick"), 5)
        setTimeout(() => setInterval(() => console.log("tock"), 5), 1)
        requestAnimationFrame(function again() { requestAnimationFrame(again) })
      "#,
    )
    .unwrap();
  let started = Instant::now();
  while started.elapsed() < Duration::from_millis(40) {
    screen.pass();
    std::thread::sleep(Duration::from_millis(5));
  }
  let lines = screen.take();
  assert!(
    lines.contains(&"tick".to_owned()) && lines.contains(&"tock".to_owned()),
    "{lines:?}"
  );
  js.unload(&ticking);
  let started = Instant::now();
  while started.elapsed() < Duration::from_millis(40) {
    screen.pass();
    std::thread::sleep(Duration::from_millis(5));
  }
  assert_eq!(
    screen.take(),
    Vec::<String>::new(),
    "its timers, and the one a timer of it set, went with it"
  );
}
