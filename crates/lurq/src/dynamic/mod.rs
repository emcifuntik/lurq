//! Elements built from values known only at run time: what a binding to another language builds with (`lurq_js`,
//! design/js-bindings.md §3.2). Not for an app; its shape follows what the bindings need.
//!
//! A [`DynValue`] is what such a language hands over: numbers, strings, lists, maps, callbacks, elements. An element
//! is built by the name of an intrinsic ([`build`]) and given its modifiers by name ([`Element::set_dynamic`]); each
//! value is checked against what the modifier takes, and a wrong one is a [`DynError`] that names the modifier, what
//! it takes and what it was given. [`modifiers`] and [`intrinsics`] describe all of it, for a binding to write the
//! types of its language from.
//!
//! Names are lurq's own, in snake case (`corner_radius`, `on_click`); a binding renames as its language writes them.

#[cfg(feature = "canvas")]
mod canvas;
mod clock;
mod controls;
mod events;
mod from_dyn;
pub mod handlers;
mod intrinsics;
mod key;
mod media;
pub(crate) mod modifiers;
mod mounted;
pub mod probe;
mod value;

use std::{fmt, sync::Arc};

pub use clock::{arm, thread_frame, thread_timeout, timer_now};
#[doc(hidden)]
pub(crate) use from_dyn::Fields;
pub use from_dyn::{FromDyn, mirror};
pub use intrinsics::{Children, Intrinsic, build, building_block_coverage, intrinsic, intrinsics};
pub use key::{DynKey, OrderedNumber};
pub use modifiers::modifiers;
pub use probe::ToDyn;

/// A value a binding's props are put on (`find_bar_with`): generated with a component's or a builder's table.
#[doc(hidden)]
pub trait DynApply: Sized {
  const NAME: &'static str;
  fn dynamic_props() -> &'static [Property];
  fn dynamic_apply(component: Self, props: &mut DynProps) -> Self;
}

/// A scroll state a binding holds (`ctx.scrollState()`): what a scroll area, a sheet or a back-to-top button follows.
pub fn scroll_state() -> NativeValue {
  NativeValue::new("scroll state", crate::layout::layout_kind::ScrollState::new())
}

/// A text input's controller a binding holds (`ctx.textInputController()`): what selects, inserts and reads where the
/// caret is, given to a token input or a text input.
pub fn text_input_controller() -> NativeValue {
  NativeValue::new("text input controller", crate::components::TextInputController::new())
}

/// Tells a value a binding gave that does not fit where nothing can answer back: a log's warning.
#[doc(hidden)]
pub fn told_wrong(why: &DynError) {
  tracing::warn!(target: "lurq::dynamic", "{why}");
}
pub use value::{Arg, Bound};

use crate::{
  core::{ElementRef, Signal},
  node::Element,
};

/// A value from another language.
pub enum DynValue {
  Null,
  Bool(bool),
  Number(f64),
  String(Arc<str>),
  Array(Vec<DynValue>),
  /// Keys in the order they were given.
  Map(Vec<(Arc<str>, DynValue)>),
  Callback(DynCallback),
  Element(Box<Element>),
  /// A lurq signal, shared: what a control is bound to.
  Signal(DynSignal),
  /// What a binding knows an element by, given to it with `ref_element`.
  Ref(ElementRef),
  /// What a picture, a video or a sound is read from, as the binding resolved it: a file, bytes, an address.
  Source(crate::resources::Source),
  /// A value of Rust's a binding holds without reading it, and gives where it is taken: a form's field, a form.
  Native(NativeValue),
}

/// A value of Rust's a binding carries from where lurq made it (`ctx.form`) to where lurq takes it (`<Form form>`):
/// what it is, for a message and the binding's types, and the value.
#[derive(Clone)]
pub struct NativeValue {
  pub kind: &'static str,
  value: Arc<dyn std::any::Any + Send + Sync>,
}

impl NativeValue {
  pub fn new<T: std::any::Any + Send + Sync>(kind: &'static str, value: T) -> Self {
    Self {
      kind,
      value: Arc::new(value),
    }
  }

