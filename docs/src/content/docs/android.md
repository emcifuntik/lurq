---
title: Android
description: Run a lurq app in an Android activity, what the shell does there, and what it does not do yet.
---

The `winit` shell with the `wgpu` renderer runs the same component tree in an activity of Android as in a desktop
window. **Support for Android is experimental**: it was run in an emulator of Android 16 and on no phone, and the
list of what is missing is [below](#what-is-not-done).

`crates/mobile_demo/android` is a complete example: the Gradle project around the demo's library, and the script that
builds it.

## Setting up

1. Install the NDK and add the targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
2. Depend on lurq with the features `winit` and `wgpu`, both default ones. `winit` turns on its `GameActivity` by
   itself.
3. Make the app a library (`crate-type = ["cdylib"]`) with an `android_main`:

   ```rust
   #[cfg(target_os = "android")]
   #[unsafe(no_mangle)]
   fn android_main(activity: lurq::app::winit_shell::AndroidApp) {
     window().run_in(activity);
   }
   ```

4. Make a Gradle project whose activity extends `com.google.androidgamesdk.GameActivity`, from
   `androidx.games:games-activity:4.4.0`, and loads the library. The version matters: `android-activity` builds the
   C++ of that one.
5. Call `WindowCompat.setDecorFitsSystemWindows(getWindow(), false)` in the activity's `onCreate`. From Android 15 on
   the window is under the system's bars by itself; before it the system keeps the window out of the bars and the
   keyboard, and `ctx.safe_area()` would count them a second time.
6. Pack `libc++_shared.so` of the NDK beside the library.

Two things in the manifest, both as the demo has them:

- `android:enableOnBackInvokedCallback="false"`. Without it an app that targets Android 16 is not given the Back key,
  and the system ends the activity.
- Every change of the configuration in `android:configChanges`. For one that is not named the system ends the activity
  and starts another in the same process, which winit 0.30 does not survive.

## What the shell does

- **The surface.** The system takes it while the app is in the background. The engine lets go of it, nothing is drawn,
  and the first frame after the return makes it again. A playing video asks for no frames meanwhile, and
  `WindowHandle::raw_window_handle` is `None`: the native window is another one after the return.
- **The safe area.** `ctx.safe_area()` has the system's bars, the camera's cutout and the keyboard, and an input the
  keyboard would cover is scrolled into view.
- **Typing.** The keyboard comes up for a focused input, of the kind the input asks for, and again at a tap after Back
  sent it away. What it types, corrects and deletes reaches the input as an edit (`on_input` runs and may refuse
  it), and what the app does to the text or the caret reaches the keyboard. Backspace, Return and typing are to the
  app what they are from a keyboard with keys. Of a long text the keyboard is given the part around the caret.
- **Fonts.** The system's are loaded from `/system/fonts`; Roboto and the Noto families are the generic ones.
- **Touch, momentum, the coarse pointer and Android's back** are the same code as on iOS and in the browser.

## What is not done

- **What is typed gets into the log, passwords too.** winit warns, through `tracing`, of every text the keyboard sends,
  with the text in it. An app that writes its log anywhere should leave out the target `winit`. `GameActivity` logs
  the same from Java at debug level.
- **The action key of the keyboard** ("Send", "Search", "Next", and Return in an input of one line) does nothing:
  winit 0.30 drops it. In an input of several lines Return is a line break, and arrives; its key says so, whatever
  `return_key` asks for.
- **The underline of a word being composed.** The word is in the input at once, as ordinary text.
- **The bar with "Copy" and "Paste"** over a selection, and the handles of one.
- **Back with nothing left to go back to** does nothing; Android would put the app in the background.
- **The end of the activity.** winit 0.30 ignores it, and the app hangs when the system ends the activity
  ([winit #4303](https://github.com/rust-windowing/winit/issues/4303)).
- **More than one window.** An activity has one. Another is closed as it opens, with a warning in the log; DevTools
  is such a window.
- **The app's events.** `AppEvent::Background`, `Foreground`, `Active` and `Rotated` are not sent.
- **`with_orientations`** has no effect: name the orientations in the manifest.
- **The clipboard, links, haptics, the file dialog, the settings of the system** (its dark look, text size, contrast,
  reduced motion), **sound and video of `lurq::media`**. `FileDialog::pick` gives nothing.
- **A screen reader.**
- **An emulator's Vulkan driver** may end a debug build at the names wgpu gives its objects. `WGPU_DEBUG=0` in the
  environment before the app starts avoids it.
