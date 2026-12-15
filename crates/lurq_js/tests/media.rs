#![cfg(all(feature = "compiler", feature = "image"))]
//! design/js-bindings.md §15: pictures, videos and sounds in JS. A source is a file imported as a module, a path in
//! the module folder, bytes, or an address with its headers; lurq's loader reads it as for a Rust app.

use std::{
  path::PathBuf,
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx},
  components::Column,
  layout::quad::QuadContent,
  node::Element,
};
use lurq_js::{Js, Runtime};

const RED: &[u8] = include_bytes!("../../lurq/tests/assets/images/red_64x32.png");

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
    tree.mount_root::<Root>(&mut app, ());
    tree.pass_headless(&mut app);
    Self { app, tree, lines }
  }

  /// Turns on the wall clock until `lines` were logged: decoding and loading happen on other threads.
  fn until_logged(&mut self, lines: usize) -> Vec<String> {
    let started = Instant::now();
    while self.lines.lock().unwrap().len() < lines && started.elapsed() < Duration::from_secs(10) {
      lurq::images::wait_for_decoded_images(Duration::from_millis(20));
      self.tree.tick_timers();
      self.tree.tick_futures();
      self.tree.pass_headless(&mut self.app);
      std::thread::sleep(Duration::from_millis(2));
    }
    self.lines.lock().unwrap().clone()
  }

  fn bounds(&mut self, id: &str) -> (f32, f32) {
    let bounds = self
      .tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.bounds())
      .expect(id);
    (bounds.width, bounds.height)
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
}

/// A module folder of its own on disk, with `files` in it.
fn folder(files: &[(&str, &[u8])]) -> PathBuf {
  let dir = std::env::temp_dir().join(format!(
    "lurq_js_media_{}_{}",
    std::process::id(),
    std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .unwrap()
      .as_nanos()
  ));
  std::fs::create_dir_all(&dir).unwrap();
  for (name, bytes) in files {
    std::fs::write(dir.join(name), bytes).unwrap();
  }
  dir
}

#[test]
fn a_picture_shows_a_file_imported_as_a_module() {
  let mut screen = Screen::show(
    Runtime::new().asset("images/red.png", RED),
    r#"
      import { Picture } from "lurq"
      import red from "./images/red.png"
      export function Screen() {
        return <Picture id="red" src={red} width={128} label="red" onLoad={() => console.log("loaded")} />
      }
    "#,
  );
  assert_eq!(screen.until_logged(1), ["loaded"]);
  assert_eq!(
    screen.bounds("red"),
    (128.0, 64.0),
    "its height follows the pixels' ratio"
  );
}

#[test]
fn a_picture_reads_a_path_from_the_module_folder_and_tells_what_is_missing() {
  let dir = folder(&[("red.png", RED)]);
  let mut screen = Screen::show(
    Runtime::new().modules(&dir),
    r#"
      import { Column, Picture } from "lurq"
      export function Screen() {
        return (
          <Column>
            <Picture src="red.png" width={64} onLoad={() => console.log("found")} />
            <Picture src="gone.png" width={64} onError={(why) => console.log(`missing: ${why.kind}`)} />
          </Column>
        )
      }
    "#,
  );
  let mut lines = screen.until_logged(2);
  lines.sort();
  assert_eq!(lines, ["found", "missing: not_found"]);
  std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_picture_shows_bytes_js_has() {
  let mut screen = Screen::show(
    Runtime::new().function("redBytes", || RED.to_vec()),
    r#"
      import { Picture } from "lurq"
      import { redBytes } from "app"
      export function Screen() {
        const bytes = new Uint8Array([0, 0, ...redBytes()]).subarray(2)
        return <Picture id="red" src={bytes} width={64} onLoad={() => console.log("decoded")} />
      }
    "#,
  );
  assert_eq!(screen.until_logged(1), ["decoded"]);
  assert_eq!(screen.bounds("red"), (64.0, 32.0));
}

#[test]
fn a_file_that_is_not_there_fails_its_import() {
  let screen = Screen::show(
    Runtime::new(),
    r#"
      import { Picture } from "lurq"
      import gone from "./gone.png"
      export function Screen() { return <Picture src={gone} /> }
    "#,
  );
  let texts = screen.texts();
  assert!(
    texts.iter().any(|text| text.contains("gone.png")),
    "the error box names the file: {texts:?}"
  );
}

#[test]
fn a_wrong_source_names_what_a_source_is() {
  let screen = Screen::show(
    Runtime::new(),
    r#"
      import { Picture } from "lurq"
      export function Screen() { return <Picture src={42} /> }
    "#,
  );
  let texts = screen.texts();
  assert!(
    texts
      .iter()
      .any(|text| text.contains("src: expected an address, a path, bytes")),
    "{texts:?}"
  );
}

/// A server on this machine that answers `/red.png` with the picture when the request has `Authorization: Bearer
/// secret`, and with 401 otherwise.
#[cfg(feature = "fetch")]
fn picture_server(connections: usize) -> u16 {
  use std::io::{Read, Write};
  let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
  let port = server.local_addr().unwrap().port();
  std::thread::spawn(move || {
    for stream in server.incoming().take(connections) {
      let mut stream = stream.unwrap();
      let mut request = Vec::new();
      let mut chunk = [0u8; 4096];
      while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).unwrap();
        if read == 0 {
          break;
        }
        request.extend_from_slice(&chunk[..read]);
      }
      let head = String::from_utf8_lossy(&request).to_ascii_lowercase();
      let (status, body): (&str, &[u8]) = if head.contains("authorization: bearer secret") {
        ("200 OK", RED)
      } else {
        ("401 Unauthorized", b"no")
      };
      let mut answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
      )
      .into_bytes();
      answer.extend_from_slice(body);
      stream.write_all(&answer).ok();
    }
  });
  port
}