  /// The value, where it is a `T`.
  pub fn get<T: std::any::Any>(&self) -> Option<&T> {
    self.value.downcast_ref::<T>()
  }

  pub fn same(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.value, &other.value)
  }
}

impl fmt::Debug for NativeValue {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Native({})", self.kind)
  }
}

/// A lurq signal of one of the kinds a binding shares.
#[derive(Clone, Debug)]
pub enum DynSignal {
  Number(Signal<f64>),
  Text(Signal<String>),
  Flag(Signal<bool>),
  /// A signal of any other value (a list, a map, nothing): read as the type a prop takes, and set as its value.
  Value(Signal<DynData>),
}

impl DynSignal {
  pub fn id(&self) -> usize {
    match self {
      Self::Number(signal) => signal.id(),
      Self::Text(signal) => signal.id(),
      Self::Flag(signal) => signal.id(),
      Self::Value(signal) => signal.id(),
    }
  }
}

impl DynValue {
  pub fn string(text: impl Into<Arc<str>>) -> Self {
    Self::String(text.into())
  }

  pub fn map<K: Into<Arc<str>>>(entries: impl IntoIterator<Item = (K, DynValue)>) -> Self {
    Self::Map(entries.into_iter().map(|(key, value)| (key.into(), value)).collect())
  }

  /// The value's entry under `key`, if it is a map that has one.
  pub fn get(&self, key: &str) -> Option<&DynValue> {
    match self {
      Self::Map(entries) => entries.iter().find(|(name, _)| &**name == key).map(|(_, value)| value),
      _ => None,
    }
  }

  /// The value again, where it holds no element (an element is the tree's, once).
  pub fn try_clone(&self) -> Option<Self> {
    Some(match self {
      Self::Null => Self::Null,
      Self::Bool(value) => Self::Bool(*value),
      Self::Number(value) => Self::Number(*value),
      Self::String(text) => Self::String(text.clone()),
      Self::Array(items) => Self::Array(items.iter().map(Self::try_clone).collect::<Option<_>>()?),
      Self::Map(entries) => Self::Map(
        entries
          .iter()
          .map(|(key, value)| Some((key.clone(), value.try_clone()?)))
          .collect::<Option<_>>()?,
      ),
      Self::Callback(callback) => Self::Callback(callback.clone()),
      Self::Element(_) => return None,
      Self::Signal(signal) => Self::Signal(signal.clone()),
      Self::Ref(element) => Self::Ref(element.clone()),
      Self::Source(source) => Self::Source(source.clone()),
      Self::Native(value) => Self::Native(value.clone()),
    })
  }

  /// What the value is, for a message: `a number`, `"left"`, `a map`.
  pub fn describe(&self) -> String {
    match self {
      Self::Null => "nothing".into(),
      Self::Bool(value) => value.to_string(),
      Self::Number(value) => value.to_string(),
      Self::String(text) => format!("{text:?}"),
      Self::Array(items) => format!("a list of {}", items.len()),
      Self::Map(_) => "a map".into(),
      Self::Callback(_) => "a function".into(),
      Self::Element(_) => "an element".into(),
      Self::Signal(DynSignal::Number(_)) => "a signal of a number".into(),
      Self::Signal(DynSignal::Text(_)) => "a signal of a string".into(),
      Self::Signal(DynSignal::Flag(_)) => "a signal of a boolean".into(),
      Self::Signal(DynSignal::Value(_)) => "a signal of a value".into(),
      Self::Ref(_) => "an element ref".into(),
      Self::Source(_) => "a source".into(),
      Self::Native(value) => format!("a {}", value.kind),
    }
  }
}

impl fmt::Debug for DynValue {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Null => f.write_str("Null"),
      Self::Bool(value) => write!(f, "Bool({value})"),
      Self::Number(value) => write!(f, "Number({value})"),
      Self::String(text) => write!(f, "String({text:?})"),
      Self::Array(items) => f.debug_list().entries(items).finish(),
      Self::Map(entries) => f
        .debug_map()
        .entries(entries.iter().map(|(key, value)| (key, value)))
        .finish(),
      Self::Callback(_) => f.write_str("Callback"),
      Self::Element(_) => f.write_str("Element"),
      Self::Signal(signal) => write!(f, "{signal:?}"),
      Self::Ref(_) => f.write_str("Ref"),
      Self::Source(source) => write!(f, "Source({:x})", source.cache_key()),
      Self::Native(value) => write!(f, "{value:?}"),
    }
  }
}

