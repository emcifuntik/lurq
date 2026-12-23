use std::{
  collections::BTreeMap,
  fmt,
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::{
  Engine, Error, Pending, Site,
  pending::{Promise, pending},
  win::data,
};

/// Whose cookies, storage and cache a page has. How many there are, and what each is for, is the app's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Profile {
  name: String,
  kept: bool,
}

impl Profile {
  /// Kept on the disk between runs. The name has Latin letters, digits, `-`, `_` and `.`, 60 at most.
  pub fn kept(name: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      kept: true,
    }
  }

  /// Never on the disk, and gone when the browser ends.
  pub fn temporary(name: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      kept: false,
    }
  }

  pub fn name(&self) -> &str {
    &self.name
  }

  pub fn is_kept(&self) -> bool {
    self.kept
  }
}

impl Default for Profile {
  fn default() -> Self {
    Self::temporary("default")
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SameSite {
  /// Sent with every request; browsers take it only with `secure`.
  None,
  #[default]
  Lax,
  Strict,
}

#[derive(Clone, PartialEq)]
pub struct Cookie {
  pub name: String,
  pub value: String,
  /// `example.com` is of that host alone, `.example.com` of those under it too.
  pub domain: String,
  pub path: String,
  /// `None` is a cookie of the session, which a kept profile loses when the browser ends.
  pub expires: Option<SystemTime>,
  pub http_only: bool,
  pub secure: bool,
  pub same_site: SameSite,
}

impl Cookie {
  pub fn new(name: impl Into<String>, value: impl Into<String>, domain: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      value: value.into(),
      domain: domain.into(),
      path: "/".into(),
      expires: None,
      http_only: false,
      secure: true,
      same_site: SameSite::default(),
    }
  }
}

/// Says nothing of the value: it may be a sign-in.
impl fmt::Debug for Cookie {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Cookie({} of {}{})", self.name, self.domain, self.path)
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data {
  Cookies,
  /// `localStorage`, `IndexedDB` and what else a site keeps.
  Storage,
  Cache,
  /// Those, and the history, what was filled in, the answers a site was given.
  All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
  /// `localStorage`: the profile's.
  Local,
  /// `sessionStorage`: the page's own.
  Page,
}

pub type Items = BTreeMap<String, String>;

/// What a profile has, with no page of it open.
#[derive(Clone)]
pub struct ProfileData {
  pub(crate) engine: Engine,
  pub(crate) profile: Profile,
}

impl ProfileData {
  fn ask<T: Send + 'static>(&self, ask: impl FnOnce(&Profile, Promise<T>) + Send + 'static) -> Pending<T> {
    let (promise, answer) = pending();
    let profile = self.profile.clone();
    self.engine.started(move || ask(&profile, promise));
    answer
  }

  /// Those sent to the address, or every one.
  pub fn cookies(&self, address: Option<&str>) -> Pending<Vec<Cookie>> {
    let address = address.unwrap_or_default().to_owned();
    self.ask(move |profile, answer| data::cookies(profile, &address, answer))
  }

  /// In place of one of the same name, domain and path. An error where the browser does not take it.
  pub fn set_cookie(&self, cookie: Cookie) -> Pending<()> {
    if cookie.name.is_empty() || cookie.domain.is_empty() {
      return Pending::now(Err(Error::Wrong("a cookie has a name and a domain".into())));
    }
    self.ask(move |profile, answer| data::set_cookie(profile, cookie, answer))
  }

  pub fn remove_cookie(&self, name: &str, domain: &str, path: &str) -> Pending<()> {
    let [name, domain, path] = [name, domain, path].map(str::to_owned);
    self.ask(move |profile, answer| data::remove_cookie(profile, &name, &domain, &path, answer))
  }

  /// The `localStorage` of a site.
  pub fn storage(&self, site: &Site) -> Pending<Items> {
    let site = site.clone();
    self
      .ask(move |profile, answer| data::in_site(profile, &site, data::READ, answer))
      .map(items)
  }

  /// An item with no value is removed.
  pub fn change_storage(
    &self,
    site: &Site,
    changes: impl IntoIterator<Item = (String, Option<String>)>,
  ) -> Pending<()> {
    let script = data::write(&changes.into_iter().collect::<Vec<_>>());
    let site = site.clone();
    self
      .ask(move |profile, answer| data::in_site(profile, &site, &script, answer))
      .map(|_| Ok(()))
  }

  /// Of open pages too, which may see it a moment later. With `within`, only what is no older.
  pub fn clear(&self, what: &[Data], within: Option<Duration>) -> Pending<()> {
    let what = what.to_vec();
    self.ask(move |profile, answer| data::clear(profile, &what, within, answer))
  }

  /// The cookies sent to the sites and their `localStorage`: what signs a person in. It is a secret, as a password is.
  pub fn save(&self, sites: &[Site]) -> Pending<Snapshot> {
    let (promise, answer) = pending();
    save_next(self.clone(), sites.to_vec(), Snapshot::default(), promise);
    answer
  }

