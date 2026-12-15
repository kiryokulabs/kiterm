use super::*;
use egui::{Key, Modifiers};
use std::{
    thread,
    time::{Duration, Instant},
};

fn fixture() -> (App, egui::Context, PathBuf) {
    let dir = std::env::temp_dir().join(format!("kiterm-splits-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let preferences = Config {
        shell: "/bin/sh".into(),
        working_directory: dir.clone(),
        ..Config::default()
    };
    let mut manager = WorkspaceManager::default();
    manager.create("A".into(), dir.clone());
    let mut app = App::new(manager, preferences, dir.join("state.json")).unwrap();
    app.config_path = dir.join("config.toml");
    let ctx = egui::Context::default();
    app.apply_appearance(&ctx);
    app.reconcile(&ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    (app, ctx, dir)
}
fn frame(
    app: &mut App,
    ctx: &egui::Context,
    events: Vec<Event>,
    modifiers: Modifiers,
) -> egui::FullOutput {
    let mut raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events,
        modifiers,
        ..Default::default()
    };
    app.capture_events(&mut raw.events);
    ctx.run(raw, |ctx| app.draw(ctx))
}
fn key(app: &mut App, ctx: &egui::Context, key: Key, modifiers: Modifiers) {
    frame(
        app,
        ctx,
        vec![Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }],
        modifiers,
    );
    frame(app, ctx, Vec::new(), Modifiers::NONE);
}
fn text(session: &Session) -> String {
    session
        .snapshot()
        .unwrap()
        .cells
        .iter()
        .map(|c| c.text.as_str())
        .collect()
}
fn until(app: &mut App, mut predicate: impl FnMut(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        for session in app.sessions.values_mut() {
            session.poll().unwrap();
        }
        if predicate(app) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timeout: {:?}",
            app.sessions
                .iter()
                .map(|(id, s)| (*id, text(s)))
                .collect::<Vec<_>>()
        );
        thread::sleep(Duration::from_millis(20));
    }
}
fn cmd() -> Modifiers {
    Modifiers {
        mac_cmd: true,
        command: true,
        ..Modifiers::NONE
    }
}
/// The key and modifier set the active platform table binds to `action`.
fn shortcut(app: &App, action: Action) -> (Key, Modifiers) {
    kiterm_keybindings::binding_for(&app.preferences.keybindings, action)
        .unwrap_or_else(|| panic!("no default binding for {action:?}"))
}
/// Press the real platform shortcut that triggers `action`.
fn press(app: &mut App, ctx: &egui::Context, action: Action) {
    let (pressed, modifiers) = shortcut(app, action);
    key(app, ctx, pressed, modifiers);
}
/// Held-modifier state that reveals `action`'s hints, without a key press.
fn held(app: &App, action: Action) -> Modifiers {
    shortcut(app, action).1
}

