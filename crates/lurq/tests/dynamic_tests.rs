#![cfg(feature = "dynamic")]
//! Elements built by name from run-time values (`lurq::dynamic`), as a binding to another language builds them.

use std::{
  collections::HashSet,
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
};

use lurq::{
  app::{App, Tree, events::MouseButton},
  dynamic::{self, DynCallback, DynError, DynProps, DynType, DynValue},
  layout::quad::QuadContent,
  node::{Element, color::Color},
};

fn number(value: f64) -> DynValue {
  DynValue::Number(value)
}

fn text(value: &str) -> DynValue {
  DynValue::string(value)
}

fn build(name: &str, props: Vec<(&str, DynValue)>, children: Vec<Element>) -> Result<Element, DynError> {
  dynamic::build(name, DynProps::new(props), children)
}

/// `Element` has no `Debug`, so `unwrap_err` is not there.
trait Fails {
  fn fails(self) -> DynError;
}

impl Fails for Result<Element, DynError> {
  fn fails(self) -> DynError {
    match self {
      Ok(_) => panic!("it was built"),
      Err(error) => error,
    }
  }
}

fn label(content: &str) -> Element {
  build("Text", vec![("text", text(content))], vec![]).unwrap()
}

fn show(element: Element) -> (App, Tree) {
  let mut app = App::new();
  let mut tree = Tree::new();
  tree.set_root(element);
  tree.pass_headless(&mut app);
  (app, tree)
}

fn fills(tree: &Tree) -> Vec<(f32, f32, f32, f32, Color)> {
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Rect { color, .. } => Some((quad.x, quad.y, quad.width, quad.height, color)),
      _ => None,
    })
    .collect()
}

fn texts(tree: &Tree) -> Vec<(f32, f32, String)> {
  tree
    .painted_quads()
    .into_iter()
    .filter_map(|quad| match quad.content {
      QuadContent::Text { text, .. } => Some((quad.x, quad.y, text)),
      _ => None,
    })
    .collect()
}

#[test]
fn a_column_with_its_properties_and_modifiers_lays_out_and_paints() {
  let column = build(
    "Column",
    vec![
      ("spacing", number(10.0)),
      ("padding", DynValue::Array(vec![number(8.0), number(16.0)])),
      ("background", text("#336699")),
      ("width", number(200.0)),
      ("id", text("panel")),
    ],
    vec![label("one"), label("two")],
  )
  .unwrap();
  let (_app, mut tree) = show(column);

  assert_eq!(
    fills(&tree),
    [(0.0, 0.0, 200.0, fills(&tree)[0].3, Color::from_hex("#336699"))]
  );
  let texts = texts(&tree);
  assert_eq!(
    texts.iter().map(|(_, _, text)| text.as_str()).collect::<Vec<_>>(),
    ["one", "two"]
  );
  let (x, y, _) = texts[0];
  assert_eq!((x, y), (16.0, 8.0), "padding [vertical, horizontal]");
  assert!(texts[1].1 > y + 10.0, "spacing between the lines");
  assert!(tree.get_element_by_id("panel").is_some());
}

#[test]
fn lengths_take_pixels_percents_and_auto() {
  let rect = |width: DynValue| {
    build(
      "Row",
      vec![("width", number(400.0))],
      vec![
        build(
          "Rect",
          vec![("width", width), ("height", number(10.0)), ("background", text("#000"))],
          vec![],
        )
        .unwrap(),
      ],
    )
    .unwrap()
  };
  let (_app, tree) = show(rect(text("25%")));
  assert_eq!(fills(&tree)[0].2, 100.0);
  let (_app, tree) = show(rect(number(30.0)));
  assert_eq!(fills(&tree)[0].2, 30.0);
}

#[test]
fn a_wrong_value_names_the_property_what_it_takes_and_what_it_got() {
  let error = build("Column", vec![("padding", text("wide"))], vec![]).fails();
  assert_eq!(
    error.to_string(),
    "padding takes a number, [vertical, horizontal], [top, right, bottom, left] or a map of sides, not \"wide\""
  );

  let error = build("Row", vec![("justify", text("middle"))], vec![]).fails();
  assert!(
    error
      .to_string()
      .starts_with("justify takes one of \"start\", \"end\", \"center\""),
    "{error}"
  );

  let error = build("Text", vec![("background", text("not a color"))], vec![]).fails();
  assert!(error.to_string().starts_with("background takes a color"), "{error}");

  let error = build(
    "Row",
    vec![("hovered_style", DynValue::map([("glow", number(1.0))]))],
    vec![],
  )
  .fails();
  assert_eq!(
    error.to_string(),
    "hovered_style takes a map of background, foreground, opacity, corner_radius, border, padding, width, height, \
     cursor, not a map with glow"
  );

  let error = build(
    "Row",
    vec![(
      "border",
      DynValue::map([("width", number(1.0)), ("color", number(3.0))]),
    )],
    vec![],
  )
  .fails();
  assert!(error.to_string().starts_with("border.color takes a color"), "{error}");
}

