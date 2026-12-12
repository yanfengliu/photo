//! A single-file open on the desktop. Keep the existing photo and its
//! draft until the file is accepted. The worker wakes the window on
//! completion, so opening never waits for the engine or unrelated jobs.

use std::path::PathBuf;

use egui::{Button, Context, Key, Modifiers, Ui};
use photo_engine::{TaskId, TaskKind, TaskState};

use super::{OpenError, cannot, openable, select, start, summary};
use crate::app::actions::Action;
use crate::app::{Cx, Module, PhotoApp, develop, text};

/// A request from a control or a file drop, then the job it started.
pub(crate) enum Request {
    Pick,
    Dropped(PathBuf),
    Adding { path: PathBuf, task: TaskId },
}

impl Request {
    pub(crate) fn task(&self) -> Option<TaskId> {
        match self {
            Self::Adding { task, .. } => Some(*task),
            _ => None,
        }
    }
}

fn unavailable(cx: &Cx<'_>) -> Option<&'static str> {
    if cx.ui.dialog.is_some() {
        Some("Close the dialog before opening a photo.")
    } else if cx.engine.is_read_only() {
        Some("The catalog is write-protected.")
    } else if cx.ui.opening.is_some()
        || cx
            .engine
            .tasks()
            .iter()
            .any(|task| task.kind == TaskKind::Import && task.state == TaskState::Running)
    {
        Some("Wait for the import to finish or cancel it first.")
    } else {
        None
    }
}

pub(crate) fn button(ui: &mut Ui, cx: &mut Cx<'_>, button: Button<'_>) {
    let reason = unavailable(cx);
    let shortcut = ui
        .ctx()
        .format_shortcut(&egui::KeyboardShortcut::new(Modifiers::COMMAND, Key::O));
    if ui
        .add_enabled(reason.is_none(), button)
        .on_disabled_hover_text(reason.unwrap_or_default())
        .on_hover_text(format!(
            "Open one photo in Develop ({shortcut}). The original stays in place."
        ))
        .clicked()
    {
        pick(cx, ui.ctx());
    }
}

pub(crate) fn pick(cx: &mut Cx<'_>, ctx: &Context) {
    if let Some(reason) = unavailable(cx) {
        cx.say(reason);
    } else {
        cx.ui.opening = Some(Request::Pick);
        ctx.request_repaint();
    }
}

pub(crate) fn dropped(cx: &mut Cx<'_>, ctx: &Context) {
    let files = ctx.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
    if files.is_empty() {
        return;
    }
    if let Some(reason) = unavailable(cx) {
        cx.say(reason);
    } else if let [file] = files.as_slice() {
        cx.ui.opening = Some(Request::Dropped(file.path().to_owned()));
        ctx.request_repaint();
    } else {
        cx.say("Drop one photo at a time. Use Import to add a folder.");
    }
}

impl PhotoApp {
    /// Run just after poll, before shortcuts target the active photo.
    pub(in crate::app) fn poll_open_photo(&mut self, ctx: &Context) {
        let Some(request) = self.ui.opening.take() else {
            return;
        };
        if let Some(task) = request.task()
            && self
                .engine
                .task(task)
                .is_some_and(|note| note.state == TaskState::Running)
        {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                self.actions.push(Action::CancelTask(task));
            }
            self.ui.opening = Some(request);
            return;
        }
        if let Err(error) = self.advance_open(request) {
            let message = match error {
                OpenError::Missing(path) if path.is_dir() => {
                    "Use Import to add a folder, or drop one photo here.".to_owned()
                }
                _ => format!("Could not open photo: {error}"),
            };
            self.toasts.push(message);
        }
        self.apply_actions(ctx);
        ctx.request_repaint();
    }

    fn advance_open(&mut self, request: Request) -> Result<(), OpenError> {
        let (path, imported) = match request {
            Request::Adding { path, task } => {
                if self
                    .engine
                    .task(task)
                    .is_some_and(|info| info.state == TaskState::Cancelled)
                {
                    return Ok(());
                }
                let summary = summary(&self.engine, task)?;
                let imported = summary.is_some_and(|s| !s.imported.is_empty());
                if let Some(issue) = summary.and_then(|s| s.errors.first()) {
                    if !imported {
                        return Err(cannot("import", &path, &issue.message));
                    }
                    // A sidecar problem is a warning when the image itself
                    // was accepted. The original sidecar is left untouched.
                    self.toasts
                        .push(format!("{}: {}", text::file_name(&path), issue.message));
                }
                (path, imported)
            }
            request => {
                let path = match request {
                    Request::Dropped(path) => path,
                    _ => {
                        let Some(path) = (self.pick_photo)() else {
                            return Ok(());
                        };
                        path
                    }
                };
                let path = openable(&path)?;
                if let Some(task) = start(&mut self.engine, &path)? {
                    self.ui.opening = Some(Request::Adding { path, task });
                    return Ok(());
                }
                (path, false)
            }
        };
        select(&mut self.engine, path, imported)?;
        self.ui.module = Module::Develop;
        develop::follow_active(&mut self.cx());
        Ok(())
    }
}
