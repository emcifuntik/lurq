//! What an app gives JS through its [`Runtime`](crate::Runtime): functions, objects, classes and components, made
//! into JS when QuickJS starts and imported from the module `"app"` (design/js-bindings.md §4.3, §4.5).

use std::{
  any::{Any, TypeId},
  cell::RefCell,
  collections::HashMap,
  panic::{AssertUnwindSafe, catch_unwind},
  rc::Rc,
  sync::Arc,
};

use lurq::{app::component::Component, node::Element};
use rquickjs::{Array, Class, Ctx, Exception, Function, JsLifetime, Object, Value, class::Trace, function::Rest};

use crate::{
  JsInstance, JsRefError, Prop,
  bridge::{__private::MemberKind, Declarations, FromJs, JsClass, JsMethods, Reply, Thrown, panic_text},
  handles::{Handle, Handles},
  props, runtime,
};

pub(crate) type Call = Rc<dyn Fn(Vec<Prop>) -> Result<Reply, Thrown>>;
/// Makes what JS gets, and for a Rust type's value the function that makes an instance of it (`wrap`).
type Make = Rc<dyn for<'js> Fn(&Ctx<'js>, &str) -> rquickjs::Result<(Value<'js>, Option<Function<'js>>)>>;
type Types = Rc<dyn Fn(&mut Declarations, &str) -> String>;
pub(crate) type Build = Rc<dyn Fn(Prop, Option<String>) -> Result<Element, String>>;

/// One thing the app gives, under its name.
pub(crate) struct Given {
  pub(crate) name: String,
  make: Make,
  types: Types,
  /// The Rust type of an object or a class, and whether it is a class.
  native: Option<(TypeId, bool)>,
}

impl Given {
  pub(crate) fn function(name: String, call: Call, types: Types) -> Self {
    Self {
      name,
      make: Rc::new(move |ctx, name| function_to_js(ctx, name, call.clone()).map(|f| (f.into_value(), None))),
      types,
      native: None,
    }
  }

  pub(crate) fn object<T: JsMethods>(name: String, value: T) -> Self {
    let value: Rc<RefCell<T>> = Rc::new(RefCell::new(value));
    Self {
      name,
      make: Rc::new(move |ctx, name| {
        let glue = glue::<T>(ctx, name, false)?;
        let wrap: Function = glue.get("wrap")?;
        let boxed = Class::instance(ctx.clone(), NativeBox::new(value.clone()))?;
        Ok((wrap.call((boxed,))?, Some(wrap)))
      }),
      types: Rc::new(|declarations, name| {
        let members = T::ts_members(declarations)
          .into_iter()
          .filter(|member| !member.starts_with("static ") && !member.starts_with("constructor("))
          .map(|member| format!("    {member}\n"))
          .collect::<String>();
        format!("  export const {name}: {{\n{members}  }}\n")
      }),
      native: Some((TypeId::of::<T>(), false)),
    }
  }

  pub(crate) fn class<T: JsClass>(name: String) -> Self {
    Self {
      name,
      make: Rc::new(|ctx, name| {
        let glue = glue::<T>(ctx, name, true)?;
        Ok((glue.get("C")?, Some(glue.get("wrap")?)))
      }),
      types: Rc::new(|declarations, name| {
        let members = T::ts_members(declarations)
          .into_iter()
          .map(|member| format!("    {member}\n"))
          .collect::<String>();
        format!("  export class {name} {{\n{members}  }}\n")
      }),
      native: Some((TypeId::of::<T>(), true)),
    }
  }

  /// A Rust component JS places as `<Name ..props />`: the name is what the module `"app"` exports, and its props
  /// are taken by `C::Props`'s [`FromJs`].
  pub(crate) fn component<C>(name: String) -> (Self, Build)
  where
    C: Component,
    C::Props: FromJs + Clone,
  {
    let build: Build = Rc::new(|props, key| {
      let props = C::Props::from_js(props).map_err(|mismatch| mismatch.to_string())?;
      Ok(match key {
        Some(key) => Element::component_keyed::<C>(key, props),
        None => Element::component::<C>(props),
      })
    });
    let given = Self {
      name,
      make: Rc::new(|ctx, name| rquickjs::String::from_str(ctx.clone(), name).map(|name| (name.into_value(), None))),
      types: Rc::new(|declarations, name| {
        let props = C::Props::ts(declarations);
        format!("  export const {name}: (props: {props}) => unknown\n")
      }),
      native: None,
    };
    (given, build)
  }

