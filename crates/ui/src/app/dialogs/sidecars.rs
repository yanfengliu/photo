//! Ask once for one frozen set of sidecar paths. Keep the dialog modal
//! during the job so a read cannot land over a newer manual adjustment.

use std::path::Path;

use egui::{Button, Key, KeyboardShortcut, Modifiers, RichText, ScrollArea, Ui};
use photo_engine::{FileIssue, SidecarDirection, SidecarPlan, TaskId, TaskKind, TaskState};

use crate::app::actions::Action;
use crate::app::develop::{drafts, tools};
use crate::app::{Cx, dispatch};
use crate::theme::{palette, space};
use crate::widgets::{Dialog, DialogOutcome};

const TITLE: &str = "XMP Sidecars";

fn unavailable(cx: &Cx<'_>) -> Option<&'static str> {
    if cx.engine.is_read_only() {
        Some("The catalog is write-protected.")
    } else if cx.ui.opening.is_some()
        || cx.engine.tasks().iter().any(|task| {
            task.state == TaskState::Running
                && matches!(
                    task.kind,
                    TaskKind::Import
                        | TaskKind::AutoDevelop
                        | TaskKind::ReadMetadata
                        | TaskKind::SaveMetadata
                )
        })
    {
        Some("Wait for the active edits or file operation to finish.")
    } else if cx.engine.active_photo().is_none() && cx.engine.selection().selected().is_empty() {
        Some("Select a photo to use its XMP sidecar.")
    } else {
        None
    }
}

pub(crate) fn button(ui: &mut Ui, cx: &mut Cx<'_>) {
    let reason = unavailable(cx);
    let key = ui
        .ctx()
        .format_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S));
    if ui
        .add_enabled(reason.is_none(), Button::new("XMP…"))
        .on_hover_text(format!(
            "Save edits to XMP or read them from sidecars ({key})"
        ))
        .on_disabled_hover_text(reason.unwrap_or_default())
        .clicked()
    {
        open(cx);
    }
}

pub(crate) fn open(cx: &mut Cx<'_>) {
    if let Some(reason) = unavailable(cx) {
        cx.say(reason);
        return;
    }
    match cx.engine.sidecar_plan(&dispatch::target(cx)) {
        Ok(plan) => {
            let dialog = SidecarDialog::Confirm {
                plan,
                direction: SidecarDirection::Save,
            };
            cx.ui.dialog = Some(super::Dialog::Sidecars(Box::new(dialog)));
        }
        Err(error) => cx.say(format!("Could not inspect the originals: {error}")),
    }
}

pub(crate) enum SidecarDialog {
    Confirm {
        plan: SidecarPlan,
        direction: SidecarDirection,
    },
    // Actions run at the end of the frame. Match only the new XMP job.
    Waiting {
        previous: Option<TaskId>,
        kind: TaskKind,
        stopping: bool,
    },
}

impl SidecarDialog {
    pub(crate) fn show(&mut self, ctx: &egui::Context, cx: &mut Cx<'_>) -> bool {
        match self {
            Self::Confirm { plan, direction } => {
                let enabled = plan.files().len() > 0 && plan.conflict().is_none();
                let action = match direction {
                    SidecarDirection::Save => "Save XMP",
                    SidecarDirection::Read => "Read XMP",
                };
                let before = *direction;
                let result = Dialog::new(TITLE)
                    .confirm_label(action)
                    .can_confirm(enabled)
                    .show(ctx, |ui| confirm(ui, plan, direction));
                match result.outcome {
                    DialogOutcome::Open => return true,
                    DialogOutcome::Cancelled => return false,
                    DialogOutcome::Confirmed if before != *direction => return true,
                    DialogOutcome::Confirmed => {}
                }
                if let Some(reason) = unavailable(cx) {
                    cx.say(reason);
                    return false;
                }
                // Include the last visible value even while a draft render
                // holds a slider or a guided correction back.
                drafts::flush(cx);
                let kind = match direction {
                    SidecarDirection::Read => {
                        tools::put_away(cx);
                        TaskKind::ReadMetadata
                    }
                    SidecarDirection::Save => {
                        tools::commit(cx);
                        TaskKind::SaveMetadata
                    }
                };
                let previous = cx.engine.tasks().last().map(|task| task.id);
                cx.act(Action::TransferSidecars(
                    Box::new(std::mem::take(plan)),
                    *direction,
                ));
                *self = Self::Waiting {
                    previous,
                    kind,
                    stopping: false,
                };
                true
            }
            Self::Waiting {
                previous,
                kind,
                stopping,
            } => {
                let Some(task) = cx.engine.tasks().iter().find(|task| {
                    task.kind == *kind
                        && previous.is_none_or(|id| task.id > id)
                        && cx.engine.metadata_issues(task.id).is_some()
                }) else {
                    // A failed commit or a changed destination reports its
                    // error in a toast and never starts a job.
                    return false;
                };
                let issues = cx.engine.metadata_issues(task.id).unwrap_or_default();
                if task.state == TaskState::Running {
                    let saving = *kind == TaskKind::SaveMetadata;
                    let progress = Dialog::new(TITLE).progress().show(ctx, |ui| {
                        ui.label(if *stopping {
                            "Stopping…"
                        } else if saving {
                            "Saving edits to XMP…"
                        } else {
                            "Reading XMP…"
                        });
                        ui.add(
                            egui::ProgressBar::new(task.done as f32 / task.total.max(1) as f32)
                                .text(format!("{} of {}", task.done, task.total)),
                        );
                        if saving {
                            ui.weak("Cancelling keeps any sidecars already written.");
                        }
                    });
                    if progress.outcome == DialogOutcome::Cancelled && !*stopping {
                        *stopping = true;
                        cx.act(Action::CancelTask(task.id));
                    }
                    return true;
                }
                if task.state == TaskState::Cancelled && issues.is_empty() {
                    cx.say(stopped(*kind));
                    return false;
                }
                !issues.is_empty()
                    && report(
                        ctx,
                        issues,
                        &task.state,
                        *kind,
                        cx.engine.missing_sidecars(task.id),
                    )
            }
        }
    }
}

fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

// Put the filename first so a shared long folder cannot hide the only
// difference between the destinations. The full path stays on hover.
fn destination(ui: &mut Ui, path: &Path) {
    ui.add(egui::Label::new(RichText::new(filename(path)).strong()).truncate())
        .on_hover_text(path.display().to_string());
    if let Some(folder) = path.parent() {
        ui.add(
            egui::Label::new(RichText::new(folder.display().to_string()).color(palette::TEXT_DIM))
                .truncate(),
        )
        .on_hover_text(folder.display().to_string());
    }
}

fn confirm(ui: &mut Ui, plan: &SidecarPlan, direction: &mut SidecarDirection) {
    let count = plan.files().len();
    if count == 1 {
        let path = plan.files().next().expect("one file");
        destination(ui, path);
    } else {
        ui.strong(format!("{count} originals"));
    }
    if count > 1 {
        ui.collapsing("Review XMP paths", |ui| {
            let height =
                2.0 * ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
            ScrollArea::vertical()
                .max_height(115.0)
                .show_rows(ui, height, count, |ui, rows| {
                    for path in plan.files().skip(rows.start).take(rows.len()) {
                        destination(ui, path);
                    }
                });
        });
    }
    match plan.skipped_copies() {
        0 => {}
        1 => {
            ui.weak("1 virtual copy stays in the catalog.");
        }
        n => {
            ui.weak(format!("{n} virtual copies stay in the catalog."));
        }
    }
    ui.add_space(space::LG);
    if let Some(path) = plan.conflict() {
        ui.colored_label(
            palette::WARNING,
            format!(
                "Two originals share {}. Select one at a time.",
                filename(path)
            ),
        );
        return;
    }
    if count == 0 {
        ui.label("Select an original to save or read its edits.");
        return;
    }
    ui.horizontal(|ui| {
        ui.radio_value(direction, SidecarDirection::Save, "Save from Photo");
        ui.radio_value(direction, SidecarDirection::Read, "Read into Photo");
    });
    ui.add_space(space::MD);
    match direction {
        SidecarDirection::Save => {
            ui.label("Save current edits, ratings, flags, labels, text and keywords beside the originals.");
            ui.colored_label(palette::WARNING, "This replaces the matching fields in existing XMP files. Undo cannot restore those files.");
            ui.weak(
                "Original images stay untouched. Other editors may read only some adjustments.",
            );
        }
        SidecarDirection::Read => {
            ui.label("Replace catalog edits and metadata from each available sidecar. Originals without XMP stay unchanged.");
            ui.colored_label(palette::WARNING, "Missing ratings, flags, labels, text and keywords in a sidecar clear those fields. You can undo the read.");
            ui.weak("Photo uses its own saved settings first, then supported Camera Raw sliders if those settings are absent.");
        }
    }
}

fn stopped(kind: TaskKind) -> &'static str {
    if kind == TaskKind::SaveMetadata {
        "Stopped saving. Any sidecars already written were kept."
    } else {
        "Cancelled. No sidecar changes were applied."
    }
}

fn report(
    ctx: &egui::Context,
    issues: &[FileIssue],
    state: &TaskState,
    kind: TaskKind,
    missing: u64,
) -> bool {
    let result = Dialog::new("XMP Report").notice("Done").show(ctx, |ui| {
        if let TaskState::Failed(error) = state {
            ui.label(error);
        } else if *state == TaskState::Cancelled {
            ui.label(stopped(kind));
        } else {
            ui.label("Some files or settings could not be transferred.");
        }
        if missing == 1 {
            ui.weak("1 original had no XMP sidecar and stayed unchanged.");
        } else if missing > 1 {
            ui.weak(format!(
                "{missing} originals had no XMP sidecars and stayed unchanged."
            ));
        }
        ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for issue in issues {
                ui.separator();
                ui.strong(filename(&issue.path))
                    .on_hover_text(issue.path.display().to_string());
                ui.add(egui::Label::new(&issue.message).wrap());
            }
        });
    });
    result.outcome == DialogOutcome::Open
}
