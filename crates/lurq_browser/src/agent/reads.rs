//! What an agent reads of a page.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{
  Answer,
  desk::first,
  outline::{Frames, outline},
};
use crate::{At, End, Entry, Pending, Settle, Settled, WebPage, What};

const ANSWERS: Duration = Duration::from_secs(20);

pub(super) async fn ask(page: &WebPage, method: &str, params: Value) -> Result<Value, String> {
  in_time(page, page.cdp(method, params)).await
}

pub(super) async fn eval(page: &WebPage, script: &str) -> Result<Value, String> {
  in_time(page, page.eval(script)).await
}

/// A page that a script holds answers nothing.
async fn in_time(page: &WebPage, asked: Pending<Value>) -> Result<Value, String> {
  match first(asked, page.after(ANSWERS)).await {
    Some(said) => said.map_err(|error| error.to_string()),
    None => Err("the page does not answer: a script holds it. Load it again, or go elsewhere".into()),
  }
}

/// Calls a function on a node, and says what it returned.
pub(super) async fn run_on(page: &WebPage, node: u64, function: &str, with: Value) -> Result<Value, String> {
  let found = ask(page, "DOM.resolveNode", json!({ "backendNodeId": node })).await?;
  let with: Vec<_> = with
    .as_array()
    .into_iter()
    .flatten()
    .map(|value| json!({ "value": value }))
    .collect();
  let call = json!({
    "objectId": found["object"]["objectId"],
    "functionDeclaration": function,
    "arguments": with,
    "returnByValue": true,
  });
  let mut said = ask(page, "Runtime.callFunctionOn", call).await?;
  match said["exceptionDetails"]["exception"]["description"].as_str() {
    Some(thrown) => Err(thrown.to_owned()),
    None => Ok(said["result"]["value"].take()),
  }
}

pub(super) fn node_of(args: &Value) -> Result<u64, String> {
  args["node"]
    .as_u64()
    .ok_or_else(|| "`node` is the number the read tool gives in brackets".to_owned())
}

/// The frames of the page's own process. One of another site speaks in a session apart.
fn frames_of(tree: &Value) -> Vec<Value> {
  let mut all = vec![tree["frame"]["id"].clone()];
  let within = tree["childFrames"].as_array().into_iter().flatten();
  all.extend(within.flat_map(frames_of));
  all
}

/// The characters from `from` on, at the end of a line where one is near.
fn cut(text: &str, longest: usize) -> Vec<&str> {
  let (mut parts, mut rest) = (Vec::new(), text);
  while let Some((end, _)) = rest.char_indices().nth(longest) {
    let end = rest[..end].rfind('\n').map_or(end, |line| line + 1);
    let (part, after) = rest.split_at(end);
    parts.push(part);
    rest = after;
  }
  parts.push(rest);
  parts
}

pub(super) async fn read(page: &WebPage, args: &Value, longest: usize) -> Result<Value, String> {
  let tree = ask(page, "Page.getFrameTree", json!({})).await?;
  let mut frames = Frames::new();
  for frame in frames_of(&tree["frameTree"]).into_iter().skip(1) {
    let frame = json!({ "frameId": frame });
    // One of another site has no tree here.
    if let Ok(owner) = ask(page, "DOM.getFrameOwner", frame.clone()).await
      && let Some(node) = owner["backendNodeId"].as_u64()
      && let Ok(tree) = ask(page, "Accessibility.getFullAXTree", frame).await
    {
      frames.insert(node, tree);
    }
  }
  let tree = ask(page, "Accessibility.getFullAXTree", json!({})).await?;
  let text = outline(&tree, &frames);
  let parts = cut(&text, longest.max(1000));
  let part = args["part"].as_u64().unwrap_or(1).max(1) as usize;
  let shown = parts
    .get(part - 1)
    .ok_or_else(|| format!("the page has {} parts", parts.len()))?;
  let mut said = json!({
    "address": page.address().get_untracked(),
    "title": page.title().get_untracked(),
    "text": shown,
  });
  if parts.len() > 1 {
    (said["part"], said["of"]) = (json!(part), json!(parts.len()));
  }
  if let Some(dialog) = page.0.over.dialog() {
    said["waits_for"] = dialog;
  }
  Ok(said)
}

/// As a person sees it, in CSS pixels, so that no picture is larger than the page.
pub(super) async fn look(page: &WebPage, args: &Value) -> Result<Answer, String> {
  let said = ask(page, "Page.getLayoutMetrics", json!({})).await?;
  let whole = args["whole"] == true;
  let of = &said[if whole { "cssContentSize" } else { "cssVisualViewport" }];
  let side = |names: [&str; 2]| names.iter().find_map(|name| of[*name].as_f64()).unwrap_or_default();
  let (x, y) = (side(["pageX", "x"]), side(["pageY", "y"]));
  let (width, height) = (
    side(["clientWidth", "width"]),
    side(["clientHeight", "height"]).min(TALLEST),
  );
  let ratio = eval(page, "devicePixelRatio").await?.as_f64().unwrap_or(1.0);
  let clip = json!({ "x": x, "y": y, "width": width, "height": height, "scale": 1.0 / ratio });
  let shot = json!({ "format": "jpeg", "quality": 80, "clip": clip, "captureBeyondViewport": whole });
  let said = ask(page, "Page.captureScreenshot", shot).await?;
  let data = said["data"]
    .as_str()
    .and_then(from_base64)
    .ok_or("the page gave no picture")?;
  Ok(Answer::Picture {
    data,
    mime: "image/jpeg",
  })
}

/// Of a picture of a whole page.
const TALLEST: f64 = 8000.0;

