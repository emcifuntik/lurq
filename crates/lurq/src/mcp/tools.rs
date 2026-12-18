//! Built-in tool execution. Everything here runs on the event-loop thread
//! during the shell's drain (or a headless harness's explicit drain), with
//! full `&mut Tree` / `&mut App` access — the same powers and the same
//! no-blocking constraint as event handlers.

#[cfg(test)]
mod abandoned_tests;
#[cfg(test)]
mod act_deferred_tests;
#[cfg(test)]
mod attachments_tests;
mod canvas_items;
#[cfg(test)]
mod drawn_bounds_tests;
pub(crate) mod file_dialogs;
#[cfg(test)]
mod finger_wait_tests;
mod held;
#[cfg(test)]
mod held_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod input_source_tests;
mod inspect;
mod interact;
mod lookup;
mod navigate;
mod pointer;
mod read_tree;
mod resolve;
mod screenshot;
mod semantics;
#[cfg(test)]
mod sensitive_screenshot_tests;
#[cfg(test)]
mod sensitive_tests;
mod set_value;
#[cfg(test)]
mod tests;
mod touch;
#[cfg(test)]
mod touch_tests;
mod wait;
#[cfg(test)]
mod wheel_tests;
mod windows;
#[cfg(test)]
mod windows_tests;

#[cfg(all(test, feature = "canvas"))]
mod canvas_items_tests;
#[cfg(all(test, feature = "canvas"))]
mod canvas_visibility_tests;

pub(crate) use held::{release_all_holds, release_unreachable_holds};
use inspect::{Act, LAYOUT_STALE, act_tool, inspect_tool};
use interact::interact_tool;
use lookup::{find_by_class_tool, find_by_id_tool};
use navigate::navigate_tool;
use pointer::pointer_tool;
pub(crate) use read_tree::format_ref_line;
use read_tree::read_tree_tool;
use screenshot::screenshot_tool;
use set_value::set_value_tool;
use touch::touch_tool;
use wait::wait_tool;
use windows::{menu_json, resize_tool, windows_tool};

use crate::{
  app::{App, Tree},
  mcp::{
    McpDeferredCall, McpState, McpToolCtx,
    registry::{BuiltinTool, ToolKind},
    sessions::SessionId,
    shared::{McpReply, McpRequest, McpToolOutput},
  },
};

/// Times a `lurq_act` runs again for a window still not laid out, and how long it waits in all, before it answers
/// with the stale-layout error as it did.
const DEFERRED_ATTEMPTS: u8 = 5;
const DEFERRED_FOR: std::time::Duration = std::time::Duration::from_secs(2);

pub(crate) fn execute(tree: &mut Tree, app: &mut App, state: &McpState, request: McpRequest) {
  execute_attempt(tree, app, state, request, None);
}

impl McpDeferredCall {
  /// When the call gives up waiting for its window's layout: the loop wakes then, if nothing woke it before (a
  /// window that gets no frame, minimized, still answers).
  pub(crate) fn deadline(&self) -> std::time::Instant {
    self.since + DEFERRED_FOR
  }
}

/// Runs the deferred calls whose window has been laid out since (see [`McpDeferredCall`]); the others wait on.
/// Returns whether any ran.
pub(crate) fn run_deferred(tree: &mut Tree, app: &mut App, state: &McpState) -> bool {
  let mut ran = false;
  for call in std::mem::take(&mut tree.mcp_deferred) {
    if call.request.reply.is_closed() {
      continue;
    }
    // A window gone since answers through the call itself.
    let laid_out = windows::window_tree_mut(tree, &call.window, state.include_devtools)
      .map_or(true, |target| !target.layout_is_stale());
    if !laid_out && call.since.elapsed() < DEFERRED_FOR {
      tree.mcp_deferred.push(call);
      continue;
    }
    ran = true;
    let McpDeferredCall {
      request,
      attempts,
      since,
      ..
    } = call;
    execute_attempt(tree, app, state, request, Some((attempts, since)));
  }
  ran
}

