//! A listbox: its box and its options against the board, a group's label, the chosen option and a disabled one,
//! what a press and the keys of a listbox do with one chosen and with many, the page keys in a box that scrolls, a
//! disabled listbox, a theme's other anatomy, and a listbox of thousands of options in a virtual list.

use std::sync::{Arc, Mutex};

use lurq::{
  app::{
    App,
    events::MouseButton,
    theme::{Density, PaletteColor, ThemePalette},
  },
  components::{Column, Popup, Row, SelectOption},
  core::{ElementRef, Signal},
  layout::{quad::QuadContent, text_style::FontWeight},
  node::color::Color,
  ui::{Button, Choice, FontFamily, Interaction, Listbox, ListboxPart, ListboxRenderer, ListboxView},
};

use super::stage::Stage;

const CHECK: &str = "\u{E017}";

type Id = &'static str;

fn light(role: PaletteColor) -> Color {
  ThemePalette::light().get(role)
}

fn focused(stage: &Stage) -> Option<String> {
  stage
    .tree
    .focused_element()
    .and_then(|element| element.id().map(str::to_owned))
}

fn weight_of(stage: &Stage, content: &str) -> FontWeight {
  stage
    .quads()
    .iter()
    .find_map(|quad| match &quad.content {
      QuadContent::Text { text, style, .. } if text == content => Some(style.weight),
      _ => None,
    })
    .unwrap_or_else(|| panic!("no text {content:?} was painted"))
}

/// The board's renderers: wgpu, DirectX 12, Metal, and OpenGL disabled, under the label "Renderers".
fn renderers() -> Vec<SelectOption<Id>> {
  vec![
    SelectOption::new("wgpu", "wgpu").group("Renderers"),
    SelectOption::new("dx12", "DirectX 12"),
    SelectOption::new("metal", "Metal"),
    SelectOption::new("gl", "OpenGL (legacy)").disabled(true),
    SelectOption::new("vulkan", "Vulkan"),
  ]
}

/// A key with Shift, Ctrl or both.
fn key_with(stage: &mut Stage, key: &str, shift: bool, ctrl: bool) {
  stage.tree.key_down(key.to_owned(), key.to_owned(), shift, ctrl, false);
  stage.tree.key_up(key.to_owned(), key.to_owned(), shift, ctrl, false);
  stage.pass();
}

/// A press of the element `id` with Shift, Ctrl or both.
fn press_with(stage: &mut Stage, id: &str, shift: bool, ctrl: bool) {
  let (x, y) = stage.center(id);
  stage.tree.mouse_move(x, y);
  stage
    .tree
    .mouse_down_with_modifiers(x, y, MouseButton::Left, shift, ctrl, false);
  stage
    .tree
    .mouse_up_with_modifiers(x, y, MouseButton::Left, shift, ctrl, false);
  stage.pass();
}

/// A stage of the board's listbox of one, bound to `chosen`, telling `told` what it chose, with a button after it
/// for Tab to go on to.
fn one(chosen: &Signal<Id>, told: &Arc<Mutex<Vec<Id>>>, follow: bool) -> Stage {
  let (chosen, told) = (chosen.clone(), told.clone());
  Stage::new(move |_| {
    let told = told.clone();
    Column::new()
      .padding(8.0)
      .child(
        Listbox::new(chosen.clone(), renderers())
          .label("Renderer")
          .follow_focus(follow)
          .on_change(move |next: &Id| told.lock().unwrap().push(*next))
          .id("box"),
      )
      .child(Button::new("After").id("after"))
      .into()
  })
}

#[test]
fn the_box_is_220_with_options_of_32_one_apart_and_4_in() {
  let chosen = Signal::new("wgpu");
  let mut stage = one(&chosen, &Arc::default(), true);
  let (x, y, width, _) = stage.bounds("box");
  assert_eq!(width, 220.0);
  assert!(stage.border("box").is_some(), "an edge round it");
  // The group's label over the options: 6 over it, 4 under it, 8 in, 11 at 600 in the muted color.
  let label = stage.text_quad("Renderers").unwrap();
  assert!((label.x - (x + 4.0 + 8.0)).abs() < 0.5);
  assert_eq!(stage.text("Renderers"), (light(PaletteColor::MutedForeground), 11.0));
  assert_eq!(weight_of(&stage, "Renderers"), FontWeight::SemiBold);
  let (option_x, first, option_width, height) = stage.bounds("box-0");
  assert_eq!((option_x, option_width, height), (x + 4.0, 212.0, 32.0));
  let (_, second, ..) = stage.bounds("box-1");
  assert!((second - (first + 33.0)).abs() < 0.01, "1 apart");
  assert!(first > y + 4.0 + label.height, "under the group's label");
  // The text 8 in at 13.
  let wgpu = stage.text_quad("wgpu").unwrap();
  assert!((wgpu.x - (option_x + 8.0)).abs() < 0.5);
  assert_eq!(stage.text("DirectX 12"), (light(PaletteColor::Foreground), 13.0));
}

