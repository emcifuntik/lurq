//! A link preview's fetcher from JS (design/js-bindings.md §19): `ctx.linkFetcher(async (url) => ({ title, .. }))`,
//! given to `<LinkPreview sharedFetcher>`. A preview asks it off the UI thread; JS answers on it.

use std::{
  collections::HashMap,
  sync::{Arc, Mutex},
};

use lurq::resources::{LinkFetch, LinkFetcher, LinkMeta, LinkPreviewError, LinkRequest};
use rquickjs::{Ctx, Function, Value};

use crate::{control::JsRuntimeHandle, handles::Handle, runtime};

/// Where the fetch of each address is: on its way, with who waits for it, or ended.
enum Kept {
  Loading(Vec<Arc<dyn Fn() + Send + Sync>>),
  Ended(LinkFetch),
}

pub(crate) struct JsLinkFetcher {
  function: Handle,
  ui: JsRuntimeHandle,
  kept: Arc<Mutex<HashMap<Arc<str>, Kept>>>,
}

impl JsLinkFetcher {
  /// Made on the UI thread, from the JS function that fetches.
  pub(crate) fn new(function: Handle) -> Self {
    Self {
      function,
      ui: crate::control::ui_queue(),
      kept: Arc::default(),
    }
  }
}

fn ended(kept: &Mutex<HashMap<Arc<str>, Kept>>, url: &Arc<str>, fetch: LinkFetch) {
  let waiting = {
    let mut kept = kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match kept.insert(url.clone(), Kept::Ended(fetch)) {
      Some(Kept::Loading(waiting)) => waiting,
      _ => Vec::new(),
    }
  };
  for wake in waiting {
    wake();
  }
}

/// What JS answered of a page: a map of its `title`, `description`, `site`, `image` and `icon`.
fn meta_of(url: &str, value: &Value<'_>) -> LinkMeta {
  let mut meta = LinkMeta::new(url);
  if let Some(object) = value.as_object() {
    let text = |key: &str| object.get::<_, Option<String>>(key).ok().flatten().map(Arc::from);
    meta.title = text("title");
    meta.description = text("description");
    meta.site = text("site");
    meta.image = text("image");
    meta.icon = text("icon");
  }
  meta
}

fn start(function: Handle, kept: Arc<Mutex<HashMap<Arc<str>, Kept>>>, url: Arc<str>) {
  let failed = |why: String| LinkFetch::Failed(LinkPreviewError::Other(Arc::from(why)));
  let called = runtime::with_handle(&function, |engine, js| -> rquickjs::Result<()> {
    let function = engine.handles.get(&js, &function);
    let Some(function) = function.as_function() else {
      ended(&kept, &url, failed("a link fetcher is a function".into()));
      return Ok(());
    };
    let promise: Value = function.call((url.to_string(),))?;
    let (done, fail) = ((kept.clone(), url.clone()), (kept.clone(), url.clone()));
    let then = Function::new(js.clone(), move |_js: Ctx<'_>, value: Value<'_>| {
      ended(&done.0, &done.1, LinkFetch::Ready(Arc::new(meta_of(&done.1, &value))));
    })?;
    let catch = Function::new(js.clone(), move |_js: Ctx<'_>, error: Value<'_>| {
      let why = crate::errors::thrown(&error);
      ended(
        &fail.0,
        &fail.1,
        LinkFetch::Failed(LinkPreviewError::Other(Arc::from(why))),
      );
    })?;
    engine
      .internal(&js, "settleQuery")
      .call::<_, ()>((promise, then, catch))?;
    Ok(())
  });
  match called {
    Ok(Ok(())) => {}
    Ok(Err(error)) => ended(&kept, &url, failed(error.to_string())),
    Err(unavailable) => ended(&kept, &url, failed(unavailable.to_string())),
  }
}

impl LinkFetcher for JsLinkFetcher {
  fn fetch(&self, request: &LinkRequest<'_>) -> LinkFetch {
    let url: Arc<str> = request.url().into();
    let wake = request.wake().clone();
    let mut kept = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    match kept.get_mut(&url) {
      Some(Kept::Ended(fetch)) => fetch.clone(),
      Some(Kept::Loading(waiting)) => {
        waiting.push(wake);
        LinkFetch::Loading
      }
      None => {
        kept.insert(url.clone(), Kept::Loading(vec![wake]));
        let (function, held) = (self.function.clone(), self.kept.clone());
        self.ui.run_on_ui(move || start(function, held, url));
        LinkFetch::Loading
      }
    }
  }

  fn held(&self, url: &str) -> Option<LinkFetch> {
    match self
      .kept
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner())
      .get(url)
    {
      Some(Kept::Ended(fetch)) => Some(fetch.clone()),
      _ => None,
    }
  }
}