fn execute_attempt(
  tree: &mut Tree,
  app: &mut App,
  state: &McpState,
  request: McpRequest,
  deferred: Option<(u8, std::time::Instant)>,
) {
  let Some(registered) = state.registry.find(&request.tool) else {
    let _ = request.reply.send(Err(format!("unknown tool: {}", request.tool)));
    return;
  };
  // Scopes are runtime-mutable; re-check at execution time, not just listing.
  if !state.shared.is_enabled() || !state.shared.has_scope(&registered.scope) || state.shared.is_denied(&request.tool) {
    let _ = request
      .reply
      .send(Err(format!("tool {} is not currently available", request.tool)));
    return;
  }
  if matches!(registered.kind, ToolKind::Builtin(BuiltinTool::Act)) {
    match act_tool(tree, app, state, &request.args) {
      Act::Done(result) => {
        let _ = request.reply.send(result);
      }
      Act::LayoutStale { window } => {
        let (attempts, since) = deferred.unwrap_or((0, std::time::Instant::now()));
        if attempts + 1 >= DEFERRED_ATTEMPTS || since.elapsed() >= DEFERRED_FOR {
          let _ = request.reply.send(Err(LAYOUT_STALE.into()));
        } else {
          tree.mcp_deferred.push(McpDeferredCall {
            request,
            window,
            attempts: attempts + 1,
            since,
          });
        }
      }
    }
    return;
  }
  let McpRequest {
    tool,
    args,
    reply,
    session,
  } = request;

  match &registered.kind {
    ToolKind::Builtin(builtin) => execute_builtin(*builtin, tree, app, state, args, reply, session),
    ToolKind::Sync(handler) => {
      let mut ctx = McpToolCtx { tree, app };
      let result = handler(&mut ctx, args).map(McpToolOutput::Json);
      let _ = reply.send(result);
    }
    // Async tools run on the server runtime and never cross the channel.
    ToolKind::Async(_) => {
      let _ = reply.send(Err(format!("tool {tool} is async and must not be routed to the app")));
    }
  }
}

fn execute_builtin(
  builtin: BuiltinTool,
  tree: &mut Tree,
  app: &mut App,
  state: &McpState,
  args: serde_json::Value,
  reply: McpReply,
  session: Option<SessionId>,
) {
  let _ = app;
  match builtin {
    BuiltinTool::FileDialogs | BuiltinTool::FileDialogRespond => {
      let _ = reply.send(file_dialogs::execute(builtin, tree, state, &args));
    }
    BuiltinTool::Menu => {
      // The bar as it is shown: with the Edit menu lurq adds to it.
      let model = app.shared.menu.shown();
      let _ = reply.send(Ok(McpToolOutput::Json(serde_json::json!({
        "support": format!("{:?}", app.menu_bar_support()),
        "model": model.as_ref().map(menu_json),
      }))));
    }
    BuiltinTool::Windows => {
      let _ = reply.send(windows_tool(tree, state));
    }
    BuiltinTool::ReadTree => {
      let _ = reply.send(read_tree_tool(tree, state, &args));
    }
    BuiltinTool::Inspect => {
      let _ = reply.send(inspect_tool(tree, state, &args));
    }
    BuiltinTool::FindById => {
      let _ = reply.send(find_by_id_tool(tree, state, &args));
    }
    BuiltinTool::FindByClass => {
      let _ = reply.send(find_by_class_tool(tree, state, &args));
    }
    BuiltinTool::Screenshot => screenshot_tool(tree, state, &args, reply),
    BuiltinTool::Wait => wait_tool(tree, state, &args, reply),
    BuiltinTool::Interact => {
      let _ = reply.send(interact_tool(tree, app, state, &args, session));
    }
    // Run by `execute_attempt`, which defers it while its window is not laid out.
    BuiltinTool::Act => {
      let _ = reply.send(Err("lurq_act runs through execute".into()));
    }
    BuiltinTool::SetValue => {
      let _ = reply.send(set_value_tool(tree, state, &args));
    }
    BuiltinTool::Resize => resize_tool(tree, state, &args, reply),
    BuiltinTool::Touch => {
      let _ = reply.send(touch_tool(tree, state, &args));
    }
    BuiltinTool::Pointer => {
      let _ = reply.send(pointer_tool(app, &args));
    }
    BuiltinTool::Navigate => {
      let _ = reply.send(navigate_tool(state, &args));
    }
    // Served on the server thread; never routed here.
    BuiltinTool::Find
    | BuiltinTool::Logs
    | BuiltinTool::ProfileStart
    | BuiltinTool::ProfileRead
    | BuiltinTool::ProfileEnd => {
      let _ = reply.send(Err("this tool is served without an app roundtrip".into()));
    }
  }
}
