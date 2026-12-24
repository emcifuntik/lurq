//! The web pages of the Web View page: a browser of the gallery's own (`lurq_browser`), started by the first of them
//! that is shown in a window, and ended with the page of the gallery that holds it. A tree with no window, as a test's,
//! starts none.

use std::{
  sync::{Arc, OnceLock},
  time::Duration,
};

use lurq::{
  app::{
    component::Component,
    ctx::{Ctx, FutureAction},
    events::MouseEvent,
    theme::{BorderSize, PaletteColor, RadiusSize},
  },
  components::{Column, Row},
  core::Signal,
  layout::{Alignment, layout_kind::Justify},
  node::{Element, border::Border},
  ui::{Button, ButtonVariant, icons},
};
use lurq_browser::{
  Browser, EngineOptions, Life, PageOptions, Request, Revive, Unseen, WebPage, WebView,
  agent::{AgentOptions, Answer, Desk},
};
use serde_json::{Value, json};

use crate::kit::{FILL, mono, quiet};

/// A shop with a field, a list, a date and a dialog in it. It asks nothing of the network.
const SHOP: &str = "<!doctype html><meta charset=utf-8><title>Hats</title><style>
  :root { color-scheme: light }
  body { font: 15px system-ui; margin: 0; padding: 24px; background: #f6f7f9; color: #1b1f27 }
  form { display: grid; gap: 12px; max-width: 320px }
  label { display: grid; gap: 4px }
  input, select, button { font: inherit; padding: 6px 8px; box-sizing: border-box; width: 100% }
</style><h2>Hats, made by hand</h2><form onsubmit=\"
    said.textContent = confirm(`Buy a ${size.value} ${hat.value || 'hat'}?`) ? 'Bought.' : 'Maybe later.'; return false\">
  <label>Which hat <input id=hat placeholder='A felt hat'></label>
  <label>Size <select id=size><option>small<option>medium<option>large</select></label>
  <label>When <input id=day type=date></label>
  <button>Buy</button></form><p id=said role=status></p>";

/// Which of the page's scenes a web page is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scene {
  Play,
  Agent,
  Life,
}

/// The browser of a page of the gallery and the web pages in it. Its clones are the same.
#[derive(Clone, Default)]
pub struct Web(Arc<Kept>);

#[derive(Default)]
struct Kept {
  browser: OnceLock<Option<Browser>>,
  pages: [OnceLock<WebPage>; 3],
}

impl PartialEq for Web {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.0, &other.0)
  }
}

impl Web {
  /// The page of a scene, opened by whoever asks first. `None` with no window, and where no browser starts.
  pub fn page(&self, ctx: &Ctx, scene: Scene, record: &Record) -> Option<WebPage> {
    ctx.window().raw_window_handle()?;
    let start = || {
      let folder = crate::cache_folder().join("web");
      Browser::start(EngineOptions {
        folder,
        ..Default::default()
      })
    };
    let browser = self.0.browser.get_or_init(|| start().ok()).as_ref()?;
    let record = record.0.clone();
    let page = self.0.pages[scene as usize].get_or_init(|| {
      let options = PageOptions {
        on_request: Arc::new(move |request| {
          record(asked(&request).to_owned());
          Some(request)
        }),
        // Of the scene that shows what becomes of a page: it is brought back by hand, and soon sleeps unseen.
        revive: if scene == Scene::Life {
          Revive::NEVER
        } else {
          Revive::default()
        },
        unseen: match scene {
          Scene::Life => Unseen::Asleep {
            after: Duration::from_secs(1),
          },
          _ => Unseen::default(),
        },
        ..Default::default()
      };
      browser.open(&shop(), options)
    });
    Some(page.clone())
  }

  /// The one that is open, for what is beside it.
  pub fn opened(&self, scene: Scene) -> Option<&WebPage> {
    self.0.pages[scene as usize].get()
  }

  /// The shop, or a page of the network.
  pub fn go(&self, scene: Scene, address: &str) {
    if let Some(page) = self.opened(scene) {
      page.go(if address.is_empty() { shop() } else { address.to_owned() }.as_str());
    }
  }
}

fn shop() -> String {
  let mut address = String::from("data:text/html;charset=utf-8,");
  for byte in SHOP.bytes() {
    match byte {
      b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => address.push(byte.into()),
      _ => address += &format!("%{byte:02X}"),
    }
  }
  address
}