#[test]
fn typing_and_shortcut_coalesced_in_one_frame_do_not_lose_terminal_text() {
    let (mut app, ctx, dir) = fixture();
    let original = app.active_terminal().unwrap();
    let (split_key, split_modifiers) = shortcut(&app, Action::SplitRight);
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Key {
                key: Key::P,
                physical_key: Some(Key::P),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
            Event::Text("printf 'COALESCED_%s\\n' OK".into()),
            Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
            Event::Key {
                key: split_key,
                physical_key: Some(split_key),
                pressed: true,
                repeat: false,
                modifiers: split_modifiers,
            },
        ],
        split_modifiers,
    );
    assert_eq!(app.sessions.len(), 2);
    until(&mut app, |app| {
        text(&app.sessions[&original]).contains("COALESCED_OK")
    });
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn configuration_reload_propagates_across_windows_without_restarting_ptys() {
    let (mut root, ctx, dir) = fixture();
    let original = root.active_terminal().unwrap();
    let pid = root.sessions[&original].process_id();
    let mut manager = WorkspaceManager::default();
    manager.create("Other window".into(), dir.clone());
    let mut child = App::new(manager, root.preferences.clone(), dir.join("child.json")).unwrap();
    child.reconcile(&ctx);
    let pane = child.active_terminal().unwrap();
    let child_pid = child.sessions[&pane].process_id();
    let mut shared = child.preferences.clone();
    shared.font_size = 18.0;
    shared.sidebar_visible = false;
    shared.theme = Theme::Kanagawa;
    shared.background_opacity = 0.75;
    child.accept_configuration(shared, &ctx).unwrap();
    child.configuration_reloaded = true;
    root.windows
        .push((egui::ViewportId::from_hash_of("child"), child));
    root.propagate_configuration(&ctx);
    assert_eq!(root.preferences.font_size, 18.0);
    assert!(!root.preferences.sidebar_visible);
    assert_eq!(root.windows[0].1.preferences.font_size, 18.0);
    assert_eq!(root.sessions[&original].process_id(), pid);
    assert_eq!(root.windows[0].1.sessions[&pane].process_id(), child_pid);
    assert_eq!(root.preferences.background_opacity, 0.75);
    assert_eq!(root.windows[0].1.preferences.background_opacity, 0.75);
    assert_eq!(root.appearance, Theme::Kanagawa.colors(true));
    assert_eq!(root.windows[0].1.appearance, root.appearance);
    for session in root
        .sessions
        .values()
        .chain(root.windows[0].1.sessions.values())
    {
        assert!(session
            .snapshot()
            .unwrap()
            .cells
            .iter()
            .all(|c| c.background == root.appearance.background.0));
    }
    drop(root);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_terminal_tabs_preserve_independent_processes_and_input_routing() {
    let (mut app, ctx, dir) = fixture();
    let workspace = app.manager.active_workspace.unwrap();
    let a = app.active_pane().unwrap();
    let first = app.active_terminal().unwrap();
    let pid = app.sessions[&first].process_id();
    press(&mut app, &ctx, Action::SplitRight);
    let b = app.active_pane().unwrap();
    let second = app.active_terminal().unwrap();
    let layout = app.manager.active().unwrap().layout.clone();
    press(&mut app, &ctx, Action::NewTab);
    let third = app.active_terminal().unwrap();
    assert_eq!(app.active_pane(), Some(b));
    assert_eq!(app.manager.active().unwrap().layout, layout);
    assert_eq!(app.manager.active().unwrap().panes.len(), 2);
    assert_eq!(
        app.manager
            .active()
            .unwrap()
            .active_pane()
            .unwrap()
            .tabs
            .len(),
        2
    );
    app.persist();
    let saved = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    let mut restored = App::new(
        saved.manager,
        saved.preferences,
        dir.join("multiple-restored.json"),
    )
    .unwrap();
    restored.reconcile(&ctx);
    assert_eq!(restored.sessions.len(), 3);
    assert_eq!(restored.active_pane(), Some(b));
    assert_eq!(restored.active_terminal(), Some(third));
    assert_ne!(restored.sessions[&first].process_id(), pid);
    drop(restored);
    let ids = [first, second, third];
    assert_eq!(
        ids.iter()
            .map(|id| app.sessions[id].process_id().unwrap())
            .collect::<HashSet<_>>()
            .len(),
        3
    );
    for (i, id) in ids.iter().enumerate() {
        app.sessions
            .get_mut(id)
            .unwrap()
            .write(format!("VALUE={i}; printf 'READY_%s\\n' \"$VALUE\"\r").as_bytes())
            .unwrap();
    }
    until(&mut app, |app| {
        ids.iter()
            .enumerate()
            .all(|(i, id)| text(&app.sessions[id]).contains(&format!("READY_{i}")))
    });
    key(&mut app, &ctx, Key::Num1, Modifiers::CTRL);
    assert_eq!(app.active_terminal(), Some(second));
    assert_eq!(app.active_pane(), Some(b));
    press(&mut app, &ctx, Action::NextTab);
    assert_eq!(app.active_terminal(), Some(third));
    press(&mut app, &ctx, Action::PreviousTab);
    assert_eq!(app.active_terminal(), Some(second));
    key(&mut app, &ctx, Key::Tab, Modifiers::CTRL);
    key(
        &mut app,
        &ctx,
        Key::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::CTRL
        },
    );
    assert_eq!(app.active_terminal(), Some(second));
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("printf 'INPUT_%s\\n' SECOND".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&second]).contains("INPUT_SECOND")
    });
    assert!(!text(&app.sessions[&third]).contains("INPUT_SECOND"));
    app.sessions
        .get_mut(&third)
        .unwrap()
        .write(b"sleep 0.2; printf 'HIDDEN_%s\\n' ALIVE\r")
        .unwrap();
    app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    thread::sleep(Duration::from_millis(350));
    app.manager.select(workspace);
    assert!(text(&app.sessions[&third]).contains("HIDDEN_ALIVE"));
    app.focus_pane(b);
    key(&mut app, &ctx, Key::Tab, Modifiers::CTRL);
    assert_eq!(app.active_terminal(), Some(third));
    press(&mut app, &ctx, Action::CloseTab);
    assert!(!app.sessions.contains_key(&third));
    assert_eq!(app.active_terminal(), Some(second));
    assert_eq!(app.sessions[&first].process_id(), pid);
    press(&mut app, &ctx, Action::ClosePane);
    assert!(!app.sessions.contains_key(&second));
    assert_eq!(app.active_pane(), Some(a));
    app.persist();
    let state = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    state.manager.validate().unwrap();
    let mut restored =
        App::new(state.manager, state.preferences, dir.join("restored.json")).unwrap();
    restored.reconcile(&ctx);
    assert_ne!(restored.sessions[&first].process_id(), pid);
    drop(restored);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn three_panes_local_tabs_spatial_focus_resize_and_pane_close() {
    let (mut app, ctx, dir) = fixture();
    let a = app.active_pane().unwrap();
    let first = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::SplitRight);
    let b = app.active_pane().unwrap();
    press(&mut app, &ctx, Action::SplitDown);
    let c = app.active_pane().unwrap();
    let c_first = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::NewTab);
    let c_second = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::FocusUp);
    assert_eq!(app.active_pane(), Some(b));
    press(&mut app, &ctx, Action::FocusLeft);
    assert_eq!(app.active_pane(), Some(a));
    let before = app.geometry();
    let start = ui_rect(before.dividers[0].rect).center();
    let end = start + egui::vec2(65.0, 0.0);
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(start)],
        Modifiers::NONE,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        Modifiers::NONE,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(end)],
        Modifiers::NONE,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        Modifiers::NONE,
    );
    assert!(app.geometry().panes[0].1.width > before.panes[0].1.width + 55.0);
    for id in [first, c_second] {
        let snapshot = app.sessions[&id].snapshot().unwrap();
        let expected = format!("GRID_{} {}", snapshot.rows, snapshot.cols);
        app.sessions
            .get_mut(&id)
            .unwrap()
            .write(b"printf 'GRID_'; stty size\r")
            .unwrap();
        until(&mut app, |app| text(&app.sessions[&id]).contains(&expected));
    }
    app.focus_pane(c);
    press(&mut app, &ctx, Action::ClosePane);
    assert!(!app.sessions.contains_key(&c_first));
    assert!(!app.sessions.contains_key(&c_second));
    assert_eq!(app.sessions.len(), 2);
    app.action(Action::EqualizeSplits, &ctx);
    assert_eq!(app.geometry().dividers[0].ratio, 0.5);
    app.action(Action::ToggleSplitZoom, &ctx);
    assert!(app.manager.active().unwrap().zoomed);
    assert_eq!(app.sessions.len(), 2);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_terminal_or_split_creation_does_not_replace_running_sessions() {
    let (mut app, ctx, dir) = fixture();
    let pane = app.active_pane().unwrap();
    let tab = app.active_terminal().unwrap();
    let pid = app.sessions[&tab].process_id();
    app.preferences.shell = "/nonexistent-kiterm-shell".into();
    press(&mut app, &ctx, Action::NewTab);
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.active_terminal(), Some(tab));
    app.action(Action::SplitRight, &ctx);
    assert_eq!(app.active_pane(), Some(pane));
    assert_eq!(app.sessions[&tab].process_id(), pid);
    assert!(app.error.is_some());
    press(&mut app, &ctx, Action::ClosePane);
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.active_pane(), Some(pane));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn header_directory_tracks_cd_and_new_terminal_inherits_it() {
    let (mut app, ctx, dir) = fixture();
    let sub = dir.join("actual-directory");
    std::fs::create_dir_all(&sub).unwrap();
    let original = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&original)
        .unwrap()
        .write(format!("cd '{}'; printf 'DIRECTORY_%s\\n' READY\r", sub.display()).as_bytes())
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&original]).contains("DIRECTORY_READY")
    });
    app.refresh_directories(&ctx, true);
    assert_eq!(
        app.manager
            .active()
            .unwrap()
            .active_pane()
            .unwrap()
            .active_tab()
            .unwrap()
            .directory,
        sub.canonicalize().unwrap()
    );
    press(&mut app, &ctx, Action::NewTab);
    assert_eq!(
        app.manager
            .active()
            .unwrap()
            .active_pane()
            .unwrap()
            .tabs
            .len(),
        2
    );
    assert_eq!(
        kiterm_platform::process_directory(
            app.sessions[&app.active_terminal().unwrap()]
                .process_id()
                .unwrap()
        )
        .unwrap(),
        sub.canonicalize().unwrap()
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

fn painted_text(output: &egui::FullOutput) -> Vec<(String, egui::Rect)> {
    fn visit(shape: &egui::epaint::Shape, result: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::epaint::Shape::Text(text) => result.push((
                text.galley.job.text.clone(),
                egui::Rect::from_min_size(text.pos, text.galley.size()),
            )),
            egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, result);
                }
            }
            _ => {}
        }
    }
    let mut result = Vec::new();
    for clipped in &output.shapes {
        visit(&clipped.shape, &mut result);
    }
    result
}
fn click(app: &mut App, ctx: &egui::Context, pos: egui::Pos2) {
    frame(app, ctx, vec![Event::PointerMoved(pos)], Modifiers::NONE);
    for pressed in [true, false] {
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
    }
    frame(app, ctx, Vec::new(), Modifiers::NONE);
}
#[test]
fn pane_header_hover_controls_are_local_and_focus_is_a_top_line() {
    let (mut app, ctx, dir) = fixture();
    let first_pane = app.active_pane().unwrap();
    press(&mut app, &ctx, Action::SplitRight);
    let second_pane = app.active_pane().unwrap();
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let geometry = app.geometry();
    assert_eq!(
        app.content_bounds.y, 0.0,
        "There must be no workspace-wide terminal tab bar"
    );
    let labels = painted_text(&output);
    assert!(!labels.iter().any(|(text, _)| text.starts_with("Terminal ")));
    for (_, pane_rect) in &geometry.panes {
        let pane_rect = ui_rect(*pane_rect);
        fn outlined(shape: &egui::epaint::Shape, pane: Rect) -> bool {
            match shape {
                egui::epaint::Shape::Rect(rect) => {
                    rect.stroke.width > 0.0
                        && (rect.rect.left() - pane.left()).abs() < 3.0
                        && (rect.rect.top() - pane.top()).abs() < 3.0
                        && rect.rect.width() > pane.width() - 4.0
                        && rect.rect.height() > pane.height() - 4.0
                }
                egui::epaint::Shape::Vec(shapes) => {
                    shapes.iter().any(|shape| outlined(shape, pane))
                }
                _ => false,
            }
        }
        assert!(
            !output
                .shapes
                .iter()
                .any(|shape| outlined(&shape.shape, pane_rect)),
            "Focus must not outline a pane"
        );
        assert!(labels
            .iter()
            .any(|(text, rect)| text.contains("kiterm-splits-")
                && rect.top() >= pane_rect.top()
                && rect.top() < pane_rect.top() + kiterm_ui::PANE_HEADER_HEIGHT));
    }
    // Mouse clicks in an unfocused pane's header must target that pane, not the
    // previously focused terminal. Keep the existing split geometry unchanged.
    let first_rect = ui_rect(
        geometry
            .panes
            .iter()
            .find(|(id, _)| *id == first_pane)
            .unwrap()
            .1,
    );
    click(&mut app, &ctx, first_rect.center());
    assert_eq!(app.active_pane(), Some(first_pane));
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let second_rect = ui_rect(
        geometry
            .panes
            .iter()
            .find(|(id, _)| *id == second_pane)
            .unwrap()
            .1,
    );
    assert!(!painted_text(&output)
        .iter()
        .any(|(text, rect)| (text == "+" || text == "×")
            && rect.left() >= second_rect.left()
            && rect.top() < second_rect.top() + app.preferences.header_height()));
    let new_terminal = egui::pos2(
        second_rect.right() - 60.0,
        second_rect.top() + app.preferences.header_height() / 2.0,
    );
    click(&mut app, &ctx, new_terminal);
    assert_eq!(app.active_pane(), Some(second_pane));
    assert_eq!(
        app.manager
            .active()
            .unwrap()
            .active_pane()
            .unwrap()
            .tabs
            .len(),
        2
    );
    assert_eq!(
        app.manager
            .active()
            .unwrap()
            .panes
            .iter()
            .find(|p| p.id == first_pane)
            .unwrap()
            .tabs
            .len(),
        1
    );
    assert_eq!(app.sessions.len(), 3);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn hover_split_icons_target_their_pane_and_keep_independent_sessions() {
    let (mut app, ctx, dir) = fixture();
    let first = app.active_pane().unwrap();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    press(&mut app, &ctx, Action::SplitRight);
    let second = app.active_pane().unwrap();
    let second_terminal = app.active_terminal().unwrap();
    let second_pid = app.sessions[&second_terminal].process_id();
    let second_rect = ui_rect(
        app.geometry()
            .panes
            .iter()
            .find(|(id, _)| *id == second)
            .unwrap()
            .1,
    );
    // Move away from header: action icons must not be painted.
    let out = frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(second_rect.center())],
        Modifiers::NONE,
    );
    let header_height = app.preferences.header_height();
    let control_icons = |out: &egui::FullOutput| {
        out.shapes.iter().filter(|s| matches!(&s.shape,
        egui::epaint::Shape::Rect(r) if r.rect.width()==12.0 && r.rect.height()==10.0 && r.stroke.width==1.0
            && r.rect.left()>=second_rect.right()-72.0 && r.rect.right()<=second_rect.right()
            && r.rect.top()>=second_rect.top() && r.rect.bottom()<=second_rect.top()+header_height
    )).count()
    };
    assert_eq!(control_icons(&out), 0);
    let pos = egui::pos2(
        second_rect.right() - 36.0,
        second_rect.top() + app.preferences.header_height() / 2.0,
    );
    let out = frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(pos)],
        Modifiers::NONE,
    );
    assert_eq!(control_icons(&out), 3);
    app.focus_pane(first); // Hover action must use second, not current keyboard focus.
    click(&mut app, &ctx, pos);
    let right = app.active_pane().unwrap();
    assert_ne!(right, second);
    assert_eq!(app.sessions.len(), 3);
    let geometry = app.geometry();
    let a = geometry
        .panes
        .iter()
        .find(|(id, _)| *id == second)
        .unwrap()
        .1;
    let b = geometry
        .panes
        .iter()
        .find(|(id, _)| *id == right)
        .unwrap()
        .1;
    assert!(b.x > a.x && (b.y - a.y).abs() < 0.1);
    let first_rect = ui_rect(
        geometry
            .panes
            .iter()
            .find(|(id, _)| *id == first)
            .unwrap()
            .1,
    );
    let pos = egui::pos2(
        first_rect.right() - 12.0,
        first_rect.top() + app.preferences.header_height() / 2.0,
    );
    click(&mut app, &ctx, pos);
    let down = app.active_pane().unwrap();
    let geometry = app.geometry();
    let a = geometry
        .panes
        .iter()
        .find(|(id, _)| *id == first)
        .unwrap()
        .1;
    let b = geometry.panes.iter().find(|(id, _)| *id == down).unwrap().1;
    assert!(b.y > a.y && (b.x - a.x).abs() < 0.1);
    assert_eq!(app.sessions.len(), 4);
    let pids: std::collections::HashSet<_> = app
        .sessions
        .values()
        .filter_map(|s| s.process_id())
        .collect();
    assert_eq!(pids.len(), 4);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    assert_eq!(app.sessions[&second_terminal].process_id(), second_pid);
    let out = frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(egui::pos2(0.0, 799.0))],
        Modifiers::NONE,
    );
    let active_rect = ui_rect(geometry.panes.iter().find(|(id, _)| *id == down).unwrap().1);
    assert!(out.shapes.iter().any(|s| match &s.shape {
        egui::epaint::Shape::LineSegment { points, stroke } =>
            stroke.width == 2.0
                && stroke.color == ui_color(app.appearance.foreground)
                && (points[0].y - active_rect.top() - 1.0).abs() < 0.1
                && points[0].x >= active_rect.left()
                && points[1].x <= active_rect.left() + 240.0 + 0.1
                && points[1].x < active_rect.right() - 72.0,
        _ => false,
    }));
    assert!(!out.shapes.iter().any(|s| matches!(&s.shape,
        egui::epaint::Shape::Rect(r) if r.fill==ui_color(app.appearance.active_header))));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn path_tabs_are_clickable_and_keyboard_close_leaves_its_pane_running() {
    let (mut app, ctx, dir) = fixture();
    let pane = app.active_pane().unwrap();
    let first = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&first)
        .unwrap()
        .write(b"cd /tmp; printf 'FIRST_%s\\n' READY\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&first]).contains("FIRST_READY")
    });
    app.refresh_directories(&ctx, true);
    press(&mut app, &ctx, Action::NewTab);
    let second = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&second)
        .unwrap()
        .write(b"cd /; printf 'SECOND_%s\\n' READY\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&second]).contains("SECOND_READY")
    });
    app.refresh_directories(&ctx, true);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&output);
    let first_label = labels
        .iter()
        .find(|(text, _)| text == "/private/tmp")
        .unwrap()
        .1;
    click(&mut app, &ctx, first_label.center());
    assert_eq!(app.active_terminal(), Some(first));
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&output);
    let second_label = labels.iter().find(|(text, _)| text == "/").unwrap().1;
    assert!(!labels
        .iter()
        .any(|(text, rect)| (text == "×" || text == "+")
            && rect.left() >= app.content_bounds.x
            && rect.top() < app.preferences.header_height()));
    click(&mut app, &ctx, second_label.center());
    press(&mut app, &ctx, Action::CloseTab);
    assert!(!app.sessions.contains_key(&second));
    assert_eq!(app.active_pane(), Some(pane));
    assert_eq!(app.active_terminal(), Some(first));
    assert_eq!(app.sessions.len(), 1);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn workspace_close_requires_confirmation_and_cancel_preserves_sessions() {
    let (mut app, ctx, dir) = fixture();
    let workspace = app.manager.active_workspace.unwrap();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    // Use the user's configurable Ctrl+W; do not change shipped shortcut defaults.
    let mut bindings = kiterm_keybindings::defaults();
    bindings.push(kiterm_keybindings::Binding {
        shortcut: "Ctrl+W".into(),
        action: Action::CloseWorkspace,
    });
    app.dispatcher = Dispatcher::new(&bindings).unwrap();
    key(&mut app, &ctx, Key::W, Modifiers::CTRL);
    assert_eq!(
        app.pending_workspace_close.map(|(id, _)| id),
        Some(workspace)
    );
    assert!(app.blocked());
    press(&mut app, &ctx, Action::NewTab);
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.manager.active_workspace, Some(workspace));
    key(&mut app, &ctx, Key::W, Modifiers::CTRL);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    key(&mut app, &ctx, Key::W, Modifiers::CTRL);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let cancel = painted_text(&output)
        .into_iter()
        .find(|(text, _)| text == "Cancel")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, cancel);
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.manager.workspaces.len(), 1);
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"printf 'CANCEL_%s\\n' ALIVE\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("CANCEL_ALIVE")
    });
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn confirmation_closes_only_requested_workspace_and_persists_remaining_sessions() {
    let (mut app, ctx, dir) = fixture();
    let a = app.manager.active_workspace.unwrap();
    press(&mut app, &ctx, Action::SplitRight);
    press(&mut app, &ctx, Action::NewTab);
    let closing: Vec<_> = app.sessions.keys().copied().collect();
    assert_eq!(closing.len(), 3);
    let b = app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    let survivor = app.active_terminal().unwrap();
    let pid = app.sessions[&survivor].process_id();
    app.manager.select(a);
    app.command(kiterm_ui::Command::Action(Action::CloseWorkspace), &ctx);
    assert!(closing.iter().all(|id| app.sessions.contains_key(id)));
    // Confirmation remains tied to the requested UUID rather than current selection.
    app.manager.select(b);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let confirm = painted_text(&output)
        .into_iter()
        .find(|(text, _)| text == "Close workspace")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, confirm);
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.manager.active_workspace, Some(b));
    assert_eq!(app.manager.workspaces.len(), 1);
    assert!(closing.iter().all(|id| !app.sessions.contains_key(id)));
    assert_eq!(app.sessions[&survivor].process_id(), pid);
    let state = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    assert_eq!(state.manager.workspaces.len(), 1);
    assert_eq!(state.manager.active_workspace, Some(b));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_final_terminal_confirms_workspace_but_ordinary_terminal_close_does_not() {
    let (mut app, ctx, dir) = fixture();
    let workspace = app.manager.active_workspace.unwrap();
    let original = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::NewTab);
    press(&mut app, &ctx, Action::CloseTab);
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.sessions.len(), 1);
    press(&mut app, &ctx, Action::CloseTab);
    assert_eq!(
        app.pending_workspace_close.map(|(id, _)| id),
        Some(workspace)
    );
    assert!(app.sessions.contains_key(&original));
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert_eq!(app.manager.active_workspace, Some(workspace));
    assert!(app.sessions.contains_key(&original));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn insufficient_split_room_uses_bottom_center_toast_without_dismiss_or_layout_change() {
    let (mut app, ctx, dir) = fixture();
    let pane = app.active_pane().unwrap();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let original_height = app.content_bounds.height;
    for action in [Action::SplitRight, Action::SplitDown] {
        app.content_bounds = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: MIN_PANE[0] * 2.0 + DIVIDER - 1.0,
            height: MIN_PANE[1] * 2.0 + DIVIDER - 1.0,
        };
        app.action(action, &ctx);
        assert!(app.toast.is_some());
        assert!(app.error.is_none());
        assert_eq!(app.active_pane(), Some(pane));
        assert_eq!(app.sessions.len(), 1);
        assert_eq!(app.sessions[&terminal].process_id(), pid);
    }
    let created = ctx.input(|i| i.time);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&output);
    assert!(!labels.iter().any(|(text, _)| text == "Dismiss"));
    let toast_rect = labels
        .iter()
        .find(|(text, _)| text.starts_with("Not enough room to split"))
        .unwrap()
        .1;
    assert!((toast_rect.center().x - 600.0).abs() < 3.0);
    assert!(toast_rect.bottom() > 700.0 && toast_rect.bottom() < 800.0);
    assert_eq!(
        app.content_bounds.height, original_height,
        "An overlay must not reserve a bottom panel"
    );
    let output = ctx.run(
        egui::RawInput {
            time: Some(created + 3.01),
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            ..Default::default()
        },
        |ctx| app.draw(ctx),
    );
    assert!(app.toast.is_none());
    assert!(app.error.is_none());
    assert!(!painted_text(&output)
        .iter()
        .any(|(text, _)| text.starts_with("Not enough room to split")));
    // Other errors deliberately retain their current presentation.
    app.report(Err(anyhow::anyhow!("Unrelated error")));
    assert_eq!(app.error.as_deref(), Some("Unrelated error"));
    assert!(app.toast.is_none());
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

fn reopen(app: &mut App, ctx: &egui::Context) {
    press(app, ctx, Action::ReopenLastClosed);
}

