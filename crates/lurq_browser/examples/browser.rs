//! cargo run -p lurq_browser --features mcp --example browser -- [address] [--keep] [--mcp] [--away]

use std::sync::Arc;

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
  Browser, EngineOptions, JournalOptions, PageOptions, Profile, Request, WebPage, WebView,
  agent::{self, AgentOptions, Tool},
};

#[derive(Clone)]
struct Shown {
  browser: Browser,
  options: PageOptions,
  page: WebPage,
}

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.page == other.page
  }
}

impl DevtoolsInspectable for Shown {}

struct Window;

impl Component for Window {
  type Props = Shown;

  fn create(ctx: &mut Ctx) -> Self {
    let (window, page) = (ctx.window(), ctx.props::<Shown>().page.clone());
    ctx.watch(page.close_wanted(), move |wanted| {
      if *wanted {
        window.close();
      }
    });
    Self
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
    let Shown { browser, options, page } = ctx.props::<Shown>().clone();
    let button = |label: &str, icon: &str, does: fn(&WebPage), on: bool| {
      let page = page.clone();
      Button::new(label)
        .icon(icon)
        .icon_only(true)
        .variant(ButtonVariant::Ghost)
        .disabled(!on)
        .on_click(move |_: MouseEvent| does(&page))
    };
    let (typed, windows, opened) = (page.clone(), ctx.window_opener(), page.clone());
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
            let shown = Shown {
              browser: browser.clone(),
              options: options.clone(),
              page: browser.open(&opened.address().get_untracked(), options.clone()),
            };
            windows.open("Browser", 900, 640, move |app, tree| {
              tree.mount_root::<Window>(app, shown)
            });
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

/// A page whose windows are windows of lurq, each with a page of the same options.
fn options(browser: &Browser, profile: &Profile, windows: &WindowOpener, away: bool) -> PageOptions {
  let (browser, of, windows) = (browser.clone(), profile.clone(), windows.clone());
  PageOptions {
    profile: profile.clone(),
    journal: JournalOptions::all(),
    on_request: Arc::new(move |request| match request {
      Request::Window { size, reply, .. } => {
        let options = options(&browser, &of, &windows, away);
        let page = browser.blank(options.clone());
        reply.give((&page).into());
        let (width, height) = size.unwrap_or((900, 640));
        let mut window = WindowOptions::new("Browser", width, height + 52);
        if away {
          window = window.position(30000, 30000).no_activate();
        }
        let shown = Shown {
          browser: browser.clone(),
          options,
          page,
        };
        windows.open_with(window, move |app, tree| tree.mount_root::<Window>(app, shown));
      }
      other => other.by_default(),
    }),
    ..Default::default()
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
  let options = options(&browser, &profile, &app.window_opener(), has("--away"));
  let address = addresses.first().map_or("https://example.com", String::as_str);
  let page = browser.open(&address_of(address), options.clone());

  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  if has("--mcp") {
    let mut config = McpConfig::new().app_name("lurq-browser").scopes([
      Scope::Observe,
      Scope::Interact,
      Scope::custom(agent::SCOPE),
      Scope::custom(agent::FULL),
    ]);
    let options = AgentOptions {
      tools: Tool::ALL.to_vec(),
      ..Default::default()
    };
    for tool in agent::tools(&page, &options) {
      config = config.tool(tool);
    }
    let mcp = tree.enable_mcp(config);
    println!("MCP on http://127.0.0.1:{}/mcp", mcp.port());
  }
  tree.mount_root::<Window>(&mut app, Shown { browser, options, page });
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
