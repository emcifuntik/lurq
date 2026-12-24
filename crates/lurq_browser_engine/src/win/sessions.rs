//! A frame of another site and a worker are sessions of their own in the DevTools protocol, each told to speak apart.

use std::rc::Rc;

use serde_json::{Value, json};
use webview2_com::{
  CallDevToolsProtocolMethodCompletedHandler, DevToolsProtocolEventReceivedEventHandler,
  Microsoft::Web::WebView2::Win32::*,
};
use windows::core::{HSTRING, Interface, Result};

use super::{AtLast, asked::Asked, data::refused, hosted::text};
use crate::{CdpResult, Error, Pending, pending::pending};

pub(super) type Call = (&'static str, Value);

/// The page's own session is empty.
pub(super) fn call(
  view: &ICoreWebView2,
  session: &str,
  method: &str,
  params: &Value,
  answered: impl FnOnce(CdpResult) + 'static,
) {
  let asked = Asked::new(view, answered);
  let answer = Rc::clone(&asked);
  let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, said| {
    let said = match result {
      Ok(()) => serde_json::from_str(&said).map_err(|error| Error::Refused(error.to_string())),
      Err(error) if said.is_empty() => Err(refused(error)),
      Err(_) => Err(Error::Refused(said)),
    };
    answer.answer(said);
    Ok(())
  }));
  let (method, params) = (HSTRING::from(method), HSTRING::from(params.to_string()));
  let sent = unsafe {
    match session {
      "" => view.CallDevToolsProtocolMethod(&method, &params, &handler),
      session => view.cast::<ICoreWebView2_11>().and_then(|view| {
        view.CallDevToolsProtocolMethodForSession(&HSTRING::from(session), &method, &params, &handler)
      }),
    }
  };
  if let Err(error) = sent {
    asked.answer(Err(refused(error)));
  }
}

/// The same for one that waits.
pub(super) fn ask(view: &ICoreWebView2, session: &str, method: &str, params: &Value) -> Pending<Value> {
  let (promise, answer) = pending();
  call(view, session, method, params, move |said| promise.keep(said));
  answer
}

pub(super) fn hear(
  view: &ICoreWebView2,
  event: &str,
  told: impl Fn(&ICoreWebView2, &str, Value) + 'static,
) -> Result<()> {
  let handler = DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |view, event| {
    let (Some(view), Some(event)) = (view, event) else {
      return Ok(());
    };
    let (said, session) = unsafe {
      let session = event
        .cast::<ICoreWebView2DevToolsProtocolEventReceivedEventArgs2>()
        .ok()
        .and_then(|event| text(|out| event.SessionId(out)));
      (text(|out| event.ParameterObjectAsJson(out)), session)
    };
    if let Some(said) = said.and_then(|said| serde_json::from_str(&said).ok()) {
      told(&view, &session.unwrap_or_default(), said);
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .GetDevToolsProtocolEventReceiver(&HSTRING::from(event))?
      .add_DevToolsProtocolEventReceived(&handler, &mut token)
  }
}

/// Makes the calls in the page and in each session there will be. `before` is let go of once the page answered them.
pub(super) fn speak(view: &ICoreWebView2, mut calls: Vec<Call>, before: &Rc<AtLast>) -> Result<()> {
  let how = json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true });
  calls.push(("Target.setAutoAttach", how));
  let inner = calls.clone();
  hear(view, "Target.attachedToTarget", move |view, _, said| {
    let session = said["sessionId"].as_str().unwrap_or_default();
    for (method, params) in inner.iter().filter(|_| !session.is_empty()) {
      call(view, session, method, params, |_| {});
    }
  })?;
  for (method, params) in calls {
    let before = Rc::clone(before);
    call(view, "", method, &params, move |_| drop(before));
  }
  Ok(())
}