impl PartialEq for DynValue {
  fn eq(&self, other: &Self) -> bool {
    match (self, other) {
      (Self::Null, Self::Null) => true,
      (Self::Bool(a), Self::Bool(b)) => a == b,
      (Self::Number(a), Self::Number(b)) => a == b,
      (Self::String(a), Self::String(b)) => a == b,
      (Self::Array(a), Self::Array(b)) => a == b,
      (Self::Map(a), Self::Map(b)) => a == b,
      (Self::Callback(a), Self::Callback(b)) => Arc::ptr_eq(&a.0, &b.0),
      (Self::Signal(a), Self::Signal(b)) => a.id() == b.id(),
      (Self::Source(a), Self::Source(b)) => a.cache_key() == b.cache_key(),
      (Self::Native(a), Self::Native(b)) => a.same(b),
      _ => false,
    }
  }
}

/// A value of another language that is data alone (no function, element or signal): what a signal of a list, a map
/// or nothing holds ([`DynSignal::Value`]).
#[derive(Clone, Debug, PartialEq)]
pub enum DynData {
  Null,
  Bool(bool),
  Number(f64),
  String(Arc<str>),
  Array(Vec<DynData>),
  Map(Vec<(Arc<str>, DynData)>),
}

impl DynData {
  /// The value as data, where it is data alone.
  pub fn of(value: &DynValue) -> Option<Self> {
    Some(match value {
      DynValue::Null => Self::Null,
      DynValue::Bool(value) => Self::Bool(*value),
      DynValue::Number(value) => Self::Number(*value),
      DynValue::String(text) => Self::String(text.clone()),
      DynValue::Array(items) => Self::Array(items.iter().map(Self::of).collect::<Option<_>>()?),
      DynValue::Map(entries) => Self::Map(
        entries
          .iter()
          .map(|(key, value)| Some((key.clone(), Self::of(value)?)))
          .collect::<Option<_>>()?,
      ),
      _ => return None,
    })
  }

  pub fn value(&self) -> DynValue {
    match self {
      Self::Null => DynValue::Null,
      Self::Bool(value) => DynValue::Bool(*value),
      Self::Number(value) => DynValue::Number(*value),
      Self::String(text) => DynValue::String(text.clone()),
      Self::Array(items) => DynValue::Array(items.iter().map(Self::value).collect()),
      Self::Map(entries) => DynValue::Map(
        entries
          .iter()
          .map(|(key, value)| (key.clone(), value.value()))
          .collect(),
      ),
    }
  }
}

impl crate::app::component::DevtoolsInspectable for DynData {
  fn inspect(&self, formatter: &mut crate::app::component::DevtoolsFormatter<'_>) {
    formatter.value("DynData", format!("{self:?}"));
  }
}

/// A function of another language, called with a value and answering one.
///
/// What an event handler answers tells lurq what to do with the event: a map with `prevent_default: true` prevents
/// its default, with `stop_propagation: true` stops it; anything else does neither.
#[derive(Clone)]
pub struct DynCallback(Arc<dyn Fn(DynValue) -> DynValue + Send + Sync>);

impl DynCallback {
  pub fn new(f: impl Fn(DynValue) -> DynValue + Send + Sync + 'static) -> Self {
    Self(Arc::new(f))
  }

  pub fn call(&self, value: DynValue) -> DynValue {
    (self.0)(value)
  }
}

impl fmt::Debug for DynCallback {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("DynCallback")
  }
}

/// What went wrong building an element from values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DynError {
  /// No intrinsic of that name.
  UnknownElement(String),
  /// No modifier of that name, on that element.
  UnknownModifier { element: String, modifier: String },
  /// A modifier given a value it does not take.
  Value {
    modifier: String,
    expected: String,
    got: String,
  },
}

