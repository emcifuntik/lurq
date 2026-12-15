#![cfg(feature = "compiler")]
//! Stage 5 of design/js-bindings.md, §4.3 and §4.5: what a Rust app gives JS from the module `"app"`. Data copied
//! each way by the derives, functions (and async ones as promises), one living object with its methods, a class JS
//! makes instances of, a Rust component placed from JSX, and the TypeScript of all of it.

use std::{
  future::Future,
  pin::Pin,
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context as TaskContext, Poll, Waker},
  time::{Duration, Instant},
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Column, Text},
  core::Signal,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Callback, Js, Runtime};

type Lines = Arc<Mutex<Vec<String>>>;

#[derive(Clone, Debug, PartialEq, lurq_js::FromJs, lurq_js::IntoJs)]
struct Note {
  title: String,
  body: String,
  pinned: bool,
  word_count: Option<u32>,
  mood: Mood,
}

#[derive(Clone, Copy, Debug, PartialEq, lurq_js::FromJs, lurq_js::IntoJs)]
enum Mood {
  Calm,
  InAHurry,
}

#[derive(Debug)]
struct Full;

impl std::fmt::Display for Full {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str("the disk is full")
  }
}

/// A service the app keeps a clone of: its state in a signal and an `Arc`.
#[derive(Clone)]
struct Db {
  notes: Arc<Mutex<Vec<Note>>>,
  count: Signal<f64>,
  label: Arc<Mutex<String>>,
}

#[lurq_js::methods]
impl Db {
  fn save(&self, note: Note) -> Result<u64, Full> {
    let mut notes = self.notes.lock().unwrap();
    if note.title == "too much" {
      return Err(Full);
    }
    notes.push(note);
    self.count.set(notes.len() as f64);
    Ok(notes.len() as u64)
  }

  async fn find(&self, title: String) -> Option<Note> {
    let notes = self.notes.clone();
    Later::after(Duration::from_millis(5)).await;
    notes.lock().unwrap().iter().find(|note| note.title == title).cloned()
  }

  fn rename(&mut self, label: String, then: Option<Callback>) {
    *self.label.lock().unwrap() = label;
    if let Some(then) = then {
      then.call(lurq::dynamic::DynValue::Null);
    }
  }

  #[get]
  fn count(&self) -> Signal<f64> {
    self.count.clone()
  }

  #[get]
  fn label(&self) -> String {
    self.label.lock().unwrap().clone()
  }

  #[set]
  fn set_label(&mut self, label: String) {
    *self.label.lock().unwrap() = label;
  }

  #[js(skip)]
  #[allow(dead_code)]
  fn for_rust_alone(&self) -> usize {
    0
  }
}

static DROPPED: AtomicUsize = AtomicUsize::new(0);

#[lurq_js::class]
struct Counter {
  step: f64,
  value: f64,
}

impl Drop for Counter {
  fn drop(&mut self) {
    DROPPED.fetch_add(1, Ordering::SeqCst);
  }
}

#[lurq_js::methods]
impl Counter {
  #[constructor]
  fn new(step: f64) -> Result<Self, String> {
    if step <= 0.0 {
      return Err(format!("a step of {step} counts nothing"));
    }
    Ok(Self { step, value: 0.0 })
  }

  fn bump(&mut self) -> f64 {
    self.value += self.step;
    self.value
  }

  #[get]
  fn value(&self) -> f64 {
    self.value
  }

  #[static_method]
  fn units() -> Vec<String> {
    vec!["one".into(), "ten".into()]
  }
}

/// A class whose instances pass between Rust and JS.
#[derive(Debug)]
#[lurq_js::class]
struct Take {
  name: String,
  seconds: f64,
}

#[lurq_js::methods]
impl Take {
  #[constructor]
  fn new(name: String, seconds: f64) -> Self {
    Self { name, seconds }
  }

  #[get]
  fn name(&self) -> String {
    self.name.clone()
  }

  #[get]
  fn seconds(&self) -> f64 {
    self.seconds
  }

  fn longer(&self, other: &Take) -> bool {
    self.seconds > other.seconds
  }

  fn append(&mut self, other: &Take) {
    self.name = format!("{}+{}", self.name, other.name);
    self.seconds += other.seconds;
  }

  fn copy(&self) -> Take {
    Take {
      name: self.name.clone(),
      seconds: self.seconds,
    }
  }
}

/// A Rust component JS places.
#[derive(Clone, PartialEq, lurq_js::FromJs)]
struct BadgeProps {
  label: String,
  count: Option<u32>,
}

struct Badge;

impl Component for Badge {
  type Props = BadgeProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Badge
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let props = ctx.props::<BadgeProps>();
    Text::new(&format!("[{} {}]", props.label, props.count.unwrap_or(0)))
  }
}

