use std::time::{Duration, Instant};

use lurq::{
  app::{App, Tree, component::Component, ctx::Ctx, events::MouseButton, theme::PaletteColor},
  components::{
    Column, ErrorVisibility, FormCheckboxInput, FormCheckboxInputProps, FormControlField, FormFieldProps, FormHandle,
    FormOptions, FormPrimaryButton, FormPrimaryButtonProps, FormSecondaryButton, FormSecondaryButtonProps,
    FormSliderInput, FormSliderInputProps, FormTextInput, FormTextInputProps, Text, ValidationResult,
  },
  layout::{quad::QuadContent, text_style::TextStyle},
  node::{Element, color::Color},
  ui::{self, FieldPart},
};

use crate::support::{RenderSnapshot, pointer_click, render_pass_with_app, run_pass};

struct CompoundFieldHost {
  form: FormHandle,
  invalid: bool,
}

impl Component for CompoundFieldHost {
  type Props = bool;

  fn create(ctx: &mut Ctx) -> Self {
    let invalid = *ctx.props::<Self::Props>();
    let form = ctx.form(
      FormOptions::new()
        .field("email", "")
        .validate_string("email", |_value, _values| {
          ValidationResult::invalid("Email is required")
        }),
    );
    if invalid {
      form.validate_field("email");
    }
    Self { form, invalid }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let control = self.form.string_control("email").error_visibility(if self.invalid {
      ErrorVisibility::Always
    } else {
      ErrorVisibility::Never
    });
    ctx.form_view(self.form.clone(), |ctx| {
      Column::new().child(
        ctx.mount_with::<FormControlField<String>>(
          FormFieldProps::new(control)
            .label("Email")
            .hint("We'll never share it."),
          vec![Text::new("input-slot").into()],
        ),
      )
    })
  }
}

#[test]
fn form_control_field_renders_label_slot_child_and_hint() {
  let mut tree = Tree::new();
  tree.mount_root::<CompoundFieldHost>(&mut App::new(), false);
  run_pass(&mut tree);

  assert!(
    tree
      .find_element(|element| element.text_content() == Some("Email"))
      .is_some()
  );
  assert!(
    tree
      .find_element(|element| element.text_content() == Some("input-slot"))
      .is_some()
  );
  assert!(
    tree
      .find_element(|element| element.text_content() == Some("We'll never share it."))
      .is_some()
  );
}

#[test]
fn form_control_field_renders_visible_error_instead_of_hint() {
  let mut tree = Tree::new();
  tree.mount_root::<CompoundFieldHost>(&mut App::new(), true);
  run_pass(&mut tree);

  assert!(
    tree
      .find_element(|element| element.text_content() == Some("Email is required"))
      .is_some()
  );
  assert!(
    tree
      .find_element(|element| element.text_content() == Some("We'll never share it."))
      .is_none()
  );
}

// A form's field is a `ui::Field`, styled by its recipe: in 0.62 it was `FormTheme::field`.
#[test]
fn form_control_field_uses_theme_field_styles() {
  let mut app = App::new();
  app
    .theme()
    .patch_recipe::<ui::Field>(|recipe| recipe.base(FieldPart::Label, |s| s.foreground(PaletteColor::Info)));
  app
    .theme()
    .set_palette_color(PaletteColor::Info, Color::from_hex("#123456"));

  let mut tree = Tree::new();
  tree.mount_root::<CompoundFieldHost>(&mut app, false);
  run_pass(&mut tree);

  let label_style = text_quad_style(&tree, "Email").expect("label text quad should render");
  assert_eq!(label_style.color, Color::from_hex("#123456"));
}

struct BuiltinInputsHost {
  form: FormHandle,
}

impl Component for BuiltinInputsHost {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      form: ctx.form(
        FormOptions::new()
          .field("email", "")
          .field("enabled", false)
          .field("volume", 0.0),
      ),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let volume = self.form.number("volume").get();
    let volume_label = format!("volume={volume:.0}");
    ctx.form_view(self.form.clone(), |ctx| {
      Column::new()
        .width(200.0)
        .child(ctx.mount::<FormTextInput>(FormTextInputProps::new(self.form.string_control("email")).label("Email")))
        .child(
          ctx.mount::<FormCheckboxInput>(
            FormCheckboxInputProps::new(self.form.bool_control("enabled")).label("Enabled"),
          ),
        )
        .child(
          ctx.mount::<FormSliderInput>(
            FormSliderInputProps::new(self.form.number_control("volume"))
              .label("Volume")
              .range(0, 10),
          ),
        )
        .child(Text::new(&volume_label))
    })
  }
}

#[test]
fn builtin_form_inputs_render_field_labels_and_primitives() {
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinInputsHost>(&mut App::new(), ());
  run_pass(&mut tree);

  for label in ["Email", "Enabled", "Volume"] {
    assert!(
      tree
        .find_element(|element| element.text_content() == Some(label))
        .is_some(),
      "{label} label should render"
    );
  }
  // The checkbox is the design system's, a box of its own and no checkbox of the engine's: its label is beside it.
  for tag in ["TextInput", "Slider"] {
    assert!(
      tree.find_element(|element| element.tag_name() == tag).is_some(),
      "{tag} primitive should render"
    );
  }
  assert!(tree.find_element(|element| element.tag_name() == "Checkbox").is_none());
}

