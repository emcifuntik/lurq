//! lurq's building blocks that are components of props (`Draggable::mount(ctx, props, child)`), built by name: their
//! props read as their builder's (`#[dynamic_builder]`), their content given as their children, and the component
//! declared where the element is placed (`Element::component`).

use super::{Children, DynApply, DynError, DynProps, Intrinsic};
use crate::{
  components::{
    ActivityIndicatorProps, DragContainer, DragContainerProps, Draggable, DraggableProps, PullToRefresh,
    PullToRefreshProps, SwipeRow, SwipeRowProps, ZoomScroll, ZoomScrollProps,
  },
  node::Element,
};

/// The one element of `children`: what a component of one child is given; more than one in a column.
fn one(children: Vec<Element>) -> Option<Element> {
  match children.len() {
    0 => None,
    1 => children.into_iter().next(),
    _ => Some(crate::components::Column::new().with_children(children).into()),
  }
}

fn draggable(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let mut made = DraggableProps::dynamic_make(props)?;
  made.child = one(children);
  Ok(Element::component::<Draggable>(made))
}

fn drag_container(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let mut made = DragContainerProps::dynamic_make(props)?;
  made.child = one(children);
  Ok(Element::component::<DragContainer>(made))
}

fn activity_indicator(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  Ok(Element::component::<crate::components::refresh::ActivityIndicator>(
    ActivityIndicatorProps::dynamic_make(props)?,
  ))
}

fn pull_to_refresh(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = PullToRefreshProps::dynamic_make(props)?;
  Ok(Element::component_with::<PullToRefresh>(
    made,
    one(children).into_iter().collect(),
  ))
}

fn swipe_row(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = SwipeRowProps::dynamic_make(props)?;
  Ok(Element::component_with::<SwipeRow>(
    made,
    one(children).into_iter().collect(),
  ))
}

fn zoom_scroll(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
  let made = ZoomScrollProps::dynamic_make(props)?;
  Ok(Element::component_with::<ZoomScroll>(
    made,
    one(children).into_iter().collect(),
  ))
}

#[cfg(feature = "markdown")]
fn markdown(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
  let made = crate::components::MarkdownProps::dynamic_make(props)?;
  Ok(Element::component::<crate::components::Markdown>(made))
}

pub(super) fn intrinsics() -> Vec<Intrinsic> {
  #[allow(unused_mut)]
  let mut all = vec![
    Intrinsic::generated(
      "Draggable",
      "lurq's Draggable: its child moved by a drag, told its start, its moves and its end.",
      Children::Elements,
      <DraggableProps as DynApply>::dynamic_props(),
      draggable,
    ),
    Intrinsic::generated(
      "DragContainer",
      "lurq's DragContainer: the bounds its draggable children are kept in.",
      Children::Elements,
      <DragContainerProps as DynApply>::dynamic_props(),
      drag_container,
    ),
    Intrinsic::generated(
      "ActivityIndicator",
      "lurq's ActivityIndicator: a spinner of the platform's look.",
      Children::None,
      <ActivityIndicatorProps as DynApply>::dynamic_props(),
      activity_indicator,
    ),
    Intrinsic::generated(
      "PullToRefresh",
      "lurq's PullToRefresh: its list refreshed by a pull past its top.",
      Children::Elements,
      <PullToRefreshProps as DynApply>::dynamic_props(),
      pull_to_refresh,
    ),
    Intrinsic::generated(
      "SwipeRow",
      "lurq's SwipeRow: its content swiped aside to show its actions.",
      Children::Elements,
      <SwipeRowProps as DynApply>::dynamic_props(),
      swipe_row,
    ),
    Intrinsic::generated(
      "ZoomScroll",
      "lurq's ZoomScroll: its content zoomed by a pinch, a wheel or a double tap, and scrolled.",
      Children::Elements,
      <ZoomScrollProps as DynApply>::dynamic_props(),
      zoom_scroll,
    ),
  ];
  #[cfg(feature = "markdown")]
  all.push(Intrinsic::generated(
    "Markdown",
    "lurq's Markdown: a document of Markdown, drawn.",
    Children::None,
    <crate::components::MarkdownProps as DynApply>::dynamic_props(),
    markdown,
  ));
  #[cfg(feature = "form")]
  all.extend(forms::intrinsics());
  all
}

/// The setters of each building block's props a binding cannot give yet: for the coverage test.
pub(super) fn coverage() -> Vec<(&'static str, Vec<&'static str>)> {
  #[allow(unused_mut)]
  let mut all = vec![
    ("Draggable", DraggableProps::dynamic_left_out()),
    ("DragContainer", DragContainerProps::dynamic_left_out()),
    ("ActivityIndicator", ActivityIndicatorProps::dynamic_left_out()),
    ("PullToRefresh", PullToRefreshProps::dynamic_left_out()),
    ("SwipeRow", SwipeRowProps::dynamic_left_out()),
    ("ZoomScroll", ZoomScrollProps::dynamic_left_out()),
  ];
  #[cfg(feature = "markdown")]
  all.push(("Markdown", crate::components::MarkdownProps::dynamic_left_out()));
  #[cfg(feature = "form")]
  all.extend(forms::coverage());
  all
}

