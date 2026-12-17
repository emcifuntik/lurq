//! `lurq_inspect` (structured semantic tree and matches) and `lurq_act` (semantic actions on its refs).

use super::{
  canvas_items,
  interact::interact_tool,
  resolve::{ResolvedRef, find_node, hits_node, locate_node, ref_bounds},
  semantics::{
    can_hover, can_invoke, hidden_from_tooling, inspection_attrs, semantic_actions, semantic_description,
    semantic_name, semantic_role,
  },
  windows::{requested_window, window_tree_mut},
};
use crate::{
  app::{App, Tree},
  layout::layout_result::LayoutResult,
  mcp::{
    McpState,
    shared::{McpToolOutput, McpToolResult, RefRecord},
  },
  node::{node::Node, node_kind::NodeKind},
};

pub(super) struct InspectCtx<'a> {
  /// The tree being inspected, for canvas items' visible regions.
  pub(super) tree: &'a Tree,
  pub(super) window: &'a str,
  pub(super) scale: f32,
  pub(super) query: Option<String>,
  pub(super) role: Option<String>,
  pub(super) max_depth: usize,
  pub(super) max_nodes: usize,
  pub(super) visited: usize,
  pub(super) truncated: bool,
  pub(super) matches: Vec<serde_json::Value>,
  pub(super) records: &'a mut Vec<RefRecord>,
  pub(super) mint: &'a mut dyn FnMut() -> String,
}

impl InspectCtx<'_> {
  /// Whether a search already holds `max_nodes` matches; a further match
  /// marks the result truncated instead of being added.
  pub(super) fn matches_full(&mut self) -> bool {
    let full = self.matches.len() >= self.max_nodes;
    self.truncated |= full;
    full
  }

  /// Whether a `query` or `role` filter is set, so only matches are returned.
  pub(super) fn searching(&self) -> bool {
    self.query.is_some() || self.role.is_some()
  }

  /// Whether a node with this role, name, id and classes passes the filters.
  pub(super) fn matches(&self, role: &str, name: Option<&str>, element_id: Option<&str>, classes: &[String]) -> bool {
    let matches_role = self.role.as_deref().is_none_or(|expected| expected == role);
    let matches_query = self.query.as_ref().is_none_or(|query| {
      name.is_some_and(|name| name.to_lowercase().contains(query))
        || element_id.is_some_and(|id| id.to_lowercase().contains(query))
        || classes.iter().any(|class| class.to_lowercase().contains(query))
    });
    matches_role && matches_query
  }

  /// Keep `value` (with its ancestor `path`) when a query or role filter is set and it matches.
  pub(super) fn record_match(
    &mut self,
    value: &serde_json::Value,
    role: &str,
    name: Option<&str>,
    element_id: Option<&str>,
    classes: &[String],
    path: &[String],
  ) {
    if self.searching() && self.matches(role, name, element_id, classes) {
      if self.matches_full() {
        return;
      }
      let mut match_value = value.clone();
      match_value["path"] = serde_json::json!(path);
      self.matches.push(match_value);
    }
  }
}

