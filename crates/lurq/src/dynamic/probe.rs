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
  u8 => DynType::Number, |value| DynValue::Number(f64::from(*value));
  i8 => DynType::Number, |value| DynValue::Number(f64::from(*value));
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
  const TY: DynType = DynType::Nullable(&T::TY);

  fn to_dyn(&self) -> DynValue {
    self.as_ref().map_or(DynValue::Null, ToDyn::to_dyn)
  }
}

impl<T: ToDyn> ToDyn for Vec<T> {
  const TY: DynType = DynType::List(&T::TY);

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
///
/// The three answers are asked of `&&Probe<R>`: method lookup tries an impl for `&Probe` first (this one), then for
/// `&&Probe` ([`AnswersOrNothing`]), then for `Probe` ([`AnswersNot`]).
pub trait Answers<R> {
  fn answers(&self) -> bool;
  fn answer(&self, answer: DynValue, name: &str) -> R;
}

impl<R: FromDyn + Default> Answers<R> for &Probe<R> {
  fn answers(&self) -> bool {
    true
  }

  fn answer(&self, answer: DynValue, name: &str) -> R {
    R::from_dyn(Arg::new(name.to_owned(), answer)).unwrap_or_default()
  }
}

/// Reads what a binding's function answered as an `R` without a default: what nothing reads as where the answer does
/// not fit (a check's pass).
pub trait AnswersOrNothing<R> {
  fn answers(&self) -> bool;
  fn answer(&self, answer: DynValue, name: &str) -> R;
}

impl<R: FromDyn> AnswersOrNothing<R> for &&Probe<R> {
  fn answers(&self) -> bool {
    true
  }

  fn answer(&self, answer: DynValue, name: &str) -> R {
    R::from_dyn(Arg::new(name.to_owned(), answer))
      .or_else(|_| R::from_dyn(Arg::new(name.to_owned(), DynValue::Null)))
      .unwrap_or_else(|why| panic!("{name}: an answer of no default must read nothing: {why}"))
  }
}

/// Puts the props a binding gave on each `X` lurq makes: `impl Fn(X) -> X`.
pub trait Applies<X> {
  fn applies(&self) -> Option<DynType>;
  fn with(&self, arg: Arg) -> Result<std::sync::Arc<dyn Fn(X) -> X + Send + Sync>, super::DynError>;
}

impl<X: super::DynApply + 'static> Applies<X> for Probe<X> {
  fn applies(&self) -> Option<DynType> {
    Some(DynType::Props(super::PropsOf {
      name: X::NAME,
      props: X::dynamic_props,
    }))
  }

  fn with(&self, arg: Arg) -> Result<std::sync::Arc<dyn Fn(X) -> X + Send + Sync>, super::DynError> {
    let error = arg.error(&format!("a map of {}'s props", X::NAME));
    let DynValue::Map(entries) = arg.into_value() else {
      return Err(error);
    };
    let entries: Vec<(std::sync::Arc<str>, super::DynData)> = entries
      .into_iter()
      .map(|(key, value)| Some((key, super::DynData::of(&value)?)))
      .collect::<Option<_>>()
      .ok_or(error)?;
    Ok(std::sync::Arc::new(move |given: X| {
      let mut props = super::DynProps::new(entries.iter().map(|(key, value)| (key.clone(), value.value())));
      X::dynamic_apply(given, &mut props)
    }))
  }
}

pub trait AppliesNot<X> {
  fn applies(&self) -> Option<DynType> {
    None
  }

  fn with(&self, _: Arg) -> Result<std::sync::Arc<dyn Fn(X) -> X + Send + Sync>, super::DynError> {
    unreachable!("props are put only on a value that takes them")
  }
}

impl<X> AppliesNot<X> for &Probe<X> {}

pub trait AnswersNot<R> {
  fn answers(&self) -> bool {
    false
  }

  fn answer(&self, _: DynValue, name: &str) -> R {
    unreachable!("{name}: a function whose answer lurq cannot read is not in the table")
  }
}

impl<R> AnswersNot<R> for Probe<R> {}

impl<T: ToDyn> ToDyn for std::sync::Arc<[T]> {
  const TY: DynType = DynType::List(&T::TY);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(self.iter().map(ToDyn::to_dyn).collect())
  }
}

