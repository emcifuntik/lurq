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
//! What this crate is to become, and in what stages, is in the repository's `design/js-bindings.md`. This is its
//! third stage: the runtime, modules, `console`, lurq's intrinsics (`Row`, `Column`, `Stack`, `Text`, `Rect`,
//! `Spacer`, the scroll views) with their properties and event handlers, and components in both forms with `ctx`'s
//! state on lurq's signals, given props, signals and callbacks from Rust.

#[cfg(feature = "compiler")]
mod compile;
mod component;
mod console;
mod convert;
mod elements;
mod handles;
mod modules;
mod native;
mod props;
mod runtime;
mod signals;

pub use component::{Js, JsComponent, JsProps};
pub use props::{Callback, Prop};
pub use runtime::{ConsoleLevel, Runtime, live_handles, started};
pub use signals::JsSignal;
