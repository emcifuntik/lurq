//! The app lurq's iOS and Android support is checked with: a list of screens, each for one thing a phone does
//! differently from a desktop, showing what the tree sees. It runs in a desktop window too:
//!
//! ```text
//! cargo run -p mobile_demo
//! ```
//!
//! `ios/MobileDemo.xcodeproj` wraps it in an app bundle for a simulator or a phone: its only build phase runs
//! `ios/build-rust.sh`, which builds this binary with cargo, and Xcode signs the result.
//!
//! `android` is a Gradle project around this library: `android/build-rust.sh` builds it, Gradle makes the package.

mod auth;
mod gestures;
mod glass;
#[cfg(feature = "probe")]
mod glass_probe;
mod home;
mod inputs;
mod lists;
mod more;
mod other_window;
mod scroll;
mod sheets;
mod sound;
mod system;
mod touch;
mod ui;
mod virtual_list;

use lurq::{
  app::{
    App, Tree,
    component::Component,
    ctx::Ctx,
    theme::{PaletteColor, ThemePalette},
    wgpu_render::WgpuRenderEngine,
    window::Orientation,
    winit_shell::WinitWindow,
  },
  components::{
    Column, NavigationBar, NavigationItem, NavigationSearch, Row, SheetHost, StackOutlet, StackOutletProps, TabBar,
    TabItem, TabOutlet, TabOutletProps, Tabs,
  },
  core::Signal,
  layout::{layout_kind::Justify, text_style::FontWeight},
  node::{Element, color::Color},
  router::Routes,
};

use crate::ui::{BG, BORDER, FILL, PRIMARY, TEXT};

struct MobileDemo {
  tabs: Tabs,
}

impl Component for MobileDemo {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    let said = app_events();
    let opener = ctx.window_opener();
    ctx.window().on_app_event(move |event| {
      // The system has a place for another window: beside this one on a tablet, or on a display.
      if let lurq::app::window::AppEvent::WindowAsked { external } = event {
        other_window::open(&opener, *external);
      }
      said.update(|said| {
        said.insert(0, format!("{event:?}"));
        said.truncate(6);
      });
    });
    // Two tabs, each a stack of screens with a history of its own. The first entry of a history is the
    // screen at the bottom of its stack, which the others go back to.
    let checks = ctx.router(routes());
    checks.replace("/");
    let more = ctx.router(more::routes());
    more.replace("/");
    let tabs = Tabs::new();
    tabs
      .add(
        "checks",
        TabItem::new("Checks")
          .symbol("checklist")
          .selected_symbol("checklist.checked"),
        checks,
      )
      .add(
        "more",
        TabItem::new("More")
          .symbol("ellipsis.circle")
          .selected_symbol("ellipsis.circle.fill"),
        more,
      );
    // The tab to search in, which a floating bar stands apart from the others.
    let search = ctx.router(more::search_routes());
    search.replace("/");
    tabs.add("search", TabItem::new("Search").search(), search);
    // Tabs to add from the second tab's screen, until the bar has more than it has places for.
    more::set_spares(
      (1..=4)
        .map(|number| {
          let router = ctx.router(more::spare_routes(number));
          router.replace("/");
          router
        })
        .collect(),
    );
    Self { tabs }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    // The whole app draws back behind a sheet that takes all the room.
    let tabs = self.tabs.clone();
    SheetHost::mount(ctx, move |ctx| {
      let bar = TabBar::new()
        // A bar that floats over the content, as the newest system's does, and gets out of the way of a
        // list that is being read.
        .floating()
        .minimizes_on_scroll(true)
        // Not all there: what scrolls under the bar shows through it, blurred.
        .background(Color::new(30, 41, 59, 190))
        .border(Color::from_hex(BORDER))
        .tint(Color::from_hex(PRIMARY));
      TabOutlet::mount(ctx, TabOutletProps::new(tabs.clone()).bar(bar))
    })
  }
}