#[cfg(feature = "fetch")]
#[test]
fn a_picture_at_an_address_goes_with_its_headers() {
  let port = picture_server(2);
  let source = r#"
      import { Column, Picture } from "lurq"
      const url = "http://127.0.0.1:PORT/red.png"
      export function Screen() {
        return (
          <Column>
            <Picture src={{ url, headers: { Authorization: "Bearer secret" } }} width={64}
              onLoad={() => console.log("let in")} />
            <Picture src={`${url}?anonymous`} width={64} onError={(why) => console.log(`kept out: ${why.kind} ${why.status}`)} />
          </Column>
        )
      }
    "#
  .replace("PORT", &port.to_string());
  let mut screen = Screen::show(Runtime::new(), &source);
  let mut lines = screen.until_logged(2);
  lines.sort();
  assert_eq!(lines, ["kept out: server 401", "let in"]);
}

#[cfg(feature = "media")]
mod played {
  use lurq::{core::MediaInfo, media::drive_media};

  use super::*;

  #[test]
  fn a_video_tells_what_it_opened_plays_while_its_signal_says_so_and_ends() {
    let medias = drive_media();
    let mut screen = Screen::show(
      Runtime::new().asset("clip.mp4", &b"not decoded: the test drives it"[..]),
      r#"
        import { Column, Text, Video } from "lurq"
        import clip from "./clip.mp4"
        export function Screen(ctx) {
          const playing = ctx.signal(true)
          return () => (
            <Column>
              <Video id="clip" src={clip} playing={playing} looped={false}
                onLoad={(info) => console.log(`opened ${info.duration}s ${info.width}x${info.height} ${info.sound}`)}
                onEnded={() => { console.log("ended"); playing.set(false) }} />
              <Text>{playing.get() ? "playing" : "stopped"}</Text>
            </Column>
          )
        }
      "#,
    );
    assert_eq!(medias.count(), 1, "the video opened its source");
    let clip = medias.last();
    clip.open(MediaInfo {
      duration: Some(3.0),
      size: Some((640, 360)),
      sound: true,
    });
    assert_eq!(screen.until_logged(1), ["opened 3s 640x360 true"]);
    screen.tree.pass_headless(&mut screen.app);
    assert!(clip.playing(), "a signal that is true plays it");
    clip.end();
    assert_eq!(screen.until_logged(2)[1], "ended");
    screen.tree.pass_headless(&mut screen.app);
    assert!(screen.texts().contains(&"stopped".to_owned()));
  }

  #[test]
  fn a_sound_is_held_by_the_app_and_says_why_it_failed() {
    let medias = drive_media();
    let mut screen = Screen::show(
      Runtime::new().asset("night.mp3", &b"not decoded: the test drives it"[..]),
      r#"
        import { AudioPlayer } from "lurq"
        export function Screen(ctx) {
          const playing = ctx.signal(false)
          return () => (
            <AudioPlayer src="night.mp3" title="Night" playing={playing.get()}
              onPlayingChange={(next) => playing.set(next)}
              onError={(why) => console.log(`${why.kind}: ${why.message}`)} />
          )
        }
      "#,
    );
    let sound = medias.last();
    sound.fail(lurq::core::MediaError::NotFound);
    assert_eq!(screen.until_logged(1), ["not_found: Not found"]);
  }
}
