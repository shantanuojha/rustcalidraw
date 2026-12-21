use egui::{Pos2, Rect, Vec2};

use crate::engine::camera::Camera;
use crate::engine::rough::build_element_geometry;
use crate::io::{export_png, export_svg, project_json};
use crate::model::{
    ArrowBinding, Arrowhead, ColorRgba, Element, ElementKind, ElementStyle, FillStyle, History,
    Scene, StencilKind,
};

#[test]
fn camera_world_screen_and_zoom_at_invariance() {
    let mut cam = Camera::default();
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
    let cursor = Pos2::new(780.0, 310.0);

    let world_before = cam.screen_to_world(cursor, vp);
    cam.zoom_at(1.75, cursor, vp);
    let world_after = cam.screen_to_world(cursor, vp);

    assert!(world_before.distance(world_after) < 1e-3);
    let back_screen = cam.world_to_screen(world_after, vp);
    assert!(back_screen.distance(cursor) < 1e-3);
}

#[test]
fn rough_geometry_is_deterministic_and_supports_hachure() {
    let mut style = ElementStyle::default();
    style.background_color = ColorRgba::FILL_BLUE;
    style.fill_style = FillStyle::Hachure;
    let db = Element::from_stencil(StencilKind::Database, Pos2::new(100.0, 100.0), &style);

    let g1 = build_element_geometry(&db);
    let g2 = build_element_geometry(&db);

    assert_eq!(g1.outline_strokes.len(), g2.outline_strokes.len());
    assert_eq!(g1.hachure_strokes.len(), g2.hachure_strokes.len());
    assert!(!g1.outline_strokes.is_empty());
    assert!(!g1.hachure_strokes.is_empty());
    assert_eq!(g1.outline_strokes[0][0], g2.outline_strokes[0][0]);
}

#[test]
fn arrow_binding_follows_moved_database_stencil() {
    let style = ElementStyle::default();
    let mut scene = Scene::default();

    let server = Element::from_stencil(StencilKind::Server, Pos2::new(0.0, 0.0), &style);
    let db = Element::from_stencil(StencilKind::Database, Pos2::new(300.0, 0.0), &style);
    let server_id = scene.add(server);
    let db_id = scene.add(db);

    let arrow = Element::new(
        ElementKind::Arrow {
            points: vec![[0.0, 0.0], [200.0, 0.0]],
            start_arrowhead: Arrowhead::None,
            end_arrowhead: Arrowhead::Arrow,
            start_binding: Some(ArrowBinding {
                element_id: server_id.clone(),
                gap: 6.0,
            }),
            end_binding: Some(ArrowBinding {
                element_id: db_id.clone(),
                gap: 6.0,
            }),
        },
        50.0,
        0.0,
        200.0,
        1.0,
        &style,
    );
    let arrow_id = scene.add(arrow);
    scene.update_bound_arrows();

    let old_end = scene.get(&arrow_id).unwrap().points_world().unwrap()[1];
    // Move Database downward by 200px
    scene.get_mut(&db_id).unwrap().translate(Vec2::new(0.0, 200.0));
    scene.update_bound_arrows();
    let new_end = scene.get(&arrow_id).unwrap().points_world().unwrap()[1];

    assert!(new_end.y > old_end.y + 100.0, "Bound arrow should follow Database");
}

#[test]
fn history_undo_redo_works() {
    let style = ElementStyle::default();
    let mut scene = Scene::default();
    let mut history = History::default();

    history.record(scene.elements.clone());
    scene.add(Element::new(ElementKind::Rectangle, 10.0, 20.0, 100.0, 80.0, &style));
    assert_eq!(scene.elements.len(), 1);

    let prev = history.undo(scene.elements.clone()).unwrap();
    scene.elements = prev;
    assert_eq!(scene.elements.len(), 0);

    let next = history.redo(scene.elements.clone()).unwrap();
    scene.elements = next;
    assert_eq!(scene.elements.len(), 1);
}

#[test]
fn json_roundtrip_and_svg_png_exports_succeed() {
    let style = ElementStyle::default();
    let mut scene = Scene::default();
    let mut db = Element::from_stencil(StencilKind::Database, Pos2::new(120.0, 140.0), &style);
    db.label = "PostgreSQL".to_string();
    scene.add(db);

    let mut text = Element::new(ElementKind::Text, 260.0, 120.0, 180.0, 32.0, &style);
    text.label = "Hello Rustcalidraw!".to_string();
    scene.add(text);

    // JSON round-trip
    let json = project_json::serialize_scene_json(&scene, false).unwrap();
    let (restored, dark) = project_json::deserialize_scene_json(&json).unwrap();
    assert_eq!(dark, Some(false));
    assert_eq!(restored.elements.len(), 2);
    assert_eq!(restored.elements[0].label, "PostgreSQL");

    // SVG export
    let svg = export_svg::scene_to_svg(&scene, false);
    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("PostgreSQL"));
    assert!(svg.contains("Hello Rustcalidraw!"));

    // PNG export
    let png = export_png::scene_to_png_bytes(&scene, false, 1.5).unwrap();
    assert!(png.len() > 200);
    assert_eq!(&png[0..4], &[0x89, b'P', b'N', b'G']);
}

