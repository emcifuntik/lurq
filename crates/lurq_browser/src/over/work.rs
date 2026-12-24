//! That an agent works in the page, and how a person takes it over.

use lurq::{
  app::{
    component::Component,
    ctx::Ctx,
    events::MouseEvent,
    theme::{BorderSize, PaletteColor, SpacingSize},
  },
  components::Row,
  layout::{Alignment, layout_kind::Justify},
  node::{Element, HitTestBehavior, border::Border, dimension::Dimension},
  ui::{ActionBar, Alert, Button, current_locale},
};

use super::{Place, layer};
use crate::AtWork;

/// The longest words of an agent that are shown.
const LONGEST: usize = 400;

pub(super) struct WorkHost;

impl Component for WorkHost {
  type Props = Place;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let page = ctx.props::<Place>().page.clone();
    let locale = current_locale();
    let words = &locale.web;
    let (takes, gives) = (page.clone(), page.clone());
    let take = Button::new(&words.take_over).on_click(move |_: MouseEvent| takes.take_over());
    let give = |label: &str| {
      let page = gives.clone();
      Button::new(label).on_click(move |_: MouseEvent| page.give_back())
    };
    let full = Dimension::Pct(100.0);
    match page.at_work().get() {
      AtWork::NoAgent => layer(),
      AtWork::Agent => layer()
        .child(
          Row::new()
            .absolute(0.0, 0.0, full, full)
            .hit_test(HitTestBehavior::None)
            .border(Border::inside(BorderSize::Md, PaletteColor::Info)),
        )
        .child(ActionBar::new(1).count_text(&words.agent_works).action(take)),
      AtWork::Person => layer().child(
        ActionBar::new(1)
          .count_text(&words.agent_waits)
          .action(give(&words.give_back)),
      ),
      AtWork::Asks(text) => {
        let text: String = text.chars().take(LONGEST).collect();
        layer()
          .align_items(Alignment::End)
          .justify(Justify::Center)
          .padding(SpacingSize::Lg)
          .child(
            Alert::new(&words.agent_asks)
              .description(&text)
              .action(give(&locale.common.done)),
          )
      }
    }
  }
}