#[test]
fn reopen_pane_restores_layout_local_tabs_and_fresh_processes() {
    let (mut app, ctx, dir) = fixture();
    let original = app.active_terminal().unwrap();
    let original_pid = app.sessions[&original].process_id();
    reopen(&mut app, &ctx); // Empty history is a no-op.
    assert_eq!(app.sessions.len(), 1);
    press(&mut app, &ctx, Action::SplitRight);
    press(&mut app, &ctx, Action::SplitDown);
    press(&mut app, &ctx, Action::NewTab);
    let saved = app.manager.active().unwrap().clone();
    let pane = saved.active_pane().unwrap().clone();
    let old_pids: Vec<_> = pane
        .tabs
        .iter()
        .map(|t| app.sessions[&t.id].process_id())
        .collect();
    press(&mut app, &ctx, Action::ClosePane);
    assert_eq!(app.closed_items.len(), 1);
    assert!(pane.tabs.iter().all(|t| !app.sessions.contains_key(&t.id)));
    reopen(&mut app, &ctx);
    let restored = app.manager.active().unwrap();
    assert_eq!(restored.layout, saved.layout);
    assert_eq!(restored.active_pane, pane.id);
    assert_eq!(restored.active_pane().unwrap().active_tab, pane.active_tab);
    assert_eq!(restored.active_pane().unwrap().tabs.len(), 2);
    assert!(app.closed_items.is_empty());
    assert_eq!(app.sessions[&original].process_id(), original_pid);
    for (tab, old_pid) in pane.tabs.iter().zip(old_pids) {
        assert_ne!(app.sessions[&tab.id].process_id(), old_pid);
        app.sessions
            .get_mut(&tab.id)
            .unwrap()
            .write(b"printf 'REOPEN_%s\\n' OK\r")
            .unwrap();
    }
    until(&mut app, |app| {
        pane.tabs
            .iter()
            .all(|t| text(&app.sessions[&t.id]).contains("REOPEN_OK"))
    });
    app.manager.validate().unwrap();
    let persisted = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    assert_eq!(persisted.manager.active().unwrap().layout, saved.layout);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reopen_workspace_then_pane_follows_confirmed_close_order() {
    let (mut app, ctx, dir) = fixture();
    let workspace = app.manager.active_workspace.unwrap();
    press(&mut app, &ctx, Action::SplitRight);
    let saved = app.manager.active().unwrap().clone();
    press(&mut app, &ctx, Action::ClosePane);
    let other = app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    let survivor = app.active_terminal().unwrap();
    let pid = app.sessions[&survivor].process_id();
    app.manager.select(workspace);
    app.action(Action::CloseWorkspace, &ctx);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert_eq!(
        app.closed_items.len(),
        1,
        "Cancellation must not enter history"
    );
    app.action(Action::CloseWorkspace, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let confirm = painted_text(&output)
        .into_iter()
        .find(|(text, _)| text == "Close workspace")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, confirm);
    assert_eq!(app.closed_items.len(), 2);
    assert_eq!(app.manager.active_workspace, Some(other));
    reopen(&mut app, &ctx);
    assert_eq!(app.manager.workspaces[0].id, workspace);
    assert_eq!(app.manager.active_workspace, Some(workspace));
    assert_eq!(app.manager.active().unwrap().panes.len(), 1);
    reopen(&mut app, &ctx);
    assert_eq!(app.manager.active().unwrap().layout, saved.layout);
    assert_eq!(app.sessions[&survivor].process_id(), pid);
    assert!(app.closed_items.is_empty());
    app.manager.validate().unwrap();
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reopen_preserves_layout_edits_and_failed_spawn_can_be_retried() {
    let (mut app, ctx, dir) = fixture();
    press(&mut app, &ctx, Action::SplitRight);
    let closed = app.active_pane().unwrap();
    let terminal = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::CloseTab); // Last terminal in a split closes its pane.
    assert_eq!(app.closed_items.len(), 1);
    press(&mut app, &ctx, Action::SplitDown);
    let added = app.active_pane().unwrap();
    let live: Vec<_> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    let edited = app.manager.active().unwrap().layout.clone();
    app.preferences.shell = "/kiterm/nonexistent-shell".into();
    reopen(&mut app, &ctx);
    assert!(app.error.is_some());
    assert_eq!(app.manager.active().unwrap().layout, edited);
    assert_eq!(app.closed_items.len(), 1);
    assert_eq!(app.sessions.len(), 2);
    app.preferences.shell = "/bin/sh".into();
    reopen(&mut app, &ctx);
    assert_eq!(app.manager.active().unwrap().panes.len(), 3);
    assert_eq!(app.active_pane(), Some(closed));
    assert!(app.sessions.contains_key(&terminal));
    assert!(app
        .manager
        .active()
        .unwrap()
        .panes
        .iter()
        .any(|p| p.id == added));
    for (id, pid) in live {
        assert_eq!(app.sessions[&id].process_id(), pid);
    }
    assert!(app.closed_items.is_empty());
    app.manager.validate().unwrap();
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closing_an_ordinary_terminal_does_not_enter_pane_workspace_history() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::NewTab);
    press(&mut app, &ctx, Action::CloseTab);
    assert!(app.closed_items.is_empty());
    reopen(&mut app, &ctx);
    assert_eq!(app.active_terminal(), Some(terminal));
    assert_eq!(app.sessions.len(), 1);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn reopen_last_workspace_restores_all_panes_tabs_and_metadata() {
    let (mut app, ctx, dir) = fixture();
    press(&mut app, &ctx, Action::SplitRight);
    press(&mut app, &ctx, Action::NewTab);
    press(&mut app, &ctx, Action::SplitDown);
    app.manager.active_mut().unwrap().description = "My project".into();
    app.refresh_directories(&ctx, true);
    let saved = app.manager.active().unwrap().clone();
    let pids: Vec<_> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    app.action(Action::CloseWorkspace, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let confirm = painted_text(&output)
        .into_iter()
        .find(|(text, _)| text == "Close workspace")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, confirm);
    assert!(app.manager.workspaces.is_empty());
    assert!(app.sessions.is_empty());
    reopen(&mut app, &ctx);
    let restored = app.manager.active().unwrap();
    assert_eq!(
        toml::to_string(restored).unwrap(),
        toml::to_string(&saved).unwrap()
    );
    assert_eq!(app.sessions.len(), 4);
    for (id, pid) in pids {
        assert_ne!(app.sessions[&id].process_id(), pid);
    }
    assert!(app.pending_workspace_close.is_none());
    assert!(app.closed_items.is_empty());
    app.manager.validate().unwrap();
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_menu_opens_existing_settings_without_restarting_sessions() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    app.native_menu_action(kiterm_platform::SettingsMenuAction::OpenSettings, &ctx);
    assert!(app
        .settings
        .as_ref()
        .is_some_and(|text| !text.draft.font_family.is_empty()));
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_menu_opens_settings_in_the_focused_application_window() {
    let (mut root, ctx, dir) = fixture();
    let mut manager = WorkspaceManager::default();
    manager.create("Other window".into(), dir.clone());
    let mut child = App::new(manager, root.preferences.clone(), dir.join("child.json")).unwrap();
    child.reconcile(&ctx);
    let terminal = child.active_terminal().unwrap();
    let pid = child.sessions[&terminal].process_id();
    let id = egui::ViewportId::from_hash_of("native-menu-window");
    root.windows.push((id, child));
    let mut raw = egui::RawInput::default();
    raw.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .focused = Some(false);
    raw.viewports.insert(
        id,
        egui::ViewportInfo {
            focused: Some(true),
            ..Default::default()
        },
    );
    let _ = ctx.run(raw, |ctx| {
        root.native_menu_action(kiterm_platform::SettingsMenuAction::OpenSettings, ctx)
    });
    assert!(root.settings.is_none());
    assert!(root.windows[0].1.settings.is_some());
    assert_eq!(root.windows[0].1.sessions[&terminal].process_id(), pid);
    // OS menu tracking can temporarily omit viewport focus; retain the last target.
    root.windows[0].1.settings = None;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        root.native_menu_action(kiterm_platform::SettingsMenuAction::OpenSettings, ctx);
    });
    assert!(root.settings.is_none());
    assert!(root.windows[0].1.settings.is_some());
    drop(root);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_menu_does_not_open_settings_in_a_closed_hidden_root_window() {
    let (mut root, ctx, dir) = fixture();
    let mut manager = WorkspaceManager::default();
    manager.create("Visible window".into(), dir.clone());
    let child = App::new(manager, root.preferences.clone(), dir.join("child.json")).unwrap();
    root.windows
        .push((egui::ViewportId::from_hash_of("visible-window"), child));
    root.root_hidden = true;
    root.native_menu_action(kiterm_platform::SettingsMenuAction::OpenSettings, &ctx);
    assert!(root.settings.is_none());
    assert!(root.windows[0].1.settings.is_some());
    drop(root);
    std::fs::remove_dir_all(dir).unwrap();
}

fn click_label(app: &mut App, ctx: &egui::Context, label: &str) {
    frame(app, ctx, Vec::new(), Modifiers::NONE);
    let output = frame(app, ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&output);
    let pos = labels
        .iter()
        .rev()
        .find(|(text, _)| text == label)
        .unwrap_or_else(|| {
            panic!(
                "Missing label {label:?}; labels: {:?}",
                labels.iter().map(|(t, _)| t).collect::<Vec<_>>()
            )
        })
        .1
        .center();
    click(app, ctx, pos);
}

#[test]
fn graphical_settings_have_sections_theme_picker_and_cancel_without_mutations() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let original = app.preferences.clone();
    press(&mut app, &ctx, Action::OpenSettings);
    click_label(&mut app, &ctx, "Kiterm Dark");
    click_label(&mut app, &ctx, "Kanagawa");
    assert_eq!(app.settings.as_ref().unwrap().draft.theme, Theme::Kanagawa);
    app.action(Action::OpenSettings, &ctx);
    assert_eq!(
        app.settings.as_ref().unwrap().draft.theme,
        Theme::Kanagawa,
        "Reopening Settings must preserve its unsaved draft"
    );
    assert_eq!(app.preferences, original);
    click_label(&mut app, &ctx, "Fonts");
    click_label(&mut app, &ctx, "IosevkaTerm NF");
    click_label(&mut app, &ctx, "Search installed fonts");
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("Hack Nerd Font Mono".into())],
        Modifiers::NONE,
    );
    click_label(&mut app, &ctx, "Hack Nerd Font Mono");
    assert_eq!(
        app.settings.as_ref().unwrap().draft.font_family,
        "Hack Nerd Font Mono"
    );
    for section in [
        "Fonts",
        "Interface",
        "Behavior",
        "Shortcuts",
        "Advanced TOML",
        "Appearance",
    ] {
        click_label(&mut app, &ctx, section);
        assert!(app.settings.is_some());
    }
    click_label(&mut app, &ctx, "Cancel");
    assert!(app.settings.is_none());
    assert_eq!(app.preferences, original);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    assert!(!app.config_path.exists());
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn graphical_save_applies_and_persists_colors_metrics_behavior_and_shortcuts_without_restarting_shells(
) {
    let (mut app, ctx, dir) = fixture();
    press(&mut app, &ctx, Action::SplitRight);
    press(&mut app, &ctx, Action::NewTab);
    let original_workspace = app.manager.active_workspace.unwrap();
    app.manager.create("Inactive".into(), dir.clone());
    app.reconcile(&ctx);
    app.manager.select(original_workspace);
    let pids: Vec<_> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    app.action(Action::OpenSettings, &ctx);
    {
        let draft = &mut app.settings.as_mut().unwrap().draft;
        draft.theme = Theme::Catppuccin;
        draft.font_size = 16.0;
        draft.line_spacing = 3.0;
        draft.character_spacing = 1.0;
        draft.sidebar_width = 280.0;
        draft.header_font_size = 14.0;
        draft.density = kiterm_config::Density::Comfortable;
        draft.terminal_padding = 12.0;
        draft.divider_width = 10.0;
        draft.full_paths = true;
        draft.cursor_shape = kiterm_config::CursorShape::Beam;
        draft.scrollback_lines = 50;
        draft.scroll_speed = 2.0;
        draft.pane_resize_step = 40.0;
        draft.keybindings.retain(|b| b.action != Action::NewTab);
        draft.keybindings.push(kiterm_keybindings::Binding {
            shortcut: "Cmd+Y".into(),
            action: Action::NewTab,
        });
    }
    // Use the same real button/action path as the user; fixtures isolate the file.
    click_label(&mut app, &ctx, "Save and apply");
    assert!(
        app.settings.as_ref().unwrap().error.is_none(),
        "{:?}",
        app.settings.as_ref().unwrap().error
    );
    assert_eq!(app.preferences.theme, Theme::Catppuccin);
    assert_eq!(app.preferences.line_spacing, 3.0);
    assert_eq!(app.appearance, Theme::Catppuccin.colors(true));
    let restored = Config::load(&app.config_path).unwrap().unwrap();
    assert_eq!(restored, app.preferences);
    for (id, pid) in &pids {
        assert_eq!(app.sessions[id].process_id(), *pid);
        let snapshot = app.sessions[id].snapshot().unwrap();
        assert_eq!(snapshot.cursor_shape, kiterm_terminal::CursorStyle::Beam);
        assert!(snapshot
            .cells
            .iter()
            .all(|c| c.background == app.appearance.background.0));
    }
    click_label(&mut app, &ctx, "Cancel");
    key(&mut app, &ctx, Key::Y, cmd());
    assert_eq!(app.sessions.len(), pids.len() + 1);
    for (id, pid) in pids {
        assert_eq!(app.sessions[&id].process_id(), pid);
    }
    let pane = app.active_pane().unwrap();
    let before = app
        .geometry()
        .panes
        .iter()
        .find(|(id, _)| *id == pane)
        .unwrap()
        .1
        .width;
    app.action(Action::ResizePaneLeft, &ctx);
    let after = app
        .geometry()
        .panes
        .iter()
        .find(|(id, _)| *id == pane)
        .unwrap()
        .1
        .width;
    assert!((after - before - 40.0).abs() < 1.0);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_settings_or_custom_theme_leave_configuration_and_sessions_unchanged() {
    let (mut app, ctx, dir) = fixture();
    app.preferences.save(&app.config_path).unwrap();
    let before = std::fs::read_to_string(&app.config_path).unwrap();
    let original = app.preferences.clone();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let mut invalid = original.clone();
    invalid.keybindings.push(invalid.keybindings[0].clone());
    assert!(app
        .save_configuration(invalid, &app.config_path.clone(), &ctx)
        .is_err());
    invalid = original.clone();
    invalid.theme = Theme::Custom;
    invalid.custom_theme = "missing.toml".into();
    assert!(app
        .save_configuration(invalid, &app.config_path.clone(), &ctx)
        .is_err());
    assert_eq!(std::fs::read_to_string(&app.config_path).unwrap(), before);
    assert_eq!(app.preferences, original);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn system_appearance_changes_update_palette_without_restarting_sessions() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let mut config = app.preferences.clone();
    config.theme = Theme::System;
    app.accept_configuration(config, &ctx).unwrap();
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        let _ = ctx.run(
            egui::RawInput {
                system_theme: Some(theme),
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert_eq!(
            app.appearance,
            Theme::System.colors(theme == egui::Theme::Dark)
        );
        assert_eq!(app.sessions[&terminal].process_id(), pid);
        assert!(app.sessions[&terminal]
            .snapshot()
            .unwrap()
            .cells
            .iter()
            .all(|c| c.background == app.appearance.background.0));
    }
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn custom_theme_files_apply_and_workspace_confirmation_can_be_configured() {
    let (mut app, ctx, dir) = fixture();
    std::fs::create_dir_all(dir.join("themes")).unwrap();
    let mut colors = Theme::Light.colors(false);
    colors.background = kiterm_config::Color([9, 10, 11]);
    std::fs::write(
        dir.join("themes/custom.toml"),
        toml::to_string_pretty(&colors).unwrap(),
    )
    .unwrap();
    let mut config = app.preferences.clone();
    config.theme = Theme::Custom;
    config.custom_theme = "custom.toml".into();
    app.accept_configuration(config, &ctx).unwrap();
    assert_eq!(app.appearance, colors);
    app.preferences.confirm_workspace_close = false;
    app.action(Action::CloseWorkspace, &ctx);
    assert!(app.pending_workspace_close.is_none());
    assert!(app.manager.workspaces.is_empty());
    assert!(app.sessions.is_empty());
    assert_eq!(app.closed_items.len(), 1);
    reopen(&mut app, &ctx);
    assert_eq!(app.manager.workspaces.len(), 1);
    assert!(app.sessions.values().all(|s| s
        .snapshot()
        .unwrap()
        .cells
        .iter()
        .all(|c| c.background == [9, 10, 11])));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shortcut_conflicts_disable_graphical_save_and_missing_themes_do_not_block_settings() {
    let (mut app, ctx, dir) = fixture();
    app.preferences.theme = Theme::Custom;
    app.preferences.custom_theme = "deleted.toml".into();
    app.action(Action::OpenSettings, &ctx);
    assert!(
        app.settings.is_some(),
        "Settings must stay accessible even if a selected theme was deleted"
    );
    let draft = &mut app.settings.as_mut().unwrap().draft;
    draft.theme = Theme::Dark;
    draft.keybindings.push(draft.keybindings[0].clone());
    click_label(&mut app, &ctx, "Save and apply");
    assert!(!app.config_path.exists());
    assert_eq!(
        app.preferences.theme,
        Theme::Custom,
        "Disabled save must not mutate the active configuration"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn large_fonts_keep_settings_save_visible_and_pane_geometry_usable() {
    let (mut app, ctx, dir) = fixture();
    let mut config = app.preferences.clone();
    config.font_size = 48.0;
    config.ui_font_size = 28.0;
    config.header_font_size = 28.0;
    config.line_spacing = 24.0;
    config.terminal_padding = 40.0;
    config.density = kiterm_config::Density::Comfortable;
    app.accept_configuration(config, &ctx).unwrap();
    assert!(app.minimum_pane()[1] >= app.preferences.header_height() + 120.0);
    app.action(Action::OpenSettings, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&output);
    let save = labels
        .iter()
        .find(|(text, _)| text == "Save and apply")
        .expect("Large-font settings must retain its Save button")
        .1;
    assert!(
        save.center().y < 800.0,
        "Save is outside the viewport: {save:?}"
    );
    assert!(save.center().x < 1200.0);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cursor_blink_changes_visibility_and_schedules_idle_repaints() {
    let (mut app, ctx, dir) = fixture();
    app.preferences.cursor_blink = true;
    fn contains_cursor(shape: &egui::epaint::Shape, color: Color32) -> bool {
        match shape {
            egui::epaint::Shape::Rect(rect) => rect.fill == color,
            egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|s| contains_cursor(s, color)),
            _ => false,
        }
    }
    for (time, visible) in [(0.1, true), (0.6, false), (1.1, true)] {
        let output = ctx.run(
            egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert_eq!(
            output
                .shapes
                .iter()
                .any(|s| contains_cursor(&s.shape, ui_color(app.appearance.cursor))),
            visible
        );
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT].repaint_delay
                <= Duration::from_millis(250)
        );
    }
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn terminal_opacity_is_one_composited_layer_and_keeps_text_and_headers_opaque() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let mut config = app.preferences.clone();
    config.background_opacity = 0.65;
    app.accept_configuration(config, &ctx).unwrap();
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    fn fills(shape: &egui::epaint::Shape, out: &mut Vec<Color32>) {
        match shape {
            egui::epaint::Shape::Rect(r) => out.push(r.fill),
            egui::epaint::Shape::Vec(shapes) => {
                for s in shapes {
                    fills(s, out);
                }
            }
            _ => {}
        }
    }
    let mut colors = Vec::new();
    for shape in output.shapes {
        fills(&shape.shape, &mut colors);
    }
    let alpha = kiterm_renderer::background_color(app.appearance.background.0, 0.65);
    assert_eq!(
        colors.iter().filter(|c| **c == alpha).count(),
        1,
        "Default background must be composited exactly once"
    );
    assert!(
        !colors.contains(&ui_color(app.appearance.background)),
        "Opaque underlays would hide the desktop"
    );
    assert!(colors.contains(&ui_color(app.appearance.header)));
    assert_eq!(
        <App as eframe::App>::clear_color(&app, &ctx.style().visuals),
        [0.0; 4]
    );
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn graphical_opacity_is_staged_then_saved_and_reloaded_without_restarting_ptys() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    app.action(Action::OpenSettings, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE); // Size the settings window.
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    assert!(painted_text(&output)
        .iter()
        .any(|(text, _)| text == "Terminal background opacity"));
    app.settings.as_mut().unwrap().draft.background_opacity = 0.7;
    assert_eq!(app.preferences.background_opacity, 1.0);
    click_label(&mut app, &ctx, "Cancel");
    assert_eq!(app.preferences.background_opacity, 1.0);
    assert!(!app.config_path.exists());
    app.action(Action::OpenSettings, &ctx);
    app.settings.as_mut().unwrap().draft.background_opacity = 0.7;
    click_label(&mut app, &ctx, "Save and apply");
    assert!(app.settings.as_ref().unwrap().error.is_none());
    assert!((app.preferences.background_opacity - 0.7).abs() < 0.001);
    let config = Config::load(&app.config_path).unwrap().unwrap();
    assert!((config.background_opacity - 0.7).abs() < 0.001);
    app.preferences.background_opacity = 1.0;
    app.reload_configuration(&ctx).unwrap();
    assert!((app.preferences.background_opacity - 0.7).abs() < 0.001);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn metrics_footer_reserves_only_its_height_and_preserves_live_terminal_sessions() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    assert!(
        app.metrics_monitor.is_none(),
        "Test fixtures/child App constructors must not create sampling workers"
    );
    app.metric_history = vec![kiterm_platform::metrics::SystemSample {
        cpu_percent: Some(25.0),
        gpu_percent: Some(50.0),
        ..Default::default()
    }]
    .into();
    let before = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let output = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let after = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let labels = painted_text(&output);
    for name in ["CPU", "GPU", "RAM", "DISK", "25%", "50%"] {
        assert!(labels.iter().any(|(text, _)| text == name));
    }
    assert!(labels
        .iter()
        .any(|(text, _)| text.ends_with(&before.replace(' ', " · "))
            || text.ends_with(&after.replace(' ', " · "))));
    assert_eq!(app.content_bounds.height, 800.0 - kiterm_ui::FOOTER_HEIGHT);
    assert_eq!(
        app.content_bounds.y, 0.0,
        "Footer must not reintroduce a global terminal top bar"
    );
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"printf 'FOOTER_%s\\n' ALIVE\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("FOOTER_ALIVE")
    });
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn footer_local_clock_updates_even_without_workspaces_or_running_shells() {
    let (mut app, ctx, dir) = fixture();
    app.sessions.clear();
    app.manager.workspaces.clear();
    app.manager.active_workspace = None;
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let labels = painted_text(&out);
    assert!(labels.iter().any(|(text, _)| text == "CPU"));
    assert!(labels
        .iter()
        .any(|(text, _)| text.starts_with("— · ") && text.contains(" · ") && text.contains(':')));
    assert!(out.viewport_output[&egui::ViewportId::ROOT].repaint_delay <= Duration::from_secs(1));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_categories_and_footer_fit_compact_windows_without_changing_live_sessions() {
    for (size, font_size, theme) in [
        (egui::vec2(640.0, 480.0), 14.0, Theme::Dark),
        (egui::vec2(1200.0, 800.0), 28.0, Theme::Light),
    ] {
        let (mut app, ctx, dir) = fixture();
        let terminal = app.active_terminal().unwrap();
        let pid = app.sessions[&terminal].process_id();
        let mut config = app.preferences.clone();
        config.ui_font_size = font_size;
        config.theme = theme;
        app.accept_configuration(config, &ctx).unwrap();
        let saved = app.preferences.clone();
        app.action(Action::OpenSettings, &ctx);
        {
            let mut render = |events: Vec<Event>| {
                let mut raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                };
                app.capture_events(&mut raw.events);
                ctx.run(raw, |ctx| app.draw(ctx))
            };
            render(Vec::new());
            render(Vec::new());
            let mut out = render(Vec::new());
            let categories = [
                "Appearance",
                "Fonts",
                "Interface",
                "Behavior",
                "Shortcuts",
                "Advanced TOML",
            ];
            for category in categories {
                let labels = painted_text(&out);
                let pos = labels
                    .iter()
                    .filter(|(text, _)| text == category)
                    .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
                    .unwrap()
                    .1
                    .center();
                render(vec![Event::PointerMoved(pos)]);
                for pressed in [true, false] {
                    render(vec![Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }]);
                }
                out = render(Vec::new());
                let labels = painted_text(&out);
                for action in ["Reset defaults", "Cancel", "Save and apply"] {
                    let rect = labels.iter().find(|(text, _)| text == action).unwrap().1;
                    assert!(
                        rect.min.x >= 0.0
                            && rect.max.x <= size.x
                            && rect.min.y >= 0.0
                            && rect.max.y <= size.y,
                        "{category} at {size:?}: footer action {action} clipped: {rect:?}"
                    );
                }
                let nav: Vec<_> = categories
                    .iter()
                    .map(|name| {
                        labels
                            .iter()
                            .filter(|(text, _)| text == name)
                            .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
                            .unwrap()
                            .1
                    })
                    .collect();
                assert!(nav.windows(2).all(|pair| pair[0].bottom() < pair[1].top()));
                assert!(
                    nav.iter()
                        .all(|rect| (rect.left() - nav[0].left()).abs() < 0.1),
                    "Category icons must not disturb label alignment: {nav:?}"
                );
                for label in &nav {
                    let icon = Rect::from_min_max(
                        egui::pos2(label.left() - 19.0, label.center().y - 8.0),
                        egui::pos2(label.left() - 3.0, label.center().y + 8.0),
                    );
                    assert!(
                        out.shapes.iter().any(|s| {
                            let bounds = s.shape.visual_bounding_rect();
                            bounds.width() <= 16.0
                                && bounds.height() <= 16.0
                                && bounds.intersects(icon)
                        }),
                        "Each category needs a vector icon before its label"
                    );
                }

                // Widget text in the main pane must not extend beyond the window.
                for shape in &out.shapes {
                    if let egui::epaint::Shape::Text(t) = &shape.shape {
                        if t.pos.x > nav[0].right() + 12.0
                            && t.pos.y > nav[0].top()
                            && t.pos.y < size.y - 60.0
                        {
                            assert!(
                                t.pos.x + t.galley.size().x <= size.x + 0.1,
                                "{category}: control text exceeds window: {:?}",
                                t.galley.job.text
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(app.preferences, saved);
        assert_eq!(app.sessions[&terminal].process_id(), pid);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn settings_titles_stay_compact_and_window_cannot_be_collapsed() {
    let (mut app, ctx, dir) = fixture();
    let mut config = app.preferences.clone();
    config.ui_font_size = 28.0;
    app.accept_configuration(config, &ctx).unwrap();
    let collapse_id = egui::Id::new(("settings", ctx.viewport_id())).with("collapsing");
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, collapse_id, false);
    state.set_open(false);
    state.store(&ctx);
    app.action(Action::OpenSettings, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let title = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::epaint::Shape::Text(t) if t.galley.job.text == "Settings" => Some(t),
            _ => None,
        })
        .unwrap();
    assert!(title
        .galley
        .job
        .sections
        .iter()
        .all(|s| s.format.font_id.size == 16.0));
    let pos = title.pos + title.galley.size() / 2.0;
    for _ in 0..2 {
        click(&mut app, &ctx, pos);
    }
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    assert!(app.settings.is_some());
    assert!(painted_text(&out)
        .iter()
        .any(|(text, _)| text == "Save and apply"));
    assert!(
        egui::collapsing_header::CollapsingState::load(&ctx, collapse_id)
            .unwrap()
            .is_open()
    );
    for shape in out.shapes {
        if let egui::epaint::Shape::Text(t) = shape.shape {
            if ["Settings", "Appearance", "Save and apply", "Cancel"]
                .contains(&t.galley.job.text.as_str())
            {
                assert!(t
                    .galley
                    .job
                    .sections
                    .iter()
                    .all(|s| s.format.font_id.size <= 16.0));
            }
        }
    }
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rename_workspace_dialog_has_compact_styled_controls_and_keeps_enter_escape_behavior() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let mut config = app.preferences.clone();
    config.ui_font_size = 28.0;
    app.accept_configuration(config, &ctx).unwrap();
    app.action(Action::RenameWorkspace, &ctx);
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    for (label, size) in [
        ("Rename workspace", 16.0),
        ("Name", 13.0),
        ("Rename", 13.0),
        ("Cancel", 13.0),
    ] {
        let text = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == label => Some(t),
                _ => None,
            })
            .unwrap();
        assert!(
            text.galley
                .job
                .sections
                .iter()
                .all(|s| s.format.font_id.size == size),
            "{label}"
        );
    }
    let labels = painted_text(&out);
    let rename = labels.iter().find(|(text, _)| text == "Rename").unwrap().1;
    let cancel = labels.iter().find(|(text, _)| text == "Cancel").unwrap().1;
    assert!(cancel.right() < rename.left());
    app.dialog.as_mut().unwrap().name = "Project renamed".into();
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(app.manager.active().unwrap().name, "Project renamed");
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    app.action(Action::RenameWorkspace, &ctx);
    app.dialog.as_mut().unwrap().name = "Discard this".into();
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.dialog.is_none());
    assert_eq!(app.manager.active().unwrap().name, "Project renamed");
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn rename_dialog_size_follows_content_instead_of_empty_available_height() {
    for font_size in [14.0, 28.0] {
        let (mut app, ctx, dir) = fixture();
        let mut config = app.preferences.clone();
        config.ui_font_size = font_size;
        app.accept_configuration(config, &ctx).unwrap();
        app.action(Action::RenameWorkspace, &ctx);
        for _ in 0..3 {
            frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
        }
        let rect = ctx
            .memory(|memory| {
                memory.area_rect(egui::Id::new(("workspace-dialog", ctx.viewport_id())))
            })
            .unwrap();
        assert!(
            rect.height() < 240.0,
            "Rename must be content-sized, not a large empty window: {rect:?}"
        );
        assert!(
            rect.width() < 440.0,
            "Keep regular compact input width: {rect:?}"
        );
        let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
        let labels = painted_text(&out);
        let name = labels.iter().find(|(t, _)| t == "Name").unwrap().1;
        let rename = labels.iter().find(|(t, _)| t == "Rename").unwrap().1;
        assert!(
            rename.top() - name.bottom() < 100.0,
            "No expanded empty gap before action row"
        );
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn escape_cancels_every_modal_without_saving_or_closing_terminal_sessions() {
    let (mut app, ctx, dir) = fixture();
    let saved = app.preferences.clone();
    let workspace = app.manager.active_workspace;
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    let name = app.manager.active().unwrap().name.clone();
    for action in [
        Action::NewWorkspace,
        Action::RenameWorkspace,
        Action::EditWorkspaceDescription,
        Action::OpenSettings,
        Action::CloseWorkspace,
    ] {
        app.action(action, &ctx);
        if let Some(dialog) = &mut app.dialog {
            dialog.name = "Unsaved draft".into();
        }
        if let Some(settings) = &mut app.settings {
            settings.draft.font_size = 30.0;
        }
        frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
        let mut events = vec![Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }];
        app.capture_events(&mut events);
        assert!(
            app.terminal_events.is_empty(),
            "Modal Escape must never enter the PTY route"
        );
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1200.0, 800.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(!app.blocked(), "{action:?} must close with a single Escape");
        assert_eq!(app.preferences, saved);
        assert_eq!(app.manager.active_workspace, workspace);
        assert_eq!(app.manager.active().unwrap().name, name);
        assert_eq!(app.sessions[&terminal].process_id(), pid);
    }
    // If two dialogs are layered, only the topmost closes per keypress.
    app.action(Action::RenameWorkspace, &ctx);
    app.action(Action::OpenSettings, &ctx);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.settings.is_none() && app.dialog.is_some());
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(!app.blocked());
    let mut events = vec![Event::Key {
        key: Key::Escape,
        physical_key: Some(Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }];
    app.capture_events(&mut events);
    assert!(events.is_empty());
    assert!(
        app.terminal_events.iter().any(|e| matches!(
            e,
            Event::Key {
                key: Key::Escape,
                ..
            }
        )),
        "Outside a modal Escape must still reach terminal applications"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn split_shortcuts_and_hover_actions_inherit_live_parent_cwd_without_waiting_for_poll() {
    for down in [false, true] {
        for hover in [false, true] {
            let (mut app, ctx, dir) = fixture();
            let sub = dir.join("www html").join("proyecto-é");
            std::fs::create_dir_all(&sub).unwrap();
            let parent = app.active_pane().unwrap();
            let original = app.active_terminal().unwrap();
            let pid = app.sessions[&original].process_id();
            let other = if hover {
                app.action(Action::SplitRight, &ctx);
                let other = app.active_pane().unwrap();
                app.focus_pane(parent);
                Some(other)
            } else {
                None
            };
            app.sessions
                .get_mut(&original)
                .unwrap()
                .write(
                    format!("cd '{}'; printf 'SPLIT_CWD_%s\\n' READY\r", sub.display()).as_bytes(),
                )
                .unwrap();
            until(&mut app, |app| {
                text(&app.sessions[&original]).contains("SPLIT_CWD_READY")
            });
            // Cached metadata intentionally remains stale while the regular poll is throttled.
            assert_ne!(
                app.manager
                    .active()
                    .unwrap()
                    .active_pane()
                    .unwrap()
                    .active_tab()
                    .unwrap()
                    .directory,
                sub.canonicalize().unwrap()
            );
            app.last_directory_refresh = Some(Instant::now());
            if hover {
                app.focus_pane(other.unwrap());
                // An action in an unfocused parent's header must inherit that parent,
                // not whichever terminal currently owns keyboard focus.
                app.command(
                    kiterm_ui::Command::PaneAction(
                        parent,
                        if down {
                            Action::SplitDown
                        } else {
                            Action::SplitRight
                        },
                    ),
                    &ctx,
                );
                app.reconcile(&ctx);
            } else {
                press(
                    &mut app,
                    &ctx,
                    if down {
                        Action::SplitDown
                    } else {
                        Action::SplitRight
                    },
                );
            }
            let child = app.active_terminal().unwrap();
            assert_ne!(child, original);
            assert_eq!(app.sessions.len(), 2 + usize::from(hover));
            assert_ne!(app.sessions[&child].process_id(), pid);
            app.sessions
                .get_mut(&child)
                .unwrap()
                .write(b"printf 'CHILD_CWD_%s\\n' READY; pwd\r")
                .unwrap();
            until(&mut app, |app| {
                text(&app.sessions[&child])
                    .contains(&sub.canonicalize().unwrap().display().to_string())
            });
            assert_eq!(
                kiterm_platform::process_directory(app.sessions[&child].process_id().unwrap())
                    .unwrap(),
                sub.canonicalize().unwrap()
            );
            assert_eq!(app.sessions[&original].process_id(), pid);
            assert_eq!(app.manager.active().unwrap().directory, dir);
            drop(app);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

#[test]
fn application_icon_assets_decode_with_alpha_for_native_viewports() {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon/window.png"))
        .unwrap();
    assert_eq!((icon.width, icon.height), (256, 256));
    assert_eq!(icon.rgba.len(), 256 * 256 * 4);
    assert!(icon.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    assert!(icon
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .any(|p| p[0] > 230 && p[1] > 230 && p[2] > 230 && p[3] == 255));
    let data = include_bytes!("../../../assets/icon/kiterm.icns");
    assert_eq!(&data[..4], b"icns");
    assert_eq!(
        u32::from_be_bytes(data[4..8].try_into().unwrap()) as usize,
        data.len()
    );
}

#[test]
fn ai_usage_shortcut_is_non_modal_and_preserves_independent_sessions() {
    let (mut app, ctx, dir) = fixture();
    app.action(Action::SplitRight, &ctx);
    let first = app.active_terminal().unwrap();
    let pids: HashMap<_, _> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let height = app.content_bounds.height;
    assert!(!app.ai_panel_visible);
    assert!(app.ai_monitor.is_none());
    press(&mut app, &ctx, Action::ToggleAiUsage);
    assert!(app.ai_panel_visible);
    assert!(!app.blocked());
    assert!(app.content_bounds.height < height);
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    assert!(painted_text(&out).iter().any(|(s, _)| s == "AI usage"));
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("printf 'AI_PANEL_%s\\n' ALIVE".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&first]).contains("AI_PANEL_ALIVE")
    });
    app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    app.action(Action::SelectWorkspace(1), &ctx);
    for (id, pid) in &pids {
        assert_eq!(app.sessions[id].process_id(), *pid);
    }
    press(&mut app, &ctx, Action::ToggleAiUsage);
    assert!(!app.ai_panel_visible);
    assert_eq!(app.content_bounds.height, height);
    assert!(
        app.ai_monitor.is_none(),
        "Headless rendering must not read real user histories"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "Explicit read-only user history scan plus headless dashboard layout with real metrics"]
fn live_ai_dashboard_renders_collected_usage() {
    let monitor = kiterm_platform::ai_usage::Monitor::start().unwrap();
    monitor.refresh();
    let deadline = Instant::now() + Duration::from_secs(90);
    let snapshot = loop {
        let snapshot = monitor.snapshot();
        if snapshot.collected_at.is_some() {
            break snapshot;
        }
        assert!(Instant::now() < deadline, "Local AI scan did not finish");
        thread::sleep(Duration::from_millis(50));
    };
    let (mut app, ctx, dir) = fixture();
    app.ai_snapshot = snapshot;
    app.ai_panel_visible = true;
    let start = Instant::now();
    for _ in 0..3 {
        frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    }
    eprintln!(
        "Three populated headless dashboard frames: {:?}",
        start.elapsed()
    );
    assert!(app.content_bounds.height > 0.0);
    assert_eq!(
        app.ai_snapshot.providers.len(),
        kiterm_platform::ai_usage::Provider::ALL.len()
    );
    drop(app);
    drop(monitor);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn git_panel_shortcut_detects_active_path_and_preserves_independent_sessions() {
    let (mut app, ctx, dir) = fixture();
    app.action(Action::SplitRight, &ctx);
    let first = app.active_terminal().unwrap();
    let pids: HashMap<_, _> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    let height = app.content_bounds.height;
    assert!(!app.git_panel_visible);
    assert!(app.git_monitor.is_none());
    press(&mut app, &ctx, Action::ToggleGitPanel);
    assert!(app.git_panel_visible);
    assert!(!app.blocked());
    assert!(app.content_bounds.height < height);
    let out = frame(&mut app, &ctx, Vec::new(), Modifiers::NONE);
    assert!(painted_text(&out).iter().any(|(s, _)| s == "Git activity"));
    assert_eq!(
        app.active_directory().canonicalize().unwrap(),
        dir.canonicalize().unwrap()
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("printf 'GIT_PANEL_%s\\n' ALIVE".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&first]).contains("GIT_PANEL_ALIVE")
    });
    for (id, pid) in &pids {
        assert_eq!(app.sessions[id].process_id(), *pid);
    }
    press(&mut app, &ctx, Action::ToggleGitPanel);
    assert!(!app.git_panel_visible);
    assert_eq!(app.content_bounds.height, height);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sidebar_drag_reorders_and_persists_without_switching_or_restarting_workspaces() {
    fn drag(app: &mut App, ctx: &egui::Context, from: egui::Pos2, to: egui::Pos2) {
        frame(app, ctx, vec![Event::PointerMoved(from)], Modifiers::NONE);
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos: from,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
        frame(
            app,
            ctx,
            vec![Event::PointerMoved(from + egui::vec2(12.0, 0.0))],
            Modifiers::NONE,
        );
        frame(app, ctx, vec![Event::PointerMoved(to)], Modifiers::NONE);
        frame(
            app,
            ctx,
            vec![Event::PointerButton {
                pos: to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
        frame(app, ctx, vec![], Modifiers::NONE);
    }
    let (mut app, ctx, dir) = fixture();
    let a = app.manager.active_workspace.unwrap();
    let b = app.manager.create("B".into(), dir.clone());
    let c = app.manager.create("C".into(), dir.clone());
    app.manager.select(b);
    app.reconcile(&ctx);
    let pids: HashMap<_, _> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let labels = painted_text(&output);
    let a_rect = labels.iter().find(|(name, _)| name == "A").unwrap().1;
    let b_rect = labels.iter().find(|(name, _)| name == "B").unwrap().1;
    let c_rect = labels.iter().find(|(name, _)| name == "C").unwrap().1;
    assert!(
        b_rect.center().y - a_rect.center().y <= 28.0,
        "Sidebar rows must be compact"
    );
    let galley = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(text) if text.galley.job.text == "A" => Some(&text.galley),
            _ => None,
        })
        .unwrap();
    assert_eq!(galley.job.sections[0].format.font_id.size, 12.0);
    assert_eq!(
        galley.job.sections[0].format.font_id.family,
        egui::FontFamily::Name("sidebar-bold".into())
    );
    drag(
        &mut app,
        &ctx,
        a_rect.center(),
        c_rect.center() + egui::vec2(0.0, 6.0),
    );
    assert_eq!(
        app.manager
            .workspaces
            .iter()
            .map(|w| w.id)
            .collect::<Vec<_>>(),
        vec![b, c, a]
    );
    assert_eq!(app.manager.active_workspace, Some(b));
    let restored = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    assert_eq!(
        restored
            .manager
            .workspaces
            .iter()
            .map(|w| w.id)
            .collect::<Vec<_>>(),
        vec![b, c, a]
    );
    assert_eq!(restored.manager.active_workspace, Some(b));
    for (id, pid) in &pids {
        assert_eq!(app.sessions[id].process_id(), *pid);
    }
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let labels = painted_text(&output);
    let a_pos = labels
        .iter()
        .find(|(name, _)| name == "A")
        .unwrap()
        .1
        .center();
    let b_pos = labels
        .iter()
        .find(|(name, _)| name == "B")
        .unwrap()
        .1
        .center()
        - egui::vec2(0.0, 6.0);
    drag(&mut app, &ctx, a_pos, b_pos);
    assert_eq!(
        app.manager
            .workspaces
            .iter()
            .map(|w| w.id)
            .collect::<Vec<_>>(),
        vec![a, b, c]
    );
    assert_eq!(app.manager.active_workspace, Some(b));
    drag(&mut app, &ctx, b_pos, egui::pos2(900.0, 500.0));
    assert_eq!(
        app.manager
            .workspaces
            .iter()
            .map(|w| w.id)
            .collect::<Vec<_>>(),
        vec![a, b, c]
    );
    for (id, pid) in &pids {
        assert_eq!(app.sessions[id].process_id(), *pid);
    }
    press(&mut app, &ctx, Action::SelectWorkspace(1));
    assert_eq!(app.manager.active_workspace, Some(a));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sidebar_tooltip_tracks_custom_toml_reload_and_does_not_restore_removed_shortcuts() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    ctx.style_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.tooltip_grace_time = 0.0;
    });
    let mut config = app.preferences.clone();
    config
        .keybindings
        .iter_mut()
        .find(|b| b.action == Action::ToggleSidebar)
        .unwrap()
        .shortcut = "Option+Cmd+b".into();
    config.save(&app.config_path).unwrap();
    app.reload_configuration(&ctx).unwrap();
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let icon = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(rect)
                if rect.rect.size() == egui::vec2(12.0, 10.0)
                    && rect.rect.right() < app.preferences.sidebar_width =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    let mut output = egui::FullOutput::default();
    for _ in 0..6 {
        output = frame(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(icon.center())],
            Modifiers::NONE,
        );
    }
    assert!(painted_text(&output)
        .iter()
        .any(|(s, _)| s == "Toggle sidebar · Option+Cmd+b"));
    assert!(!painted_text(&output).iter().any(|(s, _)| s.contains("⌘B")));
    config
        .keybindings
        .retain(|b| b.action != Action::ToggleSidebar);
    config.save(&app.config_path).unwrap();
    app.reload_configuration(&ctx).unwrap();
    for _ in 0..6 {
        output = frame(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(icon.center())],
            Modifiers::NONE,
        );
    }
    let labels = painted_text(&output);
    assert!(labels.iter().any(|(s, _)| s == "Toggle sidebar"));
    assert!(!labels.iter().any(|(s, _)| s.contains("Option+Cmd+b")));
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn holding_workspace_modifiers_shows_hints_without_switching_or_restarting_sessions() {
    let (mut app, ctx, dir) = fixture();
    let a = app.manager.active_workspace.unwrap();
    let b = app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    let pids: HashMap<_, _> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    let sidebar_width = app.preferences.sidebar_width;
    let sidebar_labels = |output: &egui::FullOutput| {
        painted_text(output)
            .into_iter()
            .filter(|(_, rect)| {
                rect.right() <= sidebar_width && rect.bottom() < 800.0 - kiterm_ui::FOOTER_HEIGHT
            })
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    let primary = held(&app, Action::SelectWorkspace(1));
    let output = frame(&mut app, &ctx, vec![], primary);
    let labels = sidebar_labels(&output);
    assert!(labels.iter().any(|text| text == "1"));
    assert!(labels.iter().any(|text| text == "2"));
    assert_eq!(app.manager.active_workspace, Some(b));
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!sidebar_labels(&output)
        .iter()
        .any(|text| text == "1" || text == "2"));
    let stale = held(&app, Action::SelectWorkspace(1));
    let mut config = app.preferences.clone();
    for binding in &mut config.keybindings {
        if let Action::SelectWorkspace(n) = binding.action {
            binding.shortcut = format!("Option+{n}");
        }
    }
    app.accept_configuration(config, &ctx).unwrap();
    let output = frame(&mut app, &ctx, vec![], stale);
    assert!(!sidebar_labels(&output)
        .iter()
        .any(|text| text == "1" || text == "2"));
    let output = frame(&mut app, &ctx, vec![], Modifiers::ALT);
    assert!(sidebar_labels(&output).iter().any(|text| text == "1"));
    assert_eq!(app.manager.active_workspace, Some(b));
    key(&mut app, &ctx, Key::Num1, Modifiers::ALT);
    assert_eq!(app.manager.active_workspace, Some(a));
    for (id, pid) in pids {
        assert_eq!(app.sessions[&id].process_id(), pid);
    }
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn collapsed_sidebar_selects_workspaces_preserves_sessions_and_shows_custom_number_hints() {
    let (mut app, ctx, dir) = fixture();
    let original_width = app.content_bounds.x;
    let a = app.manager.active_workspace.unwrap();
    app.manager.create("B".into(), dir.clone());
    app.reconcile(&ctx);
    let pids: HashMap<_, _> = app
        .sessions
        .iter()
        .map(|(id, s)| (*id, s.process_id()))
        .collect();
    app.preferences.sidebar_visible = false;
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.content_bounds.x, 44.0);
    let icons: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Rect(rect)
                if rect.rect.left() < 44.0 && rect.rect.size() == egui::vec2(12.0, 9.0) =>
            {
                Some(rect.rect)
            }
            _ => None,
        })
        .collect();
    assert_eq!(icons.len(), 2);
    click(&mut app, &ctx, icons[0].center());
    assert_eq!(app.manager.active_workspace, Some(a));
    assert!(!app.preferences.sidebar_visible);
    let labels = |output: &egui::FullOutput| {
        painted_text(output)
            .into_iter()
            .filter(|(_, rect)| {
                rect.right() <= 44.0 && rect.bottom() < 800.0 - kiterm_ui::FOOTER_HEIGHT
            })
            .map(|(text, _)| text)
            .collect::<Vec<_>>()
    };
    let primary = held(&app, Action::SelectWorkspace(1));
    let output = frame(&mut app, &ctx, vec![], primary);
    assert!(labels(&output).iter().any(|s| s == "1"));
    assert!(labels(&output).iter().any(|s| s == "2"));
    let stale = held(&app, Action::SelectWorkspace(1));
    let mut config = app.preferences.clone();
    for binding in &mut config.keybindings {
        if let Action::SelectWorkspace(n) = binding.action {
            binding.shortcut = format!("Option+{n}");
        }
    }
    app.accept_configuration(config, &ctx).unwrap();
    let output = frame(&mut app, &ctx, vec![], stale);
    assert!(!labels(&output).iter().any(|s| s == "1" || s == "2"));
    let output = frame(&mut app, &ctx, vec![], Modifiers::ALT);
    assert!(labels(&output).iter().any(|s| s == "1"));
    assert!(labels(&output).iter().any(|s| s == "2"));
    let toggle = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Rect(rect)
                if rect.rect.left() < 44.0 && rect.rect.size() == egui::vec2(12.0, 10.0) =>
            {
                Some(rect.rect.center())
            }
            _ => None,
        })
        .unwrap();
    click(&mut app, &ctx, toggle);
    assert!(app.preferences.sidebar_visible);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.content_bounds.x, original_width);
    assert_eq!(app.manager.active_workspace, Some(a));
    for (id, pid) in pids {
        assert_eq!(app.sessions[&id].process_id(), pid);
    }
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn collapsed_sidebar_paints_to_the_terminal_boundary_without_a_clipped_gap() {
    let (mut app, ctx, dir) = fixture();
    app.preferences.sidebar_visible = false;
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let boundary = app.content_bounds.x;
    assert_eq!(boundary, 44.0);
    let background = ui_color(app.appearance.sidebar);
    let fills: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.fill == background
                    && rect.rect.left() == 0.0
                    && rect.rect.height() > 100.0 =>
            {
                Some(rect.rect.intersect(clipped.clip_rect))
            }
            _ => None,
        })
        .collect();
    assert_eq!(fills.len(), 1);
    assert_eq!(
        fills[0].right(),
        boundary,
        "The rail fill must reach the content edge after clipping"
    );
    let visible_separators: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.stroke.width > 0.0
                    && (rect.rect.left() + rect.stroke.width / 2.0 - boundary).abs() < 2.0
                    && rect.rect.height() > 3.0 =>
            {
                Some((
                    rect.rect.left() + rect.stroke.width / 2.0,
                    rect.stroke.width,
                    clipped.clip_rect,
                ))
            }
            egui::Shape::LineSegment { points, stroke }
                if stroke.width > 0.0
                    && (points[0].x - points[1].x).abs() < 0.1
                    && (points[0].x - boundary).abs() < 2.0
                    && (points[0].y - points[1].y).abs() > 3.0 =>
            {
                Some((points[0].x, stroke.width, clipped.clip_rect))
            }
            _ => None,
        })
        .collect();
    assert_eq!(visible_separators.len(), 1);
    let (x, width, clip) = visible_separators[0];
    assert_eq!(width, 1.0);
    assert_eq!(x + width / 2.0, boundary);
    assert!(
        clip.right() >= boundary,
        "The separator must actually be visible, not outside the clip"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pane_find_searches_scrollback_and_does_not_send_query_or_enter_to_the_shell() {
    let (mut app, ctx, dir) = fixture();
    app.action(Action::SplitRight, &ctx);
    let id = app.active_terminal().unwrap();
    let pid = app.sessions[&id].process_id();
    app.sessions.get_mut(&id).unwrap().write(b"stty -echo; printf '\\nFIND_NEEDLE\\nFIND_NEEDLE\\nSEARCH_READY\\n'; read value; printf 'CAPTURED:%s\\n' \"$value\"\r").unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&id]).contains("SEARCH_READY")
    });
    press(&mut app, &ctx, Action::Find);
    assert!(app.searches.contains_key(&id));
    let rect = app.searches[&id].rect.unwrap();
    let pane = app
        .geometry()
        .panes
        .iter()
        .find(|(pane, _)| Some(*pane) == app.active_pane())
        .unwrap()
        .1;
    assert!(rect.left() >= pane.x);
    assert!(
        rect.right() <= pane.x + pane.width,
        "search {rect:?}, pane {pane:?}"
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("FIND_NEEDLE".into())],
        Modifiers::NONE,
    );
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.searches[&id].query, "FIND_NEEDLE");
    assert_eq!(
        app.sessions[&id].selected_text().unwrap(),
        Some("FIND_NEEDLE".into())
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(
        app.sessions[&id].selected_text().unwrap(),
        Some("FIND_NEEDLE".into())
    );
    assert!(app.searches.contains_key(&id));
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(!app.searches.contains_key(&id));
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("actual-shell-value".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&id]).contains("CAPTURED:actual-shell-value")
    });
    assert_eq!(app.sessions[&id].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(unix)]
