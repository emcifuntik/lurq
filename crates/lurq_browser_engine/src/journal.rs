use std::{
  collections::{HashMap, VecDeque},
  sync::{Arc, Mutex, Weak},
  time::{Duration, SystemTime},
};

use serde_json::Value;

use crate::Crash;

/// Requests that never ended are forgotten past this many.
const UNDER_WAY: usize = 2000;

/// What a page's journal keeps. Unless told, nothing: it holds what a page says and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalOptions {
  pub console: bool,
  /// Errors no script caught, and what the browser itself says: a script blocked, a file not found.
  pub errors: bool,
  pub network: bool,
  /// Entries kept: those before them are dropped and counted.
  pub keeps: usize,
  /// The characters of one text; the rest is cut.
  pub longest: usize,
}

impl Default for JournalOptions {
  fn default() -> Self {
    Self {
      console: false,
      errors: false,
      network: false,
      keeps: 1000,
      longest: 16 * 1024,
    }
  }
}

impl JournalOptions {
  pub fn all() -> Self {
    Self {
      console: true,
      errors: true,
      network: true,
      ..Default::default()
    }
  }

  pub(crate) fn is_on(&self) -> bool {
    self.console || self.errors || self.network
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
  Debug,
  Info,
  Warning,
  Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
  pub address: String,
  /// Counted from 1, as an editor does.
  pub line: u64,
  pub column: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum End {
  Answered {
    status: u16,
    from_cache: bool,
    /// As they came: compressed, with the headers. `None` for a redirect.
    bytes: Option<u64>,
  },
  Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum What {
  Went(String),
  Console {
    level: Level,
    text: String,
    at: Option<At>,
  },
  /// No script caught it.
  Error {
    text: String,
    at: Option<At>,
  },
  /// The browser's own words.
  Notice {
    level: Level,
    text: String,
    address: Option<String>,
  },
  /// Written once it ended.
  Request {
    method: String,
    address: String,
    /// `Document`, `Script`, `Fetch` and the others of the DevTools protocol.
    kind: String,
    took: Duration,
    end: End,
  },
  Crashed(Crash),
  /// The page does not answer: `Life::Stuck`.
  Stuck,
  /// The app's, or an agent's.
  Note(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
  /// One more than the entry before it, from 1.
  pub number: u64,
  pub time: SystemTime,
  pub what: What,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entries {
  pub entries: Vec<Entry>,
  /// How many were asked for and are kept no more.
  pub missed: u64,
}

struct Sent {
  method: String,
  address: String,
  kind: String,
  from: f64,
  status: Option<u16>,
  from_cache: bool,
}

type Hears = Arc<dyn Fn(&Entry) + Send + Sync>;

#[derive(Default)]
struct Written {
  last: u64,
  entries: VecDeque<Entry>,
  sent: HashMap<(String, String), Sent>,
  hear: Vec<(u64, Hears)>,
  heard: u64,
}

struct Book {
  options: JournalOptions,
  written: Mutex<Written>,
}

/// What happened in a page. Its clones are the same journal.
#[derive(Clone)]
pub struct Journal(Arc<Book>);

/// Hears of new entries until it is dropped.
pub struct Listening(Weak<Book>, u64);

impl Drop for Listening {
  fn drop(&mut self) {
    if let Some(book) = self.0.upgrade() {
      let mut written = book.written.lock().unwrap();
      written.hear.retain(|(number, _)| *number != self.1);
    }
  }
}

impl Journal {
  pub(crate) fn new(options: JournalOptions) -> Self {
    Self(Arc::new(Book {
      options,
      written: Mutex::default(),
    }))
  }

  pub fn options(&self) -> &JournalOptions {
    &self.0.options
  }

  /// The number of the last entry: `since` it gives what comes after.
  pub fn mark(&self) -> u64 {
    self.0.written.lock().unwrap().last
  }

  /// `since(0)` is all that is kept.
  pub fn since(&self, mark: u64) -> Entries {
    let written = self.0.written.lock().unwrap();
    let first = written.last + 1 - written.entries.len() as u64;
    let from = mark.saturating_add(1).max(first);
    Entries {
      entries: written.entries.iter().skip((from - first) as usize).cloned().collect(),
      missed: first.saturating_sub(mark.saturating_add(1)),
    }
  }

  /// `hears` runs on the browser's thread and must not block.
  pub fn listen(&self, hears: impl Fn(&Entry) + Send + Sync + 'static) -> Listening {
    let mut written = self.0.written.lock().unwrap();
    written.heard += 1;
    let number = written.heard;
    written.hear.push((number, Arc::new(hears)));
    Listening(Arc::downgrade(&self.0), number)
  }

  pub fn note(&self, text: impl Into<String>) {
    self.write(What::Note(self.cut(text.into())));
  }

  pub fn clear(&self) {
    self.0.written.lock().unwrap().entries.clear();
  }

  fn cut(&self, mut text: String) -> String {
    if let Some((end, _)) = text.char_indices().nth(self.0.options.longest) {
      text.truncate(end);
      text.push('…');
    }
    text
  }

  pub(crate) fn write(&self, what: What) {
    let (entry, hear) = {
      let mut written = self.0.written.lock().unwrap();
      written.last += 1;
      let entry = Entry {
        number: written.last,
        time: SystemTime::now(),
        what,
      };
      written.entries.push_back(entry.clone());
      while written.entries.len() > self.0.options.keeps {
        written.entries.pop_front();
      }
      let hear: Vec<_> = written.hear.iter().map(|(_, hears)| Arc::clone(hears)).collect();
      (entry, hear)
    };
    hear.iter().for_each(|hears| hears(&entry));
  }

  /// An event of the DevTools protocol; `session` is of a frame of another site or a worker, and empty for the page.
  pub(crate) fn hear(&self, event: &str, session: &str, said: &Value) {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let key = (session.to_owned(), text(&said["requestId"]));
    match event {
      "Runtime.consoleAPICalled" => self.write(What::Console {
        level: match said["type"].as_str() {
          Some("error" | "assert") => Level::Error,
          Some("warning") => Level::Warning,
          Some("debug") => Level::Debug,
          _ => Level::Info,
        },
        text: self.cut(console(said["args"].as_array().map_or(&[], Vec::as_slice))),
        at: place(&said["stackTrace"]["callFrames"][0]),
      }),
      "Runtime.exceptionThrown" => {
        let thrown = &said["exceptionDetails"];
        let what = thrown["exception"]["description"].as_str().or(thrown["text"].as_str());
        self.write(What::Error {
          text: self.cut(what.unwrap_or_default().to_owned()),
          at: place(thrown),
        });
      }
      "Log.entryAdded" => {
        let entry = &said["entry"];
        self.write(What::Notice {
          level: match entry["level"].as_str() {
            Some("error") => Level::Error,
            Some("warning") => Level::Warning,
            Some("verbose") => Level::Debug,
            _ => Level::Info,
          },
          text: self.cut(text(&entry["text"])),
          address: entry["url"].as_str().map(|address| self.cut(address.to_owned())),
        });
      }
      "Network.requestWillBeSent" => {
        let from = said["timestamp"].as_f64().unwrap_or_default();
        if said["redirectResponse"].is_object() {
          let status = status(&said["redirectResponse"]);
          self.end(&key, from, |_| End::Answered {
            status,
            from_cache: false,
            bytes: None,
          });
        }
        let sent = Sent {
          method: text(&said["request"]["method"]),
          address: self.cut(text(&said["request"]["url"])),
          kind: text(&said["type"]),
          from,
          status: None,
          from_cache: false,
        };
        let mut written = self.0.written.lock().unwrap();
        if written.sent.len() >= UNDER_WAY {
          written.sent.clear();
        }
        written.sent.insert(key, sent);
      }
      "Network.requestServedFromCache" => self.sent(&key, |sent| sent.from_cache = true),
      "Network.responseReceived" => self.sent(&key, |sent| {
        sent.status = Some(status(&said["response"]));
        sent.from_cache |= said["response"]["fromDiskCache"] == true;
      }),
      "Network.loadingFinished" => {
        let bytes = said["encodedDataLength"].as_f64().map(|bytes| bytes as u64);
        self.end(&key, said["timestamp"].as_f64().unwrap_or_default(), |sent| {
          End::Answered {
            status: sent.status.unwrap_or_default(),
            from_cache: sent.from_cache,
            bytes,
          }
        });
      }
      "Network.loadingFailed" => {
        let why = said["blockedReason"].as_str().or(said["errorText"].as_str());
        let why = why.unwrap_or_default().to_owned();
        self.end(&key, said["timestamp"].as_f64().unwrap_or_default(), |_| {
          End::Failed(why)
        });
      }
      _ => {}
    }
  }

  fn sent(&self, key: &(String, String), change: impl FnOnce(&mut Sent)) {
    if let Some(sent) = self.0.written.lock().unwrap().sent.get_mut(key) {
      change(sent);
    }
  }

  fn end(&self, key: &(String, String), at: f64, end: impl FnOnce(&Sent) -> End) {
    let sent = self.0.written.lock().unwrap().sent.remove(key);
    if let Some(sent) = sent {
      let end = end(&sent);
      self.write(What::Request {
        took: Duration::try_from_secs_f64(at - sent.from).unwrap_or_default(),
        method: sent.method,
        address: sent.address,
        kind: sent.kind,
        end,
      });
    }
  }
}

fn status(answer: &Value) -> u16 {
  answer["status"]
    .as_u64()
    .and_then(|status| status.try_into().ok())
    .unwrap_or_default()
}

fn place(said: &Value) -> Option<At> {
  let address = said["url"].as_str().filter(|address| !address.is_empty())?;
  Some(At {
    address: address.to_owned(),
    line: said["lineNumber"].as_u64()? + 1,
    column: said["columnNumber"].as_u64()? + 1,
  })
}

/// What was given to `console.log`, as DevTools shows it on one line.
fn console(given: &[Value]) -> String {
  let mut left = given.iter();
  let mut text = String::new();
  if given.len() > 1
    && let Some(format) = given[0]["value"].as_str().filter(|format| format.contains('%'))
  {
    left.next();
    let mut rest = format;
    while let Some(at) = rest.find('%') {
      text += &rest[..at];
      let kind = rest[at + 1..].chars().next();
      let taken = match kind {
        Some('%') => Some("%".to_owned()),
        Some('s' | 'd' | 'i' | 'f' | 'o' | 'O') => left.next().map(value),
        Some('c') => left.next().map(|_| String::new()),
        _ => None,
      };
      let after = at + 1 + if taken.is_some() { 1 } else { 0 };
      text += taken.as_deref().unwrap_or("%");
      rest = &rest[after..];
    }
    text += rest;
  }
  for given in left {
    if !text.is_empty() {
      text.push(' ');
    }
    text += &value(given);
  }
  text
}

fn value(given: &Value) -> String {
  if let Some(text) = given["value"].as_str() {
    return text.to_owned();
  }
  let preview = &given["preview"];
  if let Some(properties) = preview["properties"].as_array()
    && given["subtype"] != "error"
  {
    let array = preview["subtype"] == "array";
    let mut parts: Vec<_> = properties
      .iter()
      .map(|property| {
        let shown = property["value"].as_str().unwrap_or("…");
        match array {
          true => shown.to_owned(),
          false => format!("{}: {shown}", property["name"].as_str().unwrap_or_default()),
        }
      })
      .collect();
    if preview["overflow"] == true {
      parts.push("…".to_owned());
    }
    let parts = parts.join(", ");
    return if array {
      format!("[{parts}]")
    } else {
      format!("{{{parts}}}")
    };
  }
  match (given["description"].as_str(), &given["value"]) {
    (Some(description), _) => description.to_owned(),
    (None, Value::Null) => given["type"]
      .as_str()
      .filter(|kind| *kind == "undefined")
      .unwrap_or("null")
      .to_owned(),
    (None, value) => value.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;

  fn texts(journal: &Journal, mark: u64) -> Vec<String> {
    let text = |entry: Entry| match entry.what {
      What::Note(text) | What::Console { text, .. } => text,
      other => format!("{other:?}"),
    };
    journal.since(mark).entries.into_iter().map(text).collect()
  }

  #[test]
  fn entries_are_kept_by_number_and_those_dropped_are_counted() {
    let journal = Journal::new(JournalOptions {
      keeps: 3,
      longest: 4,
      ..Default::default()
    });
    assert_eq!((journal.mark(), journal.since(0)), (0, Entries::default()));
    for text in ["1", "2", "3", "4", "довго"] {
      journal.note(text);
    }
    assert_eq!(texts(&journal, 3), ["4", "довг…"]);
    assert_eq!((texts(&journal, 0).len(), journal.since(0).missed), (3, 2));
    assert_eq!(
      (journal.since(2).missed, journal.since(5), journal.since(99)),
      (0, Entries::default(), Entries::default())
    );
    journal.clear();
    assert_eq!(
      (journal.mark(), journal.since(3)),
      (
        5,
        Entries {
          entries: Vec::new(),
          missed: 2
        }
      )
    );
  }

  #[test]
  fn a_listener_hears_until_it_is_dropped_and_may_write() {
    let journal = Journal::new(JournalOptions::default());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (into, again) = (Arc::clone(&heard), journal.clone());
    let listening = journal.listen(move |entry| {
      into.lock().unwrap().push(entry.number);
      if entry.number == 1 {
        again.note("from the listener");
      }
    });
    journal.note("a");
    drop(listening);
    journal.note("b");
    assert_eq!(*heard.lock().unwrap(), [1, 2]);
  }

  #[test]
  fn the_console_is_one_line_as_devtools_shows_it() {
    let log = |args: Value| {
      let journal = Journal::new(JournalOptions::all());
      journal.hear("Runtime.consoleAPICalled", "", &json!({ "type": "log", "args": args }));
      texts(&journal, 0).remove(0)
    };
    let number = json!({ "type": "number", "value": 5, "description": "5" });
    let string = |text: &str| json!({ "type": "string", "value": text });
    assert_eq!(
      log(json!([string("a"), number, { "type": "undefined" }, { "subtype": "null", "value": null }])),
      "a 5 undefined null"
    );
    assert_eq!(
      log(json!([
        string("%cred %s is 100%% %x"),
        string("color:red"),
        string("it"),
        string("more")
      ])),
      "red it is 100% %x more"
    );
    assert_eq!(log(json!([string("100%")])), "100%");
    let object = json!({ "type": "object", "description": "Object", "preview": { "overflow": true, "properties": [
      { "name": "a", "value": "1" }, { "name": "b", "value": "x" }] } });
    assert_eq!(log(json!([object])), "{a: 1, b: x, …}");
    let array =
      json!({ "subtype": "array", "preview": { "subtype": "array", "properties": [{ "name": "0", "value": "7" }] } });
    assert_eq!(log(json!([array])), "[7]");
  }

  #[test]
  fn a_request_is_written_once_it_ended_and_a_redirect_apart() {
    let journal = Journal::new(JournalOptions::all());
    let hear = |event: &str, session: &str, said: Value| journal.hear(&format!("Network.{event}"), session, &said);
    let sent = |address: &str, at: f64| json!({ "requestId": "1", "timestamp": at, "type": "Fetch", "request": { "method": "GET", "url": address } });
    hear("requestWillBeSent", "", sent("http://a/", 1.0));
    hear("requestWillBeSent", "frame", sent("http://other/", 1.0));
    let mut next = sent("http://b/", 2.0);
    next["redirectResponse"] = json!({ "status": 302 });
    hear("requestWillBeSent", "", next);
    hear(
      "responseReceived",
      "",
      json!({ "requestId": "1", "response": { "status": 200 } }),
    );
    hear(
      "loadingFinished",
      "",
      json!({ "requestId": "1", "timestamp": 2.5, "encodedDataLength": 90 }),
    );
    hear(
      "loadingFailed",
      "frame",
      json!({ "requestId": "1", "timestamp": 1.0, "errorText": "net::ERR_FAILED" }),
    );
    hear(
      "loadingFinished",
      "",
      json!({ "requestId": "never sent", "timestamp": 2.5 }),
    );
    let ends: Vec<_> = journal
      .since(0)
      .entries
      .into_iter()
      .map(|entry| match entry.what {
        What::Request { address, took, end, .. } => (address, took.as_millis(), end),
        other => panic!("{other:?}"),
      })
      .collect();
    let answered = |status, bytes| End::Answered {
      status,
      from_cache: false,
      bytes,
    };
    assert_eq!(
      ends,
      [
        ("http://a/".into(), 1000, answered(302, None)),
        ("http://b/".into(), 500, answered(200, Some(90))),
        ("http://other/".into(), 0, End::Failed("net::ERR_FAILED".into())),
      ]
    );
  }
}
