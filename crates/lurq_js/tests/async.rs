#![cfg(feature = "compiler")]
//! Stage 5 of design/js-bindings.md: JS that runs later. The timer globals and `ctx`'s timers on lurq's timer clock,
//! promises drained after every turn, `ctx.future`, `futureAction` and `stream`, `requestAnimationFrame`, and
//! `fetch` against a server on this machine.

use std::{
  sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
  },
  time::{Duration, Instant},
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton},
  components::{Column, Text},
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
    Column::new().child(Js::new("screen.tsx", "Screen"))
  }
}

struct Screen {
  app: App,
  tree: Tree,
  lines: Lines,
  now: Instant,
}

impl Screen {
  fn show(source: &str) -> Self {
    let lines = Lines::default();
    let seen = lines.clone();
    let mut app = App::new();
    Runtime::new()
      .module("screen.tsx", source)
      .console(move |_, text| seen.lock().unwrap().push(text.to_owned()))
      .install(&mut app);
    let mut tree = Tree::new();
    let now = Instant::now();
    tree.set_timer_clock(Some(now));
    tree.mount_root::<Root>(&mut app, ());
    tree.pass_headless(&mut app);
    Self { app, tree, lines, now }
  }

  /// Moves the timer clock on by `ms` and fires what is due, then draws.
  fn wait(&mut self, ms: u64) {
    self.now += Duration::from_millis(ms);
    self.tree.set_timer_clock(Some(self.now));
    self.tree.tick_timers_at(self.now);
    self.tree.pass_headless(&mut self.app);
  }

  /// Turns until `done` holds of the texts, for at most ten seconds of the wall clock: for what another thread does
  /// (a connection refused takes Windows two seconds). On the wall clock: the test's clock is its thread's, and
  /// another thread arms the runtime's timer by the wall clock.
  fn until(&mut self, done: impl Fn(&[String]) -> bool) -> Vec<String> {
    let started = Instant::now();
    self.tree.set_timer_clock(None);
    loop {
      self.tree.tick_timers();
      self.tree.pass_headless(&mut self.app);
      let texts = self.texts();
      if done(&texts) || started.elapsed() > Duration::from_secs(10) {
        return texts;
      }
      std::thread::sleep(Duration::from_millis(5));
    }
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

  fn lines(&self) -> Vec<String> {
    self.lines.lock().unwrap().clone()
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
}

#[test]
fn set_timeout_runs_once_its_delay_passed_and_clear_timeout_stops_one() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const shown = ctx.signal("waiting")
        setTimeout((word) => shown.set(word), 100, "fired")
        const cleared = setTimeout(() => shown.set("cleared one fired"), 50)
        clearTimeout(cleared)
        return () => <Text>{shown.get()}</Text>
      }
    "#,
  );
  assert_eq!(screen.texts(), ["waiting"]);
  screen.wait(60);
  assert_eq!(screen.texts(), ["waiting"], "the cleared timeout does not fire");
  screen.wait(50);
  assert_eq!(screen.texts(), ["fired"], "with the argument it was given");
}

#[test]
fn set_interval_repeats_until_it_is_cleared() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const count = ctx.signal(0)
        const id = setInterval(() => {
          count.update((n) => n + 1)
          if (count.getUntracked() === 3) clearInterval(id)
        }, 10)
        return () => <Text>{`ticks ${count.get()}`}</Text>
      }
    "#,
  );
  for _ in 0..5 {
    screen.wait(10);
  }
  assert_eq!(screen.texts(), ["ticks 3"]);
}

#[test]
fn promise_continuations_and_microtasks_run_before_the_turn_ends() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const shown = ctx.signal("none")
        const click = async () => {
          await Promise.resolve()
          queueMicrotask(() => console.log("microtask"))
          shown.set("after await")
        }
        return () => <Text id="go" onClick={click}>{shown.get()}</Text>
      }
    "#,
  );
  screen.click("go");
  assert_eq!(screen.texts(), ["after await"]);
  assert_eq!(screen.lines(), ["microtask"]);
}

