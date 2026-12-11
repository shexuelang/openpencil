//! Renderer-independent clean scene capture and sampling preview.
use crate::layout_scene::LayoutScene;
use crate::widgets::{editor_state_ext::theme_for, PaintCx};
use crate::{Color, Point2D, Rect, TextLayout};
use op_editor_core::{eyedropper::Srgb, eyedropper_pixels::CanvasPixels, EditorState};

/// Paint authored visual content only, on an opaque canvas backdrop. Selection,
/// labels, grid, hover, reveal animations and the eyedropper itself are absent.
pub fn paint_clean(state: &EditorState, scene: &LayoutScene, cx: &mut PaintCx<'_>, rect: Rect) {
    let theme = theme_for(&state.editor_ui);
    let surface = super::canvas_viewport_background::editor_canvas_surface(state, &theme);
    let (background, _) = super::canvas_viewport_background::resolve(state, surface);
    cx.backend.save();
    cx.backend.clip_rect(rect);
    let mut opaque = surface;
    opaque.a = 1.0;
    cx.backend.fill_rect(rect, opaque);
    cx.backend.fill_rect(rect, background);
    if let Some(page) = scene.active_page() {
        let origin = Point2D::new(
            rect.origin.x + state.viewport.pan_x,
            rect.origin.y + state.viewport.pan_y,
        );
        let cull = Rect {
            origin: Point2D::new(rect.origin.x - 64.0, rect.origin.y - 64.0),
            size: Point2D::new(rect.size.x + 128.0, rect.size.y + 128.0),
        };
        super::canvas_viewport_paint::paint_scene_page_without_video_badge(
            cx,
            page,
            origin,
            state.viewport.zoom,
            cull,
        );
    }
    cx.backend.restore();
}

pub fn paint_preview(
    state: &EditorState,
    cx: &mut PaintCx<'_>,
    viewport: Point2D,
    cursor: Point2D,
    pixels: Option<&CanvasPixels>,
) {
    let theme = theme_for(&state.editor_ui);
    let t = |key| op_i18n::translate(state.editor_ui.effective_locale(), key);
    let width = 248.0_f32;
    let variable = state
        .ui
        .color_picker
        .as_ref()
        .is_some_and(|p| p.variable.is_some());
    let height = if variable { 172.0 } else { 152.0 };
    let x = if cursor.x + 24.0 + width <= viewport.x {
        cursor.x + 24.0
    } else {
        cursor.x - width - 24.0
    };
    let y = if cursor.y + 24.0 + height <= viewport.y {
        cursor.y + 24.0
    } else {
        cursor.y - height - 24.0
    };
    let panel = Rect {
        origin: Point2D::new(
            x.clamp(0.0, (viewport.x - width).max(0.0)),
            y.clamp(0.0, (viewport.y - height).max(0.0)),
        ),
        size: Point2D::new(width, height),
    };
    cx.backend.fill_round_rect(panel, 8.0, theme.card);
    cx.backend.stroke_round_rect(panel, 8.0, theme.border, 1.0);
    let sampled = pixels.and_then(|p| p.sample(cursor.x, cursor.y));
    if let Some((image, (px, py))) =
        pixels.and_then(|p| p.position(cursor.x, cursor.y).map(|xy| (p, xy)))
    {
        let size = 12.0;
        let start = Point2D::new(panel.origin.x + 12.0, panel.origin.y + 12.0);
        for row in 0..7_i32 {
            for col in 0..7_i32 {
                let sx = px as i32 + col - 3;
                let sy = py as i32 + row - 3;
                let color = if sx >= 0 && sy >= 0 {
                    image.pixel(sx as u32, sy as u32)
                } else {
                    None
                };
                let color = color.map(rgb_color).unwrap_or(theme.muted);
                cx.backend.fill_rect(
                    Rect {
                        origin: Point2D::new(
                            start.x + col as f32 * size,
                            start.y + row as f32 * size,
                        ),
                        size: Point2D::new(size, size),
                    },
                    color,
                );
            }
        }
        cx.backend.stroke_rect(
            Rect {
                origin: Point2D::new(start.x + 36.0, start.y + 36.0),
                size: Point2D::new(size, size),
            },
            theme.foreground,
            1.0,
        );
    }
    if let Some(rgb) = sampled {
        cx.backend.fill_round_rect(
            Rect {
                origin: Point2D::new(panel.origin.x + 112.0, panel.origin.y + 14.0),
                size: Point2D::new(120.0, 40.0),
            },
            4.0,
            rgb_color(rgb),
        );
        label(
            cx,
            &rgb.hex(),
            Point2D::new(panel.origin.x + 112.0, panel.origin.y + 80.0),
            13.0,
            theme.foreground,
        );
    }
    label(
        cx,
        t("eyedropper.hint"),
        Point2D::new(panel.origin.x + 12.0, panel.origin.y + 124.0),
        11.0,
        theme.muted_foreground,
    );
    if variable {
        label(
            cx,
            t("eyedropper.variableHint"),
            Point2D::new(panel.origin.x + 12.0, panel.origin.y + 150.0),
            10.0,
            theme.muted_foreground,
        );
    }
}

fn rgb_color(rgb: Srgb) -> Color {
    Color {
        r: rgb.0 as f32 / 255.0,
        g: rgb.1 as f32 / 255.0,
        b: rgb.2 as f32 / 255.0,
        a: 1.0,
    }
}
fn label(cx: &mut PaintCx<'_>, text: &str, at: Point2D, size: f32, color: Color) {
    let layout = TextLayout::single_run(
        text,
        "system-ui",
        size,
        color.to_jian(),
        Point2D::new(0.0, 0.0),
    );
    cx.backend.draw_text(&layout, at);
}
