//! A JS component kept mounted while it is not shown (design/js-bindings.md §19): `<Offstage active component props>`,
//! as `ctx.mount_offstage`. Its state stays while it is offstage, and it comes back as it was.

use lurq::{
  app::{component::Component, ctx::Ctx as LurqCtx},
  node::Element,
};
use rquickjs::{Object, Value};

use crate::{
  component::{JsComponent, JsProps},
  handles::Handle,
};

#[derive(Clone)]
pub(crate) struct OffstageProps {
  component: Handle,
  props: Handle,
  active: bool,
}

impl PartialEq for OffstageProps {
  fn eq(&self, other: &Self) -> bool {
    self.component.id() == other.component.id() && self.props.id() == other.props.id() && self.active == other.active
  }
}

impl lurq::app::component::DevtoolsInspectable for OffstageProps {}

pub(crate) struct Offstage;

impl Component for Offstage {
  type Props = OffstageProps;

  fn create(_ctx: &mut LurqCtx) -> Self {
    Offstage
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let props = ctx.props::<OffstageProps>().clone();
    ctx.mount_offstage::<JsComponent>(JsProps::from_jsx(props.component, props.props), props.active)
  }
}

/// `<Offstage active component props>`, from its JSX props.
pub(crate) fn element(engine: &crate::runtime::Engine, props: &Object<'_>) -> Result<Element, String> {
  let read = |error: rquickjs::Error| error.to_string();
  let component: Value = props.get("component").map_err(read)?;
  if !component.is_function() {
    return Err("component is the JS component it keeps".into());
  }
  let given: Value = props.get("props").map_err(read)?;
  let given = if given.is_object() {
    given
  } else {
    Object::new(props.ctx().clone()).map_err(read)?.into_value()
  };
  let active: Option<bool> = props.get("active").map_err(read)?;
  Ok(Element::component::<Offstage>(OffstageProps {
    component: engine.handles.save(component),
    props: engine.handles.save(given),
    active: active.unwrap_or(true),
  }))
}
