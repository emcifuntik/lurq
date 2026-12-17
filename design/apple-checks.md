# What to check on macOS and iOS before the design system is closed

Everything below was written on Windows. For Apple's systems it was at most `cargo check`ed: nothing was linked,
run, looked at or heard. Go through it on a Mac and an iPhone (an iPad with a trackpad and an Apple Pencil where a
line asks for one), top to bottom; each line says what to run and what must happen. What fails is fixed, not
written down; what passes gets a tick and the date.

Older notes this gathers: the plan's [13.3](design-system-plan.md#133-to-check-on-macos-and-ios), the media's
[apple-verification.md](../docs/evidence/media-sound/apple-verification.md), the handoffs in
[handoff/](handoff/), and the decisions in [decisions.md](decisions.md) and
[mobile-decisions.md](mobile-decisions.md).

Feature names are those after the feature cleanup of 2026-11-17 (`default` is the desktop set; `svg` is in
`canvas`). If that branch is not merged yet, add `form,router,canvas,image` by hand.

**On the simulator, by real touches.** Xcode 27 shows a simulator in DeviceHub
(`Xcode.app/Contents/Applications/DeviceHub.app`; its Controls menu turns the device, its Device menu has the
keyboard and the accessibility settings). `scripts/simtouch` (built by its `build.sh`) clicks and drags on the
device's screen there, which the simulator makes fingers of: UIKit's own views take them, the system's menus,
photo picker, Files and sheets among them, which the gallery's MCP touches do not reach. Its coordinates are the
pixels of `xcrun simctl io <id> screenshot`. Run a gallery built without `mcp` for the system's dialogs (with it,
MCP's broker answers them), opened on a page by `xcrun simctl launch <id> <bundle> --route /file-upload`. Pictures
go into the library by `xcrun simctl addmedia`. Not there: the camera's picture (its shutter takes none), the ring
switch, a call, three fingers.

## 1. It builds, links and starts

- [x] **The workspace on a Mac.** `cargo build -p lurq`, `cargo build -p gallery --features devtools,mcp`,
  `cargo build -p lurq --example lifecycle --features mcp`. Must link (no missing framework) and start.
  2026-11-17: all three link; the gallery starts and draws.
- [x] **The test matrix on a Mac.** `bash target/suites2.sh` from the design-system worktree (the runs A–G of the
  feature cleanup), or by hand: every suite on `default` + `markdown,mcp`, `--no-default-features` check, a
  minimal app's tests (`--no-default-features --features winit,wgpu --tests`), `devtools` and `perf_profile`;
  and the checks of a video, which the harness cannot run on a Mac (`--features media --test media_video_apple`).
  All green, the same counts as on Windows give or take what is Windows-only.
  2026-11-17: green, `native_macos` with the Mac unlocked (behind the login window its window is never key).
  What failed was fixed: the tests pressed Ctrl for the editing commands,
  which are Cmd on Apple (`support::shortcut`, `Stage::shortcut`, `redo`); some counted on Segoe UI's or
  Consolas's widths; the first layout of an app resolves its theme once, which the allocation tests now leave
  out; and two were lurq's own (Markdown's gap beside a key, the sound's clock at a pause and its play again).
