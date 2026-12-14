//! TypeScript, TSX and JSX to JavaScript with oxc, in the process (design/js-bindings.md §3.7).

use std::path::Path;

use oxc::{
  allocator::Allocator,
  codegen::{Codegen, CodegenOptions},
  diagnostics::OxcDiagnostic,
  parser::Parser,
  semantic::SemanticBuilder,
  span::SourceType,
  transformer::{JsxRuntime, TransformOptions, Transformer},
};

pub(crate) struct Compiled {
  pub(crate) code: String,
}

pub(crate) fn compile(name: &str, source: &str) -> Result<Compiled, String> {
  let allocator = Allocator::default();
  let source_type = SourceType::from_path(name).map_err(|error| format!("{name}: {error}"))?;
  let parsed = Parser::new(&allocator, source, source_type).parse();
  if !parsed.diagnostics.is_empty() {
    return Err(describe(name, source, &parsed.diagnostics));
  }
  let mut program = parsed.program;
  let scoping = SemanticBuilder::new().build(&program).semantic.into_scoping();

  let mut options = TransformOptions::default();
  options.jsx.runtime = JsxRuntime::Automatic;
  options.jsx.import_source = Some("lurq".into());
  let transformed = Transformer::new(&allocator, Path::new(name), &options).build_with_scoping(scoping, &mut program);
  if !transformed.diagnostics.is_empty() {
    return Err(describe(name, source, &transformed.diagnostics));
  }
  let generated = Codegen::new().with_options(CodegenOptions::default()).build(&program);
  Ok(Compiled { code: generated.code })
}

/// Each diagnostic as `name:line:column: message`.
fn describe(name: &str, source: &str, diagnostics: &[OxcDiagnostic]) -> String {
  diagnostics
    .iter()
    .map(|diagnostic| {
      let labels: &[_] = diagnostic.labels.as_ref();
      let offset = labels.first().map(|label| label.offset());
      match offset {
        Some(offset) => {
          let (line, column) = line_and_column(source, offset as usize);
          format!("{name}:{line}:{column}: {diagnostic}")
        }
        None => format!("{name}: {diagnostic}"),
      }
    })
    .collect::<Vec<_>>()
    .join("\n")
}

fn line_and_column(source: &str, offset: usize) -> (usize, usize) {
  let before = &source[..offset.min(source.len())];
  let line = before.matches('\n').count() + 1;
  let column = before.rsplit('\n').next().map_or(0, |last| last.chars().count()) + 1;
  (line, column)
}
