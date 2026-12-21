use egui::{Context, Key};

use crate::engine::interaction::Tool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusZone {
    #[default]
    Canvas,
    Sidebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerLayer {
    #[default]
    Actions,
    Tools,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerCommand {
    // Tools
    SelectTool(Tool),
    // Edit & History
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Duplicate,
    SelectAll,
    Group,
    Ungroup,
    DeleteSelection,
    // View & Zoom (strictly QWERTY row & below)
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomFit,
    ToggleGrid,
    ToggleSnap,
    // Chrome, Theme, Sidebar & Files
    ToggleLibrary,
    ToggleFocusZone,
    ToggleTheme,
    ToggleMenu,
    ToggleHelp,
    NewCanvas,
    OpenFile,
    Save,
    SaveAs,
    ExportPng,
    ExportSvg,
}

/// Manages `Ctrl` as an interactive keyboard picker (both Hold+Key chord and Tap-to-Latch).
/// Strictly uses keys on or below the QWERTY row (no number row `0-9`, no `F1-F12`).
#[derive(Debug, Default)]
pub struct PickerState {
    prev_ctrl_down: bool,
    ctrl_tap_clean: bool,
    pub ctrl_held: bool,
    pub latched: bool,
    pub layer: PickerLayer,
    pub focus_zone: FocusZone,
}

impl PickerState {
    /// True whenever UI keycap badges should illuminate to indicate the next key press triggers buttons.
    pub fn is_highlighted(&self) -> bool {
        self.ctrl_held || self.latched
    }

    pub fn disarm(&mut self) {
        self.latched = false;
        self.ctrl_tap_clean = false;
        self.layer = PickerLayer::Actions;
    }

    /// Processes pure Ctrl hold/tap state transitions (also unit-testable without egui Context).
    pub fn update_ctrl_edge(
        &mut self,
        ctrl_now: bool,
        any_other_activity: bool,
        typing_in_text: bool,
    ) {
        if typing_in_text {
            self.prev_ctrl_down = ctrl_now;
            self.ctrl_held = false;
            self.ctrl_tap_clean = false;
            self.latched = false;
            return;
        }

        if ctrl_now && !self.prev_ctrl_down {
            // Rising edge of Ctrl
            self.ctrl_tap_clean = !any_other_activity;
        } else if ctrl_now && any_other_activity {
            self.ctrl_tap_clean = false;
        } else if !ctrl_now && self.prev_ctrl_down {
            // Falling edge of Ctrl: clean tap toggles sticky latch!
            if self.ctrl_tap_clean {
                self.latched = !self.latched;
                if self.latched {
                    self.layer = PickerLayer::Actions;
                }
            }
            self.ctrl_tap_clean = false;
        }

        self.ctrl_held = ctrl_now;
        self.prev_ctrl_down = ctrl_now;
    }

    /// Inspects current frame input, updates picker highlight/latch state, and returns
    /// any triggered `PickerCommand` (strictly QWERTY row & below).
    pub fn poll(&mut self, ctx: &Context, editing_text: bool) -> Option<PickerCommand> {
        let typing = editing_text || ctx.wants_keyboard_input();

        let (ctrl_now, any_pointer_or_scroll, pressed_events) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let pointer_or_scroll = i.pointer.any_down()
                || i.pointer.any_pressed()
                || i.raw_scroll_delta != egui::Vec2::ZERO
                || i.zoom_delta() != 1.0;

            let mut events = Vec::new();
            for ev in &i.events {
                if let egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    repeat,
                    modifiers,
                } = ev
                {
                    let resolved_key = if *key == Key::Z || *physical_key == Some(Key::Z) {
                        Key::Z
                    } else {
                        *key
                    };
                    events.push((resolved_key, *modifiers, *repeat));
                }
            }
            (ctrl, pointer_or_scroll, events)
        });

        let any_activity = any_pointer_or_scroll || !pressed_events.is_empty();
        self.update_ctrl_edge(ctrl_now, any_activity, typing);

        if typing {
            return None;
        }

        // Direct high-priority Ctrl+Z (Undo) and Ctrl+Shift+Z (Redo) — works even on key repeat,
        // fast single-frame press/release, and regardless of PickerLayer!
        for &(key, ev_mods, _repeat) in &pressed_events {
            let ev_ctrl = ev_mods.ctrl || ev_mods.command || ctrl_now;
            if ev_ctrl && !ev_mods.alt && key == Key::Z {
                self.ctrl_tap_clean = false;
                if self.latched {
                    self.disarm();
                }
                return Some(if ev_mods.shift {
                    PickerCommand::Redo
                } else {
                    PickerCommand::Undo
                });
            }
        }

        if !self.is_highlighted() {
            return None;
        }

        // Handle Esc or Tab inside Picker (non-repeat)
        for &(key, _ev_mods, repeat) in &pressed_events {
            if repeat {
                continue;
            }
            if key == Key::Escape {
                self.disarm();
                return None;
            }
            if key == Key::Tab {
                self.layer = match self.layer {
                    PickerLayer::Actions => PickerLayer::Tools,
                    PickerLayer::Tools => PickerLayer::Actions,
                };
                self.ctrl_tap_clean = false;
                return None;
            }
        }

        // Dispatch the first mapped left-hand QWERTY-or-below key
        for &(key, ev_mods, repeat) in &pressed_events {
            let allow_repeat = matches!(key, Key::Z | Key::W | Key::T);
            if repeat && !allow_repeat {
                continue;
            }
            if let Some(cmd) = map_picker_key(self.layer, key, ev_mods.shift) {
                self.ctrl_tap_clean = false;
                if self.latched {
                    self.disarm();
                }
                return Some(cmd);
            }
        }

        None
    }
}

