//! A page draws only where someone sees it. Needs the machine's WebView2; its window is past every monitor.
#![cfg(windows)]

#[path = "../../lurq_browser_engine/tests/common/mod.rs"]
mod common;

mod stage;

use common::Folder;
use lurq::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
  },
  components::{Column, Row, ScrollVertical},
  core::Signal,
  layout::layout_kind::ScrollState,
  node::Element,
};
use lurq_browser::{Browser, EngineOptions, PageOptions, WebPage, WebView};
use serde_json::json;
use stage::Stage;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindow};

#[derive(Clone)]
struct Shown {
  page: Signal<Option<WebPage>>,
  scrolled: ScrollState,
}

impl PartialEq for Shown {
  fn eq(&self, other: &Self) -> bool {
    self.page.id() == other.page.id()
  }
}

impl DevtoolsInspectable for Shown {}

struct Root;

impl Component for Root {
  type Props = Shown;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let Shown { page, scrolled } = ctx.props::<Shown>().clone();
    let mut column = Column::new();
    if let Some(page) = page.get() {
      column = column.child(Row::new().size(1000.0, 600.0).child(WebView::new(&page)));
    }
    ScrollVertical::new(column.child(Row::new().size(1000.0, 5000.0)))
      .with_scroll_state(scrolled)
      .size(1280.0, 760.0)
  }
}

fn is(stage: &mut Stage, page: &WebPage, state: &str, what: &str) {
  stage.until(&format!("{what}: {state}"), |_| {
    (page.eval("document.visibilityState").wait() == Ok(json!(state))).then_some(())
  });
}

#[test]
fn a_page_knows_whether_it_is_seen() {
  let folder = Folder::new("seen");
  let browser = Browser::start(EngineOptions {
    folder: folder.0.clone(),
    ..Default::default()
  })
  .unwrap();
  let open = || browser.open("data:text/html,one", PageOptions::default());
  let (page, other) = (open(), open());
  let shown = Shown {
    page: Signal::new(Some(page.clone())),
    scrolled: ScrollState::new(),
  };
  let (mut app, mut tree) = (App::new(), Tree::new());
  tree.mount_root::<Root>(&mut app, shown.clone());
  let mut stage = Stage::new(app, tree);
  let size = |page: &WebPage| page.eval("[innerWidth, innerHeight]").wait().unwrap();
  is(&mut stage, &page, "visible", "shown");
  assert!(common::within(3000, || size(&page) == json!([1000, 600])));

  let _ = unsafe { ShowWindow(stage.window.0, SW_SHOWMINNOACTIVE) };
  is(&mut stage, &page, "hidden", "its window is minimized");
  let _ = unsafe { ShowWindow(stage.window.0, SW_SHOWNOACTIVATE) };
  is(&mut stage, &page, "visible", "its window is back");
  let _ = unsafe { ShowWindow(stage.window.0, SW_HIDE) };
  is(&mut stage, &page, "hidden", "its window is hidden");
  let _ = unsafe { ShowWindow(stage.window.0, SW_SHOWNOACTIVATE) };
  is(&mut stage, &page, "visible", "its window is shown");
  stage.window.cloak(true);
  is(&mut stage, &page, "hidden", "its window is on another desktop");
  stage.window.cloak(false);
  is(&mut stage, &page, "visible", "its window is on this desktop");

  shown.scrolled.set_scroll(0.0, 2000.0);
  is(&mut stage, &page, "hidden", "scrolled away");
  shown.scrolled.set_scroll(0.0, 0.0);
  is(&mut stage, &page, "visible", "scrolled back");

  shown.page.set(Some(other.clone()));
  is(&mut stage, &page, "hidden", "the view shows another");
  is(&mut stage, &other, "visible", "the view shows it");
  assert!(common::within(3000, || size(&other) == json!([1000, 600])));
  shown.page.set(None);
  is(&mut stage, &other, "hidden", "no view shows it");
}
