use std::{
  cell::{Cell, RefCell},
  rc::Rc,
  time::{Duration, SystemTime},
};

use serde_json::{Value, json};
use webview2_com::{
  ClearBrowsingDataCompletedHandler, GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*,
  NavigationCompletedEventHandler, WebResourceRequestedEventHandler,
};
use windows::{
  Win32::Foundation::E_FAIL,
  core::{HSTRING, Interface, Result, w},
};

use super::{
  HOST,
  hosted::{cdp, evaluate, text},
  profile::{anchor, close_later, controller},
};
use crate::{
  Area, Cookie, Data, Error, Items, Profile, SameSite, Site,
  data::{at, seconds},
  pending::Promise,
};

/// A view of a profile: an open page's, or one made for the moment and closed with this.
struct Held {
  view: ICoreWebView2,
  made: Option<ICoreWebView2Controller>,
}

impl Drop for Held {
  fn drop(&mut self) {
    if let Some(controller) = self.made.take() {
      close_later(controller, ());
    }
  }
}

pub(super) fn refused(error: windows::core::Error) -> Error {
  Error::Refused(error.message())
}

fn made(profile: &Profile, work: impl FnOnce(std::result::Result<Held, Error>) + 'static) {
  let of = profile.clone();
  anchor(profile, move || {
    controller(&of, move |made| {
      let held = made.map_err(Error::NoBrowser).and_then(|composition| {
        let controller: ICoreWebView2Controller = composition.cast().map_err(refused)?;
        let view = unsafe { controller.CoreWebView2() }.map_err(refused)?;
        Ok(Held {
          view,
          made: Some(controller),
        })
      });
      work(held);
    });
  });
}

fn held(profile: &Profile, work: impl FnOnce(std::result::Result<Held, Error>) + 'static) {
  let of = profile.clone();
  anchor(profile, move || {
    let open = HOST.with_borrow(|host| {
      let host = host.as_ref()?;
      let page = host.pages.values().find(|page| page.is_of(&of));
      let anchor = || unsafe { host.anchors.get(&of)?.CoreWebView2().ok() };
      page.map(|page| page.view.clone()).or_else(anchor)
    });
    match open {
      Some(view) => work(Ok(Held { view, made: None })),
      None => made(&of, work),
    }
  });
}

/// Keeps the promise once, by whichever of two ways comes first.
struct Once<T>(Rc<Cell<Option<Promise<T>>>>);

impl<T> Clone for Once<T> {
  fn clone(&self) -> Self {
    Self(Rc::clone(&self.0))
  }
}

impl<T> Once<T> {
  fn new(promise: Promise<T>) -> Self {
    Self(Rc::new(Cell::new(Some(promise))))
  }

  fn keep(&self, answer: std::result::Result<T, Error>) {
    if let Some(promise) = self.0.take() {
      promise.keep(answer);
    }
  }
}

/// Does `ask` with a view of the profile, and answers for it where it fails.
fn with<T: 'static>(
  profile: &Profile,
  answer: Promise<T>,
  ask: impl FnOnce(Rc<Held>, Once<T>) -> Result<()> + 'static,
) {
  held(profile, move |held| {
    let answer = Once::new(answer);
    match held {
      Ok(held) => {
        if let Err(error) = ask(Rc::new(held), answer.clone()) {
          answer.keep(Err(refused(error)));
        }
      }
      Err(error) => answer.keep(Err(error)),
    }
  });
}

fn manager(held: &Held) -> Result<ICoreWebView2CookieManager> {
  unsafe {
    held
      .view
      .cast::<ICoreWebView2_13>()?
      .Profile()?
      .cast::<ICoreWebView2Profile5>()?
      .CookieManager()
  }
}

unsafe fn read(cookie: &ICoreWebView2Cookie) -> Result<Cookie> {
  let (mut expires, mut same_site) = (-1.0, COREWEBVIEW2_COOKIE_SAME_SITE_KIND::default());
  let (mut http_only, mut secure, mut session) = Default::default();
  unsafe {
    cookie.Expires(&mut expires)?;
    cookie.SameSite(&mut same_site)?;
    cookie.IsHttpOnly(&mut http_only)?;
    cookie.IsSecure(&mut secure)?;
    cookie.IsSession(&mut session)?;
    Ok(Cookie {
      name: text(|out| cookie.Name(out)).unwrap_or_default(),
      value: text(|out| cookie.Value(out)).unwrap_or_default(),
      domain: text(|out| cookie.Domain(out)).unwrap_or_default(),
      path: text(|out| cookie.Path(out)).unwrap_or_default(),
      expires: if session.as_bool() { None } else { at(expires) },
      http_only: http_only.as_bool(),
      secure: secure.as_bool(),
      same_site: match same_site {
        COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE => SameSite::None,
        COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT => SameSite::Strict,
        _ => SameSite::Lax,
      },
    })
  }
}