#[test]
fn concave_triangulation_and_all_stencils_generate_valid_geometry() {
    use crate::engine::renderer::triangulate_polygon;

    // L-shaped concave polygon
    let l_shape = vec![
        Pos2::new(0.0, 0.0),
        Pos2::new(100.0, 0.0),
        Pos2::new(100.0, 40.0),
        Pos2::new(40.0, 40.0),
        Pos2::new(40.0, 100.0),
        Pos2::new(0.0, 100.0),
    ];
    let tris = triangulate_polygon(&l_shape);
    assert_eq!(tris.len(), 12); // 6-gon => 4 triangles => 12 indices

    // Every built-in stencil must produce non-empty geometry
    let style = ElementStyle::default();
    for &stencil in StencilKind::ALL {
        let el = Element::from_stencil(stencil, Pos2::new(200.0, 200.0), &style);
        let geom = build_element_geometry(&el);
        assert!(
            !geom.outline_strokes.is_empty(),
            "Stencil {:?} should produce outline strokes",
            stencil
        );
    }
}

#[test]
fn rotated_rectangle_hit_test() {
    let mut style = ElementStyle::default();
    style.background_color = ColorRgba::FILL_GREEN;
    let mut rect = Element::new(ElementKind::Rectangle, 0.0, 0.0, 100.0, 40.0, &style);
    rect.angle = std::f32::consts::FRAC_PI_2; // 90 deg rotation around (50, 20)

    // Center is (50, 20); after 90 deg rotation, vertical extent reaches y = 20 +/- 50 -> [-30, 70]
    assert!(rect.hit_test(Pos2::new(50.0, 60.0), 4.0));
    assert!(!rect.hit_test(Pos2::new(95.0, 20.0), 4.0));
}

#[test]
fn dark_mode_perceptual_color_adaptation() {
    // 1. Light mode must be an exact identity transform
    let samples = [
        ColorRgba::TRANSPARENT,
        ColorRgba::BLACK,
        ColorRgba::WHITE,
        ColorRgba::RED,
        ColorRgba::GREEN,
        ColorRgba::BLUE,
        ColorRgba::ORANGE,
        ColorRgba::PURPLE,
        ColorRgba::FILL_RED,
        ColorRgba::FILL_GREEN,
        ColorRgba::FILL_BLUE,
        ColorRgba::FILL_YELLOW,
        ColorRgba::FILL_PURPLE,
        ColorRgba::FILL_GRAY,
        ColorRgba::rgba(120, 40, 200, 128),
    ];
    for c in samples {
        assert_eq!(c.adapted_for_theme(false), c, "Light mode should be identity");
    }

    // 2. Transparent stays transparent
    assert_eq!(ColorRgba::TRANSPARENT.adapted_for_theme(true), ColorRgba::TRANSPARENT);

    // 3. Near-black ink maps to crisp high-luminance light ink
    let ink = ColorRgba::BLACK.adapted_for_theme(true);
    assert!(ink.r >= 200 && ink.g >= 200 && ink.b >= 200, "BLACK should adapt to light ink, got {:?}", ink);
    assert!(ink.relative_luminance() > 0.78);

    // 4. Pastel fills map to dark readable tones with strong contrast against adapted ink
    let dark_yellow = ColorRgba::FILL_YELLOW.adapted_for_theme(true);
    assert!(
        dark_yellow.relative_luminance() < 0.40,
        "FILL_YELLOW should adapt to dark amber, got {:?} (lum={})",
        dark_yellow,
        dark_yellow.relative_luminance()
    );
    assert!(dark_yellow.r > dark_yellow.b && dark_yellow.g > dark_yellow.b, "FILL_YELLOW should keep warm hue");
    assert!(ink.relative_luminance() - dark_yellow.relative_luminance() > 0.45);

    let dark_blue = ColorRgba::FILL_BLUE.adapted_for_theme(true);
    assert!(
        dark_blue.relative_luminance() < 0.30,
        "FILL_BLUE should adapt to deep navy, got {:?} (lum={})",
        dark_blue,
        dark_blue.relative_luminance()
    );
    assert!(dark_blue.b > dark_blue.r, "FILL_BLUE should keep cool blue hue");
    assert!(ink.relative_luminance() - dark_blue.relative_luminance() > 0.55);

    for fill in [
        ColorRgba::FILL_RED,
        ColorRgba::FILL_GREEN,
        ColorRgba::FILL_PURPLE,
        ColorRgba::FILL_GRAY,
    ] {
        let adapted = fill.adapted_for_theme(true);
        assert!(
            adapted.relative_luminance() < 0.35,
            "Pastel fill {:?} should adapt to dark tone, got {:?}",
            fill,
            adapted
        );
    }

    // 5. Alpha is preserved and unadapt round-trips canonical colors closely
    let semi = ColorRgba::rgba(25, 113, 194, 140);
    let adapted_semi = semi.adapted_for_theme(true);
    assert_eq!(adapted_semi.a, 140);
    let restored = adapted_semi.unadapt_from_theme(true);
    assert!((restored.r as i32 - semi.r as i32).abs() <= 2);
    assert!((restored.g as i32 - semi.g as i32).abs() <= 2);
    assert!((restored.b as i32 - semi.b as i32).abs() <= 2);
    assert_eq!(restored.a, 140);
}

