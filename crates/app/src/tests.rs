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
    let ctx = egui::Context::default();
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

#[test]
fn typing_and_shortcut_coalesced_in_one_frame_do_not_lose_terminal_text() {
    let (mut app, ctx, dir) = fixture();
    let original = app.active_terminal().unwrap();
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
                key: Key::D,
                physical_key: Some(Key::D),
                pressed: true,
                repeat: false,
                modifiers: cmd(),
            },
        ],
        cmd(),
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
    child.preferences.font_size = 18.0;
    child.preferences.sidebar_visible = false;
    child.configuration_reloaded = true;
    root.windows
        .push((egui::ViewportId::from_hash_of("child"), child));
    root.propagate_configuration(&ctx);
    assert_eq!(root.preferences.font_size, 18.0);
    assert!(!root.preferences.sidebar_visible);
    assert_eq!(root.windows[0].1.preferences.font_size, 18.0);
    assert_eq!(root.sessions[&original].process_id(), pid);
    assert_eq!(root.windows[0].1.sessions[&pane].process_id(), child_pid);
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
    key(&mut app, &ctx, Key::D, cmd());
    let b = app.active_pane().unwrap();
    let second = app.active_terminal().unwrap();
    let layout = app.manager.active().unwrap().layout.clone();
    key(&mut app, &ctx, Key::T, cmd());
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
    key(
        &mut app,
        &ctx,
        Key::CloseBracket,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
    assert_eq!(app.active_terminal(), Some(third));
    key(
        &mut app,
        &ctx,
        Key::OpenBracket,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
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
    key(&mut app, &ctx, Key::W, cmd());
    assert!(!app.sessions.contains_key(&third));
    assert_eq!(app.active_terminal(), Some(second));
    assert_eq!(app.sessions[&first].process_id(), pid);
    key(&mut app, &ctx, Key::D, Modifiers::CTRL);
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
    key(&mut app, &ctx, Key::D, cmd());
    let b = app.active_pane().unwrap();
    key(
        &mut app,
        &ctx,
        Key::D,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
    let c = app.active_pane().unwrap();
    let c_first = app.active_terminal().unwrap();
    key(&mut app, &ctx, Key::T, cmd());
    let c_second = app.active_terminal().unwrap();
    key(
        &mut app,
        &ctx,
        Key::ArrowUp,
        Modifiers { alt: true, ..cmd() },
    );
    assert_eq!(app.active_pane(), Some(b));
    key(
        &mut app,
        &ctx,
        Key::ArrowLeft,
        Modifiers { alt: true, ..cmd() },
    );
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
    key(&mut app, &ctx, Key::D, Modifiers::CTRL);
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
    key(&mut app, &ctx, Key::T, cmd());
    assert_eq!(app.sessions.len(), 1);
    assert_eq!(app.active_terminal(), Some(tab));
    app.action(Action::SplitRight, &ctx);
    assert_eq!(app.active_pane(), Some(pane));
    assert_eq!(app.sessions[&tab].process_id(), pid);
    assert!(app.error.is_some());
    key(&mut app, &ctx, Key::D, Modifiers::CTRL);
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
    key(&mut app, &ctx, Key::T, cmd());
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
fn pane_header_plus_is_local_and_focus_has_no_outline_or_global_tab_bar() {
    let (mut app, ctx, dir) = fixture();
    let first_pane = app.active_pane().unwrap();
    key(&mut app, &ctx, Key::D, cmd());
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
    let plus = painted_text(&output)
        .into_iter()
        .find(|(text, rect)| {
            text == "+"
                && rect.left() >= second_rect.left()
                && rect.top() < second_rect.top() + kiterm_ui::PANE_HEADER_HEIGHT
        })
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, plus);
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

#[cfg(target_os = "macos")]
#[test]
fn path_tabs_are_clickable_and_closing_one_leaves_its_pane_running() {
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
    key(&mut app, &ctx, Key::T, cmd());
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
    let close = labels
        .iter()
        .filter(|(text, rect)| {
            text == "×"
                && rect.left() > second_label.right()
                && rect.top() < kiterm_ui::PANE_HEADER_HEIGHT
        })
        .min_by(|a, b| a.1.left().total_cmp(&b.1.left()))
        .unwrap()
        .1
        .center();
    click(&mut app, &ctx, close);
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
    key(&mut app, &ctx, Key::T, cmd());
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
    key(&mut app, &ctx, Key::D, cmd());
    key(&mut app, &ctx, Key::T, cmd());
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
    key(&mut app, &ctx, Key::T, cmd());
    key(&mut app, &ctx, Key::W, cmd());
    assert!(app.pending_workspace_close.is_none());
    assert_eq!(app.sessions.len(), 1);
    key(&mut app, &ctx, Key::W, cmd());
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
    key(
        app,
        ctx,
        Key::T,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
}

#[test]
fn reopen_pane_restores_layout_local_tabs_and_fresh_processes() {
    let (mut app, ctx, dir) = fixture();
    let original = app.active_terminal().unwrap();
    let original_pid = app.sessions[&original].process_id();
    reopen(&mut app, &ctx); // Empty history is a no-op.
    assert_eq!(app.sessions.len(), 1);
    key(&mut app, &ctx, Key::D, cmd());
    key(
        &mut app,
        &ctx,
        Key::D,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
    key(&mut app, &ctx, Key::T, cmd());
    let saved = app.manager.active().unwrap().clone();
    let pane = saved.active_pane().unwrap().clone();
    let old_pids: Vec<_> = pane
        .tabs
        .iter()
        .map(|t| app.sessions[&t.id].process_id())
        .collect();
    key(&mut app, &ctx, Key::D, Modifiers::CTRL);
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
    key(&mut app, &ctx, Key::D, cmd());
    let saved = app.manager.active().unwrap().clone();
    key(&mut app, &ctx, Key::D, Modifiers::CTRL);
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
    key(&mut app, &ctx, Key::D, cmd());
    let closed = app.active_pane().unwrap();
    let terminal = app.active_terminal().unwrap();
    key(&mut app, &ctx, Key::W, cmd()); // Last terminal in a split closes its pane.
    assert_eq!(app.closed_items.len(), 1);
    key(
        &mut app,
        &ctx,
        Key::D,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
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
    key(&mut app, &ctx, Key::T, cmd());
    key(&mut app, &ctx, Key::W, cmd());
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
    key(&mut app, &ctx, Key::D, cmd());
    key(&mut app, &ctx, Key::T, cmd());
    key(
        &mut app,
        &ctx,
        Key::D,
        Modifiers {
            shift: true,
            ..cmd()
        },
    );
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
