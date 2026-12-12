//! The keyboard shortcuts (design §8.5).
//!
//! [`shortcut`] maps one key press to what it means, matching modifiers
//! exactly (Command is Ctrl on Windows and Linux, as egui's `command`
//! modifier already is). [`take_shortcuts`] takes the presses that are
//! shortcuts out of the frame's input, so no widget acts on them as well.
//! Nothing here runs while a text field has focus or a dialog is up, and
//! the arrow keys are left to a widget that has keyboard focus (a slider
//! nudges with them). Enter and Escape are a tool's only while one is open.

use egui::{Event, FocusDirection, Key, Modifiers};
use photo_core::meta::{ColorLabel, Flag, Rating};
use photo_engine::Mark;

use super::develop::tools::ToolKey;
use super::develop::{MaskKind, Tool};
use super::state::{Module, View};

/// Where a key press lands: the module shown and the Develop tool open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scope {
    pub(crate) module: Module,
    pub(crate) tool: Option<Tool>,
}

/// Which way an arrow key moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// What a key press asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shortcut {
    View(View),
    Develop,
    ToggleZoom,
    Mark {
        mark: Mark,
        shift: bool,
    },
    RatingDown,
    RatingUp,
    QuickCollection,
    Arrow {
        arrow: Arrow,
        extend: bool,
    },
    First,
    Last,
    Undo,
    Redo,
    SelectAll,
    SelectNone,
    Delete,
    RotateLeft,
    RotateRight,
    VirtualCopy,
    OpenPhoto,
    Sidecars,
    Import,
    /// A new collection in the Library, a new snapshot in Develop.
    New,
    FindText,
    ToggleSides,
    ToggleEdges,
    ToggleToolbar,
    /// `\`: the before view in place of the edit.
    Before,
    /// Y: before and after side by side.
    SideBySide,
    /// Shift+Y: before and after split.
    Split,
    /// J: the clipping overlays.
    Clipping,
    /// W: the white-balance picker.
    WhiteBalancePicker,
    /// F: the window full screen, or back.
    FullScreen,
    /// L: everything but the photo dimmed, then black, then lit again.
    LightsOut,
    CopySettings,
    PasteSettings,
    ResetSettings,
    /// R, Q, M, Shift+M, K: a Develop tool.
    Tool(ToolKey),
    /// Enter: keep what the open tool changed.
    Commit,
    /// Escape: drop what the open tool changed.
    Cancel,
    /// O: the red overlay of the selected mask.
    Overlay,
    /// Shift+Command+E: the Export dialog.
    Export,
}

impl Shortcut {
    /// Whether holding the key down repeats it. Only movement does: a held
    /// rating key must not set the same rating sixty times a second.
    fn repeats(self) -> bool {
        matches!(self, Self::Arrow { .. } | Self::RatingDown | Self::RatingUp)
    }
}

