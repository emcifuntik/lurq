//! The keys of a menu that leaves the focus in the app's field: which item is the active one, and what the field's
//! keys do to it.

use std::{
  hash::{DefaultHasher, Hash, Hasher},
  sync::Arc,
};

use parking_lot::Mutex;

use crate::{
  app::events::{KeyboardEvent, MouseEvent},
  core::{ElementRef, Signal},
  layout::layout_kind::ScrollState,
  ui::{shared::command_held_key, toolbar::keyboard_click},
};

/// What an item does when it is chosen, or asked for aside.
type Action = Arc<dyn Fn() + Send + Sync>;

/// What an item asked for aside does with the press that asked.
pub(crate) type Aside = Arc<dyn Fn(&MouseEvent) + Send + Sync>;

/// What the keys can do with one item of the menu: choose it, and ask for it aside.
#[derive(Clone, Default)]
struct Row {
  choose: Option<Action>,
  aside: Option<Aside>,
}

#[derive(Default)]
struct Held {
  /// Whether the menu was open as it was last built.
  open: bool,
  /// What the items were as the menu was last built: the active one goes back to the first that can be chosen when
  /// it changes.
  seen: Option<u64>,
  /// Which items can be chosen, in order.
  choosable: Vec<bool>,
  /// The key of each item, in order, as the menu was last built: what the active item is followed by when what the
  /// menu holds changes.
  names: Vec<Option<Arc<str>>>,
  /// The item the keys are on, among the menu's items.
  active: Option<usize>,
  rows: Vec<Row>,
  /// Closes the menu as a person dismissing it does.
  dismiss: Option<Action>,
  /// The section that scrolls each item is in, by its place among the items, as the menu was last built.
  in_section: Vec<Option<usize>>,
  /// What holds each item in a section that scrolls, kept from one build to the next.
  holders: Vec<ElementRef>,
  /// Where each section that scrolls is scrolled to, and its box, kept from one build to the next.
  sections: Vec<(ScrollState, ElementRef)>,
}

/// What a menu that leaves the focus in the app's field keeps from one render to the next, kept by the app (made once,
/// as a [`DateMemory`](super::super::DateMemory) is): the field the focus stays in, and the item the keys are on.
/// Given to [`Menu::keeps_focus`](super::Menu::keeps_focus).
///
/// ```
/// use lurq::{
///   components::TextInput,
///   core::{ElementRef, Signal},
///   ui::{Menu, MenuItem, MenuKeys},
/// };
///
/// # fn build(field: ElementRef, open: Signal<bool>, keys: &MenuKeys) {
/// // `keys` is `MenuKeys::new(field.clone())`, made once with the component.
/// let menu = Menu::new(open, field.clone())
///   .keeps_focus(keys)
///   .item(MenuItem::new("Summarize").on_select(|| println!("summarize")))
///   .item(MenuItem::new("Explain").on_select(|| println!("explain")));
/// // A field whose own Enter sends: the menu's keys first, then its own.
/// let forward = keys.clone();
/// let input = TextInput::new(Signal::new(String::new())).ref_element(field).on_key_down(move |event| {
///   if forward.key_down(&event) {
///     return;
///   }
///   // The field's own keys.
/// });
/// # }
/// ```
#[derive(Clone)]
pub struct MenuKeys {
  field: ElementRef,
  held: Arc<Mutex<Held>>,
  /// Changed where the active item moves: what renders the menu again.
  tick: Signal<u64>,
}

#[lurq_macros::dynamic_builder]
impl MenuKeys {
  /// The keys of a menu whose focus stays in `field`: while it has the focus, the menu reads its keys.
  pub fn new(field: impl Into<ElementRef>) -> Self {
    Self {
      field: field.into(),
      held: Arc::default(),
      tick: Signal::new(0),
    }
  }

  /// The element the focus stays in.
  pub fn field(&self) -> &ElementRef {
    &self.field
  }

  /// The item the keys are on, by its place among the menu's items (not its separators, headings or elements), as
  /// the menu was last built: `None` while it is closed or has no item that can be chosen.
  pub fn active(&self) -> Option<usize> {
    self.held.lock().active
  }

