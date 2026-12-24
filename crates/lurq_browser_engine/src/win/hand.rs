//! The pointer, fingers, a pen, and what is dragged.

use serde_json::{Value, json};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{Win32::Foundation::POINT, core::Result};

use super::{hosted::Hosted, sessions::hear};
use crate::{
  Finger,
  input::{Button, Dragged, Modifiers, Mouse},
};

/// Half a fingertip, in CSS pixels.
const FINGER: f64 = 8.0;

impl Hosted {
  /// A drag that begins in the page is told in place of begun: the system's own would hold this thread until the real
  /// button is let go of.
  pub(super) fn takes_drags(&self) -> Result<()> {
    let id = self.id;
    hear(&self.view, "Input.dragIntercepted", move |_, _, said| {
      if let Some(page) = super::Host::page(id) {
        page.dragging.set(Some(said["data"].clone()));
      }
    })
  }

  fn drag(&self, kind: &str, (x, y): (i32, i32), modifiers: Modifiers, data: &Value) {
    let scale = self.scale.get();
    let params = json!({ "type": kind, "x": f64::from(x) / scale, "y": f64::from(y) / scale,
                         "modifiers": modifiers.bits(), "data": data });
    let mut untold = self.untold.borrow_mut();
    // Only where it is now is worth telling of a drag that the page is late with.
    if kind == "dragOver" && untold.back().is_some_and(|last| last["type"] == "dragOver") {
      untold.pop_back();
    }
    untold.push_back(params);
    drop(untold);
    self.tell_drags();
  }

  /// One at a time: the browser looks for what is under each apart, so a drop may come before what it drops entered.
  fn tell_drags(&self) {
    if self.telling.get() {
      return;
    }
    let next = self.untold.borrow_mut().pop_front();
    if let Some(next) = next {
      let id = self.id;
      self.telling.set(true);
      self.cdp("Input.dispatchDragEvent", &next, move |_| {
        if let Some(page) = super::Host::page(id) {
          page.telling.set(false);
          page.tell_drags();
        }
      });
    }
  }

  /// What the page was being told ended with it.
  pub(super) fn lets_go(&self) {
    self.untold.take();
    self.telling.set(false);
    self.fingers.take();
    self.dragging.take();
    self.drags.set(false);
  }

  /// What is dragged over the page from outside it.
  pub(super) fn dragged(&self, at: (i32, i32), what: Dragged) {
    if let Dragged::Enter(files) = &what {
      let files = json!({ "items": [], "files": files, "dragOperationsMask": 1 });
      self.brought.replace(files);
    }
    let brought = self.brought.borrow();
    let drag = |kind, at| self.drag(kind, at, Modifiers::default(), &brought);
    match what {
      Dragged::Enter(_) => drag("dragEnter", at),
      Dragged::Over => drag("dragOver", at),
      Dragged::Leave => {
        // Canceled alone, the element under it is not told.
        drag("dragOver", (-1, -1));
        drag("dragCancel", at);
      }
      Dragged::Drop => drag("drop", at),
    }
  }

  pub(super) fn mouse(&self, (x, y): (i32, i32), held: Option<Button>, modifiers: Modifiers, what: Mouse) {
    if let Some(data) = self.dragging.take() {
      if matches!(what, Mouse::Move | Mouse::Up { .. }) {
        if !self.drags.replace(true) {
          self.drag("dragEnter", (x, y), modifiers, &data);
        }
        self.drag("dragOver", (x, y), modifiers, &data);
      }
      if let Mouse::Up { .. } = what {
        // One pulled fast is told of after its last move, so what is dropped may be over nothing yet.
        self.drag("drop", (x, y), modifiers, &data);
        self.drags.set(false);
      } else {
        self.dragging.set(Some(data));
        if let Mouse::Move = what {
          return;
        }
      }
    }
    let at = POINT { x, y };
    let mut keys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE;
    if modifiers.shift {
      keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT;
    }
    if modifiers.ctrl {
      keys |= COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL;
    }
    keys |= match held {
      Some(Button::Left) => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
      Some(Button::Right) => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON,
      Some(Button::Middle) => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON,
      None => COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
    };
    let send = |kind, data: i32, at| unsafe {
      let _ = self.composition.SendMouseInput(kind, keys, data as u32, at);
    };
    match what {
      Mouse::Move => send(COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, 0, at),
      Mouse::Leave => send(COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE, 0, POINT::default()),
      Mouse::Down { button, double } => send(
        match (button, double) {
          (Button::Left, false) => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
          (Button::Left, true) => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
          (Button::Right, false) => COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
          (Button::Right, true) => COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOUBLE_CLICK,
          (Button::Middle, false) => COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
          (Button::Middle, true) => COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOUBLE_CLICK,
        },
        0,
        at,
      ),
      Mouse::Up { button } => send(
        match button {
          Button::Left => COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
          Button::Right => COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
          Button::Middle => COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
        },
        0,
        at,
      ),
      Mouse::Wheel { x, y } => {
        if y != 0 {
          send(COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, y, at);
        }
        if x != 0 {
          send(COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, x, at);
        }
      }
    }
  }

  /// By the DevTools protocol: WebView2's own `SendPointerInput` takes the person's cursor to where the finger is.
  pub(super) fn touch(&self, (x, y): (i32, i32), id: u32, pen: bool, pressure: Option<f32>, what: Finger) {
    let scale = self.scale.get();
    let at = json!({ "x": f64::from(x) / scale, "y": f64::from(y) / scale, "id": id,
                     "force": pressure.unwrap_or(1.0).clamp(0.0, 1.0), "radiusX": FINGER, "radiusY": FINGER });
    if pen {
      return self.pen(&at, what);
    }
    let mut down = self.fingers.borrow_mut();
    let kind = match what {
      Finger::Down | Finger::Move => {
        down.insert(id, at);
        if what == Finger::Down {
          "touchStart"
        } else {
          "touchMove"
        }
      }
      Finger::Up => {
        down.remove(&id);
        "touchEnd"
      }
      // The protocol takes them all away at once.
      Finger::Cancel => {
        down.clear();
        "touchCancel"
      }
    };
    let points: Vec<_> = down.values().collect();
    let params = json!({ "type": kind, "touchPoints": points });
    self.cdp("Input.dispatchTouchEvent", &params, |_| {});
  }

  fn pen(&self, at: &Value, what: Finger) {
    let (kind, button, buttons) = match what {
      Finger::Down => ("mousePressed", "left", 1),
      Finger::Move => ("mouseMoved", "none", 1),
      Finger::Up | Finger::Cancel => ("mouseReleased", "left", 0),
    };
    // Let go of outside the page, it clicks nothing.
    let (x, y) = match what {
      Finger::Cancel => (&json!(-1), &json!(-1)),
      _ => (&at["x"], &at["y"]),
    };
    let params = json!({ "type": kind, "x": x, "y": y, "force": at["force"], "button": button,
                         "buttons": buttons, "clickCount": 1, "pointerType": "pen" });
    self.cdp("Input.dispatchMouseEvent", &params, |_| {});
  }
}
