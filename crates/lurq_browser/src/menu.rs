use std::sync::{
  Arc, Mutex,
  atomic::{AtomicU64, Ordering},
};

use lurq::{
  app::{
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
  },
  components::Row,
  core::{ElementRef, Signal},
  node::Element,
  ui,
};
use lurq_browser_engine::{MenuFor, MenuItem, MenuKind, Reply};

use crate::WebPage;

/// The menu of the right button, drawn by lurq in the theme of the app: `Request::Menu` is shown with
/// [`show`](Self::show), and the page's view is given it with `WebView::menu`. One for each page.
#[derive(Clone)]
pub struct PageMenu(Signal<Option<Arc<Asked>>>);

struct Asked {
  number: u64,
  of: MenuFor,
  items: Vec<MenuItem>,
  reply: Mutex<Option<Reply<i32>>>,
}

impl Default for PageMenu {
  fn default() -> Self {
    Self(Signal::new(None))
  }
}

impl PartialEq for PageMenu {
  fn eq(&self, other: &Self) -> bool {
    self.0.id() == other.0.id()
  }
}

impl PageMenu {
  /// An app that offers less, or in words of its own, changes the items before.
  pub fn show(&self, of: MenuFor, items: Vec<MenuItem>, reply: Reply<i32>) {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    self.0.set((!items.is_empty()).then(|| {
      Arc::new(Asked {
        number: NEXT.fetch_add(1, Ordering::Relaxed),
        of,
        items,
        reply: Mutex::new(Some(reply)),
      })
    }));
  }

  pub fn is_open(&self) -> bool {
    self.0.with_untracked(Option::is_some)
  }

  /// Nothing is chosen.
  pub fn close(&self) {
    self.0.set(None);
  }
}

#[derive(Clone)]
pub(crate) struct MenuPlace {
  pub page: WebPage,
  pub menu: PageMenu,
  pub anchor: ElementRef,
}

/// The anchor is one for as long as the view lives.
impl PartialEq for MenuPlace {
  fn eq(&self, other: &Self) -> bool {
    self.page == other.page && self.menu == other.menu
  }
}

impl DevtoolsInspectable for MenuPlace {}

pub(crate) struct MenuHost;

impl Component for MenuHost {
  type Props = MenuPlace;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let place = ctx.props::<MenuPlace>().clone();
    let asked = place.menu.0.get();
    match asked {
      Some(asked) => {
        let key = asked.number.to_string();
        Row::new().child(ctx.mount_keyed::<OpenMenu>(&key, Open { place, asked }))
      }
      None => Row::new(),
    }
  }
}

#[derive(Clone)]
struct Open {
  place: MenuPlace,
  asked: Arc<Asked>,
}

impl PartialEq for Open {
  fn eq(&self, other: &Self) -> bool {
    self.asked.number == other.asked.number && self.place == other.place
  }
}

impl DevtoolsInspectable for Open {}

struct OpenMenu {
  open: Signal<bool>,
  /// Of each submenu, in the order they are met in.
  within: Vec<(Signal<bool>, ElementRef)>,
}

fn submenus(items: &[MenuItem]) -> usize {
  let of = |item: &MenuItem| match &item.kind {
    MenuKind::Submenu(items) => 1 + submenus(items),
    _ => 0,
  };
  items.iter().map(of).sum()
}

impl Component for OpenMenu {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    let count = submenus(&ctx.props::<Open>().asked.items);
    Self {
      open: Signal::new(true),
      within: (0..count).map(|_| (Signal::new(false), ElementRef::new())).collect(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let Open { place, asked } = ctx.props::<Open>().clone();
    let menu = ui::Menu::new(self.open.clone(), place.anchor.clone())
      .at(Some(place.page.in_window(asked.of.at)))
      .on_open_change({
        let (menu, number) = (place.menu.clone(), asked.number);
        move |open| {
          let ours = menu
            .0
            .with_untracked(|shown| shown.as_ref().is_some_and(|shown| shown.number == number));
          if !open && ours {
            menu.close();
          }
        }
      });
    filled(menu, &asked.items, &asked, &mut self.within.iter())
  }
}

fn filled<'a>(
  mut menu: ui::Menu,
  items: &[MenuItem],
  asked: &Arc<Asked>,
  within: &mut impl Iterator<Item = &'a (Signal<bool>, ElementRef)>,
) -> ui::Menu {
  for item in items {
    let mut row = ui::MenuItem::new(&item.label).disabled(!item.enabled);
    if !item.shortcut.is_empty() {
      row = row.shortcut(&item.shortcut);
    }
    row = match &item.kind {
      MenuKind::Separator => {
        menu = menu.separator();
        continue;
      }
      MenuKind::Submenu(items) => match within.next() {
        Some((open, anchor)) => {
          let inner = ui::Menu::new(open.clone(), anchor.clone());
          row.submenu(filled(inner, items, asked, within))
        }
        None => continue,
      },
      MenuKind::Checked(on) => row.checked(*on),
      MenuKind::Command => row,
    };
    if !matches!(item.kind, MenuKind::Submenu(_)) {
      let (asked, id) = (Arc::clone(asked), item.id);
      row = row.on_select(move || {
        if let Some(reply) = asked.reply.lock().unwrap().take() {
          reply.give(id);
        }
      });
    }
    menu = menu.item(row);
  }
  menu
}
