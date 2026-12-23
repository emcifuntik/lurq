//! A view in a tree with no window over a page that is real. Needs the machine's WebView2.
#![cfg(windows)]

use std::{
  path::PathBuf,
  sync::Arc,
  time::{Duration, Instant},
};

use lurq::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
    events::{DraggedPaths, ImeEvent, MouseButton, TouchPhase},
  },
  components::{Column, Row},
  node::Element,
  raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle},
};
use lurq_browser::{Browser, EngineOptions, PageMenu, PageOptions, Request, WebPage, WebView};
use serde_json::{Value, json};

struct Nowhere;

impl HasWindowHandle for Nowhere {
  fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
    Err(HandleError::Unavailable)
  }
}

impl HasDisplayHandle for Nowhere {
  fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
    Err(HandleError::Unavailable)
  }
}

#[derive(Clone, PartialEq)]
struct Shown(WebPage, PageMenu);

impl DevtoolsInspectable for Shown {}

/// The page is 40 pixels below the window's top.
struct Root;

impl Component for Root {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let Shown(page, menu) = ctx.props::<Shown>().clone();
    Column::new()
      .child(Row::new().size(1280.0, 40.0))
      .child(Row::new().size(1280.0, 720.0).child(WebView::new(&page).menu(&menu)))
  }
}

/// Its fields are let go of in this order: the folder once the browser no longer holds it.
struct Fixture {
  app: App,
  tree: Tree,
  page: WebPage,
  menu: PageMenu,
  folder: Folder,
}

struct Folder(PathBuf);

impl Drop for Folder {
  fn drop(&mut self) {
    // The browser holds the folder a little after it is closed. One that never lets go of it has not ended.
    let from = Instant::now();
    while self.0.exists() && std::fs::remove_dir_all(&self.0).is_err() {
      if from.elapsed() > Duration::from_secs(15) {
        assert!(std::thread::panicking(), "the browser lives on in {:?}", self.0);
        return;
      }
      std::thread::sleep(Duration::from_millis(100));
    }
  }
}

const PAGE: &str = "data:text/html,<body style='margin:0;height:3000px'><input id=i value=four style='position:absolute;left:0;top:0;\
                    width:200px;height:50px'><script>said = []; for (const kind of ['pointerdown', 'touchend']) \
                    addEventListener(kind, e => said.push(e.pointerType ?? kind)); addEventListener('dragover', e => \
                    e.preventDefault()); addEventListener('drop', e => { e.preventDefault(); \
                    said.push(e.dataTransfer.files[0].name) })</script>";

impl Fixture {
  fn new(name: &str) -> Self {
    let folder = std::env::temp_dir().join(format!("lurq-browser-test-{name}-{}", std::process::id()));
    let browser = Browser::start(EngineOptions {
      folder: folder.clone(),
      ..Default::default()
    })
    .unwrap();
    let menu = PageMenu::default();
    let shown = menu.clone();
    let options = PageOptions {
      on_request: Arc::new(move |request| match request {
        Request::Menu { of, mut items, reply } => {
          items.retain(|item| item.name == "selectAll");
          shown.show(of, items, reply);
        }
        other => other.by_default(),
      }),
      ..Default::default()
    };
    let page = browser.open(PAGE, options);
    let (mut app, mut tree) = (App::new(), Tree::new());
    tree.resize(1280, 760);
    tree.mount_root::<Root>(&mut app, Shown(page.clone(), menu.clone()));
    let mut fixture = Self {
      app,
      tree,
      page,
      menu,
      folder: Folder(folder),
    };
    fixture.until("the page loads", |f| !f.page.loading().get_untracked());
    fixture
  }

  fn until(&mut self, what: &str, is: impl Fn(&mut Self) -> bool) {
    let from = Instant::now();
    loop {
      self.tree.pass(&mut self.app, &Nowhere);
      if is(self) {
        return;
      }
      assert!(from.elapsed() < Duration::from_secs(10), "not so in time: {what}");
      std::thread::sleep(Duration::from_millis(20));
    }
  }