  /// What a key pressed in the field does to the menu, where the menu is open: Up and Down move the active item round
  /// the items that can be chosen, Enter chooses it, Ctrl+Enter (Cmd+Enter on macOS) asks for it aside where it has
  /// [`on_open_aside`](super::MenuItem::on_open_aside), and Escape closes the menu. Says whether it took the key, which
  /// it then keeps from the field (`prevent_default`); a key a handler before it took is left alone. A field whose own
  /// keys come first forwards each key here before them; the menu's panel reads them too, and takes a key once.
  pub fn key_down(&self, event: &KeyboardEvent) -> bool {
    if event.default_prevented() || event.composing || event.alt {
      return false;
    }
    let command = command_held_key(event);
    let plain = !event.ctrl && !event.meta;
    let taken = match event.key.as_str() {
      "ArrowDown" | "ArrowUp" if plain && !event.shift => self.step(event.key == "ArrowDown"),
      "Enter" if command => self.aside(event),
      "Enter" if plain && !event.shift => self.choose(),
      "Escape" if plain => self.dismiss(),
      _ => false,
    };
    if taken {
      event.prevent_default();
    }
    taken
  }

  /// Moves the active item to the next that can be chosen, round the list.
  fn step(&self, forward: bool) -> bool {
    let mut held = self.held.lock();
    let count = held.choosable.len();
    if !held.open || !held.choosable.contains(&true) {
      return false;
    }
    let at = held.active.unwrap_or(if forward { count - 1 } else { 0 });
    let next = (1..=count)
      .map(|step| {
        if forward {
          (at + step) % count
        } else {
          (at + count - step) % count
        }
      })
      .find(|index| held.choosable[*index]);
    held.active = next;
    if let Some(next) = next {
      held.reveal(next);
    }
    drop(held);
    self.redraw();
    true
  }

  /// Chooses the active item.
  fn choose(&self) -> bool {
    let choose = {
      let held = self.held.lock();
      let Some(at) = held.active.filter(|_| held.open) else {
        return false;
      };
      held.rows.get(at).and_then(|row| row.choose.clone())
    };
    let Some(choose) = choose else {
      return false;
    };
    choose();
    true
  }

  /// Asks for the active item aside, where it can be.
  fn aside(&self, event: &KeyboardEvent) -> bool {
    let aside = {
      let held = self.held.lock();
      let Some(at) = held.active.filter(|_| held.open) else {
        return false;
      };
      held.rows.get(at).and_then(|row| row.aside.clone())
    };
    let Some(aside) = aside else {
      return false;
    };
    let mut press = keyboard_click();
    (press.shift, press.ctrl, press.meta) = (event.shift, event.ctrl, event.meta);
    aside(&press);
    true
  }

  /// Closes the menu as a person dismissing it does.
  fn dismiss(&self) -> bool {
    let dismiss = {
      let held = self.held.lock();
      held.dismiss.clone().filter(|_| held.open)
    };
    let Some(dismiss) = dismiss else {
      return false;
    };
    dismiss();
    true
  }

  fn redraw(&self) {
    self.tick.update(|tick| *tick = tick.wrapping_add(1));
  }

  /// Makes the item at `index` the active one, where it can be chosen: the pointer came onto it.
  pub(crate) fn point(&self, index: usize) {
    let mut held = self.held.lock();
    if held.active == Some(index) || !held.choosable.get(index).copied().unwrap_or(false) {
      return;
    }
    held.active = Some(index);
    drop(held);
    self.redraw();
  }