#[test]
fn theme_preference_serialization_and_resolution() {
    use crate::io::project_json::AppSettings;
    use crate::ui::theme::ThemePreference;

    // Default for new installs is System
    assert_eq!(ThemePreference::default(), ThemePreference::System);
    assert_eq!(AppSettings::default().theme, ThemePreference::System);

    // JSON round-trip for all variants
    for pref in [ThemePreference::Light, ThemePreference::Dark, ThemePreference::System] {
        let settings = AppSettings {
            theme: pref,
            ui_scale: 1.35,
            mcp_enabled: true,
            mcp_port: 27182,
        };
        let json = serde_json::to_string(&settings).unwrap();
        let parsed: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, settings);
    }

    // Empty JSON falls back to System + 1.20 UI scale + MCP enabled on 27182
    let empty: AppSettings = serde_json::from_str("{}").unwrap();
    assert_eq!(empty.theme, ThemePreference::System);
    assert!((empty.ui_scale - 1.20).abs() < 1e-4);
    assert!(empty.mcp_enabled);
    assert_eq!(empty.mcp_port, 27182);

    // Resolution against OS theme
    assert!(!ThemePreference::Light.resolve(Some(egui::Theme::Dark)));
    assert!(!ThemePreference::Light.resolve(None));
    assert!(ThemePreference::Dark.resolve(Some(egui::Theme::Light)));
    assert!(ThemePreference::Dark.resolve(None));
    assert!(ThemePreference::System.resolve(Some(egui::Theme::Dark)));
    assert!(!ThemePreference::System.resolve(Some(egui::Theme::Light)));
    assert!(!ThemePreference::System.resolve(None));
}

