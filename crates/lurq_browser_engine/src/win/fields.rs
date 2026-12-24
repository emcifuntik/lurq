//! A `<select>` and the inputs that have a picker: the page gives them over (`fields.js`), and the app draws.

use std::{
  cell::{Cell, RefCell},
  collections::HashMap,
  rc::Rc,
};

use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
use windows::core::Result;

use super::{
  Host,
  kept::{asker, reply},
  sessions::{Call, ask, call, hear},
  turns,
};
use crate::{ListItem, OnRequest, PickerFor, PickerKind, Request, Suggestion};

const WORLD: &str = "lurq";
const ASK: &str = "lurqAsk";

/// Of each session but the page's own: that of the page around it, and its frame.
type Frames = Rc<RefCell<HashMap<String, (String, String)>>>;

pub(super) fn hand_over(id: u64, view: &ICoreWebView2, on_request: &OnRequest) -> Result<Vec<Call>> {
  let frames = Frames::default();
  let known = Rc::clone(&frames);
  hear(view, "Target.attachedToTarget", move |view, around, said| {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let (session, frame) = (text(&said["sessionId"]), text(&said["targetInfo"]["targetId"]));
    known
      .borrow_mut()
      .insert(session.clone(), (around.to_owned(), frame.clone()));
    if said["targetInfo"]["type"] == "iframe" {
      turns::spawn(listen(view.clone(), session, frame));
    }
  })?;
  for event in ["Page.frameNavigated", "Page.frameAttached"] {
    hear(view, event, move |view, session, said| {
      let frame = said["frame"]["id"].as_str().or(said["frameId"].as_str());
      let frame = frame.unwrap_or_default().to_owned();
      turns::spawn(listen(view.clone(), session.to_owned(), frame));
    })?;
  }
  let known = Rc::clone(&frames);
  hear(view, "Target.detachedFromTarget", move |_, _, said| {
    known
      .borrow_mut()
      .remove(said["sessionId"].as_str().unwrap_or_default());
  })?;
  let on = asker(on_request);
  let last = Rc::new(Cell::new(0_u64));
  hear(view, "Runtime.bindingCalled", move |view, session, said| {
    let field = said["payload"]
      .as_str()
      .filter(|_| said["name"] == ASK)
      .and_then(|payload| serde_json::from_str(payload).ok());
    let Some(field) = field else { return };
    let field = Field {
      id,
      view: view.clone(),
      session: session.to_owned(),
      context: said["executionContextId"].clone(),
      said: field,
    };
    let (on, frames, last) = (Rc::clone(&on), Rc::clone(&frames), Rc::clone(&last));
    let number = last.get() + 1;
    last.set(number);
    turns::spawn(async move {
      let request = field.request(&frames).await;
      // Where a field is takes a while to learn, and what was asked since is what holds: that there is nothing to
      // offer any more is known at once.
      if let Some(request) = request.filter(|_| last.get() == number) {
        on(request);
      }
    });
  })?;
  let add = |source: &str, world: &str| {
    let params = json!({ "source": source, "worldName": world, "runImmediately": true });
    ("Page.addScriptToEvaluateOnNewDocument", params)
  };
  Ok(vec![
    ("Page.enable", json!({})),
    add(include_str!("fields.js"), WORLD),
    add(include_str!("pickers.js"), ""),
  ])
}

/// The world of our own in a frame: it is one for as long as the document is.
pub(super) async fn world(view: &ICoreWebView2, session: &str, frame: &str) -> Option<Value> {
  let of = json!({ "frameId": frame, "worldName": WORLD });
  let mut made = ask(view, session, "Page.createIsolatedWorld", &of).await.ok()?;
  Some(made["executionContextId"].take())
}

/// Has the script of a frame be heard. A binding for all that is to come would need `Runtime.enable`, which keeps all a
/// page writes to its console, and which a page can tell.
async fn listen(view: ICoreWebView2, session: String, frame: String) {
  let Some(context) = world(&view, &session, &frame).await else {
    return;
  };
  let bind = json!({ "name": ASK, "executionContextId": context });
  let late = json!({ "expression": "globalThis.lurqLate?.()", "contextId": context });
  let _ = ask(&view, &session, "Runtime.addBinding", &bind).await;
  call(&view, &session, "Runtime.evaluate", &late, |_| {});
}

struct Field {
  id: u64,
  view: ICoreWebView2,
  session: String,
  context: Value,
  said: Value,
}

type Quad = [f64; 4];

/// Left, top, right and bottom of a node's box, in CSS pixels of the session's page.
async fn quad(view: &ICoreWebView2, session: &str, node: Value, of: &str) -> Option<Quad> {
  let said = ask(view, session, "DOM.getBoxModel", &node).await.ok()?;
  let points: Vec<_> = said["model"][of].as_array()?.iter().filter_map(Value::as_f64).collect();
  let side = |from: usize| points.iter().copied().skip(from).step_by(2);
  let (least, most) = (
    |from| side(from).fold(f64::MAX, f64::min),
    |from| side(from).fold(f64::MIN, f64::max),
  );
  (points.len() == 8).then(|| [least(0), least(1), most(0), most(1)])
}

