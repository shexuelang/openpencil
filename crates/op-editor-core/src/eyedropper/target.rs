//! Strict colour addressing: never prepend a fill or search another fill row.
use crate::color_picker_snapshot::{
    effect_color_hex, gradient_stop_hex, scalar_as_hex, variant_scalar,
};
use crate::fills;
use crate::ui_draft::{ColorPickerState, ColorTarget};
use crate::EditorState;
use jian_ops_schema::node::PenNode;
use jian_ops_schema::style::PenFill;

impl EditorState {
    pub(super) fn eyedropper_target_hex(&self, picker: &ColorPickerState) -> Option<String> {
        if let Some(name) = &picker.variable {
            let def = self.find_variable(name)?;
            if def.kind != jian_ops_schema::variable::VariableKind::Color {
                return None;
            }
            return match &picker.variable_theme {
                Some((axis, value)) => {
                    // Do not let the legacy setter fall back to the active theme.
                    if !self.doc.themes.as_ref()?.get(axis)?.contains(value) {
                        return None;
                    }
                    scalar_as_hex(variant_scalar(&def.value, axis, value)?)
                }
                None => self.resolve_color_variable_hex(name),
            }
            .filter(|hex| crate::parse_hex_rgb(hex).is_some());
        }
        if !self.is_editable(&self.selection.anchor) {
            return None;
        }
        let display = crate::instance_override::resolve_instance_display_node_for_anchor(
            &self.doc,
            &self.selection.anchor,
        );
        let node = display.as_ref().or_else(|| self.selected_node())?;
        let raw = target_hex(node, picker)?;
        // Authored references are authoritative. The old primary paint cache
        // is consulted only for that exact primary target.
        let cache = match picker.target {
            ColorTarget::Fill if picker.fill_index == 0 => {
                self.ui.variables.fill_refs.get(&self.selection.anchor)
            }
            ColorTarget::Stroke => self.ui.variables.stroke_refs.get(&self.selection.anchor),
            _ => None,
        };
        let hex = if let Some(name) = raw.strip_prefix('$').or(cache.map(String::as_str)) {
            self.resolve_color_variable_hex(name)?
        } else {
            raw
        };
        crate::parse_hex_rgb(&hex).map(|_| hex)
    }

    pub(super) fn eyedropper_write_target(&mut self, picker: &ColorPickerState, hex: &str) -> bool {
        if let Some(name) = &picker.variable {
            return match &picker.variable_theme {
                Some((axis, value)) => self.set_variable_color_for_theme(name, axis, value, hex),
                None => self.set_variable_color(name, hex),
            };
        }
        let anchor = self.selection.anchor.clone();
        let scope = self.begin_instance_write_for_anchor();
        let wrote = self
            .selected_node_mut_for_sample()
            .is_some_and(|node| match picker.target {
                ColorTarget::Fill => fills::set_fill_hex_at(node, picker.fill_index, hex),
                ColorTarget::Stroke => {
                    let Some(stroke) = fills::node_stroke_mut(node).and_then(Option::as_mut) else {
                        return false;
                    };
                    let Some(body) = stroke.fill.as_mut().and_then(|list| {
                        list.iter_mut().find_map(|f| match f {
                            PenFill::Solid(body) => Some(body),
                            _ => None,
                        })
                    }) else {
                        return false;
                    };
                    body.color = hex.into();
                    true
                }
                ColorTarget::GradientStop(i) => fills::set_primary_gradient_stop_hex(node, i, hex),
                ColorTarget::EffectColor(i) => fills::set_shadow_color_at(node, i, hex),
            });
        if let Some(scope) = scope {
            self.finish_instance_write(scope);
        }
        if wrote {
            match picker.target {
                ColorTarget::Fill if picker.fill_index == 0 => {
                    self.ui.variables.fill_refs.remove(&anchor);
                }
                ColorTarget::Stroke => {
                    self.ui.variables.stroke_refs.remove(&anchor);
                }
                _ => {}
            }
        }
        wrote
    }

    fn selected_node_mut_for_sample(&mut self) -> Option<&mut PenNode> {
        let anchor = self.selection.anchor.clone();
        // Instance scopes redirect the virtual anchor to their temporary display id.
        let anchor = self.instance_write_virtual_anchor.clone().unwrap_or(anchor);
        crate::walkers::find_node_mut(self.active_children_mut(), &anchor)
    }
}

fn target_hex(node: &PenNode, picker: &ColorPickerState) -> Option<String> {
    match picker.target {
        ColorTarget::Fill => match fills::node_fills(node)?.get(picker.fill_index)? {
            PenFill::Solid(body) => Some(body.color.clone()),
            _ => None,
        },
        ColorTarget::Stroke => fills::first_solid_stroke_hex(node).map(str::to_owned),
        ColorTarget::GradientStop(i) => gradient_stop_hex(node, i),
        ColorTarget::EffectColor(i) => effect_color_hex(node, i),
    }
}
