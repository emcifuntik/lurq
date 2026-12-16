//! Issue #379 on a hidden Win32 surface: a text that fits its row exactly, its last glyph's edge in the box's last
//! pixel, drawn with and without a tooltip mounted on the row, at 150%, on both native backends: the two must be
//! the same pixels.
//! cargo run -p lurq --example tooltip_edge_capture_check --features screenshot,wgpu,dx12
#[cfg(windows)]
fn main() {
  use std::{
    num::NonZeroIsize,
    sync::{Arc, mpsc},
    time::Duration,
  };

  use lurq::{
    app::{
      App, Tree,
      component::Component,
      ctx::Ctx,
      render_engine::{CapturedFrame, RenderCaptureTarget, RenderEngine, RenderFrameCapture},
    },
    components::{Column, Row, Text, TextOverflow},
    core::ElementRef,
    layout::{
      Constraints, Size,
      render_list::RenderList,
      text_style::{FontWeight, TextStyle},
    },
    node::Element,
    ui::Tooltip,
  };
  use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
  };
  use windows::{
    Win32::{
      Foundation::{HWND, LPARAM, LRESULT, WPARAM},
      UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_POPUP,
      },
    },
    core::w,
  };

  const SIZE: u32 = 300;

  extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
  }
  struct Surface(HWND);
  impl HasWindowHandle for Surface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
      let raw = Win32WindowHandle::new(NonZeroIsize::new(self.0.0 as isize).unwrap());
      Ok(unsafe { WindowHandle::borrow_raw(raw.into()) })
    }
  }
  impl HasDisplayHandle for Surface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
      Ok(DisplayHandle::windows())
    }
  }
  impl Drop for Surface {
    fn drop(&mut self) {
      unsafe {
        let _ = DestroyWindow(self.0);
      }
    }
  }
  struct Capture {
    backend: Box<dyn RenderEngine>,
    target: RenderCaptureTarget,
  }
  impl RenderEngine for Capture {
    fn resize(&mut self, w: u32, h: u32) {
      self.backend.resize(w, h);
    }
    fn render(&mut self, list: &RenderList, window: WindowHandle<'_>, display: DisplayHandle<'_>) -> bool {
      let request = RenderFrameCapture {
        x: 0,
        y: 0,
        width: SIZE,
        height: SIZE,
        target: self.target.clone(),
        window_clip: None,
      };
      self.backend.render_with_capture(list, window, display, Some(request))
    }
  }

  thread_local! {
    static BOX: ElementRef = ElementRef::new();
  }
  #[derive(Clone, PartialEq, lurq::DevtoolsInspectable)]
  struct Props {
    tooltip: bool,
    x: u32,
    word: &'static str,
    room: bool,
  }
  struct Scene;
  impl Component for Scene {
    type Props = Props;
    fn create(_ctx: &mut Ctx) -> Self {
      Self
    }
    fn render(&self, ctx: &mut Ctx) -> Element {
      let Props { tooltip, x, word, room } = ctx.props::<Props>().clone();
      let cut = BOX.with(|held| held.clone());
      let text = Text::styled(
        word,
        TextStyle {
          font_size: 24.0,
          weight: FontWeight::SemiBold,
          ..TextStyle::default()
        },
      )
      .nowrap()
      .text_overflow(TextOverflow::Elipsis)
      .ref_element(cut.clone());
      // As an app's cut title has it: no wider than the row that gives way.
      let text = if room {
        text.max_width(lurq::node::dimension::Dimension::Pct(100.0))
      } else {
        text
      };
      let row = Row::new()
        .flex_shrink(1.0)
        .min_width(0.0)
        .overflow_visible()
        .background("#ffffff")
        .child(text);
      let row: Element = if tooltip {
        Tooltip::new("said").when_cut(&cut).mount(ctx, row)
      } else {
        row.into()
      };
      Column::new()
        .size(SIZE as f32, SIZE as f32)
        .background("#ffffff")
        .padding_left(x as f32 / 10.0)
        .padding_top(20.0)
        .child(Row::new().child(row))
        .into()
    }
  }

  let surface = Surface(unsafe {
    let class_name = w!("lurq_tooltip_edge_capture_check");
    assert_ne!(
      RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        lpszClassName: class_name,
        ..Default::default()
      }),
      0
    );
    CreateWindowExW(
      WINDOW_EX_STYLE::default(),
      class_name,
      w!("Tooltip edge capture check"),
      WS_POPUP,
      0,
      0,
      SIZE as i32,
      SIZE as i32,
      None,
      None,
      None,
      None,
    )
    .unwrap()
  });

  let capture = |backend: &'static str, tooltip: bool, x: u32, word: &'static str, room: bool| -> CapturedFrame {
    let (sender, receiver) = mpsc::channel();
    let target = RenderCaptureTarget::Bytes(Arc::new(move |frame| {
      let _ = sender.send(frame);
    }));
    let mut tree = Tree::new();
    tree.set_render_engine_factory(move || {
      let backend: Box<dyn RenderEngine> = match backend {
        "wgpu" => Box::new(lurq::app::wgpu_render::WgpuRenderEngine::new()),
        _ => Box::new(lurq::app::dx12_render::Dx12RenderEngine::new()),
      };
      Box::new(Capture {
        backend,
        target: target.clone(),
      })
    });
    tree.resize(SIZE, SIZE);
    tree.set_layout_constraints_override(Some(Constraints::tight(Size::new(
      SIZE as f32 / 1.5,
      SIZE as f32 / 1.5,
    ))));
    tree.set_scale_factor(1.5);
    let mut app = App::new();
    tree.mount_root::<Scene>(&mut app, Props { tooltip, x, word, room });
    assert!(tree.pass(&mut app, &surface).rendered, "{backend}: no frame");
    let mut last = receiver.recv_timeout(Duration::from_secs(15)).expect("capture");
    // What the first frame sets off (the tooltip's observers, a render again) is drawn in the frames after it: the
    // last of them is what stays on the screen.
    // The pointer comes onto the text and leaves it: the tooltip's host renders again by itself, and what it holds
    // is laid out again within it.
    let bounds = BOX.with(|held| held.bounds());
    let moves = [
      (bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
      (bounds.x + bounds.width - 1.0, bounds.y + bounds.height / 2.0),
      (5.0, 5.0),
    ];
    for step in 0..6 {
      if let Some((x, y)) = moves.get(step) {
        tree.mouse_move(*x, *y);
      }
      tree.request_redraw();
      if tree.pass(&mut app, &surface).rendered {
        last = receiver.recv_timeout(Duration::from_secs(15)).expect("capture");
      }
    }
    last.expect("capture ok")
  };

  // Each word's last glyph has its ink in the last pixel column of its box at some of the places along a pixel.
  let mut differ = 0;
  let mut reached = 0;
  for (word, room) in ["Banana", "Buff", "Wavy", "Tiff"]
    .into_iter()
    .flat_map(|word| [(word, false), (word, true)])
  {
    for backend in ["wgpu", "dx12"] {
      for x in (0..10).step_by(3) {
        let (bare, held) = (
          capture(backend, false, x, word, room),
          capture(backend, true, x, word, room),
        );
        let bounds = BOX.with(|held| held.bounds());
        let end = (bounds.x + bounds.width) * 1.5;
        let inked = (0..bare.width)
          .rev()
          .find(|column| (0..bare.height).any(|row| bare.rgba[((row * bare.width + column) * 4) as usize] < 0xf8))
          .unwrap_or(0);
        if inked as f32 + 1.0 >= end.floor() {
          reached += 1;
        }
        let diffs: Vec<(u32, u32)> = bare
          .rgba
          .chunks_exact(4)
          .zip(held.rgba.chunks_exact(4))
          .enumerate()
          .filter(|(_, (a, b))| a[..3] != b[..3])
          .map(|(i, _)| (i as u32 % bare.width, i as u32 / bare.width))
          .collect();
        if !diffs.is_empty() {
          differ += 1;
          let columns: std::collections::BTreeSet<u32> = diffs.iter().map(|(x, _)| *x).collect();
          println!(
            "{word} (room {room}) {backend} at x {}: {} pixels differ, in columns {columns:?}",
            x as f32 / 10.0,
            diffs.len()
          );
          for (name, frame) in [("bare", &bare), ("held", &held)] {
            let png = image::RgbaImage::from_raw(frame.width, frame.height, frame.rgba.clone()).unwrap();
            png
              .save(format!("target/tooltip-edge-{word}-{backend}-{x}-{name}.png"))
              .unwrap();
          }
        }
      }
    }
  }
  println!("{reached} captures with ink in the box's last pixel column");
  assert!(reached > 0, "no capture puts ink in the box's last pixel column");
  assert_eq!(differ, 0, "a mounted tooltip changes what its element draws");
  println!("tooltip edge capture check passed");
}

#[cfg(not(windows))]
fn main() {
  eprintln!("This capture harness uses a Win32 surface.");
}