impl<T: ToDyn> ToDyn for [T] {
  const TY: DynType = DynType::List(&T::TY);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(self.iter().map(ToDyn::to_dyn).collect())
  }
}

/// A press or a move of the pointer, as a mouse handler is given it.
impl ToDyn for crate::app::events::MouseEvent {
  const TY: DynType = DynType::Event(super::EventKind::Mouse);

  fn to_dyn(&self) -> DynValue {
    super::events::mouse(self)
  }
}

/// A drag's place, where it started, how far it moved since the last one and in all, and whether it is out of the
/// window.
impl ToDyn for crate::app::events::DragEvent {
  const TY: DynType = DynType::Struct(&[
    ("x", DynType::Number),
    ("y", DynType::Number),
    ("start_x", DynType::Number),
    ("start_y", DynType::Number),
    ("delta_x", DynType::Number),
    ("delta_y", DynType::Number),
    ("total_delta_x", DynType::Number),
    ("total_delta_y", DynType::Number),
    ("outside_window", DynType::Bool),
  ]);

  fn to_dyn(&self) -> DynValue {
    let number = |value: f32| DynValue::Number(f64::from(value));
    DynValue::map([
      ("x", number(self.x)),
      ("y", number(self.y)),
      ("start_x", number(self.start_x)),
      ("start_y", number(self.start_y)),
      ("delta_x", number(self.delta_x)),
      ("delta_y", number(self.delta_y)),
      ("total_delta_x", number(self.total_delta_x)),
      ("total_delta_y", number(self.total_delta_y)),
      ("outside_window", DynValue::Bool(self.outside_window)),
    ])
  }
}

/// A link of Markdown: where it goes, its title and the words it shows.
#[cfg(feature = "markdown")]
impl ToDyn for crate::components::MarkdownLink {
  const TY: DynType = DynType::Struct(&[
    ("destination", DynType::String),
    ("title", DynType::String),
    ("text", DynType::String),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("destination", DynValue::string(self.destination())),
      ("title", DynValue::string(self.title())),
      ("text", DynValue::string(self.text())),
    ])
  }
}

/// A fenced block of Markdown: its code and the language its fence names.
#[cfg(feature = "markdown")]
impl ToDyn for crate::components::MarkdownCode<'_> {
  const TY: DynType = DynType::Struct(&[("code", DynType::String), ("language", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("code", DynValue::string(self.code)),
      ("language", self.language.map_or(DynValue::Null, DynValue::string)),
    ])
  }
}

/// The block lurq would draw is Rust's: a function given it builds its own from the code (`MarkdownCode`).
impl ToDyn for crate::ui::CodeBlock {
  const TY: DynType = DynType::Struct(&[]);

  fn to_dyn(&self) -> DynValue {
    DynValue::Null
  }
}

/// Where the caret is: its byte, the other end of the selection's, its line and its column, from 1.
impl ToDyn for crate::components::CaretInfo {
  const TY: DynType = DynType::Struct(&[
    ("caret", DynType::Number),
    ("anchor", DynType::Number),
    ("line", DynType::Number),
    ("column", DynType::Number),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("caret", self.selection.caret.to_dyn()),
      ("anchor", self.selection.anchor.to_dyn()),
      ("line", self.line.to_dyn()),
      ("column", self.column.to_dyn()),
    ])
  }
}

/// A picture or a kept block in rich text: what it is, its byte, its source and its words.
#[cfg(feature = "markdown")]
impl ToDyn for crate::components::InlineObject {
  const TY: DynType = DynType::Struct(&[
    ("kind", <crate::components::InlineObjectKind as ToDyn>::TY),
    ("at", DynType::Number),
    ("source", DynType::String),
    ("label", DynType::String),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("kind", self.kind.to_dyn()),
      ("at", self.at.to_dyn()),
      ("source", DynValue::String(self.source.clone())),
      ("label", DynValue::String(self.label.clone())),
    ])
  }
}

/// A picture on the clipboard: its size, and its pixels (RGBA, a row after another) as bytes.
impl ToDyn for crate::app::events::ClipboardImage {
  const TY: DynType = DynType::Struct(&[
    ("width", DynType::Number),
    ("height", DynType::Number),
    ("rgba", DynType::Source),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("width", self.width().to_dyn()),
      ("height", self.height().to_dyn()),
      (
        "rgba",
        DynValue::Source(crate::resources::Source::bytes(std::sync::Arc::<[u8]>::from(
          self.rgba(),
        ))),
      ),
    ])
  }
}

