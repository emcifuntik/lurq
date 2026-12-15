//! A JS component in a Rust tree (design/js-bindings.md §4.2), and the one Rust component every JS component is (§2).

use std::sync::Arc;

use lurq::{
  app::{
    component::{Component, DevtoolsFormatter, DevtoolsInspectable, IntoComponent},
    ctx::Ctx as LurqCtx,
  },
  dynamic::DynValue,
  node::Element,
};
use rquickjs::{Ctx, Function, Module, Object, Value};

use crate::{
  errors::{describe, error_box},
  handles::Handle,
  modules::normalize_name,
  native,
  owner::{self, Owner},
  props::{self, Callback, Prop},
  runtime::{self, Engine},
  signals::JsSignal,
};

/// A component written in JS, placed in a Rust tree as any element is:
///
/// ```no_run
/// use lurq::components::{Column, Text};
///
/// # let user_id = 7;
/// # let theme = lurq::core::Signal::new(String::from("dark"));
/// Column::new()
///   .child(Text::new("Written in Rust"))
///   .child(
///     lurq_js::Js::new("settings.tsx", "Settings")
///       .prop("userId", user_id)
///       .signal("theme", theme.clone())
///       .on("saved", |note| println!("saved {note:?}")),
///   );
/// ```
///
/// It is placed by a component's render, as any component an element declares is: a tree set with `Tree::set_root`
/// has no component to mount it in, and shows nothing there.
///
/// `module` is the module's name in the app's module folder (see [`Runtime::modules`](crate::Runtime::modules)) and
/// `export` the name it exports the component by (`"default"` for its default export). The app installs a
/// [`Runtime`](crate::Runtime) first. If the module does not load, the export is not a component or the component
/// throws, the component draws what went wrong in its place and the rest of the app goes on.
///
/// It renders again when its props change, as a Rust component does: a value that changed, another signal, another
/// callback (a closure made anew in each render of the parent is another callback each time).
#[derive(Clone, Debug, PartialEq)]
pub struct Js {
  module: Arc<str>,
  export: Arc<str>,
  key: Option<Arc<str>>,
  props: Vec<(Arc<str>, Prop)>,
}

impl Js {
  pub fn new(module: &str, export: &str) -> Self {
    Self {
      module: normalize_name(module).into(),
      export: export.into(),
      key: None,
      props: Vec::new(),
    }
  }

  /// The component registered under `name` (`register("notes.panel", Panel)` in JS, or a plugin's), whatever module
  /// or plugin it is in: it renders what is there now, and its fallback while nothing is.
  pub fn named(name: &str) -> crate::named::JsNamed {
    crate::named::JsNamed::new(name)
  }

  /// What tells it from its siblings when they reorder, as a Rust component's key does.
  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  /// `props.<name>` in JS: a value, a list, an object ([`Prop`]).
  pub fn prop(mut self, name: impl Into<Arc<str>>, value: impl Into<Prop>) -> Self {
    let name = name.into();
    self.props.retain(|(given, _)| *given != name);
    self.props.push((name, value.into()));
    self
  }

  /// `props.<name>` in JS: this signal, not a copy. JS reads it with `get()` and sets it with `set(..)`; a change on
  /// either side renders whoever read it.
  pub fn signal(self, name: impl Into<Arc<str>>, signal: impl Into<JsSignal>) -> Self {
    self.prop(name, Prop::Signal(signal.into()))
  }

  /// `props.<name>` in JS: a function that calls `f` with its first argument (an object's keys in lurq's snake case).
  pub fn on(self, name: impl Into<Arc<str>>, f: impl Fn(DynValue) + Send + Sync + 'static) -> Self {
    self.prop(
      name,
      Prop::Callback(Callback::new(move |value| {
        f(value);
        DynValue::Null
      })),
    )
  }
}

impl IntoComponent for Js {
  type Component = JsHost;

  fn into_props(self) -> JsProps {
    JsProps {
      source: Source::Module {
        module: self.module,
        export: self.export,
      },
      given: Given::Rust(self.props),
    }
  }

  fn component_key(&self) -> Option<Arc<str>> {
    self.key.clone()
  }
}

/// What a JS component is given: which component, and its props.
#[derive(Clone, Debug)]
pub struct JsProps {
  source: Source,
  given: Given,
}

#[derive(Clone, Debug)]
enum Source {
  /// An export of a module, placed from Rust.
  Module { module: Arc<str>, export: Arc<str> },
  /// A component function, placed from JSX.
  Function(Handle),
}

impl Source {
  /// The engine its component runs in: the app's for a module placed from Rust, its function's otherwise.
  fn engine(&self) -> u32 {
    match self {
      Self::Module { .. } => runtime::MAIN,
      Self::Function(component) => component.engine(),
    }
  }
}

#[derive(Clone, Debug)]
enum Given {
  Rust(Vec<(Arc<str>, Prop)>),
  Js(Handle),
}