#[test]
fn dark_mode_svg_and_png_exports_apply_adapted_colors() {
    let style = ElementStyle::default();
    let mut scene = Scene::default();

    let mut db = Element::from_stencil(StencilKind::Database, Pos2::new(100.0, 100.0), &style);
    db.label = "Users DB".to_string();
    db.background_color = ColorRgba::FILL_BLUE;
    scene.add(db);

    let mut note = Element::from_stencil(StencilKind::StickyNote, Pos2::new(320.0, 100.0), &style);
    note.label = "Cache Note".to_string();
    note.background_color = ColorRgba::FILL_YELLOW;
    scene.add(note);

    let dark_svg = export_svg::scene_to_svg(&scene, true);
    assert!(dark_svg.contains(r##"fill="#0a0a0c""##), "Dark SVG should use near-black background");
    assert!(
        dark_svg.contains(&ColorRgba::BLACK.adapted_for_theme(true).to_hex()),
        "Dark SVG should adapt stroke/text color"
    );
    assert!(
        dark_svg.contains(&ColorRgba::FILL_BLUE.adapted_for_theme(true).to_hex()),
        "Dark SVG should adapt FILL_BLUE"
    );
    assert!(
        dark_svg.contains(&ColorRgba::FILL_YELLOW.adapted_for_theme(true).to_hex()),
        "Dark SVG should adapt FILL_YELLOW"
    );
    assert!(!dark_svg.contains(&ColorRgba::FILL_BLUE.to_hex()));
    assert!(!dark_svg.contains(&ColorRgba::FILL_YELLOW.to_hex()));

    // Custom light canvas tint should also adapt in dark-mode SVG
    let custom_bg = ColorRgba::rgb(255, 249, 219);
    scene.view_background = Some(custom_bg);
    let tinted_dark_svg = export_svg::scene_to_svg(&scene, true);
    assert!(tinted_dark_svg.contains(&custom_bg.adapted_for_theme(true).to_hex()));

    // Dark-mode PNG export succeeds and differs from light-mode PNG export
    scene.view_background = None;
    let light_png = export_png::scene_to_png_bytes(&scene, false, 1.0).unwrap();
    let dark_png = export_png::scene_to_png_bytes(&scene, true, 1.0).unwrap();
    assert_eq!(&dark_png[0..4], &[0x89, b'P', b'N', b'G']);
    assert_ne!(light_png, dark_png);
}

#[test]
fn all_stencils_have_chai_aur_code_guides() {
    use crate::model::stencil_guide;

    for &kind in StencilKind::ALL {
        let guide = stencil_guide(kind);
        assert!(
            guide.explanation.trim().len() >= 30,
            "Stencil {:?} explanation too short",
            kind
        );
        assert!(
            !guide.examples.is_empty(),
            "Stencil {:?} should have examples",
            kind
        );
        assert!(
            !guide.chai_tip.trim().is_empty(),
            "Stencil {:?} should have a Chai Tip",
            kind
        );
    }
}

#[test]
fn ctrl_picker_tap_latch_and_hold_chord_lifecycle() {
    use crate::engine::keyboard::{map_picker_key, PickerCommand, PickerLayer, PickerState};
    use egui::Key;

    let mut picker = PickerState::default();
    assert!(!picker.is_highlighted());

    // 1. Press Ctrl down -> immediately highlighted
    picker.update_ctrl_edge(true, false, false);
    assert!(picker.is_highlighted());
    assert!(!picker.latched);

    // 2. Release Ctrl cleanly (no other key/mouse) -> stays latched!
    picker.update_ctrl_edge(false, false, false);
    assert!(picker.latched);
    assert!(picker.is_highlighted());

    // 3. Second clean Ctrl tap -> unlatches
    picker.update_ctrl_edge(true, false, false);
    picker.update_ctrl_edge(false, false, false);
    assert!(!picker.latched);
    assert!(!picker.is_highlighted());

    // 4. Hold Ctrl + other activity (e.g. Ctrl+Scroll or Ctrl+Z) -> releasing does NOT latch
    picker.update_ctrl_edge(true, false, false);
    picker.update_ctrl_edge(true, true, false);
    picker.update_ctrl_edge(false, false, false);
    assert!(!picker.latched);
    assert!(!picker.is_highlighted());

    // 5. Typing in text box suppresses picker
    picker.update_ctrl_edge(true, false, true);
    assert!(!picker.is_highlighted());

    // 6. Verify left-hand QWERTY-and-below key mappings work
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::Q, false), Some(PickerCommand::ToggleTheme));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::B, false), Some(PickerCommand::ToggleLibrary));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::T, false), Some(PickerCommand::ZoomIn));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::W, false), Some(PickerCommand::ZoomOut));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::R, false), Some(PickerCommand::ZoomReset));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::F, false), Some(PickerCommand::ZoomFit));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::Space, false), Some(PickerCommand::ToggleMenu));
    assert_eq!(map_picker_key(PickerLayer::Tools, Key::R, false), Some(PickerCommand::SelectTool(crate::engine::interaction::Tool::Rectangle)));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::Z, false), Some(PickerCommand::Undo));
    assert_eq!(map_picker_key(PickerLayer::Actions, Key::Z, true), Some(PickerCommand::Redo));
    assert_eq!(map_picker_key(PickerLayer::Tools, Key::Z, false), Some(PickerCommand::Undo));
    assert_eq!(map_picker_key(PickerLayer::Tools, Key::Z, true), Some(PickerCommand::Redo));
}

#[test]
fn picker_forbids_number_row_function_and_right_hand_keys() {
    use crate::engine::keyboard::{map_picker_key, PickerLayer, SHORTCUT_HELP_ROWS};
    use egui::Key;

    let forbidden = [
        // Above QWERTY row (number row + function keys)
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::Minus,
        Key::Equals,
        Key::Backtick,
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
        // Right-hand side of the keyboard
        Key::Y,
        Key::U,
        Key::I,
        Key::O,
        Key::P,
        Key::OpenBracket,
        Key::CloseBracket,
        Key::H,
        Key::J,
        Key::K,
        Key::L,
        Key::Semicolon,
        Key::Quote,
        Key::N,
        Key::M,
        Key::Comma,
        Key::Period,
        Key::Slash,
    ];

    for layer in [PickerLayer::Actions, PickerLayer::Tools] {
        for &key in &forbidden {
            assert_eq!(
                map_picker_key(layer, key, false),
                None,
                "Forbidden key {:?} should not be mapped in {:?}",
                key,
                layer
            );
            assert_eq!(
                map_picker_key(layer, key, true),
                None,
                "Forbidden key Shift+{:?} should not be mapped in {:?}",
                key,
                layer
            );
        }
    }

    // Ensure no shortcut help key column mentions digits 0-9
    for &(shortcut_keys, _) in SHORTCUT_HELP_ROWS {
        assert!(
            !shortcut_keys.chars().any(|c| c.is_ascii_digit()),
            "Shortcut label '{}' must not reference number-row keys",
            shortcut_keys
        );
    }
}

