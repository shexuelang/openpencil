//! Platform-free eyedropper session and transaction boundary.
//!
//! Hosts supply sRGB pixels, never inferred node colours. Previewing has no
//! document effects; only a current, validated request may commit one edit.

use crate::history::EditorSnapshot;
use crate::ui_draft::ColorPickerState;
use crate::EditorState;

mod target;
#[cfg(test)]
mod target_tests;
#[cfg(test)]
mod tests;

/// An opaque request identity. Generation also fences document replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRequest {
    pub generation: u64,
    pub serial: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Srgb(pub u8, pub u8, pub u8);

impl Srgb {
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleError {
    UnsupportedTarget,
    Unavailable,
    ReadbackFailed,
    ImageTooLarge,
    StaleTarget,
}

impl std::fmt::Display for SampleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnsupportedTarget => "This colour target cannot be sampled into",
            Self::Unavailable => "Screen sampling is unavailable on this host",
            Self::ReadbackFailed => "Could not read the rendered canvas",
            Self::ImageTooLarge => "The canvas is too large to sample safely",
            Self::StaleTarget => "The colour target changed; start sampling again",
        })
    }
}
impl std::error::Error for SampleError {}

#[derive(Debug, Clone)]
pub struct SampleSession {
    pub request: SampleRequest,
    picker: ColorPickerState,
    baseline: EditorSnapshot,
    revision_counter: u64,
    theme: std::collections::BTreeMap<String, String>,
    viewport: crate::viewport::Viewport,
}

#[derive(Debug, Clone, Default)]
pub struct EyedropperState {
    pub active: Option<SampleSession>,
    pub preview: Option<Srgb>,
    pub error: Option<SampleError>,
    serial: u64,
}

impl EditorState {
    pub fn eyedropper_active(&self) -> bool {
        self.eyedropper_request().is_some()
    }

    pub fn eyedropper_request(&self) -> Option<SampleRequest> {
        self.ui.eyedropper.active.as_ref().map(|s| s.request)
    }

    /// Logical cancellation never restores an old document snapshot.
    pub fn cancel_eyedropper(&mut self) -> bool {
        let eye = &mut self.ui.eyedropper;
        let had = eye.active.take().is_some();
        eye.preview = None;
        had
    }

    /// Finish the prior picker transaction, then establish an independent
    /// sampling baseline. The picker remains available for restoration.
    pub fn begin_canvas_eyedropper(&mut self) -> Result<SampleRequest, SampleError> {
        self.cancel_eyedropper();
        self.ui.eyedropper.error = None;
        self.color_picker_blur_hex();
        self.color_picker_blur_rgb();
        let Some(mut picker) = self.ui.color_picker.clone() else {
            self.ui.eyedropper.error = Some(SampleError::UnsupportedTarget);
            return Err(SampleError::UnsupportedTarget);
        };
        if self.eyedropper_target_hex(&picker).is_none() {
            self.ui.eyedropper.error = Some(SampleError::UnsupportedTarget);
            return Err(SampleError::UnsupportedTarget);
        }
        self.close_color_picker();
        picker.drag = None;
        self.ui.color_picker = Some(picker.clone());
        self.ui.pending_color_history = Some(self.snapshot_for_history());
        self.ui.eyedropper.serial = self.ui.eyedropper.serial.saturating_add(1);
        let request = SampleRequest {
            generation: self.document_generation(),
            serial: self.ui.eyedropper.serial,
        };
        self.ui.eyedropper.active = Some(SampleSession {
            request,
            picker,
            baseline: self.snapshot_for_history(),
            revision_counter: self.revision_counter,
            theme: self.ui.variables.active_theme.clone(),
            viewport: self.viewport,
        });
        Ok(request)
    }

    pub fn fail_eyedropper(&mut self, request: SampleRequest, error: SampleError) {
        if self.eyedropper_request() == Some(request) {
            self.cancel_eyedropper();
            self.ui.eyedropper.error = Some(error);
        }
    }

    /// Fast fence for hosts before showing cached pixels. Full document
    /// identity is checked once at confirmation, not on every pointer move.
    pub fn eyedropper_is_current(&self, request: SampleRequest) -> bool {
        let Some(session) = self.ui.eyedropper.active.as_ref() else {
            return false;
        };
        session.request == request
            && request.generation == self.document_generation()
            && session.revision_counter == self.revision_counter
            && session.baseline.revision == self.document_revision()
            && session.baseline.selection == self.selection
            && session.baseline.active_page_index == self.ui.active_page_index
            && session.theme == self.ui.variables.active_theme
            && session.viewport == self.viewport
            && self.ui.color_picker.as_ref() == Some(&session.picker)
    }

    pub fn complete_eyedropper(
        &mut self,
        request: SampleRequest,
        rgb: Srgb,
    ) -> Result<bool, SampleError> {
        // An old callback must not cancel a newer request.
        if self.eyedropper_request() != Some(request) {
            return Err(SampleError::StaleTarget);
        }
        let current = self.eyedropper_is_current(request);
        let session = self.ui.eyedropper.active.take().expect("request checked");
        self.ui.eyedropper.preview = None;
        if !current || session.baseline != self.snapshot_for_history() {
            self.ui.eyedropper.error = Some(SampleError::StaleTarget);
            return Err(SampleError::StaleTarget);
        }
        let Some((before, parsed)) = self
            .eyedropper_target_hex(&session.picker)
            .and_then(|hex| crate::parse_hex_rgb(&hex).map(|parsed| (hex, parsed)))
        else {
            self.ui.eyedropper.error = Some(SampleError::UnsupportedTarget);
            return Err(SampleError::UnsupportedTarget);
        };
        let old_rgb = Srgb(
            (parsed.0 * 255.0).round() as u8,
            (parsed.1 * 255.0).round() as u8,
            (parsed.2 * 255.0).round() as u8,
        );
        let changed = old_rgb != rgb;
        if changed {
            let snapshot = self.snapshot_for_history();
            let hex = crate::color_picker_snapshot::splice_alpha(
                &rgb.hex(),
                crate::parse_hex_alpha(&before),
            );
            if !self.eyedropper_write_target(&session.picker, &hex) {
                self.ui.eyedropper.error = Some(SampleError::UnsupportedTarget);
                return Err(SampleError::UnsupportedTarget);
            }
            self.history_push_past(snapshot);
        }
        if let Some(picker) = self.ui.color_picker.as_mut() {
            let (h, s, v) = crate::rgb_to_hsv((
                rgb.0 as f32 / 255.0,
                rgb.1 as f32 / 255.0,
                rgb.2 as f32 / 255.0,
            ));
            picker.hue = h;
            picker.sat = s;
            picker.val = v;
            picker.alpha = crate::parse_hex_alpha(&before);
        }
        // Closing the restored picker must not record the sampling edit twice.
        self.ui.pending_color_history = Some(self.snapshot_for_history());
        Ok(changed)
    }
}