/// What a page wanted, for the playground's Events tab.
fn asked(request: &Request) -> &'static str {
  match request {
    Request::Navigate { .. } => "Request::Navigate",
    Request::Window { .. } => "Request::Window",
    Request::Dialog { .. } => "Request::Dialog",
    Request::List { .. } => "Request::List",
    Request::Suggestions { .. } => "Request::Suggestions",
    Request::Picker { .. } => "Request::Picker",
    Request::Menu { .. } => "Request::Menu",
    Request::Permission { .. } => "Request::Permission",
    _ => "Request",
  }
}

/// Told what a page wants.
#[derive(Clone)]
pub struct Record(pub Arc<dyn Fn(String) + Send + Sync>);

#[derive(Clone, lurq::DevtoolsInspectable)]
pub struct PageProps {
  #[devtools_ignore]
  pub web: Web,
  #[devtools_ignore]
  pub scene: Scene,
  pub captures_keys: bool,
  pub shows_agent: bool,
  #[devtools_ignore]
  pub record: Record,
}

impl PartialEq for PageProps {
  /// What records is one for as long as the page is.
  fn eq(&self, other: &Self) -> bool {
    self.web == other.web
      && self.scene == other.scene
      && (self.captures_keys, self.shows_agent) == (other.captures_keys, other.shows_agent)
  }
}

/// A web page in a view, or a line where there is no window to show one in.
pub struct LivePage;

impl Component for LivePage {
  type Props = PageProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let props = ctx.props::<PageProps>().clone();
    match props.web.page(ctx, props.scene, &props.record) {
      Some(page) => WebView::new(&page)
        .captures_keys(props.captures_keys)
        .shows_agent(props.shows_agent)
        .into(),
      None => line("No browser is started here."),
    }
  }
}

fn line(content: &str) -> Element {
  Column::new()
    .size(FILL, FILL)
    .padding(16.0)
    .align_items(Alignment::Center)
    .justify(Justify::Center)
    .child(quiet(content, 12.0))
    .into()
}

/// The room a web page of a section is shown in.
fn room(shown: impl Into<Element>) -> Element {
  Column::new()
    .width(FILL)
    .height(380.0)
    .clip()
    .rounded(RadiusSize::Md)
    .border(Border::inside(BorderSize::Sm, PaletteColor::Border))
    .child(shown)
    .into()
}

fn press(label: &str, icon: &str, does: impl Fn() + Send + Sync + 'static) -> Button {
  Button::new(label)
    .icon(icon)
    .variant(ButtonVariant::Outline)
    .on_click(move |_: MouseEvent| does())
}

fn bar(left: impl Into<Element>, said: &str) -> Element {
  Row::new()
    .width(FILL)
    .spacing(12.0)
    .wrap()
    .align_items(Alignment::Center)
    .child(left)
    .child(mono(said, 12.0))
    .into()
}

fn props_of(web: &Web, scene: Scene) -> PageProps {
  PageProps {
    web: web.clone(),
    scene,
    captures_keys: false,
    shows_agent: true,
    record: Record(Arc::new(|_| {})),
  }
}

#[derive(Clone, PartialEq, lurq::DevtoolsInspectable)]
pub struct SceneProps {
  #[devtools_ignore]
  pub web: Web,
}

/// An agent at a desk with one page, which goes through a few steps when it is told to. What a model would choose to do
/// is written here.
pub struct AgentScene {
  is_open: Signal<bool>,
  said: Signal<String>,
}

impl Component for AgentScene {
  type Props = SceneProps;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      is_open: ctx.signal(false),
      said: ctx.signal(String::from("desk.call(name, args)")),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let web = ctx.props::<SceneProps>().web.clone();
    let said = self.said.clone();
    let work: FutureAction<Web, (), String> = ctx.future_action(move |web: Web| {
      let said = said.clone();
      async move {
        let page = web.opened(Scene::Agent).ok_or("no page is open")?.clone();
        let done = agent(&page, &said).await;
        if let Err(why) = &done {
          said.set(why.clone());
        }
        done
      }
    });
    if !self.is_open.get() {
      let opens = self.is_open.clone();
      let open = press("Open the page", icons::PLAY, move || opens.set(true));
      return room(centered(open));
    }
    let props = props_of(&web, Scene::Agent);
    let button = press("Let an agent buy a hat", icons::SPARKLES, move || work.run(web.clone()));
    Column::new()
      .width(FILL)
      .spacing(12.0)
      .child(bar(button, &self.said.get()))
      .child(room(ctx.mount::<LivePage>(props)))
      .into()
  }
}