fn from_base64(text: &str) -> Option<Vec<u8>> {
  let of = |byte: u8| match byte {
    b'A'..=b'Z' => Some(byte - b'A'),
    b'a'..=b'z' => Some(byte - b'a' + 26),
    b'0'..=b'9' => Some(byte - b'0' + 52),
    b'+' => Some(62),
    b'/' => Some(63),
    _ => None,
  };
  let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
  for four in text.trim_end_matches('=').as_bytes().chunks(4) {
    let mut bits = 0u32;
    for byte in four {
      bits = bits << 6 | u32::from(of(*byte)?);
    }
    bits <<= 6 * (4 - four.len());
    bytes.extend_from_slice(&bits.to_be_bytes()[1..four.len()]);
  }
  Some(bytes)
}

pub(super) async fn wait(page: &WebPage, args: &Value, settle: Settle) -> Result<Value, String> {
  let limit = Duration::from_secs(args["seconds"].as_u64().unwrap_or(10).min(50));
  let part = |name: &str| args[name].as_str();
  let (text, gone, address) = (part("text"), part("gone"), part("address"));
  let from = Instant::now();
  if (text, gone, address) == (None, None, None) {
    let settled = page.watch().settled(Settle { limit, ..settle }).await;
    let settled = settled.map_err(|error| error.to_string())?;
    return Ok(json!({ "settled": settled == Settled::Quiet, "waits_for": page.0.over.dialog() }));
  }
  loop {
    let body = match (text, gone) {
      (None, None) => String::new(),
      // A page between two documents has no body.
      _ => match eval(page, "document.body?.innerText ?? ''").await? {
        Value::String(body) => body,
        _ => String::new(),
      },
    };
    let is_so = text.is_none_or(|text| body.contains(text))
      && gone.is_none_or(|gone| !body.contains(gone))
      && address.is_none_or(|part| page.address().with_untracked(|address| address.contains(part)));
    if is_so || from.elapsed() >= limit {
      return Ok(json!({ "is_so": is_so, "after_ms": from.elapsed().as_millis() as u64 }));
    }
    let pause = page.after(Duration::from_millis(150)).await;
    pause.map_err(|error| error.to_string())?;
  }
}

/// The query may hold a token, and is not the log's to give.
fn bare(address: &str) -> &str {
  address.split(['?', '#']).next().unwrap_or(address)
}

fn line(entry: &Entry) -> String {
  let at = |at: &Option<At>| {
    let at = at.as_ref();
    at.map_or_else(String::new, |at| {
      format!(" ({}:{}:{})", bare(&at.address), at.line, at.column)
    })
  };
  let said = match &entry.what {
    What::Went(address) => format!("went to {}", bare(address)),
    What::Console { level, text, at: place } => format!("console {level:?}: {text}{}", at(place)),
    What::Error { text, at: place } => format!("uncaught {text}{}", at(place)),
    What::Notice { level, text, address } => {
      let of = address
        .as_deref()
        .map_or_else(String::new, |address| format!(" ({})", bare(address)));
      format!("browser {level:?}: {text}{of}")
    }
    What::Request {
      method,
      address,
      took,
      end,
      ..
    } => {
      let end = match end {
        End::Answered { status, .. } => status.to_string(),
        End::Failed(why) => format!("failed, {why}"),
      };
      format!("{method} {} → {end}, {} ms", bare(address), took.as_millis())
    }
    What::Crashed(crash) => format!("crashed: {:?}, {:?}", crash.of, crash.why),
    What::Stuck => "the page does not answer".to_owned(),
    What::Note(text) => format!("note: {text}"),
    other => format!("{other:?}"),
  };
  format!("[{}] {said}", entry.number)
}

pub(super) fn log(page: &WebPage, args: &Value) -> Result<Value, String> {
  let read = page.journal().since(args["since"].as_u64().unwrap_or_default());
  let lines: Vec<_> = read.entries.iter().map(line).collect();
  Ok(json!({ "log": lines.join("\n"), "missed": read.missed, "mark": page.journal().mark() }))
}

pub(super) fn frames(page: &WebPage) -> Result<Value, String> {
  let (stats, way) = (page.frame_stats(), page.frames_way());
  Ok(json!({ "captured": stats.captured, "shown": stats.shown, "way": way.map(|way| format!("{way:?}")) }))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_log_gives_no_query() {
    let entry = Entry {
      number: 3,
      time: std::time::SystemTime::now(),
      what: What::Request {
        method: "GET".into(),
        address: "https://a.example/in?token=SECRET#x".into(),
        kind: "Fetch".into(),
        took: Duration::from_millis(12),
        end: End::Failed("net::ERR_FAILED".into()),
      },
    };
    let said = "[3] GET https://a.example/in → failed, net::ERR_FAILED, 12 ms";
    assert_eq!(line(&entry), said);
  }

  #[test]
  fn a_long_page_is_cut_at_the_ends_of_lines() {
    assert_eq!(cut("", 4), [""]);
    assert_eq!(cut("ab\ncd\nef", 6), ["ab\ncd\n", "ef"]);
    assert_eq!(cut("ab\ncd\nef", 5), ["ab\n", "cd\nef"]);
    assert_eq!(cut("їжакєґ", 4), ["їжак", "єґ"]);
  }

  #[test]
  fn a_picture_comes_out_of_base64() {
    for (text, bytes) in [
      ("", ""),
      ("TQ==", "M"),
      ("TWE=", "Ma"),
      ("TWFu", "Man"),
      ("TWFuTQ==", "ManM"),
    ] {
      assert_eq!(from_base64(text).unwrap(), bytes.as_bytes());
    }
    assert_eq!(from_base64("/+8=").unwrap(), [255, 239]);
    assert_eq!(from_base64("T*=="), None);
  }
}
