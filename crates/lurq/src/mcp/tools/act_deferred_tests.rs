//! `lurq_act` on a window whose tree was rebuilt since its last layout waits for the layout, then acts.

use std::sync::{
  Arc,
  atomic::{AtomicUsize, Ordering},
};

use parking_lot::Mutex;

use super::{
  LAYOUT_STALE, execute, run_deferred,
  tests::{TestSurface, state},
};
use crate::{
  app::{
    App, Tree,
    component::{Component, DevtoolsInspectable},
    ctx::Ctx,
  },
  components::{Button, Column, Text},
  core::Signal,
  mcp::shared::{McpRequest, McpToolOutput, McpToolResult},
  node::Element,
};

/// Hands the component's signal and its button's clicks out to the test.
#[derive(Clone, Default)]
struct Probe {
  label: Arc<Mutex<Option<Signal<u32>>>>,
  clicks: Arc<AtomicUsize>,
}
impl PartialEq for Probe {
  fn eq(&self, other: &Self) -> bool {
    Arc::ptr_eq(&self.label, &other.label)
  }
}
impl DevtoolsInspectable for Probe {}

/// A button that saves, and a line that a signal rebuilds.
struct Form {
  count: Signal<u32>,
  clicks: Arc<AtomicUsize>,
}

impl Component for Form {
  type Props = Probe;

  fn create(ctx: &mut Ctx) -> Self {
    let count = ctx.signal(0_u32);
    let probe = ctx.props::<Probe>();
    *probe.label.lock() = Some(count.clone());
    Self {
      count,
      clicks: probe.clicks.clone(),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    let clicks = self.clicks.clone();
    Column::new()
      .child(Button::new("Save").id("save").on_click(move |_| {
        clicks.fetch_add(1, Ordering::SeqCst);
      }))
      .child(Text::new(&format!("{} changes", self.count.get())))
  }
}

/// The root, with the form as a component of its own: its signal rebuilds the form's subtree alone, between passes,
/// as an app's state does when it changes under a call.
struct Shell {
  probe: Probe,
}

impl Component for Shell {
  type Props = Probe;

  fn create(ctx: &mut Ctx) -> Self {
    Self {
      probe: ctx.props::<Probe>().clone(),
    }
  }

