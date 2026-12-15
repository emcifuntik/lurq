//! Controls and the design system's components, built by name: the engine's `TextInput`, and `lurq::ui`'s `Button`,
//! `Input`, `Field`, `Checkbox`, `Switch`, `Slider`, `Select` and `Card`.
//!
//! A control's value is a value with a handler of its changes (`checked` and `on_change`), or a signal it is bound to
//! (`checked` a signal of a boolean). `Input` and `TextInput` are bound to a signal of a string alone: a binding that
//! offers a value with a handler keeps the signal (lurq_js's own `Input` does).

use std::sync::Arc;

use super::{
  DynError, DynProps, DynType, EventKind, Property, ValueKind,
  events::{on_flag, on_mouse, on_number, on_text},
  value::Bound,
};
use crate::{components, node::Element, ui};

macro_rules! property {
  ($name:literal, $ty:expr, $doc:literal) => {
    Property {
      name: $name,
      ty: $ty,
      doc: $doc,
    }
  };
}

fn text(props: &mut DynProps, name: &'static str) -> Result<Option<Arc<str>>, DynError> {
  props.take(name).map(|arg| arg.string()).transpose()
}

fn flag(props: &mut DynProps, name: &'static str) -> Result<Option<bool>, DynError> {
  props.take(name).map(|arg| arg.bool()).transpose()
}

fn number(props: &mut DynProps, name: &'static str) -> Result<Option<f64>, DynError> {
  props.take(name).map(|arg| arg.number()).transpose()
}

fn required<T>(value: Option<T>, element: &str, name: &str, expected: &str) -> Result<T, DynError> {
  value.ok_or_else(|| DynError::Value {
    modifier: name.to_owned(),
    expected: format!("{expected} ({element} needs it)"),
    got: "nothing".into(),
  })
}

pub(super) const TEXT_INPUT_PROPS: &[Property] = &[
  property!(
    "value",
    DynType::Value(ValueKind::Text),
    "The signal of the text it edits."
  ),
  property!("placeholder", DynType::String, "What it shows while it is empty."),
];

pub(super) fn text_input(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let value = required(props.take("value"), "TextInput", "value", "a signal of a string")?.text_signal()?;
  let mut input = components::TextInput::new(value);
  if let Some(placeholder) = text(props, "placeholder")? {
    input = input.placeholder(&placeholder);
  }
  Ok(input.into())
}

pub(super) const BUTTON_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!("text", DynType::String, "Its label: its text children."),
  property!(
    "variant",
    DynType::String,
    "The theme's variant: primary, secondary, ghost, danger…"
  ),
  property!("size", DynType::String, "The theme's size: small, medium, large."),
  property!("icon", DynType::String, "The icon before the label, by name."),
  property!("trailing_icon", DynType::String, "The icon after the label, by name."),
  property!(
    "icon_only",
    DynType::Bool,
    "Shows the icon alone; the label is what a reader says."
  ),
  property!("loading", DynType::Bool, "Shows that what it does is under way."),
  property!("disabled", DynType::Bool, "Takes no press."),
  property!("full_width", DynType::Bool, "As wide as its parent."),
  property!("on_click", DynType::Handler(EventKind::Mouse), "Pressed."),
];

pub(super) fn button(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let mut button = ui::Button::new(&text(props, "text")?.unwrap_or_default());
  if let Some(id) = text(props, "id")? {
    button = button.id(id);
  }
  if let Some(variant) = text(props, "variant")? {
    button = button.variant(&*variant);
  }
  if let Some(size) = text(props, "size")? {
    button = button.size(&*size);
  }
  if let Some(icon) = text(props, "icon")? {
    button = button.icon(&*icon);
  }
  if let Some(icon) = text(props, "trailing_icon")? {
    button = button.trailing_icon(&*icon);
  }
  if let Some(icon_only) = flag(props, "icon_only")? {
    button = button.icon_only(icon_only);
  }
  if let Some(loading) = flag(props, "loading")? {
    button = button.loading(loading);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    button = button.disabled(disabled);
  }
  if let Some(full_width) = flag(props, "full_width")? {
    button = button.full_width(full_width);
  }
  if let Some(arg) = props.take("on_click") {
    button = button.on_click(on_mouse(arg.callback()?));
  }
  Ok(button.into())
}

