//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::{
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use common::{Folder, open_with, site, site_with, start};
use lurq_browser_engine::{End, Entry, JournalOptions, Level, Page, PageOptions, What};

fn journaled(journal: JournalOptions) -> PageOptions {
  PageOptions {
    journal,
    ..Default::default()
  }
}

/// Waits until the journal has an entry like it.
fn until(page: &Page, mark: u64, like: impl Fn(&What) -> bool) -> Entry {
  let from = Instant::now();
  loop {
    let read = page.journal().since(mark);
    if let Some(entry) = read.entries.iter().find(|entry| like(&entry.what)) {
      return entry.clone();
    }
    assert!(
      from.elapsed() < Duration::from_secs(8),
      "not written; there is {:#?}",
      read.entries
    );
    std::thread::sleep(Duration::from_millis(20));
  }
}

fn said(text: &'static str) -> impl Fn(&What) -> bool {
  move |what| matches!(what, What::Console { text: said, .. } if said == text)
}

const TALK: &str = "<title>t</title><script>console.log('first', {a: 1, b: [2]}, 3);\nconsole.warn('careful');\
                    fetch('/data'); fetch('/missing', {method: 'POST'}); setTimeout(() => { nope.nope })</script>";

#[test]
fn a_page_is_written_down_from_its_first_word() {
  let (folder, address) = (Folder::new("journal"), site_with(&[("/", TALK)]));
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &address, journaled(JournalOptions::all()));
  let first = until(&page, 0, said("first {a: 1, b: Array(1)} 3"));
  let What::Console {
    level, at: Some(at), ..
  } = first.what
  else {
    panic!("{first:?}")
  };
  assert_eq!((level, at.address, at.line), (Level::Info, address.clone(), 1));
  until(
    &page,
    0,
    |what| matches!(what, What::Console { level: Level::Warning, at: Some(at), .. } if at.line == 2),
  );
  until(
    &page,
    0,
    |what| matches!(what, What::Error { text, .. } if text.starts_with("ReferenceError: nope")),
  );
  until(&page, 0, |what| *what == What::Went(address.clone()));
  let ended = |path: &'static str, with: &'static str| {
    let whole = format!("{address}{path}");
    move |what: &What| matches!(what, What::Request { address, method, end: End::Answered { status: 200, .. }, .. } if *address == whole && method == with)
  };
  until(&page, 0, ended("", "GET"));
  until(&page, 0, ended("data", "GET"));
  until(&page, 0, ended("missing", "POST"));

  // What came after an act, and only that.
  let mark = page.journal().mark();
  page.journal().note("clicked");
  page.eval("console.error('after')").wait().unwrap();
  let after = until(&page, mark, said("after"));
  assert_eq!((after.number, page.journal().since(mark).missed), (mark + 2, 0));
}

#[test]
fn a_frame_of_another_site_and_a_worker_are_heard() {
  const FRAMES: &str = "<script>const frame = document.createElement('iframe'); \
                        frame.src = location.href.replace('127.0.0.1', 'localhost') + 'inner'; \
                        onload = () => document.body.append(frame); \
                        new Worker(URL.createObjectURL(new Blob([\"setTimeout(() => console.log('worker'), 500)\"])))</script>";
  const INNER: &str = "<script>setTimeout(() => { console.log('inner'); fetch('/inner-data') }, 500)</script>";
  let pages = &[("/", FRAMES), ("/inner", INNER)];
  let (folder, address) = (Folder::new("frames"), site_with(pages));
  let engine = start(&folder);
  let (page, _events) = open_with(&engine, &address, journaled(JournalOptions::all()));
  until(&page, 0, said("inner"));
  until(&page, 0, said("worker"));
  until(
    &page,
    0,
    |what| matches!(what, What::Request { address, .. } if address.contains("localhost") && address.ends_with("inner-data")),
  );
}

#[test]
fn only_what_is_wanted_is_kept_and_a_request_that_failed_says_why() {
  let (folder, address) = (Folder::new("wanted"), site());
  let engine = start(&folder);
  let (silent, _events) = open_with(&engine, &address, PageOptions::default());
  silent.eval("console.log('unheard')").wait().unwrap();
  assert_eq!(silent.journal().mark(), 0);

  let options = JournalOptions {
    network: true,
    ..Default::default()
  };
  let (page, _events) = open_with(&engine, &address, journaled(options));
  let heard = Arc::new(Mutex::new(0));
  let into = Arc::clone(&heard);
  let _listening = page.journal().listen(move |_| *into.lock().unwrap() += 1);
  page
    .eval("console.log('unheard'); fetch('http://127.0.0.1:1/').catch(() => 0)")
    .wait()
    .unwrap();
  let failed = until(&page, 0, |what| {
    matches!(
      what,
      What::Request {
        end: End::Failed(_),
        ..
      }
    )
  });
  assert!(
    matches!(&failed.what, What::Request { end: End::Failed(why), .. } if why.contains("ERR_")),
    "{failed:?}"
  );
  assert!(*heard.lock().unwrap() > 0);
  assert!(
    !page
      .journal()
      .since(0)
      .entries
      .iter()
      .any(|entry| matches!(entry.what, What::Console { .. }))
  );
}
