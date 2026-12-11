use super::eyedropper_canvas::paint_clean;
use super::eyedropper_menu;
use super::test_capture_backend::CaptureBackend;
use super::PaintCx;
use crate::{layout_scene::LayoutScene, Point2D, Rect};
use op_editor_core::{ui_draft::ColorTarget, EditorState, NodeId};

fn selected() -> EditorState {
    let doc = jian_ops_schema::load_str(r##"{"version":"1.0.0","children":[{"type":"rectangle","id":"a","width":20,"height":20,"fill":[{"type":"solid","color":"#123456"}]}]}"##).unwrap().value;
    let mut state = EditorState::from_document(doc);
    state.set_single_selection(NodeId::new("a"));
    state.open_color_picker(ColorTarget::Fill, 100.0);
    state
}

#[test]
fn clean_capture_has_opaque_backdrop_and_no_editor_grid_or_labels() {
    let mut state = selected();
    state.doc.pages = Some(vec![jian_ops_schema::page::PenPage {
        id: "page".into(),
        name: "Page".into(),
        children: vec![],
        background_color: Some("#d7e4f380".into()),
        state: None,
        lifecycle: None,
    }]);
    let mut backend = CaptureBackend::default();
    let mut cx = PaintCx {
        backend: &mut backend,
    };
    paint_clean(
        &state,
        &LayoutScene::default(),
        &mut cx,
        Rect::xywh(10.0, 20.0, 100.0, 100.0),
    );
    assert_eq!(
        backend.rect_fills.len(),
        2,
        "only opaque backdrop and authored background"
    );
    assert_eq!(backend.rect_fills[0].1.a, 1.0);
    assert!((backend.rect_fills[1].1.a - 128.0 / 255.0).abs() < 0.001);
    assert!(backend.texts.is_empty());
    assert!(backend.round_fills.is_empty());
}

#[test]
fn eyedropper_has_no_mode_menu_or_screen_sampling_label() {
    let state = selected();
    let mut backend = CaptureBackend::default();
    eyedropper_menu::paint(
        &state,
        &mut PaintCx {
            backend: &mut backend,
        },
        1200.0,
        800.0,
    );
    assert!(backend.texts.is_empty());
    assert!(backend.round_fills.is_empty());
}

#[test]
fn eyedropper_button_uses_a_clear_glyph_inside_its_hit_target() {
    use super::color_picker::{ColorPicker, ColorPickerHit};
    use super::icons::Icon;
    use super::Widget;

    let state = selected();
    let picker = ColorPicker::for_state(&state, state.ui.color_picker.clone().unwrap());
    let panel = picker.rect(1200.0, 800.0);
    let mut backend = CaptureBackend::default();
    picker.paint(
        &mut PaintCx {
            backend: &mut backend,
        },
        panel,
    );
    for path in Icon::Pipette.paths() {
        let (_, origin, size, color, stroke) = backend
            .svg_strokes
            .iter()
            .find(|(d, ..)| d == path)
            .expect("pipette is painted");
        assert_eq!(*size, 18.0);
        assert_eq!(*color, picker.theme.foreground);
        assert_eq!(*stroke, 1.75);
        assert_eq!(
            picker.hit_test(panel, *origin),
            Some(ColorPickerHit::Eyedropper)
        );
        assert_eq!(
            picker.hit_test(panel, Point2D::new(origin.x + size, origin.y + size)),
            Some(ColorPickerHit::Eyedropper)
        );
    }
}
