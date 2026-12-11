//! Bounded canvas-only readback using the live renderer's GPU and font caches.

use super::*;
use op_editor_core::{eyedropper::SampleError, eyedropper_pixels::CanvasPixels};
use op_editor_ui::{Point2D, Rect};

pub(super) fn capture_canvas_pixels(
    ctx: &GpuContext,
    renderer: &mut GpuRenderer,
    target: &mut Option<OffscreenTarget>,
    text_engine: &Arc<JianTextEngine>,
    rect: Rect,
    dpi: f32,
    paint: &mut dyn FnMut(&mut dyn RenderBackend),
) -> Result<CanvasPixels, SampleError> {
    let bounds = [rect.origin.x, rect.origin.y, rect.size.x, rect.size.y];
    let (width, height) = CanvasPixels::dimensions(bounds, dpi)?;
    let limits = ctx.device().limits();
    let padded_row = (u64::from(width) * 4)
        .div_ceil(u64::from(jian_gpu::wgpu::COPY_BYTES_PER_ROW_ALIGNMENT))
        * u64::from(jian_gpu::wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    if width > limits.max_texture_dimension_2d
        || height > limits.max_texture_dimension_2d
        || padded_row * u64::from(height) > limits.max_buffer_size
    {
        return Err(SampleError::ImageTooLarge);
    }
    if target.as_ref().is_none_or(|target| {
        target.width() != width
            || target.height() != height
            || target.device_epoch() != ctx.device_epoch()
    }) {
        // Drop the previous allocation before allocating a differently sized
        // target, so consecutive large captures do not double the GPU peak.
        *target = None;
        *target = Some(
            OffscreenTarget::new(ctx, width, height).map_err(|_| SampleError::ReadbackFailed)?,
        );
    }
    let target = target.as_ref().expect("capture target initialized");
    let mut adapter = PainterSceneAdapter::with_shared_text_engine(
        rect.size.x.ceil() as u32,
        rect.size.y.ceil() as u32,
        dpi,
        Arc::clone(text_engine),
    )
    .with_baseline_text_origin(true);
    adapter.set_clear_color(op_editor_ui::Color::BLACK);
    RenderBackend::begin_frame(&mut adapter);
    // Translate in logical space first. Scaling the recorded scene then maps
    // rect.origin exactly to pixel (0, 0), including fractional origins/DPI.
    adapter.save();
    adapter.translate(Point2D::new(-rect.origin.x, -rect.origin.y));
    paint(&mut adapter);
    adapter.restore();
    RenderBackend::end_frame(&mut adapter);
    let scene = apply_dpi_scale(adapter.take_scene(), dpi);
    renderer
        .render_to_offscreen(ctx, target, &scene)
        .map_err(|_| SampleError::ReadbackFailed)?;
    let pixels = target
        .readback_rgba8(ctx)
        .map_err(|_| SampleError::ReadbackFailed)?;
    CanvasPixels::new(bounds, dpi, width, height, pixels)
}