#[test]
fn ctx_timers_belong_to_the_component_and_start_when_told() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const count = ctx.signal(0)
        const once = ctx.createTimeout(30, () => count.update((n) => n + 100))
        const every = ctx.createInterval(10, () => count.update((n) => n + 1))
        every.start()
        const go = () => {
          console.log(`before ${once.isActive()}`)
          once.start()
          console.log(`after ${once.isActive()}`)
        }
        return () => <Text id="go" onClick={go}>{`count ${count.get()}`}</Text>
      }
    "#,
  );
  screen.wait(10);
  screen.wait(10);
  assert_eq!(screen.texts(), ["count 2"]);
  screen.click("go");
  assert_eq!(screen.lines(), ["before false", "after true"]);
  screen.wait(30);
  assert_eq!(
    screen.texts(),
    ["count 103"],
    "the interval ran once more, at the same tick as the timeout"
  );
}

#[test]
fn a_future_follows_its_promise_and_runs_again_when_a_signal_it_read_changes() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      const later = (ms, value) => new Promise((resolve) => setTimeout(() => resolve(value), ms))
      export function Screen(ctx) {
        const id = ctx.signal(1)
        const user = ctx.future(() => {
          const which = id.get()
          return later(50, `user ${which}`)
        })
        return () => {
          const { status, data } = user.get()
          return <Text id="next" onClick={() => id.update((n) => n + 1)}>{`${status} ${data ?? "-"}`}</Text>
        }
      }
    "#,
  );
  assert_eq!(screen.texts(), ["pending -"]);
  screen.wait(50);
  assert_eq!(screen.texts(), ["fulfilled user 1"]);
  screen.click("next");
  assert_eq!(
    screen.texts(),
    ["pending user 1"],
    "the last data is kept while the next run is pending"
  );
  screen.wait(50);
  assert_eq!(screen.texts(), ["fulfilled user 2"]);
}

#[test]
fn a_future_action_runs_when_asked_and_a_rejection_keeps_the_last_data() {
  let mut screen = Screen::show(
    r#"
      import { Column, Text } from "lurq"
      export function Screen(ctx) {
        let calls = 0
        const save = ctx.futureAction(async (word) => {
          calls += 1
          if (calls === 2) throw new Error("disk full")
          return word
        })
        return () => {
          const { status, data, error } = save.get()
          return (
            <Column>
              <Text id="save" onClick={() => save.run("hello").catch(() => {})}>{`${status} ${data ?? "-"}`}</Text>
              <Text>{error ? error.message : "no error"}</Text>
            </Column>
          )
        }
      }
    "#,
  );
  assert_eq!(screen.texts(), ["idle -", "no error"]);
  screen.click("save");
  assert_eq!(screen.texts(), ["fulfilled hello", "no error"]);
  screen.click("save");
  assert_eq!(screen.texts(), ["rejected hello", "disk full"]);
}

#[test]
fn a_stream_shows_each_value_its_async_iterator_gives() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      const later = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
      export function Screen(ctx) {
        const ticks = ctx.stream(async function* () {
          for (let n = 1; n <= 3; n++) {
            await later(10)
            yield n
          }
        })
        return () => <Text>{`${ticks.get().status} ${ticks.get().data ?? 0}`}</Text>
      }
    "#,
  );
  assert_eq!(screen.texts(), ["pending 0"]);
  screen.wait(10);
  assert_eq!(screen.texts(), ["fulfilled 1"]);
  screen.wait(10);
  screen.wait(10);
  assert_eq!(screen.texts(), ["fulfilled 3"]);
}

/// A JS component placed from Rust while `shown` holds.
struct Switch;

#[derive(Clone)]
struct Shown(Signal<bool>);

impl PartialEq for Shown {
  fn eq(&self, _: &Self) -> bool {
    true
  }
}

impl Component for Switch {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Switch
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let column = Column::new().child(Text::new("Rust"));
    if ctx.props::<Shown>().0.get() {
      column.child(Js::new("screen.tsx", "Screen"))
    } else {
      column
    }
  }
}

