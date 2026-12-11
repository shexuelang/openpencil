//! Shared eyedropper input helpers for both editor hosts.

/// Add eyedropper input methods to the shared host extension trait.
#[macro_export]
macro_rules! impl_editor_eyedropper_host_ext {
    () => {
        fn eyedropper_pointer_press(
            &mut self,
            x: f32,
            y: f32,
            viewport_w: f32,
            viewport_h: f32,
            dpi: f32,
            allow_mutation: bool,
        ) -> bool {
            let (state, eyedropper, _) = self.host_eyedropper_state_mut();
            let changed =
                eyedropper.press(state, x, y, viewport_w, viewport_h, dpi, allow_mutation);
            if changed {
                self.host_mark_dirty();
            }
            changed
        }

        fn eyedropper_pointer_move(
            &mut self,
            x: f32,
            y: f32,
            viewport_w: f32,
            viewport_h: f32,
            dpi: f32,
        ) -> bool {
            let (state, eyedropper, _) = self.host_eyedropper_state_mut();
            let changed = eyedropper.move_cursor(state, x, y, viewport_w, viewport_h, dpi);
            if changed {
                self.host_mark_dirty();
            }
            changed
        }

        fn eyedropper_pointer_release(&mut self, was_active: bool, allow_mutation: bool) -> bool {
            let (state, eyedropper, _) = self.host_eyedropper_state_mut();
            let changed = eyedropper.release(state, was_active, allow_mutation);
            if changed {
                self.host_mark_dirty();
            }
            changed
        }

        fn eyedropper_cancel_press(&mut self) -> bool {
            let (state, eyedropper, _) = self.host_eyedropper_state_mut();
            let changed = eyedropper.cancel_press(state);
            if changed {
                self.host_mark_dirty();
            }
            changed
        }
    };
}
