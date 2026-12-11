//! Browser-only asynchronous canvas readback for the WebGPU eyedropper.

use super::WgpuWebBackend;
use jian_gpu::{wgpu, OffscreenTarget};
use jian_render::PainterSceneAdapter;
use op_editor_core::{
    eyedropper::{SampleError, SampleRequest},
    eyedropper_pixels::CanvasPixels,
};
use op_editor_ui::{Point2D, Rect, RenderBackend};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

pub(super) type CaptureResult = (SampleRequest, Result<CanvasPixels, SampleError>);

pub(super) fn new_mailbox() -> (
    Rc<RefCell<Option<CaptureResult>>>,
    Rc<Cell<Option<SampleRequest>>>,
) {
    (Rc::new(RefCell::new(None)), Rc::new(Cell::new(None)))
}

impl WgpuWebBackend {
    /// Record and render the clean canvas, then return while GPU mapping proceeds.
    pub(crate) fn capture_canvas_pixels_async(
        &mut self,
        request: SampleRequest,
        rect: Rect,
        mut paint: impl FnMut(&mut dyn RenderBackend),
    ) -> Result<(), SampleError> {
        if !self.prepare_gpu_for_frame() {
            return Err(SampleError::Unavailable);
        }
        let dpi = self.dpr;
        let bounds = [rect.origin.x, rect.origin.y, rect.size.x, rect.size.y];
        let (width, height) = CanvasPixels::dimensions(bounds, dpi)?;
        let limits = self.ctx.device().limits();
        let padded_bpr = (u64::from(width) * 4)
            .div_ceil(u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT))
            * u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer_size = padded_bpr * u64::from(height);
        if width > limits.max_texture_dimension_2d
            || height > limits.max_texture_dimension_2d
            || buffer_size > limits.max_buffer_size
        {
            return Err(SampleError::ImageTooLarge);
        }

        if self.eyedropper_target.as_ref().is_none_or(|target| {
            target.width() != width
                || target.height() != height
                || target.device_epoch() != self.ctx.device_epoch()
        }) {
            self.eyedropper_target = None;
            self.eyedropper_target = Some(
                OffscreenTarget::new(&self.ctx, width, height)
                    .map_err(|_| SampleError::ReadbackFailed)?,
            );
        }

        let mut adapter = PainterSceneAdapter::with_shared_text_engine(
            rect.size.x.ceil() as u32,
            rect.size.y.ceil() as u32,
            dpi,
            Arc::clone(&self.text_engine),
        )
        .with_baseline_text_origin(true);
        adapter.set_clear_color(op_editor_ui::Color::BLACK);
        RenderBackend::begin_frame(&mut adapter);
        adapter.save();
        adapter.translate(Point2D::new(-rect.origin.x, -rect.origin.y));
        paint(&mut adapter);
        adapter.restore();
        RenderBackend::end_frame(&mut adapter);
        let scene = adapter.take_scene().into_dpi_scaled(dpi);
        let target = self
            .eyedropper_target
            .as_ref()
            .expect("eyedropper target initialized");
        self.renderer
            .render_to_offscreen(&self.ctx, target, &scene)
            .map_err(|_| SampleError::ReadbackFailed)?;

        let staging = self.ctx.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("openpencil-eyedropper-readback"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            self.ctx
                .device()
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("openpencil-eyedropper-copy"),
                });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target.color_texture(),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr as u32),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.ctx.queue().submit(Some(encoder.finish()));

        self.active_eyedropper_request.set(Some(request));
        let results = Rc::clone(&self.eyedropper_results);
        let active_request = Rc::clone(&self.active_eyedropper_request);
        let repaint = self.repaint_hook;
        let callback_buffer = staging.clone();
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |mapped| {
                if mapped.is_err() {
                    if active_request.get() == Some(request) {
                        *results.borrow_mut() = Some((request, Err(SampleError::ReadbackFailed)));
                        if let Some(repaint) = repaint {
                            repaint();
                        }
                    }
                    return;
                }
                if active_request.get() != Some(request) {
                    callback_buffer.unmap();
                    return;
                }
                let mapped = callback_buffer.slice(..).get_mapped_range();
                let row_bytes = width as usize * 4;
                let padded = padded_bpr as usize;
                let mut pixels = vec![0; row_bytes * height as usize];
                for row in 0..height as usize {
                    let src = row * padded;
                    let dst = row * row_bytes;
                    pixels[dst..dst + row_bytes].copy_from_slice(&mapped[src..src + row_bytes]);
                }
                drop(mapped);
                callback_buffer.unmap();
                let result = CanvasPixels::new(bounds, dpi, width, height, pixels);
                *results.borrow_mut() = Some((request, result));
                if let Some(repaint) = repaint {
                    repaint();
                }
            });
        Ok(())
    }

    pub(crate) fn set_active_request(&self, request: Option<SampleRequest>) {
        self.active_eyedropper_request.set(request);
    }

    pub(crate) fn take_result(&mut self) -> Option<CaptureResult> {
        let result = self.eyedropper_results.borrow_mut().take()?;
        (self.active_eyedropper_request.get() == Some(result.0)).then_some(result)
    }
}
