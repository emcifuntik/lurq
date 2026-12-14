//! Whether lurq can read a type from a binding, or tell it one, found out where the code is compiled: what the
//! components `#[lurq_macros::dynamic_component]` generates use to leave a setter out of the table until its types have
//! a conversion, and to take it in by itself once they do.
//!
//! `(&Probe::<T>::new()).ty()` is `Some` where `T: FromDyn` and `None` otherwise: method calls look at `Probe<T>` (whose
//! traits need the conversion) before `&Probe<T>` (whose traits do not). Generated code calls them on concrete types.

use std::marker::PhantomData;

use super::{Arg, DynError, DynType, DynValue, FromDyn};

/// What a value of `T` is read or told by.
pub struct Probe<T>(PhantomData<fn() -> T>);

impl<T> Probe<T> {
  #[allow(clippy::new_without_default)]
  pub const fn new() -> Self {
    Self(PhantomData)
  }
}

impl<T> Default for Probe<T> {
  fn default() -> Self {
    Self::new()
  }
}

/// A value of lurq's a binding is told: what a component's callback is called with.
pub trait ToDyn {
  const TY: DynType;

  fn to_dyn(&self) -> DynValue;
}

macro_rules! to_dyn {
  ($($ty:ty => $dyn_ty:expr, |$value:ident| $tell:expr;)*) => {$(
    impl ToDyn for $ty {
      const TY: DynType = $dyn_ty;

      fn to_dyn(&self) -> DynValue {
        let $value = self;
        $tell
      }
    }
  )*};
}

to_dyn! {
  bool => DynType::Bool, |value| DynValue::Bool(*value);
  f64 => DynType::Number, |value| DynValue::Number(*value);
  f32 => DynType::Number, |value| DynValue::Number(f64::from(*value));
  usize => DynType::Number, |value| DynValue::Number(*value as f64);
  u32 => DynType::Number, |value| DynValue::Number(f64::from(*value));
  u64 => DynType::Number, |value| DynValue::Number(*value as f64);
  i32 => DynType::Number, |value| DynValue::Number(f64::from(*value));
  i64 => DynType::Number, |value| DynValue::Number(*value as f64);
  String => DynType::String, |value| DynValue::string(value.as_str());
  str => DynType::String, |value| DynValue::string(value);
  std::sync::Arc<str> => DynType::String, |value| DynValue::String(value.clone());
}

impl<T: ToDyn + ?Sized> ToDyn for &T {
  const TY: DynType = T::TY;

  fn to_dyn(&self) -> DynValue {
    (**self).to_dyn()
  }
}

impl<T: ToDyn> ToDyn for Option<T> {
  const TY: DynType = T::TY;

  fn to_dyn(&self) -> DynValue {
    self.as_ref().map_or(DynValue::Null, ToDyn::to_dyn)
  }
}

impl<T: ToDyn> ToDyn for Vec<T> {
  const TY: DynType = DynType::Strings;

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(self.iter().map(ToDyn::to_dyn).collect())
  }
}

/// Reads a `T`: where it has a conversion.
pub trait Reads<T> {
  fn ty(&self) -> Option<DynType>;
  fn read(&self, arg: Arg) -> Result<T, DynError>;
}

impl<T: FromDyn> Reads<T> for Probe<T> {
  fn ty(&self) -> Option<DynType> {
    Some(T::TY)
  }

  fn read(&self, arg: Arg) -> Result<T, DynError> {
    T::from_dyn(arg)
  }
}

/// Reads nothing: where `T` has no conversion. Never called to read: the table leaves the setter out.
pub trait ReadsNot<T> {
  fn ty(&self) -> Option<DynType> {
    None
  }

  fn read(&self, arg: Arg) -> Result<T, DynError> {
    Err(arg.error("nothing: lurq does not read this from a binding yet"))
  }
}

impl<T> ReadsNot<T> for &Probe<T> {}

/// Tells a `T` to a binding: where it has a conversion.
pub trait Tells<T> {
  fn tells(&self) -> Option<DynType>;
  fn tell(&self, value: &T) -> DynValue;
}

impl<T: ToDyn> Tells<T> for Probe<T> {
  fn tells(&self) -> Option<DynType> {
    Some(T::TY)
  }

  fn tell(&self, value: &T) -> DynValue {
    value.to_dyn()
  }
}

pub trait TellsNot<T> {
  fn tells(&self) -> Option<DynType> {
    None
  }

  fn tell(&self, _: &T) -> DynValue {
    DynValue::Null
  }
}

impl<T> TellsNot<T> for &Probe<T> {}

/// Reads what a binding's function answered as an `R`: its default where the answer does not fit.
pub trait Answers<R> {
  fn answers(&self) -> bool;
  fn answer(&self, answer: DynValue, name: &str) -> R;
}

impl<R: FromDyn + Default> Answers<R> for Probe<R> {
  fn answers(&self) -> bool {
    true
  }

  fn answer(&self, answer: DynValue, name: &str) -> R {
    R::from_dyn(Arg::new(name.to_owned(), answer)).unwrap_or_default()
  }
}

pub trait AnswersNot<R> {
  fn answers(&self) -> bool {
    false
  }

  fn answer(&self, _: DynValue, name: &str) -> R {
    unreachable!("{name}: a function whose answer lurq cannot read is not in the table")
  }
}

impl<R> AnswersNot<R> for &Probe<R> {}

impl<T: ToDyn> ToDyn for [T] {
  const TY: DynType = DynType::List(&T::TY);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(self.iter().map(ToDyn::to_dyn).collect())
  }
}

impl ToDyn for crate::node::color::Color {
  const TY: DynType = DynType::Color;

  fn to_dyn(&self) -> DynValue {
    let (r, g, b, a) = (self.r(), self.g(), self.b(), self.a());
    DynValue::string(format!("#{r:02x}{g:02x}{b:02x}{a:02x}"))
  }
}

impl ToDyn for crate::app::events::TextInputEvent {
  const TY: DynType = DynType::Struct(&[("old_value", DynType::String), ("new_value", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("old_value", DynValue::string(self.old_value())),
      ("new_value", DynValue::string(self.new_value())),
    ])
  }
}

impl ToDyn for crate::core::MediaInfo {
  const TY: DynType = DynType::Struct(&[
    ("duration", DynType::Number),
    ("width", DynType::Number),
    ("height", DynType::Number),
    ("sound", DynType::Bool),
  ]);

  fn to_dyn(&self) -> DynValue {
    let side = |side: Option<u32>| side.map_or(DynValue::Null, |side| DynValue::Number(side.into()));
    DynValue::map([
      ("duration", self.duration.map_or(DynValue::Null, DynValue::Number)),
      ("width", side(self.size.map(|(width, _)| width))),
      ("height", side(self.size.map(|(_, height)| height))),
      ("sound", DynValue::Bool(self.sound)),
    ])
  }
}

impl ToDyn for crate::core::MediaError {
  const TY: DynType = DynType::Struct(&[("kind", DynType::String), ("message", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    let debug = format!("{self:?}");
    let bare = debug.split('(').next().unwrap_or_default();
    let mut kind = String::new();
    for (index, letter) in bare.chars().enumerate() {
      if letter.is_uppercase() && index > 0 {
        kind.push('_');
      }
      kind.extend(letter.to_lowercase());
    }
    DynValue::map([
      ("kind", DynValue::string(kind)),
      ("message", DynValue::string(self.to_string())),
    ])
  }
}