#[test]
fn lines_and_arrows_render_single_clean_stroke_without_split_gap() {
    let style = ElementStyle::default();
    assert_eq!(style.roughness, 0.0, "Default style should use clean proper lines & curves");

    let line = Element::new(
        ElementKind::Line {
            points: vec![[0.0, 0.0], [200.0, 0.0]],
        },
        0.0,
        0.0,
        200.0,
        1.0,
        &style,
    );
    let line_geom = build_element_geometry(&line);
    assert_eq!(line_geom.outline_strokes.len(), 1, "Line should be a single unbroken stroke");

    let arrow = Element::new(
        ElementKind::Arrow {
            points: vec![[0.0, 0.0], [200.0, 0.0]],
            start_arrowhead: Arrowhead::None,
            end_arrowhead: Arrowhead::Arrow,
            start_binding: None,
            end_binding: None,
        },
        0.0,
        0.0,
        200.0,
        1.0,
        &style,
    );
    let arrow_geom = build_element_geometry(&arrow);
    // 1 clean shaft + 2 clean arrowhead wings = 3 strokes (never doubled with a hollow gap!)
    assert_eq!(arrow_geom.outline_strokes.len(), 3);

    // Even with Artist roughness enabled, arrows still use single organic curves (no split gap)
    let mut artist = arrow;
    artist.roughness = 1.0;
    let artist_geom = build_element_geometry(&artist);
    assert_eq!(artist_geom.outline_strokes.len(), 3);
}

#[test]
fn quick_connect_ports_and_bidirectional_box_link_follow_both_boxes() {
    use crate::engine::renderer::{hit_test_quick_connect_port, quick_connect_ports, ConnectPortDir};

    let style = ElementStyle::default();
    let mut scene = Scene::default();
    let box_a = Element::new(ElementKind::Rectangle, 0.0, 0.0, 120.0, 80.0, &style);
    let circle_b = Element::new(ElementKind::Ellipse, 300.0, 0.0, 100.0, 100.0, &style);
    let a_id = scene.add(box_a);
    let b_id = scene.add(circle_b);

    let cam = Camera::default();
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));

    // Verify all 4 quick-connect ports exist and hit-test cleanly around box A
    let ports = quick_connect_ports(scene.get(&a_id).unwrap(), &cam, vp);
    let (_, right_port_screen) = ports
        .iter()
        .find(|(d, _)| *d == ConnectPortDir::Right)
        .copied()
        .unwrap();
    let hit = hit_test_quick_connect_port(&scene, right_port_screen, &cam, vp);
    assert!(hit.is_some());
    assert_eq!(hit.unwrap().0, a_id);

    // Link box A -> circle B
    let arrow = Element::new(
        ElementKind::Arrow {
            points: vec![[0.0, 0.0], [100.0, 0.0]],
            start_arrowhead: Arrowhead::None,
            end_arrowhead: Arrowhead::Arrow,
            start_binding: Some(ArrowBinding {
                element_id: a_id.clone(),
                gap: 3.0,
            }),
            end_binding: Some(ArrowBinding {
                element_id: b_id.clone(),
                gap: 3.0,
            }),
        },
        0.0,
        0.0,
        100.0,
        1.0,
        &style,
    );
    let arrow_id = scene.add(arrow);
    scene.update_bound_arrows();

    // Move Box A to the FAR RIGHT of Circle B (past Circle B horizontally!)
    scene.get_mut(&a_id).unwrap().translate(Vec2::new(600.0, 120.0));
    scene.update_bound_arrows();

    let pts = scene.get(&arrow_id).unwrap().points_world().unwrap();
    let a_center = scene.get(&a_id).unwrap().center();
    let b_center = scene.get(&b_id).unwrap().center();
    // Arrow start should now orbit to Box A's left edge (closer to B), and arrow end to Circle B's right edge (closer to A)
    assert!(pts[0].x < a_center.x, "Arrow start should orbit to left side of Box A");
    assert!(pts[1].x > b_center.x, "Arrow end should orbit to right side of Circle B");
}