/// What `key` pressed with `modifiers` means, if anything.
pub(crate) fn shortcut(key: Key, modifiers: Modifiers) -> Option<Shortcut> {
    // Alt, and Control on a Mac, are not part of any shortcut.
    if modifiers.alt || (modifiers.ctrl && !modifiers.command) {
        return None;
    }
    let (command, shift) = (modifiers.command, modifiers.shift);
    let arrow = |arrow| {
        (!command).then_some(Shortcut::Arrow {
            arrow,
            extend: shift,
        })
    };
    match key {
        Key::ArrowLeft => return arrow(Arrow::Left),
        Key::ArrowRight => return arrow(Arrow::Right),
        Key::ArrowUp => return arrow(Arrow::Up),
        Key::ArrowDown => return arrow(Arrow::Down),
        _ => {}
    }
    let mark = |mark| Shortcut::Mark { mark, shift };
    let rating = |stars| mark(Mark::Rating(Rating::new(stars)));
    let found = match (command, shift, key) {
        (false, false, Key::G) => Shortcut::View(View::Grid),
        (false, false, Key::E) => Shortcut::View(View::Loupe),
        (false, false, Key::C) => Shortcut::View(View::Compare),
        (false, false, Key::N) => Shortcut::View(View::Survey),
        (false, false, Key::D) => Shortcut::Develop,
        (false, false, Key::Space | Key::Z) => Shortcut::ToggleZoom,
        (false, _, Key::Num0) => rating(0),
        (false, _, Key::Num1) => rating(1),
        (false, _, Key::Num2) => rating(2),
        (false, _, Key::Num3) => rating(3),
        (false, _, Key::Num4) => rating(4),
        (false, _, Key::Num5) => rating(5),
        (false, false, Key::OpenBracket) => Shortcut::RatingDown,
        (false, false, Key::CloseBracket) => Shortcut::RatingUp,
        (false, _, Key::P) => mark(Mark::Flag(Flag::Picked)),
        (false, _, Key::X) => mark(Mark::Flag(Flag::Rejected)),
        (false, _, Key::U) => mark(Mark::Flag(Flag::Unflagged)),
        (false, _, Key::Num6) => mark(Mark::ToggleLabel(ColorLabel::Red)),
        (false, _, Key::Num7) => mark(Mark::ToggleLabel(ColorLabel::Yellow)),
        (false, _, Key::Num8) => mark(Mark::ToggleLabel(ColorLabel::Green)),
        (false, _, Key::Num9) => mark(Mark::ToggleLabel(ColorLabel::Blue)),
        (false, false, Key::B) => Shortcut::QuickCollection,
        (false, false, Key::Home) => Shortcut::First,
        (false, false, Key::End) => Shortcut::Last,
        (false, false, Key::Delete | Key::Backspace) => Shortcut::Delete,
        (false, false, Key::T) => Shortcut::ToggleToolbar,
        (false, false, Key::Tab) => Shortcut::ToggleSides,
        (false, true, Key::Tab) => Shortcut::ToggleEdges,
        (false, false, Key::Backslash) => Shortcut::Before,
        (false, false, Key::Y) => Shortcut::SideBySide,
        (false, true, Key::Y) => Shortcut::Split,
        (false, false, Key::J) => Shortcut::Clipping,
        (false, false, Key::W) => Shortcut::WhiteBalancePicker,
        (false, false, Key::F) => Shortcut::FullScreen,
        (false, false, Key::L) => Shortcut::LightsOut,
        (false, false, Key::R) => Shortcut::Tool(ToolKey::Crop),
        (false, false, Key::Q) => Shortcut::Tool(ToolKey::Heal),
        (false, false, Key::M) => Shortcut::Tool(ToolKey::Mask(MaskKind::Linear)),
        (false, true, Key::M) => Shortcut::Tool(ToolKey::Mask(MaskKind::Radial)),
        (false, false, Key::K) => Shortcut::Tool(ToolKey::Mask(MaskKind::Brush)),
        (false, false, Key::Enter) => Shortcut::Commit,
        (false, false, Key::Escape) => Shortcut::Cancel,
        (false, false, Key::O) => Shortcut::Overlay,
        (true, true, Key::E) => Shortcut::Export,
        (true, false, Key::Z) => Shortcut::Undo,
        (true, true, Key::Z) => Shortcut::Redo,
        (true, false, Key::A) => Shortcut::SelectAll,
        (true, false, Key::D) => Shortcut::SelectNone,
        (true, false, Key::OpenBracket) => Shortcut::RotateLeft,
        (true, false, Key::CloseBracket) => Shortcut::RotateRight,
        (true, false, Key::Quote) => Shortcut::VirtualCopy,
        (true, false, Key::O) => Shortcut::OpenPhoto,
        (true, false, Key::S) => Shortcut::Sidecars,
        (true, true, Key::I) => Shortcut::Import,
        (true, false, Key::N) => Shortcut::New,
        (true, false, Key::F) => Shortcut::FindText,
        (true, true, Key::C) => Shortcut::CopySettings,
        (true, true, Key::V) => Shortcut::PasteSettings,
        (true, true, Key::R) => Shortcut::ResetSettings,
        _ => return None,
    };
    Some(found)
}

/// Whether `shortcut` means anything in `scope`. Those that do not are
/// left in the input for the widgets.
fn applies(shortcut: Shortcut, scope: Scope) -> bool {
    let develop = scope.module == Module::Develop;
    match shortcut {
        Shortcut::Mark { shift: true, .. } => !develop,
        Shortcut::Before
        | Shortcut::SideBySide
        | Shortcut::Split
        | Shortcut::Clipping
        | Shortcut::WhiteBalancePicker
        | Shortcut::LightsOut => develop,
        Shortcut::Commit | Shortcut::Cancel => develop && scope.tool.is_some(),
        Shortcut::Overlay => develop && scope.tool == Some(Tool::Mask),
        _ => true,
    }
}

