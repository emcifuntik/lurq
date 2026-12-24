//! cargo run -p lurq_browser --features mcp --example browser -- [address] [--keep] [--mcp] [--away]

use std::{sync::Arc, time::Duration};

use lurq::{
  app::{
    App, Tree, WindowOpener, WindowOptions,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::MouseEvent,
    wgpu_render::WgpuRenderEngine,
    winit_shell::WinitWindow,
  },
  components::{Column, Row},
  mcp::{McpConfig, Scope},
  node::{Element, dimension::Dimension},
  ui::{Button, ButtonVariant, Input, icons},
};
use lurq_browser::{
  Browser, EngineOptions, JournalOptions, Opens, PageOptions, Profile, Request, Rules, Unseen, WebPage, WebView,
  agent::{self, AgentOptions, Desk, Tool},
};

#[derive(Clone)]
struct World {
  browser: Browser,
  profile: Profile,
  rules: Rules,
  windows: WindowOpener,
  desk: Option<Desk>,
  away: bool,
}

#[derive(Clone)]
struct Shown {
  world: World,
  page: WebPage,
}

impl World {
  fn shown(&self, page: impl FnOnce(&Browser, PageOptions) -> WebPage) -> Shown {
    let page = page(&self.browser, self.options());
    // Every page is the agent's to work in, a window a page opened too.
    if let Some(desk) = &self.desk {
      desk.put(&page);
    }
    Shown {
      page,
      world: self.clone(),
    }
  }

  /// The agent's own windows are as the others, and close as it closes their pages.
  fn agents(&self) -> AgentOptions {
    let world = self.clone();
    let mut options = AgentOptions::by(&self.rules, |question, page| {
      if let Some(page) = page {
        page.ask(question);
      }
    });
    options.tools = Tool::ALL.to_vec();
    if self.away {
      options.on_use = Arc::new(|wanted| wanted.reply.allow());
    }
    options.opens = Some(Arc::new(move |wanted| {
      let world = World {
        desk: Some(wanted.desk.clone()),
        ..world.clone()
      };
      let shown = world.shown(|browser, options| browser.open(&wanted.address, options));
      wanted.reply.give(shown.page.clone());
      world.open(shown, 1100, 760);
    }));
    options
  }

  /// A page's windows are windows of lurq, each with a page of the same options. What a site may do is remembered.
  fn options(&self) -> PageOptions {
    let (world, rules) = (self.clone(), self.rules.requests(|_| Opens::Here));
    PageOptions {
      profile: self.profile.clone(),
      journal: JournalOptions::all(),
      unseen: Unseen::Asleep {
        after: Duration::from_secs(300),
      },
      on_request: Arc::new(move |request| match request {
        Request::Window { size, reply, .. } => {
          let shown = world.shown(Browser::blank);
          reply.give((&shown.page).into());
          let (width, height) = size.unwrap_or((900, 640));
          world.open(shown, width, height + 52);
          None
        }
        other => rules(other),
      }),
      ..Default::default()
    }
  }

  fn open(&self, shown: Shown, width: u32, height: u32) {
    let mut window = WindowOptions::new("Browser", width, height);
    if self.away {
      window = window.position(30000, 30000).no_activate();
    }
    self
      .windows
      .open_with(window, move |app, tree| tree.mount_root::<Window>(app, shown));
  }
}

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.page == other.page
  }
}

impl DevtoolsInspectable for Shown {}

struct Window(Shown);

/// A page whose window a person closed is the agent's no more.
impl Drop for Window {
  fn drop(&mut self) {
    if let Some(desk) = &self.0.world.desk {
      desk.take(&self.0.page);
    }
  }
}

impl Component for Window {
  type Props = Shown;