#[test]
fn timers_and_frames_run_with_no_js_component_mounted() {
  let ticks = Arc::new(AtomicUsize::new(0));
  let frames = Arc::new(AtomicUsize::new(0));
  let mut app = App::new();
  let (counted_ticks, counted_frames) = (ticks.clone(), frames.clone());
  Runtime::new()
    .module(
      "screen.tsx",
      r#"
        import { Text } from "lurq"
        import { tick, frame } from "app"
        setInterval(() => tick(), 10)
        const step = () => { if (frame() < 3) requestAnimationFrame(step) }
        export function Screen() {
          return <Text id="go" onClick={() => requestAnimationFrame(step)}>js</Text>
        }
      "#,
    )
    .function("tick", move || {
      counted_ticks.fetch_add(1, Ordering::Relaxed);
    })
    .function("frame", move || counted_frames.fetch_add(1, Ordering::Relaxed) + 1)
    .install(&mut app);
  let shown = Signal::new(true);
  let mut tree = Tree::new();
  let mut now = Instant::now();
  tree.set_timer_clock(Some(now));
  tree.mount_root::<Switch>(&mut app, Shown(shown.clone()));
  tree.pass_headless(&mut app);
  let bounds = tree.get_element_by_id_mut("go").and_then(|go| go.bounds()).expect("go");
  tree.mouse_down(bounds.x + 1.0, bounds.y + 1.0, MouseButton::Left);
  tree.mouse_up(bounds.x + 1.0, bounds.y + 1.0, MouseButton::Left);
  shown.set(false);
  tree.pass_headless(&mut app);
  assert!(tree.get_element_by_id_mut("go").is_none(), "the JS component is gone");
  for _ in 0..3 {
    now += Duration::from_millis(10);
    tree.set_timer_clock(Some(now));
    tree.tick_timers_at(now);
    tree.pass_headless(&mut app);
  }
  assert_eq!(
    ticks.load(Ordering::Relaxed),
    3,
    "the interval runs on with no JS component"
  );
  assert_eq!(
    frames.load(Ordering::Relaxed),
    3,
    "each frame runs the callback it asked for, three times"
  );
}

#[test]
fn request_animation_frame_runs_once_in_the_next_frame() {
  let mut screen = Screen::show(
    r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const frames = ctx.signal(0)
        const step = (time) => {
          if (typeof time !== "number") throw new Error("no time")
          frames.update((n) => n + 1)
          if (frames.getUntracked() < 3) requestAnimationFrame(step)
        }
        return () => <Text id="go" onClick={() => requestAnimationFrame(step)}>{`frames ${frames.get()}`}</Text>
      }
    "#,
  );
  screen.click("go");
  for _ in 0..5 {
    screen.tree.pass_headless(&mut screen.app);
  }
  assert_eq!(screen.texts(), ["frames 3"]);
}

#[cfg(feature = "fetch")]
#[test]
fn fetch_gets_a_response_from_another_thread() {
  use std::io::{Read, Write};
  let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let port = server.local_addr().unwrap().port();
  std::thread::spawn(move || {
    for stream in server.incoming().take(2) {
      let mut stream = stream.unwrap();
      let mut request = [0u8; 4096];
      let read = stream.read(&mut request).unwrap();
      let request = String::from_utf8_lossy(&request[..read]).into_owned();
      let (status, body) = if request.starts_with("GET /todos") {
        ("200 OK", r#"[{"title":"milk"},{"title":"bread"}]"#)
      } else {
        ("404 Not Found", "nothing here")
      };
      let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nX-Test: yes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
      );
      stream.write_all(answer.as_bytes()).unwrap();
    }
  });
  let source = r#"
      import { Column, Text } from "lurq"
      export function Screen(ctx) {
        const todos = ctx.future(async () => {
          const response = await fetch("http://127.0.0.1:PORT/todos")
          if (response.headers.get("x-test") !== "yes") throw new Error("no header")
          return (await response.json()).map((todo) => todo.title).join(", ")
        })
        const missing = ctx.future(async () => {
          const response = await fetch("http://127.0.0.1:PORT/none")
          return `${response.status} ${response.ok}`
        })
        return () => (
          <Column>
            <Text>{todos.get().data ?? todos.get().status}</Text>
            <Text>{missing.get().data ?? missing.get().status}</Text>
          </Column>
        )
      }
    "#
  .replace("PORT", &port.to_string());
  let mut screen = Screen::show(&source);
  let texts = screen.until(|texts| texts.iter().all(|text| text != "pending"));
  assert_eq!(texts, ["milk, bread", "404 false"]);
}

