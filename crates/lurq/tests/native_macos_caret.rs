//! The focused text input's caret, as the Accessibility API finds it in a real window: what a tool that follows
//! the text cursor asks (`AXFocusedUIElement`, then `AXBoundsForRange` of its `AXSelectedTextRange`). Main-thread
//! AppKit test (the ordinary harness runs tests on worker threads); it needs an unlocked screen, for the window to
//! become key. Other hosts do nothing.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
  macos::run();
}

#[cfg(target_os = "macos")]
mod macos {
  use std::time::{Duration, Instant};

  use lurq::{
    app::{App, Tree, component::Component, ctx::Ctx, wgpu_render::WgpuRenderEngine, winit_shell::WinitWindow},
    components::{Button, Column, TextInput},
    core::Signal,
    node::Element,
  };
  use objc2::{msg_send, rc::Retained, runtime::AnyObject};
  use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
  use objc2_foundation::{MainThreadMarker, NSPoint, NSRange, NSRect, NSString};

  struct Root;
  impl Component for Root {
    type Props = ();
    fn create(_: &mut Ctx) -> Self {
      Self
    }
    fn render(&self, _: &mut Ctx) -> impl Into<Element> {
      Column::new()
        .child(TextInput::new(Signal::new(String::new())).id("field").width(220.0))
        .child(Button::new("Elsewhere").id("button"))
    }
  }

  /// The key window's focused accessibility element, as the system gives it to another process.
  fn focused(app: &NSApplication) -> Option<Retained<AnyObject>> {
    let window = app.keyWindow()?;
    // SAFETY: an `NSWindow` answers the accessibility protocol, on the main thread.
    unsafe { msg_send![&*window, accessibilityFocusedUIElement] }
  }

  fn class_name(object: &AnyObject) -> String {
    object.class().name().to_string_lossy().into_owned()
  }

  /// The bounds on the screen of the element's selection: the caret's.
  fn caret_bounds(element: &AnyObject) -> NSRect {
    // SAFETY: the element is the app's own text area, asked on the main thread.
    unsafe {
      let range: NSRange = msg_send![element, accessibilitySelectedTextRange];
      msg_send![element, accessibilityFrameForRange: range]
    }
  }

  fn type_text(app: &NSApplication, text: &str, codes: &[u16]) {
    let number = app.keyWindow().unwrap().windowNumber();
    for (key, code) in text.chars().zip(codes) {
      let chars = NSString::from_str(&key.to_string());
      for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
          kind, NSPoint::new(0.0, 0.0), NSEventModifierFlags::empty(), 0.0, number, None, &chars, &chars, false, *code).unwrap();
        app.sendEvent(&event);
      }
    }
  }

  pub fn run() {
    let mut app = App::new();
    let mut tree = Tree::new();
    // The caret is known once the input is painted.
    tree.set_render_engine_factory(|| Box::new(WgpuRenderEngine::new()));
    tree.mount_root::<Root>(&mut app, ());
    let started = Instant::now();
    let mut last = Instant::now();
    let mut phase = 0;
    let mut first: Option<NSRect> = None;
    WinitWindow::new(app, tree)
      .with_title("lurq caret integration")
      .with_size(320, 160)
      .on_tick(move |tree, _| {
        assert!(
          started.elapsed() < Duration::from_secs(15),
          "the caret integration timed out"
        );
        if last.elapsed() < Duration::from_millis(80) {
          return;
        }
        last = Instant::now();
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        let Some(window) = app.keyWindow() else {
          // Not key yet: the screen may still be coming up.
          return;
        };
        match phase {
          0 => {
            let element = focused(&app);
            assert!(
              element
                .as_deref()
                .is_none_or(|element| class_name(element) != "LurqCaretElement"),
              "a window with no input focused said it had one"
            );
            tree.get_element_by_id_mut("field").unwrap().focus();
          }
          1 => {
            // The caret is known once the input has been painted with the focus.
            if tree.ime_cursor_area().is_none() {
              return;
            }
            let element = focused(&app).expect("the focused element");
            assert_eq!(
              class_name(&element),
              "LurqCaretElement",
              "the focused input is not the focused element"
            );
            // SAFETY: the app's own element, on the main thread.
            let (role, is_focused, frame): (Retained<NSString>, bool, NSRect) = unsafe {
              (
                msg_send![&*element, accessibilityRole],
                msg_send![&*element, isAccessibilityFocused],
                msg_send![&*element, accessibilityFrame],
              )
            };
            assert_eq!(role.to_string(), "AXTextArea");
            assert!(is_focused);
            let caret = caret_bounds(&element);
            let inside = |outer: NSRect, inner: NSRect| {
              inner.origin.x >= outer.origin.x - 0.5
                && inner.origin.y >= outer.origin.y - 0.5
                && inner.origin.x + inner.size.width <= outer.origin.x + outer.size.width + 0.5
                && inner.origin.y + inner.size.height <= outer.origin.y + outer.size.height + 0.5
            };
            assert!(
              caret.size.width > 0.0 && caret.size.height > 0.0,
              "an empty caret: {caret:?}"
            );
            assert!(
              inside(frame, caret),
              "the caret {caret:?} is outside its input {frame:?}"
            );
            assert!(
              inside(window.frame(), frame),
              "the input {frame:?} is outside its window {:?}",
              window.frame()
            );
            first = Some(caret);
            type_text(&app, "hello", &[4, 14, 37, 37, 31]);
          }
          2 => {
            let element = focused(&app).expect("the focused element");
            let caret = caret_bounds(&element);
            let before = first.unwrap();
            assert!(
              caret.origin.x > before.origin.x + 10.0,
              "the caret did not move with the text: {before:?} then {caret:?}"
            );
            assert!((caret.origin.y - before.origin.y).abs() < 0.5);
            tree.get_element_by_id_mut("button").unwrap().focus();
          }
          3 => {
            let element = focused(&app);
            assert!(
              element
                .as_deref()
                .is_none_or(|element| class_name(element) != "LurqCaretElement"),
              "the input was still the focused element after the focus left it"
            );
            println!(
              "the focused text input's caret is found through accessibility, follows typing and goes with the focus"
            );
            std::process::exit(0);
          }
          _ => unreachable!(),
        }
        phase += 1;
      })
      .run();
    panic!("the window closed before the caret was checked");
  }
}