/// A future that ends once a thread says so.
struct Later(Arc<Mutex<(bool, Option<Waker>)>>);

impl Later {
  fn after(delay: Duration) -> Self {
    let state = Arc::new(Mutex::new((false, None::<Waker>)));
    let shared = state.clone();
    std::thread::spawn(move || {
      std::thread::sleep(delay);
      let mut state = shared.lock().unwrap();
      state.0 = true;
      if let Some(waker) = state.1.take() {
        waker.wake();
      }
    });
    Self(state)
  }
}

impl Future for Later {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<()> {
    let mut state = self.0.lock().unwrap();
    if state.0 {
      Poll::Ready(())
    } else {
      state.1 = Some(cx.waker().clone());
      Poll::Pending
    }
  }
}

struct Root;

impl Component for Root {
  type Props = bool;

  fn create(_ctx: &mut Ctx) -> Self {
    Root
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let shown = *ctx.props::<bool>();
    let column = Column::new();
    if shown {
      column.child(Js::new("screen.tsx", "Screen"))
    } else {
      column.child(Text::new("gone"))
    }
  }
}

fn db() -> Db {
  Db {
    notes: Arc::default(),
    count: Signal::new(0.0),
    label: Arc::new(Mutex::new("notes".into())),
  }
}

fn runtime(db: &Db) -> Runtime {
  Runtime::new()
    .function("add", |a: f64, b: f64| a + b)
    .function("shout", |note: Note| Note {
      title: note.title.to_uppercase(),
      ..note
    })
    .function("divide", |a: i32, b: i32| {
      if b == 0 {
        Err(String::from("division by zero"))
      } else {
        Ok(a / b)
      }
    })
    .function("explode", || -> u8 { panic!("on purpose") })
    .function("later", |word: String| async move {
      Later::after(Duration::from_millis(5)).await;
      format!("{word}, later")
    })
    .object("db", db.clone())
    .class::<Counter>("Counter")
    .class::<Take>("Take")
    .function("longest", |a: &Take, b: &Take| {
      if a.seconds >= b.seconds {
        a.name.clone()
      } else {
        b.name.clone()
      }
    })
    .function("trim", |take: &mut Take, by: f64| take.seconds -= by)
    .function("record", |name: String| Take { name, seconds: 2.0 })
    .component::<Badge>("Badge")
}

struct Screen {
  app: App,
  tree: Tree,
  lines: Lines,
}

impl Screen {
  fn show(runtime: Runtime, source: &str) -> Self {
    let lines = Lines::default();
    let seen = lines.clone();
    let mut app = App::new();
    runtime
      .module("screen.tsx", source)
      .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
      .install(&mut app);
    let mut tree = Tree::new();
    tree.mount_root::<Root>(&mut app, true);
    tree.pass_headless(&mut app);
    Self { app, tree, lines }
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
    self.tree.pass_headless(&mut self.app);
  }

  /// Turns on the wall clock until `lines` were logged, for what another thread finishes.
  fn until_logged(&mut self, lines: usize) -> Vec<String> {
    let started = Instant::now();
    while self.lines.lock().unwrap().len() < lines && started.elapsed() < Duration::from_secs(5) {
      self.tree.tick_timers();
      self.tree.pass_headless(&mut self.app);
      std::thread::sleep(Duration::from_millis(2));
    }
    self.take()
  }
}

#[test]
fn functions_take_and_give_data_and_throw_what_went_wrong() {
  let screen = Screen::show(
    runtime(&db()),
    r#"
      import { add, shout, divide, explode } from "app"
      const attempt = (f) => { try { return JSON.stringify(f()) } catch (error) { return `${error.name}: ${error.message}` } }
      export function Screen() {
        console.log(add(2, 3))
        console.log(attempt(() => shout({ title: "hi", body: "there", pinned: true, mood: "inAHurry" })))
        console.log(attempt(() => divide(7, 2)))
        console.log(attempt(() => divide(1, 0)))
        console.log(attempt(() => divide(1.5, 1)))
        console.log(attempt(() => shout({ title: "hi", body: 3 })))
        console.log(attempt(() => shout({ title: "hi", body: "", pinned: false, mood: "angry" })))
        console.log(attempt(() => explode()))
        return null
      }
    "#,
  );
  assert_eq!(
    screen.take(),
    [
      "5",
      r#"{"title":"HI","body":"there","pinned":true,"wordCount":null,"mood":"inAHurry"}"#,
      "3",
      "Error: division by zero",
      "TypeError: divide: argument 1: expected an integer that fits i32, got 1.5",
      "TypeError: shout: argument 1: body: expected a string, got a number",
      r#"TypeError: shout: argument 1: mood: expected "calm" or "inAHurry", got "angry""#,
      "Error: explode panicked: on purpose",
    ]
  );
}

