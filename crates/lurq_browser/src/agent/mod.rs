//! The pages an agent works in, and the tools it has there. They are the app's own to run ([`Desk::call`]); with the
//! feature `mcp` an MCP server has them too ([`Desk::mcp_tools`]).

mod acts;
mod desk;
#[cfg(feature = "mcp")]
mod mcp;
mod outline;
mod reads;
mod signs;
mod tools;

use std::{sync::Arc, time::Duration};

pub use desk::Desk;
use serde_json::Value;
pub use tools::{Tool, ToolSpec};

use crate::{Question, Reply, Right, Rules, Settle, WebPage};

/// Reading, clicking and typing.
pub const SCOPE: &str = "browser";
/// What reads the person's sign-ins: cookies, storage, and scripts and the DevTools protocol, which reach both.
pub const FULL: &str = "browser_full";

/// What a tool answers with.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
  Json(Value),
  Picture { data: Vec<u8>, mime: &'static str },
}

/// A tool the agent is about to use, for the app to allow: once, for a while or never is the app's to remember.
pub struct Use {
  pub tool: Tool,
  /// Where the page is, or where it is sent.
  pub address: String,
  /// For a page to be opened, the one the agent was in last.
  pub page: Option<WebPage>,
  pub reply: Reply<()>,
}

/// An agent wants another page.
pub struct Opening {
  pub address: String,
  /// Whose agent it is: for the windows the new page opens to be put there too.
  pub desk: Desk,
  /// Given the page, made and shown as the app likes. The desk holds it until the agent closes it, which
  /// `WebPage::close_wanted` tells of, or until it is taken ([`Desk::take`]), as where a person closed its window.
  pub reply: Reply<WebPage>,
}

pub type OnOpening = Arc<dyn Fn(Opening) + Send + Sync>;

#[derive(Clone)]
pub struct AgentOptions {
  /// A tool is named `<prefix>_<name>`.
  pub prefix: String,
  pub tools: Vec<Tool>,
  /// Asked before each use. The agent waits for the answer.
  pub on_use: Arc<dyn Fn(Use) + Send + Sync>,
  /// Without it an agent opens no page, and has no tool to.
  pub opens: Option<OnOpening>,
  /// When an act is over.
  pub settle: Settle,
  /// A person is in a page for so long after they last pressed or typed there.
  pub rest: Duration,
  /// An act waits no longer for a person who is in the page, and is then refused.
  pub patience: Duration,
  /// The characters of a page read at once; the rest is read by its parts.
  pub longest: usize,
}

impl AgentOptions {
  /// The rules say what the agent may use at a site (`Right::Agent` of the tool's name), and `ask` what they do not:
  /// `WebPage::ask` has the person decide over the page.
  pub fn by(rules: &Rules, ask: impl Fn(Question, Option<WebPage>) + Send + Sync + 'static) -> Self {
    let rules = rules.clone();
    Self {
      on_use: Arc::new(move |wanted| {
        let right = Right::Agent(wanted.tool.name().to_owned());
        if let Some(question) = rules.settle(&wanted.address, right, wanted.reply) {
          ask(question, wanted.page);
        }
      }),
      ..Default::default()
    }
  }
}

/// Every tool but those of [`FULL`], with nothing asked and no page opened.
impl Default for AgentOptions {
  fn default() -> Self {
    Self {
      prefix: "page".into(),
      tools: Tool::ALL.into_iter().filter(|tool| tool.scope() == SCOPE).collect(),
      on_use: Arc::new(|wanted| wanted.reply.allow()),
      opens: None,
      settle: Settle::default(),
      rest: Duration::from_secs(2),
      patience: Duration::from_secs(30),
      longest: 30_000,
    }
  }
}
