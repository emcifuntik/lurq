use std::sync::Arc;

use lurq::{
  app::{
    component::Component,
    ctx::{Ctx, Placement},
    events::MouseEvent,
    theme::SpacingSize,
  },
  components::{Column, Popup, Row},
  core::{Date, ElementRef, Signal, Time, Weekday, YearMonth},
  layout::Alignment,
  node::{Element, color::Color},
  ui::{Button, ButtonVariant, Calendar, ColorPicker, Length, MonthPicker, Popover, TimePicker, current_locale},
};
use lurq_browser_engine::{PickerFor, PickerKind};

use super::{Asked, Open, What, layer};

pub(super) struct OpenPicker {
  open: Signal<bool>,
  field: ElementRef,
  date: Signal<Option<Date>>,
  month: Signal<Option<YearMonth>>,
  time: Signal<Option<Time>>,
  color: Signal<Color>,
}

fn month(text: &str) -> Option<YearMonth> {
  let (year, month) = text.split_once('-')?;
  YearMonth::new(year.parse().ok()?, month.parse().ok()?)
}

/// The Monday of `2026-W52`.
fn week(text: &str) -> Option<Date> {
  let (year, week) = text.split_once("-W")?;
  // The fourth of January is always in the first week.
  let first = Date::new(year.parse().ok()?, 1, 4)?.start_of_week(Weekday::Monday);
  Some(first.add_days((week.parse::<i64>().ok()? - 1) * 7))
}

/// Without the parts of a second, which HTML allows.
fn time(text: &str) -> Option<Time> {
  text.split('.').next()?.parse().ok()
}

fn date(kind: PickerKind, text: &str) -> Option<Date> {
  match kind {
    PickerKind::Week => week(text),
    PickerKind::DateTime => text.split('T').next()?.parse().ok(),
    _ => text.parse().ok(),
  }
}

/// As HTML writes it: with seconds only where there are some.
fn written(time: Time) -> String {
  let text = time.to_string();
  match text.strip_suffix(":00") {
    Some(short) => short.to_owned(),
    None => text,
  }
}

fn week_of(date: Date) -> String {
  let (year, week) = date.iso_week();
  format!("{year:04}-W{week:02}")
}

/// Whether the page takes the day: its steps are counted from the least it takes, and else from the first of 1970.
fn is_a_step(of: &PickerFor, day: Date) -> bool {
  let days = match of.kind {
    PickerKind::Date => of.step.unwrap_or(1.0),
    PickerKind::Week => of.step.unwrap_or(1.0) * 7.0,
    _ => 1.0,
  };
  let days = days.max(1.0) as i64;
  let from = of.min.as_deref().and_then(|min| date(of.kind, min));
  let week = |day: Date| day.start_of_week(Weekday::Monday).unix_days();
  match (of.kind, from) {
    (PickerKind::Week, Some(from)) => (week(day) - week(from)) % days == 0,
    // The week of 1970-W01 begins with Monday, 29 December 1969.
    (PickerKind::Week, None) => (week(day) + 3) % days == 0,
    (_, from) => (day.unix_days() - from.map_or(0, Date::unix_days)) % days == 0,
  }
}

impl Component for OpenPicker {
  type Props = Open;

