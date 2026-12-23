use std::{
  sync::{Arc, Mutex},
  time::{Duration, Instant},
};

use lurq::{
  app::{
    component::{Component, DevtoolsInspectable, IntoComponent},
    ctx::Ctx,
    events::{DragEvent, KeyboardEvent, MouseButton, MouseButtonMask, MouseEvent, ScrollEvent},
  },
  components::{self, Row},
  core::ElementRef,
  node::{CursorIcon, Element, dimension::Dimension},
  raw_window_handle::RawWindowHandle,
};
use lurq_browser_engine::{Button, FrameSink, Input, Key, Modifiers, Mouse};

use crate::WebPage;

const DOUBLE: (Duration, i32) = (Duration::from_millis(500), 4);
/// A wheel's notch in lurq and in Windows.
const NOTCH: (f32, f32) = (40.0, 120.0);
/// Chromium scrolls 100 pixels per 120.
const TRAVEL: f32 = 1.2;

#[derive(Clone, PartialEq)]
pub struct WebView {
  page: WebPage,
  captures_keys: bool,
}

impl WebView {
  pub fn new(page: &WebPage) -> Self {
    Self {
      page: page.clone(),
      captures_keys: true,
    }
  }

  /// Whether the focused page takes every key of the window, the app's shortcuts too. It does unless told.
  pub fn captures_keys(mut self, captures: bool) -> Self {
    self.captures_keys = captures;
    self
  }
}

impl DevtoolsInspectable for WebView {}

impl IntoComponent for WebView {
  type Component = WebViewHost;

  fn into_props(self) -> Self {
    self
  }
}

pub struct WebViewHost {
  area: ElementRef,
  hand: Arc<Mutex<Hand>>,
}

#[derive(Default)]
struct Hand {
  scale: f64,
  held: Option<Button>,
  at: Option<(i32, i32)>,
  pressed: Option<(Instant, (i32, i32), Button)>,
}

impl Component for WebViewHost {
  type Props = WebView;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      area: ctx.element_ref(),
      hand: Arc::default(),
    }
  }

  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let WebView { page, captures_keys } = ctx.props::<WebView>().clone();
    let to = To {
      page: page.clone(),
      area: self.area.clone(),
      hand: Arc::clone(&self.hand),
    };
    let (watched, window) = (page.clone(), ctx.window());
    self.area.observe_rect(move |rect| {
      if let Some(RawWindowHandle::Win32(handle)) = window.raw_window_handle() {
        *watched.0.sink.shown_in.lock().unwrap() = Some((handle.hwnd.get(), rect.width, rect.height));
        watched.0.page.look();
      }
    });
    let on = || to.clone();
    let (down, up, moved, leave, wheel, drag, end, key_down, key_up) =
      (on(), on(), on(), on(), on(), on(), on(), on(), on());
    Row::new()
      .child(ctx.mount::<Pixels>(WebView::new(&page)))
      .ref_element(self.area.clone())
      .width(Dimension::Pct(100.0))
      .height(Dimension::Pct(100.0))
      .cursor(page.0.said.cursor.get())
      .focusable(true)
      .captures_keys(captures_keys && self.area.focus_signal().get())
      .start_drag_buttons(MouseButtonMask::ANY)
      .on_mouse_down(move |event: MouseEvent| down.press(&event))
      .on_mouse_up(move |event: MouseEvent| up.release((event.x, event.y), modifiers_of(&event)))
      .on_mouse_move(move |event: MouseEvent| moved.moved((event.x, event.y), modifiers_of(&event)))
      .on_mouse_leave(move || leave.leave())
      .on_wheel(move |event: ScrollEvent| wheel.wheel(&event))
      // A drag keeps the pointer past the element's edges.
      .on_drag_move(move |event: DragEvent| drag.moved((event.x, event.y), Modifiers::default()))
      .on_drag_end(move |event: DragEvent| end.release((event.x, event.y), Modifiers::default()))
      .on_key_down(move |event: KeyboardEvent| key_down.key(&event, true))
      .on_key_up(move |event: KeyboardEvent| key_up.key(&event, false))
  }
}

/// Apart from the input, for a new size of the page is a new picture.
struct Pixels;

impl Component for Pixels {
  type Props = WebView;

  fn create(_ctx: &mut Ctx) -> Self {
    Self
  }

  #[allow(
    deprecated,
    reason = "`ui::Picture` is for pictures that load, and has a look of the theme's"
  )]
  fn render(&self, ctx: &mut Ctx) -> impl Into<Element> {
    let full = Dimension::Pct(100.0);
    match ctx.props::<WebView>().page.0.sink.picture.get() {
      Some(picture) => Element::from(components::Image::new(picture).width(full).height(full)),
      None => Row::new().width(full).height(full).into(),
    }
  }
}