impl fmt::Display for DynError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::UnknownElement(name) => write!(f, "there is no element named {name}"),
      Self::UnknownModifier { element, modifier } => write!(f, "{element} has no property {modifier}"),
      Self::Value {
        modifier,
        expected,
        got,
      } => write!(f, "{modifier} takes {expected}, not {got}"),
    }
  }
}

impl std::error::Error for DynError {}

/// The props of a value built from a map: what [`DynType::Props`] holds.
#[derive(Clone, Copy)]
pub struct PropsOf {
  /// The type's name: what a binding's types call it.
  pub name: &'static str,
  pub props: fn() -> &'static [Property],
}

impl PropsOf {
  pub fn props(self) -> &'static [Property] {
    (self.props)()
  }
}

impl PartialEq for PropsOf {
  fn eq(&self, other: &Self) -> bool {
    std::ptr::eq(self.props(), other.props())
  }
}

impl Eq for PropsOf {}

impl fmt::Debug for PropsOf {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{} props", self.props().len())
  }
}

/// What a modifier or an intrinsic's own property takes, for a binding to write its language's types from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynType {
  Bool,
  Number,
  String,
  /// A list of strings or one string.
  Strings,
  /// `"#rrggbb"`, `"#rrggbbaa"`, `"rgb(..)"` and the other forms `Color::parse` reads.
  Color,
  /// A number of logical pixels, `"50%"` of the parent, or `"auto"`.
  Length,
  /// `[x, y]`.
  Point,
  /// `[width, height]` of lengths.
  Size,
  /// A number for every side, `[vertical, horizontal]`, `[top, right, bottom, left]`, or a map of `top`, `right`,
  /// `bottom`, `left`, `horizontal`, `vertical`, `start`, `end`.
  Edges,
  /// A number for every corner, or `[top_left, top_right, bottom_right, bottom_left]`.
  Corners,
  /// `[width, color]`, or a map of `width`, `color` and `placement` (`inside`, `outside`, `center`).
  Border,
  /// A map of `background`, `foreground`, `opacity`, `corner_radius`, `border`, `padding`, `width`, `height`,
  /// `cursor`: the look of a state (hovered, pressed, focused).
  Style,
  /// One of the names.
  Enum(&'static [&'static str]),
  /// A key a choice is told apart by: a string, a number, a boolean or nothing ([`DynKey`]).
  Key,
  /// Any data, as the binding gives it: a table's row ([`DynData`]).
  Data,
  /// A value of Rust's of this kind, as lurq gave it ([`NativeValue`]).
  Native(&'static str),
  /// A value of the kind, or a signal of it the control is bound to.
  Value(ValueKind),
  /// A signal of a value of this type, shared; or a value, which a signal of the component's own starts at.
  Signal(&'static DynType),
  /// What `ref_element` is given: an element ref.
  Ref,
  /// The options of a choice: a list of strings, or of maps of `value` and `label`.
  Options,
  /// A list of values of these types, in order: what a modifier of more than one parameter takes.
  Args(&'static [DynType]),
  /// A map of these keys, each of its type, any of them left out.
  Struct(&'static [(&'static str, DynType)]),
  /// An element a binding describes (JSX), or a list of them.
  Element,
  /// A map of these props: a value built as a component is (a menu's item, a part's style).
  Props(PropsOf),
  /// A list of values of this type.
  List(&'static DynType),
  /// A value of this type, or nothing.
  Nullable(&'static DynType),
  /// What a picture, a video or a sound is read from: an address (`http://`, `https://`), a path of a file, or a
  /// source the binding made ([`DynValue::Source`]: bytes, a path it resolved, an address with headers).
  Source,
  /// A function called with the event, given as a map of the event's kind.
  Handler(EventKind),
  /// An event of the kind, as a map: what a callback of more than one value is given beside its value.
  Event(EventKind),
}

/// The kinds of event a handler is called with, and the maps they are given as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
  /// `x`, `y`, `button` (`left`, `right`, `middle`, `back`, `forward`), `shift`, `ctrl`, `alt`, `meta`,
  /// `from_keyboard`, `pointer` (`mouse`, `touch`, `pen`).
  Mouse,
  /// `key`, `code`, `shift`, `ctrl`, `alt`, `meta`, `repeat`, `text_input_focused`.
  Key,
  /// Called with nothing.
  Void,
  /// Called with the control's new value.
  Value(ValueKind),
  /// Called with a map of these keys, each with its type in TypeScript (`"number"`, `"string | null"`).
  Fields(&'static [(&'static str, &'static str)]),
  /// Called with a value of this type, or with a list of them for more than one.
  Values(&'static [DynType]),
  /// A video or a sound opened: `duration` (seconds, or nothing for what has no end), `width` and `height` of its
  /// picture (or nothing), `sound`.
  Media,
  /// It did not load: `kind` (`not_found`, `denied`, `timed_out`, `too_large`, `server`, `network`,
  /// `not_a_picture`, `unsupported`, `unavailable`, `other`), `message` in English, `status` for a server's answer.
  Failure,
}

/// The kinds of value a control takes and gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueKind {
  Number,
  Text,
  Flag,
}

/// The names of a table of names and values, for its [`DynType::Enum`].
pub(crate) const fn names<T, const N: usize>(table: &[(&'static str, T); N]) -> [&'static str; N] {
  let mut names = [""; N];
  let mut index = 0;
  while index < N {
    names[index] = table[index].0;
    index += 1;
  }
  names
}

/// A modifier, or an intrinsic's own property.
#[derive(Clone, Copy, Debug)]
pub struct Property {
  pub name: &'static str,
  pub ty: DynType,
  pub doc: &'static str,
}

/// The properties a binding gives an intrinsic, by name, taken one by one.
#[derive(Debug, Default)]
pub struct DynProps {
  entries: Vec<(Arc<str>, DynValue)>,
}

impl DynProps {
  pub fn new<K: Into<Arc<str>>>(entries: impl IntoIterator<Item = (K, DynValue)>) -> Self {
    Self {
      entries: entries.into_iter().map(|(key, value)| (key.into(), value)).collect(),
    }
  }

  /// The props a binding gave as a map, for a value built from them (`FromDyn` of a component or a builder): the
  /// name to say in an error, and the props.
  ///
  /// Where the value's `new` takes one text (`shorthand`, its name), the text alone stands for the map of it.
  pub fn of(arg: Arg, expected: &str, shorthand: Option<&'static str>) -> Result<(String, Self), DynError> {
    let error = arg.error(expected);
    let name = arg.name().to_owned();
    match (arg.into_value(), shorthand) {
      (DynValue::Map(entries), _) => Ok((name, Self { entries })),
      (text @ DynValue::String(_), Some(key)) => Ok((name, Self::new([(key, text)]))),
      _ => Err(error),
    }
  }

  /// Every prop was taken: one left is a prop the value does not have.
  pub fn done(self, name: &str) -> Result<(), DynError> {
    match self
      .entries
      .into_iter()
      .find(|(_, value)| !matches!(value, DynValue::Null))
    {
      None => Ok(()),
      Some((key, _)) => Err(DynError::UnknownModifier {
        element: name.to_owned(),
        modifier: key.to_string(),
      }),
    }
  }

  /// Takes the property `name`, if it was given and is not null.
  pub fn take(&mut self, name: &'static str) -> Option<Arg> {
    let index = self.entries.iter().position(|(key, _)| &**key == name)?;
    let (_, value) = self.entries.remove(index);
    (!matches!(value, DynValue::Null)).then(|| Arg::new(name, value))
  }

  fn into_rest(self) -> Vec<(Arc<str>, DynValue)> {
    self.entries
  }
}

impl Element {
  /// Gives the element the modifier `name` with `value`, as its builder's method of that name would: `padding`,
  /// `background`, `on_click`. Null takes nothing away and changes nothing. See [`modifiers`] for every name.
  pub fn set_dynamic(&mut self, name: &str, value: DynValue) -> Result<(), DynError> {
    if matches!(value, DynValue::Null) {
      return Ok(());
    }
    modifiers::apply(&mut self.node, name, value).map_err(|error| match error {
      DynError::UnknownModifier { modifier, .. } => DynError::UnknownModifier {
        element: self.node.tag_name().to_string(),
        modifier,
      },
      error => error,
    })
  }
}