pub(super) fn semantic_state(node: &Node) -> serde_json::Value {
  let mut state = serde_json::Map::new();
  if node.style_state.is_focused() {
    state.insert("focused".into(), serde_json::json!(true));
  }
  if node.style_state.is_focus_visible() {
    state.insert("focus_visible".into(), serde_json::json!(true));
  }
  // A control drawn of plain nodes (a design system's checkbox, radio or switch) says whether it is checked.
  if let Some((_, checked)) = node
    .debug_attrs()
    .iter()
    .find(|(key, _)| key.as_ref() == "a11y_checked")
  {
    let checked = match checked.as_ref() {
      "true" => serde_json::json!(true),
      "false" => serde_json::json!(false),
      // "mixed": some of what it stands for is checked.
      other => serde_json::json!(other),
    };
    state.insert("checked".into(), checked);
  }
  // A tab of the design system says whether it is the selected one.
  if let Some((_, selected)) = node
    .debug_attrs()
    .iter()
    .find(|(key, _)| key.as_ref() == "a11y_selected")
  {
    state.insert("selected".into(), serde_json::json!(selected.as_ref() == "true"));
  }
  // A chip of the design system, a button that stays pressed, says whether it is.
  if let Some((_, pressed)) = node
    .debug_attrs()
    .iter()
    .find(|(key, _)| key.as_ref() == "a11y_pressed")
  {
    state.insert("pressed".into(), serde_json::json!(pressed.as_ref() == "true"));
  }
  match node.node_kind() {
    NodeKind::TextInput { state: input, .. } if input.is_masked() => {
      state.insert("value".into(), serde_json::json!(input.caret_source_text()));
      state.insert("masked".into(), serde_json::json!(true));
    }
    // A document is read, and is no field: what it says is its text.
    NodeKind::TextInput { state: input, .. } if input.is_document() => {}
    NodeKind::TextInput { state: input, .. } => {
      state.insert("value".into(), serde_json::json!(input.value()));
    }
    NodeKind::Checkbox { state: checkbox } => {
      state.insert("checked".into(), serde_json::json!(checkbox.is_checked()));
    }
    NodeKind::Slider { state: slider } => {
      state.insert("value".into(), serde_json::json!(slider.value_string()));
    }
    NodeKind::Select { state: select } => {
      let labels = select.labels();
      let selected: Vec<_> = select
        .selected_indices()
        .into_iter()
        .filter_map(|index| labels.get(index).map(|label| label.to_string()))
        .collect();
      state.insert("selected".into(), serde_json::json!(selected));
      state.insert("expanded".into(), serde_json::json!(select.is_open()));
    }
    _ => {}
  }
  serde_json::Value::Object(state)
}

pub(super) fn inspect_node(
  ctx: &mut InspectCtx<'_>,
  node: &Node,
  layout: Option<&LayoutResult>,
  abs: (f32, f32),
  depth: usize,
  path: &[String],
) -> Option<serde_json::Value> {
  // A search looks at every node, at any depth, and keeps `max_nodes` matches; an outline stops at `max_nodes`.
  if !ctx.searching() && ctx.visited >= ctx.max_nodes {
    ctx.truncated = true;
    return None;
  }
  // What says it is nothing to tooling is left out with all it holds.
  if hidden_from_tooling(node) {
    return None;
  }
  ctx.visited += 1;
  let role = semantic_role(node);
  let name = semantic_name(node);
  let element_id = node.element_id().map(str::to_owned);
  let classes: Vec<String> = node.class_list().iter().map(ToString::to_string).collect();
  let attrs = inspection_attrs(node);
  let bounds = layout.map(|layout| {
    [
      (abs.0 * ctx.scale).round(),
      (abs.1 * ctx.scale).round(),
      (layout.size.width * ctx.scale).round(),
      (layout.size.height * ctx.scale).round(),
    ]
  });
  let ref_id = (ctx.mint)();
  let actions = semantic_actions(can_invoke(node), can_hover(node));
  ctx.records.push(RefRecord {
    id: ref_id.clone(),
    window: ctx.window.to_owned(),
    node_id: node.node_id(),
    tag: node.tag_name().to_owned(),
    text: node.inspection_text(),
    role: role.clone(),
    name: name.clone(),
    element_id: element_id.clone(),
    classes: classes.clone(),
    attrs: attrs.clone(),
    bounds,
    interactive: can_invoke(node),
    canvas_item: None,
  });
  let mut value = serde_json::json!({
    "ref": ref_id,
    "role": role,
    "name": name,
    "id": element_id,
    "state": semantic_state(node),
    "actions": actions,
    "bounds": bounds,
  });
  if let Some(description) = semantic_description(node) {
    value["description"] = serde_json::json!(description);
  }
  if !classes.is_empty() {
    value["classes"] = serde_json::json!(classes);
  }
  if !attrs.is_empty() {
    value["attrs"] = serde_json::json!(attrs);
  }

  ctx.record_match(&value, &role, name.as_deref(), element_id.as_deref(), &classes, path);

  let mut child_path = path.to_vec();
  if let Some(label) = name.as_ref().or(element_id.as_ref()) {
    child_path.push(format!("{role} {label:?}"));
  }
  let mut children = Vec::new();
  if depth < ctx.max_depth && !(ctx.searching() && ctx.matches.len() >= ctx.max_nodes) {
    children.extend(canvas_items::inspect_items(ctx, node, &child_path));
    for (index, child) in node.children().iter().enumerate() {
      let child_layout = layout.and_then(|layout| layout.children.get(index));
      let child_abs = child_layout
        .map(|child_layout| (abs.0 + child_layout.offset.x, abs.1 + child_layout.offset.y))
        .unwrap_or(abs);
      if let Some(child) = inspect_node(
        ctx,
        child,
        child_layout.map(|child_layout| child_layout.result.as_ref()),
        child_abs,
        depth + 1,
        &child_path,
      ) {
        children.push(child);
      }
    }
  } else if !node.children().is_empty() {
    ctx.truncated = true;
  }
  if !children.is_empty() {
    value["children"] = serde_json::json!(children);
  }
  Some(value)
}