#[test]
fn the_chosen_option_is_highlighted_with_a_check_and_a_disabled_one_is_muted() {
  let chosen = Signal::new("wgpu");
  let mut stage = one(&chosen, &Arc::default(), true);
  assert_eq!(stage.fill_color("box-0"), Some(light(PaletteColor::Highlight)));
  assert_eq!(weight_of(&stage, "wgpu"), FontWeight::Medium);
  assert_eq!(stage.fill_color("box-1"), None);
  assert_eq!(weight_of(&stage, "DirectX 12"), FontWeight::Normal);
  // One check, at the end of the chosen option, 8 from its end.
  let checks: Vec<_> = stage
    .quads()
    .into_iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == CHECK))
    .collect();
  assert_eq!(checks.len(), 1);
  let (x, y, width, height) = stage.bounds("box-0");
  assert!((checks[0].x + checks[0].width - (x + width - 8.0)).abs() < 1.0);
  assert!(checks[0].y >= y && checks[0].y + checks[0].height <= y + height);
  // A disabled option says its label in the muted color, faded.
  assert_ne!(stage.text("OpenGL (legacy)").0, light(PaletteColor::Foreground));
  // Under the pointer an option is on the muted fill.
  stage.hover("box-2");
  assert_eq!(stage.fill_color("box-2"), Some(light(PaletteColor::Muted)));
}

#[test]
fn of_one_a_press_chooses_and_the_choice_follows_the_keys() {
  let (chosen, told) = (Signal::new("dx12"), Arc::new(Mutex::new(Vec::new())));
  let mut stage = one(&chosen, &told, true);
  stage.click("box-2");
  assert_eq!(chosen.get(), "metal");
  assert_eq!(*told.lock().unwrap(), ["metal"], "told the one value");
  stage.click("box-3");
  assert_eq!(chosen.get(), "metal", "a disabled option is not chosen");

  // Tab goes on from the options out of the listbox, and Shift+Tab comes back into it at the chosen option.
  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("after"));
  key_with(&mut stage, "Tab", true, false);
  assert_eq!(
    focused(&stage).as_deref(),
    Some("box-2"),
    "Tab enters at the chosen option"
  );
  stage.key("ArrowDown");
  assert_eq!(focused(&stage).as_deref(), Some("box-4"), "past the disabled one");
  assert_eq!(chosen.get(), "vulkan", "the choice follows the focus");
  stage.key("ArrowDown");
  assert_eq!(focused(&stage).as_deref(), Some("box-4"), "it does not go round");
  stage.key("Home");
  assert_eq!(chosen.get(), "wgpu");
  stage.key("m");
  assert_eq!(chosen.get(), "metal", "a letter chooses too");
  // Tab leaves it for what is after it: it is one stop.
  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("after"));
}

#[test]
fn without_following_the_focus_space_and_enter_choose() {
  let chosen = Signal::new("wgpu");
  let mut stage = one(&chosen, &Arc::default(), false);
  stage.key("Tab");
  stage.key("ArrowDown");
  assert_eq!(focused(&stage).as_deref(), Some("box-1"));
  assert_eq!(chosen.get(), "wgpu", "the focus moves alone");
  // The focus and the choice are apart: the focused option is ringed, the chosen one highlighted.
  assert!(stage.has_ring(light(PaletteColor::Ring)));
  assert_eq!(stage.fill_color("box-0"), Some(light(PaletteColor::Highlight)));
  stage.key(" ");
  assert_eq!(chosen.get(), "dx12");
  stage.key("ArrowDown");
  stage.key("Enter");
  assert_eq!(chosen.get(), "metal");
}

/// A popup that takes the focus is entered where Tab would enter it: at the chosen option, not the first.
#[test]
fn a_popup_is_entered_at_the_chosen_option() {
  let (chosen, open, anchor) = (Signal::new("metal"), Signal::new(false), ElementRef::new());
  let mut stage = Stage::new({
    let open = open.clone();
    move |_| {
      let list = Listbox::new(chosen.clone(), renderers()).id("box");
      Column::new()
        .child(Button::new("Open").id("open").ref_element(anchor.clone()))
        .child(Popup::new(anchor.clone(), list).open(open.clone()).takes_focus(true))
        .into()
    }
  });
  stage.key("Tab");
  open.set(true);
  stage.pass();
  stage.pass();
  assert_eq!(focused(&stage).as_deref(), Some("box-2"));
}

/// What closes a popup that holds the listbox hears of the option that is chosen already too, and of no arrow.
#[test]
fn on_choose_is_told_of_each_option_a_person_chooses() {
  let (chosen, chose, changed) = (Signal::new("wgpu"), Arc::default(), Arc::default());
  let mut stage = Stage::new({
    let (chosen, chose, changed) = (chosen.clone(), Arc::clone(&chose), Arc::clone(&changed));
    move |_| {
      let (chose, changed): (Arc<Mutex<Vec<Id>>>, Arc<Mutex<Vec<Id>>>) = (Arc::clone(&chose), Arc::clone(&changed));
      Listbox::new(chosen.clone(), renderers())
        .follow_focus(false)
        .on_change(move |next: &Id| changed.lock().unwrap().push(*next))
        .on_choose(move |next: &Id| chose.lock().unwrap().push(*next))
        .id("box")
        .into()
    }
  });
  stage.key("Tab");
  stage.key("Enter");
  assert_eq!(*chose.lock().unwrap(), ["wgpu"]);
  stage.key("ArrowDown");
  assert_eq!(chose.lock().unwrap().len(), 1, "an arrow moves the focus alone");
  stage.click("box-1");
  stage.click("box-1");
  assert_eq!(*chose.lock().unwrap(), ["wgpu", "dx12", "dx12"]);
  assert_eq!(*changed.lock().unwrap(), ["dx12"]);
}

