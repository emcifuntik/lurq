//! What the browser's processes take of the machine, and when they are over.

use std::{collections::HashMap, path::PathBuf, sync::Mutex, time::Duration};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
  Win32::{
    Foundation::CloseHandle,
    System::{
      ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
      Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject},
    },
  },
  core::{Interface, Result},
};

/// The browsers this program let go of, by their folders.
static ENDING: Mutex<Option<HashMap<PathBuf, u32>>> = Mutex::new(None);
/// One that hangs is not waited for longer.
const ENDS_IN: Duration = Duration::from_secs(10);

/// The browser of the view is over soon.
pub(super) fn ends(folder: PathBuf, view: &ICoreWebView2) {
  let mut process = 0;
  if unsafe { view.BrowserProcessId(&mut process) }.is_ok() {
    ENDING.lock().unwrap().get_or_insert_default().insert(folder, process);
  }
}

/// Another started in the folder before the last is over would be the same browser, with its temporary profiles.
pub(super) fn wait_for_the_last(folder: &PathBuf) {
  let last = ENDING.lock().unwrap().as_mut().and_then(|ending| ending.remove(folder));
  if let Some(process) = last
    && let Ok(process) = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, process) }
  {
    unsafe {
      WaitForSingleObject(process, ENDS_IN.as_millis() as u32);
      let _ = CloseHandle(process);
    }
  }
}

/// The processes that show the frame or one in it.
pub(super) fn shows(list: &ICoreWebView2ProcessExtendedInfoCollection, main: u32) -> Result<Vec<u32>> {
  let mut found = Vec::new();
  let mut count = 0;
  unsafe {
    list.Count(&mut count)?;
    for index in 0..count {
      let process = list.GetValueAtIndex(index)?;
      let (mut number, mut any) = (0, Default::default());
      process.ProcessInfo()?.ProcessId(&mut number)?;
      // The iterator does not keep the list: let go of before it, the program goes down.
      let list = process.AssociatedFrameInfos()?;
      let frames = list.GetIterator()?;
      frames.HasCurrent(&mut any)?;
      while any.as_bool() {
        if is_in(frames.GetCurrent()?.cast()?, main)? {
          found.push(number as u32);
          break;
        }
        frames.MoveNext(&mut any)?;
      }
    }
  }
  Ok(found)
}

fn is_in(frame: ICoreWebView2FrameInfo2, main: u32) -> Result<bool> {
  let mut at = Some(frame);
  while let Some(frame) = at {
    let mut number = 0;
    unsafe {
      frame.FrameId(&mut number)?;
      if number == main {
        return Ok(true);
      }
      at = frame.ParentFrameInfo().ok().and_then(|parent| parent.cast().ok());
    }
  }
  Ok(false)
}

/// Of the process alone, whether it is in the machine's memory now or was put on the disk.
pub(super) fn memory(process: u32) -> Result<u64> {
  let mut said = PROCESS_MEMORY_COUNTERS_EX::default();
  let size = size_of_val(&said) as u32;
  unsafe {
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?;
    let told = GetProcessMemoryInfo(process, (&raw mut said).cast(), size);
    let _ = CloseHandle(process);
    told?;
  }
  Ok(said.PrivateUsage as u64)
}