#[test]
fn unknown_names_say_which_element_and_property() {
  assert_eq!(
    build("Grid9", vec![], vec![]).fails().to_string(),
    "there is no element named Grid9"
  );
  assert_eq!(
    build("Row", vec![("colour", text("#fff"))], vec![]).fails().to_string(),
    "Row has no property colour"
  );
  let error = build("Text", vec![], vec![label("x")]).fails();
  assert_eq!(error.to_string(), "Text's children takes text, not 1 elements");
}

#[test]
fn null_changes_nothing() {
  let row = build(
    "Row",
    vec![("background", DynValue::Null), ("spacing", DynValue::Null)],
    vec![],
  );
  assert!(row.is_ok());
}

#[test]
fn a_click_calls_the_callback_with_the_event() {
  let calls = Arc::new(Mutex::new(Vec::new()));
  let seen = calls.clone();
  let handler = DynCallback::new(move |event| {
    seen.lock().unwrap().push(event);
    DynValue::map([("stop_propagation", DynValue::Bool(true))])
  });
  let outer_clicks = Arc::new(AtomicUsize::new(0));
  let outer = outer_clicks.clone();
  let outer_handler = DynCallback::new(move |_| {
    outer.fetch_add(1, Ordering::SeqCst);
    DynValue::Null
  });
  let button = build(
    "Rect",
    vec![
      ("width", number(50.0)),
      ("height", number(20.0)),
      ("on_click", DynValue::Callback(handler)),
    ],
    vec![],
  )
  .unwrap();
  let root = build(
    "Column",
    vec![("on_click", DynValue::Callback(outer_handler))],
    vec![button],
  )
  .unwrap();
  let (mut app, mut tree) = show(root);

  tree.mouse_down(10.0, 5.0, MouseButton::Left);
  tree.mouse_up(10.0, 5.0, MouseButton::Left);
  tree.pass_headless(&mut app);

  let calls = calls.lock().unwrap();
  assert_eq!(calls.len(), 1);
  let event = &calls[0];
  assert_eq!(event.get("button"), Some(&text("left")));
  assert_eq!(event.get("x"), Some(&number(10.0)));
  assert_eq!(event.get("pointer"), Some(&text("mouse")));
  assert_eq!(outer_clicks.load(Ordering::SeqCst), 0, "the answer stopped the event");
}

#[test]
fn a_key_handler_gets_the_key() {
  let keys = Arc::new(Mutex::new(Vec::new()));
  let seen = keys.clone();
  let handler = DynCallback::new(move |event| {
    if let Some(DynValue::String(key)) = event.get("key") {
      seen.lock().unwrap().push(key.to_string());
    }
    DynValue::Null
  });
  let field = build(
    "Rect",
    vec![
      ("width", number(50.0)),
      ("height", number(20.0)),
      ("focusable", DynValue::Bool(true)),
      ("tab_index", number(0.0)),
      ("on_key_down", DynValue::Callback(handler)),
    ],
    vec![],
  )
  .unwrap();
  let (mut app, mut tree) = show(field);
  tree.key_down("Tab".into(), "Tab".into(), false, false, false);
  tree.key_down("a".into(), "KeyA".into(), false, false, false);
  tree.pass_headless(&mut app);
  // Tab, which brought the focus, reaches it too: that is lurq's focus, not the binding's.
  assert_eq!(keys.lock().unwrap().last().map(String::as_str), Some("a"));
}

#[test]
fn a_hovered_style_paints_while_the_pointer_is_over() {
  let rect = build(
    "Rect",
    vec![
      ("width", number(40.0)),
      ("height", number(40.0)),
      ("background", text("#111111")),
      ("hovered_style", DynValue::map([("background", text("#eeeeee"))])),
    ],
    vec![],
  )
  .unwrap();
  let (mut app, mut tree) = show(rect);
  assert_eq!(fills(&tree)[0].4, Color::from_hex("#111111"));
  tree.mouse_move(20.0, 20.0);
  tree.pass_headless(&mut app);
  assert_eq!(fills(&tree)[0].4, Color::from_hex("#eeeeee"));
}

