//! The page of `lurq_browser`'s `WebView`: a page of the web in lurq's layout, by the browser engine Windows has. The
//! demo had no page of it. The web pages shown are in `crate::web_pages`, on Windows; elsewhere the crate is empty, and
//! the page says so.

use std::sync::Arc;

use lurq::{
  app::{component::Component, ctx::Ctx},
  components::Column,
  core::Signal,
  layout::text_style::FontWeight,
  node::Element,
};

use super::kit::named;
use crate::{
  doc::{Frame, Header, Section},
  kit::{FILL, props_table, text},
  playground::{Playground, Shown, Spec, divider, flag, prop},
};

const SIZES: [(&str, usize); 3] = [("480 × 300", 0), ("640 × 360", 1), ("FILL × 380", 2)];
/// The page of the gallery's own, and one of the network.
const ADDRESSES: [(&str, &str); 2] = [("A shop of the gallery's", ""), ("example.com", "https://example.com")];

pub struct WebViewPage {
  frame: Frame,
  playground: Playground,
  /// An index into [`SIZES`].
  size: Signal<usize>,
  address: Signal<&'static str>,
  captures_keys: Signal<bool>,
  shows_agent: Signal<bool>,
  #[cfg(windows)]
  web: crate::web_pages::Web,
}

/// The web page of the playground as its props are.
#[derive(Clone)]
struct Stage {
  size: usize,
  #[cfg(windows)]
  props: crate::web_pages::PageProps,
}

impl Stage {
  fn build(&self, ctx: &mut Ctx) -> Element {
    #[cfg(windows)]
    let shown: Element = ctx.mount::<crate::web_pages::LivePage>(self.props.clone());
    #[cfg(not(windows))]
    let shown: Element = {
      let _ = ctx;
      nowhere()
    };
    let (width, height) = match self.size {
      0 => (Some(480.0), 300.0),
      1 => (Some(640.0), 360.0),
      _ => (None, 380.0),
    };
    let frame = Column::new().height(height).max_width(FILL).child(shown);
    match width {
      Some(width) => frame.width(width).into(),
      None => frame.width(FILL).into(),
    }
  }
}

#[cfg(not(windows))]
fn nowhere() -> Element {
  use lurq::layout::{Alignment, layout_kind::Justify};
  Column::new()
    .size(FILL, FILL)
    .padding(16.0)
    .align_items(Alignment::Center)
    .justify(Justify::Center)
    .child(crate::kit::quiet(
      "lurq_browser is for Windows: there is no web page here yet.",
      12.0,
    ))
    .into()
}

impl WebViewPage {
  fn play(&self, ctx: &mut Ctx) -> Element {
    let (size, address) = (self.size.get(), self.address.get());
    let (captures_keys, shows_agent) = (self.captures_keys.get(), self.shows_agent.get());
    let stage = Stage {
      size,
      #[cfg(windows)]
      props: crate::web_pages::PageProps {
        web: self.web.clone(),
        scene: crate::web_pages::Scene::Play,
        captures_keys,
        shows_agent,
        record: crate::web_pages::Record(Arc::new(self.playground.recorder())),
      },
    };
    let detached = stage.clone();
    self.playground.window_shows(move |ctx| detached.build(ctx));
    let shown_address = if address.is_empty() {
      "data:text/html,.."
    } else {
      address
    };
    let mut code = vec![
      "let browser = Browser::start(EngineOptions { folder, ..Default::default() })?;".to_owned(),
      format!("let page = browser.open({shown_address:?}, PageOptions {{"),
      "    on_request: Arc::new(|request| Some(request)),".to_owned(),
      "    ..Default::default()".to_owned(),
      "});".to_owned(),
      "// in a render:".to_owned(),
      "WebView::new(&page)".to_owned(),
    ];
    if !captures_keys {
      code.push("    .captures_keys(false)".to_owned());
    }
    if !shows_agent {
      code.push("    .shows_agent(false)".to_owned());
    }
    let go = {
      #[cfg(windows)]
      let web = self.web.clone();
      let to = self.address.clone();
      move |address: &'static str| {
        to.set(address);
        #[cfg(windows)]
        web.go(crate::web_pages::Scene::Play, address);
      }
    };
    let reset = {
      let (size, captures_keys, shows_agent) =
        (self.size.clone(), self.captures_keys.clone(), self.shows_agent.clone());
      let go = go.clone();
      Arc::new(move || {
        size.set(0);
        captures_keys.set(true);
        shows_agent.set(true);
        go("");
      })
    };
    let set_size = self.size.clone();
    let controls = vec![
      prop(
        "browser.open",
        "&str",
        self.playground.select(0, &ADDRESSES, &address, go),
      ),
      prop(
        "the view's room",
        "a box",
        self
          .playground
          .select(1, &SIZES, &size, move |value| set_size.set(value)),
      ),
      divider(),
      flag("captures_keys", &self.captures_keys),
      flag("shows_agent", &self.shows_agent),
    ];
    self.playground.card(
      ctx,
      Spec {
        title: "WebView",
        make: Arc::new(|| Column::new().into()),
        shown: Shown::built(move |ctx| stage.build(ctx)),
        fill: size == 2,
        forceable: false,
        facts: String::new(),
        event: "on_request",
        code,
        tree: vec![
          format!("row   {}", self.playground.measured()),
          "├─ row   the page: its picture, the pointer, the keys".to_owned(),
          "└─ what is over it   a menu, a list, a picker, a dialog, an agent at work".to_owned(),
        ],
        controls,
        changed: [size != 0, !address.is_empty(), !captures_keys, !shows_agent]
          .into_iter()
          .filter(|changed| *changed)
          .count(),
        reset,
      },
    )
  }
}

