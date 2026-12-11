//! Canvas eyedropper failure notice. The picker button starts sampling directly.
use crate::widgets::{color_picker::ColorPicker, editor_state_ext::theme_for, PaintCx};
use crate::{Point2D, Rect, TextLayout};
use op_editor_core::{eyedropper::SampleError, EditorState};

pub fn paint(state: &EditorState, cx: &mut PaintCx<'_>, width: f32, height: f32) {
    let (Some(error), Some(picker)) = (state.ui.eyedropper.error, state.ui.color_picker.clone())
    else {
        return;
    };
    let panel = ColorPicker::for_state(state, picker).rect(width, height);
    let theme = theme_for(&state.editor_ui);
    let key = match error {
        SampleError::UnsupportedTarget => "eyedropper.unsupportedTarget",
        SampleError::Unavailable => "eyedropper.unavailable",
        SampleError::ReadbackFailed => "eyedropper.readbackFailed",
        SampleError::ImageTooLarge => "eyedropper.imageTooLarge",
        SampleError::StaleTarget => "eyedropper.staleTarget",
    };
    let notice = Rect {
        origin: Point2D::new(panel.origin.x, (panel.origin.y - 44.0).max(0.0)),
        size: Point2D::new(320.0, 40.0),
    };
    cx.backend.fill_round_rect(notice, 6.0, theme.card);
    let text = TextLayout::single_run(
        op_i18n::translate(state.editor_ui.effective_locale(), key),
        "system-ui",
        11.0,
        theme.foreground.to_jian(),
        Point2D::new(0.0, 0.0),
    );
    cx.backend.draw_text(
        &text,
        Point2D::new(notice.origin.x + 8.0, notice.origin.y + 25.0),
    );
}
