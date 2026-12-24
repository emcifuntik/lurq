//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::{
  path::{Path, PathBuf},
  time::Duration,
};

use common::{Folder, eval, open_with, site, start};
use lurq_browser_engine::{Data, Engine, Page, PageOptions, Profile};
use serde_json::{Value, json};

fn open(engine: &Engine, profile: &Profile, address: &str) -> Page {
  let options = PageOptions {
    profile: profile.clone(),
    ..Default::default()
  };
  open_with(engine, address, options).0
}

fn sign_in(engine: &Engine, profile: &Profile, site: &str) {
  let page = open(engine, profile, &format!("{site}in"));
  eval(
    &page,
    "localStorage.setItem('kept', 'MARKER-LOCAL'); sessionStorage.setItem('kept', 'yes')",
  );
  assert_eq!(
    kept(&page),
    json!({ "cookies": ["lasts", "session"], "local": "MARKER-LOCAL", "tab": "yes" })
  );
}

fn clear(engine: &Engine, profile: &Profile) {
  engine.data(profile).clear(&[Data::All], None).wait().unwrap();
}

fn kept(page: &Page) -> Value {
  let cookies = page.cdp("Network.getCookies", json!({})).wait().unwrap();
  let mut names: Vec<_> = cookies["cookies"]
    .as_array()
    .unwrap()
    .iter()
    .map(|cookie| cookie["name"].clone())
    .collect();
  names.sort_by_key(Value::to_string);
  json!({ "cookies": names, "local": eval(page, "localStorage.getItem('kept')"), "tab": eval(page, "sessionStorage.getItem('kept')") })
}

fn nothing() -> Value {
  json!({ "cookies": [], "local": null, "tab": null })
}

fn sessions() -> [Profile; 2] {
  ["2c98f014-405a-40e3-90d4-1424fd2196a8", "b"].map(|id| Profile::kept(format!("session-{id}")))
}

#[test]
fn what_is_kept_is_kept_apart() {
  let (folder, site) = (Folder::new("kept"), site());
  let [one, two] = sessions();
  let engine = start(&folder);
  sign_in(&engine, &Profile::kept("shared"), &site);
  assert_eq!(kept(&open(&engine, &one, &site)), nothing());
  sign_in(&engine, &one, &site);
  drop(engine);

  std::thread::sleep(Duration::from_secs(1));
  assert!(!files_with(&folder.0, &["MARKER-LOCAL"]).is_empty());

  let engine = start(&folder);
  let lasting = json!({ "cookies": ["lasts"], "local": "MARKER-LOCAL", "tab": null });
  assert_eq!(kept(&open(&engine, &Profile::kept("shared"), &site)), lasting);
  assert_eq!(kept(&open(&engine, &one, &site)), lasting);
  assert_eq!(kept(&open(&engine, &two, &site)), nothing());
  assert_eq!(kept(&open(&engine, &Profile::default(), &site)), nothing());

  clear(&engine, &one);
  assert_eq!(kept(&open(&engine, &one, &site)), nothing());
  assert_eq!(kept(&open(&engine, &Profile::kept("shared"), &site)), lasting);
}

#[test]
fn a_temporary_profile_is_shared_while_it_lasts_and_leaves_nothing() {
  let (folder, site) = (Folder::new("temporary"), site());
  let engine = start(&folder);
  let first = open(&engine, &Profile::default(), &format!("{site}in"));
  eval(&first, "localStorage.setItem('kept', 'MARKER-LOCAL')");
  let second = open(&engine, &Profile::default(), &site);
  assert_eq!(
    kept(&second),
    json!({ "cookies": ["lasts", "session"], "local": "MARKER-LOCAL", "tab": null })
  );
  clear(&engine, &Profile::default());
  let from = std::time::Instant::now();
  while kept(&second) != nothing() {
    assert!(
      from.elapsed() < Duration::from_secs(3),
      "an open page still has {}",
      kept(&second)
    );
    std::thread::sleep(Duration::from_millis(2));
  }
  println!("an open page saw it cleared after {:?}", from.elapsed());
  eval(&first, "localStorage.setItem('kept', 'MARKER-LOCAL')");
  drop((first, second, engine));

  let engine = start(&folder);
  assert_eq!(kept(&open(&engine, &Profile::default(), &site)), nothing());
  drop(engine);
  std::thread::sleep(Duration::from_secs(1));
  assert_eq!(files_with(&folder.0, &["MARKER-LOCAL"]), Vec::<PathBuf>::new());
}

fn files_with(folder: &Path, texts: &[&str]) -> Vec<PathBuf> {
  let mut found = Vec::new();
  for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
    let path = entry.path();
    if path.is_dir() {
      found.extend(files_with(&path, texts));
    } else if let Ok(bytes) = std::fs::read(&path) {
      let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
      let has = |part: &[u8]| bytes.windows(part.len()).any(|window| window == part);
      if texts.iter().any(|text| has(text.as_bytes()) || has(&wide(text))) {
        found.push(path);
      }
    }
  }
  found
}