#[test]
fn autocad_command_palette_resolves_keywords_and_stencils() {
    use crate::engine::interaction::Tool;
    use crate::engine::keyboard::PickerCommand;
    use crate::model::GridStyle;
    use crate::ui::command_palette::{filter_palette_entries, PaletteAction};

    assert_eq!(filter_palette_entries("r")[0].action, PaletteAction::Tool(Tool::Rectangle));
    assert_eq!(filter_palette_entries("c")[0].action, PaletteAction::Tool(Tool::Ellipse));
    assert_eq!(filter_palette_entries("a")[0].action, PaletteAction::Tool(Tool::Arrow));
    assert_eq!(
        filter_palette_entries("db")[0].action,
        PaletteAction::Tool(Tool::PlaceStencil(StencilKind::Database))
    );
    assert_eq!(
        filter_palette_entries("redis")[0].action,
        PaletteAction::Tool(Tool::PlaceStencil(StencilKind::Cache))
    );
    assert_eq!(
        filter_palette_entries("dark")[0].action,
        PaletteAction::Command(PickerCommand::ToggleTheme)
    );
    assert_eq!(
        filter_palette_entries("dots")[0].action,
        PaletteAction::SetGrid(GridStyle::Dots)
    );
}

#[test]
fn autocad_directional_window_vs_crossing_selection_and_diagonal_precision() {
    use crate::model::SelectionMode;

    let style = ElementStyle::default();
    let mut scene = Scene::default();

    // 1. Fully enclosed rectangle inside [100..300, 100..300]
    let inside_id = scene.add(Element::new(ElementKind::Rectangle, 130.0, 130.0, 60.0, 60.0, &style));

    // 2. Partially overlapping rectangle crossing the right edge of [100..300]
    let partial_box_id = scene.add(Element::new(ElementKind::Rectangle, 270.0, 150.0, 100.0, 60.0, &style));

    // 3. Horizontal line crossing the box (starts left, ends right)
    let crossing_line_id = scene.add(Element::new(
        ElementKind::Line {
            points: vec![[0.0, 0.0], [400.0, 0.0]],
        },
        0.0,
        220.0,
        400.0,
        1.0,
        &style,
    ));

    // 4. Diagonal line from (0, 0) to (400, 50) — its AABB is [0..400, 0..50], totally outside y=[100..300]
    // AND a diagonal line from (0, 350) to (350, 0) whose AABB [0..350, 0..350] overlaps [250..300, 250..300]
    // even though the actual diagonal passes through (175, 175) and MISSES [260..340, 260..340]!
    let diag_miss_id = scene.add(Element::new(
        ElementKind::Line {
            points: vec![[0.0, 350.0], [350.0, 0.0]],
        },
        0.0,
        0.0,
        350.0,
        350.0,
        &style,
    ));

    // 5. Text touching the box
    let mut txt = Element::new(ElementKind::Text, 260.0, 110.0, 90.0, 24.0, &style);
    txt.label = "API".to_string();
    let text_id = scene.add(txt);

    let sel_rect = Rect::from_min_max(Pos2::new(100.0, 100.0), Pos2::new(300.0, 300.0));

    // Left -> Right = Blue Window (strictly enclosed only!)
    assert_eq!(SelectionMode::from_drag(100.0, 300.0), SelectionMode::Window);
    let win_hits = scene.elements_matching_rect(sel_rect, SelectionMode::Window);
    assert!(win_hits.contains(&inside_id), "Fully inside box must be selected in Window mode");
    assert!(!win_hits.contains(&partial_box_id), "Partially overlapping box must NOT be selected in Window mode");
    assert!(!win_hits.contains(&crossing_line_id), "Line extending outside must NOT be selected in Window mode");
    assert!(!win_hits.contains(&text_id), "Partially outside text must NOT be selected in Window mode");

    // Right -> Left = Green Crossing (anything touching or inside!)
    assert_eq!(SelectionMode::from_drag(300.0, 100.0), SelectionMode::Crossing);
    let cross_hits = scene.elements_matching_rect(sel_rect, SelectionMode::Crossing);
    assert!(cross_hits.contains(&inside_id));
    assert!(cross_hits.contains(&partial_box_id), "Touching box must be selected in Crossing mode");
    assert!(cross_hits.contains(&crossing_line_id), "Touching line must be selected in Crossing mode");
    assert!(cross_hits.contains(&text_id), "Touching text must be selected in Crossing mode");

    // Diagonal segment precision: box [260..340, 260..340] overlaps diag_miss's AABB [0..350, 0..350],
    // but the actual line x + y = 350 has x+y >= 520 inside [260..340]^2 -> must NOT select!
    let miss_box = Rect::from_min_max(Pos2::new(260.0, 260.0), Pos2::new(340.0, 340.0));
    let miss_hits = scene.elements_matching_rect(miss_box, SelectionMode::Crossing);
    assert!(
        !miss_hits.contains(&diag_miss_id),
        "Diagonal line whose segment does not actually touch the box must not false-trigger Crossing"
    );
}