fn ssh_header_tracks_foreground_destination_and_restores_local_path() {
    let Some(ssh) = ["/usr/bin/ssh", "/bin/ssh"]
        .into_iter()
        .find(|p| std::path::Path::new(p).is_file())
    else {
        eprintln!("SSH executable unavailable; native foreground check skipped");
        return;
    };
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    let pid = app.sessions[&id].process_id();
    // Real SSH argv/process-group test without a network connection or credentials.
    let command = format!(
        "{ssh} -F /dev/null -o 'ProxyCommand=/bin/sleep 3' -o BatchMode=yes root@192.0.2.1\r"
    );
    app.sessions
        .get_mut(&id)
        .unwrap()
        .write(command.as_bytes())
        .unwrap();
    until(&mut app, |app| {
        app.sessions[&id].remote_destination().as_deref() == Some("root@192.0.2.1")
    });
    app.refresh_directories(&ctx, true);
    let tab = app
        .manager
        .active()
        .unwrap()
        .active_pane()
        .unwrap()
        .active_tab()
        .unwrap();
    assert_eq!(tab.remote.as_deref(), Some("root@192.0.2.1"));
    assert_eq!(
        tab.directory.canonicalize().unwrap(),
        dir.canonicalize().unwrap()
    );
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(painted_text(&output)
        .iter()
        .any(|(s, _)| s == "root@192.0.2.1"));
    let restored = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    assert!(restored
        .manager
        .active()
        .unwrap()
        .active_pane()
        .unwrap()
        .active_tab()
        .unwrap()
        .remote
        .is_none());
    until(&mut app, |app| {
        app.sessions[&id].remote_destination().is_none()
    });
    app.refresh_directories(&ctx, true);
    assert!(app
        .manager
        .active()
        .unwrap()
        .active_pane()
        .unwrap()
        .active_tab()
        .unwrap()
        .remote
        .is_none());
    assert_eq!(app.sessions[&id].process_id(), pid);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn find_is_terminal_local_and_does_not_capture_input_after_switching_panes() {
    let (mut app, ctx, dir) = fixture();
    let first = app.active_terminal().unwrap();
    app.action(Action::SplitRight, &ctx);
    let second = app.active_terminal().unwrap();
    press(&mut app, &ctx, Action::Find);
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("only-second".into())],
        Modifiers::NONE,
    );
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.searches[&second].query, "only-second");
    assert!(!app.searches.contains_key(&first));

    app.action(Action::FocusLeft, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.active_terminal(), Some(first));
    assert!(!app.searches[&second].editing);
    assert!(!app.searches[&second].focus);
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("echo FIRST_PANE_ALIVE".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&first]).contains("FIRST_PANE_ALIVE")
    });

    app.action(Action::FocusRight, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.active_terminal(), Some(second));
    assert_eq!(app.searches[&second].query, "only-second");
    let mut input = vec![Event::Text("normal terminal text".into())];
    app.capture_events(&mut input);
    assert!(input.is_empty());
    assert_eq!(
        app.terminal_events,
        vec![Event::Text("normal terminal text".into())]
    );
    press(&mut app, &ctx, Action::Find);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(app.searches[&second].editing || app.searches[&second].focus);
    app.action(Action::NewTab, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!app.searches.contains_key(&app.active_terminal().unwrap()));
    assert_eq!(app.searches[&second].query, "only-second");
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn find_controls_have_small_centered_aligned_vector_icons() {
    let (mut app, ctx, dir) = fixture();
    press(&mut app, &ctx, Action::Find);
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let id = app.active_terminal().unwrap();
    let bounds = app.searches[&id].rect.unwrap();
    let mut arrows = Vec::new();
    let mut cross = Vec::new();
    for shape in &output.shapes {
        match &shape.shape {
            egui::Shape::Path(path) if path.points.len() == 3 => {
                let rect = egui::Rect::from_points(&path.points);
                if bounds.contains_rect(rect) && rect.size() == egui::vec2(6.0, 3.0) {
                    arrows.push(rect.center());
                }
            }
            egui::Shape::LineSegment { points, .. } => {
                let rect = egui::Rect::from_points(points);
                if bounds.contains_rect(rect) && rect.size() == egui::vec2(5.0, 5.0) {
                    cross.push(rect.center());
                }
            }
            _ => {}
        }
    }
    assert_eq!(arrows.len(), 2);
    assert_eq!(cross.len(), 2);
    assert_eq!(cross[0], cross[1]);
    assert_eq!(arrows[0].y, arrows[1].y);
    assert_eq!(arrows[1].y, cross[0].y);
    assert_eq!(arrows[1].x - arrows[0].x, cross[0].x - arrows[1].x);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn terminal_double_click_selects_word_and_triple_click_selects_line() {
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&id)
        .unwrap()
        .write("stty -echo; printf '\\033[2J\\033[Halpha café omega\\n'\r".as_bytes())
        .unwrap();
    until(&mut app, |app| {
        let s = app.sessions[&id].snapshot().unwrap();
        s.cells
            .iter()
            .filter(|c| c.row == 0)
            .map(|c| c.text.as_str())
            .collect::<String>()
            .starts_with("alpha café omega")
    });
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let pos = painted_text(&output)
        .iter()
        .find(|(t, _)| t == "f")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, pos);
    click(&mut app, &ctx, pos);
    assert_eq!(
        app.sessions[&id].selected_text().unwrap().as_deref(),
        Some("café")
    );
    click(&mut app, &ctx, pos);
    assert_eq!(
        app.sessions[&id]
            .selected_text()
            .unwrap()
            .unwrap()
            .trim_end(),
        "alpha café omega"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn terminal_command_click_requests_browser_only_for_web_links() {
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&id)
        .unwrap()
        .write(b"stty -echo; printf '\\033[2J\\033[Hhttps://example.org/help\\n'\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&id]).starts_with("https://example.org/help")
    });
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let pos = painted_text(&output)
        .iter()
        .find(|(t, _)| t == "h")
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, pos);
    let normal = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!normal
        .platform_output
        .commands
        .iter()
        .any(|c| matches!(c, egui::OutputCommand::OpenUrl(_))));
    frame(&mut app, &ctx, vec![Event::PointerMoved(pos)], cmd());
    let mut urls = Vec::new();
    for pressed in [true, false] {
        let output = frame(
            &mut app,
            &ctx,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: cmd(),
            }],
            cmd(),
        );
        for command in output.platform_output.commands {
            if let egui::OutputCommand::OpenUrl(url) = command {
                urls.push(url.url);
            }
        }
    }
    assert_eq!(urls, ["https://example.org/help"]);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dropped_paths_go_to_the_target_pane_as_quoted_arguments_without_enter() {
    let (mut app, ctx, dir) = fixture();
    let target = app.active_terminal().unwrap();
    app.sessions.get_mut(&target).unwrap().write(b"stty -echo; printf '\\033[2J\\033[HDROP_READY\\n'; IFS= read -r line; eval \"set -- $line\"; printf 'ARG:%s\\n' \"$@\"\r").unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&target]).starts_with("DROP_READY")
    });
    app.action(Action::SplitRight, &ctx);
    let other = app.active_terminal().unwrap();
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let rect = app.geometry().panes[0].1;
    let pos = egui::pos2(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let paths = ["/tmp/a b.txt", "/tmp/quo'te;$().txt", "/tmp/café.txt"];
    let mut raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        events: vec![Event::PointerMoved(pos)],
        dropped_files: paths
            .iter()
            .map(|p| egui::DroppedFile {
                path: Some(PathBuf::from(p)),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    app.capture_events(&mut raw.events);
    let _ = ctx.run(raw, |ctx| app.draw(ctx));
    assert_eq!(app.active_terminal(), Some(target));
    assert!(!text(&app.sessions[&target]).contains("ARG:"));
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        paths
            .iter()
            .all(|p| text(&app.sessions[&target]).contains(&format!("ARG:{p}")))
    });
    assert!(!text(&app.sessions[&other]).contains("ARG:"));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn native_composition_accents_option_and_altgr_text_reach_the_pty_once() {
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    app.sessions.get_mut(&id).unwrap().write(b"stty -echo; printf '\\033[2J\\033[HINPUT_READY\\n'; IFS= read -r value; printf 'VALUE:%s\\n' \"$value\"\r").unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&id]).starts_with("INPUT_READY")
    });
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(
        output.platform_output.ime.is_some(),
        "The native backend must enable IME for terminal input"
    );
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(egui::ImeEvent::Preedit("´".into())),
        ],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(!text(&app.sessions[&id]).contains("VALUE:"));
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Ime(egui::ImeEvent::Commit("é".into())),
            Event::Ime(egui::ImeEvent::Disabled),
            Event::Text(" ñ ".into()),
        ],
        Modifiers::NONE,
    );
    let altgr = Modifiers {
        ctrl: true,
        alt: true,
        ..Modifiers::NONE
    };
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Key {
                key: Key::Q,
                physical_key: Some(Key::Q),
                pressed: true,
                repeat: false,
                modifiers: altgr,
            },
            Event::Text("@".into()),
        ],
        altgr,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("ä".into())],
        Modifiers::ALT,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Text(" e\u{301}".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&id]).contains("VALUE:é ñ @ä e\u{301}")
    });
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pending_composition_does_not_block_or_leak_into_another_pane() {
    let (mut app, ctx, dir) = fixture();
    let first = app.active_terminal().unwrap();
    app.sessions.get_mut(&first).unwrap().write(b"stty -echo; printf '\\033[2J\\033[HCOMPOSE_READY\\n'; IFS= read -r value; printf 'GOT:%s\\n' \"$value\"\r").unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&first]).starts_with("COMPOSE_READY")
    });
    app.action(Action::SplitRight, &ctx);
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Ime(egui::ImeEvent::Enabled),
            Event::Ime(egui::ImeEvent::Preedit("´".into())),
        ],
        Modifiers::NONE,
    );
    app.action(Action::FocusLeft, &ctx);
    frame(
        &mut app,
        &ctx,
        vec![Event::Text("correct".into())],
        Modifiers::NONE,
    );
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    until(&mut app, |app| {
        text(&app.sessions[&first]).contains("GOT:correct")
    });
    frame(
        &mut app,
        &ctx,
        vec![Event::Ime(egui::ImeEvent::Commit("STALE".into()))],
        Modifiers::NONE,
    );
    assert!(!text(&app.sessions[&first]).contains("STALE"));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unchanged_frames_reuse_visible_grids_and_hidden_tabs_release_only_their_cache() {
    let (mut app, ctx, dir) = fixture();
    let first = app.active_terminal().unwrap();
    // Handshake before deterministic no-output frame assertions.
    app.sessions
        .get_mut(&first)
        .unwrap()
        .write(b"stty -echo; printf '\\033[2J\\033[HCACHE_READY'; exec /bin/sleep 30\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&first]).starts_with("CACHE_READY")
    });
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let original = app.sessions[&first].snapshot().unwrap();
    for _ in 0..100 {
        frame(&mut app, &ctx, vec![], Modifiers::NONE);
        assert!(Arc::ptr_eq(
            &original,
            &app.sessions[&first].snapshot().unwrap()
        ));
    }
    let weak = Arc::downgrade(&original);
    drop(original);
    app.action(Action::NewTab, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!app.sessions[&first].is_visible());
    assert!(weak.upgrade().is_none());
    assert!(app.sessions[&app.active_terminal().unwrap()].is_visible());
    app.action(Action::PreviousTab, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(app.sessions[&first].is_visible());
    assert!(text(&app.sessions[&first]).starts_with("CACHE_READY"));
    app.action(Action::SplitRight, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    let second = app.active_terminal().unwrap();
    assert!(app.sessions[&first].is_visible() && app.sessions[&second].is_visible());
    app.action(Action::ToggleSplitZoom, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!app.sessions[&first].is_visible() && app.sessions[&second].is_visible());
    app.action(Action::ToggleSplitZoom, &ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(app.sessions[&first].is_visible());
    let cached = app.sessions[&first].snapshot().unwrap();
    let weak = Arc::downgrade(&cached);
    drop(cached);
    let mut raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1200.0, 800.0),
        )),
        ..Default::default()
    };
    raw.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .minimized = Some(true);
    app.capture_events(&mut raw.events);
    let _ = ctx.run(raw, |ctx| app.draw(ctx));
    assert!(!app.sessions[&first].is_visible() && !app.sessions[&second].is_visible());
    assert!(weak.upgrade().is_none());
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(app.sessions[&first].is_visible());
    assert!(text(&app.sessions[&first]).starts_with("CACHE_READY"));
    app.manager.create("Other".into(), dir.clone());
    app.reconcile(&ctx);
    frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(!app.sessions[&first].is_visible() && !app.sessions[&second].is_visible());
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn terminal_scrollbar_is_transient_draggable_and_configurable_without_resizing() {
    fn timed(
        app: &mut App,
        ctx: &egui::Context,
        time: f64,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1200.0, 800.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        app.capture_events(&mut raw.events);
        ctx.run(raw, |ctx| app.draw(ctx))
    }
    fn bars(output: &egui::FullOutput) -> Vec<Rect> {
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(rect)
                    if rect.rect.width() == 3.0 && rect.rect.height() >= 18.0 =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .collect()
    }
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    let pid = app.sessions[&id].process_id();
    app.sessions.get_mut(&id).unwrap().write(b"stty -echo; printf '\\033[2J\\033[H'; i=0; while [ \"$i\" -lt 100 ]; do printf 'ROW_%s\\n' \"$i\"; i=$((i+1)); done; printf 'SCROLL_READY'; exec /bin/sleep 60\r").unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&id]).contains("SCROLL_READY")
    });
    let initial = timed(&mut app, &ctx, 1.0, vec![]);
    assert!(bars(&initial).is_empty());
    let grid = app.sessions[&id].snapshot().unwrap();
    assert!(grid.scroll.history > 0);
    let dimensions = (grid.cols, grid.rows);
    app.sessions.get_mut(&id).unwrap().scroll(5).unwrap();
    let visible = timed(&mut app, &ctx, 1.1, vec![]);
    let bar = bars(&visible)[0];
    let pane = app.geometry().panes[0].1;
    assert!(bar.right() <= pane.x + pane.width && bar.left() > pane.x + pane.width - 10.0);
    assert_eq!(
        (
            app.sessions[&id].snapshot().unwrap().cols,
            app.sessions[&id].snapshot().unwrap().rows
        ),
        dimensions
    );
    let start = bar.center();
    timed(&mut app, &ctx, 1.2, vec![Event::PointerMoved(start)]);
    timed(
        &mut app,
        &ctx,
        1.21,
        vec![Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    let target = egui::pos2(
        start.x,
        pane.y + app.preferences.header_height() + bar.height() / 2.0 + 4.0,
    );
    timed(&mut app, &ctx, 1.3, vec![Event::PointerMoved(target)]);
    timed(
        &mut app,
        &ctx,
        1.31,
        vec![Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    let scroll = app.sessions[&id].scroll_state().unwrap();
    assert_eq!(
        scroll.offset, scroll.history,
        "Dragging the thumb to the top must scroll the real grid"
    );
    assert!(app.sessions[&id].selected_text().unwrap().is_none());
    let away = egui::pos2(pane.x + pane.width / 2.0, pane.y + pane.height / 2.0);
    timed(&mut app, &ctx, 1.4, vec![Event::PointerMoved(away)]);
    let hidden = timed(&mut app, &ctx, 3.0, vec![]);
    assert!(bars(&hidden).is_empty());
    assert!(
        timed(&mut app, &ctx, 3.1, vec![]).viewport_output[&egui::ViewportId::ROOT].repaint_delay
            >= Duration::from_millis(100)
    );
    let wheel = timed(
        &mut app,
        &ctx,
        3.2,
        vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -100.0),
            modifiers: Modifiers::NONE,
        }],
    );
    assert!(!bars(&wheel).is_empty());

    app.action(Action::OpenSettings, &ctx);
    click_label(&mut app, &ctx, "Interface");
    click_label(&mut app, &ctx, "Show terminal scrollbar while scrolling");
    assert!(
        app.preferences.scrollbar_visible,
        "Setting must remain staged until Save"
    );
    assert!(!app.settings.as_ref().unwrap().draft.scrollbar_visible);
    click_label(&mut app, &ctx, "Save and apply");
    assert!(!app.preferences.scrollbar_visible);
    assert!(
        !kiterm_config::Config::parse(
            &std::fs::read_to_string(&app.config_path).unwrap(),
            &Config::default()
        )
        .unwrap()
        .scrollbar_visible
    );
    assert!(
        !kiterm_persistence::load(&app.state_path)
            .unwrap()
            .unwrap()
            .preferences
            .scrollbar_visible
    );
    app.sessions.get_mut(&id).unwrap().scroll_to(0).unwrap();
    let disabled = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert!(bars(&disabled).is_empty());
    assert_eq!(app.sessions[&id].process_id(), pid);
    assert_eq!(
        (
            app.sessions[&id].snapshot().unwrap().cols,
            app.sessions[&id].snapshot().unwrap().rows
        ),
        dimensions
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn expanded_sidebar_ai_and_git_icons_toggle_existing_panels_and_use_custom_hints() {
    let (mut app, ctx, dir) = fixture();
    let id = app.active_terminal().unwrap();
    let pid = app.sessions[&id].process_id();
    let mut config = app.preferences.clone();
    config.sidebar_visible = true;
    for (action, shortcut) in [
        (Action::ToggleAiUsage, "Option+Cmd+J"),
        (Action::ToggleGitPanel, "Option+Cmd+G"),
    ] {
        config
            .keybindings
            .iter_mut()
            .find(|binding| binding.action == action)
            .unwrap()
            .shortcut = shortcut.into();
    }
    app.accept_configuration(config, &ctx).unwrap();
    ctx.style_mut(|style| {
        style.interaction.tooltip_delay = 0.0;
        style.interaction.tooltip_grace_time = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
    });
    let output = frame(&mut app, &ctx, vec![], Modifiers::NONE);
    assert_eq!(app.content_bounds.x, app.preferences.sidebar_width);
    let (ai, stroke) = output
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Path(path)
                if path.points.len() == 9
                    && path.points.iter().all(|p| {
                        p.x < app.preferences.sidebar_width && p.y < app.preferences.header_height()
                    }) =>
            {
                Some((
                    egui::Rect::from_points(&path.points).center(),
                    path.stroke.clone(),
                ))
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(stroke.width, 1.0);
    assert_eq!(
        stroke.color,
        egui::epaint::ColorMode::Solid(ui_color(app.appearance.muted))
    );
    let git_nodes: Vec<_> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Circle(circle)
                if circle.radius == 1.6
                    && circle.center.x < app.preferences.sidebar_width
                    && circle.center.y < app.preferences.header_height() =>
            {
                assert_eq!(circle.stroke.width, 1.0);
                assert_eq!(circle.stroke.color, ui_color(app.appearance.muted));
                Some(circle.center)
            }
            _ => None,
        })
        .collect();
    assert_eq!(git_nodes.len(), 3);
    let git = egui::Rect::from_points(&git_nodes).center();
    assert!(ai.x > 56.0 && git.x > ai.x);
    assert!((ai.y - app.preferences.header_height() / 2.0).abs() < 1.0);
    assert!((git.y - app.preferences.header_height() / 2.0).abs() < 1.0);
    for (pos, expected) in [
        (ai, "AI usage · Option+Cmd+J"),
        (git, "Git activity · Option+Cmd+G"),
    ] {
        let mut output = egui::FullOutput::default();
        for _ in 0..6 {
            output = frame(
                &mut app,
                &ctx,
                vec![Event::PointerMoved(pos)],
                Modifiers::NONE,
            );
        }
        assert!(
            painted_text(&output).iter().any(|(s, _)| s == expected),
            "Expected {expected} at {pos:?}; labels: {:?}",
            painted_text(&output)
                .iter()
                .filter(|(s, _)| s.len() > 1)
                .collect::<Vec<_>>()
        );
    }
    click(&mut app, &ctx, ai);
    assert!(app.ai_panel_visible && !app.git_panel_visible);
    click(&mut app, &ctx, git);
    assert!(app.ai_panel_visible && app.git_panel_visible);
    click(&mut app, &ctx, ai);
    click(&mut app, &ctx, git);
    assert!(!app.ai_panel_visible && !app.git_panel_visible);
    assert_eq!(app.active_terminal(), Some(id));
    assert_eq!(app.sessions[&id].process_id(), pid);
    assert!(app.preferences.sidebar_visible);

    app.preferences.sidebar_visible = false;
    let collapsed = frame(
        &mut app,
        &ctx,
        vec![Event::PointerMoved(egui::pos2(600.0, 400.0))],
        Modifiers::NONE,
    );
    assert_eq!(app.content_bounds.x, 44.0);
    assert!(!collapsed.shapes.iter().any(|s|matches!(&s.shape,egui::Shape::Path(path)
        if path.points.len()==9 && path.points.iter().all(|p|p.x<app.preferences.sidebar_width && p.y<100.0))));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quit_confirmation_cancel_escape_and_enter_preserve_running_sessions() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    press(&mut app, &ctx, Action::Quit);
    assert!(app.pending_quit.is_some());
    assert!(!app.quit);
    press(&mut app, &ctx, Action::Quit);
    assert!(app.pending_quit.is_some());
    press(&mut app, &ctx, Action::NewTab);
    assert_eq!(app.sessions.len(), 1);
    let mut events = vec![Event::Text("SHOULD_NOT_REACH_SHELL".into())];
    app.capture_events(&mut events);
    assert!(app.terminal_events.is_empty());
    key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert!(!app.quit, "Cancel is the initial focused button");
    app.action(Action::Quit, &ctx);
    click_label(&mut app, &ctx, "Cancel");
    assert!(app.pending_quit.is_none());
    app.action(Action::OpenSettings, &ctx);
    app.settings.as_mut().unwrap().draft.font_size = 23.0;
    app.action(Action::Quit, &ctx);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.pending_quit.is_none());
    assert_eq!(app.settings.as_ref().unwrap().draft.font_size, 23.0);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.settings.is_none());
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"printf 'QUIT_CANCEL_%s\\n' ALIVE\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("QUIT_CANCEL_ALIVE")
    });
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn confirmed_quit_uses_existing_all_window_persistence_and_cleanup() {
    let (mut root, ctx, dir) = fixture();
    let mut manager = WorkspaceManager::default();
    manager.create("Other window".into(), dir.clone());
    let mut child = App::new(manager, root.preferences.clone(), dir.join("child.json")).unwrap();
    child.reconcile(&ctx);
    let terminal = child.active_terminal().unwrap();
    let pid = child.sessions[&terminal].process_id();
    root.windows
        .push((egui::ViewportId::from_hash_of("quit-child"), child));
    root.root_hidden = true;
    root.native_menu_action(kiterm_platform::SettingsMenuAction::Quit, &ctx);
    assert!(root.pending_quit.is_none());
    assert!(root.windows[0].1.pending_quit.is_some());
    assert!(!root.quit);
    assert_eq!(root.windows[0].1.sessions[&terminal].process_id(), pid);
    key(&mut root.windows[0].1, &ctx, Key::Escape, Modifiers::NONE);
    assert!(!root.windows[0].1.quit);
    root.root_hidden = false;
    root.action(Action::Quit, &ctx);
    click_label(&mut root, &ctx, "Quit Kiterm");
    assert!(root.quit);
    assert_eq!(root.sessions.len(), 1);
    assert_eq!(root.windows[0].1.sessions.len(), 1);
    eframe::App::on_exit(&mut root);
    assert!(root.sessions.is_empty());
    assert!(root.windows[0].1.sessions.is_empty());
    assert!(kiterm_persistence::load(&root.state_path)
        .unwrap()
        .is_some());
    assert!(kiterm_persistence::load(&dir.join("child.json"))
        .unwrap()
        .is_some());
    drop(root);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn settings_can_disable_quit_confirmation_and_persist_it() {
    let (mut app, ctx, dir) = fixture();
    assert!(app.preferences.confirm_quit);
    app.action(Action::OpenSettings, &ctx);
    click_label(&mut app, &ctx, "Behavior");
    click_label(&mut app, &ctx, "Confirm before quitting Kiterm");
    assert!(!app.settings.as_ref().unwrap().draft.confirm_quit);
    click_label(&mut app, &ctx, "Save and apply");
    assert!(!app.preferences.confirm_quit);
    assert!(app.preferences.confirm_workspace_close);
    let saved: Config =
        toml::from_str(&std::fs::read_to_string(&app.config_path).unwrap()).unwrap();
    assert!(!saved.confirm_quit);
    let state = kiterm_persistence::load(&app.state_path).unwrap().unwrap();
    assert!(!state.preferences.confirm_quit);
    press(&mut app, &ctx, Action::Quit);
    assert!(app.quit);
    assert!(app.pending_quit.is_none());
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quit_confirmation_uses_custom_dispatcher_binding() {
    let (mut app, ctx, dir) = fixture();
    let mut bindings = kiterm_keybindings::defaults();
    bindings.retain(|b| b.action != Action::Quit);
    bindings.push(kiterm_keybindings::Binding {
        shortcut: "Option+Cmd+Q".into(),
        action: Action::Quit,
    });
    app.dispatcher = Dispatcher::new(&bindings).unwrap();
    press(&mut app, &ctx, Action::Quit);
    assert!(app.pending_quit.is_none());
    key(&mut app, &ctx, Key::Q, Modifiers { alt: true, ..cmd() });
    assert!(app.pending_quit.is_some());
    assert!(!app.quit);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quit_stops_coalesced_terminal_input_after_the_shortcut() {
    let (mut app, ctx, dir) = fixture();
    let (quit_key, quit_modifiers) = shortcut(&app, Action::Quit);
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Key {
                key: quit_key,
                physical_key: Some(quit_key),
                pressed: true,
                repeat: false,
                modifiers: quit_modifiers,
            },
            Event::Text("touch SHOULD_NOT_EXIST\r".into()),
            Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
        Modifiers::NONE,
    );
    assert!(app.pending_quit.is_some());
    assert!(!app.quit);
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"printf 'AFTER_%s\\n' QUIT\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("AFTER_QUIT")
    });
    assert!(!dir.join("SHOULD_NOT_EXIST").exists());
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn egui_winit_clipboard_events_route_to_the_binding_or_back_to_the_shell() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(
            b"stty -echo; n=0; trap 'n=$((n+1)); printf \"KILLED_%s\\n\" \"$n\"' INT; printf 'SETUP_%s\\n' OK; while :; do sleep 0.1; done\r",
        )
        .unwrap();
    until(&mut app, |app| {
        app.sessions
            .get(&terminal)
            .is_some_and(|session| text(session).contains("SETUP_OK"))
    });
    let signals = |app: &App| {
        let output = text(&app.sessions[&terminal]);
        output
            .split("SETUP_OK")
            .last()
            .unwrap_or_default()
            .matches("KILLED_")
            .count()
    };
    let ctrl = egui::Modifiers {
        ctrl: true,
        command: true,
        ..egui::Modifiers::NONE
    };
    // egui-winit turns Ctrl+Shift+C into Event::Copy before the dispatcher ever
    // sees a key: it must run the bound Copy action and never write SIGINT.
    frame(
        &mut app,
        &ctx,
        vec![Event::Copy],
        egui::Modifiers {
            shift: true,
            ..ctrl
        },
    );
    for _ in 0..25 {
        thread::sleep(Duration::from_millis(20));
        frame(&mut app, &ctx, Vec::new(), egui::Modifiers::NONE);
    }
    assert_eq!(signals(&app), 0, "Copy shortcut sent SIGINT");
    assert!(app.error.is_none(), "{:?}", app.error);
    // The same event without Shift matches no binding: it is a real Ctrl+C and
    // the shell must receive the interrupt.
    frame(&mut app, &ctx, vec![Event::Copy], ctrl);
    until(&mut app, |app| signals(app) == 1);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn right_click_on_a_terminal_opens_the_pane_context_menu() {
    let (mut app, ctx, dir) = fixture();
    let pos = ui_rect(app.geometry().panes[0].1).center();
    let right_click = |app: &mut App, ctx: &egui::Context| {
        for pressed in [true, false] {
            frame(
                app,
                ctx,
                vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
        }
    };
    assert!(!egui::Popup::is_any_open(&ctx), "stale popup at start");
    right_click(&mut app, &ctx);
    assert!(
        egui::Popup::is_any_open(&ctx),
        "right-click did not open the pane context menu"
    );
    // A plain left click outside the menu closes it again.
    let outside = pos - egui::vec2(pos.x * 0.5, 40.0);
    for pressed in [true, false] {
        frame(
            &mut app,
            &ctx,
            vec![Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
    }
    assert!(
        !egui::Popup::is_any_open(&ctx),
        "menu survived a left click"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn plain_ctrl_c_copies_a_selection_and_reverts_to_sigint_once_it_is_gone() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(
            b"stty -echo; n=0; trap 'n=$((n+1)); printf \"KILLED_%s\\n\" \"$n\"' INT; printf 'SETUP_%s\\n' OK; while :; do sleep 0.1; done\r",
        )
        .unwrap();
    until(&mut app, |app| {
        app.sessions
            .get(&terminal)
            .is_some_and(|session| text(session).contains("SETUP_OK"))
    });
    let signals = |app: &App| {
        let output = text(&app.sessions[&terminal]);
        output
            .split("SETUP_OK")
            .last()
            .unwrap_or_default()
            .matches("KILLED_")
            .count()
    };
    let ctrl = egui::Modifiers {
        ctrl: true,
        command: true,
        ..egui::Modifiers::NONE
    };
    {
        let session = app.sessions.get_mut(&terminal).unwrap();
        session.selection_start(0, 0).unwrap();
        session.selection_update(2, 4).unwrap();
        assert!(session
            .selected_text()
            .unwrap()
            .is_some_and(|t| !t.is_empty()));
    }
    // While text is selected the typical Ctrl+C copies it instead of interrupting.
    frame(&mut app, &ctx, vec![Event::Copy], ctrl);
    for _ in 0..25 {
        thread::sleep(Duration::from_millis(20));
        frame(&mut app, &ctx, Vec::new(), egui::Modifiers::NONE);
    }
    assert_eq!(signals(&app), 0, "Ctrl+C with a selection sent SIGINT");
    // A plain left click ends the selection; then Ctrl+C interrupts again.
    let pos = ui_rect(app.geometry().panes[0].1).center();
    for pressed in [true, false] {
        frame(
            &mut app,
            &ctx,
            vec![Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
    }
    assert!(app.sessions[&terminal].selected_text().unwrap().is_none());
    frame(&mut app, &ctx, vec![Event::Copy], ctrl);
    until(&mut app, |app| signals(app) == 1);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn plain_ctrl_v_pastes_the_clipboard_text_into_the_shell() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; read v; printf 'GOT:%s\\n' \"$v\"\r")
        .unwrap();
    {
        let session = app.sessions.get_mut(&terminal).unwrap();
        session.selection_start(0, 0).unwrap();
        session.selection_update(0, 2).unwrap();
    }
    let ctrl = egui::Modifiers {
        ctrl: true,
        command: true,
        ..egui::Modifiers::NONE
    };
    frame(
        &mut app,
        &ctx,
        vec![Event::Paste("clip line\n".into())],
        ctrl,
    );
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("GOT:clip line")
    });
    assert!(
        app.sessions[&terminal].selected_text().unwrap().is_none(),
        "pasting kept a stale selection alive"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(not(target_os = "macos"))]
#[test]
fn altgr_presses_write_text_instead_of_firing_ctrl_alt_shortcuts() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; read v; printf 'GOT:%s\\n' \"$v\"\r")
        .unwrap();
    let altgr = egui::Modifiers {
        ctrl: true,
        alt: true,
        command: true,
        ..egui::Modifiers::NONE
    };
    // X11 reports AltGr as Ctrl+Alt. The layout produced text, so Ctrl+Alt+B
    // (the sidebar shortcut) must not fire and the control byte must not leak.
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Key {
                key: Key::B,
                physical_key: Some(Key::B),
                pressed: true,
                repeat: false,
                modifiers: altgr,
            },
            Event::Text("€".into()),
            Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        altgr,
    );
    assert!(app.preferences.sidebar_visible);
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("GOT:€")
    });
    // The identical chord without generated text is a deliberate shortcut.
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::B,
            physical_key: Some(Key::B),
            pressed: true,
            repeat: false,
            modifiers: altgr,
        }],
        altgr,
    );
    assert!(!app.preferences.sidebar_visible);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