/// Maps a key press in `Ctrl` Picker mode to a command.
/// Strictly uses ONLY left-hand keys on or below the QWERTY row:
/// `Q W E R T`, `A S D F G`, `Z X C V B`, and `Space`.
pub fn map_picker_key(layer: PickerLayer, key: Key, shift: bool) -> Option<PickerCommand> {
    match layer {
        PickerLayer::Tools => match key {
            Key::Z if shift => Some(PickerCommand::Redo),
            Key::Z => Some(PickerCommand::Undo),
            Key::W => Some(PickerCommand::SelectTool(Tool::Hand)),
            Key::V => Some(PickerCommand::SelectTool(Tool::Select)),
            Key::R => Some(PickerCommand::SelectTool(Tool::Rectangle)),
            Key::D => Some(PickerCommand::SelectTool(Tool::Diamond)),
            Key::C => Some(PickerCommand::SelectTool(Tool::Ellipse)),
            Key::A => Some(PickerCommand::SelectTool(Tool::Arrow)),
            Key::S => Some(PickerCommand::SelectTool(Tool::Line)),
            Key::F => Some(PickerCommand::SelectTool(Tool::Freedraw)),
            Key::T => Some(PickerCommand::SelectTool(Tool::Text)),
            Key::E => Some(PickerCommand::SelectTool(Tool::Eraser)),
            _ => None,
        },
        PickerLayer::Actions => match key {
            // Edit & History (left hand)
            Key::Z if shift => Some(PickerCommand::Redo),
            Key::Z => Some(PickerCommand::Undo),
            Key::C if shift => Some(PickerCommand::OpenFile),
            Key::C => Some(PickerCommand::Copy),
            Key::X if shift => Some(PickerCommand::DeleteSelection),
            Key::X => Some(PickerCommand::Cut),
            Key::V => Some(PickerCommand::Paste),
            Key::A => Some(PickerCommand::SelectAll),
            Key::D if shift => Some(PickerCommand::NewCanvas),
            Key::D => Some(PickerCommand::Duplicate),
            Key::G if shift => Some(PickerCommand::Ungroup),
            Key::G => Some(PickerCommand::Group),

            // View & Zoom (left hand: W out, R reset, T in, F fit)
            Key::W => Some(PickerCommand::ZoomOut),
            Key::R if shift => Some(PickerCommand::ToggleSnap),
            Key::R => Some(PickerCommand::ZoomReset),
            Key::T => Some(PickerCommand::ZoomIn),
            Key::F if shift => Some(PickerCommand::ToggleGrid),
            Key::F => Some(PickerCommand::ZoomFit),

            // Chrome, Sidebar, Theme & Files (left hand)
            Key::B if shift => Some(PickerCommand::ToggleFocusZone),
            Key::B => Some(PickerCommand::ToggleLibrary),
            Key::Q if shift => Some(PickerCommand::ToggleHelp),
            Key::Q => Some(PickerCommand::ToggleTheme),
            Key::Space => Some(PickerCommand::ToggleMenu),
            Key::S if shift => Some(PickerCommand::SaveAs),
            Key::S => Some(PickerCommand::Save),
            Key::E if shift => Some(PickerCommand::ExportSvg),
            Key::E => Some(PickerCommand::ExportPng),
            _ => None,
        },
    }
}

/// Complete left-hand shortcut reference table (strictly QWERTY row & below, left hand only).
pub const SHORTCUT_HELP_ROWS: &[(&str, &str)] = &[
    ("Space", "AutoCAD Command Bar — type keyword (r, c, db, cache, dark...)"),
    ("Right-Click / Esc", "Unlock / finish active drawing tool → return to Select"),
    ("Ctrl (Hold / Tap)", "Highlight keycaps + Draw.io quick-connect arrows on shapes"),
    ("W / V / R / D / C", "Pan / Select / Rectangle / Diamond / Ellipse"),
    ("A / S / F / T / E", "Arrow / Line / Freedraw / Text / Eraser"),
    ("X / Tab / G", "Delete / Edit label / Bring Forward (Shift+G: Back)"),
    ("Ctrl + B / Shift + B", "Toggle Library Sidebar / Switch Canvas ↔ Sidebar focus"),
    ("Sidebar: W A S D", "Browse objects & live Chai-aur-Code notes (Space drops)"),
    ("Sidebar: Q E / F / Esc", "Switch category / Jump to Search / Return to Canvas"),
    ("Ctrl + W / R / T / F", "Zoom Out / Reset 100% / Zoom In / Fit Canvas"),
    ("Ctrl + Q / Shift + Q", "Dark-Light Theme / Keyboard Shortcuts"),
    ("Ctrl + Space", "Open / Close Menu"),
    ("Ctrl + Shift + F / R", "Cycle Dots-Grid-Off / Toggle Snap to Grid"),
    ("Ctrl + Z / Shift + Z", "Undo / Redo"),
    ("Ctrl + C / X / V / D", "Copy / Cut / Paste / Duplicate"),
    ("Ctrl + A / G / Shift+G", "Select All / Group / Ungroup"),
    ("Ctrl + S / Shift + C", "Save (Shift+S: Save As) / Open File"),
    ("Ctrl + E / Shift + E", "Export PNG / Export SVG (Shift+D: New Canvas)"),
];