#[test]
fn autocad_pickbox_eraser_confirm_and_cancel_plus_osnap_endpoint() {
    use crate::engine::interaction::{DragMode, InteractionState, Tool};

    let style = ElementStyle::default();
    let mut scene = Scene::default();
    let mut history = History::default();
    let mut state = InteractionState::default();

    let l1 = scene.add(Element::new(
        ElementKind::Line {
            points: vec![[0.0, 0.0], [100.0, 40.0]],
        },
        10.0,
        20.0,
        100.0,
        40.0,
        &style,
    ));
    let b1 = scene.add(Element::new(ElementKind::Rectangle, 200.0, 200.0, 80.0, 60.0, &style));

    // Endpoint OSNAP snaps cleanly to end of l1 at (110, 60)
    let snap = scene.find_nearest_endpoint(Pos2::new(114.0, 58.0), 12.0, None);
    assert_eq!(snap, Some(Pos2::new(110.0, 60.0)));

    // Cancel uncommitted chained line preview leaves committed elements intact
    let preview = scene.add(Element::new(
        ElementKind::Line {
            points: vec![[0.0, 0.0], [50.0, 0.0]],
        },
        110.0,
        60.0,
        50.0,
        1.0,
        &style,
    ));
    state.tool = Tool::Line;
    state.drag_mode = DragMode::ChainingLinear {
        preview_id: preview.clone(),
        start_world: Pos2::new(110.0, 60.0),
        start_screen: Pos2::ZERO,
        is_arrow: false,
        awaiting_end_click: true,
    };
    state.finish_active_tool(&mut scene, &mut history, true);
    assert_eq!(state.tool, Tool::Select);
    assert!(scene.get(&preview).is_none(), "Uncommitted rubber-band preview must be removed");
    assert!(scene.get(&l1).is_some(), "Committed line must remain");

    // Pickbox Eraser: Esc cancels without deleting; Space/Enter/Right-Click confirms deletion
    state.tool = Tool::Eraser;
    state.eraser_marked.insert(b1.clone());
    state.finish_active_tool(&mut scene, &mut history, false); // Esc cancel
    assert!(scene.get(&b1).is_some(), "Canceling Eraser must not delete marked object");
    assert!(state.eraser_marked.is_empty());

    state.tool = Tool::Eraser;
    state.eraser_marked.insert(b1.clone());
    state.finish_active_tool(&mut scene, &mut history, true); // Confirm delete
    assert!(scene.get(&b1).is_none(), "Confirming Eraser must delete marked object");
    assert_eq!(state.tool, Tool::Select);
}

