//! Collaboration mutation classification for colour picker targets.

use crate::{
    collab_gate::{CollabDocumentMutation, CollabNodeField, CollabUnsupportedFeature},
    ui_draft::{ColorPickerState, ColorTarget},
};

pub fn mutation_for_color_picker(picker: &ColorPickerState) -> CollabDocumentMutation {
    use CollabDocumentMutation as Mutation;
    use CollabUnsupportedFeature as Unsupported;
    if picker.variable.is_some() {
        Mutation::Unsupported(Unsupported::VariablesThemes)
    } else {
        match picker.target {
            ColorTarget::Fill => Mutation::NodeProperty(CollabNodeField::Fill),
            ColorTarget::Stroke => Mutation::NodeProperty(CollabNodeField::Stroke),
            ColorTarget::GradientStop(_) => {
                Mutation::Unsupported(Unsupported::UnsupportedNodeProperty)
            }
            ColorTarget::EffectColor(_) => Mutation::Unsupported(Unsupported::Effects),
        }
    }
}