impl JsProps {
  pub(crate) fn from_jsx(component: Handle, props: Handle) -> Self {
    Self {
      source: Source::Function(component),
      given: Given::Js(props),
    }
  }

  /// A component registered by name, given props copied from wherever they come.
  pub(crate) fn named(component: Handle, props: Vec<(Arc<str>, Prop)>) -> Self {
    Self {
      source: Source::Function(component),
      given: Given::Rust(props),
    }
  }
}

impl PartialEq for JsProps {
  fn eq(&self, other: &Self) -> bool {
    let same_source = match (&self.source, &other.source) {
      (Source::Module { module: a, export: x }, Source::Module { module: b, export: y }) => a == b && x == y,
      (Source::Function(a), Source::Function(b)) => a.id() == b.id() || same_js(a, b, false),
      _ => false,
    };
    same_source
      && match (&self.given, &other.given) {
        (Given::Rust(a), Given::Rust(b)) => a == b,
        (Given::Js(a), Given::Js(b)) => a.id() == b.id() || same_js(a, b, true),
        _ => false,
      }
  }
}

/// Whether two JS values are the same (`Object.is`), or `shallow`ly equal objects.
fn same_js(a: &Handle, b: &Handle, shallow: bool) -> bool {
  if a.engine() != b.engine() {
    return false;
  }
  runtime::with_handle(a, |engine, ctx| {
    let (a, b) = (engine.handles.get(&ctx, a), engine.handles.get(&ctx, b));
    if shallow {
      engine
        .internal(&ctx, "shallowEqual")
        .call::<_, bool>((a, b))
        .unwrap_or(false)
    } else {
      a == b
    }
  })
  .unwrap_or(false)
}

impl DevtoolsInspectable for JsProps {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    match &self.source {
      Source::Module { module, export } => {
        formatter.field_display("module", module);
        formatter.field_display("export", export);
      }
      Source::Function(component) => formatter.field_display("component", &format!("#{}", component.id())),
    }
    if let Given::Rust(props) = &self.given {
      for (name, prop) in props {
        formatter.field_debug(name.to_string(), prop);
      }
    }
  }
}

/// What a JS component placed from Rust stands in: it mounts the component anew each time the app's modules are loaded
/// again (hot reload, [`reload`](crate::reload)), so that its code is the new code.
pub struct JsHost {
  tag: Arc<str>,
}

impl Component for JsHost {
  type Props = JsProps;

  fn create(ctx: &mut LurqCtx) -> Self {
    // The app's cache of queries, where it gives none: what `ctx.query` keeps its data in.
    #[cfg(feature = "query")]
    if ctx.use_context::<lurq::query::QueryClient>().is_none() {
      ctx.provide(lurq::query::QueryClient::new());
    }
    let tag = match &ctx.props::<JsProps>().source {
      Source::Module { export, .. } => export.clone(),
      Source::Function(_) => Arc::from("JsHost"),
    };
    JsHost { tag }
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let props = ctx.props::<JsProps>().clone();
    // Read in the render: a reload renders it again, and the new key mounts the component anew.
    let generation = runtime::generation();
    Element::component_keyed::<JsComponent>(format!("load {generation}"), props)
  }

  fn tag_name(&self) -> Option<Arc<str>> {
    Some(self.tag.clone())
  }
}

/// The Rust component that runs a JS component: its `create` makes the component's instance in JS, its `render`
/// calls the instance's render with the current props.
pub struct JsComponent {
  name: String,
  instance: Result<Instance, String>,
  /// What errors below a JS `ErrorBoundary` go to.
  boundary: Option<native::Boundary>,
  /// What its handlers, effects and timers hold: where what they throw is shown.
  owner: Owner,
  /// The engine it runs in.
  engine: u32,
  /// Its name in JS: the function's, `component({ name })`'s, or the export's.
  tag: Option<Arc<str>>,
}

struct Instance {
  handle: Handle,
  after_layout: bool,
}

impl Component for JsComponent {
  type Props = JsProps;