#[test]
fn mcp_protocol_tools_batch_diagram_visual_render_and_resources() {
    use std::collections::HashSet;
    use base64::Engine;
    use serde_json::json;
    use crate::mcp::executor::McpContext;
    use crate::mcp::protocol::handle_mcp_request;
    use crate::mcp::JsonRpcRequest;
    use crate::ui::theme::ThemePreference;

    let mut scene = Scene::default();
    let mut history = History::default();
    let mut camera = Camera::default();
    let mut style = ElementStyle::default();
    let mut selected = HashSet::new();
    let mut custom_library = Vec::new();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0));

    let mut call = |method: &str, params: serde_json::Value| {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(1)),
            method: method.into(),
            params,
        };
        let mut ctx = McpContext {
            scene: &mut scene,
            history: &mut history,
            camera: &mut camera,
            style: &mut style,
            selected: &mut selected,
            custom_library: &mut custom_library,
            viewport,
            dark_mode: true,
            theme_preference: ThemePreference::Dark,
            ui_scale: 1.2,
            sidebar_open: true,
            is_live_gui: false,
            effects: Default::default(),
        };
        handle_mcp_request(&req, &mut ctx).unwrap()
    };

    // 1. Handshake & capability listing
    let init = call("initialize", json!({ "protocolVersion": "2025-03-26" }));
    assert!(init.error.is_none());
    assert_eq!(init.result.unwrap()["serverInfo"]["name"], "rustcalidraw");

    let tools = call("tools/list", json!({}));
    assert!(tools.result.unwrap()["tools"].as_array().unwrap().len() >= 25);

    // 2. Batch-create a layered system architecture diagram in ONE call
    let batch = call(
        "tools/call",
        json!({
            "name": "batch_create_diagram",
            "arguments": {
                "layout": "layered",
                "nodes": [
                    { "ref_id": "web", "stencil": "browser_window", "label": "Web App" },
                    { "ref_id": "api", "stencil": "api_gateway", "label": "API GW" },
                    { "ref_id": "cache", "stencil": "cache", "label": "Redis" },
                    { "ref_id": "db", "stencil": "database", "label": "PostgreSQL" }
                ],
                "edges": [
                    { "from": "web", "to": "api", "label": "HTTPS" },
                    { "from": "api", "to": "cache" },
                    { "from": "api", "to": "db" }
                ]
            }
        }),
    );
    let batch_res = batch.result.unwrap();
    assert_eq!(batch_res["isError"], false);

    // Verify scene state via MCP tool
    let state_resp = call("tools/call", json!({ "name": "get_scene_state", "arguments": {} }));
    let state_text = state_resp.result.unwrap()["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    let state_json: serde_json::Value = serde_json::from_str(&state_text).unwrap();
    assert!(state_json["element_count"].as_u64().unwrap() >= 7); // 4 nodes + 3 arrows (+ 1 edge label)

    // 3. Visual self-inspection returns valid base64 PNG image block
    let img_resp = call(
        "tools/call",
        json!({ "name": "render_canvas_image", "arguments": { "scale": 1.0 } }),
    );
    let content = img_resp.result.unwrap()["content"].as_array().unwrap().clone();
    assert_eq!(content[0]["type"], "image");
    assert_eq!(content[0]["mimeType"], "image/png");
    let png_bytes = base64::engine::general_purpose::STANDARD
        .decode(content[0]["data"].as_str().unwrap())
        .unwrap();
    assert_eq!(&png_bytes[0..4], &[0x89, b'P', b'N', b'G']);

    // 4. Resources & Prompts work cleanly
    let svg_res = call("resources/read", json!({ "uri": "rustcalidraw://scene/svg" }));
    let svg_text = svg_res.result.unwrap()["contents"][0]["text"].as_str().unwrap().to_string();
    assert!(svg_text.contains("PostgreSQL"));

    let prompt_res = call(
        "prompts/get",
        json!({ "name": "design_system_architecture", "arguments": { "system": "URL Shortener" } }),
    );
    assert!(prompt_res.result.unwrap()["messages"][0]["content"]["text"]
        .as_str()
        .unwrap()
        .contains("URL Shortener"));

    // 5. Undo reverts the entire batch atomically!
    let _ = call("tools/call", json!({ "name": "undo", "arguments": {} }));
    assert_eq!(scene.elements.len(), 0);
}

#[test]
fn mcp_live_loopback_http_ipc_roundtrip() {
    use std::collections::HashSet;
    use std::sync::Arc;
    use std::thread;
    use serde_json::json;
    use crate::mcp::executor::McpContext;
    use crate::mcp::ipc_server::{check_live_gui_health, send_to_live_gui, McpIpcServer};
    use crate::mcp::protocol::handle_mcp_request;
    use crate::mcp::JsonRpcRequest;
    use crate::ui::theme::ThemePreference;

    let server = McpIpcServer::start(0, Arc::new(|| {})).unwrap();
    let port = server.port;
    assert!(check_live_gui_health(port));

    // Simulate the GUI main loop draining one MCP call
    let client_handle = thread::spawn(move || {
        let req = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(json!(42)),
            method: "tools/call".into(),
            params: json!({
                "name": "add_stencil",
                "arguments": { "stencil": "database", "x": 120.0, "y": 80.0, "label": "Orders DB" }
            }),
        };
        send_to_live_gui(port, &req).unwrap().unwrap()
    });

    let pending = server.rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
    let mut scene = Scene::default();
    let mut history = History::default();
    let mut camera = Camera::default();
    let mut style = ElementStyle::default();
    let mut selected = HashSet::new();
    let mut custom_library = Vec::new();
    let mut ctx = McpContext {
        scene: &mut scene,
        history: &mut history,
        camera: &mut camera,
        style: &mut style,
        selected: &mut selected,
        custom_library: &mut custom_library,
        viewport: Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0)),
        dark_mode: false,
        theme_preference: ThemePreference::Light,
        ui_scale: 1.2,
        sidebar_open: true,
        is_live_gui: true,
        effects: Default::default(),
    };
    let resp = handle_mcp_request(&pending.request, &mut ctx);
    pending.reply_tx.send(resp).unwrap();

    let client_resp = client_handle.join().unwrap();
    assert_eq!(client_resp.id, Some(json!(42)));
    assert_eq!(client_resp.result.unwrap()["isError"], false);
    assert_eq!(scene.elements.len(), 1);
    assert_eq!(scene.elements[0].label, "Orders DB");
}