fn wheel(unit: egui::MouseWheelUnit, dy: f32, modifiers: Modifiers) -> Vec<Event> {
    vec![Event::MouseWheel {
        unit,
        delta: egui::vec2(0.0, dy),
        modifiers,
    }]
}
/// Hover the focused pane so the wheel events belong to the terminal.
fn hover_terminal(app: &mut App, ctx: &egui::Context) {
    let pane = ui_rect(app.geometry().panes[0].1);
    frame(
        app,
        ctx,
        vec![Event::PointerMoved(pane.center())],
        Modifiers::NONE,
    );
}

#[test]
fn apps_with_mouse_tracking_receive_sgr_wheel_reports_instead_of_arrows() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; printf '\\033[?1000h\\033[?1006h\\033[?1049h'; cat -v\r")
        .unwrap();
    until(&mut app, |app| {
        app.sessions[&terminal].mode().is_ok_and(|mode| {
            mode.contains(Mode::MOUSE_REPORT_CLICK)
                && mode.contains(Mode::SGR_MOUSE)
                && mode.contains(Mode::ALT_SCREEN)
        })
    });
    hover_terminal(&mut app, &ctx);
    // One Linux wheel notch (Line unit) is exactly one report, no dribble.
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, -1.0, Modifiers::NONE),
        Modifiers::NONE,
    );
    // Wheel up with Ctrl: button 64 plus the Ctrl bit 16.
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, 1.0, Modifiers::CTRL),
        Modifiers::CTRL,
    );
    // Shift+wheel bypasses reporting (xterm/alacritty convention): the local
    // alt-screen arrow fallback runs and no new report is emitted.
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, -1.0, Modifiers::SHIFT),
        Modifiers::SHIFT,
    );
    // The tty line discipline buffers input until a newline: flush cat -v.
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"\r")
        .unwrap();
    until(&mut app, |app| {
        let seen = text(&app.sessions[&terminal]);
        seen.contains("^[[<65;") && seen.contains("^[[<80;") && seen.contains("^[OB")
    });
    let seen = text(&app.sessions[&terminal]);
    assert_eq!(
        seen.matches("^[[<65;").count(),
        1,
        "one notch must map to one report"
    );
    assert_eq!(
        seen.matches("^[[<").count(),
        2,
        "only the two reported notches"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn apps_without_sgr_mouse_mode_receive_legacy_x10_wheel_reports() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; printf '\\033[?1000h\\033[?1049h'; cat -v\r")
        .unwrap();
    until(&mut app, |app| {
        app.sessions[&terminal].mode().is_ok_and(|mode| {
            mode.contains(Mode::MOUSE_REPORT_CLICK) && mode.contains(Mode::ALT_SCREEN)
        })
    });
    hover_terminal(&mut app, &ctx);
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, 1.0, Modifiers::NONE),
        Modifiers::NONE,
    );
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("^[[M")
    });
    assert!(
        !text(&app.sessions[&terminal]).contains("^[[<"),
        "SGR must not be sent while the app did not request mode 1006"
    );
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn alt_screen_apps_without_mouse_tracking_keep_receiving_arrow_scroll() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; printf '\\033[?1049h'; cat -v\r")
        .unwrap();
    until(&mut app, |app| {
        app.sessions[&terminal]
            .mode()
            .is_ok_and(|mode| mode.contains(Mode::ALT_SCREEN))
    });
    hover_terminal(&mut app, &ctx);
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, -2.0, Modifiers::NONE),
        Modifiers::NONE,
    );
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).matches("^[OB").count() >= 2
    });
    assert!(!text(&app.sessions[&terminal]).contains("^[[M"));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn wheel_notches_scroll_normal_screen_history_immediately() {
    let (mut app, ctx, dir) = fixture();
    let terminal = app.active_terminal().unwrap();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"i=0; while [ $i -lt 80 ]; do i=$((i+1)); printf 'L%s\\n' $i; done\r")
        .unwrap();
    until(&mut app, |app| {
        app.sessions[&terminal].scroll_state().unwrap().history > 0
            && text(&app.sessions[&terminal]).contains("L80")
    });
    hover_terminal(&mut app, &ctx);
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, 3.0, Modifiers::NONE),
        Modifiers::NONE,
    );
    // Line-unit events must scroll the same frame they arrive, not dribble.
    let offset = app.sessions[&terminal].scroll_state().unwrap().offset;
    assert!(
        offset >= 2,
        "one notch produced {offset} lines of history scroll"
    );
    frame(
        &mut app,
        &ctx,
        wheel(egui::MouseWheelUnit::Line, -3.0, Modifiers::NONE),
        Modifiers::NONE,
    );
    assert_eq!(app.sessions[&terminal].scroll_state().unwrap().offset, 0);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shifted_punctuation_falls_back_to_the_physical_key_of_the_bound_position() {
    let (mut app, ctx, dir) = fixture();
    let mut bindings = app.preferences.keybindings.clone();
    bindings.retain(|binding| binding.action != Action::OpenSettings);
    bindings.push(kiterm_keybindings::Binding {
        shortcut: "Ctrl+Shift+,".into(),
        action: Action::OpenSettings,
    });
    app.dispatcher = Dispatcher::new(&bindings).unwrap();
    let modifiers = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    // Layouts like es transform the shifted comma key into ';' (logical),
    // while physical_key still names the position the binding was written for.
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::Semicolon,
            physical_key: Some(Key::Comma),
            pressed: true,
            repeat: false,
            modifiers,
        }],
        modifiers,
    );
    assert!(
        app.settings.is_some(),
        "logical/physical mismatch killed the shortcut"
    );
    // The fallback only fires for bound chords: ordinary text keys keep
    // going to the terminal with their logical identity.
    key(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    let terminal = app.active_terminal().unwrap();
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::Semicolon,
            physical_key: Some(Key::Comma),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        Modifiers::NONE,
    );
    frame(
        &mut app,
        &ctx,
        vec![Event::Text(";".into())],
        Modifiers::NONE,
    );
    assert!(app.settings.is_none());
    assert_eq!(app.active_terminal(), Some(terminal));
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn physical_letter_positions_never_override_logical_shell_controls() {
    let (mut app, ctx, dir) = fixture();
    // Exercise the same hazardous table on every platform.
    app.dispatcher = Dispatcher::new(&kiterm_keybindings::macos_defaults()).unwrap();
    assert_eq!(
        app.dispatch_event(Key::D, Some(Key::D), Modifiers::CTRL),
        Some(Action::ClosePane)
    );
    assert_eq!(
        app.dispatch_event(Key::E, Some(Key::D), Modifiers::CTRL),
        None
    );
    assert_eq!(app.dispatch_event(Key::E, Some(Key::Q), cmd()), None);
    assert_eq!(
        app.dispatch_event(Key::Semicolon, Some(Key::Comma), cmd()),
        None
    );
    // The logical binding still takes precedence over the punctuation repair.
    assert_eq!(
        app.dispatch_event(Key::Q, Some(Key::Comma), cmd()),
        Some(Action::Quit)
    );
    app.action(Action::SplitRight, &ctx);
    let focused = app.active_pane();
    let terminal = app.active_terminal().unwrap();
    let pid = app.sessions[&terminal].process_id();
    app.sessions
        .get_mut(&terminal)
        .unwrap()
        .write(b"stty -echo; printf 'LAYOUT_%s\\n' READY; cat -v\r")
        .unwrap();
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("LAYOUT_READY")
    });
    frame(
        &mut app,
        &ctx,
        vec![
            Event::Key {
                key: Key::E,
                physical_key: Some(Key::D),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::CTRL,
            },
            Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
        Modifiers::NONE,
    );
    until(&mut app, |app| {
        text(&app.sessions[&terminal]).contains("^E")
    });
    assert_eq!(app.sessions.len(), 2);
    assert_eq!(app.active_pane(), focused);
    assert_eq!(app.sessions[&terminal].process_id(), pid);
    assert!(!app.quit);
    drop(app);
    std::fs::remove_dir_all(dir).unwrap();
}