fn centered(shown: impl Into<Element>) -> Element {
  Column::new()
    .size(FILL, FILL)
    .align_items(Alignment::Center)
    .justify(Justify::Center)
    .child(shown)
    .into()
}

async fn agent(page: &WebPage, said: &Signal<String>) -> Result<(), String> {
  let desk = Desk::new(AgentOptions::default());
  desk.put(page);
  let call = async |tool: &str, args: Value| {
    said.set(format!("desk.call(\"page_{tool}\", {args})"));
    match desk.call(&format!("page_{tool}"), args).await? {
      Answer::Json(said) => Ok::<_, String>(said),
      Answer::Picture { .. } => Ok(Value::Null),
    }
  };
  let read = call("read", json!({})).await?;
  // The numbers in brackets are the page's things; a line with none is text.
  let node = |name: &str| {
    let text = read["text"].as_str().unwrap_or_default();
    let things = text
      .lines()
      .filter_map(|line| line.trim_start().strip_prefix('[')?.split_once(']'));
    let mut found = things.filter(|(_, line)| line.contains(&format!("\"{name}\"")));
    let number = found.next().and_then(|(number, _)| number.parse::<u64>().ok());
    number.ok_or_else(|| format!("{name} is not on the page"))
  };
  call("type", json!({ "node": node("Which hat")?, "text": "straw hat" })).await?;
  call("choose", json!({ "node": node("Size")?, "option": "large" })).await?;
  call("type", json!({ "node": node("When")?, "text": "2027-06-01" })).await?;
  let asked = call("click", json!({ "node": node("Buy")? })).await?;
  let question = asked["waits_for"]["text"].as_str().unwrap_or_default().to_owned();
  call("answer", json!({ "accept": true })).await?;
  said.set(format!("It was asked: {question}"));
  Ok(())
}

/// What becomes of a page: it crashes, hangs, and sleeps while nobody sees it.
pub struct LifeScene {
  is_open: Signal<bool>,
  is_shown: Signal<bool>,
}

impl Component for LifeScene {
  type Props = SceneProps;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      is_open: ctx.signal(false),
      is_shown: ctx.signal(true),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let web = ctx.props::<SceneProps>().web.clone();
    if !self.is_open.get() {
      let opens = self.is_open.clone();
      let open = press("Open the page", icons::PLAY, move || opens.set(true));
      return room(centered(open));
    }
    // Opened before the line that says how it is.
    let props = props_of(&web, Scene::Life);
    let _ = web.page(ctx, Scene::Life, &props.record);
    let shown = self.is_shown.get();
    let on_page = |does: fn(&WebPage)| {
      let web = web.clone();
      move || {
        if let Some(page) = web.opened(Scene::Life) {
          does(page);
        }
      }
    };
    let crash = on_page(|page| drop(page.cdp("Page.crash", json!({}))));
    let shows = self.is_shown.clone();
    let toggle = move || shows.set(!shows.get_untracked());
    let buttons = Row::new()
      .spacing(8.0)
      .wrap()
      .child(press("Crash it", icons::BOLT, crash))
      .child(press(if shown { "Hide it" } else { "Show it" }, icons::EYE, toggle));
    let page = shown.then(|| ctx.mount::<LivePage>(props));
    Column::new()
      .width(FILL)
      .spacing(12.0)
      .child(
        Row::new()
          .width(FILL)
          .spacing(12.0)
          .wrap()
          .align_items(Alignment::Center)
          .child(buttons)
          .child(ctx.mount_keyed::<LifeLine>("life", ctx.props::<SceneProps>().clone())),
      )
      .child(room(
        page.unwrap_or_else(|| line("Nobody sees the page. It sleeps after a second.")),
      ))
      .into()
  }
}

/// How the page is, a component of its own: it renders as that changes.
struct LifeLine;

impl Component for LifeLine {
  type Props = SceneProps;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let web = ctx.props::<SceneProps>().web.clone();
    let life = web.opened(Scene::Life).map(|page| page.life().get());
    let said = match life {
      Some(Life::Crashed(crash)) => format!("Life::Crashed({:?})", crash.why),
      Some(life) => format!("Life::{life:?}"),
      None => "Life".to_owned(),
    };
    mono(&said, 12.0)
  }
}