#[cfg(feature = "fetch")]
#[test]
fn a_fetch_that_cannot_connect_rejects() {
  let port = {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    server.local_addr().unwrap().port()
  };
  let source = r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const page = ctx.future(() => fetch("http://127.0.0.1:PORT/").catch((error) => {
          console.log(error.message.split(":")[0])
          throw error
        }))
        return () => <Text>{page.get().error ? "failed" : page.get().status}</Text>
      }
    "#
  .replace("PORT", &port.to_string());
  let mut screen = Screen::show(&source);
  let texts = screen.until(|texts| texts != ["pending"]);
  assert_eq!(texts, ["failed"]);
  assert_eq!(screen.lines(), ["fetch failed"]);
}

/// A server on this machine that answers `/bin` with bytes that are not UTF-8, and `/echo` with the body it was sent
/// and its `Content-Type` in `X-Got-Type`.
#[cfg(feature = "fetch")]
fn byte_server(connections: usize) -> u16 {
  use std::io::{Read, Write};
  let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let port = server.local_addr().unwrap().port();
  std::thread::spawn(move || {
    for stream in server.incoming().take(connections) {
      let mut stream = stream.unwrap();
      let mut request = Vec::new();
      let mut chunk = [0u8; 4096];
      // The head, then as much body as it says.
      let (head, body) = loop {
        let read = stream.read(&mut chunk).unwrap();
        request.extend_from_slice(&chunk[..read]);
        if let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") {
          let head = String::from_utf8_lossy(&request[..end]).into_owned();
          let length = head
            .lines()
            .find_map(|line| {
              line
                .to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|n| n.trim().parse::<usize>().unwrap())
            })
            .unwrap_or(0);
          while request.len() < end + 4 + length {
            let read = stream.read(&mut chunk).unwrap();
            request.extend_from_slice(&chunk[..read]);
          }
          break (head, request[end + 4..end + 4 + length].to_vec());
        }
      };
      let (body, got_type) = if head.starts_with("GET /bin") {
        (vec![0u8, 1, 2, 255, 254], String::from("none"))
      } else {
        let got_type = head
          .lines()
          .find_map(|line| {
            line
              .to_ascii_lowercase()
              .strip_prefix("content-type:")
              .map(|t| t.trim().to_owned())
          })
          .unwrap_or_else(|| "none".into());
        (body, got_type)
      };
      let mut answer = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nX-Got-Type: {got_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
      )
      .into_bytes();
      answer.extend_from_slice(&body);
      stream.write_all(&answer).unwrap();
    }
  });
  port
}

#[cfg(feature = "fetch")]
#[test]
fn fetch_carries_bytes_each_way_and_text_in_utf8() {
  let port = byte_server(4);
  let source = r#"
      import { Text } from "lurq"
      export function Screen(ctx) {
        const result = ctx.future(async () => {
          const url = "http://127.0.0.1:PORT"
          const lines = []
          const bin = await fetch(`${url}/bin`)
          lines.push([...new Uint8Array(await bin.arrayBuffer())].join(","))
          await bin.text().catch((error) => lines.push(error.constructor.name))
          const bytes = await fetch(`${url}/echo`, { method: "POST", body: new Uint8Array([7, 8, 9, 200]).subarray(1) })
          lines.push(`${[...(await bytes.bytes())].join(",")} ${bytes.headers.get("x-got-type")}`)
          const text = await fetch(`${url}/echo`, { method: "POST", body: "héllo ✓" })
          lines.push(`${await text.text()} ${text.headers.get("x-got-type")}`)
          const broken = await fetch(`${url}/bin`)
          lines.push(JSON.stringify(await broken.text()))
          return lines.join(" | ")
        })
        return () => <Text>{result.get().data ?? result.get().error?.message ?? result.get().status}</Text>
      }
    "#
  .replace("PORT", &port.to_string());
  let mut screen = Screen::show(&source);
  let texts = screen.until(|texts| texts != ["pending"]);
  assert_eq!(
    texts,
    [
      "0,1,2,255,254 | TypeError | 8,9,200 none | héllo ✓ text/plain;charset=utf-8 | \"\\u0000\\u0001\\u0002\u{fffd}\u{fffd}\""
    ]
  );
}
