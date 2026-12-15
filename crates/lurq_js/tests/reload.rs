#![cfg(feature = "compiler")]
//! Stage 8 of design/js-bindings.md: hot reload. The app's modules load again from their files, and a JS component
//! placed from Rust is mounted anew with the new code.

use std::{path::PathBuf, time::Duration};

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

fn folder(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("lurq_js-reload-{name}-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&dir);
  std::fs::create_dir_all(&dir).unwrap();
  dir
}

fn write(dir: &std::path::Path, text: &str) {
  std::fs::write(
    dir.join("screen.tsx"),
    format!(
      r#"import {{ Text, register }} from "lurq"
         import {{ word }} from "./word"
         register("named", () => <Text>{{"named " + word}}</Text>)
         export function Screen(ctx) {{
           return () => <Text>{{"{text} " + word}}</Text>
         }}"#
    ),
  )
  .unwrap();
}

#[test]
fn a_reload_runs_the_new_code_of_a_module_and_of_what_it_imports() {
  let dir = folder("code");
  write(&dir, "one");
  std::fs::write(dir.join("word.ts"), r#"export const word = "a""#).unwrap();
  let mut app = App::new();
  Runtime::new().modules(&dir).install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);
  assert!(texts(&tree).contains(&"one a".to_owned()), "{:?}", texts(&tree));

  write(&dir, "two");
  std::fs::write(dir.join("word.ts"), r#"export const word = "b""#).unwrap();
  lurq_js::reload();
  tree.pass_headless(&mut app);
  assert!(texts(&tree).contains(&"two b".to_owned()), "{:?}", texts(&tree));
  assert!(
    !texts(&tree).iter().any(|text| text.starts_with("one")),
    "{:?}",
    texts(&tree)
  );
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_module_that_does_not_compile_draws_its_error_until_it_does() {
  let dir = folder("broken");
  write(&dir, "one");
  std::fs::write(dir.join("word.ts"), r#"export const word = "a""#).unwrap();
  let mut app = App::new();
  Runtime::new().modules(&dir).install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);

  std::fs::write(dir.join("screen.tsx"), "export function Screen( {").unwrap();
  lurq_js::reload();
  tree.pass_headless(&mut app);
  assert!(!texts(&tree).contains(&"one a".to_owned()), "{:?}", texts(&tree));

  write(&dir, "three");
  lurq_js::reload();
  tree.pass_headless(&mut app);
  assert!(texts(&tree).contains(&"three a".to_owned()), "{:?}", texts(&tree));
  let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hot_reload_watches_the_module_folder() {
  let dir = folder("watch");
  write(&dir, "one");
  std::fs::write(dir.join("word.ts"), r#"export const word = "a""#).unwrap();
  let mut app = App::new();
  Runtime::new().modules(&dir).hot_reload(true).install(&mut app);
  let mut tree = Tree::new();
  tree.mount_root::<Root>(&mut app, ());
  tree.pass_headless(&mut app);
  // A file system's times may be as coarse as a second or two.
  std::thread::sleep(Duration::from_millis(1100));
  write(&dir, "two");
  let mut seen = Vec::new();
  for _ in 0..40 {
    std::thread::sleep(Duration::from_millis(100));
    tree.tick_timers();
    tree.pass_headless(&mut app);
    seen = texts(&tree);
    if seen.contains(&"two a".to_owned()) {
      break;
    }
  }
  assert!(seen.contains(&"two a".to_owned()), "{seen:?}");
  let _ = std::fs::remove_dir_all(&dir);
}