  fn create(ctx: &mut Ctx) -> Self {
    let asked = Arc::clone(&ctx.props::<Open>().asked);
    let (kind, value) = match &asked.what {
      What::Picker { of, .. } => (of.kind, of.value.as_str()),
      _ => (PickerKind::Date, ""),
    };
    Self {
      open: Signal::new(true),
      field: ctx.element_ref(),
      date: Signal::new(date(kind, value)),
      month: Signal::new(month(value)),
      time: Signal::new(time(value.split('T').next_back().unwrap_or_default())),
      color: Signal::new(Color::parse(value).unwrap_or(Color::new(0, 0, 0, 255))),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let open = ctx.props::<Open>().clone();
    let What::Picker { of, .. } = &open.asked.what else {
      return Row::new();
    };
    let give = Give {
      asked: Arc::clone(&open.asked),
      close: Arc::new(open.closer()),
    };
    let (dismissed, color) = (give.clone(), self.color.clone());
    let is_color = of.kind == PickerKind::Color;
    // The color is given as it is when the picker is closed.
    let dismiss = move || match is_color {
      true => dismissed.value(color.get_untracked().to_hex()),
      false => (dismissed.close)(),
    };
    let field = open.closing_field(of.at, &self.field, dismiss.clone());
    let panel = match of.kind {
      PickerKind::Date | PickerKind::Week | PickerKind::DateTime => self.days(ctx, of, &give),
      PickerKind::Month => self.months(ctx, of, &give),
      PickerKind::Time => self.hours(ctx, of, &give),
      PickerKind::Color => self.colors(of, dismiss),
    };
    layer().child(field).child(panel)
  }
}

#[derive(Clone)]
struct Give {
  asked: Arc<Asked<What>>,
  close: Arc<dyn Fn() + Send + Sync>,
}

impl Give {
  fn value(&self, value: String) {
    if let What::Picker { reply, .. } = &self.asked.what {
      reply.give(value);
    }
    (self.close)();
  }
}

impl OpenPicker {
  fn popup(&self, give: &Give, panel: impl Into<Element>) -> Popup {
    let close = Arc::clone(&give.close);
    Popup::new(self.field.clone(), panel)
      .open(self.open.clone())
      .placement(Placement::BottomStart)
      .takes_focus(true)
      .on_dismiss(move || close())
  }

  fn popover(&self, content: impl Into<Element>) -> Popover {
    Popover::new(self.open.clone(), self.field.clone())
      .width(Length::Auto)
      .placement(Placement::BottomStart)
      .child(content)
  }

  fn clear(&self, of: &PickerFor, give: &Give) -> Option<Element> {
    let give = give.clone();
    let words = current_locale();
    (!of.required).then(|| {
      Button::new(&words.common.clear)
        .variant(ButtonVariant::Ghost)
        .on_click(move |_: MouseEvent| give.value(String::new()))
        .into()
    })
  }

  fn days(&self, ctx: &mut Ctx, of: &PickerFor, give: &Give) -> Element {
    let kind = of.kind;
    let limit = |text: &Option<String>| text.as_deref().and_then(|text| date(kind, text));
    let (least, most) = (limit(&of.min), limit(&of.max));
    let most = most.map(|day| match kind {
      PickerKind::Week => day.add_days(6),
      _ => day,
    });
    let mut days = Calendar::new(self.date.clone())
      .autofocus(true)
      .week_numbers(kind == PickerKind::Week);
    if let Some(least) = least {
      days = days.min(least);
    }
    if let Some(most) = most {
      days = days.max(most);
    }
    let steps = of.clone();
    days = days.disabled_days(move |day| !is_a_step(&steps, day));
    let words = current_locale();
    // As wide as what is in it: the panel would take all the width a footer asks for.
    let mut foot = Row::new()
      .align_items(Alignment::Center)
      .spacing(SpacingSize::Sm)
      .with_children(self.clear(of, give));
    if kind == PickerKind::DateTime {
      let (give, day, hour) = (give.clone(), self.date.clone(), self.time.clone());
      let done = Button::new(&words.common.done).on_click(move |_: MouseEvent| {
        let day = day.get_untracked().unwrap_or_else(Date::today);
        let hour = hour.get_untracked().unwrap_or_else(|| Time::now().without_seconds());
        give.value(format!("{day}T{}", written(hour)));
      });
      foot = foot.child(self.clock(of).mount(ctx)).child(done);
    } else {
      let write = move |day: Date| match kind {
        PickerKind::Week => week_of(day),
        _ => day.to_string(),
      };
      let today = Date::today();
      let may = today.clamp_to(least, most) == today && is_a_step(of, today);
      let (chosen, now) = (give.clone(), give.clone());
      days = days.on_choose(move |day: Date| chosen.value(write(day)));
      foot = foot.child(
        Button::new(&words.dates.labels.today)
          .variant(ButtonVariant::Ghost)
          .disabled(!may)
          .on_click(move |_: MouseEvent| now.value(write(today))),
      );
    }
    self.popup(give, days.footer(foot).mount(ctx)).into()
  }

