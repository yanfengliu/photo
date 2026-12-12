//! The Detail panel (sharpening and noise
//! reduction), Lens Corrections, Transform, Effects (post-crop vignette and
//! grain) and Calibration.

#[cfg(test)]
mod estimate_tests;

use egui::{Align, Button, Layout, RichText, Ui};
use photo_core::develop::Adj;

use super::super::actions::DevelopAction;
use super::super::canvas::{self, CanvasZoom};
use super::super::tools::{self, Tool, ToolKey};
use super::{Editing, WIDE_LABEL, caption, heading, slider, sliders, sliders_in};
use crate::app::Cx;
use crate::app::actions::Action;
use crate::theme::{palette, space};

/// The Detail panel.
pub(super) fn detail(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    caption(ui, "Sharpening", |ui| {
        let checking = cx.ui.develop.canvas.zoom == CanvasZoom::OneToOne;
        let inspect =
            Button::selectable(checking, if checking { "Fit photo" } else { "Inspect 1:1" })
                .small();
        if ui
            .add_enabled(
                editing.decoded && cx.ui.develop.tools.open != Some(Tool::Crop),
                inspect,
            )
            .accessible_name(if checking {
                "Fit photo after inspection"
            } else {
                "Inspect detail at 1:1"
            })
            .on_hover_text("Check detail and noise at one image pixel per screen pixel")
            .clicked()
        {
            canvas::set_zoom(
                cx,
                if checking {
                    CanvasZoom::Fit
                } else {
                    CanvasZoom::OneToOne
                },
            );
        }
    });
    sliders(
        ui,
        cx,
        editing,
        &[
            Adj::SharpenAmount,
            Adj::SharpenRadius,
            Adj::SharpenDetail,
            Adj::SharpenMasking,
        ],
        Some("Sharpening"),
    );
    caption(ui, "Noise Reduction", |ui| {
        if ui.add_enabled(editing.decoded, Button::new("Auto Denoise").small())
            .on_hover_text("Measure noise in the full-size photo and set Luminance and Color. The detail sliders stay as they are.")
            .clicked() {
            cx.act(Action::Develop(DevelopAction::AutoDenoise));
        }
    });
    slider(ui, cx, editing, Adj::NoiseLuminance, Some("Noise"));
    sliders(
        ui,
        cx,
        editing,
        &[Adj::NoiseLuminanceDetail, Adj::NoiseLuminanceContrast],
        Some("Noise Luminance"),
    );
    slider(ui, cx, editing, Adj::NoiseColor, Some("Noise"));
    sliders(
        ui,
        cx,
        editing,
        &[Adj::NoiseColorDetail, Adj::NoiseColorSmoothness],
        Some("Noise Color"),
    );
}

/// The Lens Corrections panel.
pub(super) fn lens(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    if cx.ui.develop.tools.open != Some(Tool::Lens) {
        // On a RAW the estimate takes the caption's place. The slider
        // below already names the adjustment, even on a narrow panel.
        ui.add_space(space::SM);
        ui.horizontal(|ui| {
            if editing.kind == photo_core::meta::FileKind::Raw {
                tools::lens::camera_button(ui, cx, editing, false);
            } else {
                ui.label(RichText::new("Distortion").color(palette::TEXT_DIM).small());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(editing.decoded, Button::new("Guide…").small())
                    .accessible_name("Guide distortion")
                    .on_hover_text("Mark three points along a straight edge on the photo")
                    .clicked()
                {
                    tools::press(cx, ToolKey::Lens);
                }
            });
        });
        slider(ui, cx, editing, Adj::LensDistortion, Some("Lens"));
        tools::lens::trim_row(ui, cx, editing, false);
    }
    heading(ui, "Vignetting");
    slider(ui, cx, editing, Adj::LensVignetting, Some("Lens"));
    slider(
        ui,
        cx,
        editing,
        Adj::LensVignettingMidpoint,
        Some("Lens Vignetting"),
    );
}

/// The Transform panel.
pub(super) fn transform(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    sliders(
        ui,
        cx,
        editing,
        &[
            Adj::TransformVertical,
            Adj::TransformHorizontal,
            Adj::TransformRotate,
            Adj::TransformAspect,
            Adj::TransformScale,
            Adj::TransformXOffset,
            Adj::TransformYOffset,
        ],
        Some("Transform"),
    );
}

/// The Effects panel.
pub(super) fn effects(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    heading(ui, "Post-Crop Vignetting");
    sliders(
        ui,
        cx,
        editing,
        &[
            Adj::VignetteAmount,
            Adj::VignetteMidpoint,
            Adj::VignetteRoundness,
            Adj::VignetteFeather,
            Adj::VignetteHighlights,
        ],
        Some("Vignette"),
    );
    heading(ui, "Grain");
    sliders(
        ui,
        cx,
        editing,
        &[Adj::GrainAmount, Adj::GrainSize, Adj::GrainRoughness],
        Some("Grain"),
    );
}

/// The Calibration panel.
pub(super) fn calibration(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    heading(ui, "Shadows");
    sliders_in(
        ui,
        cx,
        editing,
        &[Adj::CalibrationShadowsTint],
        None,
        WIDE_LABEL,
    );
    for (primary, hue, saturation) in [
        (
            "Red Primary",
            Adj::CalibrationRedHue,
            Adj::CalibrationRedSaturation,
        ),
        (
            "Green Primary",
            Adj::CalibrationGreenHue,
            Adj::CalibrationGreenSaturation,
        ),
        (
            "Blue Primary",
            Adj::CalibrationBlueHue,
            Adj::CalibrationBlueSaturation,
        ),
    ] {
        heading(ui, primary);
        sliders_in(ui, cx, editing, &[hue, saturation], None, WIDE_LABEL);
    }
}
