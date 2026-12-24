use serde_json::{Value, json};

use super::{FULL, SCOPE};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Tool {
  Pages,
  Open,
  Close,
  Go,
  Read,
  Look,
  Click,
  Type,
  Key,
  Scroll,
  Choose,
  Wait,
  Ask,
  Answer,
  Log,
  Frames,
  Script,
  Cookies,
  Storage,
  Cdp,
}

/// A tool as an agent is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
  pub tool: Tool,
  pub name: String,
  pub says: &'static str,
  /// The JSON Schema of what it takes.
  pub takes: Value,
}

impl Tool {
  pub const ALL: [Self; 20] = [
    Self::Pages,
    Self::Open,
    Self::Close,
    Self::Go,
    Self::Read,
    Self::Look,
    Self::Click,
    Self::Type,
    Self::Key,
    Self::Scroll,
    Self::Choose,
    Self::Wait,
    Self::Ask,
    Self::Answer,
    Self::Log,
    Self::Frames,
    Self::Script,
    Self::Cookies,
    Self::Storage,
    Self::Cdp,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Self::Pages => "list",
      Self::Open => "open",
      Self::Close => "close",
      Self::Go => "go",
      Self::Read => "read",
      Self::Look => "look",
      Self::Click => "click",
      Self::Type => "type",
      Self::Key => "key",
      Self::Scroll => "scroll",
      Self::Choose => "choose",
      Self::Wait => "wait",
      Self::Ask => "ask_person",
      Self::Answer => "answer",
      Self::Log => "log",
      Self::Frames => "frames",
      Self::Script => "eval",
      Self::Cookies => "cookies",
      Self::Storage => "storage",
      Self::Cdp => "cdp",
    }
  }

  pub fn scope(self) -> &'static str {
    match self {
      Self::Script | Self::Cookies | Self::Storage | Self::Cdp => FULL,
      _ => SCOPE,
    }
  }

  /// Whether it does something in the page: it waits for a person who is there, and for the page to settle after.
  pub(super) fn is_act(self) -> bool {
    matches!(
      self,
      Self::Go
        | Self::Click
        | Self::Type
        | Self::Key
        | Self::Scroll
        | Self::Choose
        | Self::Answer
        | Self::Script
        | Self::Cdp
    )
  }

  /// Whether it changes nothing.
  pub fn is_reading(self) -> bool {
    matches!(
      self,
      Self::Pages | Self::Read | Self::Look | Self::Wait | Self::Log | Self::Frames
    )
  }

  fn says(self) -> &'static str {
    match self {
      Self::Pages => "The browser pages you may work in: the number of each, its address and title.",
      Self::Open => "Open another browser page at an address. Give the number it answers with to the other tools.",
      Self::Close => "Close a browser page you opened.",
      Self::Go => {
        "Load an address in a browser page, or go `back`, `forward` or `reload` in place of one, and wait until it settled."
      }
      Self::Read => {
        "Read a browser page: its text, and each thing in it as `[number] role \"name\" = \"value\" (states)`, with what is \
         in it below. The other tools take the number. A long page is read by its parts."
      }
      Self::Look => "A picture of what of the browser page is in view, or of all of it.",
      Self::Click => {
        "Click a node of a browser page, or a point of the picture that `look` gives, and wait until the page settled."
      }
      Self::Type => {
        "Put text into a field of a browser page, in place of what it holds; with no `node`, where the caret is. A date, \
         a time or a color is written as HTML does. `enter` presses Enter after."
      }
      Self::Key => "Press a key in a browser page: `Enter`, `Escape`, `ArrowDown`, `ctrl+a`.",
      Self::Scroll => {
        "Scroll a browser page by so many pixels, down or right where positive, or until a node is in view."
      }
      Self::Choose => "Choose an option of a `<select>` in a browser page, by its text or its value.",
      Self::Wait => {
        "Wait until a browser page says some text, no longer says it, or is at an address; with none of them, until it \
         settled."
      }
      Self::Ask => {
        "Ask the person to do something in a browser page that is theirs to do: to sign in, to solve a captcha, to decide. \
         They see your words over the page and say when it is done. Where it answers that they are not done, call it again."
      }
      Self::Answer => "Answer the dialog a browser page has open (`alert`, `confirm`, `prompt`).",
      Self::Log => {
        "What happened in a browser page: its console, errors no script caught, its requests. `since` is a number the \
         other tools give; without it, all that is kept."
      }
      Self::Frames => {
        "How many frames of a browser page were captured and shown since it was opened, and how they come to the screen."
      }
      Self::Script => {
        "Run JavaScript in a browser page: the value of the last expression, a promise's once it is kept."
      }
      Self::Cookies => {
        "The cookies sent to a browser page's address, those hidden from scripts too. `set` changes some first (name to \
         value), and `remove` takes one out by its name."
      }
      Self::Storage => {
        "What a browser page's site keeps: `area` is `local` (localStorage) or `page` (sessionStorage). `set` changes some \
         items first (name to text, or to null to remove)."
      }
      Self::Cdp => {
        "Call any method of the Chrome DevTools Protocol on a browser page: emulation, network, performance, storage."
      }
    }
  }

  /// What it takes, and which of it is needed.
  fn takes(self) -> (Value, &'static [&'static str]) {
    let of = |kind: &str, says: &str| json!({ "type": kind, "description": says });
    let node = of("integer", "The number in brackets the read tool gave");
    match self {
      Self::Pages | Self::Frames | Self::Close => (json!({}), &[]),
      Self::Open => (json!({ "address": of("string", "Where to") }), &["address"]),
      Self::Go => (
        json!({ "address": of("string", "An address, or `back`, `forward` or `reload`") }),
        &["address"],
      ),
      Self::Read => (json!({ "part": of("integer", "Of a long page, from 1") }), &[]),
      Self::Look => (
        json!({ "whole": of("boolean", "All of the page, and not only what is in view") }),
        &[],
      ),
      Self::Click => (
        json!({
          "node": node, "double": of("boolean", "Twice"),
          "x": of("number", "Of the picture, with `y`, in place of a node"), "y": of("number", "As `x`"),
        }),
        &[],
      ),
      Self::Type => (
        json!({ "node": node, "text": of("string", "What it is to hold"), "enter": of("boolean", "Press Enter after") }),
        &["text"],
      ),
      Self::Key => (
        json!({ "key": of("string", "With `ctrl+`, `shift+`, `alt+` before it where held") }),
        &["key"],
      ),
      Self::Scroll => (
        json!({ "node": node, "down": of("integer", "Pixels"), "right": of("integer", "Pixels") }),
        &[],
      ),
      Self::Choose => (
        json!({ "node": node, "option": of("string", "Its text or its value") }),
        &["node", "option"],
      ),
      Self::Wait => (
        json!({
          "text": of("string", "Until the page says it"), "gone": of("string", "Until it no longer says it"),
          "address": of("string", "Until this is in its address"), "seconds": of("integer", "At most; 10 unless told"),
        }),
        &[],
      ),
      Self::Ask => (
        json!({ "text": of("string", "What they are to do, in a sentence"), "seconds": of("integer", "At most; 45 unless told") }),
        &["text"],
      ),
      Self::Answer => (
        json!({ "accept": of("boolean", "OK, or Cancel"), "text": of("string", "What a `prompt` is answered with") }),
        &["accept"],
      ),
      Self::Log => (json!({ "since": of("integer", "Only what came after") }), &[]),
      Self::Script => (json!({ "script": of("string", "JavaScript") }), &["script"]),
      Self::Cookies => (
        json!({ "set": of("object", "Name to value"), "remove": of("string", "A name") }),
        &[],
      ),
      Self::Storage => (
        json!({ "area": { "enum": ["local", "page"] }, "set": of("object", "Name to text, or to null") }),
        &[],
      ),
      Self::Cdp => (
        json!({ "method": of("string", "As `Page.getLayoutMetrics`"), "params": of("object", "Of the method") }),
        &["method"],
      ),
    }
  }

  pub(super) fn spec(self, prefix: &str) -> ToolSpec {
    let (mut takes, needed) = self.takes();
    if !matches!(self, Self::Pages | Self::Open) {
      takes["page"] =
        json!({ "type": "integer", "description": "The page's number; not needed where there is one page" });
    }
    ToolSpec {
      tool: self,
      name: format!("{prefix}_{}", self.name()),
      says: self.says(),
      takes: json!({ "type": "object", "properties": takes, "required": needed }),
    }
  }
}
