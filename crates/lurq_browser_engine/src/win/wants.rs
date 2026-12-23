//! What a page wants beside going somewhere: `requests.rs` has the rest.

use std::{path::PathBuf, rc::Rc, sync::Arc};

use serde_json::{Value, json};
use webview2_com::{
  BasicAuthenticationRequestedEventHandler, ContextMenuRequestedEventHandler, LaunchingExternalUriSchemeEventHandler,
  Microsoft::Web::WebView2::Win32::*, ScriptDialogOpeningEventHandler, ServerCertificateErrorDetectedEventHandler,
};
use windows::{
  Win32::{
    Foundation::POINT,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
  },
  core::{HSTRING, Interface, PCWSTR, Result, w},
};

use super::{
  hosted::text,
  kept::{Later, reply},
  sessions::{Call, call, hear},
};
use crate::{Dialog, Fault, MenuFor, MenuItem, MenuKind, OnRequest, Request, SignIn};

pub(super) fn ask(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<Vec<Call>> {
  dialogs(id, view, on_request)?;
  sign_ins(id, view, on_request)?;
  certificates(id, view, on_request)?;
  outside(id, view, on_request)?;
  menus(id, view, on_request)?;
  files(id, view, on_request)
}

fn dialogs(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = Arc::clone(on_request);
  let handler = ScriptDialogOpeningEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut kind = COREWEBVIEW2_SCRIPT_DIALOG_KIND::default();
    unsafe {
      wanted.Kind(&mut kind)?;
      let (address, said) = (text(|out| wanted.Uri(out)), text(|out| wanted.Message(out)));
      let suggested = text(|out| wanted.DefaultText(out));
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |typed: Option<String>| {
        let _later = later;
        if let Some(typed) = typed {
          let _ = wanted.SetResultText(&HSTRING::from(typed));
          let _ = wanted.Accept();
        }
      })?;
      on(Request::Dialog {
        address: address.unwrap_or_default(),
        kind: match kind {
          COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => Dialog::Confirm,
          COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => Dialog::Prompt,
          COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => Dialog::Leave,
          _ => Dialog::Alert,
        },
        text: said.unwrap_or_default(),
        suggested: suggested.unwrap_or_default(),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view.Settings()?.SetAreDefaultScriptDialogsEnabled(false)?;
    view.add_ScriptDialogOpening(&handler, &mut token)
  }
}

/// `Basic realm="what it is"`.
fn realm(challenge: &str) -> String {
  let said = challenge.split_once("realm=").map_or("", |(_, said)| said);
  match said.strip_prefix('"') {
    Some(quoted) => quoted.split('"').next().unwrap_or_default().to_owned(),
    None => said.split([',', ' ']).next().unwrap_or_default().to_owned(),
  }
}

fn sign_ins(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = Arc::clone(on_request);
  let handler = BasicAuthenticationRequestedEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    unsafe {
      let (address, challenge) = (text(|out| wanted.Uri(out)), text(|out| wanted.Challenge(out)));
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |given: Option<SignIn>| {
        let _later = later;
        let _ = match given {
          Some(given) => wanted.Response().and_then(|response| {
            response.SetUserName(&HSTRING::from(given.user))?;
            response.SetPassword(&HSTRING::from(given.password))
          }),
          None => wanted.SetCancel(true),
        };
      })?;
      on(Request::SignIn {
        address: address.unwrap_or_default(),
        realm: realm(&challenge.unwrap_or_default()),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .cast::<ICoreWebView2_10>()?
      .add_BasicAuthenticationRequested(&handler, &mut token)
  }
}

fn certificates(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = Arc::clone(on_request);
  let handler = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
    unsafe {
      wanted.ErrorStatus(&mut status)?;
      let (address, certificate) = (text(|out| wanted.RequestUri(out)), wanted.ServerCertificate()?);
      let (to, by) = (
        text(|out| certificate.Subject(out)),
        text(|out| certificate.Issuer(out)),
      );
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |allowed: Option<()>| {
        let _later = later;
        let _ = wanted.SetAction(match allowed {
          Some(()) => COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW,
          None => COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL,
        });
      })?;
      on(Request::BadCertificate {
        address: address.unwrap_or_default(),
        fault: match status {
          COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED => Fault::Expired,
          COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT => Fault::WrongName,
          COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID => Fault::Untrusted,
          COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => Fault::Revoked,
          _ => Fault::Other,
        },
        issued_to: to.unwrap_or_default(),
        issued_by: by.unwrap_or_default(),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .cast::<ICoreWebView2_14>()?
      .add_ServerCertificateErrorDetected(&handler, &mut token)
  }
}

fn outside(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = Arc::clone(on_request);
  let handler = LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut by_person = Default::default();
    unsafe {
      // It would ask in a dialog of its own.
      wanted.SetCancel(true)?;
      wanted.IsUserInitiated(&mut by_person)?;
      let address = text(|out| wanted.Uri(out)).unwrap_or_default();
      let there = HSTRING::from(&address);
      let reply = reply(id, move |allowed: Option<()>| {
        if allowed.is_some() {
          ShellExecuteW(None, w!("open"), &there, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        }
      })?;
      on(Request::OutsideApp {
        address,
        site: text(|out| wanted.InitiatingOrigin(out)).unwrap_or_default(),
        by_person: by_person.as_bool(),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .cast::<ICoreWebView2_18>()?
      .add_LaunchingExternalUriScheme(&handler, &mut token)
  }
}

fn items(of: &ICoreWebView2ContextMenuItemCollection) -> Result<Vec<MenuItem>> {
  let mut count = 0;
  unsafe {
    of.Count(&mut count)?;
    (0..count).map(|index| item(&of.GetValueAtIndex(index)?)).collect()
  }
}

unsafe fn item(of: &ICoreWebView2ContextMenuItem) -> Result<MenuItem> {
  let (mut id, mut kind) = (0, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default());
  let (mut enabled, mut checked) = Default::default();
  unsafe {
    of.CommandId(&mut id)?;
    of.Kind(&mut kind)?;
    of.IsEnabled(&mut enabled)?;
    of.IsChecked(&mut checked)?;
    let said = |text: Option<String>| text.unwrap_or_default();
    Ok(MenuItem {
      id,
      name: said(text(|out| of.Name(out))),
      // `&` is before the letter that chooses it, and `&&` is itself.
      label: said(text(|out| of.Label(out)))
        .replace("&&", "\0")
        .replace('&', "")
        .replace('\0', "&"),
      shortcut: said(text(|out| of.ShortcutKeyDescription(out))),
      enabled: enabled.as_bool(),
      kind: match kind {
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR => MenuKind::Separator,
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU => MenuKind::Submenu(items(&of.Children()?)?),
        COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_CHECK_BOX | COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_RADIO => {
          MenuKind::Checked(checked.as_bool())
        }
        _ => MenuKind::Command,
      },
    })
  }
}

fn menus(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = Arc::clone(on_request);
  let handler = ContextMenuRequestedEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let (mut at, mut editable) = (POINT::default(), Default::default());
    unsafe {
      wanted.SetHandled(true)?;
      wanted.Location(&mut at)?;
      let scale = super::Host::page(id).map_or(1.0, |page| page.scale.get());
      let side = |length: i32| (f64::from(length) * scale).round() as i32;
      let of = wanted.ContextMenuTarget()?;
      of.IsEditable(&mut editable)?;
      let some = |said: Option<String>| said.filter(|said| !said.is_empty());
      let of = MenuFor {
        at: (side(at.x), side(at.y)),
        link: some(text(|out| of.LinkUri(out))),
        source: some(text(|out| of.SourceUri(out))),
        selection: some(text(|out| of.SelectionText(out))),
        editable: editable.as_bool(),
      };
      let items = items(&wanted.MenuItems()?)?;
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |chosen: Option<i32>| {
        let _later = later;
        if let Some(chosen) = chosen {
          let _ = wanted.SetSelectedCommandId(chosen);
        }
      })?;
      on(Request::Menu { of, items, reply });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .cast::<ICoreWebView2_11>()?
      .add_ContextMenuRequested(&handler, &mut token)
  }
}

const ABOUT: &str = "function() { return { address: this.ownerDocument.location.href, accepts: this.accept, \
                     many: this.multiple, folder: this.webkitdirectory } }";

/// WebView2 has no event of a file being chosen, and the DevTools protocol has.
fn files(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<Vec<Call>> {
  let on = Arc::clone(on_request);
  hear(view, "Page.fileChooserOpened", move |view, session, said| {
    let node = said["backendNodeId"].clone();
    let (on, inner, of): (_, _, Rc<str>) = (Arc::clone(&on), view.clone(), session.into());
    let resolve = json!({ "backendNodeId": node });
    call(view, session, "DOM.resolveNode", &resolve, move |found| {
      let object = found
        .map(|found| found["object"]["objectId"].clone())
        .unwrap_or_default();
      let about = json!({ "objectId": object, "functionDeclaration": ABOUT, "returnByValue": true });
      let (view, session) = (inner.clone(), Rc::clone(&of));
      call(&inner, &of, "Runtime.callFunctionOn", &about, move |said| {
        let said = said.map(|mut said| said["result"]["value"].take()).unwrap_or_default();
        let reply = reply(id, move |chosen: Option<Vec<PathBuf>>| {
          if let Some(chosen) = chosen {
            let params = json!({ "files": chosen, "backendNodeId": node });
            call(&view, &session, "DOM.setFileInputFiles", &params, |_| {});
          }
        });
        if let Ok(reply) = reply {
          on(Request::Files {
            address: said["address"].as_str().unwrap_or_default().to_owned(),
            accepts: accepted(&said["accepts"]),
            many: said["many"] == true,
            folder: said["folder"] == true,
            reply,
          });
        }
      });
    });
  })?;
  Ok(vec![
    ("Page.enable", json!({})),
    ("Page.setInterceptFileChooserDialog", json!({ "enabled": true })),
    ("Input.setInterceptDrags", json!({ "enabled": true })),
  ])
}

fn accepted(said: &Value) -> Vec<String> {
  let said = said.as_str().unwrap_or_default().split(',').map(str::trim);
  said.filter(|kind| !kind.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn a_challenge_says_what_it_is_for() {
    assert_eq!(realm(r#"Basic realm="Staff, only", charset="UTF-8""#), "Staff, only");
    assert_eq!(realm("Basic realm=staff"), "staff");
    assert_eq!(realm("Basic"), "");
    assert_eq!(accepted(&json!(".png, image/*,,")), [".png", "image/*"]);
  }
}