fn list(
  held: &Rc<Held>,
  address: &str,
  told: impl FnOnce(std::result::Result<Vec<Cookie>, Error>) + 'static,
) -> Result<()> {
  let kept = Rc::clone(held);
  let handler = GetCookiesCompletedHandler::create(Box::new(move |result, list| {
    let read = || unsafe {
      let (mut count, mut cookies) = (0, Vec::new());
      if let Some(list) = &list {
        list.Count(&mut count)?;
        for index in 0..count {
          cookies.push(read(&list.GetValueAtIndex(index)?)?);
        }
      }
      Ok(cookies)
    };
    told(result.and_then(|()| read()).map_err(refused));
    drop(kept);
    Ok(())
  }));
  unsafe { manager(held)?.GetCookies(&HSTRING::from(address), &handler) }
}

pub(crate) fn cookies(profile: &Profile, address: &str, answer: Promise<Vec<Cookie>>) {
  let address = address.to_owned();
  with(profile, answer, move |held, answer| {
    list(&held, &address, move |cookies| answer.keep(cookies))
  });
}

/// WebView2 says nothing of a cookie it did not take, so it is looked for after.
pub(crate) fn set_cookie(profile: &Profile, cookie: Cookie, answer: Promise<()>) {
  with(profile, answer, move |held, answer| unsafe {
    let manager = manager(&held)?;
    let [name, value, domain, path] =
      [&cookie.name, &cookie.value, &cookie.domain, &cookie.path].map(|text| HSTRING::from(text.as_str()));
    let made = manager.CreateCookie(&name, &value, &domain, &path)?;
    if let Some(expires) = cookie.expires {
      made.SetExpires(seconds(expires))?;
    }
    made.SetIsHttpOnly(cookie.http_only)?;
    made.SetIsSecure(cookie.secure)?;
    made.SetSameSite(match cookie.same_site {
      SameSite::None => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
      SameSite::Lax => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
      SameSite::Strict => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
    })?;
    manager.AddOrUpdateCookie(&made)?;
    let past = cookie.expires.is_some_and(|expires| expires <= SystemTime::now());
    list(&held, "", move |cookies| {
      let same = |other: &Cookie| {
        other.name == cookie.name
          && other.path == cookie.path
          && other.value == cookie.value
          && other.domain.trim_start_matches('.') == cookie.domain.trim_start_matches('.')
      };
      answer.keep(cookies.and_then(|cookies| match past || cookies.iter().any(same) {
        true => Ok(()),
        false => Err(Error::Refused(format!("the browser did not take {cookie:?}"))),
      }));
    })
  });
}

pub(crate) fn remove_cookie(profile: &Profile, name: &str, domain: &str, path: &str, answer: Promise<()>) {
  let [name, domain, path] = [name, domain, path].map(HSTRING::from);
  with(profile, answer, move |held, answer| {
    unsafe { manager(&held)?.DeleteCookiesWithDomainAndPath(&name, &domain, &path)? };
    // Answered after the removal, for the browser does one at a time.
    list(&held, "", move |cookies| answer.keep(cookies.map(|_| ())))
  });
}

pub(crate) fn clear(profile: &Profile, what: &[Data], within: Option<Duration>, answer: Promise<()>) {
  let kinds = what
    .iter()
    .fold(COREWEBVIEW2_BROWSING_DATA_KINDS::default(), |kinds, what| {
      kinds
        | match what {
          Data::Cookies => COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES,
          Data::Storage => COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE,
          Data::Cache => COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
          Data::All => COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_PROFILE,
        }
    });
  let all = what.contains(&Data::All);
  with(profile, answer, move |held, answer| unsafe {
    let profile: ICoreWebView2Profile2 = held.view.cast::<ICoreWebView2_13>()?.Profile()?.cast()?;
    let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |result| {
      answer.keep(result.map_err(refused));
      drop(held);
      Ok(())
    }));
    match within {
      Some(within) => {
        let now = seconds(SystemTime::now());
        profile.ClearBrowsingDataInTimeRange(kinds, now - within.as_secs_f64(), now + 1.0, &handler)
      }
      None if all => profile.ClearBrowsingDataAll(&handler),
      None => profile.ClearBrowsingData(kinds, &handler),
    }
  });
}

