use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, Id, Key, Margin, Order, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, TextEdit, Vec2,
};

use crate::engine::interaction::Tool;
use crate::engine::keyboard::PickerCommand;
use crate::model::{GridStyle, StencilKind};
use crate::ui::theme::ThemePalette;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteAction {
    Tool(Tool),
    Command(PickerCommand),
    SetGrid(GridStyle),
    ClearCanvas,
}

#[derive(Debug, Clone)]
pub struct PaletteEntry {
    pub keyword: String,
    pub title: String,
    pub subtitle: String,
    pub aliases: Vec<String>,
    pub action: PaletteAction,
}

#[derive(Default)]
pub struct CommandPaletteState {
    pub open: bool,
    pub just_opened: bool,
    pub query: String,
    pub selected_idx: usize,
    pub last_action: Option<(String, PaletteAction)>,
}

impl CommandPaletteState {
    pub fn open_palette(&mut self) {
        self.open = true;
        self.just_opened = true;
        self.query.clear();
        self.selected_idx = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.just_opened = false;
        self.query.clear();
        self.selected_idx = 0;
    }
}

pub fn all_palette_entries() -> Vec<PaletteEntry> {
    let mut entries = vec![
        entry("r", "Rectangle / Box", "Tool — draw boxes (Right-click to finish)", &["rect", "box", "square", "rectangle"], PaletteAction::Tool(Tool::Rectangle)),
        entry("c", "Circle / Ellipse", "Tool — draw circles & ellipses", &["circle", "ellipse", "oval"], PaletteAction::Tool(Tool::Ellipse)),
        entry("d", "Diamond", "Tool — draw decision diamonds", &["diamond", "decision", "rhombus"], PaletteAction::Tool(Tool::Diamond)),
        entry("a", "Arrow", "Tool — draw smart arrows", &["arrow", "connect", "link"], PaletteAction::Tool(Tool::Arrow)),
        entry("s", "Line", "Tool — draw straight lines", &["line", "segment", "l"], PaletteAction::Tool(Tool::Line)),
        entry("f", "Freedraw / Pencil", "Tool — freehand drawing", &["free", "freedraw", "pen", "pencil", "draw"], PaletteAction::Tool(Tool::Freedraw)),
        entry("t", "Text", "Tool — write text anywhere", &["text", "write", "label", "note"], PaletteAction::Tool(Tool::Text)),
        entry("e", "Eraser", "Tool — erase objects", &["erase", "eraser", "rubber"], PaletteAction::Tool(Tool::Eraser)),
        entry("v", "Select", "Tool — select, move & resize", &["select", "pointer", "move"], PaletteAction::Tool(Tool::Select)),
        entry("w", "Pan / Hand", "Tool — pan the infinite canvas", &["pan", "hand", "grab"], PaletteAction::Tool(Tool::Hand)),
        // Actions
        entry("undo", "Undo", "Action — undo last change (Ctrl+Z)", &["z", "back"], PaletteAction::Command(PickerCommand::Undo)),
        entry("redo", "Redo", "Action — redo change (Ctrl+Shift+Z)", &["rz", "forward"], PaletteAction::Command(PickerCommand::Redo)),
        entry("dup", "Duplicate", "Action — duplicate selection (Ctrl+D)", &["duplicate", "clone", "copy"], PaletteAction::Command(PickerCommand::Duplicate)),
        entry("del", "Delete Selection", "Action — remove selected objects (X)", &["delete", "remove", "x"], PaletteAction::Command(PickerCommand::DeleteSelection)),
        entry("group", "Group", "Action — group selected objects (Ctrl+G)", &["g", "combine"], PaletteAction::Command(PickerCommand::Group)),
        entry("ungroup", "Ungroup", "Action — ungroup selection (Ctrl+Shift+G)", &["ug", "split"], PaletteAction::Command(PickerCommand::Ungroup)),
        entry("dark", "Toggle Dark / Light Mode", "Theme — switch color mode (Ctrl+Q)", &["light", "theme", "mode", "night"], PaletteAction::Command(PickerCommand::ToggleTheme)),
        entry("lib", "Toggle Object Library", "UI — open/close sidebar (Ctrl+B)", &["library", "sidebar", "objects", "stencils"], PaletteAction::Command(PickerCommand::ToggleLibrary)),
        entry("dots", "Background: Dots", "Canvas — anti-aliased dot grid", &["dot", "dotted"], PaletteAction::SetGrid(GridStyle::Dots)),
        entry("grid", "Background: Grid Lines", "Canvas — subtle square gridlines", &["lines", "squares"], PaletteAction::SetGrid(GridStyle::Lines)),
        entry("nogrid", "Background: Off", "Canvas — clean solid background", &["off", "plain", "hide grid"], PaletteAction::SetGrid(GridStyle::Off)),
        entry("snap", "Toggle Snap to Grid", "Canvas — snap placement to grid", &["magnet"], PaletteAction::Command(PickerCommand::ToggleSnap)),
        entry("fit", "Zoom to Fit", "View — fit all objects in view (Ctrl+F)", &["zoom fit", "center"], PaletteAction::Command(PickerCommand::ZoomFit)),
        entry("reset", "Reset Zoom (100%)", "View — reset zoom to 100% (Ctrl+R)", &["100", "zoom reset"], PaletteAction::Command(PickerCommand::ZoomReset)),
        entry("zin", "Zoom In", "View — zoom closer (Ctrl+T)", &["zoom in", "plus"], PaletteAction::Command(PickerCommand::ZoomIn)),
        entry("zout", "Zoom Out", "View — zoom wider (Ctrl+W)", &["zoom out", "minus"], PaletteAction::Command(PickerCommand::ZoomOut)),
        entry("save", "Save Diagram", "File — save .excalidraw JSON (Ctrl+S)", &["write file"], PaletteAction::Command(PickerCommand::Save)),
        entry("open", "Open Diagram...", "File — open .excalidraw JSON", &["load"], PaletteAction::Command(PickerCommand::OpenFile)),
        entry("new", "New Canvas", "File — start a blank diagram", &["blank"], PaletteAction::Command(PickerCommand::NewCanvas)),
        entry("png", "Export PNG (2x HD)...", "Export — raster PNG image (Ctrl+E)", &["image", "export png"], PaletteAction::Command(PickerCommand::ExportPng)),
        entry("svg", "Export SVG...", "Export — scalable vector SVG (Ctrl+Shift+E)", &["vector", "export svg"], PaletteAction::Command(PickerCommand::ExportSvg)),
        entry("clear", "Clear Canvas", "Canvas — remove all elements", &["wipe", "empty"], PaletteAction::ClearCanvas),
        entry("help", "Keyboard Shortcuts", "UI — show shortcut reference", &["shortcuts", "keys"], PaletteAction::Command(PickerCommand::ToggleHelp)),
    ];

    // Add all 30 built-in sidebar stencils so users can invoke `db`, `cache`, `server`, `cloud`, etc. directly from Space!
    for &stencil in StencilKind::ALL {
        let meta = stencil.meta();
        let primary_kw = match stencil {
            StencilKind::ReplicatedDb => "cluster".to_string(),
            _ => meta
                .keywords
                .first()
                .copied()
                .unwrap_or(meta.name)
                .to_lowercase(),
        };
        let mut aliases: Vec<String> = meta.keywords.iter().map(|s| s.to_lowercase()).collect();
        aliases.push(meta.name.to_lowercase());
        entries.push(PaletteEntry {
            keyword: primary_kw,
            title: format!("Place: {}", meta.name),
            subtitle: format!("Object — {} (Left-click to stamp, Right-click to finish)", meta.category.label()),
            aliases,
            action: PaletteAction::Tool(Tool::PlaceStencil(stencil)),
        });
    }

    entries
}