#[test]
fn builtin_form_slider_updates_number_control() {
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinInputsHost>(&mut App::new(), ());
  run_pass(&mut tree);
  let rect = tree
    .find_element(|element| element.tag_name() == "Slider")
    .expect("slider should render")
    .bounds();

  pointer_click(
    &mut tree,
    rect.x + rect.width,
    rect.y + rect.height / 2.0,
    MouseButton::Left,
  );
  run_pass(&mut tree);

  assert!(
    tree
      .find_element(|element| element.text_content() == Some("volume=10"))
      .is_some()
  );
}

#[test]
fn builtin_form_text_input_focus_style_renders_on_input_frame() {
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinInputsHost>(&mut App::new(), ());
  run_pass(&mut tree);
  let rect = tree
    .find_element(|element| element.tag_name() == "TextInput")
    .expect("text input should render")
    .bounds();
  let (x, y) = rect.center();

  pointer_click(&mut tree, x, y, MouseButton::Left);
  let focused = settled_pass(&mut tree, &mut App::new());
  // The input's focus: a line of 2 inside its box in the theme's ring, which a click draws too. In 0.62 it was an
  // edge of 1 in `FormTheme::input::border_focus`.
  let ring = Color::from_hex("#71717a");
  let focused_borders = focused
    .rects
    .iter()
    .filter(|rect| rect.stroke_color == ring && rect.stroke == [2.0; 4])
    .collect::<Vec<_>>();

  assert_eq!(focused_borders.len(), 1, "form input focused border should render once");
  assert_eq!(focused_borders[0].width, 200.0);
  assert_eq!(focused_borders[0].height, 36.0);
}

struct BuiltinButtonsHost {
  form: FormHandle,
  submitted: lurq::core::Signal<bool>,
  secondary_clicked: lurq::core::Signal<bool>,
}

impl Component for BuiltinButtonsHost {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    let submitted = ctx.signal(false);
    let secondary_clicked = ctx.signal(false);
    let submitted_for_form = submitted.clone();
    let form = ctx.form(FormOptions::new()).on_submit(move |_| {
      submitted_for_form.set(true);
    });
    Self {
      form,
      submitted,
      secondary_clicked,
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let submitted = self.submitted.get();
    let secondary_clicked = self.secondary_clicked.get();
    let submitted_label = format!("submitted={submitted}");
    let secondary_label = format!("secondary_clicked={secondary_clicked}");
    let secondary_clicked_for_button = self.secondary_clicked.clone();

    ctx.form_view(self.form.clone(), |ctx| {
      Column::new()
        .width(200.0)
        .child(ctx.mount::<FormPrimaryButton>(FormPrimaryButtonProps::new("Save")))
        .child(
          ctx.mount::<FormSecondaryButton>(FormSecondaryButtonProps::new("Cancel").on_click(move |_| {
            secondary_clicked_for_button.set(true);
          })),
        )
        .child(Text::new(&submitted_label))
        .child(Text::new(&secondary_label))
    })
  }
}

#[test]
fn builtin_form_buttons_render_labels() {
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinButtonsHost>(&mut App::new(), ());
  run_pass(&mut tree);

  for label in ["Save", "Cancel"] {
    assert!(
      tree
        .find_element(|element| element.text_content() == Some(label))
        .is_some(),
      "{label} button label should render"
    );
  }
}

#[test]
fn primary_button_submits_by_default_and_secondary_button_does_not() {
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinButtonsHost>(&mut App::new(), ());
  run_pass(&mut tree);
  let save = tree
    .find_element(|element| element.text_content() == Some("Save"))
    .expect("save label should render")
    .bounds();
  let cancel = tree
    .find_element(|element| element.text_content() == Some("Cancel"))
    .expect("cancel label should render")
    .bounds();

  pointer_click(&mut tree, cancel.center().0, cancel.center().1, MouseButton::Left);
  run_pass(&mut tree);

  assert!(
    tree
      .find_element(|element| element.text_content() == Some("secondary_clicked=true"))
      .is_some()
  );
  assert!(
    tree
      .find_element(|element| element.text_content() == Some("submitted=false"))
      .is_some()
  );

  pointer_click(&mut tree, save.center().0, save.center().1, MouseButton::Left);
  run_pass(&mut tree);

  assert!(
    tree
      .find_element(|element| element.text_content() == Some("submitted=true"))
      .is_some()
  );
}

const FOCUS_BORDER: &str = "#ff00ff";

/// An app whose `BorderFocus` role has a colour nothing else uses.
fn focus_app() -> App {
  let app = App::new();
  app
    .theme()
    .set_palette_color(PaletteColor::Ring, Color::from_hex(FOCUS_BORDER));
  app
}