  pub(crate) fn to_js<'js>(&self, ctx: &Ctx<'js>) -> rquickjs::Result<(Value<'js>, Option<Function<'js>>)> {
    (self.make)(ctx, &self.name)
  }

  pub(crate) fn ts(&self, declarations: &mut Declarations) -> String {
    (self.types)(declarations, &self.name)
  }
}

/// A Rust value JS holds: an object the app gave, or an instance of a class. Dropped when JS's collector frees it.
#[derive(Trace, JsLifetime)]
#[rquickjs::class(rename = "NativeValue")]
pub(crate) struct NativeBox {
  #[qjs(skip_trace)]
  value: Rc<dyn Any>,
}

impl NativeBox {
  fn new<T: 'static>(value: Rc<RefCell<T>>) -> Self {
    Self { value }
  }
}

/// The class JS sees over a Rust type's methods: `{ C, wrap }`, `wrap` making an instance of a value that is not made
/// with `new` (an object the app gives).
const GLUE: &str = r#"
(name, construct, members) => {
  const native = Symbol.for("lurq.native")
  const own = (self, what) => {
    const value = self === null || self === undefined ? undefined : self[native]
    if (value === undefined) throw new TypeError(`${what} is called on a ${name}`)
    return value
  }
  const C = construct
    ? { [name]: class { constructor(...args) { Object.defineProperty(this, native, { value: construct(args) }) } } }[name]
    : { [name]: class { constructor() { throw new TypeError(`${name} is given by the app, not made with new`) } } }[name]
  for (const member of members) {
    const what = `${name}.${member.name}`
    if (member.kind === "method") {
      Object.defineProperty(C.prototype, member.name, {
        value: function (...args) { return member.call(own(this, what), args) },
        writable: true,
        configurable: true,
      })
    } else if (member.kind === "static") {
      C[member.name] = (...args) => member.call(undefined, args)
    } else {
      const descriptor = Object.getOwnPropertyDescriptor(C.prototype, member.name) ?? { configurable: true }
      if (member.kind === "get") descriptor.get = function () { return member.call(own(this, what), []) }
      else descriptor.set = function (value) { member.call(own(this, what), [value]) }
      Object.defineProperty(C.prototype, member.name, descriptor)
    }
  }
  const wrap = (value) => {
    const made = Object.create(C.prototype)
    Object.defineProperty(made, native, { value })
    return made
  }
  return { C, wrap }
}
"#;

fn glue<'js, T: JsMethods>(ctx: &Ctx<'js>, name: &str, constructs: bool) -> rquickjs::Result<Object<'js>> {
  let construct = match T::constructor().filter(|_| constructs) {
    Some(constructor) => {
      let what = format!("new {name}");
      Function::new(
        ctx.clone(),
        move |js: Ctx<'js>, args: Vec<Value<'js>>| -> rquickjs::Result<Value<'js>> {
          let arguments = arguments(&js, &what, &args)?;
          match catch_unwind(AssertUnwindSafe(|| constructor(arguments))) {
            Ok(Ok(value)) => {
              Ok(Class::instance(js.clone(), NativeBox::new(Rc::new(RefCell::new(value))))?.into_value())
            }
            Ok(Err(thrown)) => Err(throw(&js, &what, thrown)),
            Err(panic) => Err(Exception::throw_message(
              &js,
              &format!("{what} panicked: {}", panic_text(&*panic)),
            )),
          }
        },
      )?
      .into_value()
    }
    None => Value::new_undefined(ctx.clone()),
  };
  let members = Array::new(ctx.clone())?;
  for (index, member) in T::members().into_iter().enumerate() {
    let entry = Object::new(ctx.clone())?;
    entry.set("name", member.name)?;
    entry.set(
      "kind",
      match member.kind {
        MemberKind::Method => "method",
        MemberKind::Getter => "get",
        MemberKind::Setter => "set",
        MemberKind::Static => "static",
      },
    )?;
    let what = format!("{name}.{}", member.name);
    let call = member.call;
    entry.set(
      "call",
      Function::new(
        ctx.clone(),
        move |js: Ctx<'js>, this: Value<'js>, args: Vec<Value<'js>>| -> rquickjs::Result<Value<'js>> {
          let cell: Option<Rc<RefCell<T>>> = if this.is_undefined() {
            None
          } else {
            let boxed = Class::<NativeBox>::from_value(&this)?;
            let value = boxed.borrow().value.clone();
            Some(
              value
                .downcast::<RefCell<T>>()
                .map_err(|_| Exception::throw_type(&js, &format!("{what} is called on another type's value")))?,
            )
          };
          let arguments = arguments(&js, &what, &args)?;
          let outcome = catch_unwind(AssertUnwindSafe(|| call(cell.as_deref(), arguments)));
          reply_to_js(&js, &what, outcome)
        },
      )?,
    )?;
    members.set(index, entry)?;
  }
  let make: Function = ctx.eval(GLUE)?;
  make.call((name, construct, members))
}