fn entry(
    keyword: &str,
    title: &str,
    subtitle: &str,
    aliases: &[&str],
    action: PaletteAction,
) -> PaletteEntry {
    PaletteEntry {
        keyword: keyword.to_string(),
        title: title.to_string(),
        subtitle: subtitle.to_string(),
        aliases: aliases.iter().map(|s| s.to_lowercase()).collect(),
        action,
    }
}

/// Scores and filters palette entries for an AutoCAD-style keyword query.
pub fn filter_palette_entries(query: &str) -> Vec<PaletteEntry> {
    let q = query.trim().to_lowercase();
    let all = all_palette_entries();
    if q.is_empty() {
        return all.into_iter().take(8).collect();
    }

    let mut scored: Vec<(i32, PaletteEntry)> = all
        .into_iter()
        .filter_map(|item| {
            let kw = item.keyword.to_lowercase();
            let title = item.title.to_lowercase();
            let score = if kw == q {
                1000
            } else if item.aliases.iter().any(|a| a == &q) {
                900
            } else if kw.starts_with(&q) {
                800 - (kw.len() as i32)
            } else if item.aliases.iter().any(|a| a.starts_with(&q)) {
                700
            } else if title.starts_with(&q) {
                650
            } else if title.contains(&q) {
                500
            } else if item.aliases.iter().any(|a| a.contains(&q)) {
                450
            } else if item.subtitle.to_lowercase().contains(&q) {
                300
            } else {
                return None;
            };
            Some((score, item))
        })
        .collect();

    // Stable sort by score descending so canonical definition order wins ties
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(8).map(|(_, e)| e).collect()
}

