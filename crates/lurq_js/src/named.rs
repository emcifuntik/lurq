//! A component by the name it is registered under: `<Dynamic name>` in JSX, [`Js::named`](crate::Js::named) in Rust
//! (design/js-bindings.md §4.6). It renders what is registered there now, a JS component of any engine or a Rust one,
//! and its fallback while nothing is; it renders again when the registry changes.
//!
//! Props cross as [`Prop`]s: copied, a function a callback into its own engine, a signal itself. A component
//! registered anew at the name is mounted anew.

use std::sync::Arc;

use lurq::{
  app::{
    component::{Component, IntoComponent},
    ctx::Ctx as LurqCtx,
  },
  components::Column,
  dynamic::DynValue,
  node::Element,
};

use crate::{
  Prop,
  component::{JsComponent, JsProps},
  errors::error_box,
  handles::Handle,
  props::Callback,
  registry::Entry,
  runtime,
};

/// What is drawn while nothing is registered at the name.
#[derive(Clone)]
pub(crate) enum Fallback {
  None,
  /// An element JS described, in the engine of its handle.
  Js(Handle),
  Rust(Arc<dyn Fn() -> Element + Send + Sync>),
}

impl PartialEq for Fallback {
  fn eq(&self, other: &Self) -> bool {
    match (self, other) {
      (Self::None, Self::None) => true,
      (Self::Js(a), Self::Js(b)) => a.id() == b.id() && a.engine() == b.engine(),
      (Self::Rust(a), Self::Rust(b)) => Arc::ptr_eq(a, b),
      _ => false,
    }
  }
}

/// Which registering a `Dynamic` renders: what is at a name, or one entry (of an extension point).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
  Name(Arc<str>),
  Entry(u64),
}

/// What a component by its name is given.
#[derive(Clone, PartialEq)]
pub struct NamedProps {
  target: Target,
  props: Vec<(Arc<str>, Prop)>,
  fallback: Fallback,
  /// The engine that asks: what it may see of the registry.
  viewer: u32,
}

impl NamedProps {
  pub(crate) fn new(target: Target, props: Vec<(Arc<str>, Prop)>, fallback: Fallback, viewer: u32) -> Self {
    Self {
      target,
      props,
      fallback,
      viewer,
    }
  }

  fn label(&self) -> String {
    match &self.target {
      Target::Name(name) => name.to_string(),
      Target::Entry(seq) => format!("entry #{seq}"),
    }
  }
}

impl lurq::app::component::DevtoolsInspectable for NamedProps {
  fn inspect(&self, formatter: &mut lurq::app::component::DevtoolsFormatter<'_>) {
    formatter.field_display("name", &self.label());
    for (name, prop) in &self.props {
      formatter.field_debug(name.to_string(), prop);
    }
  }
}

/// The Rust component that renders what is registered at a name.
pub struct NamedComponent;

impl Component for NamedComponent {
  type Props = NamedProps;

  fn create(_ctx: &mut LurqCtx) -> Self {
    NamedComponent
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let props = ctx.props::<NamedProps>().clone();
    let label = props.label();
    let found = match &props.target {
      Target::Name(name) => runtime::lookup(props.viewer, name),
      Target::Entry(seq) => runtime::registry().and_then(|registry| registry.entry(*seq).map(|entry| (*seq, entry))),
    };
    match found {
      Some((seq, Entry::Js(component))) => Element::component_keyed::<JsComponent>(
        format!("{label}#{seq}"),
        JsProps::named(component, props.props.clone()),
      ),
      Some((seq, Entry::Rust(build))) => match build(Prop::Map(props.props.clone()), Some(format!("{label}#{seq}"))) {
        Ok(element) => element,
        Err(why) => error_box(&format!("<{label}>"), &why),
      },
      None => fallback(&label, &props.fallback),
    }
  }
}

fn fallback(label: &str, fallback: &Fallback) -> Element {
  match fallback {
    Fallback::None => Column::new().into(),
    Fallback::Rust(make) => make(),
    Fallback::Js(described) => {
      let made = runtime::with_handle(described, |engine, ctx| {
        let tree = engine.handles.get(&ctx, described);
        crate::elements::element(engine, &ctx, &tree)
      });
      match made
        .map_err(|unavailable| unavailable.to_string())
        .and_then(|made| made)
      {
        Ok(element) => element,
        Err(why) => error_box(&format!("<{label}>'s fallback"), &why),
      }
    }
  }
}

/// A component by the name it is registered under, placed from Rust: what [`Js::named`](crate::Js::named) makes.
///
/// ```no_run
/// use lurq::components::Text;
///
/// lurq_js::Js::named("notes.panel")
///   .prop("userId", 7)
///   .fallback(|| Text::new("No notes plugin").into());
/// ```
#[derive(Clone)]
pub struct JsNamed {
  name: Arc<str>,
  key: Option<Arc<str>>,
  props: Vec<(Arc<str>, Prop)>,
  fallback: Fallback,
}

impl JsNamed {
  pub(crate) fn new(name: &str) -> Self {
    Self {
      name: name.into(),
      key: None,
      props: Vec::new(),
      fallback: Fallback::None,
    }
  }

  /// What tells it from its siblings when they reorder.
  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  /// `props.<name>`, as [`Js::prop`](crate::Js::prop).
  pub fn prop(mut self, name: impl Into<Arc<str>>, value: impl Into<Prop>) -> Self {
    let name = name.into();
    self.props.retain(|(given, _)| *given != name);
    self.props.push((name, value.into()));
    self
  }

  /// `props.<name>`: this signal, as [`Js::signal`](crate::Js::signal).
  pub fn signal(self, name: impl Into<Arc<str>>, signal: impl Into<crate::JsSignal>) -> Self {
    self.prop(name, Prop::Signal(signal.into()))
  }

  /// `props.<name>`: a function that calls `f`, as [`Js::on`](crate::Js::on).
  pub fn on(self, name: impl Into<Arc<str>>, f: impl Fn(DynValue) + Send + Sync + 'static) -> Self {
    self.prop(
      name,
      Prop::Callback(Callback::new(move |value| {
        f(value);
        DynValue::Null
      })),
    )
  }

  /// What is drawn while nothing is registered at the name.
  pub fn fallback(mut self, make: impl Fn() -> Element + Send + Sync + 'static) -> Self {
    self.fallback = Fallback::Rust(Arc::new(make));
    self
  }
}

impl IntoComponent for JsNamed {
  type Component = NamedComponent;

  fn into_props(self) -> NamedProps {
    NamedProps::new(Target::Name(self.name), self.props, self.fallback, runtime::MAIN)
  }

  fn component_key(&self) -> Option<Arc<str>> {
    self.key.clone()
  }
}