/// What the system said of the app, the latest first; the home screen shows it.
pub(crate) fn app_events() -> Signal<Vec<String>> {
  static SAID: std::sync::OnceLock<Signal<Vec<String>>> = std::sync::OnceLock::new();
  SAID.get_or_init(|| Signal::new(Vec::new())).clone()
}

fn routes() -> Routes {
  Routes::new().layout("/", shell, |routes| {
    routes
      .route("/", |ctx| screen(ctx, "/", home::home))
      .route("/touch", |ctx| {
        screen(ctx, "/touch", |ctx| ctx.mount::<touch::TouchScreen>(()))
      })
      .route("/gestures", |ctx| {
        screen(ctx, "/gestures", |ctx| ctx.mount::<gestures::GesturesScreen>(()))
      })
      .route("/inputs", |ctx| {
        screen(ctx, "/inputs", |ctx| ctx.mount::<inputs::InputsScreen>(()))
      })
      .route("/scroll", |ctx| {
        screen(ctx, "/scroll", |ctx| ctx.mount::<scroll::ScrollScreen>(()))
      })
      .route("/system", |ctx| screen(ctx, "/system", system::system))
      .route("/glass", |ctx| screen(ctx, "/glass", glass::glass))
      .route("/sound", |ctx| {
        screen(ctx, "/sound", |ctx| ctx.mount::<sound::SoundScreen>(()))
      })
      .route("/auth", |ctx| {
        screen(ctx, "/auth", |ctx| ctx.mount::<auth::AuthScreen>(()))
      })
      .route("/lists", |ctx| {
        screen(ctx, "/lists", |ctx| ctx.mount::<lists::ListsScreen>(()))
      })
      .route("/sheets", |ctx| {
        screen(ctx, "/sheets", |ctx| ctx.mount::<sheets::SheetsScreen>(()))
      })
      .route("/virtual-list", |ctx| {
        screen(ctx, "/virtual-list", |ctx| {
          ctx.mount::<virtual_list::VirtualListScreen>(())
        })
      })
      .fallback(|ctx| screen(ctx, "/", home::home))
  })
}

/// The stack of screens under its bar. A finger in from the left edge takes the top screen back with it; from
/// the right edge, a trackpad's swipe, Android's back or the mouse's side buttons, the router goes back or forward
/// by itself (`NavigationCommand`).
pub(crate) fn shell(ctx: &mut Ctx) -> Element {
  let bar = NavigationBar::new()
    // Not all there: a list that goes on under the bar shows through it, blurred.
    .background(Color::new(30, 41, 59, 190))
    .tint(Color::from_hex(PRIMARY))
    .title(Color::from_hex(TEXT))
    .border(Color::from_hex(BORDER));
  Column::new()
    .child(StackOutlet::mount_with(
      ctx,
      StackOutletProps::new().bar(bar).background(Color::from_hex(BG)),
    ))
    .size(FILL, FILL)
    .background(BG)
    .into()
}

/// A screen of the stack: what the bar says over it, and its content inside the safe area. Backgrounds reach
/// the edges of the display; what is read and touched stays clear of the camera housing and the home
/// indicator.
fn screen(ctx: &mut Ctx, path: &str, content: impl FnOnce(&mut Ctx) -> Element) -> Element {
  // The home screen and the inputs have their title large, over content that scrolls it away.
  let large = matches!(path, "/" | "/inputs");
  let item = NavigationItem::new(home::title_of(path)).large_title(large);
  ctx.navigation_item(match path {
    // The home screen is searched; the scroll screen has a prompt over its title and a toolbar under it.
    "/" => item.search(NavigationSearch::new(home::sought()).placeholder("Search the screens")),
    "/scroll" => item.prompt("A prompt over the title").toolbar(
      Row::new()
        .width(FILL)
        .justify(Justify::SpaceBetween)
        .child(ui::text("A toolbar", 17.0, FontWeight::Normal, PRIMARY))
        .child(ui::text("of the screen's", 17.0, FontWeight::Normal, PRIMARY)),
    ),
    _ => item,
  });
  // Under the bar of tabs there is nothing more to keep clear of at the bottom.
  let safe_area = ctx.safe_area();
  Column::new()
    .child(content(ctx))
    .size(FILL, FILL)
    .padding_left(safe_area.left)
    .padding_right(safe_area.right)
    // The home screen's list goes on under the bar of tabs, and shows through it: it pads its own content.
    .padding_bottom(if matches!(path, "/" | "/system" | "/lists") {
      0.0
    } else {
      safe_area.bottom
    })
    .into()
}

