//! Guided distortion. Pins stay attached to source pixels as the user
//! adjusts the lens, zooms or trims the frame. Nothing changes until the
//! user applies an estimate, fits a line or moves the slider. Escape drops the draft.

use egui::{Button, Color32, CursorIcon, Painter, Pos2, Response, RichText, Stroke, Ui, Vec2};
use photo_core::develop::{Adj, DevelopSettings};
use photo_core::geom::Point;

use super::{crop::Frame, edit};
use crate::app::Cx;
use crate::app::actions::Action;
use crate::app::develop::actions::DevelopAction;
use crate::app::develop::canvas::map::CanvasMap;
use crate::app::develop::right::{Editing, caption};
use crate::theme::{palette, space};
use crate::widgets::AdjSlider;

const GRIP: f32 = 10.0;

#[derive(Default)]
pub(crate) struct Guide {
    points: Vec<Point>,
    drag: Option<(usize, Vec2)>,
    grid: bool,
    // A tool opened from the Lens Corrections panel may be above the
    // visible part of the right column. Reveal it once, then allow scrolling.
    pub(super) reveal: bool,
}

impl Guide {
    pub(super) fn open(&mut self) {
        *self = Self {
            reveal: true,
            ..Self::default()
        };
    }

    pub(super) fn clear(&mut self) {
        self.points.clear();
        self.drag = None;
    }

    pub(super) fn remove_last(&mut self) {
        self.points.pop();
        self.drag = None;
    }

    fn hit(&self, map: &CanvasMap, at: Pos2) -> Option<(usize, Vec2)> {
        self.points
            .iter()
            .enumerate()
            .filter_map(|(index, &point)| {
                let offset = map.source_to_screen(point)? - at;
                (offset.length() <= GRIP).then_some((index, offset))
            })
            .min_by(|(_, a), (_, b)| a.length_sq().total_cmp(&b.length_sq()))
    }
}

fn apply(cx: &mut Cx<'_>, next: DevelopSettings, guided: bool) {
    if guided {
        edit(cx, next);
    } else {
        cx.act(Action::Develop(DevelopAction::Apply(Box::new(next))));
    }
}

/// Copy the suggested amount once. The manual slider still owns the value.
pub(crate) fn camera_button(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing, guided: bool) {
    if editing.kind != photo_core::meta::FileKind::Raw {
        return;
    }
    let estimate = cx
        .engine
        .develop()
        .and_then(|session| session.camera_distortion());
    let label = match estimate {
        Some(value) => format!("Camera estimate {value:+.0}"),
        None => "Camera estimate".to_owned(),
    };
    let enabled = estimate.is_some_and(|value| value != editing.settings.lens.distortion);
    let reason = if !editing.editable() {
        "This photo is read only"
    } else if !editing.decoded {
        "Waiting for the RAW image"
    } else if estimate.is_some() {
        "The slider already matches the camera estimate"
    } else {
        "No reliable estimate for this photo. Use the slider or mark a straight edge."
    };
    if ui
        .add_enabled(enabled && editing.editable(), Button::new(label).small())
        .accessible_name("Use camera distortion estimate")
        .on_hover_text(
            "Set Distortion from this RAW’s lens data. Check the grid and fine-tune the slider.",
        )
        .on_disabled_hover_text(reason)
        .clicked()
        && let Some(value) = estimate
    {
        let mut next = editing.settings.clone();
        next.lens.distortion = value;
        apply(cx, next, guided);
    }
}

/// A manual or guided adjustment to the distortion stages can leave
/// repeated edge pixels. Trim only when asked. In the tool this joins the
/// fit in the same draft, otherwise it's an ordinary one-step crop.
pub(crate) fn trim_row(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing, guided: bool) {
    let trim = Frame::of(cx, &editing.settings)
        .and_then(|frame| frame.geometry.trimmed_crop(&editing.settings.crop));
    let clicked = ui
        .horizontal(|ui| {
            if !guided {
                ui.checkbox(&mut cx.ui.develop.tools.lens_grid, "Show grid");
            }
            let button = ui
                .add_enabled(trim.is_some(), Button::new("Trim edges").small())
                .on_hover_text(
                    "Crop away extended borders, keeping the current centre and aspect ratio",
                )
                .on_disabled_hover_text("No smaller crop is needed or possible around this centre");
            if guided && let Some((w, h)) = cx.engine.develop().and_then(|s| s.output_size()) {
                ui.label(
                    RichText::new(format!("{w} × {h}"))
                        .small()
                        .color(palette::TEXT_DIM),
                );
            }
            button.clicked()
        })
        .inner;
    if trim.is_some() {
        ui.label(
            RichText::new("Trim edges to remove stretched borders.")
                .small()
                .color(palette::WARNING),
        );
    }
    if clicked && let Some(rect) = trim {
        let mut next = editing.settings.clone();
        next.crop.rect = Some(rect);
        apply(cx, next, guided);
    }
}