  fn months(&self, ctx: &mut Ctx, of: &PickerFor, give: &Give) -> Element {
    let mut months = MonthPicker::optional(self.month.clone());
    if let Some(least) = of.min.as_deref().and_then(month) {
      months = months.min(least);
    }
    if let Some(most) = of.max.as_deref().and_then(month) {
      months = months.max(most);
    }
    let chosen = give.clone();
    let months = months.on_change(move |month: Option<YearMonth>| {
      if let Some(month) = month {
        chosen.value(month.to_string());
      }
    });
    let panel = Column::new()
      .spacing(SpacingSize::Sm)
      .child(months.mount(ctx))
      .with_children(self.clear(of, give));
    self.popup(give, panel).into()
  }

  fn clock(&self, of: &PickerFor) -> TimePicker<Option<Time>> {
    let of_day = |text: &Option<String>| text.as_deref().filter(|text| !text.contains('T')).and_then(time);
    let mut clock = TimePicker::optional(self.time.clone());
    if let Some(least) = of_day(&of.min) {
      clock = clock.min(least);
    }
    if let Some(most) = of_day(&of.max) {
      clock = clock.max(most);
    }
    // The page's step is in seconds; without one it takes every minute, of which each fifth is offered.
    let minutes = of.step.map_or(5.0, |step| step / 60.0).clamp(1.0, 60.0);
    clock.step(minutes)
  }

  fn hours(&self, ctx: &mut Ctx, of: &PickerFor, give: &Give) -> Element {
    let (done, chosen) = (give.clone(), self.time.clone());
    let submitted = give.clone();
    let clock = self.clock(of).inline(true).on_submit(move |time: Option<Time>| {
      if let Some(time) = time {
        submitted.value(written(time));
      }
    });
    let foot = Row::new()
      .spacing(SpacingSize::Sm)
      .with_children(self.clear(of, give))
      .child(
        Button::new(&current_locale().common.done).on_click(move |_: MouseEvent| match chosen.get_untracked() {
          Some(time) => done.value(written(time)),
          None => (done.close)(),
        }),
      );
    let close = Arc::clone(&give.close);
    let content = Column::new()
      .spacing(SpacingSize::Sm)
      .child(clock.mount(ctx))
      .child(foot);
    self.popover(content).on_dismiss(move || close()).into()
  }

  fn colors(&self, of: &PickerFor, dismiss: impl Fn() + Send + Sync + 'static) -> Element {
    let suggested = of.suggested.iter().filter_map(|color| Color::parse(color));
    let picker = ColorPicker::new(self.color.clone())
      .alpha(false)
      .bare(true)
      .swatches(suggested);
    self.popover(picker).on_dismiss(dismiss).into()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn of(kind: PickerKind, min: Option<&str>, step: Option<f64>) -> PickerFor {
    PickerFor {
      at: [0.0; 4],
      kind,
      value: String::new(),
      min: min.map(str::to_owned),
      max: None,
      step,
      suggested: Vec::new(),
      required: false,
    }
  }

  #[test]
  fn values_are_read_and_written_as_html_writes_them() {
    let day = |text: &str| text.parse::<Date>().unwrap();
    assert_eq!(week("2026-W53"), Some(day("2026-12-28")));
    assert_eq!(week("2021-W01"), Some(day("2021-01-04")));
    assert_eq!(week_of(day("2027-01-01")), "2026-W53");
    assert_eq!(month("2026-12"), YearMonth::new(2026, 12));
    assert_eq!(date(PickerKind::DateTime, "2026-12-24T13:30"), Some(day("2026-12-24")));
    for (text, back) in [("13:30", "13:30"), ("13:30:15", "13:30:15"), ("09:05:00.000", "09:05")] {
      assert_eq!(time(text).map(written).as_deref(), Some(back));
    }
  }

  #[test]
  fn a_day_the_page_does_not_take_is_not_offered() {
    let day = |text: &str| text.parse::<Date>().unwrap();
    let weekly = of(PickerKind::Date, Some("2026-12-03"), Some(7.0));
    assert!(is_a_step(&weekly, day("2026-12-24")) && !is_a_step(&weekly, day("2026-12-25")));
    let second = of(PickerKind::Week, Some("2026-W50"), Some(2.0));
    assert!(is_a_step(&second, day("2026-12-27")) && !is_a_step(&second, day("2026-12-17")));
    assert!(is_a_step(&of(PickerKind::Date, None, None), day("1960-01-01")));
  }
}
