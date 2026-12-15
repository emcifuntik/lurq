#![cfg(feature = "compiler")]
//! Stage 8 of design/js-bindings.md, §3.7: the app's modules compiled at build time (`lurq_js::build`) and loaded
//! from bytecode, with no module folder and nothing compiled when the app runs.

use std::path::PathBuf;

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
      QuadContent::Text { text, .. } => Some(text.to_string()),
      _ => None,
    })
    .collect()
}

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("lurq_js-bytecode-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  for (file, text) in files {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
  }
  dir
}

fn show(bundle: &[u8]) -> (App, Tree) {
  let mut app = App::new();
  Runtime::new().bundle(bundle).install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);
  (app, tree)
}

#[test]
fn modules_compiled_at_build_time_run_from_their_bytecode() {
  let dir = folder(
    "run",
    &[
      (
        "screen.tsx",
        r#"import { Column, Text } from "lurq"
           import { greet } from "./parts/greet"
           import logo from "./logo.png"
           export function Screen(ctx) {
             const count = ctx.signal<number>(2)
             return () => <Column><Text>{greet("bytecode") + " " + count.get()}</Text><Text>{typeof logo}</Text></Column>
           }"#,
      ),
      (
        "parts/greet.ts",
        "export function greet(name: string): string { return `hi ${name}` }",
      ),
      ("parts/types.d.ts", "declare const nothing: number"),
      ("logo.png", "not really a picture"),
    ],
  );
  let bundle = lurq_js::build::bundle(&dir).expect("the folder compiles");
  // The bundle is all there is: the folder goes before the app runs.
  std::fs::remove_dir_all(&dir).unwrap();
  let (_app, tree) = show(&bundle);
  let shown = texts(&tree);
  assert!(shown.contains(&"hi bytecode 2".to_owned()), "{shown:?}");
  assert!(shown.contains(&"object".to_owned()), "{shown:?}");
}

#[test]
fn an_error_in_bytecode_is_shown_at_the_lines_of_the_tsx() {
  let dir = folder(
    "error",
    &[(
      "screen.tsx",
      "import { Text } from \"lurq\"\n\ntype Unused = { a: number }\n\nexport function Screen() {\n  throw new Error(\"from bytecode\")\n}\n",
    )],
  );
  let bundle = lurq_js::build::bundle(&dir).expect("the folder compiles");
  let _ = std::fs::remove_dir_all(&dir);
  let (_app, tree) = show(&bundle);
  let shown = texts(&tree).join("\n");
  assert!(shown.contains("from bytecode"), "{shown}");
  assert!(shown.contains("screen.tsx:6:"), "{shown}");
}

#[test]
fn a_module_that_does_not_compile_fails_the_build_with_where() {
  let dir = folder("broken", &[("screen.tsx", "export function Screen( {")]);
  let why = lurq_js::build::bundle(&dir).err().expect("it does not compile");
  let _ = std::fs::remove_dir_all(&dir);
  assert!(why.contains("screen.tsx"), "{why}");
}

#[test]
#[should_panic(expected = "build it again")]
fn a_bundle_another_quickjs_wrote_is_refused() {
  let dir = folder("stamp", &[("screen.js", "export const a = 1")]);
  let mut bundle = lurq_js::build::bundle(&dir).expect("the folder compiles");
  let _ = std::fs::remove_dir_all(&dir);
  // The stamp's version, changed.
  let at = bundle.windows(8).position(|window| window == b"QuickJS-").unwrap() + 11;
  bundle[at] = b'X';
  let _ = Runtime::new().bundle(&bundle);
}

#[test]
fn bytes_that_are_not_a_bundle_are_refused() {
  let refused = std::panic::catch_unwind(|| Runtime::new().bundle(b"not a bundle at all"));
  assert!(refused.is_err());
}