/// A stage of a listbox of many, bound to `chosen`.
fn many(chosen: &Signal<Vec<Id>>) -> Stage {
  let chosen = chosen.clone();
  Stage::new(move |_| {
    Column::new()
      .padding(8.0)
      .child(
        Listbox::multiple(chosen.clone(), renderers())
          .label("Renderers")
          .id("box"),
      )
      .into()
  })
}

#[test]
fn of_many_ctrl_toggles_shift_chooses_a_range_and_space_and_ctrl_a_choose_too() {
  let chosen: Signal<Vec<Id>> = Signal::new(Vec::new());
  let mut stage = many(&chosen);
  stage.click("box-0");
  assert_eq!(chosen.get(), ["wgpu"]);
  press_with(&mut stage, "box-2", false, true);
  assert_eq!(chosen.get(), ["wgpu", "metal"], "Ctrl adds");
  press_with(&mut stage, "box-0", false, true);
  assert_eq!(chosen.get(), ["metal"], "and takes out");
  // Shift: from the last chosen to the option pressed, the disabled one passed by, the anchor kept last.
  press_with(&mut stage, "box-4", true, false);
  assert_eq!(chosen.get(), ["vulkan", "metal"]);
  // A press alone chooses that option alone.
  stage.click("box-1");
  assert_eq!(chosen.get(), ["dx12"]);
  // Each chosen option has its check.
  assert_eq!(stage.fill_color("box-1"), Some(light(PaletteColor::Highlight)));

  // Shift with the arrows moves the focus and chooses on the way.
  key_with(&mut stage, "ArrowDown", true, false);
  assert_eq!(focused(&stage).as_deref(), Some("box-2"));
  assert_eq!(chosen.get(), ["metal", "dx12"]);
  key_with(&mut stage, "End", true, false);
  assert_eq!(chosen.get(), ["metal", "vulkan", "dx12"]);
  // The arrows alone move the focus and choose nothing.
  key_with(&mut stage, "Home", false, false);
  assert_eq!(chosen.get(), ["metal", "vulkan", "dx12"]);
  // Space adds the focused option or takes it out.
  stage.key(" ");
  assert_eq!(chosen.get(), ["metal", "vulkan", "dx12", "wgpu"]);
  stage.key(" ");
  assert_eq!(chosen.get(), ["metal", "vulkan", "dx12"]);
  // Ctrl+A: every option that can be chosen.
  stage.shortcut("a");
  assert_eq!(chosen.get().len(), 4);
}

#[test]
fn the_page_keys_move_by_what_the_box_shows() {
  let chosen = Signal::new(0usize);
  let scene = chosen.clone();
  let mut stage = Stage::new(move |_| {
    Column::new()
      .size(400.0, 300.0)
      .child(
        Listbox::new(scene.clone(), (0..30).map(|index| (index, format!("Option {index}"))))
          .id("box")
          // 4 and 4 around eight options of 32, 1 apart.
          .style(ListboxPart::Root, |s| s.max_height(8.0 + 32.0 * 8.0 + 7.0)),
      )
      .into()
  });
  let (_, _, _, height) = stage.bounds("box");
  assert!(height < 280.0, "the box scrolls: {height}");
  stage.key("Tab");
  stage.key("PageDown");
  let at = chosen.get();
  assert!((6..=8).contains(&at), "a page on: {at}");
  stage.key("PageDown");
  assert!(chosen.get() >= at + 6);
  stage.key("End");
  assert_eq!(chosen.get(), 29);
  stage.key("PageUp");
  assert!((21..=23).contains(&chosen.get()), "{}", chosen.get());
}

#[test]
fn a_disabled_listbox_takes_nothing() {
  let chosen = Signal::new("wgpu");
  let scene = chosen.clone();
  let mut stage = Stage::new(move |_| {
    Column::new()
      .child(Listbox::new(scene.clone(), renderers()).disabled(true).id("box"))
      .into()
  });
  stage.click("box-1");
  assert_eq!(chosen.get(), "wgpu");
  stage.key("Tab");
  assert_eq!(focused(&stage), None);
}

#[test]
fn a_choice_is_an_option() {
  let chosen = Signal::new(1u8);
  let scene = chosen.clone();
  let mut stage = Stage::new(move |_| {
    Column::new()
      .child(
        Listbox::new(
          scene.clone(),
          [Choice::new(1u8, "Day"), Choice::new(2u8, "Week").disabled(true)],
        )
        .id("box"),
      )
      .into()
  });
  assert!(stage.paints("Day"));
  stage.click("box-1");
  assert_eq!(chosen.get(), 1);
}