#[test]
fn an_async_function_is_a_promise_settled_when_its_future_ends() {
  let mut screen = Screen::show(
    runtime(&db()),
    r#"
      import { later } from "app"
      export function Screen() {
        later("hello").then((text) => console.log(text))
        console.log("asked")
        return null
      }
    "#,
  );
  assert_eq!(screen.take(), ["asked"]);
  assert_eq!(screen.until_logged(1), ["hello, later"]);
}

#[test]
fn an_object_is_one_living_value_shared_with_the_app() {
  let db = db();
  let mut screen = Screen::show(
    runtime(&db),
    r#"
      import { Column, Text } from "lurq"
      import { db } from "app"
      export function Screen() {
        const save = () => {
          db.save({ title: "milk", body: "", pinned: false, mood: "calm" })
          try {
            db.save({ title: "too much", body: "", pinned: false, mood: "calm" })
          } catch (error) {
            console.log(error.message)
          }
          db.find("milk").then((note) => console.log(`found ${note.title}`))
        }
        const rename = () => {
          db.label = "groceries"
          console.log(db.label)
          db.rename("again", () => {
            try { db.rename("inside") } catch (error) { console.log(error.message) }
          })
        }
        return () => (
          <Column>
            <Text id="save" onClick={save}>{`${db.count.get()} notes`}</Text>
            <Text id="rename" onClick={rename}>rename</Text>
          </Column>
        )
      }
    "#,
  );
  assert_eq!(screen.texts()[0], "0 notes");
  screen.click("save");
  assert_eq!(screen.texts()[0], "1 notes", "the getter's signal renders what read it");
  assert_eq!(screen.take(), ["the disk is full"]);
  assert_eq!(screen.until_logged(1), ["found milk"]);
  assert_eq!(
    db.notes.lock().unwrap()[0].title,
    "milk",
    "the app's clone sees what JS saved"
  );

  screen.click("rename");
  assert_eq!(
    screen.take(),
    [
      "groceries",
      "db.rename: the value is in use: a call into it called it again"
    ]
  );
  assert_eq!(*db.label.lock().unwrap(), "again");
}

#[test]
fn a_class_makes_instances_dropped_when_js_frees_them() {
  let mut screen = Screen::show(
    runtime(&db()),
    r#"
      import { Counter } from "app"
      export function Screen() {
        const counter = new Counter(5)
        counter.bump()
        console.log(`${counter.bump()} ${counter.value} ${Counter.units().join(",")}`)
        try { new Counter(0) } catch (error) { console.log(error.message) }
        try { Counter.prototype.bump.call({}) } catch (error) { console.log(error.message) }
        try { Counter(1) } catch (error) { console.log(error.constructor.name) }
        // Held by the render while the component is mounted.
        return () => counter.value > 0 ? null : null
      }
    "#,
  );
  assert_eq!(
    screen.take(),
    [
      "10 10 one,ten",
      "new Counter: a step of 0 counts nothing",
      "Counter.bump is called on a Counter",
      "TypeError"
    ]
  );
  lurq_js::live_handles();
  assert_eq!(DROPPED.load(Ordering::SeqCst), 0, "the render holds the instance");
  screen.tree.update_root_props::<Root>(false);
  screen.tree.pass_headless(&mut screen.app);
  lurq_js::live_handles();
  assert_eq!(
    DROPPED.load(Ordering::SeqCst),
    1,
    "the instance was dropped with what held it"
  );
}

#[test]
fn instances_pass_between_rust_and_js_borrowed_kept_and_made() {
  let kept: Arc<Mutex<Vec<lurq_js::JsRef<Take>>>> = Arc::default();
  let (keeping, giving) = (kept.clone(), kept.clone());
  let runtime = runtime(&db())
    .function("keep", move |take: lurq_js::JsRef<Take>| {
      keeping.lock().unwrap().push(take)
    })
    .function("kept", move || giving.lock().unwrap()[0].clone());
  let screen = Screen::show(
    runtime,
    r#"
      import { Take, longest, trim, record, keep, kept } from "app"
      export function Screen() {
        const a = new Take("a", 3)
        const b = new Take("b", 5)
        console.log(longest(a, b))
        trim(b, 4)
        console.log(`${b.seconds}`)
        const c = record("c")
        console.log(`${c instanceof Take} ${c.name} ${a.longer(c)}`)
        a.append(b)
        console.log(`${a.name} ${a.seconds}`)
        try { a.append(a) } catch (error) { console.log(error.message) }
        try { longest(a, { name: "x" }) } catch (error) { console.log(`${error.constructor.name}: ${error.message}`) }
        keep(a)
        const copy = a.copy()
        console.log(`${kept() === a} ${copy instanceof Take} ${copy !== a} ${copy.name}`)
        return () => null
      }
    "#,
  );
  assert_eq!(
    screen.take(),
    [
      "b",
      "1",
      "true c true",
      "a+b 4",
      "Take.append: the value is in use: a call into it called it again",
      "TypeError: longest: argument 2: expected an instance of Take, got an object",
      "true true true a+b",
    ]
  );
  let kept = kept.lock().unwrap()[0].clone();
  assert_eq!(kept.with(|take| take.name.clone()), Ok("a+b".to_owned()));
  kept.with_mut(|take| take.name = "renamed".into()).unwrap();
  assert_eq!(kept.with(|take| take.seconds), Ok(4.0));
  let made = lurq_js::JsRef::new(Take::new("rust".into(), 1.0)).expect("made on the UI thread");
  assert_eq!(made.with(|take| take.name.clone()), Ok("rust".to_owned()));
  let other = std::thread::spawn(move || kept.with(|take| take.seconds))
    .join()
    .unwrap();
  assert!(
    matches!(other, Err(lurq_js::JsRefError::Unavailable(_))),
    "off the UI thread: {other:?}"
  );
  drop(screen);
}

