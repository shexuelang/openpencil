//! Asynchronous eyedropper capture lifecycle for the WebGPU host.

#[cfg(target_arch = "wasm32")]
use super::WidgetHost;
#[cfg(target_arch = "wasm32")]
use op_editor_ui::widgets::host_surface_bridge::EditorHostSurface;

#[cfg(target_arch = "wasm32")]
impl WidgetHost {
    pub(crate) fn finish_eyedropper_capture(
        &mut self,
        request: op_editor_core::eyedropper::SampleRequest,
        result: Result<
            op_editor_core::eyedropper_pixels::CanvasPixels,
            op_editor_core::eyedropper::SampleError,
        >,
    ) {
        self.eyedropper
            .finish_capture(&mut self.editor_state, request, result);
        self.mark_dirty();
    }

    pub(crate) fn prepare_eyedropper_capture(
        &mut self,
        backend: &mut crate::wgpu_backend::WgpuWebBackend,
        viewport_w: f32,
        viewport_h: f32,
    ) {
        self.last_viewport_w = viewport_w;
        self.last_viewport_h = viewport_h;
        let rect = op_editor_ui::widgets::host_canvas_geometry::canvas_rect(
            &self.editor_state,
            viewport_w,
            viewport_h,
        );
        let dpi = backend.dpr();
        let now_ms = self.now_ms;
        self.editor_state.tick_motion_timeline(now_ms);
        self.refresh_layout_scene();
        let Some(request) = self.host_prepare_eyedropper_capture(rect, dpi) else {
            return;
        };
        let _shader_frame = op_editor_ui::shader_clock::begin_frame(now_ms);
        let state = &self.editor_state;
        let scene = &self.layout_scene;
        let result = backend.capture_canvas_pixels_async(request, rect, |capture_backend| {
            op_editor_ui::widgets::eyedropper_canvas::paint_clean(
                state,
                scene,
                &mut op_editor_ui::widgets::PaintCx {
                    backend: capture_backend,
                },
                rect,
            );
        });
        if let Err(error) = result {
            self.eyedropper
                .finish_capture(&mut self.editor_state, request, Err(error));
            self.mark_dirty();
        }
    }
}
