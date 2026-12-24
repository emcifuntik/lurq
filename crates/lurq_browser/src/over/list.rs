use std::sync::Arc;

use lurq::{
  app::{
    component::Component,
    ctx::{CollisionStrategy, Ctx, OutsidePress, Placement},
  },
  components::{Popup, SelectOption},
  core::{ElementRef, Signal},
  node::Element,
  ui::{Listbox, ListboxPart},
};
use lurq_browser_engine::ListItem;

use super::{Open, What, layer};

/// As a select of lurq's own.
const HIGHEST: f32 = 320.0;
/// Past so many only what is seen is built.
const MANY: usize = 100;

pub(super) struct OpenList {
  open: Signal<bool>,
  field: ElementRef,
}

impl Component for OpenList {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      open: Signal::new(true),
      field: ctx.element_ref(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let open = ctx.props::<Open>().clone();
    let What::List { at, items, chosen, .. } = &open.asked.what else {
      return layer();
    };
    let field = open.closing_field(*at, &self.field, open.closer());
    let (asked, close) = (Arc::clone(&open.asked), open.closer());
    let width = (at[2] / open.place.page.scale()) as f32;
    let list = Listbox::controlled_optional(*chosen, options(items), |_: &Option<usize>| {})
      .follow_focus(false)
      .on_choose(move |number: &usize| {
        if let What::List { reply, .. } = &asked.what {
          reply.give(*number);
        }
        close();
      })
      .style(ListboxPart::Root, |root| root.min_width(width).max_height(HIGHEST));
    let list = match items.len() > MANY {
      true => list
        .style(ListboxPart::Root, |root| root.width(width.max(160.0)).height(HIGHEST))
        .mount(ctx),
      false => list.into(),
    };
    let popup = Popup::new(self.field.clone(), list)
      .open(self.open.clone())
      .placement(Placement::BottomStart)
      .collision(CollisionStrategy::FlipThenClamp)
      .takes_focus(true)
      .on_dismiss(open.closer());
    layer().child(field).child(popup)
  }
}

/// Under a field that is typed in, which keeps the focus and the keys.
pub(super) struct OpenSuggestions {
  open: Signal<bool>,
  field: ElementRef,
}

impl Component for OpenSuggestions {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      open: Signal::new(true),
      field: ctx.element_ref(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let open = ctx.props::<Open>().clone();
    let What::Suggestions { at, items, active, .. } = &open.asked.what else {
      return layer();
    };
    let options = items.iter().enumerate().map(|(number, item)| {
      let option = SelectOption::new(number, item.value.as_str());
      match &item.label {
        Some(label) => option.detail(label.as_str()),
        None => option,
      }
    });
    let (asked, close) = (Arc::clone(&open.asked), open.closer());
    let width = (at[2] / open.place.page.scale()) as f32;
    let list = Listbox::controlled_optional(*active, options, |_: &Option<usize>| {})
      .focusable(false)
      .on_choose(move |number: &usize| {
        if let What::Suggestions { reply, .. } = &asked.what {
          reply.give(*number);
        }
        close();
      })
      .style(ListboxPart::Root, |root| root.min_width(width).max_height(HIGHEST));
    let popup = Popup::new(self.field.clone(), list)
      .open(self.open.clone())
      .placement(Placement::BottomStart)
      .collision(CollisionStrategy::FlipThenClamp)
      .outside_press(OutsidePress::PassThrough)
      .switch_on_anchor_press(false)
      .on_dismiss(open.closer());
    layer().child(open.field(*at, &self.field)).child(popup)
  }
}

fn options(items: &[ListItem]) -> Vec<SelectOption<usize>> {
  let mut group = None;
  let option = |item: &ListItem| {
    let mut option = SelectOption::new(item.number, item.label.as_str()).disabled(!item.enabled);
    if item.group != group {
      group = item.group.clone();
      // A nameless group ends the one before.
      option = option.group(item.group.as_deref().unwrap_or_default());
    }
    option
  };
  items.iter().map(option).collect()
}
