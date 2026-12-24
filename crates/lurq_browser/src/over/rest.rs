//! What became of the page: it crashed, does not answer, or could not be made.

use lurq::{
  app::{component::Component, ctx::Ctx, events::MouseEvent, theme::PaletteColor},
  components::Row,
  core::Signal,
  layout::Alignment,
  node::{Element, dimension::Dimension},
  ui::{Button, EmptyState, MessageBox, MessageBoxRole, MessageBoxVariant, current_locale, icons},
};
use lurq_browser_engine::Life;

use super::{Place, layer};

pub(super) struct RestHost {
  asks: Signal<bool>,
}

impl Component for RestHost {
  type Props = Place;

  fn create(ctx: &mut Ctx) -> Self {
    let life = ctx.props::<Place>().page.life().clone();
    let asks = Signal::new(false);
    let told = asks.clone();
    let stuck = move |life: &Life| {
      let is_stuck = *life == Life::Stuck;
      if told.with_untracked(|asks| *asks != is_stuck) {
        told.set(is_stuck);
      }
    };
    life.with_untracked(&stuck);
    ctx.watch(&life, stuck);
    Self { asks }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let page = ctx.props::<Place>().page.clone();
    let words = current_locale().web.clone();
    let lies = |title: &str, text: &str| {
      let page = page.clone();
      let again = Button::new(&words.load_again).on_click(move |_: MouseEvent| page.reload());
      let mut state = EmptyState::new(title)
        .icon(icons::REFRESH)
        .bordered(false)
        .action(again);
      if !text.is_empty() {
        state = state.description(text);
      }
      let full = Dimension::Pct(100.0);
      Row::new()
        .absolute(0.0, 0.0, full, full)
        .align_items(Alignment::Center)
        .background(PaletteColor::Background)
        .child(state)
    };
    match page.life().get() {
      Life::Crashed(_) => lies(&words.crashed, &words.crashed_text),
      Life::Failed(_) => lies(&words.not_started, ""),
      Life::Stuck => {
        let stopped = page.clone();
        let asks = MessageBox::new(self.asks.clone())
          .variant(MessageBoxVariant::Warning)
          .title(&words.stuck)
          .description(&words.stuck_text)
          .answer(&words.wait, MessageBoxRole::Cancel, || {})
          .answer(&words.stop, MessageBoxRole::Default, move || stopped.stop());
        layer().child(asks)
      }
      _ => layer(),
    }
  }
}