  pub fn restore(&self, snapshot: Snapshot) -> Pending<()> {
    let (promise, answer) = pending();
    restore_next(self.clone(), snapshot, promise);
    answer
  }
}

fn items(said: Value) -> Result<Items, Error> {
  let said = said.as_str().unwrap_or("[]");
  serde_json::from_str::<Vec<(String, String)>>(said)
    .map(|items| items.into_iter().collect())
    .map_err(|error| Error::Refused(error.to_string()))
}

fn save_next(data: ProfileData, mut left: Vec<Site>, mut snapshot: Snapshot, done: Promise<Snapshot>) {
  let Some(site) = left.pop() else {
    return done.keep(Ok(snapshot));
  };
  data.cookies(Some(site.as_str())).then(move |cookies| match cookies {
    Err(error) => done.keep(Err(error)),
    Ok(cookies) => {
      for cookie in cookies {
        if !snapshot.cookies.contains(&cookie) {
          snapshot.cookies.push(cookie);
        }
      }
      data.storage(&site).then(move |items| match items {
        Err(error) => done.keep(Err(error)),
        Ok(items) => {
          if !items.is_empty() {
            snapshot.storage.insert(site, items);
          }
          save_next(data, left, snapshot, done);
        }
      });
    }
  });
}

fn restore_next(data: ProfileData, mut left: Snapshot, done: Promise<()>) {
  let next = if let Some(cookie) = left.cookies.pop() {
    data.set_cookie(cookie)
  } else if let Some((site, items)) = left.storage.pop_first() {
    data.change_storage(&site, items.into_iter().map(|(name, value)| (name, Some(value))))
  } else {
    return done.keep(Ok(()));
  };
  next.then(move |said| match said {
    Ok(()) => restore_next(data, left, done),
    Err(error) => done.keep(Err(error)),
  });
}

/// Sign-ins taken from a profile, to give to another.
#[derive(Clone, Default, PartialEq)]
pub struct Snapshot {
  pub cookies: Vec<Cookie>,
  pub storage: BTreeMap<Site, Items>,
}

impl fmt::Debug for Snapshot {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(
      f,
      "Snapshot({} cookies, storage of {} sites)",
      self.cookies.len(),
      self.storage.len()
    )
  }
}

impl Snapshot {
  pub fn to_json(&self) -> String {
    let cookies: Vec<_> = self
      .cookies
      .iter()
      .map(|cookie| {
        json!({
          "name": cookie.name,
          "value": cookie.value,
          "domain": cookie.domain,
          "path": cookie.path,
          "expires": cookie.expires.map(seconds),
          "httpOnly": cookie.http_only,
          "secure": cookie.secure,
          "sameSite": format!("{:?}", cookie.same_site),
        })
      })
      .collect();
    let storage: BTreeMap<_, _> = self
      .storage
      .iter()
      .map(|(site, items)| (site.as_str(), items))
      .collect();
    json!({ "version": 1, "cookies": cookies, "storage": storage }).to_string()
  }

  pub fn from_json(text: &str) -> Result<Self, Error> {
    let wrong = |what: &str| Error::Wrong(format!("not a snapshot: {what}"));
    let said: Value = serde_json::from_str(text).map_err(|error| wrong(&error.to_string()))?;
    if said["version"] != 1 {
      return Err(wrong("its version"));
    }
    let cookie = |said: &Value| {
      let text = |name: &str| said[name].as_str().map(str::to_owned).ok_or_else(|| wrong(name));
      Ok(Cookie {
        name: text("name")?,
        value: text("value")?,
        domain: text("domain")?,
        path: text("path")?,
        expires: said["expires"].as_f64().and_then(at),
        http_only: said["httpOnly"] == true,
        secure: said["secure"] == true,
        same_site: match said["sameSite"].as_str() {
          Some("None") => SameSite::None,
          Some("Strict") => SameSite::Strict,
          _ => SameSite::Lax,
        },
      })
    };
    let cookies = said["cookies"].as_array().ok_or_else(|| wrong("cookies"))?;
    let storage = said["storage"].as_object().ok_or_else(|| wrong("storage"))?;
    Ok(Self {
      cookies: cookies.iter().map(cookie).collect::<Result<_, _>>()?,
      storage: storage
        .iter()
        .map(|(site, items)| {
          let items = serde_json::from_value(items.clone()).map_err(|error| wrong(&error.to_string()))?;
          Ok((Site::of(site)?, items))
        })
        .collect::<Result<_, Error>>()?,
    })
  }
}

pub(crate) fn seconds(time: SystemTime) -> f64 {
  time.duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64())
}

/// `None` for a time no clock has, which a site may ask for.
pub(crate) fn at(seconds: f64) -> Option<SystemTime> {
  UNIX_EPOCH.checked_add(Duration::try_from_secs_f64(seconds).ok()?)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_snapshot_is_read_as_it_was_written_and_says_no_secret() {
    let mut cookie = Cookie::new("sid", "SECRET", ".example.com");
    cookie.expires = at(2_000_000_000.5);
    cookie.http_only = true;
    cookie.same_site = SameSite::Strict;
    let site = Site::of("https://example.com").unwrap();
    let snapshot = Snapshot {
      cookies: vec![cookie, Cookie::new("two", "", "example.com")],
      storage: BTreeMap::from([(site, Items::from([("k\"".into(), "SECRET\u{2028}".into())]))]),
    };
    assert_eq!(Snapshot::from_json(&snapshot.to_json()).unwrap(), snapshot);
    assert!(!format!("{snapshot:?} {:?}", snapshot.cookies).contains("SECRET"));
    assert!(Snapshot::from_json("{}").is_err() && Snapshot::from_json("[").is_err());
    assert!(at(f64::INFINITY).is_none() && at(-5.0).is_none());
  }
}
