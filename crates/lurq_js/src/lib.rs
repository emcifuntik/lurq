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
mod props;
mod runtime;
mod scheduler;
mod signals;

#[cfg(feature = "app")]
pub use app::App;
pub use bridge::{__private, Declarations, FromJs, IntoJs, JsClass, JsFunction, JsMethods, Mismatch};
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
