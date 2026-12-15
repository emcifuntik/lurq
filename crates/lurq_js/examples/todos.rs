//! An app in JS alone: a todo list that loads its first items with `fetch`.
//! `cargo run -p lurq_js --example todos --features fetch`.

fn main() {
  lurq_js::App::new(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/todos/main.tsx"))
    .title("lurq_js: todos")
    .size(480, 560)
    .runtime(lurq_js::Runtime::new().console(|level, text| println!("[js {level:?}] {text}")))
    .run();
}