/// The folder the demo keeps what it loaded from addresses in, for its next run: its own, among the caches of the
/// user: on a phone, `Library/Caches` of the app's own container, which the system may empty. The app chooses it; lurq
/// picks none.
fn cache_folder() -> std::path::PathBuf {
  use std::{env::var_os, path::PathBuf};
  let home = |under: &str| var_os("HOME").map(|home| PathBuf::from(home).join(under));
  let caches = if cfg!(windows) {
    var_os("LOCALAPPDATA").map(PathBuf::from)
  } else if cfg!(any(target_os = "macos", target_os = "ios")) {
    home("Library/Caches")
  } else if cfg!(target_os = "android") {
    // The app's own folder; the manifest's package is its name.
    Some(PathBuf::from("/data/data/dev.lurq.mobiledemo/cache"))
  } else {
    var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| home(".cache"))
  };
  caches
    .unwrap_or_else(std::env::temp_dir)
    .join("lurq-mobile-demo")
    .join("media")
}

/// Shows the demo in a window, until it is closed.
pub fn run() {
  if let Some(window) = window() {
    window.run();
  }
}

/// What the activity calls on a thread of its own.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(activity: lurq::app::winit_shell::AndroidApp) {
  if let Some(window) = window() {
    window.run_in(activity);
  }
}

/// The demo's window; `None` when the glass probe took the run.
fn window() -> Option<WinitWindow> {
  // What the Sound screen loads from its address is kept on the disk, and is there the next time the app runs.
  let mut app = App::new().enable_media_disk_cache(cache_folder());
  let mut tree = Tree::new();
  tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
  #[cfg(feature = "mcp")]
  {
    use lurq::mcp::{McpConfig, Scope};
    let handle = tree.enable_mcp(McpConfig::new().app_name("lurq-mobile-demo").scopes([
      Scope::Observe,
      Scope::Interact,
      Scope::Navigate,
    ]));
    eprintln!(
      "MCP listening on http://127.0.0.1:{}/mcp (token {})",
      handle.port(),
      handle.token()
    );
  }
  // A palette for each appearance: the theme is in the system's, and the System screen shows it.
  let mut dark = ThemePalette::dark();
  for (role, color) in [
    (PaletteColor::Background, "#1c1c1e"),
    (PaletteColor::Border, "#38383a"),
    (PaletteColor::Foreground, "#ffffff"),
  ] {
    dark.set(role, Color::from_hex(color));
  }
  app.theme().set_palettes(ThemePalette::default(), dark);
  #[cfg(feature = "probe")]
  if glass_probe::wanted() {
    glass_probe::run(app, tree);
    return None;
  }
  tree.mount_root::<MobileDemo>(&mut app, ());
  let window = WinitWindow::new(app, tree)
    .with_title("lurq mobile demo")
    // Upright or on either side; the home screen shows the way the device is turned.
    .with_orientations(Orientation::Portrait | Orientation::LandscapeLeft | Orientation::LandscapeRight);
  // A phone's screen on the desktop. On iOS a window with a size is that size, in the corner of the screen;
  // without one it covers the screen, as it does on Android.
  #[cfg(not(any(target_os = "ios", target_os = "android")))]
  let window = window.with_size(393, 852);
  Some(window)
}