/// Data as it was given.
impl ToDyn for super::DynData {
  const TY: DynType = DynType::Data;

  fn to_dyn(&self) -> DynValue {
    self.value()
  }
}

/// A list of Markdown a list view is given: whether it is numbered, the number it starts at and how many items it
/// has.
#[cfg(feature = "markdown")]
impl ToDyn for crate::components::MarkdownList<'_> {
  const TY: DynType = DynType::Struct(&[
    ("ordered", DynType::Bool),
    ("start", DynType::Number),
    ("count", DynType::Number),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("ordered", DynValue::Bool(self.ordered())),
      (
        "start",
        self
          .start()
          .map_or(DynValue::Null, |start| DynValue::Number(start as f64)),
      ),
      ("count", DynValue::Number(self.items().len() as f64)),
    ])
  }
}

/// Rich text as its Markdown, as it is read.
#[cfg(feature = "markdown")]
impl ToDyn for crate::components::RichText {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(self.to_markdown())
  }
}

/// `HH:MM:SS`, as a time is read.
impl ToDyn for crate::core::Time {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(format!("{:02}:{:02}:{:02}", self.hour(), self.minute(), self.second()))
  }
}

/// `YYYY-MM`, as a month is read.
impl ToDyn for crate::core::YearMonth {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(format!("{:04}-{:02}", self.year(), self.month()))
  }
}

/// As it is written and read: `Ctrl+Shift+P`.
impl ToDyn for crate::app::Accelerator {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(self.to_string())
  }
}

/// A function of Rust's a binding calls: the value it is called with read as `T`.
impl<T: FromDyn + 'static> ToDyn for std::sync::Arc<dyn Fn(T) + Send + Sync> {
  const TY: DynType = DynType::Handler(super::EventKind::Values(&[T::TY]));

  fn to_dyn(&self) -> DynValue {
    let f = self.clone();
    DynValue::Callback(super::DynCallback::new(move |value| {
      match T::from_dyn(Arg::new("value", value)) {
        Ok(value) => f(value),
        Err(why) => super::told_wrong(&why),
      }
      DynValue::Null
    }))
  }
}

/// A function of Rust's a binding calls with nothing.
impl ToDyn for std::sync::Arc<dyn Fn() + Send + Sync> {
  const TY: DynType = DynType::Handler(super::EventKind::Void);

  fn to_dyn(&self) -> DynValue {
    let f = self.clone();
    DynValue::Callback(super::DynCallback::new(move |_| {
      f();
      DynValue::Null
    }))
  }
}

/// A role's name, as it is written.
impl ToDyn for crate::app::theme::RoleName {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(self.as_str())
  }
}

/// `[start, end]`, as a range is read.
impl ToDyn for std::ops::Range<usize> {
  const TY: DynType = DynType::Args(&[DynType::Number, DynType::Number]);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(vec![self.start.to_dyn(), self.end.to_dyn()])
  }
}

/// Milliseconds, as a duration is read.
impl ToDyn for std::time::Duration {
  const TY: DynType = DynType::Number;

  fn to_dyn(&self) -> DynValue {
    DynValue::Number(self.as_secs_f64() * 1000.0)
  }
}

/// `YYYY-MM-DD`, as a date is read.
impl ToDyn for crate::core::Date {
  const TY: DynType = DynType::String;

  fn to_dyn(&self) -> DynValue {
    DynValue::string(format!("{:04}-{:02}-{:02}", self.year(), self.month(), self.day()))
  }
}

/// `[start, end]`, as a range of dates is read.
impl ToDyn for crate::core::DateRange {
  const TY: DynType = DynType::Args(&[DynType::String, DynType::String]);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(vec![self.start().to_dyn(), self.end().to_dyn()])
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

impl<A: ToDyn, B: ToDyn> ToDyn for (A, B) {
  const TY: DynType = DynType::Args(&[A::TY, B::TY]);

