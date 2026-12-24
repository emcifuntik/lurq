//! When a page is done with what was done to it. Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::time::{Duration, Instant};

use common::{Folder, answering, eval, open_with, site_with, start};
use lurq_browser_engine::{Engine, Page, PageOptions, Request, Settle, Settled};

static PAGES: [(&str, &str); 2] = [("/", "<!doctype html><p id=said>before"), ("/next", "<p id=said>next")];

fn open(name: &str, options: PageOptions) -> (Folder, Engine, Page) {
  let folder = Folder::new(name);
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &site_with(&PAGES), options);
  (folder, engine, page)
}

/// What came of a script, how long it took, and what the page says then.
fn after(page: &Page, act: &str, limit: u64) -> (Settled, Duration, String) {
  let watched = page.watch();
  let begun = Instant::now();
  // It may hold the page, or take it away.
  drop(page.eval(act));
  let settle = Settle {
    limit: Duration::from_millis(limit),
    ..Default::default()
  };
  let settled = watched.settled(settle).wait().unwrap();
  let took = begun.elapsed();
  let said = page.eval("said.textContent").wait_for(Duration::from_millis(400));
  println!("{act}: {settled:?} after {took:?}");
  (
    settled,
    took,
    said.map_or_else(
      |error| error.to_string(),
      |said| said.as_str().unwrap_or_default().to_owned(),
    ),
  )
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn a_page_settles_once_all_an_act_began_is_over() {
  let (_folder, _engine, page) = open("settles", PageOptions::default());
  let (settled, took, _) = after(&page, "1", 8000);
  assert_eq!(settled, Settled::Quiet);
  assert!(took < SECOND, "{took:?}");
  // One request after another, and then a word a while after.
  let act = "fetch('/after-600').then(() => fetch('/after-500')).then(() => setTimeout(() => said.textContent = 'done', 150)); 1";
  let (settled, took, said) = after(&page, act, 8000);
  assert_eq!((settled, said.as_str()), (Settled::Quiet, "done"));
  assert!(took > Duration::from_millis(1100) && took < SECOND * 4, "{took:?}");
  let (settled, _, said) = after(&page, "location.href = '/next'", 8000);
  assert_eq!((settled, said.as_str()), (Settled::Quiet, "next"));
}

#[test]
fn what_never_ends_does_not_keep_a_page_from_settling() {
  let (_folder, _engine, page) = open("restless", PageOptions::default());
  // Someone asked before, so the requests are known.
  after(&page, "1", 8000);
  eval(&page, "fetch('/after-20000'); 1");
  let (settled, took, _) = after(&page, "said.textContent = 'one'", 8000);
  assert_eq!(settled, Settled::Quiet);
  assert!(took < SECOND * 2, "a request of before counts: {took:?}");
  let (settled, took, _) = after(&page, "setInterval(() => said.textContent = Date.now(), 30); 1", 8000);
  assert_eq!(settled, Settled::Quiet);
  assert!(took < SECOND * 4, "a clock counts: {took:?}");
}

#[test]
fn a_page_that_does_not_settle_says_why() {
  let options = answering(|request| match request {
    Request::Dialog { reply, .. } => std::mem::forget(reply),
    other => other.by_default(),
  });
  let (_folder, _engine, page) = open("unsettled", options);
  let (settled, took, _) = after(&page, "fetch('/after-20000'); 1", 1500);
  assert_eq!(settled, Settled::Busy);
  assert!(took >= Duration::from_millis(1500) && took < SECOND * 4, "{took:?}");
  let (settled, ..) = after(
    &page,
    "setTimeout(() => { const from = Date.now(); while (Date.now() - from < 2500) {} }, 0)",
    1200,
  );
  assert_eq!(settled, Settled::Busy);
  std::thread::sleep(SECOND * 2);
  let (settled, took, _) = after(&page, "setTimeout(() => alert('well?'), 100); 1", 8000);
  assert_eq!(settled, Settled::Waits);
  assert!(took < SECOND * 2, "{took:?}");
}
