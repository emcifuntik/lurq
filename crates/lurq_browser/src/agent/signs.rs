//! What a site keeps of the person: who they are to it.

use serde_json::{Value, json};

use crate::{Area, Cookie, Site, WebPage};

pub(super) async fn cookies(page: &WebPage, args: &Value) -> Result<Value, String> {
  let address = page.address().get_untracked();
  let wrong = |error: crate::Error| error.to_string();
  if let Some(name) = args["remove"].as_str() {
    for cookie in page.data().cookies(Some(&address)).await.map_err(wrong)? {
      if cookie.name == name {
        let removed = page.data().remove_cookie(&cookie.name, &cookie.domain, &cookie.path);
        removed.await.map_err(wrong)?;
      }
    }
  }
  if let Some(cookies) = args["set"].as_object() {
    let site = Site::of(&address).map_err(wrong)?;
    for (name, value) in cookies {
      let cookie = Cookie {
        secure: address.starts_with("https:"),
        ..Cookie::new(name, value.as_str().unwrap_or_default(), site.host())
      };
      page.data().set_cookie(cookie).await.map_err(wrong)?;
    }
  }
  let cookies = page.data().cookies(Some(&address)).await.map_err(wrong)?;
  let shown = |cookie: &Cookie| {
    json!({ "name": cookie.name, "value": cookie.value, "domain": cookie.domain, "path": cookie.path,
            "httpOnly": cookie.http_only, "secure": cookie.secure, "session": cookie.expires.is_none() })
  };
  Ok(json!({ "cookies": cookies.iter().map(shown).collect::<Vec<_>>() }))
}

pub(super) async fn storage(page: &WebPage, args: &Value) -> Result<Value, String> {
  let area = match args["area"].as_str() {
    Some("page") => Area::Page,
    _ => Area::Local,
  };
  if let Some(changes) = args["set"].as_object() {
    let changes: Vec<_> = changes
      .iter()
      .map(|(name, value)| (name.clone(), value.as_str().map(str::to_owned)))
      .collect();
    let changed = page.change_storage(area, changes).await;
    changed.map_err(|error| error.to_string())?;
  }
  let items = page.storage(area).await.map_err(|error| error.to_string())?;
  Ok(json!({ "items": items }))
}
