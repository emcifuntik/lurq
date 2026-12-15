//! A key a binding gives a choice by: what a tab, an option, a tree's item or a group's choice is told apart by when
//! the component is built from another language (`Tabs<DynKey>`).

use std::{fmt, sync::Arc};

use super::{Arg, DynError, DynType, DynValue, FromDyn, ToDyn};

/// A value of another language that tells one choice from another: a string, a number, a boolean, or nothing. It is
/// given back as it came (a number stays a number), and is equal, hashed and ordered as such.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum DynKey {
  #[default]
  Null,
  Bool(bool),
  /// The number's bits, with `-0` as `0`: equal numbers are equal keys.
  Number(OrderedNumber),
  Text(Arc<str>),
}

/// A number as a key: equal, hashed and ordered by its value.
#[derive(Clone, Copy)]
pub struct OrderedNumber(f64);

impl OrderedNumber {
  pub fn get(self) -> f64 {
    self.0
  }

  fn bits(self) -> u64 {
    if self.0 == 0.0 { 0 } else { self.0.to_bits() }
  }
}

impl PartialEq for OrderedNumber {
  fn eq(&self, other: &Self) -> bool {
    self.bits() == other.bits()
  }
}

impl Eq for OrderedNumber {}

impl std::hash::Hash for OrderedNumber {
  fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
    self.bits().hash(state);
  }
}

impl PartialOrd for OrderedNumber {
  fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
    Some(self.cmp(other))
  }
}

impl Ord for OrderedNumber {
  fn cmp(&self, other: &Self) -> std::cmp::Ordering {
    self.0.total_cmp(&other.0)
  }
}

impl DynKey {
  pub fn number(number: f64) -> Self {
    Self::Number(OrderedNumber(number))
  }

  pub fn text(text: impl Into<Arc<str>>) -> Self {
    Self::Text(text.into())
  }

  pub fn as_str(&self) -> Option<&str> {
    match self {
      Self::Text(text) => Some(text),
      _ => None,
    }
  }

  pub fn as_number(&self) -> Option<f64> {
    match self {
      Self::Number(number) => Some(number.get()),
      _ => None,
    }
  }
}

impl fmt::Debug for DynKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Null => f.write_str("null"),
      Self::Bool(value) => write!(f, "{value}"),
      Self::Number(number) => write!(f, "{}", number.get()),
      Self::Text(text) => write!(f, "{text:?}"),
    }
  }
}

/// As the binding's language writes it: a string without its quotes.
impl fmt::Display for DynKey {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Text(text) => f.write_str(text),
      other => write!(f, "{other:?}"),
    }
  }
}

impl From<&str> for DynKey {
  fn from(text: &str) -> Self {
    Self::text(text)
  }
}

impl From<String> for DynKey {
  fn from(text: String) -> Self {
    Self::text(text)
  }
}

impl From<f64> for DynKey {
  fn from(number: f64) -> Self {
    Self::number(number)
  }
}

impl From<i32> for DynKey {
  fn from(number: i32) -> Self {
    Self::number(f64::from(number))
  }
}

impl From<bool> for DynKey {
  fn from(value: bool) -> Self {
    Self::Bool(value)
  }
}

impl crate::app::component::DevtoolsInspectable for DynKey {
  fn inspect(&self, formatter: &mut crate::app::component::DevtoolsFormatter<'_>) {
    formatter.value("DynKey", format!("{self:?}"));
  }
}

impl FromDyn for DynKey {
  const TY: DynType = DynType::Key;

  fn from_dyn(arg: Arg) -> Result<Self, DynError> {
    let error = arg.error("a key: a string, a number, a boolean or null");
    match arg.into_value() {
      DynValue::Null => Ok(Self::Null),
      DynValue::Bool(value) => Ok(Self::Bool(value)),
      DynValue::Number(number) => Ok(Self::number(number)),
      DynValue::String(text) => Ok(Self::Text(text)),
      _ => Err(error),
    }
  }
}

impl ToDyn for DynKey {
  const TY: DynType = DynType::Key;

  fn to_dyn(&self) -> DynValue {
    match self {
      Self::Null => DynValue::Null,
      Self::Bool(value) => DynValue::Bool(*value),
      Self::Number(number) => DynValue::Number(number.get()),
      Self::Text(text) => DynValue::String(text.clone()),
    }
  }
}
