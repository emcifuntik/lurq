//! Stage 1 of design/js-bindings.md: a JS component among a Rust app's components. Each test runs on a thread of its
//! own, so each has a runtime of its own.

use std::{
  path::PathBuf,
  sync::{Arc, Mutex},
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::{Column, Text},
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{ConsoleLevel, Js, Runtime};

fn drawn(tree: &Tree) -> Vec<String> {
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Text { text, .. } => Some(text),
      _ => None,
    })
    .collect()
}

/// A Rust screen with a line of its own and the JS components it is given: a JS component is placed by a component's
/// render, as in an app (a tree set with `Tree::set_root` has no `Ctx` to mount components in).
struct Screen;

impl Component for Screen {
  type Props = Vec<Js>;

  fn create(_ctx: &mut Ctx) -> Self {
    Screen
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    Column::new()
      .child(Text::new("Written in Rust"))
      .with_children(ctx.props::<Vec<Js>>().clone())
  }
}

fn mount(app: &mut App, tree: &mut Tree, js: Vec<Js>) {
  tree.mount_root::<Screen>(app, js);
  tree.pass_headless(app);
}

fn show(runtime: Runtime, js: Js) -> (App, Tree) {
  let mut app = App::new();
  runtime.install(&mut app);
  let mut tree = Tree::new();
  mount(&mut app, &mut tree, vec![js]);
  (app, tree)
}

/// The error box's texts, a line each: where, what, and the stack.
fn error_drawn(tree: &Tree) -> String {
  drawn(tree)
    .into_iter()
    .filter(|text| text != "Written in Rust")
    .collect::<Vec<_>>()
    .join("\n")
}

#[cfg(feature = "compiler")]
#[test]
fn a_tsx_component_draws_among_rust_components() {
  let runtime = Runtime::new().module(
    "hello.tsx",
    r#"
      import { Text } from "lurq"
      const who: string = "world"
      export function Hello() {
        return <Text>Hello, {who}</Text>
      }
    "#,
  );
  let (_app, tree) = show(runtime, Js::new("hello.tsx", "Hello"));
  assert_eq!(drawn(&tree), ["Written in Rust", "Hello, world"]);
}

#[cfg(feature = "compiler")]
#[test]
fn quickjs_starts_with_the_first_js_component() {
  let mut app = App::new();
  Runtime::new()
    .module("a.tsx", "export default () => 'a'")
    .install(&mut app);
  let mut tree = Tree::new();
  mount(&mut app, &mut tree, vec![]);
  assert!(
    !lurq_js::started(),
    "an app with no JS component has not started QuickJS"
  );

  mount(&mut app, &mut tree, vec![Js::new("a.tsx", "default")]);
  assert!(lurq_js::started());
  assert_eq!(drawn(&tree), ["Written in Rust", "a"]);
}

#[test]
fn a_closure_form_component_renders_what_its_create_returned() {
  let runtime = Runtime::new().module(
    "counter.js",
    r#"
      import { jsx } from "lurq/jsx-runtime"
      export function Counter(ctx, props) {
        globalThis.creates = (globalThis.creates ?? 0) + 1
        return () => jsx("Text", { children: ["created ", globalThis.creates, " time"] })
      }
    "#,
  );
  let (_app, tree) = show(runtime, Js::new("counter.js", "Counter"));
  assert_eq!(drawn(&tree), ["Written in Rust", "created 1 time"]);
}

/// A folder of modules that remove themselves at the end of the test.
struct Folder(PathBuf);

impl Folder {
  fn new(name: &str, files: &[(&str, &str)]) -> Self {
    let dir = std::env::temp_dir().join(format!("lurq_js-{name}-{}", std::process::id()));
    for (path, source) in files {
      let path = dir.join(path);
      std::fs::create_dir_all(path.parent().unwrap()).unwrap();
      std::fs::write(path, source).unwrap();
    }
    Self(dir)
  }
}

