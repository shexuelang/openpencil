//! Bounded, immutable sRGB canvas readback. Coordinates are window-logical;
//! viewport pan and zoom are already baked into the captured device pixels.
use crate::eyedropper::{SampleError, Srgb};

pub const MAX_SAMPLE_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_SAMPLE_EDGE: u32 = 16_384;

#[derive(Debug, Clone)]
pub struct CanvasPixels {
    pub rect: [f32; 4],
    pub dpi: f32,
    pub width: u32,
    pub height: u32,
    rgba: Vec<u8>,
}

impl CanvasPixels {
    pub fn dimensions(rect: [f32; 4], dpi: f32) -> Result<(u32, u32), SampleError> {
        if !rect.iter().all(|v| v.is_finite())
            || !dpi.is_finite()
            || dpi <= 0.0
            || rect[2] <= 0.0
            || rect[3] <= 0.0
        {
            return Err(SampleError::ReadbackFailed);
        }
        let w = (f64::from(rect[2]) * f64::from(dpi)).ceil();
        let h = (f64::from(rect[3]) * f64::from(dpi)).ceil();
        if w > f64::from(MAX_SAMPLE_EDGE) || h > f64::from(MAX_SAMPLE_EDGE) {
            return Err(SampleError::ImageTooLarge);
        }
        let (w, h) = (w as u32, h as u32);
        Self::byte_len(w, h)?;
        Ok((w, h))
    }

    fn byte_len(width: u32, height: u32) -> Result<usize, SampleError> {
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|v| v.checked_mul(4))
            .ok_or(SampleError::ImageTooLarge)?;
        if width == 0
            || height == 0
            || width > MAX_SAMPLE_EDGE
            || height > MAX_SAMPLE_EDGE
            || bytes > MAX_SAMPLE_BYTES
        {
            return Err(SampleError::ImageTooLarge);
        }
        Ok(bytes)
    }

    pub fn new(
        rect: [f32; 4],
        dpi: f32,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<Self, SampleError> {
        let expected = Self::dimensions(rect, dpi)?;
        if expected != (width, height) || rgba.len() != Self::byte_len(width, height)? {
            return Err(SampleError::ReadbackFailed);
        }
        Ok(Self {
            rect,
            dpi,
            width,
            height,
            rgba,
        })
    }

    pub fn position(&self, x: f32, y: f32) -> Option<(u32, u32)> {
        if !x.is_finite()
            || !y.is_finite()
            || x < self.rect[0]
            || y < self.rect[1]
            || x >= self.rect[0] + self.rect[2]
            || y >= self.rect[1] + self.rect[3]
        {
            return None;
        }
        let x = ((x - self.rect[0]) * self.dpi).floor() as u32;
        let y = ((y - self.rect[1]) * self.dpi).floor() as u32;
        (x < self.width && y < self.height).then_some((x, y))
    }

    pub fn sample(&self, x: f32, y: f32) -> Option<Srgb> {
        let (x, y) = self.position(x, y)?;
        self.pixel(x, y)
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<Srgb> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        Some(Srgb(self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_dpi_uses_local_device_pixels_and_half_open_bounds() {
        let rect = [10.25, 20.5, 2.0, 2.0];
        let mut bytes = vec![255; 3 * 3 * 4];
        bytes[4..8].copy_from_slice(&[1, 2, 3, 255]);
        let image = CanvasPixels::new(rect, 1.5, 3, 3, bytes).unwrap();
        assert_eq!(image.sample(11.0, 20.5), Some(Srgb(1, 2, 3)));
        assert_eq!(image.sample(12.25, 20.5), None);
        assert_eq!(image.sample(10.25, 22.5), None);
        assert_eq!(image.sample(f32::NAN, 20.5), None);
        assert_eq!(image.sample(10.0, 20.5), None);
    }
    #[test]
    fn rejects_excessive_and_invalid_allocations() {
        assert_eq!(
            CanvasPixels::dimensions([0.0, 0.0, 8000.0, 8000.0], 2.0),
            Err(SampleError::ImageTooLarge)
        );
        assert!(CanvasPixels::dimensions([0.0, 0.0, 1.0, 1.0], f32::INFINITY).is_err());
        assert!(CanvasPixels::new([0.0, 0.0, 1.0, 1.0], 2.0, 2, 2, vec![0; 4]).is_err());
    }
}