fn arguments(js: &Ctx<'_>, what: &str, args: &[Value<'_>]) -> rquickjs::Result<Vec<Prop>> {
  let engine = runtime::running().ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))?;
  args
    .iter()
    .map(|arg| props::from_js(&engine, arg))
    .collect::<Result<_, _>>()
    .map_err(|why| Exception::throw_type(js, &format!("{what}: {why}")))
}

fn throw(js: &Ctx<'_>, what: &str, thrown: Thrown) -> rquickjs::Error {
  match thrown {
    Thrown::Type(why) => Exception::throw_type(js, &format!("{what}: {why}")),
    Thrown::Error(why) => Exception::throw_message(js, &format!("{what}: {why}")),
  }
}

fn function_to_js<'js>(ctx: &Ctx<'js>, name: &str, call: Call) -> rquickjs::Result<Function<'js>> {
  let what = name.to_owned();
  Function::new(
    ctx.clone(),
    move |js: Ctx<'js>, args: Rest<Value<'js>>| -> rquickjs::Result<Value<'js>> {
      let arguments = arguments(&js, &what, &args.0)?;
      let outcome = catch_unwind(AssertUnwindSafe(|| call(arguments)));
      reply_to_js(&js, &what, outcome)
    },
  )?
  .with_name(name)
}

/// What a call into Rust answered, as JS: a value, a thrown error, or a promise settled when its future ends.
fn reply_to_js<'js>(
  js: &Ctx<'js>,
  what: &str,
  outcome: Result<Result<Reply, Thrown>, Box<dyn Any + Send>>,
) -> rquickjs::Result<Value<'js>> {
  match outcome {
    Err(panic) => Err(Exception::throw_message(
      js,
      &format!("{what} panicked: {}", panic_text(&*panic)),
    )),
    Ok(Err(thrown)) => Err(throw(js, what, thrown)),
    Ok(Ok(Reply::Now(Ok(prop)))) => props::to_js(js, &prop),
    Ok(Ok(Reply::Now(Err(text)))) => Err(Exception::throw_message(js, &text)),
    Ok(Ok(Reply::Later(future))) => {
      let engine = runtime::running().ok_or_else(|| Exception::throw_internal(js, "lurq_js is not running"))?;
      let (promise, resolve, reject) = js.promise()?;
      let resolve = engine.handles.save(resolve.into_value());
      let reject = engine.handles.save(reject.into_value());
      let what = what.to_owned();
      engine.scheduler.spawn(Box::pin(async move {
        let outcome = future.await;
        settle(&what, &resolve, &reject, outcome);
      }));
      Ok(promise.into_value())
    }
  }
}

fn settle(what: &str, resolve: &Handle, reject: &Handle, outcome: Result<Prop, String>) {
  let settled = runtime::with_handle(resolve, |engine, ctx| {
    let result = match outcome {
      Ok(prop) => props::to_js(&ctx, &prop).and_then(|value| {
        let resolve: Function = engine.handles.get(&ctx, resolve).get()?;
        resolve.call::<_, ()>((value,))
      }),
      Err(text) => Exception::from_message(ctx.clone(), &text).and_then(|error| {
        let reject: Function = engine.handles.get(&ctx, reject).get()?;
        reject.call::<_, ()>((error,))
      }),
    };
    if let Err(error) = result {
      tracing::error!(target: "lurq_js", "{what}: {}", crate::errors::describe(&ctx, error));
    }
  });
  if let Err(unavailable) = settled {
    tracing::warn!(target: "lurq_js", "{what} was not settled: {unavailable}");
  }
}

/// The module `"app"`: what the app gives, each under its name.
pub(crate) fn module_source(given: &[Given]) -> String {
  let mut source = String::from("const app = globalThis[Symbol.for(\"lurq.app\")]\n");
  for item in given {
    source.push_str(&format!("export const {0} = app[{0:?}]\n", item.name));
  }
  source
}

/// What makes an instance of each Rust type the app gave JS, by its type: its class's, or its object's.
pub(crate) type Wraps = HashMap<TypeId, Handle>;