#[test]
fn the_tables_describe_what_applies() {
  let modifiers = dynamic::modifiers();
  let names: HashSet<_> = modifiers.iter().map(|modifier| modifier.name).collect();
  assert_eq!(names.len(), modifiers.len(), "no modifier twice");
  for modifier in modifiers {
    // Every modifier in the table is applied by name: a wrong value is its own error, not an unknown name.
    let mut element = label("x");
    let wrong = if matches!(modifier.ty, DynType::Bool) {
      number(1.0)
    } else {
      DynValue::Bool(true)
    };
    match element.set_dynamic(modifier.name, wrong) {
      Err(DynError::Value { modifier: name, .. }) => assert!(name.starts_with(modifier.name), "{name}"),
      other => panic!("{}: {other:?}", modifier.name),
    }
  }
  for intrinsic in dynamic::intrinsics() {
    let own: HashSet<_> = intrinsic.props.iter().map(|prop| prop.name).collect();
    assert_eq!(
      own.len(),
      intrinsic.props.len(),
      "{}: no property twice",
      intrinsic.name
    );
    assert!(dynamic::intrinsic(intrinsic.name).is_some());
  }
}

#[test]
fn a_threads_own_timeout_and_frame_run_in_a_tree_without_a_component_of_theirs() {
  let (mut app, mut tree) = show(label("nothing of theirs"));
  let now = lurq::time::Instant::now();
  tree.set_timer_clock(Some(now));
  let fired = Arc::new(AtomicUsize::new(0));
  let counted = fired.clone();
  let timeout = dynamic::thread_timeout(move || {
    counted.fetch_add(1, Ordering::SeqCst);
  });
  assert!(!timeout.is_active(), "made stopped");
  dynamic::arm(&timeout, std::time::Duration::from_millis(10));
  tree.tick_timers_at(now + std::time::Duration::from_millis(5));
  assert_eq!(fired.load(Ordering::SeqCst), 0);
  tree.tick_timers_at(now + std::time::Duration::from_millis(10));
  tree.tick_timers_at(now + std::time::Duration::from_millis(20));
  assert_eq!(fired.load(Ordering::SeqCst), 1, "a timeout fires once");

  let ran = Arc::new(AtomicUsize::new(0));
  let counted = ran.clone();
  let frame = dynamic::thread_frame(move |_| counted.fetch_add(1, Ordering::SeqCst) < 1);
  for _ in 0..3 {
    tree.pass_headless(&mut app);
  }
  assert_eq!(
    ran.load(Ordering::SeqCst),
    2,
    "it runs in each frame until it says no more"
  );
  assert!(!frame.is_active());

  drop(timeout);
  tree.tick_timers_at(now + std::time::Duration::from_millis(30));
  assert_eq!(fired.load(Ordering::SeqCst), 1, "a dropped timeout is gone");
}

#[test]
fn every_modifier_of_lurqs_nodes_is_in_the_table_generated_from_them() {
  let names: HashSet<&str> = dynamic::modifiers().iter().map(|modifier| modifier.name).collect();
  assert!(
    names.len() > 200,
    "the table is generated from NodeUpdate: {} modifiers",
    names.len()
  );
  for name in [
    "transition",
    "box_shadow",
    "background_gradient",
    "transform",
    "on_scroll",
    "on_pinch",
    "text_shadow",
    "focus_group",
    "glass",
    "scrollbar",
    "outline",
    "sticky",
  ] {
    assert!(names.contains(name), "{name} is in the table");
  }
  for skipped in ["child", "grid_cell", "with_scroll_state"] {
    assert!(!names.contains(skipped), "{skipped} is the engine's own");
  }
  let element = build(
    "Column",
    vec![
      (
        "transition",
        DynValue::map([("duration", number(150.0)), ("easing", text("ease_out"))]),
      ),
      (
        "box_shadow",
        DynValue::map([
          ("offset_y", number(2.0)),
          ("blur", number(8.0)),
          ("color", text("#00000040")),
        ]),
      ),
      (
        "background_gradient",
        DynValue::map([
          ("angle", number(90.0)),
          (
            "stops",
            DynValue::Array(vec![
              text("#ff0000"),
              DynValue::Array(vec![text("#0000ff"), number(1.0)]),
            ]),
          ),
        ]),
      ),
      (
        "transform",
        DynValue::map([("rotate", number(45.0)), ("scale", number(2.0))]),
      ),
      ("on_scroll", DynValue::Callback(DynCallback::new(|_| DynValue::Null))),
      ("offset", DynValue::Array(vec![number(4.0), number(8.0)])),
    ],
    vec![],
  );
  assert!(element.is_ok(), "{:?}", element.err());
  let wrong = build(
    "Column",
    vec![("transition", DynValue::map([("speed", number(1.0))]))],
    vec![],
  )
  .fails();
  assert!(wrong.to_string().contains("speed"), "{wrong}");
}

