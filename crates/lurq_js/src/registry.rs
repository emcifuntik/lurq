//! The registry: the components the app, its modules and its plugins register by name, and the extension points the
//! app opens to many (design/js-bindings.md §4.6). It changes while the app runs; a lurq signal says when, so what
//! looked a name up in a render (`<Dynamic>`, `Js::named`, `registry.component`) renders again.
//!
//! A name has one owner, and only its owner replaces or removes it. An extension point is a name the app opened: every
//! owner adds to it, its entries are listed in the order they came, and an owner's go with it. A plugin registers
//! under its own name (`acme.*`) and in the points it was granted, and sees nothing else.

use std::{
  cell::{Cell, RefCell},
  collections::{HashMap, HashSet},
  sync::Arc,
};

use lurq::core::Signal;

use crate::{given::Build, handles::Handle};

/// Who registered a name: the app, a module it loaded, or a plugin (by its engine).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Owner {
  App,
  Module(u64),
  Plugin(u32),
}

/// A component registered by name: a JS component (in the engine of its handle) or a Rust one.
#[derive(Clone)]
pub(crate) enum Entry {
  Js(Handle),
  Rust(Build),
}

#[derive(Clone)]
struct Registered {
  owner: Owner,
  entry: Entry,
  /// Which registering this is: what an entry is told from another by, and its place in a point.
  seq: u64,
}

/// What a plugin may reach of the registry: its own names and the points it was granted.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rules {
  pub(crate) prefix: String,
  pub(crate) points: HashSet<String>,
}

pub(crate) struct Registry {
  names: RefCell<HashMap<Arc<str>, Registered>>,
  points: RefCell<HashMap<Arc<str>, Vec<Registered>>>,
  plugins: RefCell<HashMap<u32, Rules>>,
  next: Cell<u64>,
  changed: Signal<u64>,
}

impl Default for Registry {
  fn default() -> Self {
    Self {
      names: RefCell::default(),
      points: RefCell::default(),
      plugins: RefCell::default(),
      next: Cell::new(0),
      changed: Signal::new(0),
    }
  }
}

/// What an owner is called in an error.
pub(crate) fn describe(owner: &Owner) -> String {
  match owner {
    Owner::App => "the app".into(),
    Owner::Module(id) => format!("module #{id}"),
    Owner::Plugin(engine) => crate::runtime::plugin_name(*engine).unwrap_or_else(|| "a plugin".into()),
  }
}

impl Registry {
  fn changed(&self) {
    self.changed.update(|version| *version += 1);
  }

  /// Reads the version, so that a render that looks names up renders again when they change.
  fn track(&self) {
    let _ = self.changed.get();
  }

  /// Says that what is registered changed: what the app gives went away.
  pub(crate) fn touch(&self) {
    self.changed();
  }

  /// The app opens `name` to many owners.
  pub(crate) fn open_point(&self, name: &str) {
    self.points.borrow_mut().entry(name.into()).or_default();
    self.changed();
  }

  pub(crate) fn set_rules(&self, plugin: u32, rules: Rules) {
    self.plugins.borrow_mut().insert(plugin, rules);
  }

  /// Whether `owner` may register at `name`.
  fn may_register(&self, owner: &Owner, name: &str) -> Result<(), String> {
    let Owner::Plugin(engine) = owner else {
      return Ok(());
    };
    let plugins = self.plugins.borrow();
    let rules = plugins.get(engine).cloned().unwrap_or_default();
    if name.starts_with(&rules.prefix) || rules.points.contains(name) {
      Ok(())
    } else {
      Err(format!(
        "{name} is not the plugin's to register: its names begin with {:?}, and it was granted the points {:?}",
        rules.prefix,
        rules.points.iter().collect::<Vec<_>>()
      ))
    }
  }

  /// Whether `viewer` (an engine) sees `name`.
  pub(crate) fn sees(&self, viewer: u32, name: &str) -> bool {
    if crate::runtime::is_main(viewer) {
      return true;
    }
    let plugins = self.plugins.borrow();
    plugins
      .get(&viewer)
      .is_some_and(|rules| name.starts_with(&rules.prefix) || rules.points.contains(name))
  }

