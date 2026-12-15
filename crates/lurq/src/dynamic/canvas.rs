//! lurq's canvas, built by name: what draws it is a binding's function, given the canvas's 2D context (a native
//! value the binding draws through) each time it is painted.

use super::{
  Children, DynCallback, DynError, DynProps, DynType, DynValue, EventKind, Intrinsic, NativeValue, Property,
};
use crate::{components::Canvas, node::Element};

const PROPS: &[Property] = &[
  Property {
    name: "paint",
    ty: DynType::Handler(EventKind::Values(&[DynType::Native("canvas context")])),
    doc: "Draws the canvas: given its 2D context, as a browser's canvas has one.",
  },
  Property {
    name: "paint_key",
    ty: DynType::Number,
    doc: "What says the drawing changed: the canvas is painted again when it does. Without it, at each render.",
  },
  Property {
    name: "software",
    ty: DynType::Bool,
    doc: "Drawn by the CPU, not the GPU.",
  },
];

fn canvas(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let mut canvas = Canvas::new();
  if let Some(software) = props.take("software")
    && software.bool()?
  {
    canvas = canvas.software();
  }
  let key = props.take("paint_key").map(|key| key.number()).transpose()?;
  if let Some(paint) = props.take("paint") {
    let callback: DynCallback = paint.callback()?;
    // A function of each render is another: painted again, unless a key says the drawing is the same.
    let key = key.map_or_else(
      || std::sync::Arc::as_ptr(&callback.0) as *const () as u64,
      |key| key.to_bits(),
    );
    canvas = canvas.paint(key, move |handle| {
      callback.call(DynValue::Native(NativeValue::new(
        "canvas context",
        handle.context_2d(),
      )));
    });
  }
  Ok(canvas.into())
}

pub(super) fn intrinsic() -> Intrinsic {
  Intrinsic::generated(
    "Canvas",
    "lurq's Canvas: a surface its paint function draws on, through a 2D context.",
    Children::None,
    PROPS,
    canvas,
  )
}
