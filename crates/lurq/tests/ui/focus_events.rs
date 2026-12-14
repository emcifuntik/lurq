//! Which elements hear the focus come and go around a text input (issue #367): the same whether it came by Tab,
//! by a press or by code.

use std::sync::{Arc, Mutex};

use lurq::{
  components::{Column, TextInput},
  core::{ElementRef, Signal},
};

use super::stage::Stage;

type Heard = Arc<Mutex<Vec<String>>>;

/// How the focus comes to the field.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
  Tab,
  Press,
  Handle,
  RefOfField,
  RefOfBox,
}

const WAYS: [Way; 5] = [Way::Tab, Way::Press, Way::Handle, Way::RefOfField, Way::RefOfBox];

/// A page of three inputs, the middle one (`field`) in a box (`box`): the box and the field hear the focus where
/// told to, and say so in `heard`.
fn page(on_box: bool, on_field: bool, heard: &Heard, ask: &Signal<u8>) -> Stage {
  let (heard, ask) = (heard.clone(), ask.clone());
  let (field_ref, box_ref) = (ElementRef::new(), ElementRef::new());
  let texts = [
    Signal::new(String::new()),
    Signal::new(String::new()),
    Signal::new(String::new()),
  ];
  Stage::new(move |ctx| {
    match ask.get() {
      1 => ctx.focus(&field_ref),
      2 => ctx.focus(&box_ref),
      _ => {}
    }
    let says = |what: &'static str| {
      let heard = heard.clone();
      move || heard.lock().unwrap().push(what.to_owned())
    };
    let mut field = TextInput::new(texts[1].clone())
      .width(200.0)
      .tab_index(0)
      .ref_element(field_ref.clone())
      .id("field");
    if on_field {
      field = field.on_focus(says("field focus")).on_blur(says("field blur"));
    }
    let mut boxed = Column::new().ref_element(box_ref.clone()).id("box").child(field);
    if on_box {
      boxed = boxed.on_focus(says("box focus")).on_blur(says("box blur"));
    }
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .spacing(8.0)
      .child(TextInput::new(texts[0].clone()).width(200.0).tab_index(0).id("first"))
      .child(boxed)
      .child(TextInput::new(texts[2].clone()).width(200.0).tab_index(0).id("last"))
      .into()
  })
}

/// What was heard as the focus came to the field by `way` and then left it for the last input.
fn round(on_box: bool, on_field: bool, way: Way) -> Vec<String> {
  let heard = Heard::default();
  let ask = Signal::new(0u8);
  let mut stage = page(on_box, on_field, &heard, &ask);
  match way {
    Way::Tab => {
      stage.click("first");
      stage.key("Tab");
    }
    Way::Press => stage.click("field"),
    Way::Handle => {
      stage.tree.get_element_by_id_mut("field").expect("the field").focus();
      stage.pass();
    }
    Way::RefOfField => {
      ask.set(1);
      stage.pass();
      stage.pass();
    }
    Way::RefOfBox => {
      ask.set(2);
      stage.pass();
      stage.pass();
    }
  }
  let focused = stage
    .tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned));
  assert_eq!(focused.as_deref(), Some("field"), "{way:?}: the field has the focus");
  ask.set(0);
  stage.click("last");
  stage.pass();
  let heard = heard.lock().unwrap().clone();
  heard
}

#[test]
fn a_box_around_an_input_hears_the_focus_come_and_go_however_it_came() {
  for way in WAYS {
    assert_eq!(round(true, false, way), ["box focus", "box blur"], "{way:?}");
  }
}

#[test]
fn an_inputs_own_handlers_hear_the_focus_however_it_came() {
  for way in WAYS {
    assert_eq!(round(false, true, way), ["field focus", "field blur"], "{way:?}");
  }
}

#[test]
fn an_input_and_the_box_around_it_both_hear_the_box_first_as_it_comes_and_last_as_it_goes() {
  for way in WAYS {
    assert_eq!(
      round(true, true, way),
      ["box focus", "field focus", "field blur", "box blur"],
      "{way:?}"
    );
  }
}

/// Two inputs in one box, both and the box hearing the focus, and an input outside it.
fn pair(heard: &Heard, shown: &Signal<bool>) -> Stage {
  let (heard, shown) = (heard.clone(), shown.clone());
  let texts = [
    Signal::new(String::new()),
    Signal::new(String::new()),
    Signal::new(String::new()),
  ];
  Stage::new(move |_| {
    let says = |what: &'static str| {
      let heard = heard.clone();
      move || heard.lock().unwrap().push(what.to_owned())
    };
    let input = |text: &Signal<String>, id: &'static str| TextInput::new(text.clone()).width(200.0).tab_index(0).id(id);
    let mut boxed = Column::new()
      .spacing(8.0)
      .on_focus(says("box focus"))
      .on_blur(says("box blur"))
      .child(
        input(&texts[0], "one")
          .on_focus(says("one focus"))
          .on_blur(says("one blur")),
      );
    if shown.get() {
      boxed = boxed.child(
        input(&texts[1], "two")
          .on_focus(says("two focus"))
          .on_blur(says("two blur")),
      );
    }
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .spacing(8.0)
      .child(boxed)
      .child(input(&texts[2], "outside"))
      .into()
  })
}

fn take(heard: &Heard) -> Vec<String> {
  std::mem::take(&mut *heard.lock().unwrap())
}

#[test]
fn a_box_hears_nothing_while_the_focus_moves_between_what_is_in_it() {
  let heard = Heard::default();
  let mut stage = pair(&heard, &Signal::new(true));
  stage.click("one");
  assert_eq!(take(&heard), ["box focus", "one focus"]);
  stage.key("Tab");
  assert_eq!(
    take(&heard),
    ["one blur", "two focus"],
    "by Tab: the focus is still in the box"
  );
  stage.click("one");
  assert_eq!(take(&heard), ["two blur", "one focus"], "by a press");
  stage
    .tree
    .get_element_by_id_mut("two")
    .expect("the second input")
    .focus();
  stage.pass();
  assert_eq!(take(&heard), ["one blur", "two focus"], "by code");
  stage.key("Tab");
  assert_eq!(
    take(&heard),
    ["two blur", "box blur"],
    "it leaves the box for what is outside it"
  );
}

#[test]
fn a_box_hears_the_focus_leave_for_nothing_and_with_what_is_taken_out_of_the_tree() {
  let heard = Heard::default();
  let shown = Signal::new(true);
  let mut stage = pair(&heard, &shown);
  stage.click("one");
  take(&heard);
  // A press where nothing takes the focus.
  stage.tree.mouse_move(390.0, 290.0);
  stage
    .tree
    .mouse_down(390.0, 290.0, lurq::app::events::MouseButton::Left);
  stage.tree.mouse_up(390.0, 290.0, lurq::app::events::MouseButton::Left);
  stage.pass();
  assert_eq!(take(&heard), ["one blur", "box blur"]);

  stage.click("two");
  assert_eq!(take(&heard), ["box focus", "two focus"]);
  // The focused input is rendered no more.
  shown.set(false);
  stage.pass();
  assert_eq!(take(&heard), ["two blur", "box blur"]);
}
