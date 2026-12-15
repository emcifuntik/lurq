//! The app's modules compiled when the app is built, for a release with no compiler in it (design/js-bindings.md
//! §3.7). In the app's `build.rs`, with `lurq_js` a build dependency:
//!
//! ```no_run
//! // build.rs
//! fn main() {
//!   lurq_js::build::modules("ui").expect("the modules compile");
//! }
//! ```
//!
//! and in the app, `Runtime::bundle(lurq_js::include_modules!())`. Every module of the folder is compiled to QuickJS
//! bytecode (TypeScript, TSX and JSX by oxc first), and every picture, video and sound in it is taken in as it is: the
//! app needs neither the folder nor oxc when it runs, so its `lurq_js` can go without the feature `compiler`.

use std::path::{Path, PathBuf};

use rquickjs::{Context, Module, Runtime, WriteOptions, WriteOptionsEndianness};

use crate::{bundle::Writer, modules};

/// The file [`modules`] writes into `OUT_DIR`, and [`include_modules!`](crate::include_modules) includes.
pub const FILE: &str = "lurq_js_modules.bin";

/// Compiles every module of `dir` into a bundle at `$OUT_DIR/lurq_js_modules.bin`, for the target being built, and
/// tells Cargo to run the build again when a file of it changes. A module that does not compile fails the build with
/// where and why. Returns the bundle's path.
pub fn modules(dir: impl AsRef<Path>) -> Result<PathBuf, String> {
  let dir = dir.as_ref();
  let out = std::env::var_os("OUT_DIR").ok_or("OUT_DIR is not set: call lurq_js::build::modules from build.rs")?;
  let big_endian = std::env::var("CARGO_CFG_TARGET_ENDIAN").is_ok_and(|endian| endian == "big");
  println!("cargo:rerun-if-changed={}", dir.display());
  let (bytes, files) = write(dir, big_endian)?;
  for file in files {
    println!("cargo:rerun-if-changed={}", file.display());
  }
  let path = PathBuf::from(out).join(FILE);
  std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
  Ok(path)
}

/// The bundle of `dir` for this machine's byte order, as bytes: what [`modules`] writes, for a test or a tool.
pub fn bundle(dir: impl AsRef<Path>) -> Result<Vec<u8>, String> {
  write(dir.as_ref(), cfg!(target_endian = "big")).map(|(bytes, _)| bytes)
}

fn write(dir: &Path, big_endian: bool) -> Result<(Vec<u8>, Vec<PathBuf>), String> {
  let files = files(dir)?;
  let runtime = Runtime::new().map_err(|error| error.to_string())?;
  // QuickJS finds a module's imports as it compiles it: each is a module with nothing in it here, and is found again
  // and linked when the app runs.
  runtime.set_loader(Stubs, Stubs);
  let context = Context::full(&runtime).map_err(|error| error.to_string())?;
  let options = || WriteOptions {
    endianness: if big_endian {
      WriteOptionsEndianness::Big
    } else {
      WriteOptionsEndianness::Little
    },
    ..WriteOptions::default()
  };
  let mut writer = Writer::new(big_endian);
  for (name, path) in &files {
    if modules::is_asset(name) {
      let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
      writer.asset(name, &bytes);
      continue;
    }
    let source = std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (code, map) = if modules::needs_compiling(name) {
      let compiled = crate::compile::compile(name, &source)?;
      (compiled.code, compiled.map.tokens().to_vec())
    } else {
      (source, Vec::new())
    };
    let bytecode = context.with(|ctx| {
      Module::declare(ctx.clone(), name.as_str(), code)
        .and_then(|module| module.write(options()))
        .map_err(|error| match error {
          rquickjs::Error::Exception => crate::errors::thrown(&ctx.catch()),
          error => error.to_string(),
        })
    });
    writer.module(name, &bytecode.map_err(|why| format!("{name}: {why}"))?, &map);
  }
  Ok((writer.finish(), files.into_iter().map(|(_, path)| path).collect()))
}

/// What an import is while a module compiles: a module of its own name with nothing in it.
struct Stubs;

impl rquickjs::loader::Resolver for Stubs {
  fn resolve<'js>(
    &mut self,
    _ctx: &rquickjs::Ctx<'js>,
    base: &str,
    name: &str,
    _attributes: Option<rquickjs::loader::ImportAttributes<'js>>,
  ) -> rquickjs::Result<String> {
    Ok(format!("{base} > {name}"))
  }
}

impl rquickjs::loader::Loader for Stubs {
  fn load<'js>(
    &mut self,
    ctx: &rquickjs::Ctx<'js>,
    name: &str,
    _attributes: Option<rquickjs::loader::ImportAttributes<'js>>,
  ) -> rquickjs::Result<Module<'js, rquickjs::module::Declared>> {
    Module::declare(ctx.clone(), name, "")
  }
}

/// The modules and files of `dir`, by their names in it, in a stable order.
fn files(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
  if !dir.is_dir() {
    return Err(format!("{} is not a folder", dir.display()));
  }
  let mut found = Vec::new();
  let mut folders = vec![dir.to_path_buf()];
  while let Some(folder) = folders.pop() {
    let entries = std::fs::read_dir(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
        if path.file_name().is_none_or(|name| name != "node_modules") {
          folders.push(path);
        }
        continue;
      }
      let Ok(relative) = path.strip_prefix(dir) else { continue };
      let name = modules::normalize_name(&relative.to_string_lossy());
      let module = ["tsx", "ts", "jsx", "js", "mts", "mjs"]
        .iter()
        .any(|extension| name.ends_with(&format!(".{extension}")))
        && !name.ends_with(".d.ts");
      if module || modules::is_asset(&name) {
        found.push((name, path));
      }
    }
  }
  found.sort();
  Ok(found)
}
