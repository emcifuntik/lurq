//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::{
  io::{Read, Write},
  net::TcpListener,
  path::PathBuf,
  sync::{Arc, Mutex, mpsc},
  time::Duration,
};

use common::{Folder, Nowhere, answering, eval, open_with, site, site_with, start, within};
use lurq_browser_engine::{
  Button, Dialog, Engine, Fault, Input, Modifiers, Mouse, Opens, Page, PageEvent, PageOptions, Profile, Request, SignIn,
};
use rustls::pki_types::PrivatePkcs8KeyDer;
use serde_json::json;

const OPENER: &str = "<script>onmessage = said => document.title = said.data; \
                      onclick = () => begin(); window.begin = () => { window.child = open('/child', '', 'width=420,height=300'); return !!child }</script>";
const CHILD: &str =
  "<title>child</title><script>opener.postMessage('signed in as ' + (opener !== null), '*'); close()</script>";

fn popups() -> String {
  site_with(&[("/", OPENER), ("/child", CHILD)])
}

/// The page made for a window, the size it was asked for with, and whether a person asked.
type Opened = (Page, Option<(u32, u32)>, bool);

/// Answers a window with a page of `profile`, from another thread a little later.
fn opening(engine: &Engine, profile: Profile) -> (PageOptions, mpsc::Receiver<Opened>, mpsc::Receiver<PageEvent>) {
  let (made, pages) = mpsc::channel();
  let (told, events) = mpsc::channel();
  let engine = engine.clone();
  let options = answering(move |request| match request {
    Request::Window {
      size, by_person, reply, ..
    } => {
      let (engine, profile, made, told) = (engine.clone(), profile.clone(), made.clone(), told.clone());
      std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        let options = PageOptions {
          profile,
          ..Default::default()
        };
        let page = engine.blank(options, Arc::new(Nowhere), move |event| drop(told.send(event)));
        let _ = made.send((page.clone(), size, by_person));
        reply.give(Opens::In(page));
      });
    }
    other => other.by_default(),
  });
  (options, pages, events)
}

#[test]
fn a_sign_in_in_a_window_tells_the_page_that_opened_it() {
  let (folder, address) = (Folder::new("popup"), popups());
  let engine = start(&folder);
  let (options, pages, events) = opening(&engine, Profile::default());
  let (page, _events) = open_with(&engine, &address, options);
  let opened = || pages.recv_timeout(Duration::from_millis(600)).ok();
  let (child, size, by_person) = press_until(&page, (100, 100), opened);
  assert_eq!((size, by_person), (Some((420, 300)), true));
  assert!(
    within(5000, || eval(&page, "document.title") == "signed in as true"),
    "{}",
    eval(&page, "document.title")
  );
  let closed = std::iter::from_fn(|| events.recv_timeout(Duration::from_secs(5)).ok())
    .any(|event| event == PageEvent::CloseWanted);
  assert!(closed, "the window did not say it is done");
  drop(child);
  assert!(within(5000, || eval(&page, "child.closed") == true));
}