#[derive(Clone)]
struct To {
  page: WebPage,
  area: ElementRef,
  hand: Arc<Mutex<Hand>>,
}

fn modifiers_of(event: &MouseEvent) -> Modifiers {
  Modifiers {
    shift: event.shift,
    ctrl: event.ctrl,
    alt: event.alt,
    meta: event.meta,
  }
}

impl To {
  fn point(&self, (x, y): (f32, f32)) -> (i32, i32) {
    let scale = self.page.0.sink.scale() as f32;
    (
      ((x - self.area.x()) * scale).floor() as i32,
      ((y - self.area.y()) * scale).floor() as i32,
    )
  }

  fn send(&self, (x, y): (i32, i32), held: Option<Button>, modifiers: Modifiers, what: Mouse) {
    self.page.0.page.input(Input::Mouse {
      x,
      y,
      held,
      modifiers,
      what,
    });
  }

  fn press(&self, event: &MouseEvent) {
    let button = match event.button {
      MouseButton::Left => Button::Left,
      MouseButton::Right => Button::Right,
      MouseButton::Middle => Button::Middle,
      _ => return,
    };
    let at = self.point((event.x, event.y));
    let mut hand = self.hand.lock().unwrap();
    let near = |a: i32, b: i32| (a - b).abs() <= DOUBLE.1;
    let double = hand.pressed.is_some_and(|(when, place, before)| {
      before == button && when.elapsed() <= DOUBLE.0 && near(place.0, at.0) && near(place.1, at.1)
    });
    hand.pressed = (!double).then(|| (Instant::now(), at, button));
    hand.held = Some(button);
    hand.at = Some(at);
    self.send(at, Some(button), modifiers_of(event), Mouse::Down { button, double });
  }

  /// Called by the element, by the drag's end, or by both.
  fn release(&self, point: (f32, f32), modifiers: Modifiers) {
    let at = self.point(point);
    let mut hand = self.hand.lock().unwrap();
    if let Some(button) = hand.held.take() {
      hand.at = Some(at);
      self.send(at, None, modifiers, Mouse::Up { button });
    }
  }

  fn moved(&self, point: (f32, f32), modifiers: Modifiers) {
    let at = self.point(point);
    let mut hand = self.hand.lock().unwrap();
    // A window taken to a monitor of another scale keeps its logical size, so its rect tells nothing.
    let scale = self.page.0.sink.scale();
    if hand.scale != scale {
      hand.scale = scale;
      self.page.0.page.look();
    }
    if hand.at.replace(at) != Some(at) {
      self.send(at, hand.held, modifiers, Mouse::Move);
    }
  }

  fn leave(&self) {
    let mut hand = self.hand.lock().unwrap();
    if hand.held.is_none() && hand.at.take().is_some() {
      self.send((0, 0), None, Modifiers::default(), Mouse::Leave);
    }
  }

  fn wheel(&self, event: &ScrollEvent) {
    event.prevent_default();
    let by = if event.notched { NOTCH.1 / NOTCH.0 } else { TRAVEL };
    let (x, y) = ((event.delta_x * by).round() as i32, (event.delta_y * by).round() as i32);
    if (x, y) != (0, 0) {
      let modifiers = Modifiers {
        shift: event.shift,
        ctrl: event.ctrl,
        alt: event.alt,
        meta: event.meta,
      };
      // lurq's horizontal wheel has the opposite sign.
      self.send(
        self.point((event.x, event.y)),
        None,
        modifiers,
        Mouse::Wheel { x: -x, y },
      );
    }
  }

  fn key(&self, event: &KeyboardEvent, down: bool) {
    event.prevent_default();
    self.page.0.page.input(Input::Key(Key {
      key: event.key.clone(),
      code: event.code.clone(),
      down,
      modifiers: Modifiers {
        shift: event.shift,
        ctrl: event.ctrl,
        alt: event.alt,
        meta: event.meta,
      },
    }));
  }
}

pub fn cursor(number: u32) -> CursorIcon {
  match number {
    0 => CursorIcon::None,
    32513 => CursorIcon::Text,
    32514 => CursorIcon::Wait,
    32515 => CursorIcon::Crosshair,
    32642 => CursorIcon::NwseResize,
    32643 => CursorIcon::NeswResize,
    32644 => CursorIcon::EwResize,
    32645 => CursorIcon::NsResize,
    32646 => CursorIcon::Move,
    32648 => CursorIcon::NotAllowed,
    32649 => CursorIcon::Pointer,
    32650 => CursorIcon::Progress,
    32651 => CursorIcon::Help,
    _ => CursorIcon::Default,
  }
}