impl Drop for Folder {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

#[cfg(feature = "compiler")]
#[test]
fn modules_load_from_a_folder_through_relative_imports_without_extensions() {
  let folder = Folder::new(
    "folder",
    &[
      (
        "screens/home.tsx",
        r#"
          import { Text } from "lurq"
          import { greeting } from "./parts/greeting"
          import { name } from "../shared"
          import { mark } from "shared/marks"
          export default function Home() {
            return <Text>{greeting} {name}{mark}</Text>
          }
        "#,
      ),
      ("screens/parts/greeting.ts", "export const greeting: string = 'Hi'"),
      ("shared/index.js", "export const name = 'Ivan'"),
      ("shared/marks.jsx", "export const mark = '!'"),
    ],
  );
  let (_app, tree) = show(
    Runtime::new().modules(&folder.0),
    Js::new("screens/home.tsx", "default"),
  );
  assert_eq!(drawn(&tree), ["Written in Rust", "Hi Ivan!"]);
}

#[test]
fn an_import_out_of_the_module_folder_is_refused() {
  let folder = Folder::new(
    "outside",
    &[(
      "app/main.js",
      "import { x } from '../../secret.js'\nexport default () => x",
    )],
  );
  let (_app, tree) = show(
    Runtime::new().modules(folder.0.join("app")),
    Js::new("main.js", "default"),
  );
  let error = error_drawn(&tree);
  assert!(error.contains("leaves the module folder"), "{error}");
}

#[test]
fn console_goes_to_the_sink_the_app_gave() {
  let lines = Arc::new(Mutex::new(Vec::new()));
  let seen = lines.clone();
  let runtime = Runtime::new()
    .console(move |level, text| seen.lock().unwrap().push((level, text.to_owned())))
    .module(
      "log.js",
      "export default () => { console.log('rendered', 1, { at: [2, 3] }); console.warn('careful'); return 'ok' }",
    );
  let (_app, tree) = show(runtime, Js::new("log.js", "default"));
  assert_eq!(drawn(&tree), ["Written in Rust", "ok"]);
  assert_eq!(
    *lines.lock().unwrap(),
    [
      (ConsoleLevel::Log, "rendered 1 {\"at\":[2,3]}".to_owned()),
      (ConsoleLevel::Warn, "careful".to_owned())
    ]
  );
}

#[cfg(feature = "compiler")]
#[test]
fn a_syntax_error_is_drawn_in_its_place_with_its_line() {
  let runtime = Runtime::new().module(
    "broken.tsx",
    "import { Text } from 'lurq'\nexport function Broken() {\n  return <Text>\n}\n",
  );
  let (_app, tree) = show(runtime, Js::new("broken.tsx", "Broken"));
  let error = error_drawn(&tree);
  assert!(error.starts_with("broken.tsx \u{203a} Broken\n"), "{error}");
  assert!(error.contains("broken.tsx:4:"), "{error}");
}

#[test]
fn a_throw_in_a_render_is_drawn_in_its_place_and_the_app_goes_on() {
  let runtime = Runtime::new().module(
    "throws.js",
    "export function Throws() { throw new Error('no data yet') }",
  );
  let (_app, tree) = show(runtime, Js::new("throws.js", "Throws"));
  assert_eq!(drawn(&tree)[0], "Written in Rust");
  let error = error_drawn(&tree);
  assert!(error.starts_with("throws.js \u{203a} Throws\nno data yet"), "{error}");
}

#[test]
fn what_is_not_a_component_says_so() {
  let runtime = Runtime::new().module("data.js", "export const Data = 42");
  let (_app, tree) = show(runtime, Js::new("data.js", "Data"));
  assert!(
    error_drawn(&tree).contains("no component (a function) named Data"),
    "{}",
    error_drawn(&tree)
  );

  let runtime = Runtime::new().module("data.js", "export const Data = 42");
  let (_app, tree) = show(runtime, Js::new("missing.js", "Data"));
  assert!(error_drawn(&tree).contains("missing.js"), "{}", error_drawn(&tree));
}

#[test]
fn without_a_runtime_the_component_says_so() {
  let mut app = App::new();
  let mut tree = Tree::new();
  mount(&mut app, &mut tree, vec![Js::new("a.js", "A")]);
  assert!(
    error_drawn(&tree).contains("no lurq_js::Runtime is installed"),
    "{:?}",
    drawn(&tree)
  );
}

#[test]
fn every_handle_is_freed_when_the_components_unmount() {
  let runtime = Runtime::new()
    .module("closure.js", "export default () => () => 'closure'")
    .module("plain.js", "export default () => 'plain'");
  let mut app = App::new();
  runtime.install(&mut app);
  let mut tree = Tree::new();
  mount(
    &mut app,
    &mut tree,
    vec![Js::new("closure.js", "default"), Js::new("plain.js", "default")],
  );
  assert_eq!(drawn(&tree), ["Written in Rust", "closure", "plain"]);
  assert!(lurq_js::live_handles() > 0);

  tree.set_root(Text::new("gone"));
  tree.pass_headless(&mut app);
  assert_eq!(lurq_js::live_handles(), 0);
}

#[cfg(not(feature = "compiler"))]
#[test]
fn without_the_compiler_typescript_does_not_load_and_says_why() {
  let runtime = Runtime::new().module("a.tsx", "export default () => 'a'");
  let (_app, tree) = show(runtime, Js::new("a.tsx", "default"));
  assert!(
    error_drawn(&tree).contains("feature `compiler`"),
    "{}",
    error_drawn(&tree)
  );
}