#[test]
fn a_renderer_sees_the_options_and_what_is_chosen() {
  let seen = Arc::new(Mutex::new(Vec::new()));
  let told = seen.clone();
  let renderer: ListboxRenderer = Arc::new(move |view: ListboxView| {
    *told.lock().unwrap() = view
      .options
      .iter()
      .map(|option| {
        (
          option.label.to_string(),
          option.chosen,
          option.disabled,
          option.position,
        )
      })
      .collect();
    Row::new().id("other").size(10.0, 10.0).into()
  });
  let app = App::new();
  app.theme().set_renderer::<Listbox<Id>>(renderer);
  let mut stage = Stage::in_app(app, |_| {
    Column::new()
      .child(Listbox::new(Signal::new("metal"), renderers()))
      .into()
  });
  assert_eq!(stage.bounds("other").2, 10.0);
  let seen = seen.lock().unwrap();
  assert_eq!(seen.len(), 5);
  assert_eq!(seen[2], ("Metal".to_owned(), true, false, (3, 5)));
  assert_eq!(seen[3], ("OpenGL (legacy)".to_owned(), false, true, (4, 5)));
}

/// A listbox is a listbox of options to tooling, each saying whether it is chosen.
#[cfg(feature = "mcp")]
#[test]
fn a_listbox_tells_tooling_what_is_chosen() {
  let chosen: Signal<Vec<Id>> = Signal::new(vec!["metal"]);
  let mut stage = many(&chosen);
  let mut said = |id: &str, name: &str| {
    stage
      .tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.description(name))
  };
  assert_eq!(said("box", "a11y_role").as_deref(), Some("listbox"));
  assert_eq!(said("box", "a11y_name").as_deref(), Some("Renderers"));
  assert_eq!(said("box", "a11y_multiselectable").as_deref(), Some("true"));
  assert_eq!(said("box-2", "a11y_role").as_deref(), Some("option"));
  assert_eq!(said("box-2", "a11y_selected").as_deref(), Some("true"));
  assert_eq!(said("box-1", "a11y_selected").as_deref(), Some("false"));
}

/// Five thousand options, a group's label over every thousandth: option `i` is "Option i", element `big-{i}`, but
/// 3210 is "Zeta".
fn thousands() -> Vec<SelectOption<u32>> {
  (0..5000u32)
    .map(|i| {
      let label = if i == 3210 {
        "Zeta".to_owned()
      } else {
        format!("Option {i}")
      };
      let option = SelectOption::new(i, label);
      if i % 1000 == 0 {
        option.group(format!("From {i}"))
      } else {
        option
      }
    })
    .collect()
}

/// The five thousand options in a virtual list 240 high.
fn big_one(chosen: &Signal<u32>) -> Stage {
  let chosen = chosen.clone();
  Stage::new(move |ctx| {
    Column::new()
      .child(
        Listbox::new(chosen.clone(), thousands())
          .label("Options")
          .style(ListboxPart::Root, |s| s.height(240.0))
          .id("big")
          .mount(ctx),
      )
      .into()
  })
}

/// A key, then the passes in which the list builds the option it went to and the focus goes there.
fn settle(stage: &mut Stage, key: &str) {
  stage.key(key);
  stage.pass();
  stage.pass();
}

fn built_options(stage: &Stage) -> usize {
  stage
    .quads()
    .iter()
    .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with("Option ")))
    .count()
}

#[test]
fn a_listbox_of_thousands_builds_the_options_in_view_and_the_keys_reach_and_choose_every_one() {
  let chosen = Signal::new(0u32);
  let mut stage = big_one(&chosen);
  let built = built_options(&stage);
  assert!(built > 0 && built < 60, "{built} options built");
  // As wide as the box, 4 in from each side.
  assert_eq!(stage.bounds("big-0").2, 212.0);

  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("big-0"));
  // The choice follows the focus to options that were not built.
  settle(&mut stage, "End");
  assert_eq!(focused(&stage).as_deref(), Some("big-4999"));
  assert_eq!(chosen.get(), 4999);
  settle(&mut stage, "Home");
  assert_eq!(focused(&stage).as_deref(), Some("big-0"));
  assert_eq!(chosen.get(), 0);
  // A letter: Zeta, 3210 options down.
  settle(&mut stage, "z");
  assert_eq!(focused(&stage).as_deref(), Some("big-3210"));
  assert_eq!(chosen.get(), 3210);
  // A page is as many options as the box shows: a few, and less than the box holds.
  settle(&mut stage, "PageDown");
  let paged = chosen.get();
  assert!(paged > 3212 && paged < 3218, "a page went to {paged}");
  assert_eq!(focused(&stage), Some(format!("big-{paged}")));
}

#[test]
fn a_listbox_of_thousands_opens_at_the_chosen_option() {
  let chosen = Signal::new(4000u32);
  let mut stage = big_one(&chosen);
  stage.pass();
  assert!(stage.tree.get_element_by_id_mut("big-4000").is_some());
  assert!(stage.tree.get_element_by_id_mut("big-0").is_none());
  stage.key("Tab");
  assert_eq!(focused(&stage).as_deref(), Some("big-4000"));
}

