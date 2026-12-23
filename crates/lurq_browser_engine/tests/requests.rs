//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::{
  sync::{Arc, Mutex, mpsc},
  time::Duration,
};

use common::{Folder, Nowhere, answering, eval, loaded, open_with, site, site_with, start, within};
use lurq_browser_engine::{Opens, PageOptions, Permission, Request};
use serde_json::json;

#[test]
fn a_navigation_is_refused_at_once_or_allowed_later() {
  let (folder, site) = (Folder::new("navigate"), site());
  let engine = start(&folder);
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::Navigate { address, reply } if address.contains("refused") => drop(reply),
    Request::Navigate { address, reply } if address.contains("later") => drop(asked.send((address, reply))),
    other => other.by_default(),
  });
  let (page, events) = open_with(&engine, &site, options);

  page.go(&format!("{site}refused"));
  loaded(&events);
  assert_eq!(eval(&page, "location.href"), site);

  page.go(&format!("{site}later"));
  let (address, reply) = heard.recv_timeout(Duration::from_secs(15)).unwrap();
  assert_eq!(address, format!("{site}later"));
  std::thread::sleep(Duration::from_millis(200));
  assert_eq!(eval(&page, "location.href"), site);
  reply.allow();
  assert!(within(15000, || eval(&page, "location.href") == address));
  assert!(heard.try_recv().is_err(), "asked again for what was allowed");
}

#[test]
fn a_permission_is_the_apps_each_time() {
  let (folder, site) = (Folder::new("permission"), site());
  let engine = start(&folder);
  let asked = Arc::new(Mutex::new(Vec::new()));
  let told = Arc::clone(&asked);
  let options = answering(move |request| match request {
    Request::Permission { site, what, reply } => {
      let mut told = told.lock().unwrap();
      told.push((site, what));
      // From another thread, a little later, as a person would.
      if told.len() == 1 {
        std::thread::spawn(move || {
          std::thread::sleep(Duration::from_millis(100));
          reply.allow();
        });
      }
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &site, options);
  let ask = || {
    let params = json!({ "expression": "Notification.requestPermission()", "awaitPromise": true, "returnByValue": true, "userGesture": true });
    page.cdp("Runtime.evaluate", params).wait().unwrap()["result"]["value"].clone()
  };
  assert_eq!(ask(), "granted");
  assert_eq!(ask(), "denied");
  let asked = asked.lock().unwrap();
  assert_eq!(*asked, vec![(site.clone(), Permission::Notifications); 2]);
}

#[test]
fn a_download_goes_where_the_app_says_or_nowhere() {
  let (folder, site) = (Folder::new("download"), site());
  let engine = start(&folder);
  let file = folder.0.join("chosen.bin");
  let (asked, heard) = mpsc::channel();
  let chosen = file.clone();
  let options = answering(move |request| match request {
    Request::Download {
      address,
      suggested,
      size,
      reply,
    } => {
      let _ = asked.send((address, suggested.clone(), size));
      reply.give(chosen.clone());
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &site, options);
  page.go(&format!("{site}file"));
  let (address, suggested, size) = heard.recv_timeout(Duration::from_secs(15)).unwrap();
  assert_eq!((address, size), (format!("{site}file"), Some(5)));
  assert_eq!(suggested.file_name().unwrap(), "notes.bin");
  assert!(within(15000, || std::fs::read(&file).is_ok_and(|bytes| bytes == b"bytes")));

  let (page, _events) = open_with(&engine, &site, PageOptions::default());
  page.go(&format!("{site}file"));
  std::thread::sleep(Duration::from_millis(700));
  assert!(!suggested.exists(), "downloaded with no leave to {suggested:?}");
}

#[test]
fn a_window_a_page_asks_for_is_the_apps_to_open() {
  let (folder, site) = (Folder::new("window"), site());
  let engine = start(&folder);
  let (asked, heard) = mpsc::channel();
  let options = answering(move |request| match request {
    Request::Window { address, reply, .. } => {
      let _ = asked.send(address.clone());
      if address.ends_with("here") {
        reply.give(Opens::Here)
      } else {
        reply.refuse()
      }
    }
    other => other.by_default(),
  });
  let (page, _events) = open_with(&engine, &site, options);
  let open = |to: &str| {
    let params = json!({ "expression": format!("void open('{site}{to}')"), "userGesture": true });
    page.cdp("Runtime.evaluate", params).wait().unwrap();
    heard.recv_timeout(Duration::from_secs(15)).unwrap()
  };
  assert_eq!(open("refused"), format!("{site}refused"));
  std::thread::sleep(Duration::from_millis(300));
  assert_eq!(eval(&page, "location.href"), site);
  assert_eq!(open("here"), format!("{site}here"));
  assert!(within(15000, || eval(&page, "location.href") == format!("{site}here")));
}

#[test]
fn a_page_is_as_its_options_say() {
  let (folder, site) = (Folder::new("options"), site());
  let engine = start(&folder);
  let options = PageOptions {
    user_agent: Some("lurq-test".into()),
    start_scripts: vec![
      "window.first = document.readyState".into(),
      "window.second = window.first".into(),
    ],
    zoom: 2.0,
    ..Default::default()
  };
  let (page, _events) = open_with(&engine, &site, options);
  let said = eval(
    &page,
    "[navigator.userAgent, window.first, window.second, innerWidth].join()",
  );
  assert_eq!(said, "lurq-test,loading,loading,640");

  let still = PageOptions {
    runs_scripts: false,
    ..Default::default()
  };
  let (page, _events) = open_with(
    &engine,
    "data:text/html,<title>before</title><script>document.title='after'</script>",
    still,
  );
  let title = page
    .cdp("DOM.getDocument", json!({ "depth": -1 }))
    .wait()
    .unwrap()
    .to_string();
  assert!(
    title.contains("before") && !title.contains("nodeValue\":\"after\""),
    "{title}"
  );
}

/// Each held by the app as its page, and then the browser, is closed.
#[test]
fn a_page_closes_with_what_it_asked_unanswered() {
  const PAGES: &[(&str, &str)] = &[
    ("/dialog", "<script>setTimeout(() => alert('?'), 50)</script>"),
    (
      "/place",
      "<script>navigator.geolocation.getCurrentPosition(() => {})</script>",
    ),
    ("/file-of", "<script>setTimeout(() => location = '/file', 50)</script>"),
    ("/in-of", "<script>setTimeout(() => location = '/secret', 50)</script>"),
    ("/window", "<script>setTimeout(() => open('/'), 50)</script>"),
  ];
  let (folder, address) = (Folder::new("left"), site_with(PAGES));
  let engine = start(&folder);
  let ask = |path: &str| {
    let (asked, heard) = mpsc::channel();
    let options = answering(move |request| match request {
      Request::Navigate { reply, .. } => reply.allow(),
      other => drop(asked.send(other)),
    });
    let page = engine.open(&format!("{address}{path}"), options, Arc::new(Nowhere), |_| {});
    let request = heard.recv_timeout(Duration::from_secs(10));
    (page, request.unwrap_or_else(|_| panic!("{path} asked nothing")))
  };
  let paths = PAGES.iter().map(|(path, _)| &path[1..]);
  for path in paths.clone() {
    let (page, request) = ask(path);
    drop(page);
    std::thread::sleep(Duration::from_millis(100));
    drop(request);
  }
  let left: Vec<_> = paths.map(ask).collect();
  let (pages, requests): (Vec<_>, Vec<_>) = left.into_iter().unzip();
  drop(engine);
  drop(pages);
  drop(requests);
}