  fn eval(&self, script: &str) -> Value {
    self.page.eval(script).wait().unwrap()
  }

  fn press(&mut self, x: f32, y: f32, button: MouseButton) {
    self.tree.mouse_move(x, y);
    self.tree.mouse_down(x, y, button);
    self.tree.mouse_up(x, y, button);
  }
}

#[test]
fn text_is_composed_into_the_page_that_has_the_focus() {
  let mut f = Fixture::new("view-text");
  // A page just begun takes a moment to be led the pointer.
  f.until("the field is pressed", |f| {
    f.press(100.0, 65.0, MouseButton::Left);
    f.eval("document.activeElement.id") == "i"
  });
  assert!(f.tree.ime_allowed());
  f.until("the candidates go to the field", |f| {
    f.tree
      .ime_cursor_area()
      .is_some_and(|at| (at.x, at.y, at.height) == (0.0, 40.0, 50.0))
  });
  f.eval("i.select()");
  f.tree.ime(ImeEvent::Preedit {
    text: "に".into(),
    cursor: None,
  });
  f.until("it is composed", |f| f.eval("i.value") == "に");
  assert!(f.tree.is_composing());
  f.tree.ime(ImeEvent::Preedit {
    text: String::new(),
    cursor: None,
  });
  f.tree.ime(ImeEvent::Commit("日本".into()));
  f.until("it is committed", |f| f.eval("i.value") == "日本");
}

#[test]
fn the_menu_files_and_fingers_reach_the_page() {
  let mut f = Fixture::new("view-hand");
  f.until("the page hears the pointer", |f| {
    f.press(300.0, 300.0, MouseButton::Left);
    f.eval("said.length > 0") == true
  });
  let page = f.tree.focused_element().map(|focused| focused.node_id());
  assert!(page.is_some());

  f.press(100.0, 65.0, MouseButton::Right);
  f.until("the menu has the focus", |f| {
    f.menu.is_open()
      && f
        .tree
        .focused_element()
        .is_some_and(|focused| Some(focused.node_id()) != page)
  });
  f.eval("said.length = 0; addEventListener('keydown', e => said.push(e.key))");
  f.tree.key_down("Enter".into(), "Enter".into(), false, false, false);
  f.tree.key_up("Enter".into(), "Enter".into(), false, false, false);
  f.until("all is selected", |f| {
    f.eval("[i.selectionStart, i.selectionEnd]") == json!([0, 4])
  });
  assert!(!f.menu.is_open());
  assert_eq!(f.eval("said.length"), 0, "the menu's key went to the page too");

  f.press(100.0, 65.0, MouseButton::Right);
  f.until("it is open again", |f| f.menu.is_open());
  f.tree.pass(&mut f.app, &Nowhere);
  f.tree.key_down("Escape".into(), "Escape".into(), false, false, false);
  f.until("it is closed", |f| !f.menu.is_open());
  f.until("the page has the focus again", |f| {
    f.tree.key_down("z".into(), "KeyZ".into(), false, false, false);
    f.eval("said.at(-1)") == "z"
  });

  let file = f.folder.0.join("dropped.txt");
  std::fs::write(&file, "text").unwrap();
  let files = DraggedPaths::from_paths([file]);
  f.tree.file_drag_enter(files.clone(), 300.0, 300.0);
  f.tree.file_drag_over(310.0, 300.0);
  f.tree.file_drop(files, 310.0, 300.0);
  f.until("a file is dropped", |f| f.eval("said.at(-1)") == "dropped.txt");

  // Last, for a tap goes on to be a click a while after.
  f.eval("said.length = 0");
  f.until("a finger taps", |f| {
    f.tree.touch_event(1, TouchPhase::Start, 300.0, 300.0, None);
    f.tree.touch_event(1, TouchPhase::End, 300.0, 300.0, None);
    f.eval("said.includes('touch') && said.includes('touchend')") == true
  });
  assert_eq!(f.eval("said.includes('mouse')"), false, "lurq pressed as the mouse too");
}
