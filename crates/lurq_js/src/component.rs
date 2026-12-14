//! A JS component in a Rust tree (design/js-bindings.md §4.2), and the one Rust component every JS component is (§2).

use std::sync::{Arc, Mutex};

use lurq::{
  app::{
    component::{Component, DevtoolsFormatter, DevtoolsInspectable, IntoComponent},
    ctx::Ctx as LurqCtx,
  },
  components::Text,
  node::Element,
};
use rquickjs::{Ctx, Function, Module, Object, Value};

use crate::{
  handles::JsRef,
  modules::normalize_name,
  runtime::{self, Engine},
};

/// A component written in JS, placed in a Rust tree as any element is:
///
/// ```no_run
/// use lurq::components::{Column, Text};
///
/// Column::new()
///   .child(Text::new("Written in Rust"))
///   .child(lurq_js::Js::new("counter.tsx", "Counter"));
/// ```
///
/// It is placed by a component's render, as any component an element declares is: a tree set with `Tree::set_root`
/// has no component to mount it in, and shows nothing there.
///
/// `module` is the module's name in the app's module folder (see [`Runtime::modules`](crate::Runtime::modules)) and
/// `export` the name it exports the component by (`"default"` for its default export). The app installs a
/// [`Runtime`](crate::Runtime) first. If the module does not load, the export is not a component or the component
/// throws, the component draws what went wrong in its place and the rest of the app goes on.
#[derive(Clone, Debug, PartialEq)]
pub struct Js {
  module: Arc<str>,
  export: Arc<str>,
  key: Option<Arc<str>>,
}

impl Js {
  pub fn new(module: &str, export: &str) -> Self {
    Self {
      module: normalize_name(module).into(),
      export: export.into(),
      key: None,
    }
  }

  /// What tells it from its siblings when they reorder, as a Rust component's key does.
  pub fn key(mut self, key: impl Into<Arc<str>>) -> Self {
    self.key = Some(key.into());
    self
  }

  fn place(&self) -> String {
    format!("{} \u{203a} {}", self.module, self.export)
  }
}

impl DevtoolsInspectable for Js {
  fn inspect(&self, formatter: &mut DevtoolsFormatter<'_>) {
    formatter.field_display("module", &self.module);
    formatter.field_display("export", &self.export);
  }
}

impl IntoComponent for Js {
  type Component = JsComponent;

  fn into_props(self) -> Js {
    self
  }

  fn component_key(&self) -> Option<Arc<str>> {
    self.key.clone()
  }
}

/// The Rust component that runs a JS component: its `create` calls the JS function, its `render` the render it gave.
pub struct JsComponent {
  render: Render,
}

enum Render {
  /// The closure form: what `create` returned is the render (§3.3.1).
  Closure(JsRef),
  /// A function that returned a tree: it is the render, called each time; the tree of its first call is the first
  /// render's.
  Stateless {
    export: JsRef,
    first: Mutex<Option<JsRef>>,
  },
  Failed(String),
}

impl Component for JsComponent {
  type Props = Js;

  fn create(ctx: &mut LurqCtx) -> Self {
    let js = ctx.props::<Js>().clone();
    let render = match runtime::with(|engine, ctx| create(engine, &ctx, &js)) {
      Ok(Ok(render)) => render,
      Ok(Err(why)) => Render::Failed(format!("{}: {why}", js.place())),
      Err(unavailable) => Render::Failed(format!("{}: {unavailable}", js.place())),
    };
    if let Render::Failed(why) = &render {
      tracing::error!(target: "lurq_js", "{why}");
    }
    Self { render }
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let js = ctx.props::<Js>().clone();
    let outcome = match &self.render {
      Render::Failed(why) => return failure(why),
      Render::Closure(render) => runtime::with(|engine, ctx| {
        let render = engine.handles.get(&ctx, render);
        let tree = call(&ctx, &render, (props(&ctx)?,))?;
        crate::elements::element(engine, &ctx, &tree)
      }),
      Render::Stateless { export, first } => runtime::with(|engine, ctx| {
        let first = first.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take();
        let tree = match first {
          Some(first) => engine.handles.get(&ctx, &first),
          None => call(
            &ctx,
            &engine.handles.get(&ctx, export),
            (component_ctx(&ctx)?, props(&ctx)?),
          )?,
        };
        crate::elements::element(engine, &ctx, &tree)
      }),
    };
    match outcome {
      Ok(Ok(element)) => element,
      Ok(Err(why)) => {
        let why = format!("{}: {why}", js.place());
        tracing::error!(target: "lurq_js", "{why}");
        failure(&why)
      }
      Err(unavailable) => failure(&format!("{}: {unavailable}", js.place())),
    }
  }
}

fn create(engine: &Engine, ctx: &Ctx<'_>, js: &Js) -> Result<Render, String> {
  let namespace: Object = Module::import(ctx, js.module.as_ref())
    .and_then(|promise| promise.finish::<Object>())
    .map_err(|error| describe(ctx, error))?;
  let export: Value = namespace
    .get(js.export.as_ref())
    .map_err(|error| describe(ctx, error))?;
  if !export.is_function() {
    return Err(format!(
      "the module exports no component (a function) named {}",
      js.export
    ));
  }
  let made = call(ctx, &export, (component_ctx(ctx)?, props(ctx)?))?;
  Ok(if made.is_function() {
    Render::Closure(engine.handles.save(made))
  } else {
    Render::Stateless {
      export: engine.handles.save(export),
      first: Mutex::new(Some(engine.handles.save(made))),
    }
  })
}

/// What a component's `ctx` is. Its methods come with stage 3 (design/js-bindings.md §3.3.4).
fn component_ctx<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>, String> {
  Object::new(ctx.clone()).map_err(|error| describe(ctx, error))
}

/// A component's props. From Rust they come with stage 3 (`Js::prop`, design/js-bindings.md §4.2).
fn props<'js>(ctx: &Ctx<'js>) -> Result<Object<'js>, String> {
  Object::new(ctx.clone()).map_err(|error| describe(ctx, error))
}

fn call<'js>(
  ctx: &Ctx<'js>,
  function: &Value<'js>,
  args: impl rquickjs::function::IntoArgs<'js>,
) -> Result<Value<'js>, String> {
  let function: &Function = function.as_function().ok_or("a component is a function")?;
  function.call(args).map_err(|error| describe(ctx, error))
}

/// A JS error as a line to show: its message and where it was thrown.
pub(crate) fn describe(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
  if !error.is_exception() {
    return error.to_string();
  }
  let caught = ctx.catch();
  match caught.as_exception() {
    Some(exception) => {
      let message = exception.message().unwrap_or_default();
      match exception.stack().filter(|stack| !stack.trim().is_empty()) {
        Some(stack) => format!("{message}\n{}", stack.trim_end()),
        None => message,
      }
    }
    None => format!("threw {}", show(&caught)),
  }
}

fn show(value: &Value<'_>) -> String {
  value
    .as_string()
    .and_then(|text| text.to_string().ok())
    .or_else(|| value.as_number().map(|number| number.to_string()))
    .unwrap_or_else(|| format!("{:?}", value.type_of()))
}

/// What the component draws in its place when it cannot draw itself. The error box of design/js-bindings.md §3.8
/// takes its place in stage 5.
fn failure(why: &str) -> Element {
  Text::new(why).foreground("#b91c1c").into()
}