#[test]
fn of_thousands_shift_with_the_keys_and_ctrl_a_choose_options_that_are_not_built() {
  let chosen: Signal<Vec<u32>> = Signal::new(Vec::new());
  let scene = chosen.clone();
  let mut stage = Stage::new(move |ctx| {
    Column::new()
      .child(
        Listbox::multiple(scene.clone(), thousands())
          .style(ListboxPart::Root, |s| s.height(240.0))
          .id("big")
          .mount(ctx),
      )
      .into()
  });
  stage.key("Tab");
  stage.key(" ");
  assert_eq!(chosen.get(), [0]);
  // Shift+End: from where the choice started to the last option, and the focus goes there.
  stage
    .tree
    .key_down("End".to_owned(), "End".to_owned(), true, false, false);
  stage.pass();
  stage.pass();
  assert_eq!(focused(&stage).as_deref(), Some("big-4999"));
  assert_eq!(chosen.get().len(), 5000);
  assert_eq!(chosen.get().last(), Some(&0), "where the choice started stays last");
  // A press of the last option alone, then Ctrl+A: every option.
  stage.click("big-4999");
  assert_eq!(chosen.get(), [4999]);
  stage.shortcut("a");
  assert_eq!(chosen.get().len(), 5000);
}

/// Optional, bound to a `Signal<Option<T>>`: nothing is chosen while it is `None`, and a press chooses, the signal
/// set and `on_change` told the `Option` it holds now.
#[test]
fn optional_nothing_is_chosen_until_a_press_chooses() {
  let chosen: Signal<Option<Id>> = Signal::new(None);
  let told: Arc<Mutex<Vec<Option<Id>>>> = Arc::default();
  let (scene, heard) = (chosen.clone(), told.clone());
  let mut stage = Stage::new(move |_| {
    let heard = heard.clone();
    Column::new()
      .child(
        Listbox::optional(scene.clone(), renderers())
          .on_change(move |next: &Option<Id>| heard.lock().unwrap().push(*next))
          .id("box"),
      )
      .into()
  });
  // A chosen option's label is at 500: none is.
  for label in ["wgpu", "DirectX 12", "Metal", "Vulkan"] {
    assert_eq!(weight_of(&stage, label), FontWeight::Normal, "nothing chosen");
  }
  stage.click("box-1");
  assert_eq!(chosen.get(), Some("dx12"));
  assert_eq!(*told.lock().unwrap(), [Some("dx12")]);
  assert_eq!(weight_of(&stage, "DirectX 12"), FontWeight::Medium);
}

/// Held by the app, a press tells `on_change` what it would choose, and the listbox shows what the app holds: what
/// it answers with, not what was pressed. A press of what is chosen tells nothing.
#[test]
fn held_by_the_app_a_press_tells_and_the_listbox_shows_what_the_app_answers() {
  let held: Signal<Id> = Signal::new("wgpu");
  let told: Arc<Mutex<Vec<Id>>> = Arc::default();
  let answer = Arc::new(std::sync::atomic::AtomicBool::new(false));
  let (scene, heard, answering) = (held.clone(), told.clone(), answer.clone());
  let mut stage = Stage::new(move |_| {
    let (heard, answering, write) = (heard.clone(), answering.clone(), scene.clone());
    Column::new()
      .child(
        Listbox::controlled(scene.get(), renderers(), move |next: &Id| {
          heard.lock().unwrap().push(*next);
          if answering.load(std::sync::atomic::Ordering::Relaxed) {
            write.set(*next);
          }
        })
        .id("box"),
      )
      .into()
  });
  // The app does not take the choice: what it holds stays chosen (its label at 500).
  stage.click("box-2");
  assert_eq!(*told.lock().unwrap(), ["metal"]);
  assert_eq!(weight_of(&stage, "wgpu"), FontWeight::Medium);
  assert_eq!(weight_of(&stage, "Metal"), FontWeight::Normal);
  // A press of what is chosen tells nothing.
  stage.click("box-0");
  assert_eq!(told.lock().unwrap().len(), 1);
  // The app takes it: what it answers with is chosen.
  answer.store(true, std::sync::atomic::Ordering::Relaxed);
  stage.click("box-2");
  assert_eq!(held.get(), "metal");
  assert_eq!(weight_of(&stage, "Metal"), FontWeight::Medium);
  assert_eq!(weight_of(&stage, "wgpu"), FontWeight::Normal);
}

/// Held by the app, one or none: nothing is chosen while it holds `None`, and a press tells `on_change` the
/// `Option` it is to be.
#[test]
fn controlled_optional_shows_none_and_tells_the_option() {
  let told: Arc<Mutex<Vec<Option<Id>>>> = Arc::default();
  let heard = told.clone();
  let mut stage = Stage::new(move |_| {
    let heard = heard.clone();
    Column::new()
      .child(
        Listbox::controlled_optional(None, renderers(), move |next: &Option<Id>| {
          heard.lock().unwrap().push(*next)
        })
        .id("box"),
      )
      .into()
  });
  for label in ["wgpu", "DirectX 12", "Metal", "Vulkan"] {
    assert_eq!(weight_of(&stage, label), FontWeight::Normal, "nothing chosen");
  }
  stage.click("box-2");
  assert_eq!(*told.lock().unwrap(), [Some("metal")]);
  assert_eq!(
    weight_of(&stage, "Metal"),
    FontWeight::Normal,
    "the app did not take it"
  );
}

