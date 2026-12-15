//! The TypeScript of `"lurq"` and `"lurq/jsx-runtime"`, written from lurq's own tables (design/js-bindings.md §3.9,
//! stage 7): every element with its props (its own, then the modifiers every element takes), what a prop takes, and
//! the JSX types that check a component's props. Checked in at `crates/lurq_js/types` and checked by `tsc` in CI.

use std::collections::BTreeMap;

use lurq::dynamic::{Children, DynType, EventKind, Property, ValueKind, intrinsics, modifiers};

use crate::convert::camel;

const RUNTIME_API: &str = include_str!("../js/lurq.d.ts.in");

/// The intrinsics `js/lurq.js` wraps to take a value and `onChange` as well as a signal.
const CONTROLLED: [&str; 2] = ["Input", "TextInput"];

/// The types written: `lurq.d.ts` and `jsx-runtime.d.ts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typings {
  pub lurq: String,
  pub jsx_runtime: String,
}

/// The named interfaces a type refers to, each written once: the values built from props (a menu's item).
#[derive(Default)]
struct Named {
  interfaces: BTreeMap<String, Option<String>>,
}

fn kind_ts(kind: ValueKind) -> &'static str {
  match kind {
    ValueKind::Number => "number",
    ValueKind::Text => "string",
    ValueKind::Flag => "boolean",
  }
}

/// Rust's doc text as plain text: an intra-doc link's target dropped (`[`Badge`](crate::ui::Badge)` is `Badge`).
fn plain(text: &str) -> String {
  let mut plain = String::with_capacity(text.len());
  let mut rest = text;
  while let Some(open) = rest.find('[') {
    plain.push_str(&rest[..open]);
    let after = &rest[open + 1..];
    match after.find(']') {
      Some(close) => {
        plain.push_str(&after[..close]);
        rest = &after[close + 1..];
        if rest.starts_with('(')
          && let Some(end) = rest.find(')')
        {
          rest = &rest[end + 1..];
        }
      }
      None => {
        plain.push('[');
        rest = after;
      }
    }
  }
  plain.push_str(rest);
  plain
}

/// A doc comment of `text`, at `indent`.
fn doc(text: &str, indent: &str) -> String {
  if text.is_empty() {
    String::new()
  } else {
    format!("{indent}/** {} */\n", plain(text).replace("*/", "* /"))
  }
}

fn members(props: &[Property], named: &mut Named, indent: &str) -> String {
  let mut text = String::new();
  for prop in props {
    text.push_str(&doc(prop.doc, indent));
    text.push_str(&format!("{indent}{}?: {}\n", camel(prop.name), ts(prop.ty, named)));
  }
  text
}

