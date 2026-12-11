//! Deep selection through the web host's shared press and hover bridges.

use super::WidgetHost;
use op_editor_core::{EditorState, NodeId};

const W: f32 = 1440.0;
const H: f32 = 900.0;
const DOCUMENT: &str = r#"{"version":"1.0.0","children":[
  {"type":"frame","id":"board","name":"Board","x":400,"y":100,"width":300,"height":260,
   "children":[
    {"type":"frame","id":"group","x":20,"y":20,"width":240,"height":220,
     "children":[
      {"type":"frame","id":"parent","x":20,"y":20,"width":180,"height":180,
       "children":[
        {"type":"text","id":"label","x":20,"y":20,"width":100,"height":30,
         "content":"Deep text","fontSize":16},
        {"type":"rectangle","id":"photo","x":20,"y":70,"width":100,"height":60,
         "fill":[{"type":"image","url":"asset.png","mode":"crop",
          "originalSize":{"width":200,"height":60}}]}
       ]}
     ]}
   ]},
  {"type":"rectangle","id":"other","x":800,"y":100,"width":50,"height":50}
]}"#;

fn host() -> WidgetHost {
    let mut host = WidgetHost::new();
    host.editor_state =
        EditorState::from_document(jian_ops_schema::load_str(DOCUMENT).unwrap().value);
    host.editor_state_dirty = true;
    host.last_viewport_w = W;
    host.last_viewport_h = H;
    host.refresh_layout_scene();
    host
}

fn point(host: &WidgetHost, y: f32) -> (f32, f32) {
    let (left, top, _, _) = host.canvas_region(W, H);
    (left + 480.0, top + y)
}

fn click(host: &mut WidgetHost, y: f32, time: u64) {
    let (x, y) = point(host, y);
    host.set_now_ms(time);
    assert!(host.apply_press(x, y, W, H));
    host.apply_release_with_viewport(W, H);
}

#[test]
fn deep_selection_uses_parent_scope_and_clears_double_click_tracking() {
    let mut host = host();
    host.set_modifier_deep_select(true);
    click(&mut host, 175.0, 1_000);
    click(&mut host, 175.0, 1_100);
    assert_eq!(host.editor_state.selection.anchor, NodeId::new("label"));
    assert_eq!(
        host.editor_state.editor_ui.entered_container,
        Some(NodeId::new("parent"))
    );
    assert_eq!(host.editor_state.editor_ui.last_canvas_click, None);
    assert_eq!(host.editor_state.ui.text_editing, None);
    host.set_modifier_deep_select(false);
    click(&mut host, 175.0, 1_200);
    assert_eq!(host.editor_state.selection.anchor, NodeId::new("label"));
    assert_eq!(host.editor_state.ui.text_editing, None);
}

#[test]
fn deep_double_click_does_not_start_image_crop_editing() {
    let mut host = host();
    host.set_modifier_deep_select(true);
    click(&mut host, 235.0, 1_000);
    assert!(host.editor_state.can_edit_selected_image_crop());
    click(&mut host, 235.0, 1_100);
    assert_eq!(host.editor_state.selection.anchor, NodeId::new("photo"));
    assert_eq!(host.editor_state.editor_ui.image_crop_editing, None);
    assert!(host.image_crop_drag.is_none());
}

#[test]
fn shift_deep_selection_toggles_membership_without_entering_parent_scope() {
    let mut host = host();
    host.editor_state.set_single_selection(NodeId::new("other"));
    host.set_modifier_deep_select(true);
    host.set_modifier_shift(true);
    click(&mut host, 175.0, 1_000);
    assert!(host.editor_state.is_selected(&NodeId::new("other")));
    assert!(host.editor_state.is_selected(&NodeId::new("label")));
    assert_eq!(host.editor_state.editor_ui.entered_container, None);
    click(&mut host, 175.0, 1_100);
    assert_eq!(host.editor_state.selection.anchor, NodeId::new("other"));
    assert_eq!(host.editor_state.selection_count(), 1);
    assert!(host.node_drag.is_none());
}

#[test]
fn modifier_changes_refresh_stationary_hover_and_preserve_frame_labels() {
    let mut host = host();
    let (x, y) = point(&host, 175.0);
    host.apply_cursor_move(x, y);
    assert_eq!(
        host.editor_state.editor_ui.canvas_hover_node,
        Some(NodeId::new("group"))
    );
    assert!(host.set_modifier_deep_select(true));
    host.refresh_modifier_hover();
    assert_eq!(
        host.editor_state.editor_ui.canvas_hover_node,
        Some(NodeId::new("label"))
    );
    host.set_modifier_deep_select(false);
    host.refresh_modifier_hover();
    assert_eq!(
        host.editor_state.editor_ui.canvas_hover_node,
        Some(NodeId::new("group"))
    );
    host.set_modifier_deep_select(true);
    let (left, top, _, _) = host.canvas_region(W, H);
    host.apply_cursor_move(left + 410.0, top + 81.0);
    assert_eq!(
        host.editor_state.editor_ui.canvas_hover_node,
        Some(NodeId::new("board"))
    );
}
