//! Stage 7 of design/js-bindings.md: `lurq.d.ts` and `jsx-runtime.d.ts` are written from lurq's tables and checked in at
//! `crates/lurq_js/types`; `tsc --noEmit -p crates/lurq_js/examples` checks the examples against them in CI.

#[cfg(all(feature = "media", feature = "svg", feature = "fetch", feature = "markdown"))]
const TYPES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/types");

/// The typings describe lurq with every feature a binding reaches (a video's source is `media`'s): they are checked, and
/// written, with those, as CI runs this.
#[cfg(all(feature = "media", feature = "svg", feature = "fetch", feature = "markdown"))]
#[test]
fn the_checked_in_typings_are_the_ones_lurq_writes() {
  let read = |file: &str| {
    std::fs::read_to_string(format!("{TYPES}/{file}"))
      .unwrap_or_default()
      .replace("\r\n", "\n")
  };
  let before = [read("lurq.d.ts"), read("jsx-runtime.d.ts")];
  let changed = lurq_js::write_typings(TYPES).expect("the typings are written");
  let after = [read("lurq.d.ts"), read("jsx-runtime.d.ts")];
  // Where they part, to see in a CI log.
  let mut parted = String::new();
  for (file, (old, new)) in ["lurq.d.ts", "jsx-runtime.d.ts"].iter().zip(before.iter().zip(&after)) {
    if let Some((line, (old, new))) = old
      .lines()
      .zip(new.lines())
      .enumerate()
      .find(|(_, (old, new))| old != new)
    {
      parted.push_str(&format!(
        "{file}:{}
  checked in: {old}
  written:    {new}
",
        line + 1
      ));
    } else if old.lines().count() != new.lines().count() {
      parted.push_str(&format!(
        "{file}: {} lines checked in, {} written
",
        old.lines().count(),
        new.lines().count()
      ));
    }
  }
  assert!(
    !changed,
    "crates/lurq_js/types was not what lurq writes: it is now; commit it\n{parted}"
  );
}

#[test]
fn every_element_and_modifier_is_typed() {
  let typings = lurq_js::typings();
  for intrinsic in lurq::dynamic::intrinsics() {
    assert!(
      typings.lurq.contains(&format!(
        "export const {0}: (props: {0}Props) => LurqElement",
        intrinsic.name
      )),
      "{} is typed",
      intrinsic.name
    );
  }
  for line in [
    "    cornerRadius?: Corners",
    "    onClick?: (event: MouseEvent) => void",
    "  export interface BadgeProps extends Omit<Modifiers, \"size\" | \"id\"> {",
    "declare module \"*.png\" {",
  ] {
    assert!(typings.lurq.contains(line), "{line:?} in lurq.d.ts");
  }
  assert!(typings.jsx_runtime.contains("type LibraryManagedAttributes<C, P>"));
}