  fn to_dyn(&self) -> DynValue {
    DynValue::Array(vec![self.0.to_dyn(), self.1.to_dyn()])
  }
}

/// An enum's variant by its name in snake case, for what has no `ToDyn` of its own.
fn variant(value: &impl std::fmt::Debug) -> DynValue {
  let debug = format!("{value:?}");
  let bare = debug.split(['(', ' ', '{']).next().unwrap_or_default();
  let mut snake = String::new();
  for (index, letter) in bare.chars().enumerate() {
    if letter.is_uppercase() && index > 0 {
      snake.push('_');
    }
    snake.extend(letter.to_lowercase());
  }
  DynValue::string(snake)
}

fn number(value: impl Into<f64>) -> DynValue {
  DynValue::Number(value.into())
}

impl ToDyn for crate::files::DroppedFile {
  const TY: DynType = DynType::Struct(&[
    ("name", DynType::String),
    ("size", DynType::Number),
    ("path", DynType::String),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("name", DynValue::string(self.name())),
      ("size", self.size().map_or(DynValue::Null, |size| number(size as f64))),
      (
        "path",
        self
          .path()
          .map_or(DynValue::Null, |path| DynValue::string(path.to_string_lossy())),
      ),
    ])
  }
}

impl ToDyn for crate::ui::RejectedFile {
  const TY: DynType = DynType::Struct(&[("file", crate::files::DroppedFile::TY), ("reason", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([("file", self.file.to_dyn()), ("reason", variant(&self.reason))])
  }
}

impl ToDyn for crate::ui::UploadFile {
  const TY: DynType = DynType::Struct(&[
    ("id", DynType::String),
    ("file", crate::files::DroppedFile::TY),
    ("state", DynType::String),
    ("progress", DynType::Number),
    ("error", DynType::String),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("id", DynValue::String(self.id.clone())),
      ("file", self.file.to_dyn()),
      ("state", variant(&self.state)),
      ("progress", number(self.progress)),
      ("error", self.error.clone().map_or(DynValue::Null, DynValue::String)),
    ])
  }
}

impl ToDyn for crate::ui::Marquee {
  const TY: DynType = DynType::Struct(&[
    ("x", DynType::Number),
    ("y", DynType::Number),
    ("width", DynType::Number),
    ("height", DynType::Number),
    ("mode", DynType::String),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("x", number(self.x)),
      ("y", number(self.y)),
      ("width", number(self.width)),
      ("height", number(self.height)),
      ("mode", variant(&self.mode)),
    ])
  }
}

impl ToDyn for crate::ui::TagRemoveEvent {
  const TY: DynType = DynType::Struct(&[("by", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    let by = match self {
      crate::ui::TagRemoveEvent::Press(_) => "press",
      crate::ui::TagRemoveEvent::Key(_) => "key",
    };
    DynValue::map([("by", DynValue::string(by))])
  }
}

impl ToDyn for crate::ui::PictureLoad {
  const TY: DynType = DynType::Struct(&[
    ("fraction", DynType::Number),
    ("read", DynType::Number),
    ("total", DynType::Number),
  ]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([
      ("fraction", number(self.fraction)),
      (
        "read",
        self.bytes.map_or(DynValue::Null, |(read, _)| number(read as f64)),
      ),
      (
        "total",
        self.bytes.map_or(DynValue::Null, |(_, total)| number(total as f64)),
      ),
    ])
  }
}

impl ToDyn for crate::core::PictureError {
  const TY: DynType = DynType::Struct(&[("kind", DynType::String), ("message", DynType::String)]);

  fn to_dyn(&self) -> DynValue {
    DynValue::map([("kind", variant(self)), ("message", DynValue::string(self.to_string()))])
  }
}

#[cfg(feature = "canvas")]
impl ToDyn for crate::ui::Signature {
  const TY: DynType = DynType::Struct(&[
    ("width", DynType::Number),
    ("height", DynType::Number),
    ("strokes", DynType::Number),
  ]);

  fn to_dyn(&self) -> DynValue {
    let strokes = self
      .strokes
      .iter()
      .map(|stroke| {
        DynValue::Array(
          stroke
            .points
            .iter()
            .map(|point| DynValue::map([("x", number(point.x)), ("y", number(point.y))]))
            .collect(),
        )
      })
      .collect();
    DynValue::map([
      ("width", number(self.width)),
      ("height", number(self.height)),
      ("strokes", DynValue::Array(strokes)),
    ])
  }
}