pub(super) const INPUT_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!(
    "value",
    DynType::Value(ValueKind::Text),
    "The signal of the text it edits."
  ),
  property!("placeholder", DynType::String, "What it shows while it is empty."),
  property!(
    "label",
    DynType::String,
    "What a reader says it is, where no field labels it."
  ),
  property!("icon", DynType::String, "The icon at its start, by name."),
  property!("size", DynType::String, "The theme's size."),
  property!("invalid", DynType::Bool, "Shows that its value is wrong."),
  property!("warning", DynType::Bool, "Shows a warning."),
  property!("valid", DynType::Bool, "Shows that its value is right."),
  property!("read_only", DynType::Bool, "Can be read and selected, not edited."),
  property!("disabled", DynType::Bool, "Takes no input."),
  property!("full_width", DynType::Bool, "As wide as its parent."),
  property!(
    "on_submit",
    DynType::Handler(EventKind::Value(ValueKind::Text)),
    "Enter pressed in it."
  ),
];

pub(super) fn input(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let value = required(props.take("value"), "Input", "value", "a signal of a string")?.text_signal()?;
  let mut input = ui::Input::new(value);
  if let Some(id) = text(props, "id")? {
    input = input.id(id);
  }
  if let Some(placeholder) = text(props, "placeholder")? {
    input = input.placeholder(&placeholder);
  }
  if let Some(label) = text(props, "label")? {
    input = input.label(&label);
  }
  if let Some(icon) = text(props, "icon")? {
    input = input.icon(&*icon);
  }
  if let Some(size) = text(props, "size")? {
    input = input.size(&*size);
  }
  if let Some(invalid) = flag(props, "invalid")? {
    input = input.invalid(invalid);
  }
  if let Some(warning) = flag(props, "warning")? {
    input = input.warning(warning);
  }
  if let Some(valid) = flag(props, "valid")? {
    input = input.valid(valid);
  }
  if let Some(read_only) = flag(props, "read_only")? {
    input = input.read_only(read_only);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    input = input.disabled(disabled);
  }
  if let Some(full_width) = flag(props, "full_width")? {
    input = input.full_width(full_width);
  }
  if let Some(arg) = props.take("on_submit") {
    input = input.on_submit(on_text(arg.callback()?));
  }
  Ok(input.into())
}

pub(super) const FIELD_PROPS: &[Property] = &[
  property!("label", DynType::String, "What it asks for."),
  property!("description", DynType::String, "A line under the label that says more."),
  property!(
    "error",
    DynType::String,
    "What is wrong with the value, shown under it."
  ),
  property!("required", DynType::Bool, "Marks it as required."),
  property!("optional", DynType::Bool, "Marks it as optional."),
  property!("invalid", DynType::Bool, "Shows that its value is wrong."),
  property!("warning", DynType::Bool, "Shows a warning."),
  property!("valid", DynType::Bool, "Shows that its value is right."),
  property!("disabled", DynType::Bool, "Shows it disabled."),
  property!("full_width", DynType::Bool, "As wide as its parent."),
];

pub(super) fn field(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let control = children
    .into_iter()
    .next()
    .unwrap_or_else(|| components::Column::new().into());
  let mut field = ui::Field::new(&text(props, "label")?.unwrap_or_default(), control);
  if let Some(description) = text(props, "description")? {
    field = field.description(&description);
  }
  if let Some(error) = text(props, "error")? {
    field = field.error(&error);
  }
  if let Some(required) = flag(props, "required")? {
    field = field.required(required);
  }
  if let Some(optional) = flag(props, "optional")? {
    field = field.optional(optional);
  }
  if let Some(invalid) = flag(props, "invalid")? {
    field = field.invalid(invalid);
  }
  if let Some(warning) = flag(props, "warning")? {
    field = field.warning(warning);
  }
  if let Some(valid) = flag(props, "valid")? {
    field = field.valid(valid);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    field = field.disabled(disabled);
  }
  if let Some(full_width) = flag(props, "full_width")? {
    field = field.full_width(full_width);
  }
  Ok(field.into())
}