fn ts(ty: DynType, named: &mut Named) -> String {
  match ty {
    DynType::Bool => "boolean".into(),
    DynType::Number => "number".into(),
    DynType::String => "string".into(),
    DynType::Strings => "string | string[]".into(),
    DynType::Color => "string".into(),
    DynType::Length => "Length".into(),
    DynType::Point => "[number, number] | number".into(),
    DynType::Size => "[Length, Length]".into(),
    DynType::Edges => "Edges".into(),
    DynType::Corners => "Corners".into(),
    DynType::Border => "Border".into(),
    DynType::Style => "Style".into(),
    DynType::Enum([]) => "string".into(),
    DynType::Enum(names) => names
      .iter()
      .map(|name| format!("{:?}", camel(name)))
      .collect::<Vec<_>>()
      .join(" | "),
    DynType::Value(kind) => format!("{0} | Signal<{0}>", kind_ts(kind)),
    DynType::Signal(inner) => {
      let inner = ts(*inner, named);
      if inner.contains(' ') {
        format!("({inner}) | Signal<{inner}>")
      } else {
        format!("{inner} | Signal<{inner}>")
      }
    }
    DynType::Ref => "ElementRef".into(),
    DynType::Key => "string | number | boolean | null".into(),
    DynType::Nullable(inner) => {
      let inner = ts(*inner, named);
      if inner.ends_with("| null") || inner == "any" {
        inner
      } else if inner.contains("=>") {
        format!("({inner}) | null")
      } else {
        format!("{inner} | null")
      }
    }
    DynType::Data => "any".into(),
    DynType::Native("canvas context") => "CanvasContext".into(),
    DynType::Native(kind) => format!("Native<{kind:?}>"),
    DynType::Event(kind) => match kind {
      EventKind::Mouse => "MouseEvent".into(),
      EventKind::Key => "KeyEvent".into(),
      _ => "any".into(),
    },
    DynType::Options => "Option[]".into(),
    DynType::Handler(kind) => match kind {
      EventKind::Mouse => "(event: MouseEvent) => void".into(),
      EventKind::Key => "(event: KeyEvent) => void".into(),
      EventKind::Void => "() => void".into(),
      EventKind::Value(kind) => format!("(value: {}) => void", kind_ts(kind)),
      EventKind::Fields(fields) => {
        let fields: Vec<String> = fields.iter().map(|(key, ty)| format!("{}: {ty}", camel(key))).collect();
        format!(
          "(event: {{ {}; preventDefault(): void; stopPropagation(): void }}) => void",
          fields.join("; ")
        )
      }
      EventKind::Values(values) => {
        let args: Vec<String> = values
          .iter()
          .enumerate()
          .map(|(index, value)| format!("value{index}: {}", ts(*value, named)))
          .collect();
        format!("({}) => any", args.join(", "))
      }
      EventKind::Media => {
        "(info: { duration: number | null; width: number | null; height: number | null; sound: boolean }) => void"
          .into()
      }
      EventKind::Failure => "(why: { kind: string; message: string; status: number | null }) => void".into(),
    },
    DynType::Args(types) => format!(
      "[{}]",
      types.iter().map(|ty| ts(*ty, named)).collect::<Vec<_>>().join(", ")
    ),
    DynType::Struct(fields) => format!(
      "{{ {} }}",
      fields
        .iter()
        .map(|(key, ty)| format!("{}?: {}", camel(key), ts(*ty, named)))
        .collect::<Vec<_>>()
        .join("; ")
    ),
    DynType::Element => "Child".into(),
    DynType::Props(props) => {
      let name = format!("{}Options", props.name);
      if !named.interfaces.contains_key(&name) {
        // Taken before it is written: a value that holds itself names itself (a menu's item's submenu).
        named.interfaces.insert(name.clone(), None);
        let body = members(props.props(), named, "    ");
        named.interfaces.insert(
          name.clone(),
          Some(format!("  export interface {name} {{\n{body}  }}\n")),
        );
      }
      name
    }
    DynType::List(item) => {
      let item = ts(*item, named);
      if item.contains(' ') {
        format!("({item}) | ({item})[]")
      } else {
        format!("{item} | {item}[]")
      }
    }
    DynType::Source => "Source".into(),
  }
}

