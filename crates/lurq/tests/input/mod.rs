mod text {
  mod copy;
  mod direction;
  mod highlights;
  mod ligatures;
  mod scrollbar_lane;
  mod selectable;
}

mod clipboard_content;
mod edit_commands;
mod key_capture;
mod text_composer;
mod keys_first;
mod paste;

mod synthetic {
  mod injection;
}

mod select {
  mod interaction;
  mod keyboard;
  mod rerender;
  mod style;
}

mod text_input {
  mod autofill;
  mod basic_layout;
  mod caret_after_focus_moves;
  mod caret_told;
  mod clipped_paint;
  mod controller;
  mod controller_focus;
  mod copy_selection;
  mod direction;
  mod editing;
  mod empty_value;
  mod focus;
  mod ime;
  mod kept_selection;
  mod letter_spacing;
  mod line_metrics;
  mod marks;
  mod masked_editing;
  mod mode_rerender;
  mod overflow_anchor;
  mod preserves_editing_state_across_render;
  mod renders_caret;
  mod scroll_presentation;
  mod scroll_tokens;
  mod scroll_wheel;
  mod scrollbar_edge;
  mod scrollbar_lane;
  mod scrollbar_visibility;
  mod soft_wrap_selection;
  mod style;
  #[cfg(feature = "markdown")]
  mod styled;
  mod theme_caret;
  mod token_chips;
  mod tokens;
  mod trailing_break;
  mod typing_updates_value;
  mod vertical_rows;
}

// The engine's checkbox node, deprecated for apps in favour of `ui::Checkbox`, is still the engine's: its tests stay.
#[allow(deprecated)]
mod checkbox {
  mod double_toggle;
  mod keyboard_toggle;
  mod renders_style;
  mod toggles_on_click;
}

#[cfg(feature = "form")]
mod forms {
  mod async_submit;
  mod compound;
  mod control;
  mod enter_submits;
  mod form_data;
  mod logical_wrapper;
  mod prefill;
  mod range_slider;
  mod rerender;
  mod state;
  mod submit_button;
  mod tab_navigation;
  mod validation;
}

mod slider {
  mod avoids_unchanged_updates;
  mod clamps_min_max;
  mod direction;
  mod drag_updates_value;
  mod keyboard_update;
  mod keys;
  mod on_change;
  mod range;
  mod renders_thumb;
  mod suppresses_parent_click;
  mod updates_from_click;
  mod vertical;
}

mod pointer {
  mod a_finger_beside;
  mod a_finger_shows_no_focus_ring;
  mod a_finger_that_travels;
  mod edge_between_rows;
  mod leaves_during_a_fade;
  mod modifiers;
  mod native_window_gesture;
}

mod control_fill;
mod disabled;
mod focus_follows;
mod focus_on_press;
mod focus_visible;
mod focused_style;
mod interaction_group;
mod key_scroll;
mod scroll_into_view;
mod tab_order;
