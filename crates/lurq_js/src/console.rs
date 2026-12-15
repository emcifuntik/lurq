//! `console.log` and its siblings, sent to where the app said (design/js-bindings.md §3.6).

use rquickjs::{Ctx, Function};

use crate::runtime::{ConsoleLevel, ConsoleSink};

/// Formats its arguments as a browser's console would in a line: strings as they are, other values as JSON where
/// they have one.
const CONSOLE: &str = r#"
(sink) => {
  const text = (value) => {
    if (typeof value === "string") return value
    if (value instanceof Error) return value.stack ? `${value}\n${value.stack}` : String(value)
    try {
      const json = JSON.stringify(value)
      return json === undefined ? String(value) : json
    } catch {
      return String(value)
    }
  }
  const level = (name) => (...values) => sink(name, values.map(text).join(" "))
  globalThis.console = {
    log: level("log"), info: level("info"), warn: level("warn"), error: level("error"), debug: level("debug"),
  }
}
"#;

pub(crate) fn install(ctx: &Ctx<'_>, sink: ConsoleSink) -> rquickjs::Result<()> {
  let make: Function = ctx.eval(CONSOLE)?;
  let write = Function::new(ctx.clone(), move |level: String, text: String| {
    let level = match level.as_str() {
      "info" => ConsoleLevel::Info,
      "warn" => ConsoleLevel::Warn,
      "error" => ConsoleLevel::Error,
      "debug" => ConsoleLevel::Debug,
      _ => ConsoleLevel::Log,
    };
    sink(level, &text);
  })?;
  make.call::<_, ()>((write,))
}

pub(crate) fn to_tracing(level: ConsoleLevel, text: &str) {
  match level {
    ConsoleLevel::Log | ConsoleLevel::Info => tracing::info!(target: "lurq_js", "{text}"),
    ConsoleLevel::Warn => tracing::warn!(target: "lurq_js", "{text}"),
    ConsoleLevel::Error => tracing::error!(target: "lurq_js", "{text}"),
    ConsoleLevel::Debug => tracing::debug!(target: "lurq_js", "{text}"),
  }
}
