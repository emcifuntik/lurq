//! The Edit menu lurq puts in an app's bar on a Mac has each item of the system's once (AppKit inserted its own
//! "Emoji & Symbols" and "Start Dictation…" over lurq's, more than once into each menu), after the bar is set again.
//! On AppKit's main thread, so not under the ordinary harness; other hosts do nothing.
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
    app::{App, Menu, MenuBar, Tree, component::Component, ctx::Ctx, winit_shell::WinitWindow},
    components::Text,
    node::Element,
  };
  use objc2::{runtime::Sel, sel};
  use objc2_app_kit::NSApplication;
  use objc2_foundation::{MainThreadMarker, NSString};

  struct Root;
  impl Component for Root {
    type Props = ();
    fn create(_: &mut Ctx) -> Self {
      Self
    }
    fn render(&self, _: &mut Ctx) -> impl Into<Element> {
      Text::new("The Edit menu")
    }
  }

  /// A bar of the Edit menu and a menu of the app's, which differs each time so that the bar is built again.
  fn bar(number: usize) -> MenuBar {
    MenuBar {
      menus: vec![
        Menu::edit(),
        Menu {
          title: format!("File {number}").into(),
          items: vec![],
        },
      ],
      ..Default::default()
    }
  }

  /// The titles of the Edit menu in the bar now, and the action of each.
  fn edit_menu(app: &NSApplication) -> Vec<(String, Option<Sel>)> {
    let edit = app
      .mainMenu()
      .expect("lurq's bar")
      .itemWithTitle(&NSString::from_str("Edit"))
      .expect("the Edit menu")
      .submenu()
      .expect("its items");
    (0..edit.numberOfItems())
      .map(|index| {
        let item = edit.itemAtIndex(index).unwrap();
        (item.title().to_string(), item.action())
      })
      .collect()
  }

  #[track_caller]
  fn once_each(items: &[(String, Option<Sel>)], bar: usize) {
    for (title, action) in [
      ("Emoji & Symbols", sel!(orderFrontCharacterPalette:)),
      ("Start Dictation…", sel!(startDictation:)),
    ] {
      let found: Vec<_> = items.iter().filter(|(item, _)| item == title).collect();
      assert_eq!(found.len(), 1, "{title} once in bar {bar}: {items:?}");
      assert_eq!(found[0].1, Some(action), "{title} does what the system's does");
    }
    // Every other item the system adds (Writing Tools, AutoFill) is there once at most too.
    for (index, (title, _)) in items.iter().enumerate() {
      assert!(
        title.is_empty() || !items[..index].iter().any(|(before, _)| before == title),
        "{title} twice in bar {bar}: {items:?}"
      );
    }
  }

  pub fn run() {
    let mut app = App::new();
    let mut tree = Tree::new();
    tree.mount_root::<Root>(&mut app, ());
    app.set_menu_bar(bar(0));
    let controller = app.menu_controller();
    let started = Instant::now();
    let mut last = Instant::now();
    let mut phase = 0;
    WinitWindow::new(app, tree)
      .with_title("lurq Edit menu")
      .with_size(300, 180)
      .on_tick(move |_, _| {
        assert!(
          started.elapsed() < Duration::from_secs(15),
          "the Edit menu test timed out"
        );
        // AppKit adds its items when it comes to the menu, a turn of the loop or more after the bar is set.
        if last.elapsed() < Duration::from_millis(150) {
          return;
        }
        last = Instant::now();
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        match phase {
          0 | 2 | 4 => once_each(&edit_menu(&app), phase / 2),
          1 | 3 => controller.set(bar(phase / 2 + 1)),
          _ => {
            println!("the Edit menu has each item of the system's once, in each bar set");
            std::process::exit(0);
          }
        }
        phase += 1;
      })
      .run();
    panic!("the loop ended before the Edit menu was checked");
  }
}
