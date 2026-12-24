use std::{
  cell::RefCell,
  path::PathBuf,
  rc::Rc,
  sync::{Arc, Mutex},
};

use webview2_com::{
  DownloadStartingEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler,
  NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
};
use windows::core::{HSTRING, Interface, Result};

use super::{
  hosted::{OnEvent, text},
  kept::{Kept, Later, asker, awaited, reply},
};
use crate::{OnRequest, Opens, PageEvent, Permission, Profile, Reply, Request};

fn permission(kind: COREWEBVIEW2_PERMISSION_KIND) -> Permission {
  match kind {
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => Permission::Microphone,
    COREWEBVIEW2_PERMISSION_KIND_CAMERA => Permission::Camera,
    COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => Permission::Location,
    COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => Permission::Notifications,
    COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => Permission::Sensors,
    COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => Permission::ReadClipboard,
    COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => Permission::ManyDownloads,
    COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => Permission::Files,
    COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY => Permission::Autoplay,
    COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => Permission::LocalFonts,
    COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => Permission::Midi,
    COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => Permission::WindowManagement,
    _ => Permission::Other,
  }
}

pub(super) fn ask(
  id: u64,
  view: &ICoreWebView2,
  profile: &Profile,
  on_request: &OnRequest,
  on_event: &OnEvent,
) -> Result<()> {
  navigations(id, view, on_request, on_event)?;
  windows(id, view, profile, on_request)?;
  permissions(id, view, on_request)?;
  downloads(id, view, on_request)
}

fn size(wanted: &ICoreWebView2NewWindowRequestedEventArgs) -> Option<(u32, u32)> {
  let (mut has, mut width, mut height) = Default::default();
  unsafe {
    let features = wanted.WindowFeatures().ok()?;
    features.HasSize(&mut has).ok()?;
    features.Width(&mut width).ok()?;
    features.Height(&mut height).ok()?;
  }
  has.as_bool().then_some((width, height))
}

fn windows(id: u64, view: &ICoreWebView2, profile: &Profile, on_request: &OnRequest) -> Result<()> {
  let (on, page, profile) = (asker(on_request), view.clone(), profile.clone());
  let handler = NewWindowRequestedEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut by_person = Default::default();
    unsafe {
      // Else WebView2 opens a window of its own where the answer gives none.
      wanted.SetHandled(true)?;
      wanted.IsUserInitiated(&mut by_person)?;
      let address = text(|out| wanted.Uri(out)).unwrap_or_default();
      let (page, there, profile, size) = (page.clone(), HSTRING::from(&address), profile.clone(), size(&wanted));
      let later = Later(wanted.GetDeferral()?);
      let reply = awaited(id, move |opens: Option<Opens>| match opens {
        Some(Opens::Here) => {
          let _ = page.Navigate(&there);
        }
        Some(Opens::In(new)) => {
          // Held for the new page to be made: let go of with it where it is not.
          if let Ok(kept) = Kept::new(id, (wanted, later)) {
            new.with(move |new| {
              if let Some((wanted, _later)) = kept.take()
                && new.is_of(&profile)
              {
                let _ = wanted.SetNewWindow(&new.view);
              }
            });
          }
        }
        None => {}
      })?;
      on(Request::Window {
        address,
        size,
        by_person: by_person.as_bool(),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe { view.add_NewWindowRequested(&handler, &mut token) }
}

fn permissions(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = asker(on_request);
  let handler = PermissionRequestedEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
    unsafe {
      wanted.PermissionKind(&mut kind)?;
      // Otherwise the profile remembers the answer, and the app is not asked again.
      if let Ok(wanted) = wanted.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
        wanted.SetSavesInProfile(false)?;
      }
      let site = text(|out| wanted.Uri(out)).unwrap_or_default();
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |allowed: Option<()>| {
        let _later = later;
        let _ = wanted.SetState(match allowed {
          Some(()) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
          None => COREWEBVIEW2_PERMISSION_STATE_DENY,
        });
      })?;
      let what = permission(kind);
      on(Request::Permission { site, what, reply });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe { view.add_PermissionRequested(&handler, &mut token) }
}

fn downloads(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<()> {
  let on = asker(on_request);
  let handler = DownloadStartingEventHandler::create(Box::new(move |_, wanted| {
    let Some(wanted) = wanted else { return Ok(()) };
    let mut size = -1;
    unsafe {
      // Its own list of downloads would open in a window of the system's.
      wanted.SetHandled(true)?;
      let file = wanted.DownloadOperation()?;
      file.TotalBytesToReceive(&mut size)?;
      let (address, suggested) = (text(|out| file.Uri(out)), text(|out| wanted.ResultFilePath(out)));
      let later = Later(wanted.GetDeferral()?);
      let reply = reply(id, move |path: Option<PathBuf>| {
        let _later = later;
        let _ = match path {
          Some(path) => wanted.SetResultFilePath(&HSTRING::from(path.as_path())),
          None => wanted.SetCancel(true),
        };
      })?;
      on(Request::Download {
        address: address.unwrap_or_default(),
        suggested: suggested.unwrap_or_default().into(),
        size: u64::try_from(size).ok(),
        reply,
      });
    }
    Ok(())
  }));
  let mut token = 0;
  unsafe {
    view
      .cast::<ICoreWebView2_4>()?
      .add_DownloadStarting(&handler, &mut token)
  }
}

/// WebView2 cannot hold a navigation, so one not answered at once is canceled, and begun again when it is allowed.
fn navigations(id: u64, view: &ICoreWebView2, on_request: &OnRequest, on_event: &OnEvent) -> Result<()> {
  let (on, say, page) = (asker(on_request), Arc::clone(on_event), view.clone());
  let allowed: Rc<RefCell<Option<String>>> = Rc::default();
  let mut token = 0;
  let handler = NavigationStartingEventHandler::create(Box::new(move |_, going| {
    let Some(going) = going else { return Ok(()) };
    say(PageEvent::Loading(true));
    let address = unsafe { text(|out| going.Uri(out)) }.unwrap_or_default();
    if allowed.borrow_mut().take_if(|allowed| *allowed == address).is_some() {
      return Ok(());
    }
    #[derive(PartialEq)]
    enum Said {
      Nothing,
      Yes,
      No,
      Late,
    }
    let said = Arc::new(Mutex::new(Said::Nothing));
    let (told, allowed, page, again) = (Arc::clone(&said), Rc::clone(&allowed), page.clone(), address.clone());
    let later = awaited(id, move |answer: Option<()>| {
      if answer.is_some() {
        *allowed.borrow_mut() = Some(again.clone());
        let _ = unsafe { page.Navigate(&HSTRING::from(&again)) };
      }
    })?;
    let reply = Reply::new(move |answer: Option<()>| {
      let mut said = told.lock().unwrap();
      if *said == Said::Late {
        match answer {
          Some(()) => later.allow(),
          None => later.refuse(),
        }
      } else {
        *said = if answer.is_some() { Said::Yes } else { Said::No };
      }
    });
    on(Request::Navigate { address, reply });
    let mut said = said.lock().unwrap();
    match *said {
      Said::Yes => Ok(()),
      Said::No => unsafe { going.SetCancel(true) },
      Said::Nothing | Said::Late => {
        *said = Said::Late;
        unsafe { going.SetCancel(true) }
      }
    }
  }));
  unsafe { view.add_NavigationStarting(&handler, &mut token) }
}
