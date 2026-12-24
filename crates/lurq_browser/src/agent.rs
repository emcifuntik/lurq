//! MCP tools that act on the page the person sees.

use std::sync::Arc;

use lurq::mcp::{McpTool, Scope};
use serde_json::{Value, json};

use crate::{Area, At, Cookie, End, Entry, JournalOptions, Question, Reply, Right, Rules, Site, WebPage, What};

/// Reading, clicking and typing.
pub const SCOPE: &str = "browser";
/// What reads the person's sign-ins: cookies, storage, and scripts and the DevTools protocol, which reach both.
pub const FULL: &str = "browser_full";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Tool {
  Go,
  Read,
  Click,
  Type,
  Log,
  Frames,
  Script,
  Cookies,
  Storage,
  Cdp,
}

impl Tool {
  pub const ALL: [Self; 10] = [
    Self::Go,
    Self::Read,
    Self::Click,
    Self::Type,
    Self::Log,
    Self::Frames,
    Self::Script,
    Self::Cookies,
    Self::Storage,
    Self::Cdp,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Self::Go => "go",
      Self::Read => "read",
      Self::Click => "click",
      Self::Type => "type",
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
}

/// A tool the agent is about to use, for the app to allow: once, for a while or never is the app's to remember.
pub struct Use {
  pub tool: Tool,
  /// Where the page is, or where it is sent.
  pub address: String,
  pub reply: Reply<()>,
}

#[derive(Clone)]
pub struct AgentOptions {
  /// A tool is named `<prefix>_<name>`: each page an agent has needs its own.
  pub prefix: String,
  pub tools: Vec<Tool>,
  /// Asked before each use. The agent waits for the answer.
  pub on_use: Arc<dyn Fn(Use) + Send + Sync>,
}

impl AgentOptions {
  /// The rules say what the agent may use at a site (`Right::Agent` of the tool's name), and `ask` what they do not.
  /// `WebPage::ask` has the person decide over the page.
  pub fn by(rules: &Rules, ask: impl Fn(Question) + Send + Sync + 'static) -> Self {
    let rules = rules.clone();
    Self {
      on_use: Arc::new(move |wanted| {
        let right = Right::Agent(wanted.tool.name().to_owned());
        if let Some(question) = rules.settle(&wanted.address, right, wanted.reply) {
          ask(question);
        }
      }),
      ..Default::default()
    }
  }
}

/// Every tool but those of [`FULL`], with nothing asked.
impl Default for AgentOptions {
  fn default() -> Self {
    Self {
      prefix: "page".into(),
      tools: Tool::ALL.into_iter().filter(|tool| tool.scope() == SCOPE).collect(),
      on_use: Arc::new(|wanted| wanted.reply.allow()),
    }
  }
}

const SILENT: [&str; 5] = ["none", "generic", "InlineTextBox", "RootWebArea", "StaticText"];

async fn ask(page: &WebPage, method: &str, params: Value) -> Result<Value, String> {
  page.cdp(method, params).await.map_err(|error| error.to_string())
}

async fn eval(page: &WebPage, script: &str) -> Result<Value, String> {
  page.eval(script).await.map_err(|error| error.to_string())
}

fn outline(tree: &Value) -> String {
  let nodes = tree["nodes"].as_array().map(Vec::as_slice).unwrap_or_default();
  let mut lines = String::new();
  for node in nodes {
    let (role, name) = (
      node["role"]["value"].as_str().unwrap_or_default(),
      node["name"]["value"].as_str().unwrap_or_default(),
    );
    let text = role == "StaticText" && !name.trim().is_empty();
    if node["ignored"] == true || (SILENT.contains(&role) && !text) {
      continue;
    }
    let value = node["value"]["value"].as_str().filter(|value| !value.is_empty());
    let value = value.map(|value| format!(" = {value:?}")).unwrap_or_default();
    let number = &node["backendDOMNodeId"];
    lines += &if text {
      format!("{name:?}\n")
    } else {
      format!("[{number}] {role} {name:?}{value}\n")
    };
  }
  lines
}

fn node_of(args: &Value) -> Result<u64, String> {
  args["node"]
    .as_u64()
    .ok_or_else(|| "`node` is the number page_read gives in brackets".to_owned())
}

async fn press(page: &WebPage, node: u64) -> Result<(), String> {
  let of = json!({ "backendNodeId": node });
  ask(page, "DOM.scrollIntoViewIfNeeded", of.clone()).await?;
  let quads = ask(page, "DOM.getContentQuads", of).await?;
  let quad: Vec<f64> = quads["quads"][0]
    .as_array()
    .ok_or("the node has no box")?
    .iter()
    .filter_map(Value::as_f64)
    .collect();
  let middle = |from: usize| quad.iter().skip(from).step_by(2).sum::<f64>() / 4.0;
  let (x, y) = (middle(0), middle(1));
  for (kind, buttons) in [("mouseMoved", 0), ("mousePressed", 1), ("mouseReleased", 0)] {
    let button = if kind == "mouseMoved" { "none" } else { "left" };
    let params = json!({ "type": kind, "x": x, "y": y, "button": button, "buttons": buttons, "clickCount": 1 });
    ask(page, "Input.dispatchMouseEvent", params).await?;
  }
  Ok(())
}

async fn allowed(options: &AgentOptions, tool: Tool, address: String) -> Result<(), String> {
  let (reply, answer) = Reply::later();
  (options.on_use)(Use { tool, address, reply });
  match answer.await {
    Ok(Some(())) => Ok(()),
    _ => Err("the app did not allow this".to_owned()),
  }
}

async fn go(page: WebPage, args: Value) -> Result<Value, String> {
  let address = args["address"].as_str().ok_or("`address` is needed")?;
  let said = ask(&page, "Page.navigate", json!({ "url": address })).await?;
  if let Some(error) = said["errorText"].as_str() {
    return Err(error.to_owned());
  }
  let loaded = "new Promise(done => document.readyState === 'complete' ? done() : addEventListener('load', done))\
                .then(() => ({ address: location.href, title: document.title }))";
  eval(&page, loaded).await
}

async fn read(page: WebPage, _args: Value) -> Result<Value, String> {
  let tree = ask(&page, "Accessibility.getFullAXTree", json!({})).await?;
  Ok(json!({
    "address": page.address().get_untracked(),
    "title": page.title().get_untracked(),
    "page": outline(&tree),
  }))
}

async fn click(page: WebPage, args: Value) -> Result<Value, String> {
  press(&page, node_of(&args)?).await?;
  Ok(json!({ "ok": true }))
}

async fn write(page: WebPage, args: Value) -> Result<Value, String> {
  let text = args["text"].as_str().ok_or("`text` is needed")?;
  ask(&page, "DOM.focus", json!({ "backendNodeId": node_of(&args)? })).await?;
  eval(&page, "document.execCommand('selectAll')").await?;
  ask(&page, "Input.insertText", json!({ "text": text })).await?;
  Ok(json!({ "ok": true }))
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

async fn log(page: WebPage, args: Value) -> Result<Value, String> {
  let read = page.journal().since(args["since"].as_u64().unwrap_or_default());
  let lines: Vec<_> = read.entries.iter().map(line).collect();
  Ok(json!({ "log": lines.join("\n"), "missed": read.missed, "mark": page.journal().mark() }))
}

async fn cookies(page: WebPage, args: Value) -> Result<Value, String> {
  let address = page.address().get_untracked();
  let wrong = |error: crate::Error| error.to_string();
  if let Some(name) = args["remove"].as_str() {
    for cookie in page.data().cookies(Some(&address)).await.map_err(wrong)? {
      if cookie.name == name {
        let removed = page.data().remove_cookie(&cookie.name, &cookie.domain, &cookie.path);
        removed.await.map_err(wrong)?;
      }
    }
  }
  if let Some(cookies) = args["set"].as_object() {
    let site = Site::of(&address).map_err(wrong)?;
    for (name, value) in cookies {
      let cookie = Cookie {
        secure: address.starts_with("https:"),
        ..Cookie::new(name, value.as_str().unwrap_or_default(), site.host())
      };
      page.data().set_cookie(cookie).await.map_err(wrong)?;
    }
  }
  let cookies = page.data().cookies(Some(&address)).await.map_err(wrong)?;
  let shown = |cookie: &Cookie| {
    json!({ "name": cookie.name, "value": cookie.value, "domain": cookie.domain, "path": cookie.path,
            "httpOnly": cookie.http_only, "secure": cookie.secure, "session": cookie.expires.is_none() })
  };
  Ok(json!({ "cookies": cookies.iter().map(shown).collect::<Vec<_>>() }))
}

async fn storage(page: WebPage, args: Value) -> Result<Value, String> {
  let area = match args["area"].as_str() {
    Some("page") => Area::Page,
    _ => Area::Local,
  };
  if let Some(changes) = args["set"].as_object() {
    let changes: Vec<_> = changes
      .iter()
      .map(|(name, value)| (name.clone(), value.as_str().map(str::to_owned)))
      .collect();
    let changed = page.change_storage(area, changes).await;
    changed.map_err(|error| error.to_string())?;
  }
  let items = page.storage(area).await.map_err(|error| error.to_string())?;
  Ok(json!({ "items": items }))
}

async fn frames(page: WebPage, _args: Value) -> Result<Value, String> {
  let (stats, way) = (page.frame_stats(), page.frames_way());
  Ok(json!({ "captured": stats.captured, "shown": stats.shown, "way": way.map(|way| format!("{way:?}")) }))
}

async fn script(page: WebPage, args: Value) -> Result<Value, String> {
  eval(&page, args["script"].as_str().ok_or("`script` is needed")?).await
}

async fn cdp(page: WebPage, args: Value) -> Result<Value, String> {
  let method = args["method"].as_str().ok_or("`method` is needed")?;
  ask(&page, method, args.get("params").cloned().unwrap_or_else(|| json!({}))).await
}

fn made<Done>(
  page: &WebPage,
  options: &AgentOptions,
  tool: Tool,
  says: &str,
  takes: Value,
  does: fn(WebPage, Value) -> Done,
) -> McpTool
where
  Done: Future<Output = Result<Value, String>> + Send + 'static,
{
  let needed: Vec<_> = takes
    .as_object()
    .into_iter()
    .flat_map(|takes| takes.keys())
    .filter(|name| !["params", "since", "set", "remove", "area"].contains(&name.as_str()))
    .collect();
  let schema = json!({ "type": "object", "properties": takes, "required": needed });
  let (page, options) = (page.clone(), options.clone());
  McpTool::new(format!("{}_{}", options.prefix, tool.name()))
    .description(says)
    .scope(Scope::custom(tool.scope()))
    .input_schema(schema)
    .async_handler(move |args| {
      let (page, options) = (page.clone(), options.clone());
      async move {
        let address = match (tool, args["address"].as_str()) {
          (Tool::Go, Some(address)) => address.to_owned(),
          _ => page.address().get_untracked(),
        };
        allowed(&options, tool, address).await?;
        let mark = page.journal().mark();
        let mut said = does(page.clone(), args).await;
        // What came of an act is read from here.
        if let (Tool::Go | Tool::Click | Tool::Type, Ok(said)) = (tool, &mut said)
          && page.journal().options() != &JournalOptions::default()
        {
          said["log_since"] = json!(mark);
        }
        said
      }
    })
}

pub fn tools(page: &WebPage, options: &AgentOptions) -> Vec<McpTool> {
  let node = json!({ "type": "integer", "description": "The number in brackets the read tool gave" });
  let string = json!({ "type": "string" });
  options
    .tools
    .iter()
    .map(|tool| match *tool {
      Tool::Go => made(
        page,
        options,
        *tool,
        "Load an address in the browser's page and wait until it is loaded.",
        json!({ "address": string }),
        go,
      ),
      Tool::Read => made(
        page,
        options,
        *tool,
        "Read the browser's page: its text, and each control as `[number] role \"name\"`. The click and type tools take the number.",
        json!({}),
        read,
      ),
      Tool::Click => made(
        page,
        options,
        *tool,
        "Click a node of the browser's page.",
        json!({ "node": node }),
        click,
      ),
      Tool::Type => made(
        page,
        options,
        *tool,
        "Put text into a field of the browser's page, in place of what it holds.",
        json!({ "node": node, "text": string }),
        write,
      ),
      Tool::Log => made(
        page,
        options,
        *tool,
        "What happened in the browser's page: its console, errors no script caught, its requests. `since` is a number the \
         click, type, go and log tools give; without it, all that is kept.",
        json!({ "since": { "type": "integer" } }),
        log,
      ),
      Tool::Frames => made(
        page,
        options,
        *tool,
        "How many frames of the page were captured and shown since it was opened, and how they come to the screen.",
        json!({}),
        frames,
      ),
      Tool::Script => made(
        page,
        options,
        *tool,
        "Run JavaScript in the browser's page: the value of the last expression, a promise's once it is kept.",
        json!({ "script": string }),
        script,
      ),
      Tool::Cookies => made(
        page,
        options,
        *tool,
        "The cookies sent to the page's address, those hidden from scripts too. `set` changes some first (name to value), \
         and `remove` takes one out by its name.",
        json!({ "set": { "type": "object" }, "remove": string }),
        cookies,
      ),
      Tool::Storage => made(
        page,
        options,
        *tool,
        "What the page's site keeps: `area` is `local` (localStorage) or `page` (sessionStorage). `set` changes some items \
         first (name to text, or to null to remove).",
        json!({ "area": { "enum": ["local", "page"] }, "set": { "type": "object" } }),
        storage,
      ),
      Tool::Cdp => made(
        page,
        options,
        *tool,
        "Call any method of the Chrome DevTools Protocol on the browser's page: emulation, network, performance, storage, screenshots.",
        json!({ "method": string, "params": { "type": "object" } }),
        cdp,
      ),
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use std::{
    pin::pin,
    task::{Context, Poll, Waker},
  };

  use super::*;

  fn now<T>(work: impl Future<Output = T>) -> Option<T> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
      Poll::Ready(done) => Some(done),
      Poll::Pending => None,
    }
  }

  #[test]
  fn the_app_allows_each_use() {
    let options = AgentOptions {
      on_use: Arc::new(|wanted| {
        if wanted.tool == Tool::Read && wanted.address == "https://fine.example/" {
          wanted.reply.allow();
        }
      }),
      ..Default::default()
    };
    assert_eq!(
      now(allowed(&options, Tool::Read, "https://fine.example/".into())),
      Some(Ok(()))
    );
    assert!(
      now(allowed(&options, Tool::Click, "https://fine.example/".into()))
        .unwrap()
        .is_err()
    );
    assert!(
      now(allowed(&options, Tool::Read, "https://other.example/".into()))
        .unwrap()
        .is_err()
    );
  }

  #[test]
  fn what_reads_sign_ins_is_not_given_unasked() {
    let given = AgentOptions::default().tools;
    for tool in [Tool::Script, Tool::Cookies, Tool::Storage, Tool::Cdp] {
      assert!(!given.contains(&tool), "{tool:?}");
    }
    assert!(given.contains(&Tool::Read) && given.contains(&Tool::Log));
  }

  #[test]
  fn the_rules_allow_a_tool_at_a_site() {
    let rules = Rules::from_json(r#"[{"sites":"https://fine.example","right":"agent:click","allowed":true}]"#).unwrap();
    let options = AgentOptions::by(&rules, |question| question.refuse(crate::Lasts::Once));
    assert_eq!(
      now(allowed(&options, Tool::Click, "https://fine.example/a".into())),
      Some(Ok(()))
    );
    assert!(
      now(allowed(&options, Tool::Type, "https://fine.example/a".into()))
        .unwrap()
        .is_err()
    );
    assert!(
      now(allowed(&options, Tool::Click, "https://other.example/".into()))
        .unwrap()
        .is_err()
    );
  }

  #[test]
  fn the_log_gives_no_query() {
    let entry = Entry {
      number: 3,
      time: std::time::SystemTime::now(),
      what: What::Request {
        method: "GET".into(),
        address: "https://a.example/in?token=SECRET#x".into(),
        kind: "Fetch".into(),
        took: std::time::Duration::from_millis(12),
        end: End::Failed("net::ERR_FAILED".into()),
      },
    };
    assert_eq!(
      line(&entry),
      "[3] GET https://a.example/in → failed, net::ERR_FAILED, 12 ms"
    );
  }
}
