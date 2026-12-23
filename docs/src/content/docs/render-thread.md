---
title: The Render Thread
description: On Windows and macOS lurq draws the app's windows on a thread of its own, lurq-render, while the UI thread goes on to the next input. What runs where, when a frame starts, and what an app's own GPU code and render engine need.
---

# The Render Thread

On Windows and macOS lurq draws the app's windows on a thread of its own, `lurq-render`. A window's tree lays its
frame out on the UI thread, as before, and hands what it is to draw over; the render thread encodes it, submits it to the GPU
and presents it, while the UI thread goes on to the next input. An app does nothing to have it: `WinitWindow`
turns it on.

| | Where it runs |
| --- | --- |
| Components, `render`, handlers, signals, timers, futures, layout, text shaping, the render list | The UI thread. |
| Encoding, submitting and presenting a frame; the glyph atlas's and images' uploads | The render thread. |
| A [`WgpuFrameExtension`](../gpu-viewport/): `initialize`, `prepare`, `error`, `device_lost`, `shutdown` | The render thread. |
| [Canvas 2D](../canvas/) drawing, `snapshot()` polling | The UI thread draws; the render thread reads what was drawn as it draws the frame. |
| The render engine factory | The UI thread: the engine is made there and moved to the render thread. |

## Where It Is On

| | Draws on |
| --- | --- |
| Windows, `WinitWindow` | The render thread, with `wgpu` (Direct3D 12 or Vulkan) and with lurq's `dx12` renderer. |
| macOS, `WinitWindow` | The render thread, with `wgpu` (Metal). |
| Windows and macOS, `WinitWindow::with_render_thread(false)` or `LURQ_RENDER_THREAD=0` | The UI thread. |
| iOS | The UI thread. |
| A browser | The UI thread: a page has one thread ([Web](../web/)). |
| A tree driven by the app or its tests (`Tree::pass`, `pass_headless`) | The UI thread, unless the tree is told otherwise. |

`WinitWindow` turns it on for its windows on Windows and macOS when it starts. An app keeps them on the UI thread with
`WinitWindow::with_render_thread(false)`, for a render engine or a frame extension of its own that must stay there.
The environment variable `LURQ_RENDER_THREAD=0` does the same for a build that did not: it is the switch to compare
the two, or to go back if something draws wrong.

```rust
WinitWindow::new(app, tree)
  .with_render_thread(false)
  .run();
```

