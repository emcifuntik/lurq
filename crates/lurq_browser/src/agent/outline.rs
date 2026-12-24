//! A page as an agent reads it: a line for each thing, in the order of the page, those within a thing under it.

use std::{collections::HashMap, fmt::Write};

use serde_json::Value;

/// Never shown themselves; what is in them is.
const SILENT: [&str; 6] = [
  "none",
  "generic",
  "RootWebArea",
  "MenuListPopup",
  "LineBreak",
  "InlineTextBox",
];
/// Not shown where they are not named.
const PLAIN: [&str; 12] = [
  "paragraph",
  "list",
  "section",
  "strong",
  "emphasis",
  "rowgroup",
  "Iframe",
  "LayoutTable",
  "LayoutTableRow",
  "LayoutTableCell",
  "LabelText",
  "group",
];
const STATES: [&str; 9] = [
  "focused", "disabled", "checked", "pressed", "selected", "expanded", "required", "readonly", "invalid",
];
/// Things in things: what is deeper is drawn no further to the right.
const DEEPEST: usize = 12;

/// The trees of the frames within, by the node each is in.
pub(super) type Frames = HashMap<u64, Value>;

/// Of what `Accessibility.getFullAXTree` says.
pub(super) fn outline(tree: &Value, frames: &Frames) -> String {
  let mut lines = String::new();
  draw(tree, frames, 0, &mut lines);
  lines
}

fn draw(tree: &Value, frames: &Frames, from: usize, lines: &mut String) {
  let nodes = tree["nodes"].as_array().map(Vec::as_slice).unwrap_or_default();
  let by_id: HashMap<_, _> = nodes
    .iter()
    .filter_map(|node| Some((node["nodeId"].as_str()?, node)))
    .collect();
  // Not by calls of itself: a page may be as deep as it likes.
  let mut left: Vec<_> = nodes.first().map(|root| (root, from, "", "")).into_iter().collect();
  while let Some((node, depth, name_around, value_around)) = left.pop() {
    let role = node["role"]["value"].as_str().unwrap_or_default();
    let name = node["name"]["value"].as_str().unwrap_or_default().trim();
    let value = said(&node["value"]["value"]);
    let mut within = (depth, name_around, value_around);
    if node["ignored"] != true {
      if role == "StaticText" {
        // A button says its text by its name.
        if !name.is_empty() && !name_around.contains(name) && !value_around.contains(name) {
          let _ = writeln!(lines, "{}{name:?}", "  ".repeat(depth.min(DEEPEST)));
        }
        continue;
      }
      if !SILENT.contains(&role) && !(name.is_empty() && PLAIN.contains(&role)) {
        let _ = write!(
          lines,
          "{}[{}] {role}",
          "  ".repeat(depth.min(DEEPEST)),
          node["backendDOMNodeId"]
        );
        // A row is named by all its cells.
        let name = if role == "row" { "" } else { name };
        if !name.is_empty() {
          let _ = write!(lines, " {name:?}");
        }
        if !value.is_empty() {
          let _ = write!(lines, " = {value:?}");
        }
        lines.push_str(&states(node));
        lines.push('\n');
        within = (depth + 1, name, node["value"]["value"].as_str().unwrap_or_default());
      }
    }
    if let Some(frame) = node["backendDOMNodeId"].as_u64().and_then(|node| frames.get(&node)) {
      draw(frame, frames, within.0, lines);
    }
    let children = node["childIds"].as_array().into_iter().flatten().rev();
    let children = children.filter_map(|id| by_id.get(id.as_str()?).copied());
    left.extend(children.map(|child| (child, within.0, within.1, within.2)));
  }
}

fn said(value: &Value) -> String {
  match value {
    Value::Null => String::new(),
    Value::String(text) => text.clone(),
    other => other.to_string(),
  }
}

/// ` (focused, checked)`; what may be so and is not is said too: ` (not checked)`.
fn states(node: &Value) -> String {
  let mut all = Vec::new();
  for property in node["properties"].as_array().into_iter().flatten() {
    let name = property["name"].as_str().unwrap_or_default();
    if !STATES.contains(&name) {
      continue;
    }
    match said(&property["value"]["value"]).as_str() {
      "true" => all.push(name.to_owned()),
      "mixed" => all.push(format!("partly {name}")),
      "false" if ["checked", "pressed", "expanded"].contains(&name) => all.push(format!("not {name}")),
      _ => {}
    }
  }
  match all.is_empty() {
    true => String::new(),
    false => format!(" ({})", all.join(", ")),
  }
}

#[cfg(test)]
mod tests {
  use serde_json::json;

  use super::*;

  fn node(id: u64, role: &str, name: &str, children: &[u64]) -> Value {
    let children: Vec<_> = children.iter().map(u64::to_string).collect();
    json!({ "nodeId": id.to_string(), "backendDOMNodeId": id, "ignored": role == "none",
      "role": { "value": role }, "name": { "value": name }, "childIds": children })
  }

  #[test]
  fn a_page_is_told_in_its_order_and_nothing_twice() {
    let mut chosen = node(9, "checkbox", "Gift", &[]);
    chosen["properties"] = json!([
      { "name": "focused", "value": { "value": true } }, { "name": "checked", "value": { "value": "false" } },
      { "name": "editable", "value": { "value": "plaintext" } },
    ]);
    let mut field = node(10, "textbox", "Name", &[11]);
    field["value"] = json!({ "value": "Olha" });
    let tree = json!({ "nodes": [
      node(1, "RootWebArea", "Shop", &[2, 6]), node(2, "main", "", &[3, 5]), node(6, "none", "", &[7, 9, 10, 12]),
      node(3, "button", "Buy a hat", &[4]), node(4, "StaticText", "Buy", &[]), node(5, "paragraph", "", &[8]),
      node(7, "StaticText", "Below", &[]), node(8, "StaticText", "By hand", &[20]), chosen, field,
      node(11, "StaticText", "Olha", &[]), node(12, "Iframe", "", &[]), node(20, "InlineTextBox", "By hand", &[]),
    ] });
    let inner = json!({ "nodes": [node(1, "RootWebArea", "", &[2]), node(2, "link", "Within", &[])] });
    let text = outline(&tree, &Frames::from([(12, inner)]));
    let lines = [
      "[2] main",
      "  [3] button \"Buy a hat\"",
      "  \"By hand\"",
      "\"Below\"",
      "[9] checkbox \"Gift\" (focused, not checked)",
      "[10] textbox \"Name\" = \"Olha\"",
      "[2] link \"Within\"",
    ];
    assert_eq!(text.lines().collect::<Vec<_>>(), lines);
  }
}
