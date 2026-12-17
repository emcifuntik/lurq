//! A pass whose frame the render thread draws: its sample waits for the frame, and then has the frame's spans, its
//! render profile and its own present, and the inputs it answers are presented by it.
use std::time::Duration;

use super::{producer::WindowProfiler, *};
use crate::{
  app::{PassReport, profile_types::RenderProfile},
  time::Instant,
};

const REFRESH: Duration = Duration::from_millis(16);

fn report() -> PassReport {
  PassReport {
    required: true,
    rendered: true,
    ..Default::default()
  }
}

fn passes(report: &ProfileReport) -> Vec<PassSample> {
  report
    .samples
    .iter()
    .filter_map(|sample| match &sample.data {
      SampleData::Pass(pass) => Some(pass.clone()),
      _ => None,
    })
    .collect()
}

/// Draws the frame of the pass `context` was made for, as the render thread does, with `profile`.
fn draw(context: &ProfileContext, rendered: bool, profile: Option<RenderProfile>) {
  let scope = context.begin_render();
  {
    let _encode = context.phase(Phase::RenderEncode);
    std::thread::sleep(Duration::from_millis(2));
  }
  scope.finish(rendered, profile);
}

#[test]
fn a_frame_drawn_after_its_pass_ended_gives_the_pass_its_spans_and_present() {
  let mut producer = WindowProfiler::new();
  producer.set_refresh_interval(Some(REFRESH));
  let handle = producer.handle();
  let id = handle.start_recording(Default::default()).unwrap().id;

  // An input asks for the frame.
  producer.stamp_input(Some(Instant::now()));
  let input = producer.input(InputKind::Pointer);
  producer.end_input(input, true);

  let (started, guard) = producer.begin_pass(1);
  let context = producer.context.for_render_thread();
  producer.render_deferred();
  producer.finish_pass(started, &report(), "wgpu", Some(&FrameProfile::default()));
  drop(guard);
  assert!(
    passes(&handle.read(id).unwrap()).is_empty(),
    "the pass waits for its frame"
  );

  let before = Instant::now();
  draw(
    &context,
    true,
    Some(RenderProfile {
      encode: Duration::from_millis(2),
      ..Default::default()
    }),
  );
  let report = handle.end(id).unwrap();
  let passes = passes(&report);
  assert_eq!(passes.len(), 1);
  let pass = &passes[0];
  assert_eq!(pass.frame_id, Some(1));
  assert!(pass.rendered);
  let present = pass.present.expect("the frame's own present");
  assert!(
    present.presented_ms >= handle.millis(before),
    "timed when the render thread presented it"
  );
  let frame = pass.frame.as_ref().unwrap();
  assert!(frame.render_profile_available);
  assert_eq!(frame.render.encode, Duration::from_millis(2));
  let phases: Vec<_> = pass.render_spans.iter().map(|span| (span.phase, span.depth)).collect();
  assert_eq!(phases, [(Phase::Render, 0), (Phase::RenderEncode, 1)]);
  assert!(
    pass.spans.iter().all(|span| span.phase != Phase::RenderEncode),
    "the render thread's phases are not the pass's"
  );

  let input = report
    .samples
    .iter()
    .find_map(|sample| match &sample.data {
      SampleData::InputDispatch(input) => Some(input.clone()),
      _ => None,
    })
    .expect("the input's sample");
  assert_eq!(
    input.presented_frame_id,
    Some(1),
    "the frame that answers it presents it"
  );
  assert!(input.input_to_present.is_some());
}

#[test]
fn a_frame_drawn_before_its_pass_ended_waits_for_the_pass() {
  let producer_and = || {
    let mut producer = WindowProfiler::new();
    producer.set_refresh_interval(Some(REFRESH));
    producer
  };
  let mut producer = producer_and();
  let handle = producer.handle();
  let id = handle.start_recording(Default::default()).unwrap().id;
  let (started, guard) = producer.begin_pass(7);
  let context = producer.context.for_render_thread();
  // A frame of a new size: drawn while the pass waits for it.
  draw(&context, true, None);
  producer.render_deferred();
  producer.finish_pass(started, &report(), "wgpu", Some(&FrameProfile::default()));
  drop(guard);
  let passes = passes(&handle.end(id).unwrap());
  assert_eq!(passes.len(), 1);
  assert_eq!(passes[0].frame_id, Some(7));
  assert!(passes[0].present.is_some());
  assert_eq!(
    passes[0].render_spans.first().map(|span| span.phase),
    Some(Phase::Render)
  );
}

#[test]
fn a_frame_the_render_thread_could_not_draw_leaves_its_pass_unrendered() {
  let mut producer = WindowProfiler::new();
  let handle = producer.handle();
  let id = handle.start_recording(Default::default()).unwrap().id;
  let (started, guard) = producer.begin_pass(3);
  let context = producer.context.for_render_thread();
  producer.render_deferred();
  producer.finish_pass(started, &report(), "wgpu", Some(&FrameProfile::default()));
  drop(guard);
  draw(&context, false, None);
  let passes = passes(&handle.end(id).unwrap());
  assert_eq!(passes.len(), 1);
  assert!(!passes[0].rendered);
  assert_eq!(passes[0].frame_id, None);
  assert!(passes[0].present.is_none());
}

#[test]
fn an_input_dispatched_while_the_frame_is_drawn_waits_for_the_next() {
  let mut producer = WindowProfiler::new();
  let handle = producer.handle();
  let id = handle.start_recording(Default::default()).unwrap().id;
  let dispatch = |producer: &mut WindowProfiler| {
    producer.stamp_input(Some(Instant::now()));
    let input = producer.input(InputKind::Keyboard);
    producer.end_input(input, true);
  };
  dispatch(&mut producer);
  let (started, guard) = producer.begin_pass(1);
  let context = producer.context.for_render_thread();
  producer.render_deferred();
  producer.finish_pass(started, &report(), "wgpu", Some(&FrameProfile::default()));
  drop(guard);
  // The next key comes while frame 1 is drawn: frame 1 shows nothing of it.
  dispatch(&mut producer);
  draw(&context, true, None);
  let (started, guard) = producer.begin_pass(2);
  let context = producer.context.for_render_thread();
  producer.render_deferred();
  producer.finish_pass(started, &report(), "wgpu", Some(&FrameProfile::default()));
  drop(guard);
  draw(&context, true, None);
  let report = handle.end(id).unwrap();
  let mut inputs: Vec<_> = report
    .samples
    .iter()
    .filter_map(|sample| match &sample.data {
      SampleData::InputDispatch(input) => Some((input.interaction_id, input.presented_frame_id)),
      _ => None,
    })
    .collect();
  inputs.sort();
  assert_eq!(
    inputs.iter().map(|(_, frame)| *frame).collect::<Vec<_>>(),
    [Some(1), Some(2)]
  );
}