pub(super) fn inspect_tool(tree: &mut Tree, state: &McpState, args: &serde_json::Value) -> McpToolResult {
  let window = requested_window(args);
  let target = window_tree_mut(tree, &window, state.include_devtools)?;
  target.refresh_dirty_subtrees_settled();
  let root = target
    .root()
    .ok_or_else(|| format!("window {window:?} has no mounted tree"))?;
  let mut records = Vec::new();
  let mut refs = state.shared.refs.lock().unwrap();
  let mut mint = || refs.mint();
  let mut ctx = InspectCtx {
    tree: target,
    window: &window,
    scale: target.scale_factor(),
    query: args
      .get("query")
      .and_then(|value| value.as_str())
      .map(str::to_lowercase),
    role: args.get("role").and_then(|value| value.as_str()).map(str::to_owned),
    // An outline goes 12 deep unless told; a search (`query`, `role`) goes to any depth unless told, so an element
    // deep in a page (a playground's toolbar) is found by its name or id.
    max_depth: args
      .get("max_depth")
      .and_then(|value| value.as_u64())
      .map(|depth| depth.clamp(1, 1000) as usize)
      .unwrap_or(if args.get("query").is_some() || args.get("role").is_some() {
        usize::MAX
      } else {
        12
      }),
    max_nodes: args
      .get("max_nodes")
      .and_then(|value| value.as_u64())
      .unwrap_or(500)
      .clamp(1, 5000) as usize,
    visited: 0,
    truncated: false,
    matches: Vec::new(),
    records: &mut records,
    mint: &mut mint,
  };
  let layout = if target.layout_is_stale() {
    None
  } else {
    target.last_layout()
  };
  let semantic_tree = inspect_node(&mut ctx, root.node, layout, (0.0, 0.0), 0, &[]);
  let searching = ctx.query.is_some() || ctx.role.is_some();
  let result = if searching {
    serde_json::json!({"window": window, "matches": ctx.matches, "truncated": ctx.truncated})
  } else {
    serde_json::json!({"window": window, "tree": semantic_tree, "truncated": ctx.truncated})
  };
  // Ends the ref table borrow held through `mint`.
  drop(ctx);
  refs.replace_window(&window, records);
  Ok(McpToolOutput::Json(result))
}

/// What `lurq_act` came to.
pub(super) enum Act {
  Done(McpToolResult),
  /// The ref's window was rebuilt since its last layout, so its bounds and hit testing are of the tree before:
  /// a frame was asked for, and the call runs again once the window is laid out.
  LayoutStale {
    window: String,
  },
}

