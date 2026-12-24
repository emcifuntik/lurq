//! What goes on in a page after something was done to it.

use std::{
  cell::{Cell, RefCell},
  collections::HashSet,
  rc::Rc,
  time::{Duration, Instant},
};

use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;

use super::{
  Host,
  fields::world,
  hosted::Hosted,
  kept,
  sessions::{ask, call, hear},
  turns,
};
use crate::{Error, Settle, Settled, pending::Promise};

const TICK: Duration = Duration::from_millis(40);
const LATE: Duration = Duration::from_millis(250);
/// A page that changes all the time, a clock in it, counts as settled where nothing else happened for so long.
const RESTLESS: Duration = Duration::from_millis(1500);
/// What stays open for as long as the page does.
const ENDLESS: [&str; 4] = ["EventSource", "WebSocket", "Media", "Ping"];

/// Which document it is, how often it changed, and whether it is all there.
const STIRS: &str = "(() => {
  if (!globalThis.lurqStirs) {
    let stirs = 0;
    new MutationObserver(all => { stirs += all.length })
      .observe(document, { childList: true, characterData: true, subtree: true });
    globalThis.lurqStirs = () => stirs;
  }
  return [`${performance.timeOrigin} ${lurqStirs()}`, document.readyState === 'complete'];
})()";

/// The session and the number of a request.
type Sent = (String, String);

/// The requests under way, once someone asked.
#[derive(Default)]
pub(super) struct Traffic {
  is_watched: Cell<bool>,
  sent: Rc<RefCell<HashSet<Sent>>>,
}

impl Traffic {
  /// Those under way now.
  fn watch(&self, view: &ICoreWebView2, is_told: bool) -> HashSet<Sent> {
    if !self.is_watched.replace(true) {
      let key = |session: &str, said: &Value| {
        (
          session.to_owned(),
          said["requestId"].as_str().unwrap_or_default().to_owned(),
        )
      };
      let sent = Rc::clone(&self.sent);
      let _ = hear(view, "Network.requestWillBeSent", move |_, session, said| {
        if !ENDLESS.contains(&said["type"].as_str().unwrap_or_default()) {
          sent.borrow_mut().insert(key(session, &said));
        }
      });
      for over in ["Network.loadingFinished", "Network.loadingFailed"] {
        let sent = Rc::clone(&self.sent);
        let _ = hear(view, over, move |_, session, said| {
          sent.borrow_mut().remove(&key(session, &said));
        });
      }
      // The journal has the browser tell of them already, and keep what they brought.
      if !is_told {
        let little = json!({ "maxTotalBufferSize": 0, "maxResourceBufferSize": 0 });
        call(view, "", "Network.enable", &little, |_| {});
        let _ = hear(view, "Target.attachedToTarget", move |view, _, said| {
          if let Some(session) = said["sessionId"].as_str() {
            call(view, session, "Network.enable", &little, |_| {});
          }
        });
      }
    }
    self.sent.borrow().clone()
  }
}

/// What the document says of itself, asked again as it answers: a page that is held by a script answers late.
#[derive(Default)]
struct Look {
  is_asked: Cell<bool>,
  asked: Cell<Option<Instant>>,
  said: Cell<Option<(String, bool)>>,
}

impl Look {
  fn again(self: &Rc<Self>, view: &ICoreWebView2) {
    if self.is_asked.replace(true) {
      return;
    }
    self.asked.set(Some(Instant::now()));
    let (look, view) = (Rc::clone(self), view.clone());
    turns::spawn(async move {
      let said = look.at(&view).await;
      look.said.set(said);
      look.is_asked.set(false);
    });
  }

  /// A script holds the page.
  fn is_late(&self) -> bool {
    self.is_asked.get() && self.asked.get().is_some_and(|asked| asked.elapsed() > LATE)
  }

  async fn at(&self, view: &ICoreWebView2) -> Option<(String, bool)> {
    let tree = ask(view, "", "Page.getFrameTree", &json!({})).await.ok()?;
    let context = world(view, "", tree["frameTree"]["frame"]["id"].as_str()?).await?;
    let look = json!({ "expression": STIRS, "contextId": context, "returnByValue": true });
    let said = ask(view, "", "Runtime.evaluate", &look).await.ok()?;
    let said = &said["result"]["value"];
    Some((said[0].as_str()?.to_owned(), said[1].as_bool()?))
  }
}

impl Hosted {
  /// The requests that are none of what is done next.
  pub(super) fn watch(&self) -> HashSet<Sent> {
    self.traffic.watch(&self.view, self.plan.of.options.journal.network)
  }
}

/// Answers once the page settled. `before` are the requests that do not count.
pub(super) fn settled(id: u64, before: HashSet<Sent>, settle: Settle, answer: Promise<Settled>) {
  turns::spawn(async move {
    answer.keep(settles(id, before, settle).await);
  });
}

async fn settles(id: u64, before: HashSet<Sent>, settle: Settle) -> Result<Settled, Error> {
  let begun = Instant::now();
  let (mut still, mut there) = (begun, begun);
  let look = Rc::new(Look::default());
  let mut stirs = None;
  loop {
    let page = Host::page(id).ok_or(Error::Crashed)?;
    if page.alive.fallen.get().is_some() {
      return Err(Error::Crashed);
    }
    // An app takes a moment to answer by itself: to open a window that a link asks for.
    let held = kept::stands_still(id);
    if held.is_some_and(|held| held > LATE) {
      return Ok(Settled::Waits);
    }
    let asks = held.is_some() || page.traffic.sent.borrow().iter().any(|sent| !before.contains(sent));
    let said = look.said.take();
    look.again(&page.view);
    drop(page);
    let now = Instant::now();
    match said {
      Some((stirred, true)) if !asks && !is_loading(id) => {
        if stirs.as_ref() != Some(&stirred) {
          (still, stirs) = (now, Some(stirred));
        }
      }
      // Not a word yet: the last one stands.
      None if !asks && !is_loading(id) && !look.is_late() => {}
      _ => (still, there) = (now, now),
    }
    if stirs.is_some() && (still.elapsed() >= settle.quiet || there.elapsed() >= settle.quiet.max(RESTLESS)) {
      return Ok(Settled::Quiet);
    }
    if begun.elapsed() >= settle.limit {
      return Ok(Settled::Busy);
    }
    let _ = turns::pause(TICK).await;
  }
}

fn is_loading(id: u64) -> bool {
  Host::page(id).is_some_and(|page| page.is_loading())
}