/// The typings of `"lurq"` and `"lurq/jsx-runtime"`.
pub fn typings() -> Typings {
  let mut named = Named::default();
  let mut lurq = String::from(
    "// Written by lurq_js (lurq_js::typings, from lurq's own tables). Not to be edited: see crates/lurq_js/src/typings.rs.\n\
     declare module \"lurq\" {\n",
  );
  // A Windows checkout may have given the template CRLF line ends: the typings are LF wherever they are built.
  lurq.push_str(&RUNTIME_API.replace("\r\n", "\n"));
  lurq
    .push_str("\n  /** What every element takes: lurq's modifiers, in camelCase. */\n  export interface Modifiers {\n");
  lurq.push_str("    key?: string | number\n");
  lurq.push_str(&members(modifiers(), &mut named, "    "));
  lurq.push_str("  }\n");
  let modifier_names: Vec<String> = modifiers().iter().map(|modifier| camel(modifier.name)).collect();
  for intrinsic in intrinsics() {
    let own: Vec<String> = intrinsic.props.iter().map(|prop| camel(prop.name)).collect();
    let shadowed: Vec<String> = own
      .iter()
      .filter(|name| modifier_names.contains(name))
      .map(|name| format!("{name:?}"))
      .collect();
    let base = if shadowed.is_empty() {
      "Modifiers".to_owned()
    } else {
      format!("Omit<Modifiers, {}>", shadowed.join(" | "))
    };
    let has_children = intrinsic.props.iter().any(|prop| prop.name == "children");
    let children = match intrinsic.children {
      _ if has_children => String::new(),
      Children::None => String::new(),
      Children::Text => "    children?: string | number | (string | number)[]\n".into(),
      Children::Elements | Children::One => "    children?: Child\n".into(),
    };
    let controlled = if CONTROLLED.contains(&intrinsic.name) {
      "    /** Called with the text typed: with `value` a string, it is the app's to set. */\n    onChange?: (text: string) => void\n    defaultValue?: string\n"
    } else {
      ""
    };
    let mut members = members(intrinsic.props, &mut named, "    ");
    if CONTROLLED.contains(&intrinsic.name) {
      members = members.replace("    value?: Signal<string>\n", "    value?: string | Signal<string>\n");
    }
    lurq.push_str(&format!(
      "\n{}  export interface {name}Props extends {base} {{\n{members}{children}{controlled}  }}\n  export const {name}: (props: {name}Props) => LurqElement\n",
      doc(intrinsic.doc, "  "),
      name = intrinsic.name,
    ));
  }
  lurq.push('\n');
  for interface in named.interfaces.values().flatten() {
    lurq.push_str(interface);
  }
  lurq.push_str("}\n");
  for extension in crate::modules::ASSET_EXTENSIONS {
    lurq.push_str(&format!(
      "\ndeclare module \"*.{extension}\" {{\n  const source: import(\"lurq\").Asset\n  export default source\n}}\n"
    ));
  }
  Typings {
    lurq,
    jsx_runtime: JSX_RUNTIME.into(),
  }
}

const JSX_RUNTIME: &str = r#"// Written by lurq_js (lurq_js::typings). Not to be edited: see crates/lurq_js/src/typings.rs.
declare module "lurq/jsx-runtime" {
  import type { Child, Ctx, LurqElement } from "lurq"

  export namespace JSX {
    type Element = LurqElement
    /** What JSX places: an element of lurq's (typed as a function of its props), or a component. */
    type ElementType = string | ((...args: any[]) => any)
    interface ElementChildrenAttribute {
      children: {}
    }
    interface IntrinsicAttributes {
      key?: string | number
    }
    /** A component's props: its second parameter where its first is `ctx` (typed, or not), else its first. */
    type LibraryManagedAttributes<C, P> = C extends (first: infer First, ...rest: infer Rest) => any
      ? (0 extends 1 & First ? true : First extends Ctx<any> ? true : false) extends true
        ? Rest extends [infer Second, ...any[]]
          ? Second
          : {}
        : First
      : P
    interface IntrinsicElements {}
  }

  export function jsx(type: any, props: any, key?: string | number): LurqElement
  export function jsxs(type: any, props: any, key?: string | number): LurqElement
  export function jsxDEV(type: any, props: any, key?: string | number): LurqElement
  export const Fragment: (props: { children?: Child }) => LurqElement
}
"#;

/// Writes `lurq.d.ts` and `jsx-runtime.d.ts` into `dir`, for an app's `tsconfig.json` to include; each only when it
/// changed. Whether either changed.
pub fn write_typings(dir: impl AsRef<std::path::Path>) -> std::io::Result<bool> {
  let typings = typings();
  let mut changed = false;
  for (file, text) in [("lurq.d.ts", &typings.lurq), ("jsx-runtime.d.ts", &typings.jsx_runtime)] {
    let path = dir.as_ref().join(file);
    // A checkout may have turned the lines' ends into CRLF: the same text.
    if std::fs::read_to_string(&path).is_ok_and(|old| old.replace("\r\n", "\n") == *text) {
      continue;
    }
    std::fs::write(&path, text)?;
    changed = true;
  }
  Ok(changed)
}