/// Held by the app, any number: a press tells `on_change` the whole set it is to be, with the option pressed added
/// or taken out, and what the app holds stays chosen until it answers.
#[test]
fn controlled_multiple_tells_the_whole_set() {
  let told: Arc<Mutex<Vec<Vec<Id>>>> = Arc::default();
  let heard = told.clone();
  let mut stage = Stage::new(move |_| {
    let heard = heard.clone();
    Column::new()
      .child(
        Listbox::controlled_multiple(["wgpu"], renderers(), move |next: &[Id]| {
          heard.lock().unwrap().push(next.to_vec())
        })
        .id("box"),
      )
      .into()
  });
  press_with(&mut stage, "box-2", false, true);
  assert_eq!(*told.lock().unwrap(), [vec!["wgpu", "metal"]]);
  assert_eq!(weight_of(&stage, "wgpu"), FontWeight::Medium);
  assert_eq!(
    weight_of(&stage, "Metal"),
    FontWeight::Normal,
    "the app did not take it"
  );
}

/// `on_change` is a person's: the app setting the signal tells nothing.
#[test]
fn the_app_setting_the_signal_tells_on_change_nothing() {
  let (chosen, told) = (Signal::new("wgpu"), Arc::new(Mutex::new(Vec::new())));
  let mut stage = one(&chosen, &told, true);
  chosen.set("metal");
  stage.pass();
  assert_eq!(weight_of(&stage, "Metal"), FontWeight::Medium);
  assert!(told.lock().unwrap().is_empty());
}

/// An option with a detail is as high as its two lines need: 16 higher than one of one line at every density, as a
/// list's row with a description is, its two lines inside it with room over and under them.
#[test]
fn an_option_with_a_detail_is_16_higher_at_every_density() {
  for (density, one, two) in [
    (Density::Compact, 24.0, 40.0),
    (Density::Default, 32.0, 48.0),
    (Density::Comfortable, 40.0, 56.0),
    (Density::Touch, 44.0, 60.0),
  ] {
    let mut stage = Stage::new(move |_| {
      Column::new()
        .child(
          Listbox::new(
            Signal::new("plain"),
            [
              SelectOption::new("plain", "Plain"),
              SelectOption::new("detailed", "Detailed").detail("A second line under it"),
            ],
          )
          .density(density)
          .id("box"),
        )
        .into()
    });
    assert_eq!(stage.bounds("box-0").3, one, "{density:?}");
    let (_, y, _, height) = stage.bounds("box-1");
    assert_eq!(height, two, "{density:?}");
    let label = stage.text_quad("Detailed").unwrap();
    let detail = stage.text_quad("A second line under it").unwrap();
    assert!(label.y >= y + 4.0, "{density:?}: room over the label");
    assert!(
      detail.y >= label.y + label.height - 0.5,
      "{density:?}: the detail under the label"
    );
    assert!(
      detail.y + detail.height <= y + height - 4.0,
      "{density:?}: room under the detail"
    );
  }
}

/// A disabled option is drawn as nothing presses it, even where the listbox is drawn as held down.
#[test]
fn a_disabled_option_has_no_veil_under_a_forced_press() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .child(
        Listbox::new(Signal::new("wgpu"), renderers())
          .force(Some(Interaction::Pressed))
          .id("box"),
      )
      .into()
  });
  let veil = |stage: &mut Stage, id: &str| {
    let (x, y, width, height) = stage.bounds(id);
    stage.quads().into_iter().any(|quad| {
      matches!(&quad.content, QuadContent::BoxShadow(shadow) if shadow.inset)
        && (quad.x, quad.y, quad.width, quad.height) == (x, y, width, height)
    })
  };
  assert!(veil(&mut stage, "box-1"), "an option that takes input is veiled");
  assert!(!veil(&mut stage, "box-3"), "the disabled one is not");
}

/// A disabled option says so to tooling.
#[cfg(any(feature = "mcp", feature = "devtools"))]
#[test]
fn a_disabled_option_says_it_is_disabled() {
  let mut stage = Stage::new(|_| {
    Column::new()
      .child(Listbox::new(Signal::new("wgpu"), renderers()).id("box"))
      .into()
  });
  let mut said = |id: &str| {
    stage
      .tree
      .get_element_by_id_mut(id)
      .and_then(|element| element.description("a11y_disabled"))
  };
  assert_eq!(said("box-3").as_deref(), Some("true"));
  assert_eq!(said("box-1"), None);
}

/// With checkboxes, each option has a checkbox before its label, ticked while it is chosen, in place of the check at
/// its end and the highlight; a press checks one or unchecks it and keeps the rest, a press with Shift checks a range
/// and keeps what else is checked.
#[test]
fn with_checkboxes_a_press_checks_one_and_shift_adds_a_range() {
  let told: Arc<Mutex<Vec<Vec<Id>>>> = Arc::default();
  let chosen = Signal::new(vec!["vulkan"]);
  let (held, heard) = (chosen.clone(), told.clone());
  let mut stage = Stage::new(move |_| {
    let heard = heard.clone();
    Column::new()
      .padding(8.0)
      .child(
        Listbox::multiple(held.clone(), renderers())
          .checkboxes(true)
          .on_change(move |next: &[Id]| heard.lock().unwrap().push(next.to_vec()))
          .id("box"),
      )
      .into()
  });
  // The checkbox of the chosen option is ticked; no check at the end, no heavier label.
  assert_eq!(
    stage
      .quads()
      .iter()
      .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == CHECK))
      .count(),
    1
  );
  assert_eq!(weight_of(&stage, "Vulkan"), FontWeight::Normal);
  let (x, ..) = stage.bounds("box-4");
  let check = stage
    .quads()
    .into_iter()
    .find(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == CHECK))
    .unwrap();
  assert!(check.x < x + 40.0, "the tick is before the label");
  // A plain press adds one and keeps the rest.
  stage.click("box-0");
  assert_eq!(chosen.get(), ["vulkan", "wgpu"]);
  // With Shift, the range from the last checked, and what else was checked stays.
  press_with(&mut stage, "box-2", true, false);
  assert_eq!(chosen.get(), ["vulkan", "dx12", "metal", "wgpu"]);
  // A press of a checked one unchecks it.
  stage.click("box-4");
  assert_eq!(chosen.get(), ["dx12", "metal", "wgpu"]);
  assert_eq!(told.lock().unwrap().len(), 3);
}