/// lurq's forms: `<Form form>` and the inputs of its fields, each given the field `ctx.form` made.
#[cfg(feature = "form")]
mod forms {
  use super::{Children, DynApply, DynError, DynProps, Intrinsic, one};
  use crate::{
    components::{
      Form, FormCheckboxInput, FormCheckboxInputProps, FormControlField, FormFieldProps, FormPrimaryButton,
      FormPrimaryButtonProps, FormProps, FormRangeSliderInput, FormRangeSliderInputProps, FormSecondaryButton,
      FormSecondaryButtonProps, FormSliderInput, FormSliderInputProps, FormTextInput, FormTextInputProps,
    },
    node::Element,
  };

  fn form(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
    let made = FormProps::dynamic_make(props)?;
    Ok(Form::element(made, one(children).unwrap_or_default()))
  }

  macro_rules! input {
    ($build:ident, $props:ty, $component:ty) => {
      fn $build(props: &mut DynProps, _: Vec<Element>) -> Result<Element, DynError> {
        Ok(Element::component::<$component>(<$props>::dynamic_make(props)?))
      }
    };
  }

  input!(text_input, FormTextInputProps, FormTextInput);
  input!(checkbox_input, FormCheckboxInputProps, FormCheckboxInput);
  input!(slider_input, FormSliderInputProps, FormSliderInput);
  input!(range_slider_input, FormRangeSliderInputProps, FormRangeSliderInput);
  input!(primary_button, FormPrimaryButtonProps, FormPrimaryButton);
  input!(secondary_button, FormSecondaryButtonProps, FormSecondaryButton);

  macro_rules! field {
    ($build:ident, $ty:ty) => {
      fn $build(props: &mut DynProps, children: Vec<Element>) -> Result<Element, DynError> {
        let made = <FormFieldProps<$ty>>::dynamic_make(props)?;
        Ok(Element::component_with::<FormControlField<$ty>>(made, children))
      }
    };
  }

  field!(text_field, String);
  field!(number_field, f64);
  field!(flag_field, bool);
  field!(range_field, (f64, f64));

  pub(super) fn intrinsics() -> Vec<Intrinsic> {
    let make = |name, doc, children, props, build| Intrinsic::generated(name, doc, children, props, build);
    vec![
      make(
        "Form",
        "lurq's Form: the fields of the form it is given, submitted by Enter and its submit button.",
        Children::Elements,
        <FormProps as DynApply>::dynamic_props(),
        form,
      ),
      make(
        "FormTextInput",
        "lurq's FormTextInput: a text field of a form, its label, hint and error.",
        Children::None,
        <FormTextInputProps as DynApply>::dynamic_props(),
        text_input,
      ),
      make(
        "FormCheckboxInput",
        "lurq's FormCheckboxInput: a flag field of a form.",
        Children::None,
        <FormCheckboxInputProps as DynApply>::dynamic_props(),
        checkbox_input,
      ),
      make(
        "FormSliderInput",
        "lurq's FormSliderInput: a number field of a form, by a slider.",
        Children::None,
        <FormSliderInputProps as DynApply>::dynamic_props(),
        slider_input,
      ),
      make(
        "FormRangeSliderInput",
        "lurq's FormRangeSliderInput: a range field of a form, by a slider of two thumbs.",
        Children::None,
        <FormRangeSliderInputProps as DynApply>::dynamic_props(),
        range_slider_input,
      ),
      make(
        "FormPrimaryButton",
        "lurq's FormPrimaryButton: a form's button, its submit where it says so.",
        Children::None,
        <FormPrimaryButtonProps as DynApply>::dynamic_props(),
        primary_button,
      ),
      make(
        "FormSecondaryButton",
        "lurq's FormSecondaryButton: a form's other button.",
        Children::None,
        <FormSecondaryButtonProps as DynApply>::dynamic_props(),
        secondary_button,
      ),
      make(
        "FormField",
        "lurq's FormField: the label, hint and error of a text field around its own control.",
        Children::Elements,
        <FormFieldProps<String> as DynApply>::dynamic_props(),
        text_field,
      ),
      make(
        "FormNumberField",
        "lurq's FormField of a number field around its own control.",
        Children::Elements,
        <FormFieldProps<f64> as DynApply>::dynamic_props(),
        number_field,
      ),
      make(
        "FormFlagField",
        "lurq's FormField of a flag field around its own control.",
        Children::Elements,
        <FormFieldProps<bool> as DynApply>::dynamic_props(),
        flag_field,
      ),
      make(
        "FormRangeField",
        "lurq's FormField of a range field around its own control.",
        Children::Elements,
        <FormFieldProps<(f64, f64)> as DynApply>::dynamic_props(),
        range_field,
      ),
    ]
  }

  pub(super) fn coverage() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
      ("Form", FormProps::dynamic_left_out()),
      ("FormTextInput", FormTextInputProps::dynamic_left_out()),
      ("FormCheckboxInput", FormCheckboxInputProps::dynamic_left_out()),
      ("FormSliderInput", FormSliderInputProps::dynamic_left_out()),
      ("FormRangeSliderInput", FormRangeSliderInputProps::dynamic_left_out()),
      ("FormPrimaryButton", FormPrimaryButtonProps::dynamic_left_out()),
      ("FormSecondaryButton", FormSecondaryButtonProps::dynamic_left_out()),
      ("FormField", <FormFieldProps<String>>::dynamic_left_out()),
    ]
  }
}