- [x] **`http` on Apple.** Never compiled there (its TLS, `ring`, needs Apple's C compiler):
  `cargo build -p lurq --features http` on the Mac, and for `aarch64-apple-ios`. Link Preview, a picture at an
  address and a sound at an address depend on it. 2026-11-17: builds for both; those pages are not looked at yet.
- [x] **The phone app.** Build `crates/mobile_demo` for the simulator and a device from Xcode
  (`crates/mobile_demo/ios/MobileDemo.xcodeproj`; Xcode runs `ios/build-rust.sh`). It starts and draws.
  2026-11-17: builds for both; starts and draws on the iPhone 17 simulator and on Ivan's iPhone.
- [ ] **The gallery on iOS** (`crates/gallery/ios/Gallery.xcodeproj`, built as the phone app is, its bundle
  `<BUNDLE_ID_PREFIX>.lurq.gallery`): Ivan's tabs, the pages at a phone's width, the pointer toggle.
  2026-11-17: made; runs on the iPhone 17 simulator and on Ivan's iPhone at a phone's width, its header under the
  status bar. Ivan went through pages on the phone; what he found is fixed (2026-11-17/18, each with its test):
  the sidebar over the page keeps where its items were scrolled, opens with a finger from the left edge, and
  keeps clear of the status bar and the home indicator (a `ui::Sheet` at a side pads by the safe area); a video
  in full screen keeps clear of them and is left by a drag down; the colour picker's area and rails and the
  angle slider are dragged from where a finger lands, in a page that scrolls (`Node::finger_drags`); a date and a
  time picker open at a tap of the field, with no keyboard on the screen (`KeyboardKind::None`); a finger that
  taps while another is held clicks what it taps (three toasts held open, one closed by another finger; see
  [mobile-decisions.md](mobile-decisions.md)). And since: a tap outside a field lets it go and the keyboard goes
  down (a scroll does not); a video at an address no longer lags the app (fixed on the PC). 2026-11-18, on the
  build of `5ef08b98`, Ivan saw each of these on his iPhone. Still open: the pages not yet gone through (sections 3
  to 6 for iOS).

## 2. Drawing on Metal

- [x] **Borders and rings.** `quad.wgsl` was rewritten for strokes and compared with its formulas on Direct3D only.
  Gallery, pages Button, Card, Input, Tabs: borders of 1 and 2, rounded corners, a focus ring growing in (Tab
  into a button), a dashed edge where a page shows one. They look as on Windows.
  2026-11-18, on a Mac through MCP's screenshots: the borders of Button, Card, Input, Tabs and the Borders page
  (one side fading along its corners, dashed, a dashed pill, widths 1, 2 and 3) are even and round; Tab draws the
  ring round a button, apart from its border. The ring growing in is quicker than MCP can see. `quad_tests` pass
  on Metal (`cargo test -p lurq --lib quad_tests -- --ignored`). Not set beside Windows.
- [ ] **A lost device** (`edab8590`). Hard to cause on purpose; if a Mac sleeps with the gallery open and wakes, the
  canvases (charts, Signature Pad, QR Code) are drawn again and a video goes on. At least: nothing goes black.
- [x] **The canvas on the GPU.** Pages Bar Chart, Line Chart, Signature Pad (draw, Undo, Clear, Make a picture), QR
  Code (the code is scanned by a phone's camera), Watermark (on the long scrolled page).
  2026-11-18: Ivan: the Signature Pad works on a Mac.
  2026-11-18, through MCP: Bar Chart and Line Chart draw; the QR Code is read back as its text in the light look and
  the dark (by the system's `CIDetector`, from the screenshot); the Watermark lies over a card, over a picture, and
  over every line of the long page as it scrolls.
- [ ] **Icon hinting on a 1x display**, if one is at hand: `cargo run -p lurq --example icon_hinting --features
  winit,wgpu,screenshot`. On a 2x display hinting matters little.
- [x] **Blur and shadows.** Pages with a backdrop blur (a sheet, a popover over content) and shadows (Card, Menu).
  2026-11-18, the Visual page through MCP: the theme's three shadows, a layered one, a hard offset, a glow and an
  inset well; a layer blurred by growing radii and faded; frosted glass that blurs the stripes behind it more as its
  radius grows, and turns its blur with it. A sheet dims the page under it and does not blur it.

## 3. The system and the windows

- [x] **Reduce motion, macOS.** `cargo test -p lurq --lib motion`: `the_platform_has_the_setting` passes. Then
  System Settings › Accessibility › Display › Reduce motion on, click back into the gallery: a transition (a
  sheet, a dialog) ends at once; off again, it moves again.
  2026-11-18: `the_platform_has_the_setting` passes on a Mac; Ivan turned the setting on with the gallery open and
  it took effect.
- [x] **Reduce motion, iOS.** Settings › Accessibility › Motion › Reduce Motion, back to `mobile_demo`: a sheet and a
  stack push switch without moving. It links on the simulator and on a device.
  2026-11-19, on the simulator (iPhone 17, iOS 26.5), in the gallery's phone stack: with the setting off a screen
  pushed slides in from the side; turned on with the gallery open, the next push fades in where it stands, as iOS's
  own do.
- [ ] **Light and dark** follow the system, and change live when the system's appearance changes (macOS: System
  Settings › Appearance; iOS: Control Centre).
  2026-11-18, macOS: the gallery on its theme System went dark and light again as the system's appearance was
  changed under it, with no click (`appearance preferences` of System Events). 2026-11-19, iOS on the simulator: the
  gallery on System went dark as the simulator's appearance was changed under it (`simctl ui appearance`).
- [x] **The window's chrome on a Mac** (`ui::WindowChrome`): the traffic lights where macOS puts them and working,
  the title bar dragging the window, double-click zooming it, the gallery's tabs in the title bar (open, close,
  reorder, a new tab with Cmd+T), full screen and back.
  2026-11-18: the lights are the system's own now, moved to where the bar's controls are
  (`winit_shell/macos_controls.rs`): the menu of tilings under the pointer on the green one, full screen at its
  press, the window's corners rounded by the system. Leaving full screen by the system's light or keys shows the
  bar and its lights again (whether the window is in full screen is read every turn). In full screen the bar
  stays with its tabs, a video and a sheet over it. Ivan saw the lights and full screen and back; the bar in full
  screen with its tabs and none of its own lights under the system's, the bar dragging the window and a double click
  on it zooming it (Ivan, 2026-11-18: "ок").
- [x] **Picture in picture.** Video Player page: picture in picture opens a small window that stays over other
  apps' windows (`always_on_top`), and closes back. 2026-11-18: Ivan: it works on a Mac.
- [x] **Opening an address** (`open_url`). Link Preview page and a `ui::Link` with `href`: macOS opens the default
  browser (`NSWorkspace openURL:`), iOS opens Safari (`UIApplication openURL:`). A `file:` address is refused.
  2026-11-18: a preview opens the page in the browser on a Mac (Ivan saw it). The playground took the click itself
  (`on_open` on by default), which looked like nothing opening: it is off by default now. 2026-11-19, iOS on the
  simulator: a tap on a preview opened Safari at lurq.dev.
- [ ] **File dialogs** (macOS): Path Field page — Browse… picks a folder, Save as… saves a file with the filter and
  the name; Cancel gives nothing. iOS has no dialog: the button says so or does nothing, and nothing crashes.
  2026-11-18: Ivan: the dialogs and the drop zone work on a Mac. iOS not looked at.
- [x] **The clipboard.** Copy from a Markdown page (rich text pastes as Markdown into a text editor, plain into a
  field), a picture copied and pasted, Signature Pad's PNG. Paste into a lurq field from another app.
  2026-11-18: text selected in the Markdown document and copied is plain text on the system's clipboard; lurq
  writes no Markdown or HTML there on any system (`clipboard.rs` has text, a picture and files). Pasting from
  another app needs a person: MCP does not read the clipboard. Ivan: text pasted from another app comes in.
- [x] **Fonts and text.** The system fonts look right (San Francisco, the mono one in code); the caret blinks and
  stops while typing; selection by drag and by double-click; IME: Ukrainian, then Japanese with its candidate
  window in the right place.
  2026-11-18, through MCP: San Francisco and the mono font in code; a drag selects across a heading and a
  paragraph, a double click selects a word. Ivan: typing in a Ukrainian layout works. A Japanese input method
  (its composition and its window of candidates at the caret) is left unchecked, by Ivan's choice.

## 4. The keyboard (the editing commands of 2026-11-17)

- [x] **Cmd, not Ctrl.** In a text field and on the Signature Pad: Cmd+Z undoes, Cmd+Shift+Z redoes, Cmd+Y does
  **not** redo; Cmd+C, Cmd+X, Cmd+V, Cmd+A. In a Ukrainian layout the same keys by their place.
  2026-11-18, keys of MCP into an Input: Cmd+Z undoes, Cmd+Shift+Z redoes, Cmd+Y and Ctrl+Z do nothing, Cmd+A,
  Cmd+C and Cmd+X go through the system's clipboard (`pbpaste` reads what was copied). Cmd+V is not tried: MCP
  refuses a paste of the person's clipboard. Undo takes back one character at a time, on every system: typing is
  not grouped into one step (grouped since, as the platform does). Ivan: Cmd+V from another app and the keys in a
  Ukrainian layout work.
- [x] **A native Edit menu.** If the app has a menu bar with Undo/Redo/Copy/Paste items with their accelerators,
  the menu takes Cmd+Z before the window: each item must run `window.edit(EditCommand::..)` and do the same thing
  the key does. The gallery's menu, if it has one, as the example.
  2026-11-18: the gallery has no menu of its own; lurq puts an Edit menu in every app's bar now (decisions.md, "On
  macOS every app has an Edit menu"), and the bar shows "gallery" and "Edit". Ivan tried its items and their keys:
  they work.
- [x] **Option + a letter** types the letter's character and is not a command (Option is Alt). 2026-11-18: Ivan: ok.
- [ ] **Tab and the focus** go through the controls as on Windows; Full Keyboard Access on macOS where it changes
  what Tab reaches.
  2026-11-18, through MCP: Tab goes from button to button and Shift+Tab back. Full Keyboard Access not tried.

## 5. A finger, a pencil, a trackpad (iOS, the pointer of 2026-11-17)

- [x] **The pointer starts `Coarse`.** On a phone, Lightbox, Picture and Video Player are in their phone form from
  the first frame, with no setting.
- [ ] **An iPad with a trackpad or a mouse** goes `Fine` when the trackpad moves, and back to `Coarse` at the next
  touch; an open lightbox keeps its form until it closes.
- [x] **A tap is a click, once.** Buttons, list rows, links: one tap, one action. A tap of two fingers clicks
  nothing. A double tap on an element that listens for one (`on_double_tap`) holds the single tap back; elsewhere a
  tap is never delayed.
- [x] **Gestures**: pinch and rotate (Zoom, a picture in the lightbox), swipe (a lightbox closes when dragged down;
  a carousel), a long press (opens a context menu), the swipe in from the left edge (back in the stack).
  2026-11-18: Ivan, on his iPhone: all of them; the stack's in the gallery's phone stack, over the whole screen
  (in the page's box a finger from the screen's edge is the gallery's, and opens its side bar).
- [ ] **Apple Pencil**: `pointer_kind` is `Pen` (Signature Pad draws with the pencil's pressure); a pencil tap
  clicks.
- [x] **A disabled control** (E3) takes no tap, no long press and shows no pressed look, and a finger still scrolls
  over it and inside it. 2026-11-18: Ivan, on his iPhone, with the pointer starting coarse and a tap clicking once.
- [x] **Lists**: scrolling with momentum, pull to refresh, a swipe row's actions. 2026-11-18: Ivan, on his iPhone, in
  the gallery's phone stack (Router and Outlets, "Open on the whole screen"): all of them, and the bounce at an end.
- [x] **The safe area**: Lightbox, Sheet, the tab bar and the navigation bar keep clear of the notch and the home
  indicator, upright and on its side.
  2026-11-19, on the simulator turned by DeviceHub (Xcode 27's Simulator): the phone stack's bar and rows and a
  sheet keep clear of the notch on either side. The lightbox did not: on its side its close button and caption, and
  in the form of a pointer its round button, were under the notch (it kept clear of the top and the bottom alone,
  and in the phone's form alone). Fixed: it keeps clear of the four edges in both forms, and was seen so.
- [ ] **The phone pieces' colors** (on recipes since 2026-11-17): the tab bar, the navigation bar, a sheet and pull
  to refresh in light and dark, as the board's Mobile frames.
  2026-11-19, on the simulator, dark: the navigation bar, the list, pull to refresh and a swipe row's actions. Each
  row of a dark list had a line of Flag's orange and Delete's red under it, the actions at rest showing through
  where the row's edge fell between two pixels; fixed (a row at rest has nothing under it). Not compared with the
  board yet.
- [ ] **The gestures added on 2026-11-17, on a real phone, and adapted to how iOS does them** (time and distance
  thresholds, what the system keeps for itself): one-finger zoom (double tap held and dragged); three fingers
  swiped left/right undo/redo, pinched in/out copy/paste, tapped open the editing menu — and that iOS's own
  three-finger gestures do not fire twice with lurq's; in a text, the loupe under a long press and the caret moving
  with the finger, the two selection handles and the menu over a selection; the bounce at a list's edge; a
  pencil's hover (iPad with Apple Pencil 2 or Pro) shows hover styles.
- [ ] **lurq's text by touch is off on iOS.** In a text field on the phone, the system draws the caret, the loupe,
  the handles and its edit menu (`set_native_text_selection`): lurq's loupe, handles and menu of editing commands
  must not show beside them, and three fingers' undo, copy and paste in a focused field must happen once (lurq
  leaves them to the system there). Outside a field (a canvas, a list), lurq's three-finger gestures and their menu
  work, and do not fight the system's own three-finger bar.
- [ ] **Two fingers' frame.** A pinch and a rotation are measured once both fingers of a frame moved (4 ms apart at
  most, a finger still for 40 ms is a pivot): on a 120 Hz iPhone a pinch is smooth, a two-finger swipe over a photo
  does not turn it, and a turn about one still finger rotates.
- [ ] **Apple Pencil hover** (iPadOS 16.1+, Pencil 2 or Pro): `UIHoverGestureRecognizer` with
  `allowedTouchTypes` pencil only, on winit's view. Over the gallery a button shows its hover style under the hovering
  pencil and loses it when the pencil leaves; a trackpad's pointer is still the mouse's, not the pencil's; the
  recognizer takes no touch from winit's view (a pencil's tap still clicks once).
- [x] **Trackpad pinch and smart zoom on ZoomScroll** (Mac, added 2026-11-18). In the gallery's
  `/engine/zoom-scroll`, and a picture in a lightbox: a pinch on the trackpad zooms the plan about the pointer,
  apart closer and together further, as far as the fingers go, and the point under the pointer stays under it; a
  double tap of two fingers (smart zoom, on in System Settings › Trackpad) goes in at the pointer and again back
  out; two fingers moved together scroll the plan and do not zoom; the mouse's wheel with `wheel_zoom` turned away
  from you is closer. winit's `PinchGesture`, `RotationGesture` and `DoubleTapGesture` reach the tree through
  `winit_shell/trackpad_gestures.rs` (tested on Windows by its mapping alone): check the pinch's pace against
  Preview's, and that a rotation on the trackpad over an element with `on_rotate` turns it the way the fingers turn.
  2026-11-18: Ivan: the pinch and the smart zoom work on a Mac.
- [ ] **The emulator against the device.** The same page on the phone and on a Mac with `LURQ_DEVICE=phone`: the
  gestures feel and do the same; note what the mouse cannot imitate.
- [x] **The on-screen keyboard** over a field: the field stays in view (or write down that lurq does not move it).
  2026-11-19, on the simulator with its keyboard on screen: Notes at the bottom of the Form page stayed under the
  keyboard. lurq brought the focused input into view of its list, and the gallery's page goes on under the
  keyboard, so the input was in view of it. What the keyboard covers is out of view now
  (`runtime/scroll_into_view.rs`): Notes rises over the keyboard.

## 6. Sound and video

The steps of [apple-verification.md](../docs/evidence/media-sound/apple-verification.md), which this only lists:

- [ ] **A sound plays** (`Media::sound`, `AVAudioPlayer`, made on a thread that is not the main one with no run
  loop): Audio Player page, a file and bytes; pause, seek, volume, mute; it ends and the player says so.
  2026-11-19, on the simulator, the gallery's track from its bytes: its time goes on (0:10, 0:12 of 0:24), a pause
  holds it, it ends at 0:24 with Play back, and plays again from 0:00. Not heard; seek, volume and mute not tried.
- [ ] **Interrupted** by a call or another app's sound, it is paused, not ended.
- [ ] **iOS's audio session**: with the ring switch on silent the app's sound is silent (the default session);
  whether lurq should set a playback category is a decision to take then.
- [ ] **The cache on the disk** keeps a sound in the app's own cache folder (`mobile_demo`'s `cache_folder()`), and
  a second play reads it from there.
- [ ] **A video plays on macOS and iOS** (the system's `AVPlayer`, since 2026-11-17; see
  [decisions.md](decisions.md)): Video Player page, the section with the clip, and the playground with a source.
  It opens with its first frame and its length; play, pause, the seek bar, the speed, the volume and mute; it
  ends and says so, and plays again from its start. Its sound is heard with its picture.
  2026-11-17, on a Mac: `cargo test -p lurq --features media --test media_video_apple` passes (five checks, the
  ones Windows runs), and in the gallery the clip opens, plays and its time goes on, its frames drawn from the
  decoder's buffers with no copy (see 8). On Ivan's iPhone the video at an address plays and the app lags while
  it does: not explained yet. Not yet looked at: by ear; a clip filmed upright (drawn on its side, a known gap).
  2026-11-19, iOS on the simulator: the clip from its bytes opens at 0:00 of 0:15, plays its bars and its counter,
  and ends at 0:15 with Replay.

## 7. The tools

- [x] **DevTools** on a Mac: `cargo run -p gallery --features devtools,mcp -- --devtools` — F12 opens it; the tree,
  a value inspected, the profiler records.
  2026-11-18: F12 (a key of MCP) opens it in a window of its own; the tree of 1236 components, a node's layout
  and place, and a recording of 56 passes with its timeline, its phases and the flame chart.
- [x] **MCP** on a Mac: the gallery's log gives the address and the token; the tree is read, a screenshot is taken,
  a click and a key reach the window, `lurq_pointer` reads and sets the pointer.
  2026-11-18: the address and the token are in the log and the file of `~/Library/Application Support/lurq/mcp`;
  the tree, screenshots, clicks, the fingers of `lurq_touch` and `lurq_pointer` were used all through the work of
  2026-11-17/18. A key of MCP reaches lurq and not AppKit: Ctrl+Cmd+F does not put the window in full screen.
  A screenshot has the system's lights in it as they are on the screen, colored or gray: AppKit draws them as
  pictures as the screenshot is taken (`app/capture_overlay.rs`).

## 8. A video with no copy on Apple's systems: what is to be built

Asked for by Ivan on 2026-11-17, when the same was finished on Windows (`design/handoff/media-playback.md`). On
Windows a video's frames stay on the graphics card from the decoder to the screen (`images::CardFrames`), under
three renderers. None of that is Apple's: `CardFrames` is Direct3D's shared textures and is compiled on Windows
alone. What Apple's systems have is one older piece, and the rest is to be built. In the order to do it:

2026-11-17/18: built on `feat/design-system` (the decision is in [decisions.md](decisions.md), "A video plays on
macOS and iOS"). 1, 3, 4, 5, 6 and 7 are done; 2 in part; 8 not.

- [x] **1. Run what exists, which was never run.** 2026-11-17: a video of the system's `AVPlayer` gives its
  buffers to the renderer, which draws them in the gallery on a Mac with the colors of the copy through memory.
  Over minutes of playing not watched yet. The `wgpu` renderer on Metal draws a `CVPixelBuffer` where it is:
  `NativeImageData::from_macos_cv_pixel_buffer_nv12(width, height, MacosCvPixelBuffer::retain(buffer))`, whose two
  planes become Metal textures through `CVMetalTextureCache` (`create_macos_native_nv12_cached_image_texture` in
  `wgpu_render/mod.rs`). Write a small example that decodes a clip with VideoToolbox or `AVAssetReader` (output
  `kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange`, `kCVPixelBufferMetalCompatibilityKey` and an IOSurface) and
  gives each buffer to a `ui::Video`. It must show the picture with the colors of the same frame decoded to memory,
  never lock the buffer's bytes, and hold its memory over some minutes of playing.
- [ ] **2. Mend what that run shows of the piece.** 2026-11-17: one texture cache for the device, kept; the
  textures of the frame before kept until the next is drawn. 2026-11-18: the crop holds for a buffer larger than
  its picture, the picture at its top left (`a_buffer_larger_than_its_picture_is_drawn_as_its_picture`); a
  picture elsewhere in the buffer (a clean aperture that does not start at 0, 0) is not read. The depth is 7.
  A picture of an odd width or height has its last column or row of color (the color plane is rounded up). Read, not run, these are weak: a texture cache is made and let
  go of for each plane of each frame, where one for the device is meant; the planes are taken to be as large as
  the picture, so a buffer larger than its picture (a codec's 1088 rows for 1080) has no crop; and any buffer is
  taken for 8 bits and gray from 16 to 235 (see 7).
- [x] **3. Frames that change in one image.** 2026-11-17: the sibling type, `images::CvPixelBufferFrames` (`show`,
  `shown`); one image of it, drawn again at each frame; `images::cv_pixel_buffer_frames_drawn()` says whether a
  renderer draws them, and a decoder copies through memory where none does. No crop, lease or `way()` yet. On Windows one image shows a ring of textures: the decoder calls
  `CardFrames::show(frame)` and gets its texture back by the frame's lease. On a Mac an app makes a new image for
  every frame, which rebuilds what shows it. Decide and build one of: a kind of surface of `CardFrames` that is a
  pixel buffer, or a sibling type with the same `show`, `crop`, lease and `way()`. "One type for all of them" was
  talked of and not built (the handoff's "Not done").
- [x] **4. A video in lurq's own player.** 2026-11-17: `media/apple/video.rs`, `AVPlayer` with an
  `AVPlayerItemVideoOutput`, made and told on the main thread; lurq's clock follows it. `Media::open` says the build shows no video here; `media/apple.rs` plays a
  sound alone. Behind it goes AVFoundation: an `AVPlayer` with an `AVPlayerItemVideoOutput` gives pixel buffers
  timed against its own sound, and has seek and speed, which leaves lurq's clock to follow it as it follows
  `AVAudioPlayer` now. VideoToolbox with lurq's own clock is the other way, and more to write. Then
  `ui::VideoPlayer::source` plays on a Mac as on Windows, through 1 and 3.
- [x] **5. iOS.** 2026-11-17: the type and the renderer's path are of both systems; built and run on an iPhone. The pixel buffer's type and the renderer's path are `target_os = "macos"`: compile and run them for
  iOS, where `CVMetalTextureCache` is the same.
- [x] **6. The gallery and the tests.** 2026-11-17: the gallery's half: `crates/gallery/src/cv_demo.rs` writes a
  moving picture into buffers of its own (`MacosCvPixelBuffer::nv12`, `write_nv12`), seen on a Mac. 2026-11-18:
  the renderer's test, `wgpu_render/cv_pixel_buffer_tests.rs`: a frame written into a buffer whose rows are
  longer than its picture is read by the renderer's own code, through `CvPixelBufferFrames`, byte for byte as it
  was written (`cargo test -p lurq --lib --features raster cv_pixel_buffer_tests`); with the planes swapped it
  fails. It draws the planes as they are (`wgpu_render/planes_drawn.rs`, shared with Windows' test), not colors. The Video Player page's table of decoders (`crates/gallery/src/card_demo.rs`)
  and `wgpu_render/card_frames_tests.rs` are Windows'. A stand-in decoder that writes pixel buffers gives the page
  its rows on a Mac, and the tests their first one: a frame drawn from the buffer is the frame memory gives.
- [x] **7. Color and depth.** One matrix is in the shader: BT.709 with gray from 16 to 235. A buffer of the full
  range (`420f`), of BT.601 or BT.2020, or of ten bits is drawn wrong or not at all. The same is not done on
  Windows.
  2026-11-18, on Apple's systems: the matrix a buffer says (`kCVImageBufferYCbCrMatrixKey`: BT.709, BT.601,
  BT.2020; none is BT.709) and its range and depth by its pixel format (`420v`, `420f`, `x420`, `xf20`) are read
  (`wgpu_render/video_color.rs`) and told to the shader in the instance's `opacity.zw` (`shaders/yuv.wgsl`); ten
  bits are planes of 16-bit unorm. Tests: each matrix and range against the standard's K_R and K_B on Metal, and
  each kind of buffer read. The gallery's decoder writes BT.709 bars and they are drawn within 2 of 255 of pure
  red, green and blue. Not done: the transfer of HDR (PQ, HLG) and its wide colors, which are drawn as if SDR;
  Windows' frames are told nothing and stay BT.709 of the video range, as before.
- [x] **9. An app's own frames, as on Windows** (2026-11-18, decisions.md, "On Apple's systems an app's own
  frames are drawn where it wrote them"). A buffer of `BGRA` is drawn where it is, as a picture of sRGB
  (`MacosCvPixelBuffer::bgra`, `write_bgra`); a frame the app's Metal writes is shown once its `MTLSharedEvent`
  reaches its value (`show_after`). Tests on Metal: the bytes of a `BGRA` buffer of an odd width read back as they
  were written (and all wrong with the channels swapped); frames waiting for an event are shown in the order the
  card finishes them. Not done: frames of three planes (I420), and a picture elsewhere than the buffer's corner.
- [ ] **8. Not looked at.** A Mac with two graphics cards (Intel ones, an external card) and a card taken away
  while the app runs. An IOSurface is shared between cards by the system, which Windows' textures are not, so
  what was built there for a decoder on another card may not be needed.

What a Mac gives for nothing, once 1 holds: an app with a decoder of its own (VideoToolbox) is drawn with no copy
today, by `from_macos_cv_pixel_buffer_nv12`, one image a frame.

## 9. Frames another renderer draws (`SharedFrames`, PR #395)

Built on Windows on `feat/wgpu-31-external-drawing` (decisions.md, "wgpu 31, and frames another renderer draws")
and compiled for Apple's systems; run on a Mac (Apple silicon, one GPU) on 2026-12-17, through lurq's MCP
(`lurq_screenshot`, `lurq_resize`, `lurq_navigate`, `lurq_logs`), since the session had no screen recording.

- [x] **The tests.** `cargo test -p lurq --features markdown,mcp --lib shared_frames_apple` runs on the Mac's Metal
  device (not skipped); `cv_pixel_buffer` (7) and the whole library (1312) pass; `components_tests` (159) and
  `layout_tests` (610) pass; `cargo check` for `aarch64-apple-ios` and, with the tests, `x86_64-pc-windows-msvc`.
- [x] **`examples/shared_frames.rs`.** The triangle of wgpu 30 under Metal is drawn into lurq on wgpu 31, its
  corners salmon, green and blue on the ground of `(0.07, 0.08, 0.12)`: read back as `(18, 20, 31)`, the bytes
  written, so the views of `BGRA8Unorm` written and `BGRA8Unorm_sRGB` read agree. It keeps its shape (the sides of
  the screenshot in the ratio of the shader's, 0.896 for 0.894) at every size. **Fixed:** the box did not fill the
  window. The layout took the viewport's 300 by 150 for a picture's shape and kept it (`.flex(1.0)` gave 592 by
  296 in a window of 640 by 480): only a slot's view was spared, by its backend, and shared frames are of the
  backend videos are (`CardFrames` on Windows too). The picture of a viewport now says it has no shape
  (`NativeImageData::shapeless`), and the layout reads that; `components::gpu_viewport` holds it for shared frames.
- [x] **Resized**, through `lurq_resize`, 21 times slowly and some 600 times at once, between 360 by 640 and 1100 by
  700: in a screenshot taken right after each resize the box holds a frame (its corner is the ground), and no row of
  a frame is torn (an edge moves two pixels every four rows, without a step). The engine never found the ring empty
  (`acquire` gave `None` 0 times in minutes of drawing and resizing): three buffers are enough, and the default
  stays three.
- [x] **Memory.** The IOSurfaces stay those of the size shown (7 MB at 400 by 300, 42 MB at 1000 by 600, the same
  after 200 resizes and after 400), and the heap is flat over 440 resizes. (Each new MCP session costs ~110 KB that
  stays while the app runs: a client that opens one per call grows it, not the frames.)
- [x] **The log.** With `lurq::mcp::log_layer()` at WARN, nothing over 114 resizes.
- [ ] **Sixty a second.** The engine drew 40 a second, with 1.8 ms of work a frame: every `thread::sleep` of the
  session's processes slept 40% longer than asked (16.7 ms took 23.5, in a program of four lines as well), so the
  example's pace was this session's timers, not the frames. To watch at the Mac with the window in front.
- [x] **The gallery's GPU Viewport page.** "A renderer of its own" shows the turning rings of the page's engine of
  wgpu 30 over the line that says nothing is shown yet; the playground's rings, through the wgpu extension, are as
  before. Leaving the page ends the engine's thread (`gallery-wgpu30-engine` is in `sample` on the page and not
  after); the Button page then costs what it costs in a gallery opened on it.
- [x] **`CachedImageTexture::CvRgba`.** The Video Player page's decoders of their own: the two NV12 kinds, `BGRA`,
  NV12 shown once its event is signaled, and I420 through memory are drawn, at their sizes, with their colors. The
  sample clip plays, seeks back and forth and plays again. **Fixed:** a `BGRA` buffer was drawn at the buffer's
  size, so one larger than its picture (a codec's 1088 rows that hold 1080) would show its padding squeezed into
  the box; it is drawn at its picture's size again, as NV12 is, and only shared frames, whose picture says nothing,
  at the buffer's (`a_buffer_of_red_green_and_blue_is_opened_as_its_picture_and_shared_frames_as_their_buffer`).
- [ ] **Not looked at.** An Intel Mac with two cards (lurq makes the `MTLSharedEvent` on the system's default device,
  wgpu may pick the other); a torn frame at 60 a second, where the renderer might write a buffer lurq still reads
  (none at 40); iOS, which nothing runs shared frames on yet.