/// The error a `lurq_act` meets when its window is still not laid out after waiting for it.
pub(super) const LAYOUT_STALE: &str = "UI changed since the last layout; wait for a frame and inspect again";

pub(super) fn act_tool(tree: &mut Tree, app: &App, state: &McpState, args: &serde_json::Value) -> Act {
  match act_or_stale(tree, app, state, args) {
    Ok(Ok(output)) => Act::Done(Ok(output)),
    Ok(Err(window)) => Act::LayoutStale { window },
    Err(error) => Act::Done(Err(error)),
  }
}

/// `Ok(Err(window))` when the ref's window is not laid out since its tree was rebuilt.
fn act_or_stale(
  tree: &mut Tree,
  app: &App,
  state: &McpState,
  args: &serde_json::Value,
) -> Result<Result<McpToolOutput, String>, String> {
  let ref_id = args
    .get("ref")
    .and_then(|value| value.as_str())
    .ok_or("`ref` is required")?;
  let action = args
    .get("action")
    .and_then(|value| value.as_str())
    .ok_or("`action` is required")?;
  if !matches!(action, "invoke" | "hover") {
    return Err(format!("unsupported semantic action {action:?}"));
  }
  let record = state
    .shared
    .refs
    .lock()
    .unwrap()
    .get(ref_id)
    .cloned()
    .ok_or_else(|| format!("unknown or stale ref {ref_id:?}; call lurq_inspect again"))?;
  {
    let target = window_tree_mut(tree, &record.window, state.include_devtools)?;
    target.refresh_dirty_subtrees_settled();
    let stale = || format!("ref {ref_id:?} no longer resolves to a live element; call lurq_inspect again");
    let node = find_node(target, record.node_id).ok_or_else(stale)?;
    // A canvas item's identity is its registered role and label; it acts
    // through its canvas's handlers.
    let (role, name) = match &record.canvas_item {
      Some(item_id) => canvas_items::item_identity(target, node, item_id).ok_or_else(stale)?,
      None => (semantic_role(node), semantic_name(node)),
    };
    if role != record.role || name != record.name {
      return Err(format!("ref {ref_id:?} changed role or name; call lurq_inspect again"));
    }
    let supported = if action == "invoke" {
      can_invoke(node)
    } else {
      can_hover(node)
    };
    if !supported {
      return Err(format!("ref {ref_id:?} does not support {action}"));
    }
    if target.layout_is_stale() {
      // The pass that lays the rebuilt tree out may not have started yet (a window on lurq's render thread starts
      // one when its swapchain can take the frame): ask for it, and run again after it.
      target.request_redraw();
      return Ok(Err(record.window.clone()));
    }
    let resolved = ResolvedRef {
      window: record.window.clone(),
      node_id: record.node_id,
      canvas_item: record.canvas_item.clone(),
    };
    let [x, y, width, height] = match &record.canvas_item {
      Some(_) => ref_bounds(target, &resolved, ref_id)?,
      None => locate_node(target, record.node_id).ok_or("no layout available yet; wait for a frame before invoking")?,
    };
    if width <= 0.0 || height <= 0.0 {
      return Err(format!("ref {ref_id:?} has no clickable area"));
    }
    if !hits_node(target, node, x + width * 0.5, y + height * 0.5) {
      return Err(format!(
        "ref {ref_id:?} is not hittable at its center; scroll or inspect again"
      ));
    }
  }
  let input = if action == "invoke" { "click" } else { "move" };
  interact_tool(
    tree,
    app,
    state,
    &serde_json::json!({"action": input, "ref": ref_id}),
    None,
  )?;
  Ok(Ok(McpToolOutput::Json(serde_json::json!({
    "dispatched": true,
    "action": action,
    "ref": ref_id,
    "window": record.window,
  }))))
}