#[test]
fn a_window_that_comes_to_nothing_does_not_hold_the_page() {
  let (folder, address) = (Folder::new("popup-none"), popups());
  let engine = start(&folder);
  // Of another profile, which the two may not share a sign-in with.
  let (options, _pages, _events) = opening(&engine, Profile::kept("other"));
  let (page, _events) = open_with(&engine, &address, options);
  assert_eq!(eval(&page, "begin()"), false);

  let other = engine.clone();
  let gone = answering(move |request| match request {
    Request::Window { reply, .. } => {
      let new = other.blank(PageOptions::default(), Arc::new(Nowhere), |_| {});
      reply.give(Opens::In(new));
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &address, gone);
  assert!(page.eval("begin()").wait_for(Duration::from_secs(5)).is_ok());
  // Nobody answers at all.
  let options = answering(|request| match request {
    Request::Window { .. } => {}
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &address, options);
  assert_eq!(page.eval("begin()").wait_for(Duration::from_secs(5)), Ok(json!(false)));
}

#[test]
fn a_dialog_is_the_apps_to_answer() {
  let (folder, address) = (Folder::new("dialogs"), site());
  let engine = start(&folder);
  let asked = Arc::new(Mutex::new(Vec::new()));
  let told = Arc::clone(&asked);
  let options = answering(move |request| match request {
    Request::Dialog {
      kind,
      text,
      suggested,
      reply,
      ..
    } => {
      told.lock().unwrap().push((kind, text, suggested));
      std::thread::spawn(move || {
        if kind == Dialog::Confirm {
          reply.give(String::new())
        } else {
          reply.give("Іван".into())
        }
      });
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &address, options);
  let script = "[alert('hi'), confirm('sure?'), prompt('name?', 'you')]";
  assert_eq!(eval(&page, script), json!([null, true, "Іван"]));
  let said = |kind, text: &str, suggested: &str| (kind, text.to_owned(), suggested.to_owned());
  assert_eq!(
    *asked.lock().unwrap(),
    [
      said(Dialog::Alert, "hi", ""),
      said(Dialog::Confirm, "sure?", ""),
      said(Dialog::Prompt, "name?", "you"),
    ]
  );
  let (page, _events) = open_with(&engine, &address, PageOptions::default());
  assert_eq!(eval(&page, script), json!([null, false, null]));
}

fn press(page: &Page, x: i32, y: i32) {
  for what in [
    Mouse::Move,
    Mouse::Down {
      button: Button::Left,
      double: false,
    },
    Mouse::Up { button: Button::Left },
  ] {
    page.input(Input::Mouse {
      x,
      y,
      held: None,
      modifiers: Modifiers::default(),
      what,
    });
  }
}

/// A page just begun takes a moment to be led the pointer, and a frame of another process more.
fn press_until<T>(page: &Page, (x, y): (i32, i32), came: impl Fn() -> Option<T>) -> T {
  let pressed = std::iter::repeat_with(|| {
    press(page, x, y);
    came()
  });
  pressed.take(20).flatten().next().expect("nothing came of a press")
}

#[test]
fn files_are_chosen_by_the_app_in_a_frame_of_another_site_too() {
  const CHOOSER: &str = "<body style='margin:0'><input type=file multiple accept='.txt, image/*' style='width:400px;height:200px' \
                         onchange='Promise.all([...files].map(file => file.text())).then(all => top.postMessage(all.join(), \"*\"))'>";
  const FRAMED: &str = "<body style='margin:0'><script>onmessage = said => document.title = said.data; onload = () => { \
                        const frame = document.createElement('iframe'); frame.style = 'border:0;width:500px;height:300px'; \
                        frame.onload = () => document.title = 'ready'; \
                        frame.src = location.href.replace('127.0.0.1', 'localhost') + 'inner'; document.body.append(frame) }</script>";
  let (folder, address) = (Folder::new("files"), site_with(&[("/", FRAMED), ("/inner", CHOOSER)]));
  let engine = start(&folder);
  std::fs::create_dir_all(&folder.0).unwrap();
  let files: Vec<PathBuf> = ["перший.txt", "second.txt"]
    .iter()
    .map(|name| folder.0.join(name))
    .collect();
  std::fs::write(&files[0], "один").unwrap();
  std::fs::write(&files[1], "two").unwrap();
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::Files {
      address,
      accepts,
      many,
      folder,
      reply,
    } => {
      let _ = asked.send((address, accepts, many, folder));
      reply.give(files.clone());
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &address, options);
  assert!(within(8000, || eval(&page, "document.title") == "ready"));
  let asked = || heard.recv_timeout(Duration::from_millis(400)).ok();
  let (of, accepts, many, whole) = press_until(&page, (60, 12), asked);
  assert_eq!(
    (of, accepts, many, whole),
    (
      format!("{}inner", address.replace("127.0.0.1", "localhost")),
      vec![".txt".to_owned(), "image/*".to_owned()],
      true,
      false,
    )
  );
  assert!(
    within(5000, || eval(&page, "document.title") == "один,two"),
    "{}",
    eval(&page, "document.title")
  );
}

#[test]
fn a_sign_in_of_http_is_given_or_refused() {
  let (folder, address) = (Folder::new("http"), site());
  let engine = start(&folder);
  let secret = format!("{address}secret");
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::SignIn { realm, reply, .. } => {
      let _ = asked.send(realm);
      let sign_in = SignIn {
        user: "person".into(),
        password: "word".into(),
      };
      assert_eq!(format!("{sign_in:?}"), "SignIn");
      std::thread::spawn(move || reply.give(sign_in));
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &secret, options);
  assert!(within(5000, || eval(&page, "document.body.textContent") == "ok"));
  assert_eq!(heard.try_iter().collect::<Vec<_>>(), ["Staff"]);
  let options = PageOptions {
    profile: Profile::kept("other"),
    ..Default::default()
  };
  let (page, _events) = open_with(&engine, &secret, options);
  assert!(within(5000, || eval(&page, "document.body.textContent") == "no"));
}

/// A site of `https` whose certificate no one trusts.
fn untrusted() -> String {
  let mut params = rcgen::CertificateParams::new(vec!["localhost".to_owned()]).unwrap();
  params.distinguished_name.push(rcgen::DnType::CommonName, "lurq test");
  let key = rcgen::KeyPair::generate().unwrap();
  let certificate = params.self_signed(&key).unwrap().der().clone();
  let key = PrivatePkcs8KeyDer::from(key.serialize_der()).into();
  let config = rustls::ServerConfig::builder().with_no_client_auth();
  let config = Arc::new(config.with_single_cert(vec![certificate], key).unwrap());
  let listener = TcpListener::bind("127.0.0.1:0").unwrap();
  let address = format!("https://localhost:{}/", listener.local_addr().unwrap().port());
  std::thread::spawn(move || {
    for mut stream in listener.incoming().flatten() {
      let config = Arc::clone(&config);
      std::thread::spawn(move || {
        let mut secret = rustls::ServerConnection::new(config).unwrap();
        let mut stream = rustls::Stream::new(&mut secret, &mut stream);
        let _ = stream.read(&mut [0; 4096]);
        let _ = stream.write_all(
          b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\nConnection: close\r\n\r\nsecret",
        );
      });
    }
  });
  address
}

#[test]
fn a_certificate_no_one_trusts_is_refused_unless_the_app_says_so() {
  let (folder, address) = (Folder::new("certificate"), untrusted());
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &address, PageOptions::default());
  assert_ne!(eval(&page, "document.body.textContent"), "secret");
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::BadCertificate {
      fault,
      issued_to,
      reply,
      ..
    } => {
      let _ = asked.send((fault, issued_to));
      reply.allow();
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &address, options);
  let (fault, to) = heard.recv_timeout(Duration::from_secs(5)).unwrap();
  assert!(fault == Fault::Untrusted && to.contains("lurq test"), "{fault:?} {to}");
  assert!(within(3000, || eval(&page, "document.body.textContent") == "secret"));
}

#[test]
fn another_program_is_not_opened_unasked_and_a_full_screen_is_told() {
  let (folder, address) = (Folder::new("outside"), site());
  let engine = start(&folder);
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::OutsideApp { address, site, .. } => drop(asked.send((address, site))),
    other => other.by_default(),
  });
  let (page, events) = open_with(&engine, &address, options);
  eval(&page, "void (location.href = 'mailto:nobody@example.invalid')");
  let (to, of) = heard.recv_timeout(Duration::from_secs(5)).unwrap();
  assert_eq!((to.as_str(), of), ("mailto:nobody@example.invalid", address.clone()));

  eval(
    &page,
    "void (onclick = () => document.documentElement.requestFullscreen())",
  );
  let full = || {
    let events = std::iter::from_fn(|| events.recv_timeout(Duration::from_millis(400)).ok());
    events.into_iter().find_map(|event| match event {
      PageEvent::FullScreen(full) => Some(full),
      _ => None,
    })
  };
  assert!(press_until(&page, (100, 100), full));
  eval(&page, "document.exitFullscreen().then(() => 1)");
  assert_eq!(full(), Some(false));
}