  fn create(ctx: &mut Ctx) -> Self {
    let (window, shown) = (ctx.window(), ctx.props::<Shown>().clone());
    ctx.watch(shown.page.close_wanted(), move |wanted| {
      if *wanted {
        window.close();
      }
    });
    Self(shown)
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let shown = ctx.props::<Shown>().clone();
    Column::new()
      .width(Dimension::Pct(100.0))
      .height(Dimension::Pct(100.0))
      .child(ctx.mount::<Bar>(shown.clone()))
      .child(
        Row::new()
          .width(Dimension::Pct(100.0))
          .flex(1.0)
          .child(WebView::new(&shown.page)),
      )
  }
}

struct Bar;

impl Component for Bar {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let shown = ctx.props::<Shown>().clone();
    let page = shown.page.clone();
    let button = |label: &str, icon: &str, does: fn(&WebPage), on: bool| {
      let page = page.clone();
      Button::new(label)
        .icon(icon)
        .icon_only(true)
        .variant(ButtonVariant::Ghost)
        .disabled(!on)
        .on_click(move |_: MouseEvent| does(&page))
    };
    let typed = page.clone();
    Row::new()
      .width(Dimension::Pct(100.0))
      .padding(8.0)
      .spacing(4.0)
      .child(button(
        "Back",
        icons::ARROW_LEFT,
        WebPage::back,
        page.can_go_back().get(),
      ))
      .child(button(
        "Forward",
        icons::ARROW_RIGHT,
        WebPage::forward,
        page.can_go_forward().get(),
      ))
      .child(button("Reload", icons::REFRESH, WebPage::reload, true))
      .child(
        Row::new().flex(1.0).child(
          Input::new(page.address().clone())
            .full_width(true)
            .on_submit(move |address| typed.go(&address_of(address))),
        ),
      )
      .child(
        Button::new("Open in a window")
          .variant(ButtonVariant::Outline)
          .on_click(move |_: MouseEvent| {
            let address = shown.page.address().get_untracked();
            let opened = shown.world.shown(|browser, options| browser.open(&address, options));
            shown.world.open(opened, 900, 640);
          }),
      )
  }
}

fn address_of(typed: &str) -> String {
  let typed = typed.trim();
  let has_scheme = typed.contains("://")
    || ["about:", "data:", "edge:"]
      .iter()
      .any(|scheme| typed.starts_with(scheme));
  if has_scheme {
    typed.to_owned()
  } else {
    format!("https://{typed}")
  }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
  let (switches, addresses): (Vec<_>, Vec<_>) = std::env::args().skip(1).partition(|arg| arg.starts_with("--"));
  let has = |name: &str| switches.iter().any(|switch| switch == name);
  let browser = Browser::start(EngineOptions {
    folder: std::env::current_dir()?.join("target/browser-example"),
    ..Default::default()
  })?;
  let profile = if has("--keep") {
    Profile::kept("shared")
  } else {
    Profile::default()
  };
  let mut app = App::new();
  let mut world = World {
    browser,
    profile,
    rules: Rules::default(),
    windows: app.window_opener(),
    desk: None,
    away: has("--away"),
  };
  let desk = has("--mcp").then(|| Desk::new(world.agents()));
  world.desk = desk.clone();
  let address = address_of(addresses.first().map_or("https://example.com", String::as_str));
  let shown = world.shown(|browser, options| browser.open(&address, options));

  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  if let Some(desk) = desk {
    let mut config = McpConfig::new().app_name("lurq-browser").scopes([
      Scope::Observe,
      Scope::Interact,
      Scope::custom(agent::SCOPE),
      Scope::custom(agent::FULL),
    ]);
    for tool in desk.mcp_tools() {
      config = config.tool(tool);
    }
    let mcp = tree.enable_mcp(config);
    println!("MCP on http://127.0.0.1:{}/mcp", mcp.port());
  }
  tree.mount_root::<Window>(&mut app, shown);
  let mut window = WinitWindow::new(app, tree).with_size(1100, 760).with_title("Browser");
  if has("--away") {
    // A hidden window is not drawn; this one is drawn past every monitor.
    window = window
      .with_position(30000, 30000)
      .with_start_without_focus(true)
      .with_no_activate(true);
  }
  window.run();
  Ok(())
}
