//! A tree from JSX as lurq elements, through lurq's dynamic builder API (design/js-bindings.md §2, §3.2).

use lurq::{
  components::{Column, Text},
  dynamic::{self, Children, DynProps, DynType, Intrinsic},
  node::Element,
};
use rquickjs::{Ctx, Object, Value};

use crate::{
  convert::{snake, to_dyn},
  runtime::Engine,
};

/// The tree a component returned, as one element: a list or a fragment at the top is put in a column.
pub(crate) fn element<'js>(engine: &Engine, ctx: &Ctx<'js>, tree: &Value<'js>) -> Result<Element, String> {
  let mut elements = Vec::new();
  collect(engine, ctx, tree, &mut elements)?;
  Ok(match elements.len() {
    0 => Column::new().into(),
    1 => elements.pop().unwrap_or_else(|| Column::new().into()),
    _ => Column::new().with_children(elements).into(),
  })
}

/// Appends what a child stands for: nothing for `null`, `undefined` and booleans (as JSX writers expect of
/// `{shown && <X />}`), text for strings and numbers, the children of a list or a fragment, an element for an element.
fn collect<'js>(engine: &Engine, ctx: &Ctx<'js>, child: &Value<'js>, into: &mut Vec<Element>) -> Result<(), String> {
  if child.is_null() || child.is_undefined() || child.as_bool().is_some() {
    return Ok(());
  }
  if let Some(text) = scalar(child) {
    into.push(Text::new(&text).into());
    return Ok(());
  }
  if let Some(array) = child.as_array() {
    for item in array.iter::<Value>() {
      collect(engine, ctx, &item.map_err(|error| error.to_string())?, into)?;
    }
    return Ok(());
  }
  let Some(object) = child.as_object() else {
    return Err(format!("{} is not something to draw", child.type_of()));
  };
  let kind: Value = object.get("type").map_err(|error| error.to_string())?;
  let props: Option<Object> = object.get("props").map_err(|error| error.to_string())?;
  let props = match props {
    Some(props) => props,
    None => Object::new(ctx.clone()).map_err(|error| error.to_string())?,
  };
  if kind.is_function() {
    let key: Option<String> = object.get("key").ok().flatten();
    // Another component function at the same place is another component: its key says which function it is.
    let identity: f64 = engine
      .internal(ctx, "identity")
      .call((kind.clone(),))
      .map_err(|error| error.to_string())?;
    let key = match key {
      Some(key) => format!("{key}\u{1}{identity}"),
      None => format!("\u{1}{}\u{1}{identity}", into.len()),
    };
    let props = crate::component::JsProps::from_jsx(engine.handles.save(kind), engine.handles.save(props.into_value()));
    into.push(Element::component_keyed::<crate::component::JsComponent>(key, props));
    return Ok(());
  }
  let Some(name) = kind.as_string().and_then(|name| name.to_string().ok()) else {
    return Err("an object that is not an element (it has no `type`) is not something to draw".into());
  };
  if name == "Fragment" {
    let children: Value = props.get("children").map_err(|error| error.to_string())?;
    return collect(engine, ctx, &children, into);
  }
  let key: Option<String> = object.get("key").ok().flatten();
  if name == "Dynamic" {
    into.push(dynamic_element(engine, &props, key).map_err(|why| format!("<Dynamic>: {why}"))?);
    return Ok(());
  }
  // lurq's router: what `ctx.router` made, drawn where it is placed, and the place a layout's child route goes.
  if name == "Offstage" {
    into.push(crate::offstage::element(engine, &props).map_err(|why| format!("<Offstage>: {why}"))?);
    return Ok(());
  }
  if name == "VirtualizedList" {
    into.push(crate::virtual_list::element(engine, &props).map_err(|why| format!("<VirtualizedList>: {why}"))?);
    return Ok(());
  }
  #[cfg(feature = "router")]
  if name == "Router" {
    let router: Value = props.get("router").map_err(|error| error.to_string())?;
    let handle = crate::router::router_of(&router).ok_or("<Router>: router is what ctx.router made")?;
    into.push(Element::component::<lurq::components::Router>(
      lurq::components::RouterProps { handle },
    ));
    return Ok(());
  }
  #[cfg(feature = "router")]
  if name == "Outlet" {
    into.push(Element::component::<lurq::components::Outlet>(()));
    return Ok(());
  }
  let gift = engine
    .gifts
    .get(&name)
    .filter(|_| crate::modules::sees(&engine.visible, &name));
  if let Some(build) = gift.and_then(|gift| gift.build) {
    // A Rust component the app gives: its props from JSX's, but its children.
    let props = crate::props::from_js(engine, &props.into_value()).map_err(|why| format!("<{name}>: {why}"))?;
    let props = match props {
      crate::Prop::Map(entries) => {
        crate::Prop::Map(entries.into_iter().filter(|(key, _)| &**key != "children").collect())
      }
      other => other,
    };
    into.push(build(props, key).map_err(|why| format!("<{name}>: {why}"))?);
    return Ok(());
  }
  let intrinsic = dynamic::intrinsic(&name).ok_or_else(|| format!("<{name}> is not an element lurq knows"))?;
  let mut element = build(engine, ctx, intrinsic, &props).map_err(|why| format!("<{name}>: {why}"))?;
  if let Some(key) = key {
    element = element.key(key);
  }
  into.push(element);
  Ok(())
}

