//! What each keyboard shortcut does: one engine action, or a change of what
//! is shown. Most keys mean the same in both modules; the photo keys apply
//! to the selection in the grid and to the photo looked at elsewhere, and
//! Develop has keys of its own.

use photo_core::develop::Turn;
use photo_core::meta::Flag;
use photo_engine::{CollectionKind, Mark, Movement, Source, Target};

use super::Cx;
use super::actions::Action;
use super::develop::actions::DevelopAction;
use super::develop::tools::{self, crop};
use super::develop::{self, BeforeAfter, Tool, canvas};
use super::dialogs;
use super::input::{Arrow, Shortcut};
use super::library::{compare, filter_bar};
use super::state::{Module, View};

/// Carry out `shortcut`.
pub(crate) fn shortcut(cx: &mut Cx<'_>, ctx: &egui::Context, shortcut: Shortcut) {
    let target = target(cx);
    let in_develop = cx.ui.module == Module::Develop;
    match shortcut {
        Shortcut::View(view) => show_library(cx, view),
        Shortcut::Develop => open_develop(cx),
        Shortcut::ToggleZoom if in_develop => canvas::toggle_zoom(cx, ctx),
        Shortcut::ToggleZoom => match cx.ui.view {
            View::Loupe => cx.ui.loupe.toggle(),
            View::Grid => open_view(cx, View::Loupe),
            View::Compare | View::Survey => {}
        },
        Shortcut::RatingDown => cx.act(Action::DecreaseRating(target)),
        Shortcut::RatingUp => cx.act(Action::IncreaseRating(target)),
        // With the crop tool open, X lays the rectangle the other way.
        Shortcut::Mark {
            mark: Mark::Flag(Flag::Rejected),
            shift: false,
        } if in_develop && cx.ui.develop.tools.open == Some(Tool::Crop) => {
            crop::swap(cx);
        }
        Shortcut::Mark { mark, shift } => set_mark(cx, mark, shift),
        Shortcut::QuickCollection => cx.act(Action::ToggleQuickCollection(target)),
        Shortcut::Arrow { arrow, extend } => arrow_key(cx, arrow, extend),
        Shortcut::First => cx.act(Action::MoveActive {
            movement: Movement::First,
            extend: false,
        }),
        Shortcut::Last => cx.act(Action::MoveActive {
            movement: Movement::Last,
            extend: false,
        }),
        // What a tool changed and has not recorded is what there is to
        // undo first.
        Shortcut::Undo if in_develop && cx.ui.develop.tools.dirty => {
            tools::revert(cx);
        }
        Shortcut::Undo => cx.act(Action::Undo),
        Shortcut::Redo => cx.act(Action::Redo),
        Shortcut::SelectAll => cx.act(Action::SelectAll),
        Shortcut::SelectNone => cx.act(Action::SelectNone),
        Shortcut::Delete if in_develop && tools::delete_selected(cx) => {}
        Shortcut::Delete => delete(cx),
        // In Develop the crop turns with the photo.
        Shortcut::RotateLeft if in_develop && crop::turn(cx, Turn::Left) => {}
        Shortcut::RotateRight if in_develop && crop::turn(cx, Turn::Right) => {}
        Shortcut::RotateLeft => cx.act(Action::RotateLeft(target)),
        Shortcut::RotateRight => cx.act(Action::RotateRight(target)),
        Shortcut::Tool(key) => {
            if !in_develop {
                open_develop(cx);
            }
            if cx.ui.module == Module::Develop {
                tools::press(cx, key);
            }
        }
        Shortcut::Commit => tools::put_away(cx),
        Shortcut::Cancel => tools::discard(cx),
        Shortcut::Overlay => tools::toggle_overlay(cx),
        Shortcut::Export => dialogs::open_export(cx),
        Shortcut::VirtualCopy => cx.act(Action::CreateVirtualCopies(target)),
        Shortcut::OpenPhoto => super::open::pick(cx, ctx),
        Shortcut::Sidecars => dialogs::sidecars::open(cx),
        Shortcut::Import => dialogs::open_import(cx),
        Shortcut::New if in_develop => dialogs::open_new_snapshot(cx),
        Shortcut::New => dialogs::open_new_collection(cx, None),
        Shortcut::FindText => {
            show_library(cx, View::Grid);
            filter_bar::focus_text(cx.ui);
        }
        Shortcut::ToggleSides => cx.ui.layout.toggle_sides(),
        Shortcut::ToggleEdges => cx.ui.layout.toggle_edges(),
        Shortcut::ToggleToolbar => cx.ui.layout.toolbar = !cx.ui.layout.toolbar,
        Shortcut::Before => cx.ui.develop.toggle_before_after(BeforeAfter::Before),
        Shortcut::SideBySide => cx.ui.develop.toggle_before_after(BeforeAfter::SideBySide),
        Shortcut::Split => cx.ui.develop.toggle_before_after(BeforeAfter::Split),
        Shortcut::Clipping => cx.ui.develop.toggle_clipping(),
        Shortcut::WhiteBalancePicker => toggle_picker(cx),
        Shortcut::FullScreen => {
            let full = ctx.input(|input| input.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
        }
        Shortcut::LightsOut => cx.ui.develop.lights = cx.ui.develop.lights.next(),
        Shortcut::CopySettings => dialogs::open_copy_settings(cx),
        Shortcut::PasteSettings => {
            cx.act(Action::Develop(DevelopAction::PasteSettings(
                Target::Selected,
            )));
        }
        Shortcut::ResetSettings => {
            let reset = if in_develop { Target::Active } else { target };
            cx.act(Action::Develop(DevelopAction::ResetSettings(reset)));
        }
    }
    ctx.request_repaint();
}

/// The toolbar and keyboard mark the same photos. Shift reverses the
/// session preference for just this mark.
pub(crate) fn set_mark(cx: &mut Cx<'_>, mark: Mark, shift: bool) {
    let culling = cx.ui.module == Module::Library && matches!(cx.ui.view, View::Grid | View::Loupe);
    if shift && !culling {
        return;
    }
    cx.act(Action::Mark {
        target: target(cx),
        mark,
        advance: culling && cx.ui.auto_advance != shift,
    });
}

/// The photos a photo key applies to: the selection in the grid, the photo
/// looked at in the other views and in Develop.
pub(crate) fn target(cx: &Cx<'_>) -> Target {
    match cx.ui.module {
        Module::Library => cx.ui.view.target(),
        Module::Develop => Target::Active,
    }
}

/// D, or the module picker: develop the active photo (the first one when
/// none is active).
pub(crate) fn open_develop(cx: &mut Cx<'_>) {
    if cx.ui.module == Module::Develop {
        return;
    }
    if cx.engine.photo_count() == 0 {
        cx.say("Import photos to develop them.");
        return;
    }
    if cx.engine.active_photo().is_none() {
        cx.act(Action::MoveActive {
            movement: Movement::First,
            extend: false,
        });
    }
    cx.ui.module = Module::Develop;
    develop::follow_active(cx);
}

/// Show `view` of the Library, leaving Develop if it is shown.
pub(crate) fn show_library(cx: &mut Cx<'_>, view: View) {
    if cx.ui.module == Module::Develop {
        develop::close(cx);
        cx.ui.module = Module::Library;
    }
    open_view(cx, view);
}

/// Show `view`. A view of one photo with no photo active starts at the
/// first photo of the list.
pub(crate) fn open_view(cx: &mut Cx<'_>, view: View) {
    if view != View::Grid && cx.engine.active_photo().is_none() && cx.engine.photo_count() > 0 {
        cx.act(Action::MoveActive {
            movement: Movement::First,
            extend: false,
        });
    }
    if view == View::Compare && cx.ui.view != View::Compare {
        compare::reset(cx);
    }
    cx.ui.view = view;
}

/// W: the white-balance picker on or off, once the photo can be edited.
fn toggle_picker(cx: &mut Cx<'_>) {
    let ready = cx.engine.develop().is_some_and(|session| {
        session.output_size().is_some() && session.read_only_reason().is_none()
    });
    let picking = ready && !cx.ui.develop.picker;
    if picking {
        // The picker takes the canvas from a tool.
        tools::put_away(cx);
    }
    cx.ui.develop.picker = picking;
}

fn arrow_key(cx: &mut Cx<'_>, arrow: Arrow, extend: bool) {
    let view = match cx.ui.module {
        Module::Library => cx.ui.view,
        // Develop's filmstrip moves the way the loupe's does.
        Module::Develop => View::Loupe,
    };
    let step = match (view, arrow) {
        (View::Compare, Arrow::Left | Arrow::Up) => return compare::step_candidate(cx, -1),
        (View::Compare, Arrow::Right | Arrow::Down) => return compare::step_candidate(cx, 1),
        (View::Survey, Arrow::Left | Arrow::Up) => return step_within_selection(cx, -1),
        (View::Survey, Arrow::Right | Arrow::Down) => return step_within_selection(cx, 1),
        (_, Arrow::Left) => -1,
        (_, Arrow::Right) => 1,
        (View::Grid, Arrow::Up) => -(cx.ui.grid.columns.max(1) as isize),
        (View::Grid, Arrow::Down) => cx.ui.grid.columns.max(1) as isize,
        (_, Arrow::Up) => -1,
        (_, Arrow::Down) => 1,
    };
    cx.act(Action::MoveActive {
        movement: Movement::Step(step),
        extend,
    });
}

/// Survey: make the selected photo before or after the active one active.
fn step_within_selection(cx: &mut Cx<'_>, step: isize) {
    let selected = cx.engine.selection().selected();
    let Some(at) = cx
        .engine
        .active_photo()
        .and_then(|active| selected.iter().position(|photo| *photo == active))
    else {
        return;
    };
    let next = at
        .saturating_add_signed(step)
        .min(selected.len().saturating_sub(1));
    if let Some(photo) = selected.get(next).copied() {
        cx.act(Action::MakeActive(photo));
    }
}

/// Delete: in a collection, take the photos out of it; anywhere else, ask
/// before removing them from the catalog.
fn delete(cx: &mut Cx<'_>) {
    let target = target(cx);
    let collection = match *cx.engine.source() {
        Source::QuickCollection => Some(cx.engine.quick_collection()),
        Source::Collection(id) => cx
            .engine
            .collections()
            .iter()
            .any(|collection| collection.id == id && collection.kind == CollectionKind::Regular)
            .then_some(id),
        _ => None,
    };
    match collection {
        Some(collection) => cx.act(Action::RemoveFromCollection(collection, target)),
        None => dialogs::open_remove_photos(cx, target),
    }
}
