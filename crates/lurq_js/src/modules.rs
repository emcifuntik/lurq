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
//! TypeScript, TSX and JSX are compiled by oxc as they load (feature `compiler`); JavaScript loads as it is.

use std::{collections::HashMap, path::PathBuf, rc::Rc};

use rquickjs::{
  Ctx, Error, Module,
  loader::{ImportAttributes, Loader, Resolver},
  module::Declared,
};

const BUILTIN: [(&str, &str); 2] = [
  ("lurq", include_str!("../js/lurq.js")),
  ("lurq/jsx-runtime", include_str!("../js/jsx-runtime.js")),
];

const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

pub(crate) struct Sources {
  dir: Option<PathBuf>,
  embedded: HashMap<String, String>,
}

impl Sources {
  pub(crate) fn new(dir: Option<PathBuf>, embedded: HashMap<String, String>) -> Self {
    Self { dir, embedded }
  }

  fn exists(&self, name: &str) -> bool {
    self.embedded.contains_key(name) || self.dir.as_ref().is_some_and(|dir| dir.join(name).is_file())
  }

  fn read(&self, name: &str) -> Result<String, String> {
    if let Some(source) = self.embedded.get(name) {
      return Ok(source.clone());
    }
    let Some(dir) = &self.dir else {
      return Err("there is no module folder (Runtime::modules) and no module of that name (Runtime::module)".into());
    };
    std::fs::read_to_string(dir.join(name)).map_err(|error| format!("{}: {error}", dir.join(name).display()))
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

fn is_builtin(name: &str) -> bool {
  BUILTIN.iter().any(|(builtin, _)| *builtin == name)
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
    let base = if is_builtin(base) { "" } else { base };
    let joined =
      join(base, name).ok_or_else(|| Error::new_resolving_message(base, name, "it leaves the module folder"))?;
    self
      .sources
      .find(&joined)
      .ok_or_else(|| Error::new_resolving_message(base, name, "no such module"))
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
    if let Some((_, source)) = BUILTIN.iter().find(|(builtin, _)| *builtin == name) {
      return Module::declare(ctx.clone(), name, *source);
    }
    let source = self
      .sources
      .read(name)
      .map_err(|why| Error::new_loading_message(name, why))?;
    let code = compile(name, source).map_err(|why| Error::new_loading_message(name, why))?;
    Module::declare(ctx.clone(), name, code)
  }
}

fn needs_compiling(name: &str) -> bool {
  [".tsx", ".ts", ".jsx", ".mts", ".cts"]
    .iter()
    .any(|extension| name.ends_with(extension))
}

#[cfg(feature = "compiler")]
fn compile(name: &str, source: String) -> Result<String, String> {
  if needs_compiling(name) {
    crate::compile::compile(name, &source).map(|compiled| compiled.code)
  } else {
    Ok(source)
  }
}

#[cfg(not(feature = "compiler"))]
fn compile(name: &str, source: String) -> Result<String, String> {
  if needs_compiling(name) {
    Err("TypeScript and JSX need lurq_js's feature `compiler`; without it, only JavaScript loads".into())
  } else {
    Ok(source)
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
