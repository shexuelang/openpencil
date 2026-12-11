use super::*;
use crate::test_support::{rect, state_with};
use crate::{ui_draft::ColorTarget, NodeId};

fn selected() -> EditorState {
    let mut state = state_with(vec![rect("a", "a", 0.0, 0.0, 20.0, 20.0)]);
    state.set_single_selection(NodeId::new("a"));
    state.set_selected_color(true, "#12345680");
    state.open_color_picker(ColorTarget::Fill, 100.0);
    state
}

#[test]
fn independent_transaction_preserves_alpha_and_does_not_double_commit() {
    let mut state = selected();
    let request = state.begin_canvas_eyedropper().unwrap();
    assert_eq!(state.complete_eyedropper(request, Srgb(3, 5, 7)), Ok(true));
    assert_eq!(
        crate::fills::first_solid_fill_hex(state.selected_node().unwrap()),
        Some("#03050780")
    );
    assert_eq!(state.history.past.len(), 1);
    state.close_color_picker();
    assert_eq!(state.history.past.len(), 1);
    assert!(state.undo());
    assert_eq!(
        crate::fills::first_solid_fill_hex(state.selected_node().unwrap()),
        Some("#12345680")
    );
    assert!(state.redo());
    assert_eq!(
        crate::fills::first_solid_fill_hex(state.selected_node().unwrap()),
        Some("#03050780")
    );
}

#[test]
fn cancel_and_same_rgb_preserve_redo_and_bindings() {
    let mut state = selected();
    state.commit_history();
    state.set_selected_color(true, "#ffffff");
    state.undo();
    state.close_color_picker();
    state.open_color_picker(ColorTarget::Fill, 100.0);
    let request = state.begin_canvas_eyedropper().unwrap();
    assert_eq!(
        state.complete_eyedropper(request, Srgb(0x12, 0x34, 0x56)),
        Ok(false)
    );
    assert_eq!(state.history.future.len(), 1);
    let baseline = state.snapshot_for_history();
    state.begin_canvas_eyedropper().unwrap();
    state.cancel_eyedropper();
    assert_eq!(baseline, state.snapshot_for_history());
    assert_eq!(state.history.future.len(), 1);
}

#[test]
fn moved_selection_cannot_revive_old_request() {
    let mut state = selected();
    let request = state.begin_canvas_eyedropper().unwrap();
    state.clear_selection();
    state.set_single_selection(NodeId::new("a"));
    assert_eq!(
        state.complete_eyedropper(request, Srgb(1, 2, 3)),
        Err(SampleError::StaleTarget)
    );
    assert!(state.history.past.is_empty());
}

#[test]
fn close_and_reopen_cannot_revive_request() {
    let mut state = selected();
    let old = state.begin_canvas_eyedropper().unwrap();
    state.close_color_picker();
    state.open_color_picker(ColorTarget::Fill, 100.0);
    let new = state.begin_canvas_eyedropper().unwrap();
    assert_ne!(old, new);
    assert_eq!(
        state.complete_eyedropper(old, Srgb(1, 2, 3)),
        Err(SampleError::StaleTarget)
    );
    assert_eq!(state.eyedropper_request(), Some(new));
}

#[test]
fn failed_old_request_does_not_cancel_new_session() {
    let mut state = selected();
    let old = state.begin_canvas_eyedropper().unwrap();
    let new = state.begin_canvas_eyedropper().unwrap();
    state.fail_eyedropper(old, SampleError::ReadbackFailed);
    assert_eq!(state.eyedropper_request(), Some(new));
    assert_eq!(state.ui.eyedropper.error, None);
}

#[test]
fn readback_failure_preserves_document_history_and_picker() {
    let mut state = selected();
    let baseline = state.snapshot_for_history();
    let request = state.begin_canvas_eyedropper().unwrap();
    state.fail_eyedropper(request, SampleError::ReadbackFailed);
    assert_eq!(state.snapshot_for_history(), baseline);
    assert!(state.history.past.is_empty());
    assert!(state.ui.color_picker.is_some());
    assert_eq!(state.eyedropper_request(), None);
    assert_eq!(state.ui.eyedropper.error, Some(SampleError::ReadbackFailed));
}

