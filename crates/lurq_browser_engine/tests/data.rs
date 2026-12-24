//! Needs the machine's WebView2. No window is opened.
#![cfg(windows)]

mod common;

use std::time::{Duration, SystemTime};

use common::{Folder, eval, open_with, site, site_with, start};
use lurq_browser_engine::{
  Area, Cookie, Data, Error, Items, Page, PageOptions, Profile, ProfileData, SameSite, Site, Snapshot,
};

fn names(data: &ProfileData, address: Option<&str>) -> Vec<String> {
  let mut names: Vec<_> = data
    .cookies(address)
    .wait()
    .unwrap()
    .into_iter()
    .map(|cookie| cookie.name)
    .collect();
  names.sort();
  names
}

fn open(engine: &lurq_browser_engine::Engine, profile: &Profile, address: &str) -> Page {
  let options = PageOptions {
    profile: profile.clone(),
    ..Default::default()
  };
  open_with(engine, address, options).0
}

fn items(of: &[(&str, &str)]) -> Items {
  of.iter()
    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
    .collect()
}

#[test]
fn cookies_are_read_set_and_removed_with_no_page_open() {
  let (folder, address) = (Folder::new("cookies"), site());
  let engine = start(&folder);
  for profile in [Profile::kept("one"), Profile::temporary("two")] {
    let data = engine.data(&profile);
    assert_eq!(names(&data, None), Vec::<String>::new());
    let expires = SystemTime::now() + Duration::from_secs(3600);
    let set = Cookie {
      expires: Some(expires),
      http_only: true,
      secure: false,
      same_site: SameSite::Strict,
      ..Cookie::new("sid", "s=1; ї", "127.0.0.1")
    };
    let plain = Cookie {
      value: "s1".into(),
      ..set.clone()
    };
    data.set_cookie(plain.clone()).wait().unwrap();
    let got = data.cookies(Some(&address)).wait().unwrap().remove(0);
    assert_eq!(
      (got.name, got.value, got.http_only, got.secure, got.same_site),
      ("sid".into(), "s1".into(), true, false, SameSite::Strict)
    );
    let off = got
      .expires
      .unwrap()
      .duration_since(expires)
      .unwrap_or_else(|error| error.duration());
    assert!(off < Duration::from_secs(1), "{off:?}");
    assert_eq!(names(&data, Some("https://other.example/")), Vec::<String>::new());

    // The page gets it, though its scripts do not see it.
    let page = open(&engine, &profile, &address);
    assert_eq!(eval(&page, "document.cookie"), "");
    assert!(
      matches!(data.set_cookie(set).wait(), Err(Error::Refused(_))),
      "a value no cookie may have"
    );
    data.remove_cookie("sid", "127.0.0.1", "/").wait().unwrap();
    assert_eq!(names(&data, None), Vec::<String>::new());
  }
}

#[test]
fn a_sites_storage_is_read_with_none_of_its_scripts() {
  // The page lies to whoever asks it.
  const LIES: &str = "<script>localStorage.setItem('real', '1'); Storage.prototype.getItem = () => 'a lie'; \
                      Object.entries = () => [['a', 'lie']]; sessionStorage.setItem('own', '2')</script>";
  let (folder, address) = (Folder::new("storage"), site_with(&[("/", LIES)]));
  let engine = start(&folder);
  let profile = Profile::kept("one");
  let (data, of) = (engine.data(&profile), Site::of(&address).unwrap());
  assert_eq!(data.storage(&of).wait().unwrap(), Items::new());
  let page = open(&engine, &profile, &address);
  assert_eq!(data.storage(&of).wait().unwrap(), items(&[("real", "1")]));
  assert_eq!(page.storage(Area::Local).wait().unwrap(), items(&[("real", "1")]));
  assert_eq!(page.storage(Area::Page).wait().unwrap(), items(&[("own", "2")]));

  let hard = "quote \" slash \\ </script> \u{2028} 😀";
  let changes = [(hard.to_owned(), Some(hard.to_owned())), ("real".into(), None)];
  data.change_storage(&of, changes).wait().unwrap();
  assert_eq!(data.storage(&of).wait().unwrap(), items(&[(hard, hard)]));
  page
    .change_storage(Area::Page, [("own".into(), None), ("more".into(), Some("3".into()))])
    .wait()
    .unwrap();
  assert_eq!(page.storage(Area::Page).wait().unwrap(), items(&[("more", "3")]));
  assert_eq!(
    engine.data(&Profile::kept("other")).storage(&of).wait().unwrap(),
    Items::new()
  );

  let blank = open(&engine, &profile, "about:blank");
  assert!(matches!(blank.storage(Area::Local).wait(), Err(Error::Wrong(_))));
}