pub(super) fn panel(ui: &mut Ui, cx: &mut Cx<'_>, editing: &Editing) {
    let Some(frame) = Frame::of(cx, &editing.settings) else {
        ui.label("Waiting for the photo…");
        return;
    };
    let guide = &mut cx.ui.develop.tools.lens;
    let count = guide.points.len();
    let fit = <[Point; 3]>::try_from(guide.points.as_slice())
        .ok()
        .and_then(|points| frame.geometry.fit_distortion(points));
    let note = match (count, fit) {
        (0, _) => {
            "Click one end of a long edge that should be straight. Choose one away from the centre."
        }
        (1, _) => "Click halfway along the same edge, following its bend.",
        (2, _) => "Click the other end of the edge.",
        (_, None) => "Try a longer edge away from the centre. Drag a point to refine it.",
        (_, Some(_)) => "Fit the line or drag the points to refine it.",
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{count} / 3 points")).color(palette::ACCENT_STRONG));
        ui.separator();
        ui.checkbox(&mut guide.grid, "Show grid");
    });
    let ink = if count == 3 && fit.is_none() {
        palette::WARNING
    } else {
        palette::TEXT
    };
    ui.label(RichText::new(note).color(ink));
    ui.add_space(space::SM);
    let mut value = editing.settings.lens.distortion;
    let mut changed = false;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                fit.is_some(),
                Button::new("Fit line").fill(palette::ACCENT_DIM),
            )
            .clicked()
            && let Some(amount) = fit
        {
            value = amount;
            changed = true;
        }
        if ui
            .add_enabled(count > 0, Button::new("Clear points"))
            .clicked()
        {
            guide.clear();
        } else if let Some(amount) = fit {
            ui.label(RichText::new(format!("{amount:+.0}")).color(palette::ACCENT_STRONG));
        }
    });
    ui.add_space(space::MD);
    if editing.kind == photo_core::meta::FileKind::Raw {
        caption(ui, "Distortion", |ui| camera_button(ui, cx, editing, true));
    }
    let adj = Adj::LensDistortion;
    let slider = AdjSlider::new(adj.spec(), &mut value, adj.default_for(editing.kind))
        .name_prefix("Guide")
        .show(ui);
    if (changed || slider.changed) && value != editing.settings.lens.distortion {
        let mut next = editing.settings.clone();
        next.lens.distortion = value;
        edit(cx, next);
    }
    trim_row(ui, cx, editing, true);
}

fn source_at(map: &CanvasMap, pos: Pos2) -> Option<Point> {
    if !map.photo_rect().contains(pos) {
        return None;
    }
    let point = map.screen_to_source(pos);
    let size = map.source_size();
    ((0.0..=size.x).contains(&point.x) && (0.0..=size.y).contains(&point.y)).then_some(point)
}

pub(super) fn interact(ui: &Ui, guide: &mut Guide, map: &CanvasMap, response: &Response) {
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());
    if response.drag_started() {
        guide.drag = ui
            .input(|input| input.pointer.press_origin())
            .and_then(|from| guide.hit(map, from));
    }
    if let Some(pos) = pointer {
        let hit = guide.hit(map, pos);
        if response.hovered() {
            let cursor = if hit.is_some() || guide.drag.is_some() {
                CursorIcon::Grab
            } else if guide.points.len() < 3 && source_at(map, pos).is_some() {
                CursorIcon::Crosshair
            } else {
                CursorIcon::Default
            };
            ui.ctx().set_cursor_icon(cursor);
        }
        if (response.dragged() || response.drag_stopped())
            && let Some((index, offset)) = guide.drag
            && let Some(point) = source_at(map, pos + offset)
            && let Some(old) = guide.points.get_mut(index)
            && *old != point
        {
            *old = point;
            ui.ctx().request_repaint();
        } else if response.clicked()
            && guide.points.len() < 3
            && hit.is_none()
            && let Some(point) = source_at(map, pos)
        {
            guide.points.push(point);
            ui.ctx().request_repaint();
        }
    }
    if response.drag_stopped() {
        guide.drag = None;
    }
}

/// Thin two-tone lines stay visible over both sky and shadow.
pub(crate) fn grid(painter: &Painter, rect: egui::Rect) {
    let area = rect.intersect(painter.clip_rect());
    if !area.is_positive() {
        return;
    }
    let step = (rect.height().min(rect.width()) / 10.0).clamp(24.0, 96.0);
    let first = |mid: f32, start: f32| mid + ((start - mid) / step).ceil() * step;
    let (x0, y0) = (
        first(rect.center().x, area.left()),
        first(rect.center().y, area.top()),
    );
    for stroke in [
        Stroke::new(2.0, Color32::from_black_alpha(58)),
        Stroke::new(0.7, Color32::from_white_alpha(110)),
    ] {
        let mut x = x0;
        while x < area.right() {
            painter.vline(x, area.y_range(), stroke);
            x += step;
        }
        let mut y = y0;
        while y < area.bottom() {
            painter.hline(area.x_range(), y, stroke);
            y += step;
        }
    }
}

pub(super) fn paint(painter: &Painter, guide: &Guide, map: &CanvasMap, pointer: Option<Pos2>) {
    let painter = painter.with_clip_rect(map.photo_rect());
    if guide.grid {
        grid(&painter, map.photo_rect());
    }
    let mut pins = guide
        .points
        .iter()
        .filter_map(|&point| map.source_to_screen(point))
        .collect::<Vec<_>>();
    let placed = pins.len();
    if placed < 3
        && let Some(at) = pointer
        && source_at(map, at).is_some()
    {
        pins.push(at);
    }
    // The longest chord is the straight reference even if the user
    // placed the middle mark last.
    if pins.len() >= 2 {
        let longest = [(0, 1), (1, 2), (0, 2)]
            .into_iter()
            .filter(|&(_, j)| j < pins.len())
            .map(|(i, j)| [pins[i], pins[j]])
            .max_by(|[a, b], [c, d]| a.distance_sq(*b).total_cmp(&c.distance_sq(*d)));
        if let Some(edge) = longest {
            painter.line_segment(edge, Stroke::new(3.0, Color32::from_black_alpha(156)));
            painter.line_segment(edge, Stroke::new(1.0, Color32::WHITE));
        }
    }
    for at in pins.into_iter().take(placed) {
        painter.circle_stroke(at, 5.0, Stroke::new(3.5, Color32::BLACK));
        painter.circle_stroke(at, 5.0, Stroke::new(1.6, palette::ACCENT_STRONG));
        painter.circle_filled(at, 1.3, Color32::WHITE);
    }
}
