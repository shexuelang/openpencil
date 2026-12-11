use super::*;
use crate::ui_draft::ColorTarget;
use crate::NodeId;

fn fixture(src: &str, id: &str) -> EditorState {
    let doc = jian_ops_schema::load_str(src).expect("fixture").value;
    let mut state = EditorState::from_document(doc);
    state.set_single_selection(NodeId::new(id));
    state
}

#[test]
fn instance_root_and_virtual_child_write_overrides_not_master() {
    let src = r##"{"version":"1.0.0","children":[
      {"type":"frame","id":"master","reusable":true,"width":100,"height":100,
       "fill":[{"type":"solid","color":"#12345680"}],"children":[
         {"type":"rectangle","id":"child","width":20,"height":20,"fill":[{"type":"solid","color":"#12345680"}]}]},
      {"type":"ref","id":"inst","ref":"master"}
    ]}"##;
    for id in ["inst", "inst__child"] {
        let mut state = fixture(src, id);
        assert!(state.open_color_picker(ColorTarget::Fill, 100.0));
        let before = state.doc.clone();
        let request = state.begin_canvas_eyedropper().unwrap();
        assert_eq!(state.complete_eyedropper(request, Srgb(1, 2, 3)), Ok(true));
        let master =
            crate::walkers::find_node(state.active_children(), &NodeId::new("master")).unwrap();
        assert_eq!(
            crate::fills::first_solid_fill_hex(master),
            Some("#12345680")
        );
        let instance =
            crate::walkers::find_node(state.active_children(), &NodeId::new("inst")).unwrap();
        assert!(matches!(instance, jian_ops_schema::node::PenNode::Ref(_)));
        state.close_color_picker();
        assert_eq!(state.history.past.len(), 1);
        state.undo();
        assert_eq!(state.doc, before);
        state.redo();
        let display = crate::instance_override::resolve_instance_display_node_for_anchor(
            &state.doc,
            &NodeId::new(id),
        )
        .unwrap();
        assert_eq!(
            crate::fills::first_solid_fill_hex(&display),
            Some("#01020380")
        );
    }
}

#[test]
fn inactive_theme_prior_edit_and_sampling_are_separate_undo_steps() {
    use jian_ops_schema::variable::{VariableKind, VariableScalar};
    let mut state = crate::test_support::state_with(vec![]);
    state.create_variable(
        "brand",
        VariableKind::Color,
        VariableScalar::Str("#12345680".into()),
    );
    state.doc.themes = Some(std::collections::BTreeMap::from([(
        "mode".into(),
        vec!["light".into(), "dark".into()],
    )]));
    state
        .ui
        .variables
        .active_theme
        .insert("mode".into(), "light".into());
    state.open_color_picker_for_variable_theme_at("brand", "mode", "dark", 0.0, 100.0);
    state.color_picker_set_hsv(0.0, 1.0, 1.0);
    let request = state.begin_canvas_eyedropper().unwrap();
    assert_eq!(
        state.history.past.len(),
        1,
        "inactive column edit must commit before sampling"
    );
    state.complete_eyedropper(request, Srgb(1, 2, 3)).unwrap();
    assert_eq!(state.history.past.len(), 2);
    assert_eq!(
        state.resolve_color_variable_hex("brand").as_deref(),
        Some("#12345680")
    );
    let dark = |s: &EditorState| {
        crate::color_picker_snapshot::variant_scalar(
            &s.find_variable("brand").unwrap().value,
            "mode",
            "dark",
        )
        .and_then(crate::color_picker_snapshot::scalar_as_hex)
    };
    assert_eq!(dark(&state).as_deref(), Some("#010203"));
    state.undo();
    assert_eq!(dark(&state).as_deref(), Some("#ff0000"));
    state.undo();
    assert_eq!(dark(&state).as_deref(), Some("#12345680"));
}

#[test]
fn stroke_gradient_stop_and_shadow_preserve_alpha_and_other_properties() {
    let src = r##"{"version":"1.0.0","children":[
      {"type":"rectangle","id":"a","width":100,"height":100,"opacity":0.5,
       "fill":[{"type":"linear_gradient","opacity":0.3,"stops":[{"offset":0,"color":"#12345680"},{"offset":1,"color":"#ffffff"}]}],
       "stroke":{"thickness":3,"fill":[{"type":"solid","color":"#12345680","opacity":0.4}]},
       "effects":[{"type":"shadow","offsetX":2,"offsetY":3,"blur":4,"spread":1,"color":"#12345680"}]}
    ]}"##;
    for target in [
        ColorTarget::Stroke,
        ColorTarget::GradientStop(0),
        ColorTarget::EffectColor(0),
    ] {
        let mut state = fixture(src, "a");
        assert!(state.open_color_picker(target, 100.0));
        let before = state.doc.clone();
        let request = state.begin_canvas_eyedropper().unwrap();
        state.complete_eyedropper(request, Srgb(1, 2, 3)).unwrap();
        assert_eq!(
            state
                .eyedropper_target_hex(state.ui.color_picker.as_ref().unwrap())
                .as_deref(),
            Some("#01020380")
        );
        state.undo();
        assert_eq!(state.doc, before);
    }
}

#[test]
fn multi_selection_changes_only_the_picker_anchor() {
    let mut state = crate::test_support::state_with(vec![
        crate::test_support::rect("a", "a", 0.0, 0.0, 10.0, 10.0),
        crate::test_support::rect("b", "b", 0.0, 0.0, 10.0, 10.0),
    ]);
    state.set_single_selection(NodeId::new("a"));
    state.toggle_selection(NodeId::new("b"));
    state.set_selected_color(true, "#123456");
    let a_before = state.active_children()[0].clone();
    state.open_color_picker(ColorTarget::Fill, 100.0);
    let request = state.begin_canvas_eyedropper().unwrap();
    state.complete_eyedropper(request, Srgb(1, 2, 3)).unwrap();
    assert_eq!(state.active_children()[0], a_before);
}