fn number_of(nodes: &Value, is: &impl Fn(&Value) -> bool) -> Option<Value> {
  let within = |kind| nodes[kind].as_array().into_iter().flatten();
  within("shadowRoots")
    .chain(within("children"))
    .find_map(|node| match is(node) {
      true => Some(node["backendNodeId"].clone()),
      false => number_of(node, is),
    })
}

impl Field {
  async fn request(self, frames: &Frames) -> Option<Request> {
    if self.said["options"].as_array().is_some_and(Vec::is_empty) {
      return self.asks([0.0; 4]);
    }
    let found = json!({ "expression": format!("lurqPlace({})", self.said["number"]), "contextId": self.context });
    let found = ask(&self.view, &self.session, "Runtime.evaluate", &found).await.ok()?;
    let node = json!({ "objectId": found["result"]["objectId"] });
    let at = quad(&self.view, &self.session, node.clone(), "border").await?;
    if !self.is_on_its_opener(&node, at).await? {
      return None;
    }
    let (left, top) = origin(&self.view, self.session.clone(), frames).await?;
    let scale = Host::page(self.id)?.scale.get();
    let at = [left + at[0], top + at[1], at[2] - at[0], at[3] - at[1]].map(|side| side * scale);
    self.asks(at)
  }

  /// A press on an input opens its picker only on the little calendar in it, which the page's scripts do not see.
  async fn is_on_its_opener(&self, node: &Value, at: Quad) -> Option<bool> {
    let on: Vec<_> = self.said["on"]
      .as_array()
      .into_iter()
      .flatten()
      .filter_map(Value::as_f64)
      .collect();
    let [x, y] = on[..] else { return Some(true) };
    let mut whole = node.clone();
    (whole["depth"], whole["pierce"]) = (json!(-1), json!(true));
    let said = ask(&self.view, &self.session, "DOM.describeNode", &whole).await.ok()?;
    let is_opener = |node: &Value| {
      let has = |name: &&Value| {
        name
          .as_str()
          .is_some_and(|name| name.contains("calendar-picker-indicator"))
      };
      node["attributes"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|said| has(&said))
    };
    let opener = number_of(&said["node"], &is_opener)?;
    let opener = quad(&self.view, &self.session, json!({ "backendNodeId": opener }), "border").await?;
    let (x, y) = (at[0] + x, at[1] + y);
    Some((opener[0]..=opener[2]).contains(&x) && (opener[1]..=opener[3]).contains(&y))
  }

  fn asks(self, at: [f64; 4]) -> Option<Request> {
    let said = &self.said;
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let some = |value: &Value| Some(text(value)).filter(|text| !text.is_empty());
    let all = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let kind = match said["kind"].as_str()? {
      "suggest" => {
        let item = |item: &Value| Suggestion {
          value: text(&item["value"]),
          label: some(&item["label"]),
        };
        return Some(Request::Suggestions {
          at,
          items: all(&said["options"]).iter().map(item).collect(),
          active: said["active"].as_u64().map(|number| number as usize),
          reply: self.reply().ok()?,
        });
      }
      "select" => {
        let item = |item: &Value| ListItem {
          number: item["number"].as_u64().unwrap_or_default() as usize,
          label: text(&item["label"]),
          group: some(&item["group"]),
          enabled: item["enabled"] == true,
          parted: item["parted"] == true,
        };
        return Some(Request::List {
          at,
          items: all(&said["options"]).iter().map(item).collect(),
          chosen: said["chosen"].as_u64().map(|number| number as usize),
          reply: self.reply().ok()?,
        });
      }
      "date" => PickerKind::Date,
      "month" => PickerKind::Month,
      "week" => PickerKind::Week,
      "time" => PickerKind::Time,
      "datetime-local" => PickerKind::DateTime,
      _ => PickerKind::Color,
    };
    let of = PickerFor {
      at,
      kind,
      value: text(&said["value"]),
      min: some(&said["min"]),
      max: some(&said["max"]),
      step: said["step"].as_str().and_then(|step| step.parse().ok()),
      suggested: all(&said["suggested"]).iter().map(text).collect(),
      required: said["required"] == true,
    };
    let reply = self.reply().ok()?;
    Some(Request::Picker { of, reply })
  }

  fn reply<T: Send + 'static>(self) -> Result<crate::Reply<T>>
  where
    Value: From<T>,
  {
    reply(self.id, move |answer: Option<T>| {
      let (number, answer) = (&self.said["number"], answer.map_or(Value::Null, Value::from));
      let give = json!({ "expression": format!("lurqGive({number}, {answer})"), "contextId": self.context });
      call(&self.view, &self.session, "Runtime.evaluate", &give, |_| {});
    })
  }
}

/// Where the page of a session is in the page, in CSS pixels.
async fn origin(view: &ICoreWebView2, mut session: String, frames: &Frames) -> Option<(f64, f64)> {
  let mut at = (0.0, 0.0);
  while !session.is_empty() {
    let (around, frame) = frames.borrow().get(&session).cloned()?;
    let owner = ask(view, &around, "DOM.getFrameOwner", &json!({ "frameId": frame }))
      .await
      .ok()?;
    let node = json!({ "backendNodeId": owner["backendNodeId"] });
    let [left, top, ..] = quad(view, &around, node, "content").await?;
    at = (at.0 + left, at.1 + top);
    session = around;
  }
  Some(at)
}