pub(super) const CHECKBOX_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!("text", DynType::String, "Its label: its text children."),
  property!(
    "checked",
    DynType::Value(ValueKind::Flag),
    "Whether it is checked, or the signal it is bound to."
  ),
  property!(
    "indeterminate",
    DynType::Bool,
    "Shows neither checked nor not: some of a group are."
  ),
  property!("invalid", DynType::Bool, "Shows that its value is wrong."),
  property!("disabled", DynType::Bool, "Takes no press."),
  property!(
    "on_change",
    DynType::Handler(EventKind::Value(ValueKind::Flag)),
    "Pressed: what it is to be now."
  ),
];

pub(super) fn checkbox(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let mut checkbox = ui::Checkbox::new(&text(props, "text")?.unwrap_or_default());
  if let Some(id) = text(props, "id")? {
    checkbox = checkbox.id(id);
  }
  if let Some(arg) = props.take("checked") {
    checkbox = match arg.flag_value()? {
      Bound::Value(checked) => checkbox.checked(checked),
      Bound::Signal(signal) => checkbox.bind(signal),
    };
  }
  if let Some(indeterminate) = flag(props, "indeterminate")? {
    checkbox = checkbox.indeterminate(indeterminate);
  }
  if let Some(invalid) = flag(props, "invalid")? {
    checkbox = checkbox.invalid(invalid);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    checkbox = checkbox.disabled(disabled);
  }
  if let Some(arg) = props.take("on_change") {
    checkbox = checkbox.on_change(on_flag(arg.callback()?));
  }
  Ok(checkbox.into())
}

pub(super) const SWITCH_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!("text", DynType::String, "Its label: its text children."),
  property!(
    "on",
    DynType::Value(ValueKind::Flag),
    "Whether it is on, or the signal it is bound to."
  ),
  property!("invalid", DynType::Bool, "Shows that its value is wrong."),
  property!("disabled", DynType::Bool, "Takes no press."),
  property!(
    "on_change",
    DynType::Handler(EventKind::Value(ValueKind::Flag)),
    "Pressed: what it is to be now."
  ),
];

pub(super) fn switch(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let mut switch = ui::Switch::new(&text(props, "text")?.unwrap_or_default());
  if let Some(id) = text(props, "id")? {
    switch = switch.id(id);
  }
  if let Some(arg) = props.take("on") {
    switch = match arg.flag_value()? {
      Bound::Value(on) => switch.on(on),
      Bound::Signal(signal) => switch.bind(signal),
    };
  }
  if let Some(invalid) = flag(props, "invalid")? {
    switch = switch.invalid(invalid);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    switch = switch.disabled(disabled);
  }
  if let Some(arg) = props.take("on_change") {
    switch = switch.on_change(on_flag(arg.callback()?));
  }
  Ok(switch.into())
}

pub(super) const SLIDER_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!(
    "value",
    DynType::Value(ValueKind::Number),
    "Its value, or the signal it is bound to."
  ),
  property!("min", DynType::Number, "Its least value."),
  property!("max", DynType::Number, "Its greatest value."),
  property!("step", DynType::Number, "What its value moves by."),
  property!("label", DynType::String, "What a reader says it is."),
  property!("disabled", DynType::Bool, "Takes no input."),
  property!(
    "on_change",
    DynType::Handler(EventKind::Value(ValueKind::Number)),
    "Moved: its new value."
  ),
  property!(
    "on_change_end",
    DynType::Handler(EventKind::Value(ValueKind::Number)),
    "Let go: its value."
  ),
];

pub(super) fn slider(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let changed = props.take("on_change").map(|arg| arg.callback()).transpose()?;
  let value = required(props.take("value"), "Slider", "value", "a number or a signal of one")?.number_value()?;
  // A slider binds to a signal of `i32` or `f32`; a binding's numbers are `f64`, so it is held as a value whose
  // change sets the signal.
  let mut slider = match value {
    Bound::Value(value) => ui::Slider::controlled(value as f32, move |value| {
      if let Some(changed) = &changed {
        on_number(changed.clone())(value);
      }
    }),
    Bound::Signal(signal) => {
      let current = signal.get();
      ui::Slider::controlled(current as f32, move |value| {
        signal.set(value);
        if let Some(changed) = &changed {
          on_number(changed.clone())(value);
        }
      })
    }
  };
  if let Some(id) = text(props, "id")? {
    slider = slider.id(id);
  }
  if let Some(min) = number(props, "min")? {
    slider = slider.min(min);
  }
  if let Some(max) = number(props, "max")? {
    slider = slider.max(max);
  }
  if let Some(step) = number(props, "step")? {
    slider = slider.step(step);
  }
  if let Some(label) = text(props, "label")? {
    slider = slider.label(&label);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    slider = slider.disabled(disabled);
  }
  if let Some(arg) = props.take("on_change_end") {
    slider = slider.on_change_end(on_number(arg.callback()?));
  }
  Ok(slider.into())
}