#[test]
fn viewport_theme_and_lock_changes_invalidate_sampling() {
    for change in 0..3 {
        let mut state = selected();
        let request = state.begin_canvas_eyedropper().unwrap();
        match change {
            0 => state.viewport.pan_x += 1.0,
            1 => {
                state
                    .ui
                    .variables
                    .active_theme
                    .insert("mode".into(), "dark".into());
            }
            _ => {
                state.toggle_node_locked(&NodeId::new("a"));
            }
        }
        let changed = state.snapshot_for_history();
        assert!(!state.eyedropper_is_current(request));
        assert_eq!(
            state.complete_eyedropper(request, Srgb(1, 2, 3)),
            Err(SampleError::StaleTarget)
        );
        assert_eq!(state.snapshot_for_history(), changed);
        assert!(state.history.past.is_empty());
    }
}

#[test]
fn untracked_document_change_is_rejected_without_rollback() {
    let mut state = selected();
    let request = state.begin_canvas_eyedropper().unwrap();
    state.set_selected_color(true, "#ffffff");
    assert_eq!(
        state.complete_eyedropper(request, Srgb(1, 2, 3)),
        Err(SampleError::StaleTarget)
    );
    assert_eq!(
        crate::fills::first_solid_fill_hex(state.selected_node().unwrap()),
        Some("#ffffff")
    );
}

#[test]
fn only_exact_fill_index_is_modified() {
    let mut state = selected();
    let node =
        crate::walkers::find_node_mut(state.active_children_mut(), &NodeId::new("a")).unwrap();
    crate::fills::add_fill(node);
    crate::fills::set_fill_hex_at(node, 1, "#aabbcc40");
    state.open_color_picker_for_fill(ColorTarget::Fill, 1, 100.0);
    let request = state.begin_canvas_eyedropper().unwrap();
    assert_eq!(state.complete_eyedropper(request, Srgb(2, 4, 6)), Ok(true));
    let fills = crate::fills::node_fills(state.selected_node().unwrap()).unwrap();
    assert!(
        matches!(&fills[0], jian_ops_schema::style::PenFill::Solid(b) if b.color == "#12345680")
    );
    assert!(
        matches!(&fills[1], jian_ops_schema::style::PenFill::Solid(b) if b.color == "#02040640")
    );
}

#[test]
fn refuses_non_solid_fill_without_creating_a_paint() {
    let mut state = selected();
    state.set_selected_fill_type(crate::editor_ui_state::FillType::LinearGradient);
    state.open_color_picker(ColorTarget::Fill, 100.0);
    let before = state.doc.clone();
    assert_eq!(
        state.begin_canvas_eyedropper(),
        Err(SampleError::UnsupportedTarget)
    );
    assert_eq!(state.doc, before);
}

#[test]
fn literal_write_detaches_only_target_binding_and_undo_restores_cache() {
    use jian_ops_schema::variable::{VariableKind, VariableScalar};
    let mut state = selected();
    state.create_variable(
        "brand",
        VariableKind::Color,
        VariableScalar::Str("#12345680".into()),
    );
    state.bind_selected_color_variable(ColorTarget::Fill, "brand");
    state.open_color_picker(ColorTarget::Fill, 100.0);
    let request = state.begin_canvas_eyedropper().unwrap();
    assert_eq!(
        state.complete_eyedropper(request, Srgb(0x12, 0x34, 0x56)),
        Ok(false)
    );
    assert_eq!(
        state.selected_color_variable_name(ColorTarget::Fill),
        Some("brand")
    );
    let request = state.begin_canvas_eyedropper().unwrap();
    state.complete_eyedropper(request, Srgb(1, 2, 3)).unwrap();
    assert!(!state.ui.variables.fill_refs.contains_key(&NodeId::new("a")));
    assert_eq!(
        crate::fills::first_solid_fill_hex(state.selected_node().unwrap()),
        Some("#01020380")
    );
    assert_eq!(
        state.resolve_color_variable_hex("brand").as_deref(),
        Some("#12345680")
    );
    state.undo();
    assert_eq!(
        state
            .ui
            .variables
            .fill_refs
            .get(&NodeId::new("a"))
            .map(String::as_str),
        Some("brand")
    );
}