#[test]
fn an_option_with_a_type_of_its_own_is_drawn_in_it() {
  use lurq::app::theme::TypographyStyle;

  let chosen = Signal::new("wgpu");
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new("wgpu", "wgpu"),
      SelectOption::new("dx12", "DirectX 12").font_family(FontFamily::Mono),
      SelectOption::new("metal", "Metal").typography(TypographyStyle::Caption),
    ];
    Column::new()
      .padding(8.0)
      .child(Listbox::new(chosen.clone(), options).id("box"))
      .into()
  });
  let theme = stage.app.theme().clone();
  let caption = theme.typography_style(TypographyStyle::Caption);
  let (ink, size) = stage.text("wgpu");

  assert_eq!(stage.font_of("wgpu"), theme.sans_family().to_string());
  // A family of its own, at the size of the others.
  assert_eq!(stage.font_of("DirectX 12"), theme.mono_family().to_string());
  assert_eq!(stage.text("DirectX 12"), (ink, size));
  // A role of its own: its size, in the color of the others.
  assert_ne!(caption.font_size, size);
  assert_eq!(stage.text("Metal"), (ink, caption.font_size));
  stage.pass();
}

#[test]
fn an_option_with_a_tooltip_says_it_beside_itself() {
  use std::time::Duration;

  // Short enough to stand whole beside a list of 220 in the stage's window of 400.
  const SAYS: &str = "Direct3D 12";
  let chosen = Signal::new("wgpu");
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new("wgpu", "wgpu"),
      SelectOption::new("dx12", "DirectX 12").tooltip(SAYS),
    ];
    // As large as the stage's window: a layer outside the root's box is not painted whole.
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(Listbox::new(chosen.clone(), options).id("box"))
      .into()
  });
  let says = |stage: &Stage| {
    stage
      .quads()
      .iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with("Direct3D 12")))
  };
  assert!(!says(&stage), "nothing says it at rest");

  stage.own_timers();
  stage.hover("box-0");
  stage.tick_timers(Duration::from_secs(2));
  stage.pass();
  assert!(!says(&stage), "an option with no tooltip says none");

  stage.hover("box-1");
  stage.tick_timers(Duration::from_secs(4));
  stage.pass();
  assert!(says(&stage), "its tooltip says it");
  // Beside the option, at its end: over no other option.
  let said = stage
    .quads()
    .into_iter()
    .find(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text.starts_with("Direct3D 12")))
    .unwrap();
  let (x, _, width, _) = stage.bounds("box-1");
  assert!(said.x >= x + width, "{} against {}", said.x, x + width);
}