pub(super) const SELECT_PROPS: &[Property] = &[
  property!(
    "value",
    DynType::Value(ValueKind::Text),
    "The value chosen, or the signal it is bound to."
  ),
  property!(
    "options",
    DynType::Options,
    "What there is to choose: strings, or maps of value and label."
  ),
  property!("placeholder", DynType::String, "What it shows while nothing is chosen."),
  property!("label", DynType::String, "What a reader says it is."),
  property!("size", DynType::String, "The theme's size."),
  property!("invalid", DynType::Bool, "Shows that its value is wrong."),
  property!("disabled", DynType::Bool, "Takes no input."),
  property!("searchable", DynType::Bool, "Has a field to search its options."),
  property!(
    "on_change",
    DynType::Handler(EventKind::Value(ValueKind::Text)),
    "Chosen: the value."
  ),
];

pub(super) fn select(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let options: Vec<components::SelectOption<String>> = match props.take("options") {
    Some(arg) => arg
      .options()?
      .into_iter()
      .map(|(value, label)| components::SelectOption::new(value.to_string(), label))
      .collect(),
    None => Vec::new(),
  };
  let changed = props.take("on_change").map(|arg| arg.callback()).transpose()?;
  let value = required(props.take("value"), "Select", "value", "a string or a signal of one")?.text_value()?;
  let mut select = match value {
    Bound::Value(value) => ui::Select::controlled(value.to_string(), options, move |value: &String| {
      if let Some(changed) = &changed {
        on_text(changed.clone())(value);
      }
    }),
    Bound::Signal(signal) => {
      let mut select = ui::Select::new(signal, options);
      if let Some(changed) = changed {
        select = select.on_change(move |value: &String| on_text(changed.clone())(value));
      }
      select
    }
  };
  if let Some(placeholder) = text(props, "placeholder")? {
    select = select.placeholder(&placeholder);
  }
  if let Some(label) = text(props, "label")? {
    select = select.label(&label);
  }
  if let Some(size) = text(props, "size")? {
    select = select.size(&*size);
  }
  if let Some(invalid) = flag(props, "invalid")? {
    select = select.invalid(invalid);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    select = select.disabled(disabled);
  }
  if let Some(searchable) = flag(props, "searchable")? {
    select = select.searchable(searchable);
  }
  Ok(select.into())
}

pub(super) const CARD_PROPS: &[Property] = &[
  property!(
    "id",
    DynType::String,
    "The id of the control itself: what is pressed, typed in and focused."
  ),
  property!("title", DynType::String, "Its heading."),
  property!("label", DynType::String, "A short word above its heading."),
  property!("description", DynType::String, "A line under its heading."),
  property!("variant", DynType::String, "The theme's variant."),
  property!("size", DynType::String, "The theme's size."),
  property!("disabled", DynType::Bool, "Shows it disabled."),
  property!("on_click", DynType::Handler(EventKind::Mouse), "Pressed, as a whole."),
];

pub(super) fn card(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let mut card = ui::Card::new().children(children);
  if let Some(id) = text(props, "id")? {
    card = card.id(id);
  }
  if let Some(title) = text(props, "title")? {
    card = card.title(&title);
  }
  if let Some(label) = text(props, "label")? {
    card = card.label(&label);
  }
  if let Some(description) = text(props, "description")? {
    card = card.description(&description);
  }
  if let Some(variant) = text(props, "variant")? {
    card = card.variant(&*variant);
  }
  if let Some(size) = text(props, "size")? {
    card = card.size(&*size);
  }
  if let Some(disabled) = flag(props, "disabled")? {
    card = card.disabled(disabled);
  }
  if let Some(arg) = props.take("on_click") {
    card = card.on_click(on_mouse(arg.callback()?));
  }
  Ok(card.into())
}
