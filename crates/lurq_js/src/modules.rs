//! Finding and loading modules (design/js-bindings.md §3.7).
//!
//! A module is named by its path from the app's module folder, with `/` between folders: `"settings.tsx"`,
//! `"widgets/chart.tsx"`. An import is resolved the way a bundler resolves a relative one:
//!
//! - `"lurq"` and `"lurq/jsx-runtime"` are lurq's own modules;
//! - `"./x"` and `"../x"` are from the folder of the importing module, and cannot leave the module folder;
//! - any other name is from the module folder itself (there is no `node_modules`);
//! - a name without its extension finds `.tsx`, `.ts`, `.jsx`, `.js`, then `index` with those, in that order.
//!
//! TypeScript, TSX and JSX are compiled by oxc as they load (feature `compiler`); JavaScript loads as it is. A
//! picture, a video or a sound (`import cat from "./cat.png"`) is a module whose default export is the file as a
//! source `<Picture src>` takes: found as a module is, so a file that is not there fails the import.

use std::{
  cell::RefCell,
  collections::HashMap,
  path::{Path, PathBuf},
  rc::Rc,
  sync::Arc,
};

use rquickjs::{
  Ctx, Error, Module,
  loader::{ImportAttributes, Loader, Resolver},
  module::Declared,
};

const JSX_RUNTIME: &str = include_str!("../js/jsx-runtime.js");
const LURQ_FUNCTIONS: &str = include_str!("../js/lurq.js");

/// The intrinsics `js/lurq.js` exports as components of its own (`controlled`).
const CONTROLLED: [&str; 2] = ["Input", "TextInput"];

/// The module `"lurq"`: every intrinsic lurq builds by name, as the name JSX gives it (`<Column>` is `"Column"`).
fn lurq_module() -> &'static str {
  static SOURCE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
  SOURCE.get_or_init(|| {
    let mut source = String::from("export { Fragment } from \"lurq/jsx-runtime\"\n");
    for intrinsic in lurq::dynamic::intrinsics() {
      // A control bound to a signal alone is exported as lurq.js's wrapper, which takes a value and `onChange` too.
      if !CONTROLLED.contains(&intrinsic.name) {
        source.push_str(&format!("export const {0} = \"{0}\"\n", intrinsic.name));
      }
    }
    source.push_str(LURQ_FUNCTIONS);
    source
  })
}

fn builtin(name: &str) -> Option<&'static str> {
  match name {
    "lurq" => Some(lurq_module()),
    "lurq/jsx-runtime" => Some(JSX_RUNTIME),
    _ => None,
  }
}

/// The module of what the app gives JS: `app@<version>` once resolved, made anew when what is given changed.
const APP: &str = "app";

fn is_app(name: &str) -> bool {
  name.starts_with("app@")
}

/// Which names of what the app gives an engine sees: every one (`None`), or what a plugin was granted.
pub(crate) type Visible = Option<Rc<std::collections::HashSet<String>>>;

pub(crate) fn sees(visible: &Visible, name: &str) -> bool {
  visible.as_ref().is_none_or(|names| names.contains(name))
}

const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

/// The files imported as what a picture, a video or a sound is read from.
pub(crate) const ASSET_EXTENSIONS: [&str; 24] = [
  "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico", "svg", "avif", "mp4", "m4v", "mov", "webm", "mkv",
  "mp3", "m4a", "aac", "wav", "ogg", "oga", "opus", "flac",
];

