use std::{
  collections::BTreeMap,
  future::poll_fn,
  pin::pin,
  sync::{Arc, Mutex, Weak},
  task::Poll,
  time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{AgentOptions, Answer, Opening, Tool, ToolSpec, Use, acts, reads, signs};
use crate::{Opened, Pending, Reply, Settled, WebPage, tell};

const TICK: Duration = Duration::from_millis(100);

/// The pages an agent works in, by numbers it is told. Its clones are the same desk.
#[derive(Clone)]
pub struct Desk(Arc<Inner>);

struct Inner {
  options: AgentOptions,
  pages: Mutex<Pages>,
}

#[derive(Default)]
struct Pages {
  last: u64,
  /// The one the agent was in last.
  at: u64,
  all: BTreeMap<u64, Held>,
}

enum Held {
  /// The app's page, which ends as it would without the desk.
  Apps(Weak<Opened>),
  /// One the agent opened, held until it closes it.
  Agents(WebPage),
}

impl Held {
  fn page(&self) -> Option<WebPage> {
    match self {
      Self::Apps(page) => page.upgrade().map(WebPage),
      Self::Agents(page) => Some(page.clone()),
    }
  }
}

impl Inner {
  fn answers(&self) -> bool {
    self.options.tools.contains(&Tool::Answer)
  }

  fn leave(&self, page: &WebPage) {
    if self.answers() {
      page.0.over.leaves_a_desk(page.0.sink.is_in_a_view());
    }
    page.give_back();
  }
}

impl Drop for Inner {
  fn drop(&mut self) {
    let pages = std::mem::take(&mut self.pages.get_mut().unwrap().all);
    for page in pages.values().filter_map(Held::page) {
      self.leave(&page);
    }
  }
}

impl Desk {
  pub fn new(options: AgentOptions) -> Self {
    Self(Arc::new(Inner {
      options,
      pages: Mutex::default(),
    }))
  }

  /// Lets the agent work in a page of the app's, which goes on being the app's: the desk does not keep it open. Says
  /// its number.
  pub fn put(&self, page: &WebPage) -> u64 {
    match self.number_of(page) {
      Some(number) => number,
      None => self.add(page, Held::Apps(Arc::downgrade(&page.0))),
    }
  }

  /// The agent works in it no more.
  pub fn take(&self, page: &WebPage) {
    if let Some(number) = self.number_of(page) {
      self.0.pages.lock().unwrap().all.remove(&number);
      self.0.leave(page);
    }
  }

  /// With their numbers.
  pub fn pages(&self) -> Vec<(u64, WebPage)> {
    let mut pages = self.0.pages.lock().unwrap();
    pages.all.retain(|_, held| held.page().is_some());
    let shown = pages.all.iter();
    shown
      .filter_map(|(number, held)| Some((*number, held.page()?)))
      .collect()
  }

  pub fn number_of(&self, page: &WebPage) -> Option<u64> {
    let is = |(number, of): (u64, WebPage)| (of == *page).then_some(number);
    self.pages().into_iter().find_map(is)
  }

  fn add(&self, page: &WebPage, held: Held) -> u64 {
    if self.0.answers() {
      page.0.over.is_at_a_desk();
    }
    let mut pages = self.0.pages.lock().unwrap();
    pages.last += 1;
    let number = pages.last;
    pages.all.insert(number, held);
    number
  }

  fn last(&self) -> u64 {
    self.0.pages.lock().unwrap().last
  }

  /// What the agent is told of.
  pub fn tools(&self) -> Vec<ToolSpec> {
    let options = &self.0.options;
    let has = |tool: &&Tool| options.opens.is_some() || !matches!(tool, Tool::Open | Tool::Close);
    let tools = options.tools.iter().filter(has);
    tools.map(|tool| tool.spec(&options.prefix)).collect()
  }

  /// Runs a tool by the name it has in [`tools`](Self::tools). What went wrong is said in words for the agent.
  pub async fn call(&self, name: &str, args: Value) -> Result<Answer, String> {
    let tool = self.tools().into_iter().find(|spec| spec.name == name);
    let tool = tool.ok_or_else(|| format!("there is no tool {name}"))?.tool;
    match tool {
      Tool::Pages => Ok(Answer::Json(self.list())),
      Tool::Open => self.open(&args).await,
      _ => {
        let (number, page) = self.page_of(&args)?;
        self.0.pages.lock().unwrap().at = number;
        let address = match (tool, args["address"].as_str()) {
          (Tool::Go, Some(address)) if !["back", "forward", "reload"].contains(&address) => address.to_owned(),
          _ => page.address().get_untracked(),
        };
        self.allowed(tool, address, Some(page.clone())).await?;
        match tool {
          Tool::Close => self.close(number),
          tool if tool.is_act() => self.act(tool, number, page, args).await,
          tool => self.read(tool, &page, &args).await,
        }
      }
    }
  }

  fn list(&self) -> Value {
    json!({ "pages": self.pages().into_iter().map(line).collect::<Vec<_>>() })
  }

  fn page_of(&self, args: &Value) -> Result<(u64, WebPage), String> {
    let mut pages = self.pages();
    let wanted = args["page"].as_u64();
    if let Some(wanted) = wanted {
      let found = pages.iter().position(|(number, _)| *number == wanted);
      return match found {
        Some(at) => Ok(pages.swap_remove(at)),
        None => Err(format!("there is no page {wanted}: {}", self.list())),
      };
    }
    match pages.len() {
      0 => Err("no page is open".into()),
      1 => Ok(pages.remove(0)),
      _ => Err(format!("say which `page`: {}", self.list())),
    }
  }

  async fn allowed(&self, tool: Tool, address: String, page: Option<WebPage>) -> Result<(), String> {
    let (reply, answer) = Reply::later();
    (self.0.options.on_use)(Use {
      tool,
      address,
      page,
      reply,
    });
    match answer.await {
      Ok(Some(())) => Ok(()),
      _ => Err("the app did not allow this".to_owned()),
    }
  }

  async fn open(&self, args: &Value) -> Result<Answer, String> {
    let address = args["address"].as_str().ok_or("`address` is needed")?.to_owned();
    let mut pages = self.pages();
    let at = self.0.pages.lock().unwrap().at;
    let at = pages.iter().position(|(number, _)| *number == at);
    let from = at.map(|at| pages.swap_remove(at).1);
    self.allowed(Tool::Open, address.clone(), from).await?;
    let opens = self.0.options.opens.as_ref().ok_or("no page may be opened")?;
    let (reply, page) = Reply::later();
    let desk = self.clone();
    opens(Opening { address, desk, reply });
    let Ok(Some(page)) = page.await else {
      return Err("the app opened no page".into());
    };
    let number = self.put(&page);
    let held = Held::Agents(page.clone());
    self.0.pages.lock().unwrap().all.insert(number, held);
    page.agent_is_in(true);
    let settled = page.watch().settled(self.0.options.settle).await;
    Ok(Answer::Json(self.came_of(number, &page, settled, None)?))
  }

  fn close(&self, number: u64) -> Result<Answer, String> {
    let mut pages = self.0.pages.lock().unwrap();
    match pages.all.remove(&number) {
      Some(Held::Agents(page)) => {
        drop(pages);
        self.0.leave(&page);
        tell(page.close_wanted(), true);
        Ok(Answer::Json(json!({ "closed": number })))
      }
      Some(held) => {
        pages.all.insert(number, held);
        Err("the page is the app's, and not yours to close".into())
      }
      None => Err(format!("there is no page {number}")),
    }
  }

  async fn read(&self, tool: Tool, page: &WebPage, args: &Value) -> Result<Answer, String> {
    let longest = self.0.options.longest;
    page.agent_is_in(false);
    if matches!(tool, Tool::Read | Tool::Look | Tool::Wait) && page.stands_still().await == Ok(true) {
      return Ok(Answer::Json(json!({ "waits_for": waits_for(page) })));
    }
    let said = match tool {
      Tool::Look => return reads::look(page, args).await,
      Tool::Read => reads::read(page, args, longest).await,
      Tool::Log => reads::log(page, args),
      Tool::Frames => reads::frames(page),
      Tool::Wait => reads::wait(page, args, self.0.options.settle).await,
      Tool::Ask => acts::ask_person(page, args).await,
      Tool::Cookies => signs::cookies(page, args).await,
      Tool::Storage => signs::storage(page, args).await,
      _ => Err("not a tool of a page".into()),
    };
    said.map(Answer::Json)
  }

  /// What it does is done once no person is in the page, and answered once the page settled.
  async fn act(&self, tool: Tool, number: u64, page: WebPage, args: Value) -> Result<Answer, String> {
    let options = &self.0.options;
    // A dialog holds the page, whoever is in it.
    if tool != Tool::Answer {
      self.wait_for_the_person(&page).await?;
    }
    let was_persons = page.0.hands.was_persons();
    page.agent_is_in(true);
    let (mark, last, watched) = (page.journal().mark(), self.last(), page.watch());
    // Where a dialog comes of a press, the press is over only once it is answered.
    let held = stands_still(&page, options.settle.limit);
    let done = first(acts::does(tool, &page, &args), held).await.transpose()?;
    let settled = watched.settled(options.settle).await;
    let mut said = self.came_of(number, &page, settled, done)?;
    let opened: Vec<_> = self.pages().into_iter().filter(|(number, _)| *number > last).collect();
    if !opened.is_empty() {
      said["opened"] = opened.into_iter().map(line).collect();
    }
    if was_persons {
      said["person_was_here"] = json!(true);
    }
    if options.tools.contains(&Tool::Log) && page.journal().options().is_on() {
      said["log_since"] = json!(mark);
    }
    page.agent_is_in(true);
    Ok(Answer::Json(said))
  }

  async fn wait_for_the_person(&self, page: &WebPage) -> Result<(), String> {
    let options = &self.0.options;
    let from = Instant::now();
    while page.0.hands.is_persons(options.rest) {
      if from.elapsed() >= options.patience {
        return Err("a person is working in this page. Go on in another, or try again later".into());
      }
      page.after(TICK).await.map_err(|error| error.to_string())?;
    }
    Ok(())
  }

  /// Where the page is after an act, and what it waits for.
  fn came_of(
    &self,
    number: u64,
    page: &WebPage,
    settled: Result<Settled, crate::Error>,
    done: Option<Value>,
  ) -> Result<Value, String> {
    let mut said = line((number, page.clone()));
    match settled.map_err(|error| error.to_string())? {
      Settled::Busy => said["still_busy"] = json!(true),
      Settled::Waits => said["waits_for"] = waits_for(page),
      // What a site wants to be allowed holds nothing of the page.
      Settled::Quiet => {
        if let Some(asked) = page.0.over.dialog() {
          said["waits_for"] = asked;
        }
      }
    }
    if let Some(value) = done.filter(|done| !done.is_null()) {
      said["value"] = value;
    }
    Ok(said)
  }
}

fn line((number, page): (u64, WebPage)) -> Value {
  json!({ "page": number, "address": page.address().get_untracked(), "title": page.title().get_untracked() })
}

fn waits_for(page: &WebPage) -> Value {
  page.0.over.dialog().unwrap_or_else(|| json!("the person"))
}

/// Once a page waits to be answered, or does not answer in time itself.
async fn stands_still(page: &WebPage, limit: Duration) {
  let from = Instant::now();
  while from.elapsed() < limit && page.after(TICK).await.is_ok() {
    if page.stands_still().await == Ok(true) {
      return;
    }
  }
}

/// What the work came to, or nothing where `end` came first.
pub(super) async fn first<T>(work: impl Future<Output = T>, end: impl Future) -> Option<T> {
  let (mut work, mut end) = (pin!(work), pin!(end));
  poll_fn(|context| match work.as_mut().poll(context) {
    Poll::Ready(done) => Poll::Ready(Some(done)),
    Poll::Pending => end.as_mut().poll(context).map(|_| None),
  })
  .await
}

impl WebPage {
  pub(super) fn after(&self, delay: Duration) -> Pending<()> {
    self.0.page.after(delay)
  }

  pub(super) fn stands_still(&self) -> Pending<bool> {
    self.0.page.stands_still()
  }
}