/// Take this frame's shortcut presses for `scope` out of its input, oldest
/// first.
///
/// While a widget has keyboard focus, the arrow keys are its own. A Tab
/// that is a shortcut also cancels the keyboard-focus move egui started for
/// it when the frame began.
pub(crate) fn take_shortcuts(ctx: &egui::Context, scope: Scope) -> Vec<Shortcut> {
    let focused = ctx.memory(|memory| memory.focused().is_some());
    let mut found = Vec::new();
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            // Shift+1 can arrive as "!" with a physical 1. Keep logical
            // letters and digits, falling back only for shifted number keys.
            let binding = shortcut(*key, *modifiers).or_else(|| {
                let physical = (*physical_key)?;
                if modifiers.shift && (Key::Num0..=Key::Num9).contains(&physical) {
                    shortcut(physical, *modifiers)
                } else {
                    None
                }
            });
            let Some(shortcut) = binding else {
                return true;
            };
            if !applies(shortcut, scope) || (focused && matches!(shortcut, Shortcut::Arrow { .. }))
            {
                return true;
            }
            if *pressed && (!*repeat || shortcut.repeats()) {
                found.push(shortcut);
            }
            false
        });
    });
    if found
        .iter()
        .any(|shortcut| matches!(shortcut, Shortcut::ToggleSides | Shortcut::ToggleEdges))
    {
        ctx.memory_mut(|memory| memory.move_focus(FocusDirection::None));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT_COMMAND: Modifiers = Modifiers {
        alt: false,
        ctrl: false,
        shift: true,
        mac_cmd: false,
        command: true,
    };

    #[test]
    fn plain_keys_rate_flag_label_and_switch_views() {
        let plain = |key| shortcut(key, Modifiers::NONE);
        let mark = |mark| Some(Shortcut::Mark { mark, shift: false });
        assert_eq!(plain(Key::Num0), mark(Mark::Rating(Rating::UNRATED)));
        assert_eq!(plain(Key::Num5), mark(Mark::Rating(Rating::new(5))));
        assert_eq!(plain(Key::P), mark(Mark::Flag(Flag::Picked)));
        assert_eq!(plain(Key::X), mark(Mark::Flag(Flag::Rejected)));
        assert_eq!(plain(Key::U), mark(Mark::Flag(Flag::Unflagged)));
        assert_eq!(plain(Key::Num6), mark(Mark::ToggleLabel(ColorLabel::Red)));
        assert_eq!(plain(Key::Num9), mark(Mark::ToggleLabel(ColorLabel::Blue)));
        assert_eq!(plain(Key::G), Some(Shortcut::View(View::Grid)));
        assert_eq!(plain(Key::E), Some(Shortcut::View(View::Loupe)));
        assert_eq!(plain(Key::C), Some(Shortcut::View(View::Compare)));
        assert_eq!(plain(Key::N), Some(Shortcut::View(View::Survey)));
        assert_eq!(plain(Key::Space), Some(Shortcut::ToggleZoom));
        assert_eq!(plain(Key::Backspace), Some(Shortcut::Delete));
        assert_eq!(plain(Key::H), None);
    }

    const LIBRARY: Scope = Scope {
        module: Module::Library,
        tool: None,
    };

    fn develop(tool: Option<Tool>) -> Scope {
        Scope {
            module: Module::Develop,
            tool,
        }
    }

    #[test]
    fn the_tool_keys_open_tools_and_enter_and_escape_are_a_tools_only_while_one_is_open() {
        let plain = |key| shortcut(key, Modifiers::NONE);
        assert_eq!(plain(Key::R), Some(Shortcut::Tool(ToolKey::Crop)));
        assert_eq!(plain(Key::Q), Some(Shortcut::Tool(ToolKey::Heal)));
        assert_eq!(
            plain(Key::M),
            Some(Shortcut::Tool(ToolKey::Mask(MaskKind::Linear)))
        );
        assert_eq!(
            shortcut(Key::M, Modifiers::SHIFT),
            Some(Shortcut::Tool(ToolKey::Mask(MaskKind::Radial)))
        );
        assert_eq!(
            plain(Key::K),
            Some(Shortcut::Tool(ToolKey::Mask(MaskKind::Brush)))
        );
        assert_eq!(shortcut(Key::E, SHIFT_COMMAND), Some(Shortcut::Export));
        assert_eq!(plain(Key::Enter), Some(Shortcut::Commit));
        assert_eq!(plain(Key::Escape), Some(Shortcut::Cancel));
        for key in [Shortcut::Commit, Shortcut::Cancel] {
            assert!(!applies(key, LIBRARY));
            assert!(!applies(key, develop(None)), "left for the widgets");
            assert!(applies(key, develop(Some(Tool::Crop))));
        }
        assert!(applies(Shortcut::Overlay, develop(Some(Tool::Mask))));
        assert!(!applies(Shortcut::Overlay, develop(Some(Tool::Heal))));
        assert!(applies(Shortcut::Tool(ToolKey::Crop), LIBRARY));
        assert!(applies(Shortcut::Export, LIBRARY));
    }

    #[test]
    fn a_shifted_digit_reported_as_punctuation_still_rates_only_once() {
        let ctx = egui::Context::default();
        ctx.input_mut(|input| {
            for repeat in [false, true] {
                input.events.push(Event::Key {
                    key: Key::Exclamationmark,
                    physical_key: Some(Key::Num1),
                    pressed: true,
                    repeat,
                    modifiers: Modifiers::SHIFT,
                });
            }
        });
        assert_eq!(
            take_shortcuts(&ctx, LIBRARY),
            [shortcut(Key::Num1, Modifiers::SHIFT).unwrap()]
        );
    }

    #[test]
    fn modifiers_are_matched_exactly() {
        assert_eq!(shortcut(Key::Z, Modifiers::COMMAND), Some(Shortcut::Undo));
        assert_eq!(shortcut(Key::Z, SHIFT_COMMAND), Some(Shortcut::Redo));
        assert_eq!(shortcut(Key::I, SHIFT_COMMAND), Some(Shortcut::Import));
        assert_eq!(shortcut(Key::I, Modifiers::COMMAND), None);
        assert_eq!(shortcut(Key::N, Modifiers::COMMAND), Some(Shortcut::New));
        assert_eq!(
            shortcut(Key::Tab, Modifiers::SHIFT),
            Some(Shortcut::ToggleEdges)
        );
        assert_eq!(
            shortcut(Key::Num3, Modifiers::COMMAND),
            None,
            "not a rating"
        );
        assert_eq!(shortcut(Key::G, Modifiers::ALT), None);
        let mac_control = Modifiers {
            ctrl: true,
            ..Modifiers::NONE
        };
        assert_eq!(shortcut(Key::A, mac_control), None);
    }

    #[test]
    fn the_develop_keys_are_there_and_take_their_modifiers() {
        let plain = |key| shortcut(key, Modifiers::NONE);
        assert_eq!(plain(Key::Backslash), Some(Shortcut::Before));
        assert_eq!(plain(Key::Y), Some(Shortcut::SideBySide));
        assert_eq!(shortcut(Key::Y, Modifiers::SHIFT), Some(Shortcut::Split));
        assert_eq!(plain(Key::J), Some(Shortcut::Clipping));
        assert_eq!(plain(Key::W), Some(Shortcut::WhiteBalancePicker));
        assert_eq!(plain(Key::F), Some(Shortcut::FullScreen));
        assert_eq!(plain(Key::L), Some(Shortcut::LightsOut));
        assert_eq!(
            shortcut(Key::F, Modifiers::COMMAND),
            Some(Shortcut::FindText)
        );
        assert_eq!(
            shortcut(Key::C, SHIFT_COMMAND),
            Some(Shortcut::CopySettings)
        );
        assert_eq!(
            shortcut(Key::V, SHIFT_COMMAND),
            Some(Shortcut::PasteSettings)
        );
        assert_eq!(
            shortcut(Key::R, SHIFT_COMMAND),
            Some(Shortcut::ResetSettings)
        );
        assert_eq!(
            shortcut(Key::C, Modifiers::COMMAND),
            None,
            "the clipboard's own"
        );
        assert!(applies(Shortcut::Clipping, develop(None)));
        assert!(!applies(Shortcut::Clipping, LIBRARY));
        assert!(applies(Shortcut::CopySettings, LIBRARY));
    }

    #[test]
    fn shift_extends_an_arrow_and_only_movement_repeats() {
        assert_eq!(
            shortcut(Key::ArrowRight, Modifiers::SHIFT),
            Some(Shortcut::Arrow {
                arrow: Arrow::Right,
                extend: true
            })
        );
        assert_eq!(shortcut(Key::ArrowRight, Modifiers::COMMAND), None);
        assert!(shortcut(Key::ArrowDown, Modifiers::NONE).is_some_and(Shortcut::repeats));
        assert!(!shortcut(Key::Num3, Modifiers::NONE).unwrap().repeats());
        assert!(!shortcut(Key::Num3, Modifiers::SHIFT).unwrap().repeats());
    }
}
