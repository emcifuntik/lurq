use serde_json::json;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::Result;

use super::sessions::{Call, hear};
use crate::Journal;

/// What the page is to be told for the journal to hear of it.
pub(super) fn keep(view: &ICoreWebView2, journal: &Journal) -> Result<Vec<Call>> {
  let options = journal.options();
  let (mut domains, mut events) = (Vec::new(), Vec::new());
  if options.console || options.errors {
    domains.push("Runtime.enable");
  }
  if options.console {
    events.push("Runtime.consoleAPICalled");
  }
  if options.errors {
    domains.push("Log.enable");
    events.extend(["Runtime.exceptionThrown", "Log.entryAdded"]);
  }
  if options.network {
    domains.push("Network.enable");
    events.extend([
      "Network.requestWillBeSent",
      "Network.requestServedFromCache",
      "Network.responseReceived",
      "Network.loadingFinished",
      "Network.loadingFailed",
    ]);
  }
  for event in events {
    let journal = journal.clone();
    hear(view, event, move |_, session, said| journal.hear(event, session, &said))?;
  }
  Ok(domains.into_iter().map(|domain| (domain, json!({}))).collect())
}
