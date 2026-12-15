//! Components written in JavaScript or TypeScript with JSX, on QuickJS, placed in a lurq app beside its Rust
//! components.
//!
//! An app installs a [`Runtime`] once, then places a JS component wherever an element goes, with [`Js`]:
//!
//! ```no_run
//! use lurq::components::{Column, Text};
//!
//! let mut app = lurq::app::App::new();
//! lurq_js::Runtime::new().modules("ui").install(&mut app);
//!
//! let screen = Column::new()
//!   .child(Text::new("Written in Rust"))
//!   .child(lurq_js::Js::new("hello.tsx", "Hello"));
//! ```
//!
//! ```tsx
//! // ui/hello.tsx
//! import { Text } from "lurq"
//!
//! export function Hello() {
//!   return <Text>Hello</Text>
//! }
//! ```
//!
//! What the app gives JS is imported from the module `"app"`: Rust functions ([`Runtime::function`]), one living
//! object with its methods ([`Runtime::object`], [`methods`]), classes JS makes instances of ([`Runtime::class`],
//! [`class`]), Rust components placed from JSX ([`Runtime::component`]), and the data they take and return
//! ([`FromJs`](derive@FromJs), [`IntoJs`](derive@IntoJs)). [`Runtime::write_types`] writes their TypeScript.
//!
//! An app in JS alone is [`App`] (feature `app`, on by default).
//!
//! # While the app runs
//!
//! [`Runtime::install`] answers a [`JsRuntimeHandle`], `Clone`, `Send` and `Sync`: it gives and takes away functions,
//! objects, classes and components, opens extension points, and loads and unloads modules and plugins, from any
//! thread. JS registers components by name (`register("notes.panel", Panel)` from `"lurq"`), and finds them with
//! `<Dynamic name>`, `registry.component(name)` and `registry.list(point)`; Rust with [`Js::named`]. A name has one
//! owner; an extension point the app opened takes every owner's.
//!
//! A [`Plugin`] runs in a QuickJS runtime of its own: it imports what it was granted of `"app"`, registers under its
//! own name and in the points granted to it, fetches from its hosts alone, and is held to its memory and time limits.
//! What it throws is drawn in its components' places and told to the app ([`JsRuntimeHandle::on_plugin_error`]);
//! unloading it unmounts its components and drops its runtime.
//!
//! # Pictures, videos and sounds
//!
//! `<Picture src>`, `<VideoPlayer src>`, `<Video src>` (the player without its controls) and `<AudioPlayer src>`
//! are `lurq::ui`'s. What they show is read by the app's loader, as for a Rust app, from a source JS names:
//!
//! - an address: `"https://example.com/lake.jpg"`, or `{ url, headers: { Authorization: "Bearer …" } }`;
//! - a file imported as a module: `import lake from "./lake.jpg"`, found as a module is, so a file that is not there
//!   fails the import (a file built into the app is given with [`Runtime::asset`]);
//! - a path: from the module folder, or, with none, from the app's resources (`app.loader().root(..)`);
//! - bytes: a `Uint8Array` or an `ArrayBuffer`, such as what `fetch` read.
//!
//! Decoding is feature `image` (on by default), SVG `svg`, playing a video or a sound `media`. `onLoad` and `onError`
//! tell what happened; `why.kind` is lurq's (`"not_found"`, `"server"` with `why.status`, …).
//!
//! # Timers and promises
//!
//! A component's own timers are lurq's: `ctx.createTimeout`, `ctx.createInterval` and `ctx.onFrame` run as long as
//! the component is mounted. The globals `setTimeout`, `setInterval` and `requestAnimationFrame` belong to no
//! component: they run on the UI thread's own timer and frame callback (`lurq::dynamic::thread_timeout`), which every
//! window of the thread drives, whether or not a JS component is mounted. So do the promises a Rust future or another
//! thread settles. `requestAnimationFrame` runs in the frames of the thread's first window.
//!
//! What a handler, an effect or a timer throws is logged with the component it belongs to: the one whose `create` or
//! render made it, or whose handler set the timer. In a development build it is also shown as what a render throws
//! is: to the `ErrorBoundary` above, or in the error box in the component's place.
//!
//! Features: `compiler` (on by default) compiles TypeScript, TSX and JSX in the process with oxc, which needs Rust
//! 1.98; `app` (on by default) gives [`App`], with lurq's window; `image` (on by default), `svg` and `media` decode
//! pictures and play videos and sounds; `fetch` gives JS `fetch`; `tokio` runs the app's futures on Tokio.
//!
//! What this crate is to become, and in what stages, is in the repository's `design/js-bindings.md`; this is its fifth
//! stage.

#[cfg(feature = "app")]
mod app;
mod bridge;
#[cfg(feature = "compiler")]
pub mod build;
mod bundle;
#[cfg(feature = "svg")]
mod canvas;
#[cfg(feature = "compiler")]
mod compile;
mod component;
mod console;
mod control;
mod convert;
mod elements;
mod errors;
#[cfg(feature = "fetch")]
mod fetch;
#[cfg(feature = "form")]
mod forms;
mod given;
mod globals;
mod handles;
mod link_fetcher;
mod modules;
mod named;
mod native;
mod offstage;
mod opaque;
mod owner;
mod plugin;
mod props;
#[cfg(feature = "query")]
mod queries;
mod registry;
mod reload;
#[cfg(feature = "router")]
mod router;
mod runtime;
mod scheduler;
mod signals;
mod tokenizer;
mod typings;
mod virtual_list;

#[cfg(feature = "app")]
pub use app::App;
pub use bridge::{
  __private, Declarations, FromJs, IntoJs, JsClass, JsFunction, JsInstance, JsMethods, JsRef, JsRefError, Mismatch,
};
#[cfg(feature = "tokio")]
pub use bridge::{OnTokio, on_tokio};
pub use component::{Js, JsComponent, JsHost, JsProps};
pub use control::{JsModule, JsRuntimeHandle, LoadError};
/// Takes a JS value as a struct with named fields (an object, its keys in camelCase) or an enum of unit variants (a
/// string, the variant's name with its first letter in lower case), and writes its TypeScript.
pub use lurq_js_macros::FromJs;
/// Gives a struct with named fields or an enum of unit variants to JS, as [`FromJs`](derive@FromJs) takes them.
pub use lurq_js_macros::IntoJs;
pub use lurq_js_macros::{class, methods};
pub use named::{JsNamed, NamedComponent, NamedProps};
pub use plugin::Plugin;
pub use props::{Callback, Prop};
pub use runtime::{ConsoleLevel, Runtime, live_handles, reload, started};
pub use signals::JsSignal;
pub use typings::{Typings, typings, write_typings};

/// The bundle [`build::modules`](crate::build::modules) wrote in the app's `build.rs`, built into the app: what
/// [`Runtime::bundle`] takes.
#[macro_export]
macro_rules! include_modules {
  () => {
    include_bytes!(concat!(env!("OUT_DIR"), "/lurq_js_modules.bin"))
  };
}
