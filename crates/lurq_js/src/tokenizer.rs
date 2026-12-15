//! A tokenizer of code written in JS (design/js-bindings.md §19): `ctx.tokenizer((code) => [{ start, end, kind }])`,
//! given to `<CodeBlock tokenizer>` and `<InlineCode tokenizer>` to color a language lurq does not know.

use lurq::code::{CodeToken, Tokenizer};
use rquickjs::{Object, Value};

use crate::{handles::Handle, runtime};

pub(crate) struct JsTokenizer {
  function: Handle,
}

impl JsTokenizer {
  pub(crate) fn new(function: Handle) -> Self {
    Self { function }
  }
}

impl Tokenizer for JsTokenizer {
  /// What the JS function answers for `code`: each token's byte range and its kind (`keyword`, `comment`), read as
  /// the theme's code colors name them. Code is colored on the UI thread, where JS runs.
  fn tokens(&self, code: &str) -> Vec<CodeToken> {
    let asked = runtime::with_handle(&self.function, |engine, js| -> rquickjs::Result<Vec<CodeToken>> {
      let function = engine.handles.get(&js, &self.function);
      let Some(function) = function.as_function() else {
        return Ok(Vec::new());
      };
      let answer: Value = function.call((code,))?;
      let Some(list) = answer.as_array() else {
        return Ok(Vec::new());
      };
      let mut tokens = Vec::with_capacity(list.len());
      for token in list.iter::<Object>() {
        let token = token?;
        let (start, end): (f64, f64) = (token.get("start")?, token.get("end")?);
        let kind: String = token.get("kind")?;
        let (start, end) = (start.max(0.0) as usize, (end.max(0.0) as usize).min(code.len()));
        if start < end && code.is_char_boundary(start) && code.is_char_boundary(end) {
          tokens.push(CodeToken::new(start..end, kind.as_str()));
        }
      }
      Ok(tokens)
    });
    match asked {
      Ok(Ok(tokens)) => tokens,
      Ok(Err(error)) => {
        tracing::error!(target: "lurq_js", "a tokenizer threw: {error}");
        Vec::new()
      }
      Err(_) => Vec::new(),
    }
  }
}