`Tree::set_render_thread(on)` turns it on or off for a tree and the windows it opens, for a tree driven without
`WinitWindow`. Told after the tree's engine was made, the tree makes the engine again with its
[factory](../app-runtime/#render-engine-factory).

There is one render thread for the whole app, not one for each window. lurq's `wgpu` engines share their device
with the engines made on the same thread, and the app's frame extensions, its viewports' views and a video's
textures are of that device. Flutter's raster thread and Chromium's compositor thread are one for all windows too.

## How A Frame Goes

1. Something asks for a frame: an input, a signal, an animation's next step. The UI thread dispatches the input
   and runs the handlers, as it always did.
2. The shell starts a pass only when the window's render thread can take the frame at once (see below). The pass
   rebuilds what changed, lays it out and builds the render list.
3. The tree hands the engine a copy of the render list and returns: the pass is over, and the UI thread takes the
   next input. The glyph atlas in the copy is a snapshot that shares its pixels.
4. The render thread encodes the frame, submits it and presents it.
5. Once the frame is presented, the window waits until its display can take the next one: it took the frame
   before. Then the window is ready, and the shell is woken if it put a frame off.

**A frame starts when it can be shown at once.** A frame built while the one before still waits for the display
would wait for it too, and show inputs a refresh old. So while the render thread draws a window's frame, or waits
for its display, the shell starts no pass for that window and asks for no redraw. The inputs that come meanwhile
are dispatched as usual, and go into the next frame, which starts the moment the window is ready. Several inputs
that come within one refresh are drawn in one frame.

What says that the display can take a frame:

- **On Windows**, the swapchain's frame latency object, the one a frame waited on in its acquire on the UI thread.
  The render thread waits on it, and the acquire of the next frame does not wait again.
- **On macOS**, the refreshes of the display the window is on, which a `CADisplayLink` of its view tells the main
  thread of: the first one after the present. Before macOS 14 a view has no such link, and a window is ready as
  soon as its frame is presented.

What is not put off:

- **The first frame of a new size.** During a live resize the system stretches the last frame until one of the new
  size is presented, so the pass after a resize hands its frame over and waits until it is drawn, for at most
  250 ms. A window's first frame waits up to 2 s before the window is shown: it makes the device, the swapchain and
  the pipelines. On macOS the UI thread presents the frame it waited for itself, in the Core Animation transaction
  that gives the window its new size, so the two reach the display together and the window is not seen stretched. It
  is so with the render thread off as well.
- **An input an [MCP](../mcp/) call holds down** (a press, a move while pressed): each call has a pass of its
  own, as a test that drives the window expects.

**One frame of a window at a time.** A pass that hands a frame over while the one before is still being drawn
waits for it, for at most 250 ms. The shell's pacing keeps that from happening in a running app; a tree driven by
its tests may meet it.

**Several windows.** The render thread draws the windows' frames in the order they come, and each window is ready
when its own display takes its frame, a window on a 144 Hz display beside one on 60 Hz too. On Windows the render
thread waits for the displays, only when it has nothing else to do and for all of them at once. Work that comes
meanwhile (another window's frame, a resize) cuts the wait short: it is done at once, and the windows wait for
their displays again after it. The wait sleeps in the system and takes no CPU, and it holds up only the render
thread: the UI thread goes on with input and layout. A window that cannot be seen is waited on for at most 50 ms,
on macOS too.

## Canvases

The app draws a [canvas](../canvas/) on the UI thread, and the engine reads what was drawn as it draws the frame.
A tree that has canvases therefore waits, at the start of each pass, until its frame before was drawn (for at
most 250 ms) before it draws them again. A window with a canvas that changes every frame gains less from the
render thread than one without.

## Your Own GPU Code

A [`WgpuFrameExtension`](../gpu-viewport/#threads) is called on the render thread, inside the frame. So:

- **It is `Send`.** What it shares with the UI goes through what can cross threads: a `Signal`, an `Arc` of a
  `Mutex` or of atomics, a channel. A `Signal` set by the extension is set from another thread, and wakes the
  window as one set from any thread does ([Futures And Timers](../futures-timers/)).
- **Its `prepare` is not in the UI thread's pass.** What it does there no longer delays the next input, but it
  still delays the frame's present.
- **It runs in the order of the frames**, after the pass whose frame it is. A handler that changed what the
  extension reads may run while the extension prepares the frame before, so read shared state once per `prepare`.

A device that is lost is found and told to the extensions on the render thread; the engines in their place are
made on the UI thread by the factory and moved there ([A Lost Device](../gpu-viewport/#a-lost-device)).

## Your Own Render Engine

An app's own `RenderEngine` draws on the UI thread, as before, unless it moves itself to the render thread. An
engine that can be moved is `Send`, and says so with `take_send`: it returns itself, leaving an engine that is
never used in its place.

```rust
impl RenderEngine for MyEngine {
  fn take_send(&mut self) -> Option<Box<dyn RenderEngine + Send>> {
    Some(Box::new(std::mem::replace(self, MyEngine::new())))
  }
  // ...
}
```

On macOS an engine on the render thread cannot make its surface of the window's view: AppKit lets a view be asked
for its layer on the main thread alone. lurq makes the view's `CAMetalLayer` there and gives it to the engine before
each frame, with `set_window_layer(&WindowLayer)` (with the `wgpu` feature); `WindowLayer::as_ptr()` is the layer, for
`wgpu::SurfaceTargetUnsafe::CoreAnimationLayer`. An engine that keeps the layer keeps a clone of the `WindowLayer`,
and lets it go in `release_window_surface`.

A frame of a new size is shown with the window's new size on macOS only where the main thread presents it, with the
layer's `presentsWithTransaction` set. Before such a frame lurq calls `leave_present()`: the engine renders and
submits it, and gives its present to `take_present()` as a closure, which the main thread runs. An engine that does
neither presents every frame itself, as on Windows, and a window it draws is seen stretched while it is resized.

Three methods let a moved engine start frames when its display can take them, as lurq's engines do; all have
defaults that do nothing. On macOS lurq listens to the display itself, and an engine does nothing for it.

- `frame_slot_waitable()` (Windows) gives the render thread the swapchain's frame latency waitable object, which
  it waits on with the other windows' after the frame is presented. `frame_slot_taken()` tells the engine the
  object was signalled: the next frame's acquire skips its own wait. A DXGI swapchain's frame latency object counts
  what it signals, so a second wait would last a refresh more. An engine with no object (`None`, the default) is
  ready as soon as its frame is presented.
- `ready_for_frame()` is asked by the shell before a pass. A moved engine's is answered by lurq; an engine that
  draws on the UI thread is always ready.

## When Something Goes Wrong

- **A frame the render thread could not draw** (the surface was out of date, the device was lost) is asked for
  again: the tree's next pass draws it anew. On macOS that pass waits for the display as any other does, or for
  50 ms, so a minimized window whose state keeps changing does not keep a core busy.
- **A wait that takes too long gives up**: 250 ms for a frame, 2 s for taking the window's surface away or letting
  an engine go. A hung device, or a DXGI call that waits for the window's own thread, does not hang the window.
- **A panic on the render thread** is a fault of lurq's. Every window's next call to its engine panics on the UI
  thread with the same message, a window's opened after it too.
- **A window closed** lets its engine go of its surface first: a frame the render thread still draws is not
  presented to a window that is no more.

## Profiling

A [profiling session](../profiling/) sees both threads. A pass whose frame the render thread draws keeps its
sample until the frame is presented, and the sample then has:

- the pass's own spans, on the UI thread (`spans`);
- the frame's spans on the render thread (`render_spans`, JSON `"render_spans"`): `render_acquire`,
  `render_encode`, `render_submit`, `render_present` and what is under them;
- the frame's render profile and its present: `present.presented_ms` is when the render thread's present
  returned.

An input's `input_to_present` runs to the present of the first frame whose pass began after the input was
dispatched. An input that came while the render thread drew a frame is presented by the next one, not by that
one. The Firefox Profiler export and the DevTools timeline do not show `render_spans` yet.

To compare the two threads on one build, run it twice, once with `LURQ_RENDER_THREAD=0`, and compare
`input_to_present`, `missed_vsyncs` and the pass times. Two cautions:

- `input_to_present` starts when the shell received the input. On the UI thread an input that came while the
  thread waited for the display waited in the system's queue first, which is not counted, so the UI thread's
  figure reads lower than what a person sees.
- With the render thread, inputs are drawn in fewer frames. Count missed vsyncs per second, not per frame.

## What It Gains

Measured in Orchester, an app built with lurq, scrolling a long chat and typing into a message:

- **The UI thread's pass is shorter**: encoding, submitting and presenting are no longer in it, nor is the wait
  for the display. Typing took 1.6 ms a pass at the median where it took 2.6 ms, on a 160 Hz display.
- **Input reaches the screen no later, and often sooner.** Measured to the display with PresentMon, on a 144 Hz
  display with an integrated GPU: scrolling 4 ms sooner at the median and 2.5 ms at p95; typing the same at the
  median and 3 ms sooner at p95. In a window large enough to keep the GPU busy, 10 to 12 ms sooner at the median.

On a Mac (an M4, a 120 Hz display), measured to the time Metal says a frame was shown, with
`crates/lurq/examples/input_to_display_probe.rs`: scrolling a long list reaches the screen 7 ms sooner at the median
and at p95 (28.5 ms where it took 36, and 32.3 where it took 39.7), typing at the same time as before. The UI thread
no longer waits about 7 ms in each frame for something to draw to, so two windows that draw all the time each keep
the display's 120 frames a second, where the first had 35 to 53.
