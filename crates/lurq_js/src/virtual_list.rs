//! lurq's virtualized list from JS (design/js-bindings.md §19): only the rows in view (and a few beside) are
//! mounted, each a JS component given `{ item, index }`.
//!
//! ```tsx
//! <VirtualizedList items={notes} item={NoteRow} keyOf={(note) => note.id} height={400} />
//! ```

use std::sync::Arc;

use lurq::{
  app::{component::Component, ctx::Ctx as LurqCtx},
  components::VirtualizedList,
  node::{Element, dimension::Dimension},
};
use rquickjs::{Function, Object, Value};

use crate::{
  component::{JsComponent, JsProps},
  handles::Handle,
  runtime,
};

/// What `<VirtualizedList>` was given: the JS list, the row component, what keys a row, and its size.
#[derive(Clone)]
pub(crate) struct VirtualProps {
  items: Handle,
  item: Handle,
  key_of: Option<Handle>,
  width: Option<Dimension>,
  height: Option<Dimension>,
  overscan: Option<f32>,
}

impl PartialEq for VirtualProps {
  fn eq(&self, other: &Self) -> bool {
    self.items.id() == other.items.id()
      && self.item.id() == other.item.id()
      && self.key_of.as_ref().map(Handle::id) == other.key_of.as_ref().map(Handle::id)
      && self.width == other.width
      && self.height == other.height
      && self.overscan == other.overscan
  }
}

impl lurq::app::component::DevtoolsInspectable for VirtualProps {}

/// A row: its place, its key, and the JS props it is mounted with.
#[derive(Clone)]
struct Row {
  index: usize,
  key: Arc<str>,
  props: Handle,
}

impl PartialEq for Row {
  fn eq(&self, other: &Self) -> bool {
    self.index == other.index && self.key == other.key && self.props.id() == other.props.id()
  }
}

/// The Rust component that lays the JS list out as lurq's virtualized list.
pub(crate) struct JsVirtualList;

impl Component for JsVirtualList {
  type Props = VirtualProps;

  fn create(_ctx: &mut LurqCtx) -> Self {
    JsVirtualList
  }

  fn render(&self, ctx: &mut LurqCtx) -> impl Into<Element> {
    let props = ctx.props::<VirtualProps>().clone();
    let rows = runtime::with_handle(&props.items, |engine, js| -> rquickjs::Result<Vec<Row>> {
      let items = engine.handles.get(&js, &props.items);
      let Some(items) = items.as_array() else {
        return Ok(Vec::new());
      };
      let key_of = props
        .key_of
        .as_ref()
        .and_then(|key_of| engine.handles.get(&js, key_of).into_function());
      let mut rows = Vec::with_capacity(items.len());
      for (index, item) in items.iter::<Value>().enumerate() {
        let item = item?;
        let key = match &key_of {
          Some(key_of) => {
            let key: Value = key_of.call((item.clone(), index))?;
            js.globals().get::<_, Function>("String")?.call::<_, String>((key,))?
          }
          None => index.to_string(),
        };
        let given = Object::new(js.clone())?;
        given.set("item", item)?;
        given.set("index", index)?;
        rows.push(Row {
          index,
          key: key.into(),
          props: engine.handles.save(given.into_value()),
        });
      }
      Ok(rows)
    });
    let rows = match rows {
      Ok(Ok(rows)) => rows,
      Ok(Err(error)) => {
        tracing::error!(target: "lurq_js", "<VirtualizedList>: {error}");
        Vec::new()
      }
      Err(unavailable) => {
        tracing::error!(target: "lurq_js", "<VirtualizedList>: {unavailable}");
        Vec::new()
      }
    };
    let mut list = VirtualizedList::new(ctx, rows);
    if let Some(width) = props.width {
      list = list.width(width);
    }
    if let Some(height) = props.height {
      list = list.height(height);
    }
    if let Some(overscan) = props.overscan {
      list = list.overscan_px(overscan);
    }
    let item = props.item.clone();
    list.mount_keyed::<JsComponent, _, _, _>(
      |row: &Row| row.key.clone(),
      move |row: &Row| JsProps::from_jsx(item.clone(), row.props.clone()),
    )
  }
}

/// `<VirtualizedList items item keyOf width height overscan>`, read from its JSX props.
pub(crate) fn element(engine: &crate::runtime::Engine, props: &Object<'_>) -> Result<Element, String> {
  let read = |error: rquickjs::Error| error.to_string();
  let items: Value = props.get("items").map_err(read)?;
  if !items.is_array() {
    return Err("items is a list".into());
  }
  let item: Value = props.get("item").map_err(read)?;
  if !item.is_function() {
    return Err("item is the component of a row".into());
  }
  let key_of: Value = props.get("keyOf").map_err(read)?;
  let dimension = |name: &str| -> Result<Option<Dimension>, String> {
    let value: Value = props.get(name).map_err(read)?;
    if value.is_undefined() || value.is_null() {
      return Ok(None);
    }
    let read = crate::convert::to_dyn(engine, &value, Some(lurq::dynamic::DynType::Length))?;
    <Dimension as lurq::dynamic::FromDyn>::from_dyn(lurq::dynamic::Arg::new(name.to_owned(), read))
      .map(Some)
      .map_err(|why| why.to_string())
  };
  let overscan: Option<f64> = props.get("overscan").map_err(read)?;
  Ok(Element::component::<JsVirtualList>(VirtualProps {
    items: engine.handles.save(items),
    item: engine.handles.save(item),
    key_of: key_of.is_function().then(|| engine.handles.save(key_of)),
    width: dimension("width")?,
    height: dimension("height")?,
    overscan: overscan.map(|overscan| overscan as f32),
  }))
}
