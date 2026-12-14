//! An app in JS alone (design/js-bindings.md §4.4): the Rust it needs, written once.

use std::{path::PathBuf, sync::Arc};

use lurq::{
  app::{Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
  node::Element,
};

use crate::{Js, Runtime};

/// A window whose content is a JS component:
///
/// ```no_run
/// lurq_js::App::new(concat!(env!("CARGO_MANIFEST_DIR"), "/app/main.tsx"))
///   .title("Counter")
///   .run();
/// ```
///
/// The entry module's folder is the app's module folder, and its default export the component the window shows
/// ([`export`](Self::export) names another). What the app gives JS goes on the [`Runtime`] given to
/// [`runtime`](Self::runtime).
pub struct App {
  entry: PathBuf,
  export: String,
  title: String,
  size: (u32, u32),
  runtime: Runtime,
  #[cfg(feature = "tokio")]
  tokio: Option<tokio::runtime::Handle>,
}

impl App {
  pub fn new(entry: impl Into<PathBuf>) -> Self {
    Self {
      entry: entry.into(),
      export: "default".into(),
      title: "lurq".into(),
      size: (800, 600),
      runtime: Runtime::new(),
      #[cfg(feature = "tokio")]
      tokio: None,
    }
  }

  /// The export of the entry module the window shows; `"default"` unless named.
  pub fn export(mut self, export: impl Into<String>) -> Self {
    self.export = export.into();
    self
  }

  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = title.into();
    self
  }

  /// The window's size, in logical pixels.
  pub fn size(mut self, width: u32, height: u32) -> Self {
    self.size = (width, height);
    self
  }

  /// The runtime: what the app gives JS ([`Runtime::function`], [`Runtime::object`], ..), where `console` goes. Its
  /// module folder is the entry's, unless it names one.
  pub fn runtime(mut self, runtime: Runtime) -> Self {
    self.runtime = runtime;
    self
  }

  /// The Tokio runtime lurq's futures and the app's functions run on ([`Runtime::tokio`]).
  #[cfg(feature = "tokio")]
  pub fn tokio(mut self, handle: tokio::runtime::Handle) -> Self {
    self.tokio = Some(handle);
    self
  }

  /// Opens the window and runs until it is closed.
  pub fn run(self) {
    let folder = self
      .entry
      .parent()
      .map(PathBuf::from)
      .filter(|folder| !folder.as_os_str().is_empty())
      .unwrap_or_else(|| PathBuf::from("."));
    let module = self
      .entry
      .file_name()
      .map(|name| name.to_string_lossy().into_owned())
      .unwrap_or_default();
    let runtime = if self.runtime.has_modules() {
      self.runtime
    } else {
      self.runtime.modules(folder)
    };
    let mut app = lurq::app::App::new();
    #[cfg(feature = "tokio")]
    let runtime = match self.tokio {
      Some(handle) => {
        app.set_tokio_handle(handle.clone());
        runtime.tokio(handle)
      }
      None => runtime,
    };
    runtime.install(&mut app);
    let mut tree = Tree::new();
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Main>(&mut app, (module.into(), self.export.into()));
    WinitWindow::new(app, tree)
      .with_title(&self.title)
      .with_size(self.size.0, self.size.1)
      .run();
  }
}

/// The window's root: the JS component.
struct Main;

impl Component for Main {
  type Props = (Arc<str>, Arc<str>);

  fn create(_ctx: &mut Ctx) -> Self {
    Main
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let (module, export) = ctx.props::<(Arc<str>, Arc<str>)>().clone();
    Js::new(&module, &export)
  }
}
