//! Frozen canvas sampling and pointer ownership shared by both hosts.

use crate::widgets::{eyedropper_canvas, host_canvas_geometry, PaintCx};
use crate::{layout_scene::LayoutScene, Point2D, Rect, RenderBackend};
use op_editor_core::{
    eyedropper::{SampleError, SampleRequest, Srgb},
    eyedropper_pixels::CanvasPixels,
    EditorState,
};

#[derive(Default)]
pub struct Sampling {
    request: Option<SampleRequest>,
    pixels: Option<CanvasPixels>,
    rect: Option<Rect>,
    dpi: f32,
    font_generation: u64,
    pending: bool,
    cursor: Point2D,
    swallow_release: bool,
    confirm_sample: Option<Srgb>,
    frozen_state: Option<EditorState>,
    frozen_scene: Option<LayoutScene>,
}

impl Sampling {
    fn matches_capture(&self, pixels: &CanvasPixels) -> bool {
        self.rect.is_some_and(|rect| {
            pixels.dpi == self.dpi
                && pixels.rect == [rect.origin.x, rect.origin.y, rect.size.x, rect.size.y]
        })
    }

    pub fn start_capture(
        &mut self,
        state: &EditorState,
        scene: &LayoutScene,
        rect: Rect,
        dpi: f32,
    ) -> Option<SampleRequest> {
        let request = state.eyedropper_request()?;
        if self.request == Some(request) {
            return None;
        }
        self.request = Some(request);
        self.pixels = None;
        self.rect = Some(rect);
        self.dpi = dpi;
        self.font_generation = jian_text::font_generation();
        self.pending = true;
        self.confirm_sample = None;
        self.frozen_state = Some(state.clone());
        self.frozen_scene = Some(scene.clone());
        Some(request)
    }

    pub fn finish_capture(
        &mut self,
        state: &mut EditorState,
        request: SampleRequest,
        result: Result<CanvasPixels, SampleError>,
    ) {
        if self.request != Some(request) || state.eyedropper_request() != Some(request) {
            return;
        }
        self.pending = false;
        if !state.eyedropper_is_current(request)
            || self.font_generation != jian_text::font_generation()
        {
            state.fail_eyedropper(request, SampleError::StaleTarget);
            self.pixels = None;
            return;
        }
        match result {
            Ok(pixels) if self.matches_capture(&pixels) => self.pixels = Some(pixels),
            Ok(_) => state.fail_eyedropper(request, SampleError::StaleTarget),
            Err(error) => state.fail_eyedropper(request, error),
        }
    }

    pub fn validate(&mut self, state: &mut EditorState, rect: Rect, dpi: f32) {
        if let Some(request) = state.eyedropper_request() {
            let capture_changed = self.request == Some(request)
                && (self.rect != Some(rect)
                    || self.dpi != dpi
                    || self.font_generation != jian_text::font_generation());
            if !state.eyedropper_is_current(request) || capture_changed {
                state.fail_eyedropper(request, SampleError::StaleTarget);
                self.pixels = None;
            }
        } else {
            self.clear_capture();
        }
    }

    fn clear_capture(&mut self) {
        self.request = None;
        self.pixels = None;
        self.pending = false;
        self.confirm_sample = None;
        self.frozen_state = None;
        self.frozen_scene = None;
    }

    pub fn cancel(&mut self, state: &mut EditorState) -> bool {
        self.clear_capture();
        let canceled = state.cancel_eyedropper();
        if canceled {
            state.ui.eyedropper.error = None;
        }
        canceled
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    /// Cancel from a non-primary press and claim the matching release.
    pub fn cancel_press(&mut self, state: &mut EditorState) -> bool {
        if state.eyedropper_request().is_none() {
            return self.swallow_release;
        }
        self.swallow_release = true;
        self.cancel(state);
        true
    }

    /// Record a primary press; the corresponding release confirms the sample.
    pub fn press(
        &mut self,
        state: &mut EditorState,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        dpi: f32,
        allow_mutation: bool,
    ) -> bool {
        let Some(request) = state.eyedropper_request() else {
            return self.swallow_release;
        };
        self.swallow_release = true;
        let rect = host_canvas_geometry::canvas_rect(state, w, h);
        self.validate(state, rect, dpi);
        self.confirm_sample = (allow_mutation
            && self.request == Some(request)
            && state.eyedropper_request() == Some(request)
            && !self.pending)
            .then(|| self.pixels.as_ref().and_then(|pixels| pixels.sample(x, y)))
            .flatten();
        true
    }

    pub fn move_cursor(
        &mut self,
        state: &mut EditorState,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        dpi: f32,
    ) -> bool {
        if state.eyedropper_request().is_none() {
            return false;
        }
        let rect = host_canvas_geometry::canvas_rect(state, w, h);
        self.validate(state, rect, dpi);
        if state.eyedropper_request().is_none() {
            return true;
        }
        self.cursor = Point2D::new(x, y);
        state.ui.eyedropper.preview = self.pixels.as_ref().and_then(|pixels| pixels.sample(x, y));
        true
    }

    pub fn release(
        &mut self,
        state: &mut EditorState,
        was_active: bool,
        allow_mutation: bool,
    ) -> bool {
        let pressed = std::mem::take(&mut self.swallow_release);
        if let Some(request) = state.eyedropper_request() {
            if pressed {
                if allow_mutation {
                    if let Some(rgb) = self.confirm_sample.take() {
                        let _ = state.complete_eyedropper(request, rgb);
                    } else {
                        state.cancel_eyedropper();
                    }
                } else {
                    self.cancel(state);
                }
                self.pixels = None;
            }
            return true;
        }
        self.confirm_sample = None;
        was_active || pressed
    }

    pub fn paint(
        &self,
        state: &EditorState,
        scene: &LayoutScene,
        backend: &mut dyn RenderBackend,
        w: f32,
        h: f32,
    ) -> bool {
        if state.eyedropper_request().is_none() {
            return false;
        }
        let frozen_state = self.frozen_state.as_ref().unwrap_or(state);
        let frozen_scene = self.frozen_scene.as_ref().unwrap_or(scene);
        let rect = host_canvas_geometry::canvas_rect(frozen_state, w, h);
        let mut cx = PaintCx { backend };
        eyedropper_canvas::paint_clean(frozen_state, frozen_scene, &mut cx, rect);
        eyedropper_canvas::paint_preview(
            state,
            &mut cx,
            Point2D::new(w, h),
            self.cursor,
            self.pixels.as_ref(),
        );
        true
    }
}