#[test]
fn a_site_that_is_not_there_has_its_storage_and_is_not_asked() {
  let folder = Folder::new("nowhere");
  let engine = start(&folder);
  let data = engine.data(&Profile::kept("one"));
  let of = Site::of("https://not-a-site.invalid").unwrap();
  data
    .change_storage(&of, [("k".into(), Some("v".into()))])
    .wait()
    .unwrap();
  assert_eq!(data.storage(&of).wait().unwrap(), items(&[("k", "v")]));
}

#[test]
fn a_sign_in_is_taken_to_another_profile_and_browser() {
  let (first, second, address) = (Folder::new("from"), Folder::new("to"), site());
  let of = Site::of(&address).unwrap();
  let engine = start(&first);
  let page = open(&engine, &Profile::default(), &format!("{address}in"));
  eval(&page, "localStorage.setItem('kept', 'yes')");
  let saved = engine
    .data(&Profile::default())
    .save(std::slice::from_ref(&of))
    .wait()
    .unwrap();
  assert_eq!(
    (saved.cookies.len(), saved.storage[&of].clone()),
    (2, items(&[("kept", "yes")]))
  );

  let engine = start(&second);
  let work = Profile::kept("work");
  engine
    .data(&work)
    .restore(Snapshot::from_json(&saved.to_json()).unwrap())
    .wait()
    .unwrap();
  let page = open(&engine, &work, &address);
  assert_eq!(
    eval(&page, "[document.cookie, localStorage.getItem('kept')].join()"),
    "session=yes,yes"
  );
  assert_eq!(names(&engine.data(&work), Some(&address)), ["lasts", "session"]);
}

#[test]
fn what_is_cleared_is_what_was_named() {
  let (folder, address) = (Folder::new("clear"), site());
  let engine = start(&folder);
  let (profile, of) = (Profile::kept("one"), Site::of(&address).unwrap());
  let data = engine.data(&profile);
  let page = open(&engine, &profile, &format!("{address}in"));
  eval(&page, "localStorage.setItem('kept', 'yes')");
  data
    .clear(&[Data::Cookies], Some(Duration::from_secs(60)))
    .wait()
    .unwrap();
  assert_eq!(
    (names(&data, None).len(), data.storage(&of).wait().unwrap().len()),
    (0, 1)
  );
  data.clear(&[Data::Storage], None).wait().unwrap();
  assert_eq!(data.storage(&of).wait().unwrap(), Items::new());
}

#[test]
fn a_temporary_profile_lasts_as_long_as_the_browser() {
  let (folder, address) = (Folder::new("lasting"), site());
  let engine = start(&folder);
  let data = engine.data(&Profile::default());
  let cookie = Cookie {
    secure: false,
    ..Cookie::new("kept", "1", "127.0.0.1")
  };
  data.set_cookie(cookie).wait().unwrap();
  drop(open(&engine, &Profile::default(), &format!("{address}in")));
  std::thread::sleep(Duration::from_millis(500));
  assert_eq!(names(&data, None), ["kept", "lasts", "session"]);
}