/// Puts what the app gives where the module `"app"` reads it; answers what makes instances of its Rust types.
pub(crate) fn install(ctx: &Ctx<'_>, given: &[Given], handles: &Handles) -> rquickjs::Result<Wraps> {
  let mut wraps = Wraps::new();
  if given.is_empty() {
    return Ok(wraps);
  }
  let app = Object::new(ctx.clone())?;
  for item in given {
    let (value, wrap) = item.to_js(ctx)?;
    app.set(item.name.as_str(), value)?;
    if let (Some((type_id, class)), Some(wrap)) = (item.native, wrap)
      && (class || !wraps.contains_key(&type_id))
    {
      wraps.insert(type_id, handles.save(wrap.into_value()));
    }
  }
  let symbol: rquickjs::Symbol = ctx.eval("Symbol.for(\"lurq.app\")")?;
  ctx.globals().set(symbol, app)?;
  Ok(wraps)
}

/// The Rust value a JS value holds, if it is an instance of a class or an object the app gave.
fn native_value(value: &Value<'_>) -> Option<Rc<dyn Any>> {
  let object = value.as_object()?;
  let symbol: rquickjs::Symbol = value.ctx().eval("Symbol.for(\"lurq.native\")").ok()?;
  let boxed: Value = object.get(symbol).ok()?;
  let boxed = Class::<NativeBox>::from_value(&boxed).ok()?;
  let value = boxed.borrow().value.clone();
  Some(value)
}

/// Whether a JS value is an instance of a class or an object the app gave.
pub(crate) fn is_native(value: &Value<'_>) -> bool {
  value.is_object() && native_value(value).is_some()
}

/// A new instance of `T`'s class (or of the object's type the app gave), holding `value`.
pub(crate) fn new_instance<T: 'static>(value: T) -> Result<JsInstance, JsRefError> {
  runtime::with(|engine, ctx| {
    let wrap = engine
      .wraps
      .get(&TypeId::of::<T>())
      .ok_or(JsRefError::NotGiven(std::any::type_name::<T>()))?;
    let wrap: Function = engine
      .handles
      .get(&ctx, wrap)
      .into_function()
      .ok_or(JsRefError::NotGiven(std::any::type_name::<T>()))?;
    let made = Class::instance(ctx.clone(), NativeBox::new(Rc::new(RefCell::new(value))))
      .and_then(|boxed| wrap.call::<_, Value>((boxed,)))
      .map_err(|error| JsRefError::Unavailable(crate::errors::describe(&ctx, error)))?;
    Ok(JsInstance(engine.handles.save(made)))
  })
  .map_err(|unavailable| JsRefError::Unavailable(unavailable.to_string()))
  .and_then(|made| made)
}

/// The Rust value an instance holds, if it is a `T`.
pub(crate) fn cell_of<T: 'static>(instance: &JsInstance) -> Result<Rc<RefCell<T>>, JsRefError> {
  runtime::with_handle(&instance.0, |engine, ctx| {
    let value = engine.handles.get(&ctx, &instance.0);
    native_value(&value)
      .ok_or(JsRefError::Gone)?
      .downcast::<RefCell<T>>()
      .map_err(|_| JsRefError::OtherType(std::any::type_name::<T>()))
  })
  .map_err(|unavailable| JsRefError::Unavailable(unavailable.to_string()))
  .and_then(|cell| cell)
}

/// The TypeScript of the module `"app"`.
pub(crate) fn types(given: &[Given]) -> String {
  let mut declarations = Declarations::default();
  for item in given {
    if let Some((type_id, class)) = item.native {
      let name = if class {
        item.name.clone()
      } else {
        format!("typeof {}", item.name)
      };
      declarations.name_type(type_id, name, class);
    }
  }
  let items: Vec<String> = given.iter().map(|item| item.ts(&mut declarations)).collect();
  let mut text = String::from(
    "// What the app gives JS: written by lurq_js (Runtime::write_types). Not to be edited.\n\
     declare module \"app\" {\n  export interface Signal<T> {\n    get(): T\n    getUntracked(): T\n    \
     set(value: T): void\n    update(f: (value: T) => T): void\n  }\n",
  );
  for declaration in declarations.written() {
    for line in declaration.lines() {
      text.push_str("  ");
      text.push_str(line);
      text.push('\n');
    }
  }
  for item in items {
    text.push_str(&item);
  }
  text.push_str("}\n");
  text
}

/// The Rust components JS places, by the name JSX gives them: what `elements.rs` builds with.
pub(crate) type Components = std::collections::HashMap<Arc<str>, Build>;