  fn create(ctx: &mut LurqCtx) -> Self {
    let props = ctx.props::<JsProps>().clone();
    let mut name = place(&props.source, None);
    let mut tag: Option<Arc<str>> = match &props.source {
      Source::Module { export, .. } => Some(export.clone()),
      Source::Function(_) => None,
    };
    let boundary = ctx.use_context::<native::Boundary>();
    let engine = props.source.engine();
    runtime::component_made(engine);
    let owner = Owner::new(name.clone(), ctx.signal(None), boundary.clone(), engine);
    let instance = owner::within(Some(&owner), || {
      native::creating(ctx, || {
        runtime::with_engine(props.source.engine(), |engine, js| {
          let component = component(engine, &js, &props.source)?;
          let called: Option<String> = component.get::<_, Option<String>>("name").ok().flatten();
          if let Some(called) = called.as_deref().filter(|called| !called.is_empty()) {
            tag = Some(called.into());
          }
          name = place(&props.source, called);
          let given = given(engine, &js, &props.given)?;
          let instance: Object = engine
            .internal(&js, "instantiate")
            .call((component, given))
            .map_err(|error| describe(&js, error))?;
          let after_layout = instance.get::<_, bool>("hasAfterLayout").unwrap_or(false);
          Ok(Instance {
            handle: engine.handles.save(instance.into_value()),
            after_layout,
          })
        })
        .map_err(|unavailable| unavailable.to_string())
        .and_then(|made| made)
      })
    });
    owner.set_place(name.clone());
    let component = Self {
      name,
      instance,
      boundary,
      owner,
      engine,
      tag,
    };
    if let Err(why) = &component.instance {
      component.report(why);
    }
    component
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let instance = match &self.instance {
      Ok(instance) => instance,
      Err(why) => return error_box(&self.name, why),
    };
    if let Some(why) = self.owner.failed() {
      return error_box(&self.name, &why);
    }
    let props = ctx.props::<JsProps>().clone();
    let outcome = owner::within(Some(&self.owner), || {
      native::rendering(ctx, || {
        runtime::with_handle(&instance.handle, |engine, js| {
          let given = given(engine, &js, &props.given)?;
          let tree = method(engine, &js, &instance.handle, "render", (given,))?;
          crate::elements::element(engine, &js, &tree)
        })
      })
    });
    match outcome
      .map_err(|unavailable| unavailable.to_string())
      .and_then(|made| made)
    {
      Ok(element) => element,
      Err(why) => {
        self.report(&why);
        error_box(&self.name, &why)
      }
    }
  }

  fn on_mounted(&self) {
    self.lifecycle("mounted");
  }

  fn tag_name(&self) -> Option<Arc<str>> {
    self.tag.clone()
  }

  fn on_unmounted(&self) {
    self.lifecycle("unmounted");
  }

  fn after_layout(&self) {
    if matches!(&self.instance, Ok(instance) if instance.after_layout) {
      self.lifecycle("afterLayout");
    }
  }
}

impl JsComponent {
  /// Tells what went wrong: to the `ErrorBoundary` above, or the log.
  fn report(&self, why: &str) {
    runtime::tell_plugin_error(self.engine, &format!("{}: {why}", self.name));
    match &self.boundary {
      Some(boundary) if boundary.catch(&self.name, why) => {}
      _ => tracing::error!(target: "lurq_js", "{}: {why}", self.name),
    }
  }

  fn lifecycle(&self, name: &str) {
    let Ok(instance) = &self.instance else { return };
    let outcome = owner::within(Some(&self.owner), || {
      runtime::with_handle(&instance.handle, |engine, js| {
        method(engine, &js, &instance.handle, name, ()).map(drop)
      })
    });
    if let Ok(Err(why)) = outcome {
      owner::threw(Some(&self.owner), name, &why);
    }
  }
}

impl Drop for JsComponent {
  fn drop(&mut self) {
    self.owner.unmounted();
    runtime::component_dropped(self.engine);
  }
}

fn place(source: &Source, name: Option<String>) -> String {
  match source {
    Source::Module { module, export } => format!("{module} \u{203a} {export}"),
    Source::Function(_) => format!(
      "<{}>",
      name
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "component".into())
    ),
  }
}

/// The component function a source stands for.
fn component<'js>(engine: &Engine, ctx: &Ctx<'js>, source: &Source) -> Result<Function<'js>, String> {
  let component = match source {
    Source::Module { module, export } => {
      let namespace: Object = Module::import(ctx, module.as_ref())
        .and_then(|promise| promise.finish::<Object>())
        .map_err(|error| describe(ctx, error))?;
      let component: Value = namespace.get(export.as_ref()).map_err(|error| describe(ctx, error))?;
      if !component.is_function() {
        return Err(format!("the module exports no component (a function) named {export}"));
      }
      component
    }
    Source::Function(component) => engine.handles.get(ctx, component),
  };
  component
    .into_function()
    .ok_or_else(|| "a component is a function".into())
}

/// The props object a component is given.
fn given<'js>(engine: &Engine, ctx: &Ctx<'js>, given: &Given) -> Result<Value<'js>, String> {
  match given {
    Given::Rust(props) => props::object(ctx, props)
      .map(Object::into_value)
      .map_err(|error| describe(ctx, error)),
    Given::Js(props) => Ok(engine.handles.get(ctx, props)),
  }
}

/// Calls the method `name` of the JS object `this`.
fn method<'js>(
  engine: &Engine,
  ctx: &Ctx<'js>,
  this: &Handle,
  name: &str,
  args: impl rquickjs::function::IntoArgs<'js>,
) -> Result<Value<'js>, String> {
  let this = engine.handles.get(ctx, this);
  let function: Function = this
    .as_object()
    .and_then(|object| object.get(name).ok())
    .ok_or_else(|| format!("the instance has no {name}"))?;
  function.call(args).map_err(|error| describe(ctx, error))
}