#[test]
fn a_rust_component_is_placed_from_jsx_with_props_taken_by_its_derive() {
  let screen = Screen::show(
    runtime(&db()),
    r#"
      import { Column } from "lurq"
      import { Badge } from "app"
      export function Screen() {
        return (
          <Column>
            <Badge label="inbox" count={3} />
            <Badge label="sent" />
          </Column>
        )
      }
    "#,
  );
  assert_eq!(screen.texts(), ["[inbox 3]", "[sent 0]"]);

  let screen = Screen::show(
    runtime(&db()),
    r#"
      import { Badge } from "app"
      export function Screen() { return <Badge label={7} /> }
    "#,
  );
  assert_eq!(screen.texts()[1], "<Badge>: label: expected a string, got a number");
}

#[test]
fn the_types_of_the_app_module_are_written() {
  let types = runtime(&db()).types();
  for line in [
    "declare module \"app\" {",
    "  export interface Note {",
    "    wordCount?: number | null",
    "    mood: Mood",
    "  export type Mood = \"calm\" | \"inAHurry\"",
    "  export function add(arg1: number, arg2: number): number",
    "  export function shout(arg1: Note): Note",
    "  export function later(arg1: string): Promise<string>",
    "  export const db: {",
    "    save(note: Note): number",
    "    find(title: string): Promise<Note | null>",
    "    rename(label: string, then: ((value?: unknown) => unknown) | null): void",
    "    get count(): Signal<number>",
    "    set label(label: string)",
    "  export class Counter {",
    "    constructor(step: number)",
    "    static units(): string[]",
    "  export const Badge: (props: BadgeProps) => import(\"lurq\").LurqElement",
    "  export class Take {",
    "    longer(other: Take): boolean",
    "    append(other: Take): void",
    "    copy(): Take",
    "  export function longest(arg1: Take, arg2: Take): string",
    "  export function trim(arg1: Take, arg2: number): void",
    "  export function record(arg1: string): Take",
  ] {
    assert!(types.lines().any(|written| written == line), "{line:?} in\n{types}");
  }
  assert!(!types.contains("forRustAlone"), "{types}");
}

/// A service whose slow work runs on Tokio.
#[cfg(feature = "tokio")]
#[derive(Clone)]
struct Store;

#[cfg(feature = "tokio")]
#[lurq_js::methods]
impl Store {
  #[on_tokio]
  async fn slow(&self, word: String) -> String {
    format!("{word} on {}", std::thread::current().name().unwrap_or("?"))
  }
}

#[cfg(feature = "tokio")]
#[test]
fn futures_asked_for_tokio_run_there_and_settle_on_the_ui_thread() {
  let tokio = tokio::runtime::Builder::new_multi_thread()
    .worker_threads(1)
    .thread_name("tokio-worker")
    .build()
    .unwrap();
  let runtime = Runtime::new()
    .tokio(tokio.handle().clone())
    .function("where", || {
      lurq_js::on_tokio(async { std::thread::current().name().unwrap_or("?").to_owned() })
    })
    .function("boom", || {
      lurq_js::on_tokio(async {
        if std::thread::current().name().is_some() {
          panic!("on Tokio");
        }
        0u8
      })
    })
    .object("store", Store);
  let mut screen = Screen::show(
    runtime,
    r#"
      import { where, boom, store } from "app"
      export function Screen() {
        where().then((name) => console.log(`where: ${name}`))
        boom().catch((error) => console.log(`boom: ${error.message}`))
        store.slow("hi").then((text) => console.log(`slow: ${text}`))
        return () => null
      }
    "#,
  );
  let mut lines = screen.until_logged(3);
  lines.sort();
  assert_eq!(
    lines,
    [
      "boom: panicked: on Tokio",
      "slow: hi on tokio-worker",
      "where: tokio-worker"
    ]
  );
}