  /// Registers `entry` at `name` for `owner`: added to a point, or put in place of what the owner had there.
  pub(crate) fn register(&self, name: &str, owner: Owner, entry: Entry) -> Result<u64, String> {
    self.may_register(&owner, name)?;
    let seq = self.next.get() + 1;
    self.next.set(seq);
    let registered = Registered {
      owner: owner.clone(),
      entry,
      seq,
    };
    let in_point = match self.points.borrow_mut().get_mut(name) {
      Some(point) => {
        point.push(registered.clone());
        true
      }
      None => false,
    };
    if in_point {
      self.changed();
      return Ok(seq);
    }
    {
      let mut names = self.names.borrow_mut();
      if let Some(old) = names.get(name)
        && old.owner != owner
      {
        return Err(format!("{name} is registered by {}", describe(&old.owner)));
      }
      names.insert(name.into(), registered);
    }
    self.changed();
    Ok(seq)
  }

  /// Removes what `owner` registered at `name`: the name, or its entries in a point. Whether anything was removed.
  pub(crate) fn unregister(&self, name: &str, owner: &Owner) -> bool {
    let removed = if let Some(point) = self.points.borrow_mut().get_mut(name) {
      let before = point.len();
      point.retain(|entry| entry.owner != *owner);
      before != point.len()
    } else {
      let mut names = self.names.borrow_mut();
      if names.get(name).is_some_and(|old| old.owner == *owner) {
        names.remove(name);
        true
      } else {
        false
      }
    };
    if removed {
      self.changed();
    }
    removed
  }

  /// Removes every JS component of the engine `engine`: what goes when it stops (a reload of the app's modules).
  pub(crate) fn remove_engine(&self, engine: u32) {
    let of_engine =
      |registered: &Registered| matches!(&registered.entry, Entry::Js(handle) if handle.engine() == engine);
    self.names.borrow_mut().retain(|_, registered| !of_engine(registered));
    for point in self.points.borrow_mut().values_mut() {
      point.retain(|registered| !of_engine(registered));
    }
    self.changed();
  }

  /// Removes everything `owner` registered: what goes when a module or a plugin is unloaded.
  pub(crate) fn remove_owner(&self, owner: &Owner) {
    self.names.borrow_mut().retain(|_, entry| entry.owner != *owner);
    for point in self.points.borrow_mut().values_mut() {
      point.retain(|entry| entry.owner != *owner);
    }
    self
      .plugins
      .borrow_mut()
      .retain(|engine, _| Owner::Plugin(*engine) != *owner);
    self.changed();
  }

  /// The component at `name`, as `viewer` sees it: its entry and which registering it is.
  pub(crate) fn lookup(&self, viewer: u32, name: &str) -> Option<(u64, Entry)> {
    self.track();
    if !self.sees(viewer, name) {
      return None;
    }
    self
      .names
      .borrow()
      .get(name)
      .map(|registered| (registered.seq, registered.entry.clone()))
  }

  /// The entry registered as `seq`, wherever it is.
  pub(crate) fn entry(&self, seq: u64) -> Option<Entry> {
    self.track();
    let names = self.names.borrow();
    let points = self.points.borrow();
    names
      .values()
      .chain(points.values().flatten())
      .find(|registered| registered.seq == seq)
      .map(|registered| registered.entry.clone())
  }

  /// Every entry of the point, in the order they came, as `viewer` sees them; nothing for a point that is not open.
  pub(crate) fn list(&self, viewer: u32, point: &str) -> Vec<(u64, Entry)> {
    self.track();
    if !self.sees(viewer, point) {
      return Vec::new();
    }
    self.points.borrow().get(point).map_or_else(Vec::new, |entries| {
      entries
        .iter()
        .map(|registered| (registered.seq, registered.entry.clone()))
        .collect()
    })
  }
}
