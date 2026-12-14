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
//! 1.98; `app` gives [`App`], with lurq's window; `fetch` gives JS `fetch`.
//!
//! What this crate is to become, and in what stages, is in the repository's `design/js-bindings.md`; this is its fifth
//! stage.

#[cfg(feature = "app")]
mod app;
mod bridge;
#[cfg(feature = "compiler")]
mod compile;
mod component;
mod console;
mod convert;
mod elements;
mod errors;
#[cfg(feature = "fetch")]
mod fetch;
mod given;
mod globals;
mod handles;
mod modules;
mod native;
mod owner;
mod props;
mod runtime;
mod scheduler;
mod signals;

#[cfg(feature = "app")]
pub use app::App;
pub use bridge::{
  __private, Declarations, FromJs, IntoJs, JsClass, JsFunction, JsInstance, JsMethods, JsRef, JsRefError, Mismatch,
};
#[cfg(feature = "tokio")]
pub use bridge::{OnTokio, on_tokio};
pub use component::{Js, JsComponent, JsProps};
/// Takes a JS value as a struct with named fields (an object, its keys in camelCase) or an enum of unit variants (a
/// string, the variant's name with its first letter in lower case), and writes its TypeScript.
pub use lurq_js_macros::FromJs;
/// Gives a struct with named fields or an enum of unit variants to JS, as [`FromJs`](derive@FromJs) takes them.
pub use lurq_js_macros::IntoJs;
pub use lurq_js_macros::{class, methods};
pub use props::{Callback, Prop};
pub use runtime::{ConsoleLevel, Runtime, live_handles, started};
pub use signals::JsSignal;