/// What a web page opens, and what of lurq's draws it.
fn opened() -> Column {
  let line = |name: &str, what: &str| named(name, text(what, 13.0, FontWeight::Normal).width(FILL));
  Column::new()
    .width(FILL)
    .spacing(12.0)
    .child(line(
      "Request::List",
      "The options of a <select>: a Listbox beside the field. Suggestions of a <datalist> are the same.",
    ))
    .child(line(
      "Request::Picker",
      "A date, a month, a week, a time or a color: the Calendar, the time's columns, the Color Picker.",
    ))
    .child(line(
      "Request::Dialog",
      "alert, confirm, prompt, and a page that asks whether to be left: a Dialog over the page and not over the app.",
    ))
    .child(line(
      "Request::Menu",
      "The menu of the right button, with the browser's commands and the app's own.",
    ))
    .child(line(
      "Request::Permission",
      "The camera, the place, notifications: asked over the page, and remembered by Rules for once, for this run, or \
       always.",
    ))
    .child(line(
      "Request::Window",
      "A window of the page's is a page the app shows where it wants. Nobody shows it: it is refused.",
    ))
}

impl Component for WebViewPage {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      frame: Frame::new(ctx),
      playground: Playground::new(ctx, 2),
      size: ctx.signal(0),
      address: ctx.signal(""),
      captures_keys: ctx.signal(true),
      shows_agent: ctx.signal(true),
      #[cfg(windows)]
      web: Default::default(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let rows = [
      (
        "Browser::start",
        "EngineOptions",
        "",
        "The browser of the app, one for all its pages: the folder it keeps its files in, its language, how many pages \
         nobody sees may be awake.",
      ),
      (
        "browser.open",
        "&str, PageOptions",
        "",
        "A page at an address. It needs no view: it loads, and can be asked and driven, with none.",
      ),
      (
        "WebView::new",
        "&WebPage",
        "",
        "Shows a page in the room it is given. A page shown in another view, of another window too, goes there with \
         nothing loaded again.",
      ),
      (
        "captures_keys",
        "bool",
        "true",
        "Whether a page that has the focus takes every key of the window, the app's shortcuts too.",
      ),
      (
        "shows_agent",
        "bool",
        "true",
        "Whether it is said over the page that an agent works there, with the button to take it over.",
      ),
      (
        "address, title, loading, life",
        "&Signal<_>",
        "",
        "Of a WebPage: what a bar of the app's shows. A component that reads one renders when it changes.",
      ),
      (
        "go, back, forward, reload, stop",
        "",
        "",
        "Of a WebPage. reload brings back one that crashed, stop ends a script that never does.",
      ),
      (
        "eval, cdp",
        "Pending<Value>",
        "",
        "Runs a script, or any method of the Chrome DevTools Protocol. A Pending is a future, or is waited for.",
      ),
      (
        "PageOptions::profile",
        "Profile",
        "temporary",
        "Whose cookies and storage the page has: kept by a name, or gone when the browser ends.",
      ),
      (
        "PageOptions::on_request",
        "Fn(Request) -> Option<Request>",
        "gives it back",
        "What the page wants, for the app to answer. What it gives back lurq draws over the page.",
      ),
      (
        "PageOptions::journal",
        "JournalOptions",
        "nothing",
        "What is written down of the page: its console, its errors, its requests.",
      ),
      (
        "PageOptions::unseen, revive",
        "Unseen, Revive",
        "Hidden, 2 a minute",
        "What becomes of a page nobody sees, and how often one that crashed is loaded again by itself.",
      ),
      (
        "browser.data",
        "&Profile",
        "",
        "Cookies and storage of a profile, with no page open: read, changed, cleared, saved and given to another.",
      ),
      (
        "agent::Desk",
        "AgentOptions",
        "",
        "The pages an agent works in and its tools there: called by the app's own loop, or served over MCP.",
      ),
    ];
    let playground = self.play(ctx);
    #[cfg(windows)]
    let (agent, life): (Element, Element) = {
      use crate::web_pages::{AgentScene, LifeScene, SceneProps};
      let props = SceneProps { web: self.web.clone() };
      (ctx.mount::<AgentScene>(props.clone()), ctx.mount::<LifeScene>(props))
    };
    #[cfg(not(windows))]
    let (agent, life) = (nowhere(), nowhere());
    self.frame.page(
      ctx,
      Header {
        breadcrumb: &["Engine", "Web View"],
        title: "Web View",
        description: "A page of the web in lurq's layout, by the browser engine Windows has. lurq draws it from the \
                      texture Windows drew it into, so it is under what is over it as any element is, and what it \
                      opens is lurq's: menus, lists, pickers, dialogs. In a crate of its own, lurq_browser.",
        import: Some("use lurq_browser::{Browser, EngineOptions, PageOptions, WebView};"),
        status: Some("Preview"),
        since: None,
        source: file!(),
      },
      vec![
        Section::new(
          "Playground",
          "A page in a view. Fill the form in: the list of sizes, the calendar and the question are components of \
           lurq in the theme of the gallery, and the Events tab says what the page wanted.",
          playground,
        ),
        Section::new(
          "What a page opens",
          "A browser opens windows of its own for much of this. Here each is a request, which the app may answer \
           itself; what it gives back is drawn over the page, in the app's theme and language.",
          self.frame.demo(
            0,
            opened(),
            "on_request: Arc::new(|request| Some(request))",
            &[
              "PageOptions {",
              "    on_request: Arc::new(move |request| match request {",
              "        Request::Window { reply, .. } => {",
              "            let page = browser.blank(PageOptions::default());",
              "            reply.give((&page).into());",
              "            show(page);",
              "            None",
              "        }",
              "        other => Some(other),",
              "    }),",
              "    ..Default::default()",
              "}",
            ],
          ),
        ),
        Section::new(
          "An agent in it",
          "An agent reads a page and works in it by its tools, and each act is answered once the page settled. While \
           it works the page says so; press in the page, or Take over, and it waits. The steps here are written in \
           the gallery, where a model would choose them.",
          self.frame.demo(
            1,
            agent,
            "Desk::new(AgentOptions::default())",
            &[
              "let desk = Desk::new(AgentOptions::default());",
              "desk.put(&page);",
              "// The tools, for a model: desk.tools(). What it calls:",
              "let read = desk.call(\"page_read\", json!({})).await?;",
              "desk.call(\"page_type\", json!({ \"node\": 12, \"text\": \"straw hat\" })).await?;",
              "let asked = desk.call(\"page_click\", json!({ \"node\": 31 })).await?;",
              "// asked[\"waits_for\"] is the page's question:",
              "desk.call(\"page_answer\", json!({ \"accept\": true })).await?;",
            ],
          ),
        ),
        Section::new(
          "What becomes of a page",
          "The app holds one WebPage through it all, and life says how it is. One that crashed is loaded again by \
           itself, twice a minute at most; here it waits for the button. One nobody sees sleeps where the app says so, \
           and wakes when it is shown or asked something.",
          self.frame.demo(
            2,
            life,
            "page.life()",
            &[
              "PageOptions {",
              "    revive: Revive { times: 2, within: Duration::from_secs(60) },",
              "    unseen: Unseen::Asleep { after: Duration::from_secs(15 * 60) },",
              "    ..Default::default()",
              "}",
              "",
              "match page.life().get() {",
              "    Life::Stuck => page.stop(),",
              "    Life::Crashed(_) | Life::Failed(_) => page.reload(),",
              "    _ => {}",
              "}",
            ],
          ),
        ),
        Section::new(
          "Props",
          "The browser, a page and the view that shows it, and the most used of a page's options.",
          props_table(&rows, &[], self.frame.room()),
        ),
      ],
    )
  }
}
