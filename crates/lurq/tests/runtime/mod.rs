mod app_lifetime;
mod click;
mod cursor;
mod declared_component;
mod double_click;
mod drag;
mod drag_autoscroll;
mod dropdown_switch;
mod dropdown_trigger;
mod element_lookup {
  mod by_class;
  mod by_id;
  mod mutates_rect;
  mod mutation;
  mod synthetic_click;
  mod transient_mutation;
  mod typed_interaction;
}
mod element_ref_interaction;
#[cfg(feature = "form")]
mod focus_reconciliation;
mod futures {
  mod created_in_create;
  mod future_action_restarts_from_state_watch;
  mod future_action_runs_on_run;
  mod future_resolves;
  mod future_restarts_on_deps_change;
  mod outcome;
  mod run_if_idle;
  #[cfg(feature = "tokio")]
  mod tokio_future_action_uses_runtime;
  #[cfg(feature = "tokio")]
  mod tokio_future_uses_runtime;
  #[cfg(feature = "tokio")]
  mod tokio_tasks;
}
mod gesture_through_rebuild;
mod headless_pass;
mod hidden_overlay;
mod hover_after_scroll;
mod hover_drawn_after_wheel;
mod hover_frames;
mod input_after_rebuild;
mod input_source;
mod one_component_rebuilt;
mod repair_beside_rewritten_text;
mod skipped_subtrees;
// `Tree::set_canvas_waker` stands in for the shell's event-loop waker.
#[cfg(feature = "canvas")]
mod loop_wake {
  mod local_future_wakes_loop;
  mod signal_set_wakes_loop;
  mod timer_start_wakes_loop;
  #[cfg(feature = "tokio")]
  mod tokio_work_wakes_loop;
}
mod history_swipe;
mod middle_autoscroll;
mod modal_kept;
mod modal_resize;
mod mouse_leave;
mod navigation;
mod navigation_chrome;
mod nested_paging;
mod nested_wheel_scroll;
mod outside_press;
mod overlay;
mod pager;
mod pass_report;
mod perf_overlay;
mod rect_observers;
#[cfg(feature = "image")]
mod render_order;
mod room_before_paint;
mod rounded_clip_hits;
mod scroll_axis_dominance;
mod scroll_direction;
mod scroll_handler_redraw;
mod scroll_rest;
mod scroll_state;
mod scrollbar_hits;
mod scrollbar_on_hover;
mod share;
mod slot_children_fresh;
mod smooth_wheel_scroll;
mod stack_depth;
mod system_appearance;
mod text_reflow;
mod text_scale_wrap;
mod text_shadow;
mod two_axis_finger;
mod visibility;
mod timers {
  mod all_due_timers_fire;
  mod interval_repeats_until_stopped;
  mod only_changes_request_a_pass;
  mod signal_update_rerenders;
  mod timeout_fires_once;
  mod timeout_restart_replaces_pending_fire;
}
mod wheel_handler;
mod window_controls;
