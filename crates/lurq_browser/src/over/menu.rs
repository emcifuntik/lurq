use std::sync::Arc;

use lurq::{
  app::{component::Component, ctx::Ctx},
  core::{ElementRef, Signal},
  node::Element,
  ui,
};
use lurq_browser_engine::{MenuItem, MenuKind};

use super::{Asked, Open, What};

pub(super) struct OpenMenu {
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
    let count = match &ctx.props::<Open>().asked.what {
      What::Menu { items, .. } => submenus(items),
      _ => 0,
    };
    Self {
      open: Signal::new(true),
      within: (0..count).map(|_| (Signal::new(false), ElementRef::new())).collect(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let open = ctx.props::<Open>().clone();
    let close = open.closer();
    let menu = ui::Menu::new(self.open.clone(), open.place.anchor.clone()).on_open_change(move |open| {
      if !open {
        close();
      }
    });
    match &open.asked.what {
      What::Menu { of, items, .. } => {
        let menu = menu.at(Some(open.place.page.in_window(of.at)));
        filled(menu, items, &open.asked, &mut self.within.iter())
      }
      _ => menu,
    }
  }
}

fn filled<'a>(
  mut menu: ui::Menu,
  items: &[MenuItem],
  asked: &Arc<Asked<What>>,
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
        if let What::Menu { reply, .. } = &asked.what {
          reply.give(id);
        }
      });
    }
    menu = menu.item(row);
  }
  menu
}