/// Issue #365: an option whose tooltip is told to wait for its label to be cut shows it only then, as an option
/// of a select's list does; by itself and in a virtual list.
#[test]
fn an_options_tooltip_told_to_wait_shows_only_while_its_label_is_cut() {
  use std::time::Duration;

  const LONG: &str = "packages/renderer/src/passes/shadow_cascade.rs";
  for mounted in [false, true] {
    let chosen = Signal::new(0u8);
    let mut stage = Stage::new(move |ctx| {
      let options = [
        SelectOption::new(0, "blur.rs")
          .tooltip("blur.rs")
          .tooltip_when_cut(true),
        SelectOption::new(1, LONG).tooltip(LONG).tooltip_when_cut(true),
        SelectOption::new(2, "theme.rs").tooltip("The theme"),
      ];
      // A box of 140, so that the tooltip stands whole beside it in the stage's window.
      let listbox = Listbox::new(chosen.clone(), options)
        .style(ListboxPart::Root, |s| s.width(140.0))
        .id("box");
      Column::new()
        .size(400.0, 300.0)
        .padding(8.0)
        .child(if mounted { listbox.mount(ctx) } else { listbox.into() })
        .into()
    });
    let said = |stage: &Stage, content: &str| {
      stage
        .quads()
        .into_iter()
        .filter(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
        .count()
    };
    assert!(
      stage.cut_text_quad(LONG).is_some(),
      "mounted {mounted}: the long label is painted, cut"
    );
    assert_eq!(
      said(&stage, LONG),
      0,
      "mounted {mounted}: nothing says it whole at rest"
    );

    stage.own_timers();
    stage.hover("box-0");
    stage.tick_timers(Duration::from_secs(2));
    stage.pass();
    assert_eq!(
      said(&stage, "blur.rs"),
      1,
      "mounted {mounted}: no tooltip over a label that fits"
    );

    stage.hover("box-1");
    stage.tick_timers(Duration::from_secs(4));
    stage.pass();
    assert_eq!(
      said(&stage, LONG),
      1,
      "mounted {mounted}: the tooltip says the cut label whole"
    );

    stage.hover("box-2");
    stage.tick_timers(Duration::from_secs(6));
    stage.pass();
    assert_eq!(
      said(&stage, "The theme"),
      1,
      "mounted {mounted}: a tooltip not told to wait shows as it did"
    );
  }
}

/// Issue #372: an option's tooltip told to wait for a cut counts its second line too: a short label over a long path
/// says the path while the path is cut.
#[test]
fn an_options_tooltip_told_to_wait_counts_a_cut_second_line() {
  use std::time::Duration;

  const LONG: &str = "packages/renderer/src/passes/shadow_cascade.rs";
  const SAYS: &str = "The shadow pass, said whole";
  let chosen = Signal::new(0u8);
  let mut stage = Stage::new(move |_| {
    let options = [
      SelectOption::new(0, "blur")
        .detail("blur.rs")
        .tooltip("The blur pass")
        .tooltip_when_cut(true),
      SelectOption::new(1, "shadow")
        .detail(LONG)
        .tooltip(SAYS)
        .tooltip_when_cut(true),
    ];
    Column::new()
      .size(400.0, 300.0)
      .padding(8.0)
      .child(
        Listbox::new(chosen.clone(), options)
          .style(ListboxPart::Root, |s| s.width(140.0))
          .id("box"),
      )
      .into()
  });
  let says = |stage: &Stage, content: &str| {
    stage
      .quads()
      .into_iter()
      .any(|quad| matches!(&quad.content, QuadContent::Text { text, .. } if text == content))
  };
  stage.own_timers();
  stage.hover("box-0");
  stage.tick_timers(Duration::from_secs(2));
  stage.pass();
  assert!(!says(&stage, "The blur pass"), "no tooltip over lines that fit");

  stage.hover("box-1");
  stage.tick_timers(Duration::from_secs(4));
  stage.pass();
  assert!(says(&stage, SAYS), "the tooltip comes over a cut second line");
}

/// Issue #373: an option drawn faded reads as a disabled one does, and a press and the keys still choose it.
#[test]
fn a_faded_option_reads_as_a_disabled_one_and_is_chosen_as_any() {
  let chosen = Signal::new("wgpu");
  let held = chosen.clone();
  let mut stage = Stage::new(move |_| {
    let options = vec![
      SelectOption::new("wgpu", "wgpu"),
      SelectOption::new("old", "Archived renderer").faded(true),
      SelectOption::new("gl", "OpenGL (legacy)").disabled(true),
      SelectOption::new("metal", "Metal"),
    ];
    Column::new()
      .padding(8.0)
      .child(Listbox::new(held.clone(), options).id("box"))
      .into()
  });
  assert_eq!(
    stage.text("Archived renderer"),
    stage.text("OpenGL (legacy)"),
    "drawn as the disabled one"
  );
  assert_ne!(stage.text("Archived renderer").0, stage.text("Metal").0);
  stage.click("box-1");
  assert_eq!(chosen.get(), "old", "a press chooses it");
  stage.click("box-3");
  assert_eq!(chosen.get(), "metal");
  stage.key("ArrowUp");
  assert_eq!(chosen.get(), "old", "the keys come to it, past the disabled one");
  stage.hover("box-1");
  assert_eq!(
    stage.fill_color("box-1"),
    Some(light(PaletteColor::Highlight)),
    "chosen, highlighted"
  );
}

/// Issue #376: a listbox takes a bar of its own; one in a lane of its own keeps the options clear of it, by itself and
/// in a virtual list, where the theme's bar lies over their ends.
#[test]
fn a_listbox_with_a_bar_in_a_lane_of_its_own_keeps_its_options_clear_of_it() {
  use lurq::layout::scrollbar::{ScrollBarPlacement, ScrollBarStyle};

  let end_of_first = |mounted: bool, lane: bool| {
    let chosen = Signal::new(0u8);
    let mut stage = Stage::new(move |ctx| {
      let options = (0..40u8).map(|row| SelectOption::new(row, format!("Row {row}")));
      let mut listbox = Listbox::new(chosen.clone(), options)
        .style(ListboxPart::Root, |s| s.width(200.0).max_height(160.0))
        .id("box");
      if lane {
        listbox = listbox.scrollbar(ScrollBarStyle {
          placement: ScrollBarPlacement::Reserved,
          ..ScrollBarStyle::default()
        });
      }
      Column::new()
        .padding(8.0)
        .child(if mounted { listbox.mount(ctx) } else { listbox.into() })
        .into()
    });
    let (x, _, width, _) = stage.bounds("box-0");
    let (bx, _, bwidth, _) = stage.bounds("box");
    (bx + bwidth) - (x + width)
  };
  for mounted in [false, true] {
    let (over, clear) = (end_of_first(mounted, false), end_of_first(mounted, true));
    let bar = ScrollBarStyle::default();
    assert!(
      clear - over >= bar.width,
      "mounted {mounted}: the options end {} before the box's end with a lane, {over} without: the bar is {} wide",
      clear,
      bar.width
    );
  }
}
