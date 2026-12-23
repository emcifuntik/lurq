use std::path::PathBuf;

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
  pub shift: bool,
  pub ctrl: bool,
  pub alt: bool,
  pub meta: bool,
}

impl Modifiers {
  pub(crate) fn bits(self) -> u32 {
    u32::from(self.alt) | u32::from(self.ctrl) << 1 | u32::from(self.meta) << 2 | u32::from(self.shift) << 3
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
  Left,
  Right,
  Middle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouse {
  Move,
  Leave,
  Down {
    button: Button,
    double: bool,
  },
  Up {
    button: Button,
  },
  /// 120 a notch; up and right are positive.
  Wheel {
    x: i32,
    y: i32,
  },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
  pub key: String,
  pub code: String,
  pub down: bool,
  pub modifiers: Modifiers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finger {
  Down,
  Move,
  Up,
  Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dragged {
  Enter(Vec<PathBuf>),
  Over,
  Leave,
  Drop,
}

/// Points are in physical pixels of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
  Mouse {
    x: i32,
    y: i32,
    held: Option<Button>,
    modifiers: Modifiers,
    what: Mouse,
  },
  Touch {
    x: i32,
    y: i32,
    /// The same for all of one touch.
    id: u32,
    pen: bool,
    /// From 0 to 1.
    pressure: Option<f32>,
    what: Finger,
  },
  /// Files brought over the page from outside it.
  Drag {
    x: i32,
    y: i32,
    what: Dragged,
  },
  Key(Key),
  Text(String),
  Composition(String),
}

impl Key {
  pub(crate) fn cdp(&self) -> Value {
    let text = self.text();
    let kind = match (self.down, &text) {
      (true, Some(_)) => "keyDown",
      (true, None) => "rawKeyDown",
      (false, _) => "keyUp",
    };
    let mut params = json!({
      "type": kind,
      "key": self.key,
      "code": self.code,
      "modifiers": self.modifiers.bits(),
      "windowsVirtualKeyCode": virtual_key(&self.key, &self.code),
    });
    if let (true, Some(text)) = (self.down, text) {
      params["unmodifiedText"] = json!(text);
      params["text"] = json!(text);
    }
    params
  }

  /// Ctrl+Alt is AltGr, which types.
  fn text(&self) -> Option<String> {
    let Modifiers { ctrl, alt, meta, .. } = self.modifiers;
    if meta || ctrl != alt {
      return None;
    }
    match self.key.as_str() {
      "Enter" => Some("\r".to_owned()),
      "Space" => Some(" ".to_owned()),
      key if key.chars().count() == 1 => Some(key.to_owned()),
      _ => None,
    }
  }
}

/// By the key's place, so that shortcuts work in every layout.
fn virtual_key(key: &str, code: &str) -> u32 {
  if let Some(letter) = code.strip_prefix("Key").and_then(|rest| rest.bytes().next()) {
    return u32::from(letter);
  }
  if let Some(digit) = code.strip_prefix("Digit").and_then(|rest| rest.bytes().next()) {
    return u32::from(digit);
  }
  if let Some(digit) = code.strip_prefix("Numpad").and_then(|rest| rest.parse::<u32>().ok()) {
    return 0x60 + digit;
  }
  if let Some(number) = key.strip_prefix('F').and_then(|rest| rest.parse::<u32>().ok()) {
    return 0x6F + number;
  }
  match (key, code) {
    ("Backspace", _) => 0x08,
    ("Tab", _) => 0x09,
    ("Enter", _) => 0x0D,
    ("Shift", _) => 0x10,
    ("Control", _) => 0x11,
    ("Alt", _) => 0x12,
    ("CapsLock", _) => 0x14,
    ("Escape", _) => 0x1B,
    (" " | "Space", _) => 0x20,
    ("PageUp", _) => 0x21,
    ("PageDown", _) => 0x22,
    ("End", _) => 0x23,
    ("Home", _) => 0x24,
    ("ArrowLeft", _) => 0x25,
    ("ArrowUp", _) => 0x26,
    ("ArrowRight", _) => 0x27,
    ("ArrowDown", _) => 0x28,
    ("Insert", _) => 0x2D,
    ("Delete", _) => 0x2E,
    ("Meta", _) => 0x5B,
    (_, "NumpadMultiply") => 0x6A,
    (_, "NumpadAdd") => 0x6B,
    (_, "NumpadSubtract") => 0x6D,
    (_, "NumpadDecimal") => 0x6E,
    (_, "NumpadDivide") => 0x6F,
    (_, "Semicolon") => 0xBA,
    (_, "Equal") => 0xBB,
    (_, "Comma") => 0xBC,
    (_, "Minus") => 0xBD,
    (_, "Period") => 0xBE,
    (_, "Slash") => 0xBF,
    (_, "Backquote") => 0xC0,
    (_, "BracketLeft") => 0xDB,
    (_, "Backslash") => 0xDC,
    (_, "BracketRight") => 0xDD,
    (_, "Quote") => 0xDE,
    _ => 0,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn key(key: &str, code: &str, modifiers: Modifiers) -> Value {
    Key {
      key: key.into(),
      code: code.into(),
      down: true,
      modifiers,
    }
    .cdp()
  }

  #[test]
  fn a_letter_types_and_a_shortcut_does_not() {
    let typed = key("я", "KeyZ", Modifiers::default());
    assert_eq!(
      (typed["type"].as_str(), typed["text"].as_str()),
      (Some("keyDown"), Some("я"))
    );
    let ctrl = Modifiers {
      ctrl: true,
      ..Default::default()
    };
    let undo = key("я", "KeyZ", ctrl);
    assert_eq!((undo["type"].as_str(), undo.get("text")), (Some("rawKeyDown"), None));
    assert_eq!(
      (undo["windowsVirtualKeyCode"].as_u64(), undo["modifiers"].as_u64()),
      (Some(0x5A), Some(2))
    );
  }

  #[test]
  fn altgr_types_and_named_keys_have_their_numbers() {
    let altgr = Modifiers {
      ctrl: true,
      alt: true,
      ..Default::default()
    };
    assert_eq!(key("ą", "KeyA", altgr)["text"], "ą");
    assert_eq!(key("Enter", "Enter", Modifiers::default())["text"], "\r");
    assert_eq!(
      key("ArrowDown", "ArrowDown", Modifiers::default())["windowsVirtualKeyCode"],
      0x28
    );
    assert_eq!(key("F5", "F5", Modifiers::default())["windowsVirtualKeyCode"], 0x74);
  }
}