#[test]
fn the_design_systems_components_are_built_by_name_from_their_own_setters() {
  let coverage = lurq::ui::dynamic_coverage();
  let mut report = String::new();
  let mut skipped = 0;
  for (name, generated, left, skips) in &coverage {
    // Built by name: generated from its setters, or written in lurq::dynamic (a control bound to a signal).
    let built = *generated || dynamic::intrinsic(name).is_some();
    skipped += skips.len();
    let whole = skips.iter().any(|(setter, _)| *setter == "new");
    // A component written in lurq::dynamic reads what it reads: its generated table is not the one used.
    let left: Vec<&str> = if *generated { left.clone() } else { Vec::new() };
    if !(built || whole) || !left.is_empty() {
      report.push_str(&format!(
        "{name}{}: {}\n",
        if built || whole { "" } else { " (not built)" },
        left.join(", ")
      ));
    }
  }
  println!(
    "{} components, {skipped} setters skipped with their reasons",
    coverage.len()
  );
  assert!(
    report.is_empty(),
    "every component is built by name and every setter is read or skipped with why; a setter whose types have no \
     conversion is left out until one is written (lurq::dynamic::FromDyn, ToDyn):\n{report}"
  );
}

/// What of the design system a binding does not build by name, and why: none but what Rust alone holds.
const NOT_BUILT: &[(&str, &str)] = &[("ToastAction", "it is a Button or a Link, each built by its own name")];

/// Every type of `lurq::ui` that becomes an element, found in its source (`impl From<X> for Element`): what a binding
/// builds by name. It is found from the files, not from what is annotated, so that a component nothing generates is
/// seen.
fn ui_elements() -> Vec<String> {
  fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
      let path = entry.path();
      if path.is_dir() {
        walk(&path, found);
      } else if path.extension().is_some_and(|extension| extension == "rs") {
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text.lines().filter(|line| line.starts_with("impl")) {
          let Some((head, _)) = line.split_once(" for ") else {
            continue;
          };
          let tail = &line[head.len() + 5..];
          if !(tail.starts_with("Element ")
            || tail.starts_with("crate::node::Element ")
            || tail.starts_with("Element{"))
          {
            continue;
          }
          let Some(at) = head.rfind("From<") else { continue };
          let name: String = head[at + 5..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
          if name.starts_with(|c: char| c.is_ascii_uppercase()) && !found.contains(&name) {
            found.push(name);
          }
        }
      }
    }
  }
  let mut found = Vec::new();
  walk(
    &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui"),
    &mut found,
  );
  found.sort();
  found
}

#[test]
fn every_element_of_the_design_system_is_built_by_name() {
  let elements = ui_elements();
  assert!(
    elements.len() > 150,
    "the scan found {} elements: {elements:?}",
    elements.len()
  );
  // An element of a feature this build has not is not here to build: the scan of the sources sees it all the same.
  let absent: &[&str] = if cfg!(feature = "markdown") {
    &[]
  } else {
    &["RichTextEditor"]
  };
  let missing: Vec<&String> = elements
    .iter()
    .filter(|name| dynamic::intrinsic(name).is_none() && !NOT_BUILT.iter().any(|(skipped, _)| skipped == name))
    .filter(|name| !absent.contains(&name.as_str()))
    .collect();
  assert!(
    missing.is_empty(),
    "{} of the design system's {} elements are not built by name: {missing:?}",
    missing.len(),
    elements.len()
  );
}

#[test]
fn lurqs_building_blocks_are_built_by_name_from_their_own_setters() {
  let mut report = String::new();
  for (name, built, left, _) in dynamic::building_block_coverage() {
    // Built: generated, and found by its name.
    let built = built && dynamic::intrinsic(name).is_some();
    if !built || !left.is_empty() {
      report.push_str(&format!(
        "{name}{}: {}\n",
        if built { "" } else { " (not built)" },
        left.join(", ")
      ));
    }
  }
  assert!(
    report.is_empty(),
    "lurq's building blocks left out of what a binding builds:\n{report}"
  );
}

#[test]
fn a_mirror_leaves_nothing_on_its_source_once_it_is_gone() {
  let source = lurq::core::Signal::new(1.0_f64);
  let before = source.observers_now();
  for _ in 0..3 {
    let mirror = dynamic::mirror(
      source.clone(),
      "leak-test",
      |n: &f64| Some(*n as i64),
      |n: &i64| Some(*n as f64),
    )
    .expect("a number mirrors");
    source.set(2.0);
    assert_eq!(mirror.get(), 2);
    source.set(1.0);
  }
  assert_eq!(source.observers_now(), before);
}