/// Whether a module is a picture, a video or a sound, by its extension.
pub(crate) fn is_asset(name: &str) -> bool {
  name
    .rsplit_once('.')
    .is_some_and(|(_, extension)| ASSET_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

/// What an imported file is in JS: an object `convert` reads as its source.
fn asset_module(name: &str) -> String {
  let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");
  format!("export default Object.freeze({{ [Symbol.for(\"lurq.asset\")]: \"{quoted}\" }})\n")
}

pub(crate) struct Sources {
  dir: Option<PathBuf>,
  embedded: RefCell<HashMap<String, String>>,
  /// Pictures, videos and sounds the app gave as bytes (`Runtime::asset`), by name.
  assets: HashMap<String, Arc<[u8]>>,
  /// What the app gives JS, of which the engine sees `visible`.
  gifts: Rc<crate::given::Gifts>,
  visible: Visible,
  /// The line maps of the modules compiled, by name: what an error's stack is put back at the source's lines by.
  maps: RefCell<HashMap<String, crate::errors::LineMap>>,
  /// The app's modules compiled when it was built (`Runtime::bundle`): the app's engine only.
  bundle: Option<Arc<crate::bundle::Bundle>>,
}

impl Sources {
  pub(crate) fn new(
    dir: Option<PathBuf>,
    embedded: HashMap<String, String>,
    assets: HashMap<String, Arc<[u8]>>,
    gifts: Rc<crate::given::Gifts>,
    visible: Visible,
    bundle: Option<Arc<crate::bundle::Bundle>>,
  ) -> Self {
    Self {
      bundle,
      dir,
      embedded: RefCell::new(embedded),
      assets,
      gifts,
      visible,
      maps: RefCell::default(),
    }
  }

  /// Where a line and column of a compiled module were in its source; `None` for a module loaded as it is.
  pub(crate) fn source_of(&self, module: &str, line: u32, column: u32) -> Option<(u32, u32)> {
    if let Some(found) = self.maps.borrow().get(module).and_then(|map| map.source(line, column)) {
      return Some(found);
    }
    let compiled = self.bundle.as_ref()?.modules.get(strip_load(module))?;
    compiled.map.as_ref()?.source(line, column)
  }

  fn bundled_asset(&self, name: &str) -> Option<&Arc<[u8]>> {
    self.assets.get(name).or_else(|| self.bundle.as_ref()?.assets.get(name))
  }

  fn exists(&self, name: &str) -> bool {
    self.embedded.borrow().contains_key(name)
      || self.bundled_asset(name).is_some()
      || self
        .bundle
        .as_ref()
        .is_some_and(|bundle| bundle.modules.contains_key(name))
      || self.dir.as_ref().is_some_and(|dir| dir.join(name).is_file())
  }

  /// What an imported file is read from: the bytes the app gave under its name, or the file in the module folder.
  pub(crate) fn asset(&self, name: &str) -> Option<lurq::resources::Source> {
    if let Some(bytes) = self.bundled_asset(name) {
      return Some(lurq::resources::Source::bytes(bytes.clone()));
    }
    let dir = self.dir.as_ref()?;
    Some(lurq::resources::Source::file(dir.join(name)))
  }

  /// What a path a component names is read from: an absolute one as it is, a relative one from the module folder,
  /// or, with no module folder, from the root of the app's resources (`app.loader().root(..)`).
  pub(crate) fn path(&self, path: &str) -> lurq::resources::Source {
    if Path::new(path).is_absolute() {
      return lurq::resources::Source::file(path);
    }
    let name = normalize_name(path);
    if let Some(bytes) = self.bundled_asset(&name) {
      return lurq::resources::Source::bytes(bytes.clone());
    }
    match &self.dir {
      Some(dir) => lurq::resources::Source::file(dir.join(&name)),
      None => lurq::resources::Source::resource(&name),
    }
  }

  fn read(&self, name: &str) -> Result<String, String> {
    if let Some(source) = self.embedded.borrow().get(name) {
      return Ok(source.clone());
    }
    let Some(dir) = &self.dir else {
      return Err("there is no module folder (Runtime::modules) and no module of that name (Runtime::module)".into());
    };
    std::fs::read_to_string(dir.join(name)).map_err(|error| format!("{}: {error}", dir.join(name).display()))
  }

  /// A module given as its source while the app runs (`load_source`).
  pub(crate) fn add_source(&self, name: &str, source: String) {
    self.embedded.borrow_mut().insert(name.to_owned(), source);
  }

  /// The module a name stands for, its extension found.
  fn find(&self, name: &str) -> Option<String> {
    if self.exists(name) {
      return Some(name.to_owned());
    }
    let stem = name.trim_end_matches('/');
    let with_extension = EXTENSIONS.iter().map(|extension| format!("{stem}.{extension}"));
    let index = EXTENSIONS.iter().map(|extension| {
      if stem.is_empty() {
        format!("index.{extension}")
      } else {
        format!("{stem}/index.{extension}")
      }
    });
    with_extension.chain(index).find(|candidate| self.exists(candidate))
  }
}

/// A name as the runtime keeps it: `/` between folders, no `./`, no leading `/`.
pub(crate) fn normalize_name(name: &str) -> String {
  join("", name).unwrap_or_else(|| name.replace('\\', "/"))
}

/// `name` from the folder `base` is in, with `.` and `..` taken away; `None` if it leaves the module folder.
fn join(base: &str, name: &str) -> Option<String> {
  let name = name.replace('\\', "/");
  let mut parts: Vec<&str> = Vec::new();
  if name.starts_with("./") || name.starts_with("../") {
    parts.extend(
      base
        .rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("")
        .split('/')
        .filter(|part| !part.is_empty()),
    );
  }
  for part in name.split('/') {
    match part {
      "" | "." => {}
      ".." => {
        parts.pop()?;
      }
      part => parts.push(part),
    }
  }
  Some(parts.join("/"))
}

/// A module's name without what `load` gave it to be loaded anew.
fn strip_load(name: &str) -> &str {
  name.split_once("?load=").map_or(name, |(path, _)| path)
}

fn is_builtin(name: &str) -> bool {
  builtin(name).is_some()
}

pub(crate) struct ModuleResolver {
  sources: Rc<Sources>,
}

impl ModuleResolver {
  pub(crate) fn new(sources: Rc<Sources>) -> Self {
    Self { sources }
  }
}

impl Resolver for ModuleResolver {
  fn resolve<'js>(
    &mut self,
    _ctx: &Ctx<'js>,
    base: &str,
    name: &str,
    _attributes: Option<ImportAttributes<'js>>,
  ) -> rquickjs::Result<String> {
    if is_builtin(name) {
      return Ok(name.to_owned());
    }
    if name == APP {
      return Ok(format!("{APP}@{}", self.sources.gifts.version()));
    }
    let base = if is_builtin(base) || is_app(base) { "" } else { base };
    let base = strip_load(base);
    // `notes.tsx?load=3`: the module loaded anew, under a name of its own (`load`).
    let (path, load) = match name.split_once("?load=") {
      Some((path, load)) => (path, Some(load)),
      None => (name, None),
    };
    let joined =
      join(base, path).ok_or_else(|| Error::new_resolving_message(base, name, "it leaves the module folder"))?;
    let found = self
      .sources
      .find(&joined)
      .ok_or_else(|| Error::new_resolving_message(base, name, "no such module"))?;
    Ok(match load {
      Some(load) => format!("{found}?load={load}"),
      None => found,
    })
  }
}

pub(crate) struct ModuleLoader {
  sources: Rc<Sources>,
}

impl ModuleLoader {
  pub(crate) fn new(sources: Rc<Sources>) -> Self {
    Self { sources }
  }
}

impl Loader for ModuleLoader {
  fn load<'js>(
    &mut self,
    ctx: &Ctx<'js>,
    name: &str,
    _attributes: Option<ImportAttributes<'js>>,
  ) -> rquickjs::Result<Module<'js, Declared>> {
    if let Some(source) = builtin(name) {
      return Module::declare(ctx.clone(), name, source);
    }
    if is_app(name) {
      let visible = self.sources.gifts.visible(|given| sees(&self.sources.visible, given));
      return Module::declare(ctx.clone(), name, crate::given::module_source(&visible));
    }
    if is_asset(name) {
      return Module::declare(ctx.clone(), name, asset_module(name));
    }
    // A module given as its source wins over the bundle, as it does over a file.
    let given = self.sources.embedded.borrow().contains_key(strip_load(name));
    if let Some(compiled) = self
      .sources
      .bundle
      .as_ref()
      .and_then(|bundle| bundle.modules.get(strip_load(name)))
      && !given
    {
      // SAFETY: a bundle is read only if this lurq_js on this QuickJS, in this byte order, wrote it (`Bundle::read`),
      // and bytecode is loaded only into the app's engine, never a plugin's.
      return unsafe { Module::load(ctx.clone(), &compiled.bytecode) };
    }
    let source = self
      .sources
      .read(strip_load(name))
      .map_err(|why| Error::new_loading_message(name, why))?;
    #[cfg_attr(not(feature = "compiler"), allow(clippy::infallible_destructuring_match))]
    let code = match compile(strip_load(name), source).map_err(|why| Error::new_loading_message(name, why))? {
      #[cfg(feature = "compiler")]
      Loaded::Compiled(compiled) => {
        self.sources.maps.borrow_mut().insert(name.to_owned(), compiled.map);
        compiled.code
      }
      Loaded::AsItIs(code) => code,
    };
    Module::declare(ctx.clone(), name, code)
  }
}