pub fn show_command_palette(
    ctx: &Context,
    viewport: Rect,
    state: &mut CommandPaletteState,
    palette: &ThemePalette,
) -> Option<(String, PaletteAction)> {
    if !state.open {
        return None;
    }

    let matches = filter_palette_entries(&state.query);
    if !matches.is_empty() && state.selected_idx >= matches.len() {
        state.selected_idx = matches.len() - 1;
    }

    let mut executed: Option<(String, PaletteAction)> = None;
    let mut should_close = false;

    // Navigation & commit keys before rendering TextEdit
    let (up, down, enter, esc, right_click) = ctx.input(|i| {
        (
            i.key_pressed(Key::ArrowUp) || (i.key_pressed(Key::Tab) && i.modifiers.shift),
            i.key_pressed(Key::ArrowDown) || (i.key_pressed(Key::Tab) && !i.modifiers.shift),
            i.key_pressed(Key::Enter),
            i.key_pressed(Key::Escape),
            i.pointer.button_pressed(egui::PointerButton::Secondary),
        )
    });

    if esc || right_click {
        state.close();
        return None;
    }

    if !matches.is_empty() {
        if up {
            state.selected_idx = if state.selected_idx == 0 {
                matches.len() - 1
            } else {
                state.selected_idx - 1
            };
        } else if down {
            state.selected_idx = (state.selected_idx + 1) % matches.len();
        }
    }

    let panel_w = 430.0_f32.min(viewport.width() - 40.0).max(280.0);
    let pos = Pos2::new(viewport.center().x - panel_w * 0.5, viewport.top() + 74.0);

    Area::new(Id::new("autocad_command_palette"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            palette.card_frame(Margin::same(10)).show(ui, |ui| {
                ui.set_width(panel_w);

                // Prompt row (AutoCAD style `>_` command input)
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CMD ›")
                            .size(13.5)
                            .strong()
                            .monospace()
                            .color(palette.accent),
                    );
                    let hint = if let Some((ref last_name, _)) = state.last_action {
                        format!("Type keyword (r, c, a, db, cache, dark...) or Enter to repeat '{}'", last_name)
                    } else {
                        "Type keyword: r (rect), c (circle), a (arrow), db, cache, dark...".to_string()
                    };
                    let resp = ui.add(
                        TextEdit::singleline(&mut state.query)
                            .id(Id::new("autocad_cmd_input"))
                            .desired_width(ui.available_width())
                            .font(FontId::monospace(13.5))
                            .hint_text(hint),
                    );
                    if state.just_opened {
                        resp.request_focus();
                        state.just_opened = false;
                    }
                    if resp.changed() {
                        state.selected_idx = 0;
                    }
                });

                // AutoCAD-style: pressing Space after typing a keyword immediately triggers the match!
                let space_commit = !state.just_opened
                    && state.query.ends_with(' ')
                    && !state.query.trim().is_empty()
                    && !state.query.trim().contains(' ');

                if space_commit {
                    let clean_q = state.query.trim().to_string();
                    let space_matches = filter_palette_entries(&clean_q);
                    if let Some(m) = space_matches.get(state.selected_idx).or_else(|| space_matches.first()) {
                        executed = Some((m.title.clone(), m.action));
                        should_close = true;
                    }
                } else if enter {
                    if state.query.trim().is_empty() {
                        if let Some(last) = state.last_action.clone() {
                            executed = Some(last);
                            should_close = true;
                        } else if let Some(m) = matches.first() {
                            executed = Some((m.title.clone(), m.action));
                            should_close = true;
                        }
                    } else if let Some(m) = matches.get(state.selected_idx).or_else(|| matches.first()) {
                        executed = Some((m.title.clone(), m.action));
                        should_close = true;
                    }
                }

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);

                if matches.is_empty() {
                    ui.label(
                        RichText::new("No matching command — try r, c, d, a, s, t, db, cache, server, dark, grid...")
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                } else {
                    for (idx, item) in matches.iter().enumerate() {
                        let selected = idx == state.selected_idx;
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 32.0),
                            Sense::click(),
                        );
                        let bg = if selected {
                            palette.active_bg
                        } else if resp.hovered() {
                            palette.hover_bg
                        } else {
                            Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                        if selected {
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(6),
                                Stroke::new(1.0, palette.accent),
                                StrokeKind::Inside,
                            );
                        }

                        // Keyword pill on the left
                        let kw_w = (item.keyword.len() as f32 * 7.2 + 12.0).max(34.0);
                        let kw_rect = Rect::from_min_size(
                            Pos2::new(rect.left() + 6.0, rect.center().y - 10.0),
                            Vec2::new(kw_w, 20.0),
                        );
                        ui.painter().rect_filled(
                            kw_rect,
                            CornerRadius::same(4),
                            if selected { palette.accent } else { palette.input_bg },
                        );
                        ui.painter().text(
                            kw_rect.center(),
                            Align2::CENTER_CENTER,
                            &item.keyword,
                            FontId::monospace(11.0),
                            if selected { Color32::WHITE } else { palette.accent },
                        );

                        // Title + muted subtitle
                        let text_x = kw_rect.right() + 10.0;
                        ui.painter().text(
                            Pos2::new(text_x, rect.center().y - 5.5),
                            Align2::LEFT_CENTER,
                            &item.title,
                            FontId::proportional(12.5),
                            if selected { palette.active_fg } else { palette.text_primary },
                        );
                        ui.painter().text(
                            Pos2::new(text_x, rect.center().y + 7.5),
                            Align2::LEFT_CENTER,
                            &item.subtitle,
                            FontId::proportional(10.0),
                            palette.text_muted,
                        );

                        if resp.hovered() {
                            state.selected_idx = idx;
                        }
                        if resp.clicked() {
                            executed = Some((item.title.clone(), item.action));
                            should_close = true;
                        }
                    }
                }

                ui.add_space(4.0);
                ui.label(
                    RichText::new("Enter or Space to run  •  Tab / ↑↓ to pick  •  Esc / Right-click to cancel")
                        .size(10.0)
                        .color(palette.text_muted),
                );
            });
        });

    if let Some((ref title, action)) = executed {
        state.last_action = Some((title.clone(), action));
    }
    if should_close {
        state.close();
    }
    executed
}