pub(crate) const READ: &str =
  "JSON.stringify(Object.entries(localStorage).map(item => item.map(text => text.toWellFormed())))";

pub(crate) fn write(changes: &[(String, Option<String>)]) -> String {
  format!(
    "for (const [name, value] of {}) value === null ? localStorage.removeItem(name) : localStorage.setItem(name, value)",
    json!(changes)
  )
}

/// Runs a script in an empty document of the site: nothing is asked of the network, and none of the site's own
/// scripts is there to answer.
pub(crate) fn in_site(profile: &Profile, site: &Site, script: &str, answer: Promise<Value>) {
  let (site, script) = (HSTRING::from(site.as_str()), script.to_owned());
  made(profile, move |held| {
    let answer = Once::new(answer);
    let held = match held {
      Ok(held) => held,
      Err(error) => return answer.keep(Err(error)),
    };
    let ask = || unsafe {
      let environment = HOST
        .with_borrow(|host| host.as_ref()?.environment.clone())
        .ok_or_else(|| windows::core::Error::from(E_FAIL))?;
      let view = held.view.clone();
      let mut token = 0;
      view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
      view.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, asked| {
          if let Some(asked) = asked {
            asked.SetResponse(&environment.CreateWebResourceResponse(
              None,
              200,
              w!("OK"),
              w!("Content-Type: text/html"),
            )?)?;
          }
          Ok(())
        })),
        &mut token,
      )?;
      cdp(&view, "Network.enable", &json!({}), |_| {});
      cdp(
        &view,
        "Network.setBypassServiceWorker",
        &json!({ "bypass": true }),
        |_| {},
      );
      // Taken out once it is there: held by its own view, it would never be closed.
      let (held, told) = (RefCell::new(Some(held)), answer.clone());
      view.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(move |view, _| {
          if let (Some(view), Some(held)) = (view, held.take()) {
            let told = told.clone();
            evaluate(&view, &script, move |value| {
              told.keep(value);
              drop(held);
            });
          }
          Ok(())
        })),
        &mut token,
      )?;
      view.Navigate(&site)
    };
    if let Err(error) = ask() {
      answer.keep(Err(refused(error)));
    }
  });
}

fn storage_of(view: &ICoreWebView2, area: Area) -> std::result::Result<Value, Error> {
  let address = unsafe { text(|out| view.Source(out)) }.unwrap_or_default();
  Ok(json!({ "securityOrigin": Site::of(&address)?.as_str(), "isLocalStorage": area == Area::Local }))
}

pub(crate) fn page_storage(view: &ICoreWebView2, area: Area, answer: Promise<Items>) {
  let storage = match storage_of(view, area) {
    Ok(storage) => storage,
    Err(error) => return answer.keep(Err(error)),
  };
  cdp(view, "DOMStorage.enable", &json!({}), |_| {});
  cdp(
    view,
    "DOMStorage.getDOMStorageItems",
    &json!({ "storageId": storage }),
    move |said| {
      answer.keep(said.and_then(|said| {
        serde_json::from_value::<Vec<(String, String)>>(said["entries"].clone())
          .map(|items| items.into_iter().collect())
          .map_err(|error| Error::Refused(error.to_string()))
      }));
    },
  );
}

pub(crate) fn change_page_storage(
  view: &ICoreWebView2,
  area: Area,
  changes: Vec<(String, Option<String>)>,
  answer: Promise<()>,
) {
  let storage = match storage_of(view, area) {
    Ok(storage) => storage,
    Err(error) => return answer.keep(Err(error)),
  };
  cdp(view, "DOMStorage.enable", &json!({}), |_| {});
  let answer = Once::new(answer);
  for (key, value) in changes {
    let failed = answer.clone();
    let (method, params) = match value {
      Some(value) => (
        "DOMStorage.setDOMStorageItem",
        json!({ "storageId": storage, "key": key, "value": value }),
      ),
      None => (
        "DOMStorage.removeDOMStorageItem",
        json!({ "storageId": storage, "key": key }),
      ),
    };
    cdp(view, method, &params, move |said| {
      if let Err(error) = said {
        failed.keep(Err(error));
      }
    });
  }
  // The protocol answers in order, so this one is after them all.
  cdp(
    view,
    "DOMStorage.getDOMStorageItems",
    &json!({ "storageId": storage }),
    move |said| {
      answer.keep(said.map(|_| ()));
    },
  );
}