pub(crate) fn needs_compiling(name: &str) -> bool {
  [".tsx", ".ts", ".jsx", ".mts", ".cts"]
    .iter()
    .any(|extension| name.ends_with(extension))
}

enum Loaded {
  #[cfg(feature = "compiler")]
  Compiled(crate::compile::Compiled),
  AsItIs(String),
}

#[cfg(feature = "compiler")]
fn compile(name: &str, source: String) -> Result<Loaded, String> {
  if needs_compiling(name) {
    crate::compile::compile(name, &source).map(Loaded::Compiled)
  } else {
    Ok(Loaded::AsItIs(source))
  }
}

#[cfg(not(feature = "compiler"))]
fn compile(name: &str, source: String) -> Result<Loaded, String> {
  if needs_compiling(name) {
    Err("TypeScript and JSX need lurq_js's feature `compiler`; without it, only JavaScript loads".into())
  } else {
    Ok(Loaded::AsItIs(source))
  }
}

#[cfg(test)]
mod tests {
  use super::join;

  #[test]
  fn names_join_as_paths_do_and_stay_in_the_folder() {
    assert_eq!(join("", "counter.tsx").as_deref(), Some("counter.tsx"));
    assert_eq!(join("widgets/a.tsx", "./b").as_deref(), Some("widgets/b"));
    assert_eq!(join("widgets/deep/a.tsx", "../b.ts").as_deref(), Some("widgets/b.ts"));
    assert_eq!(join("widgets/a.tsx", "shared/c").as_deref(), Some("shared/c"));
    assert_eq!(join("a.tsx", "../b"), None);
    assert_eq!(join("", "./x\\y.ts").as_deref(), Some("x/y.ts"));
  }
}