/// `<Dynamic name fallback ..props />`: what is registered at the name, its props copied.
fn dynamic_element(engine: &Engine, props: &Object<'_>, key: Option<String>) -> Result<Element, String> {
  use crate::named::{Fallback, NamedComponent, NamedProps, Target};
  let read = |error: rquickjs::Error| error.to_string();
  let entry: Option<f64> = props.get("$$entry").map_err(read)?;
  let name: Option<String> = props.get("name").map_err(read)?;
  let target = match (entry, name) {
    (Some(seq), _) => Target::Entry(seq as u64),
    (None, Some(name)) => Target::Name(name.into()),
    (None, None) => return Err("name: expected the name a component is registered under, got nothing".into()),
  };
  let fallback: Value = props.get("fallback").map_err(read)?;
  let fallback = if fallback.is_null() || fallback.is_undefined() {
    Fallback::None
  } else {
    Fallback::Js(engine.handles.save(fallback))
  };
  let mut given = Vec::new();
  for prop in props.keys::<String>() {
    let prop = prop.map_err(read)?;
    if matches!(prop.as_str(), "name" | "fallback" | "children" | "key" | "$$entry") {
      continue;
    }
    let value: Value = props.get(prop.as_str()).map_err(read)?;
    let value = crate::props::from_js(engine, &value).map_err(|why| format!("{prop}: {why}"))?;
    given.push((std::sync::Arc::<str>::from(prop), value));
  }
  let props = NamedProps::new(target, given, fallback, engine.id);
  Ok(match key {
    Some(key) => Element::component_keyed::<NamedComponent>(key, props),
    None => Element::component::<NamedComponent>(props),
  })
}

fn build<'js>(
  engine: &Engine,
  ctx: &Ctx<'js>,
  intrinsic: &'static Intrinsic,
  props: &Object<'js>,
) -> Result<Element, String> {
  let mut given = Vec::new();
  let mut children = Vec::new();
  for key in props.keys::<String>() {
    let key = key.map_err(|error| error.to_string())?;
    let value: Value = props.get(key.as_str()).map_err(|error| error.to_string())?;
    if key == "children" {
      match intrinsic.children {
        Children::Text => given.push(("text".to_owned(), dynamic::DynValue::string(text_of(&value)?))),
        _ => collect(engine, ctx, &value, &mut children)?,
      }
      continue;
    }
    // `ref` is what JSX writers give an element ref by; lurq calls it `ref_element`.
    let name = if key == "ref" {
      "ref_element".to_owned()
    } else {
      snake(&key)
    };
    let value = to_dyn(engine, &value, property_type(intrinsic, &name)).map_err(|why| format!("{key}: {why}"))?;
    given.push((name, value));
  }
  if intrinsic.children == Children::None && !children.is_empty() {
    return Err("it takes no children".into());
  }
  dynamic::build(intrinsic.name, DynProps::new(given), children).map_err(|error| error.to_string())
}

/// What a property takes, from the intrinsic's own or the modifiers every element takes.
fn property_type(intrinsic: &Intrinsic, name: &str) -> Option<DynType> {
  intrinsic
    .props
    .iter()
    .chain(dynamic::modifiers())
    .find(|property| property.name == name)
    .map(|property| property.ty)
}

/// The text of a `<Text>`'s children: strings and numbers, joined; anything else is an error.
fn text_of(children: &Value<'_>) -> Result<String, String> {
  if children.is_null() || children.is_undefined() || children.as_bool().is_some() {
    return Ok(String::new());
  }
  if let Some(text) = scalar(children) {
    return Ok(text);
  }
  if let Some(array) = children.as_array() {
    let mut text = String::new();
    for item in array.iter::<Value>() {
      text.push_str(&text_of(&item.map_err(|error| error.to_string())?)?);
    }
    return Ok(text);
  }
  Err("<Text> takes text: strings and numbers, not elements".into())
}

fn scalar(value: &Value<'_>) -> Option<String> {
  if let Some(text) = value.as_string() {
    return text.to_string().ok();
  }
  let number = value.as_number()?;
  Some(if number.fract() == 0.0 && number.abs() < 1e15 {
    format!("{}", number as i64)
  } else {
    number.to_string()
  })
}