  fn render(&self, _ctx: &mut Ctx) -> impl Into<Element> {
    Column::new().child(Element::component::<Form>(self.probe.clone()))
  }
}

fn mounted() -> (Tree, App, Probe, Signal<u32>) {
  let probe = Probe::default();
  let mut tree = Tree::new();
  let mut app = App::new();
  tree.resize(400, 200);
  tree.mount_root::<Shell>(&mut app, probe.clone());
  tree.pass(&mut app, &TestSurface);
  let count = probe.label.lock().clone().expect("the component made its signal");
  (tree, app, probe, count)
}

fn save_ref(tree: &mut Tree, app: &mut App, state: &crate::mcp::McpState) -> String {
  let found = super::tests::json(super::tests::call(
    tree,
    app,
    state,
    "lurq_inspect",
    serde_json::json!({"query": "save", "role": "button"}),
  ));
  found["matches"][0]["ref"].as_str().unwrap().to_owned()
}

fn act(
  tree: &mut Tree,
  app: &mut App,
  state: &crate::mcp::McpState,
  ref_id: &str,
) -> tokio::sync::oneshot::Receiver<McpToolResult> {
  let (reply, answer) = tokio::sync::oneshot::channel();
  execute(
    tree,
    app,
    state,
    McpRequest {
      tool: "lurq_act".into(),
      args: serde_json::json!({"ref": ref_id, "action": "invoke"}),
      reply,
      session: None,
    },
  );
  answer
}

#[test]
fn an_act_on_a_tree_rebuilt_since_its_layout_waits_for_the_layout_and_then_acts() {
  let (mut tree, mut app, probe, count) = mounted();
  let state = state();
  let ref_id = save_ref(&mut tree, &mut app, &state);

  // Something the window shows changed after the call's inspect, and no pass has laid it out yet: what a window
  // on the render thread meets while its swapchain cannot take a frame.
  count.set(1);
  let mut answer = act(&mut tree, &mut app, &state, &ref_id);
  assert!(answer.try_recv().is_err(), "no answer before the layout");
  assert_eq!(tree.mcp_deferred.len(), 1);
  assert!(tree.needs_redraw(), "the act asked for the frame it waits for");
  assert_eq!(probe.clicks.load(Ordering::SeqCst), 0);

  // Until a pass lays the window out, a drain leaves it waiting.
  assert!(!run_deferred(&mut tree, &mut app, &state));
  assert_eq!(tree.mcp_deferred.len(), 1);

  tree.pass(&mut app, &TestSurface);
  assert!(run_deferred(&mut tree, &mut app, &state));
  match answer.try_recv().expect("answered after the layout") {
    Ok(McpToolOutput::Json(value)) => assert_eq!(value["dispatched"], true),
    Ok(_) => panic!("expected JSON"),
    Err(error) => panic!("{error}"),
  }
  assert_eq!(probe.clicks.load(Ordering::SeqCst), 1);
  assert!(tree.mcp_deferred.is_empty());
}

#[test]
fn an_act_whose_window_is_rebuilt_before_every_layout_gives_up_with_the_stale_layout_error() {
  let (mut tree, mut app, probe, count) = mounted();
  let state = state();
  let ref_id = save_ref(&mut tree, &mut app, &state);

  count.set(1);
  let mut answer = act(&mut tree, &mut app, &state, &ref_id);
  let mut result = None;
  for _ in 0..10 {
    tree.pass(&mut app, &TestSurface);
    // Rebuilt again before the act runs again.
    count.set(count.get() + 1);
    run_deferred(&mut tree, &mut app, &state);
    if let Ok(answered) = answer.try_recv() {
      result = Some(answered);
      break;
    }
  }
  let result = result.expect("the act gave up within its attempts");
  assert_eq!(result.err().as_deref(), Some(LAYOUT_STALE));
  assert_eq!(
    probe.clicks.load(Ordering::SeqCst),
    0,
    "nothing was clicked on a layout of another tree"
  );
  assert!(tree.mcp_deferred.is_empty());
}

fn act_request(ref_id: &str) -> (McpRequest, tokio::sync::oneshot::Receiver<McpToolResult>) {
  let (reply, answer) = tokio::sync::oneshot::channel();
  (
    McpRequest {
      tool: "lurq_act".into(),
      args: serde_json::json!({"ref": ref_id, "action": "invoke"}),
      reply,
      session: None,
    },
    answer,
  )
}

#[test]
fn a_call_sent_after_a_deferred_act_waits_for_it_and_the_loop_wakes_at_its_deadline() {
  let (mut tree, mut app, probe, count) = mounted();
  let mut state = state();
  let ref_id = save_ref(&mut tree, &mut app, &state);
  let (sender, receiver) = std::sync::mpsc::channel();
  state.receiver = receiver;
  tree.mcp = Some(Box::new(state));

  count.set(1);
  let (first, mut first_answer) = act_request(&ref_id);
  let (second, mut second_answer) = act_request(&ref_id);
  sender.send(first).unwrap();
  sender.send(second).unwrap();
  let sent = std::time::Instant::now();
  tree.drain_mcp_requests(&mut app);
  assert!(first_answer.try_recv().is_err(), "the first waits for the layout");
  assert!(
    second_answer.try_recv().is_err(),
    "the second waits behind it, in the order they were sent"
  );
  assert_eq!(tree.mcp_deferred.len(), 1);

  // A window that gets no frame still answers: the loop wakes at the act's deadline.
  let deadline = tree.next_timer_at().expect("a wake at the deferred act's deadline");
  assert!(deadline <= sent + std::time::Duration::from_secs(2) + std::time::Duration::from_millis(100));

  tree.pass(&mut app, &TestSurface);
  tree.drain_mcp_requests(&mut app);
  assert!(first_answer.try_recv().expect("answered after the layout").is_ok());
  assert!(second_answer.try_recv().expect("answered after the first").is_ok());
  assert_eq!(probe.clicks.load(Ordering::SeqCst), 2);
  assert!(tree.next_timer_at().is_none());
}