/// Renders what changed, then paints again a second later: a ring that fades in has come in.
fn settled_pass(tree: &mut Tree, app: &mut App) -> RenderSnapshot {
  let now = Instant::now();
  tree.set_animation_clock(Some(now));
  render_pass_with_app(tree, app);
  tree.set_animation_clock(Some(now + Duration::from_secs(1)));
  let snapshot = render_pass_with_app(tree, app);
  tree.set_animation_clock(None);
  snapshot
}

/// How many rings of the focus are painted: lines in the theme's ring color, which nothing else is.
fn focus_border_count(tree: &mut Tree, app: &mut App) -> usize {
  let focus = Color::from_hex(FOCUS_BORDER);
  settled_pass(tree, app)
    .rects
    .iter()
    .filter(|rect| rect.stroke_color == focus && rect.stroke.iter().any(|width| *width > 0.0))
    .count()
}

#[test]
fn builtin_form_buttons_show_theme_focus_border_when_tabbed_to() {
  let mut app = focus_app();
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinButtonsHost>(&mut app, ());
  run_pass(&mut tree);
  assert_eq!(focus_border_count(&mut tree, &mut app), 0);

  tree.key_down("Tab".to_owned(), "Tab".to_owned(), false, false, false);
  assert_eq!(
    focus_border_count(&mut tree, &mut app),
    1,
    "primary button shows its ring"
  );
  tree.key_down("Tab".to_owned(), "Tab".to_owned(), false, false, false);
  assert_eq!(
    focus_border_count(&mut tree, &mut app),
    1,
    "secondary button shows its ring"
  );
}

#[test]
fn builtin_form_button_shows_no_focus_border_when_clicked() {
  // One app throughout: the click re-renders the host, under the app's theme.
  let mut app = focus_app();
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinButtonsHost>(&mut app, ());
  let mut focus_borders = |tree: &mut Tree| focus_border_count(tree, &mut app);
  assert_eq!(focus_borders(&mut tree), 0);
  let cancel = tree
    .find_element(|element| element.text_content() == Some("Cancel"))
    .expect("cancel label should render")
    .bounds();

  pointer_click(&mut tree, cancel.center().0, cancel.center().1, MouseButton::Left);
  // The hovered border would paint over a focus ring.
  tree.mouse_leave_window();
  assert!(tree.focused_element().is_some(), "the click focuses the button");
  assert_eq!(focus_borders(&mut tree), 0, "a click shows no focus ring");

  tree.key_down("ArrowDown".to_owned(), "ArrowDown".to_owned(), false, false, false);
  assert_eq!(focus_borders(&mut tree), 1, "a key press shows the ring");
}

#[test]
fn builtin_form_checkbox_and_slider_show_theme_focus_border_when_tabbed_to() {
  let mut app = focus_app();
  let mut tree = Tree::new();
  tree.mount_root::<BuiltinInputsHost>(&mut app, ());
  run_pass(&mut tree);
  assert_eq!(focus_border_count(&mut tree, &mut app), 0);

  // Text input, then checkbox, then slider.
  for control in ["text input", "checkbox", "slider"] {
    tree.key_down("Tab".to_owned(), "Tab".to_owned(), false, false, false);
    assert_eq!(
      focus_border_count(&mut tree, &mut app),
      1,
      "{control} shows its focus ring"
    );
  }
}

fn text_quad_style(tree: &Tree, expected: &str) -> Option<TextStyle> {
  tree
    .resolve_quads(tree.last_layout()?)
    .into_iter()
    .find_map(|quad| match quad.content {
      QuadContent::Text { text, style, .. } if text == expected => Some(style),
      _ => None,
    })
}

thread_local! {
  static TEXT_INPUT_FORM: std::cell::RefCell<Option<FormHandle>> = const { std::cell::RefCell::new(None) };
}

struct RerenderedTextInputHost {
  form: FormHandle,
}

impl Component for RerenderedTextInputHost {
  type Props = ();

  fn create(ctx: &mut Ctx) -> Self {
    let form = ctx.form(FormOptions::new().field("email", "").field("tick", 0.0));
    TEXT_INPUT_FORM.with(|held| *held.borrow_mut() = Some(form.clone()));
    Self { form }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    // A label of its own each time, so that the input renders again with its host.
    let label = format!("Email {}", self.form.number("tick").get());
    ctx.form_view(self.form.clone(), |ctx| {
      Column::new()
        .width(200.0)
        .child(ctx.mount::<FormTextInput>(FormTextInputProps::new(self.form.string_control("email")).label(label)))
    })
  }
}

#[test]
fn a_form_text_input_subscribes_to_its_value_once_however_often_it_renders() {
  let mut tree = Tree::new();
  tree.mount_root::<RerenderedTextInputHost>(&mut App::new(), ());
  run_pass(&mut tree);
  let form = TEXT_INPUT_FORM
    .with(|held| held.borrow().clone())
    .expect("the host made its form");
  let email = form.string("email");
  let first = email.observers_now();
  for tick in 1..=5 {
    form.number("tick").set(f64::from(tick));
    run_pass(&mut tree);
  }
  assert_eq!(email.observers_now(), first, "a render adds no subscriber to the field");
}