  /// Starts a build of the menu, `open` or not, whose items are `items` (each one's label, whether it can be chosen,
  /// and its key), closed by a person with `dismiss`: says which item is the active one. It is the first that can be
  /// chosen as the menu opens; it stays where the keys put it while the items are the same, and, where they change,
  /// on the item of the same key while there is one that can be chosen. Else it goes back to the first,
  /// and the sections that scroll to their tops. Read so that a move of it renders the menu again.
  pub(crate) fn begin(&self, open: bool, items: &[MenuKeysItem<'_>], dismiss: Action) -> Option<usize> {
    self.tick.get();
    let mut held = self.held.lock();
    held.rows = vec![Row::default(); items.len()];
    held.in_section = vec![None; items.len()];
    held.dismiss = Some(dismiss);
    if !open {
      (held.open, held.seen, held.active) = (false, None, None);
      held.choosable.clear();
      held.names.clear();
      return None;
    }
    let mut hasher = DefaultHasher::new();
    items
      .iter()
      .for_each(|(label, choosable, _)| (label, choosable).hash(&mut hasher));
    let seen = hasher.finish();
    // The key of the item the keys were on, before the items are taken anew.
    let was = held
      .active
      .filter(|_| held.open)
      .and_then(|at| held.names.get(at).cloned().flatten());
    held.choosable = items.iter().map(|(_, choosable, _)| *choosable).collect();
    held.names = items.iter().map(|(_, _, name)| name.map(Arc::from)).collect();
    let first = held.choosable.iter().position(|choosable| *choosable);
    let choosable = |at: &usize| held.choosable.get(*at).copied().unwrap_or(false);
    let kept = if held.open && held.seen == Some(seen) {
      held.active.filter(choosable)
    } else {
      // Other items: the same one, where it is still there by its key.
      was
        .and_then(|was| held.names.iter().position(|name| name.as_deref() == Some(&*was)))
        .filter(choosable)
    };
    // Opened, or holding other items: its sections go back to their tops, where the first item is.
    if kept.is_none() {
      for (scroll, _) in &held.sections {
        if scroll.scroll_y() != 0.0 {
          scroll.set_scroll_pending(scroll.scroll_x(), 0.0);
        }
      }
    }
    held.active = kept.or(first);
    (held.open, held.seen) = (true, Some(seen));
    held.active
  }

  /// Where the section that scrolls at `section`, among the menu's in order, is scrolled to, and the ref of its box.
  pub(crate) fn section(&self, section: usize) -> (ScrollState, ElementRef) {
    let mut held = self.held.lock();
    while held.sections.len() <= section {
      held.sections.push((ScrollState::new(), ElementRef::new()));
    }
    held.sections[section].clone()
  }

  /// Says that the item at `index` is in the section that scrolls at `section`: gives the ref of what holds it, which
  /// the keys scroll into view there.
  pub(crate) fn in_section(&self, index: usize, section: usize) -> ElementRef {
    let mut held = self.held.lock();
    if let Some(at) = held.in_section.get_mut(index) {
      *at = Some(section);
    }
    while held.holders.len() <= index {
      held.holders.push(ElementRef::new());
    }
    held.holders[index].clone()
  }

  /// What choosing the item at `index`, and asking for it aside, do: the item tells them as it is built.
  pub(crate) fn register(&self, index: usize, choose: Option<Action>, aside: Option<Aside>) {
    if let Some(row) = self.held.lock().rows.get_mut(index) {
      *row = Row { choose, aside };
    }
  }
}

impl Held {
  /// Scrolls the section the item at `index` is in by the least that shows it whole, as it was last laid out.
  fn reveal(&self, index: usize) {
    let Some(Some(section)) = self.in_section.get(index) else {
      return;
    };
    let (Some((scroll, view)), Some(row)) = (self.sections.get(*section), self.holders.get(index)) else {
      return;
    };
    let (view, row) = (view.bounds(), row.bounds());
    if view.height <= 0.0 || row.height <= 0.0 {
      return;
    }
    let by = if row.y < view.y {
      row.y - view.y
    } else if row.y + row.height > view.y + view.height {
      row.y + row.height - view.y - view.height
    } else {
      return;
    };
    scroll.set_scroll_pending(scroll.scroll_x(), (scroll.scroll_y() + by).max(0.0));
  }
}

/// An item of a menu as its keys see it: its label, whether it can be chosen, and its key.
pub(crate) type MenuKeysItem<'a> = (&'a str, bool, Option<&'a str>);

/// What a menu that keeps the focus in a field gives each of its items: the keys, its place among the items, and
/// whether it is the active one.
#[derive(Clone)]
pub(crate) struct ItemKeys {
  pub(crate) keys: MenuKeys,
  pub(crate) index: usize,
  pub(crate) active: bool,
}
