mod input;
mod scrollbar;
mod search;
mod settings;
use anyhow::{Context, Result};
use egui::{Color32, Event, Rect, Vec2};
use kiterm_config::{Config, Theme, ThemeColors};
use kiterm_keybindings::{Action, Dispatcher};
use kiterm_layout::{Direction, Geometry, Navigation, Rect as LayoutRect};
use kiterm_persistence::State;
use kiterm_terminal::{Mode, Session};
use kiterm_workspace::{Workspace, WorkspaceManager};
use settings::Settings;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};
use uuid::Uuid;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "kiterm=info,wgpu_core=warn".into()),
        )
        .init();
    if let Err(e) = run() {
        eprintln!("Kiterm: {e:#}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    sync_macos_app_bundle();
    let state_path = kiterm_platform::data_dir().join("state.json");
    // Never overwrite malformed or future-version state with defaults.
    let restored = kiterm_persistence::load(&state_path)?;
    let (mut manager, mut fallback) = match restored {
        Some(state) => (state.manager, state.preferences),
        None => (WorkspaceManager::default(), Config::default()),
    };
    fallback.upgrade_legacy_defaults();
    let preferences = Config::initialize(
        &kiterm_platform::config_dir(),
        kiterm_platform::legacy_config_file().as_deref(),
        fallback,
    )?;
    preferences.validate()?;
    if manager.workspaces.is_empty() {
        manager.create("Workspace 1".into(), preferences.working_directory.clone());
    }
    kiterm_platform::set_application_name("Kiterm");
    let icon = Arc::new(
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon/window.png"))
            .context("Decode Kiterm window icon")?,
    );
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Kiterm")
            .with_icon(icon.clone())
            .with_transparent(true)
            .with_inner_size([1200.0, 760.0])
            .with_min_inner_size([640.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Kiterm",
        options,
        Box::new(move |cc| {
            let mut app = App::new(manager, preferences, state_path)?;
            cc.egui_ctx
                .data_mut(|data| data.insert_temp(egui::Id::new("kiterm-app-icon"), icon.clone()));
            kiterm_platform::set_application_icon(include_bytes!(
                "../../../assets/icon/kiterm.png"
            ))?;
            app.apply_appearance(&cc.egui_ctx);
            app.reconcile(&cc.egui_ctx);
            let wake = cc.egui_ctx.clone();
            app.native_menu =
                kiterm_platform::SettingsMenu::install(move || wake.request_repaint())?;
            match kiterm_platform::metrics::SystemMonitor::start() {
                Ok(monitor) => app.metrics_monitor = Some(monitor),
                Err(e) => tracing::warn!("System metrics unavailable: {e}"),
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

fn sync_macos_app_bundle() {
    #[cfg(target_os = "macos")]
    {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if exe.file_name().and_then(|n| n.to_str()) != Some("kiterm-app") {
            return;
        }
        let Some(profile_dir) = exe.parent() else {
            return;
        };
        if !matches!(
            profile_dir.file_name().and_then(|n| n.to_str()),
            Some("release" | "debug")
        ) {
            return;
        }
        let Some(target_dir) = profile_dir.parent() else {
            return;
        };
        let bundle = target_dir.join("Kiterm.app");
        let macos_dir = bundle.join("Contents/MacOS");
        let resources_dir = bundle.join("Contents/Resources");
        if std::fs::create_dir_all(&macos_dir).is_err()
            || std::fs::create_dir_all(&resources_dir).is_err()
        {
            return;
        }
        let bundled_bin = macos_dir.join("kiterm");
        let _ = std::fs::remove_file(&bundled_bin);
        if std::fs::copy(&exe, &bundled_bin).is_err() {
            return;
        }
        let _ = std::fs::write(
            resources_dir.join("Kiterm.icns"),
            include_bytes!("../../../assets/icon/kiterm.icns"),
        );
        let plist = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
            "<plist version=\"1.0\"><dict>\n",
            "<key>CFBundleName</key><string>Kiterm</string>\n",
            "<key>CFBundleDisplayName</key><string>Kiterm</string>\n",
            "<key>CFBundleIdentifier</key><string>dev.kiterm.terminal</string>\n",
            "<key>CFBundleExecutable</key><string>kiterm</string>\n",
            "<key>CFBundleIconFile</key><string>Kiterm.icns</string>\n",
            "<key>CFBundlePackageType</key><string>APPL</string>\n",
            "<key>CFBundleShortVersionString</key><string>", env!("CARGO_PKG_VERSION"), "</string>\n",
            "<key>CFBundleVersion</key><string>", env!("CARGO_PKG_VERSION"), "</string>\n",
            "<key>LSMinimumSystemVersion</key><string>12.0</string>\n",
            "<key>NSHighResolutionCapable</key><true/>\n",
            "</dict></plist>\n"
        );
        let _ = std::fs::write(bundle.join("Contents/Info.plist"), plist);
        let _ = std::process::Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&bundle)
            .output();
    }
}
struct Dialog {
    workspace: Option<Uuid>,
    name: String,
    directory: String,
    focus: bool,
    description: bool,
}
// Metadata only: reopening creates fresh PTYs, never resurrects terminated jobs.
#[derive(Clone)]
enum ClosedItem {
    Workspace { workspace: Workspace, index: usize },
    Pane { workspace: Workspace, pane_id: Uuid },
}
struct App {
    manager: WorkspaceManager,
    preferences: Config,
    config_path: PathBuf,
    dispatcher: Dispatcher,
    state_path: PathBuf,
    // Terminal-tab IDs own sessions; pane IDs own geometry and focus.
    sessions: HashMap<Uuid, Session>,
    failures: HashMap<Uuid, String>,
    error: Option<String>,
    toast: Option<kiterm_ui::Toast>,
    dialog: Option<Dialog>,
    // Target workspace UUID and whether Cancel needs initial keyboard focus.
    pending_workspace_close: Option<(Uuid, bool)>,
    pending_quit: Option<bool>,
    base_font_size: f32,
    terminal_events: Vec<Event>,
    searches: HashMap<Uuid, search::Search>,
    ime_preedit: Option<(Uuid, String)>,
    content_bounds: LayoutRect,
    settings: Option<Settings>,
    appearance: ThemeColors,
    system_dark: bool,
    scroll_remainder: HashMap<Uuid, f32>,
    flash_until: Option<std::time::Instant>,
    new_window: bool,
    configuration_reloaded: bool,
    close_window: bool,
    quit: bool,
    root_hidden: bool,
    windows: Vec<(egui::ViewportId, App)>,
    last_directory_refresh: Option<std::time::Instant>,
    closed_items: Vec<ClosedItem>,
    native_menu: Option<kiterm_platform::SettingsMenu>,
    menu_viewport: egui::ViewportId,
    ai_panel_visible: bool,
    ai_view: kiterm_ui::AiUsageView,
    ai_snapshot: Arc<kiterm_platform::ai_usage::Snapshot>,
    ai_monitor: Option<kiterm_platform::ai_usage::Monitor>,
    ai_busy: bool,
    ai_refresh_requested: bool,
    last_ai_refresh: Option<std::time::Instant>,
    git_panel_visible: bool,
    git_view: kiterm_ui::GitPanelView,
    git_snapshot: Arc<kiterm_platform::git::Snapshot>,
    git_monitor: Option<kiterm_platform::git::Monitor>,
    git_busy: bool,
    git_refresh_requested: bool,
    last_git_query: Option<(PathBuf, i32)>,
    metrics_monitor: Option<kiterm_platform::metrics::SystemMonitor>,
    metric_history: Arc<Vec<kiterm_platform::metrics::SystemSample>>,
}
#[cfg(test)]
const DIVIDER: f32 = 6.0;
const MIN_PANE: [f32; 2] = [160.0, 100.0];
impl App {
    fn new(manager: WorkspaceManager, preferences: Config, state_path: PathBuf) -> Result<Self> {
        let dispatcher = Dispatcher::new(&preferences.keybindings)?;
        let base_font_size = preferences.font_size;
        let appearance = preferences.theme_colors(&kiterm_platform::config_dir(), true)?;
        Ok(Self {
            manager,
            preferences,
            config_path: kiterm_platform::config_dir().join("config.toml"),
            dispatcher,
            state_path,
            base_font_size,
            sessions: HashMap::new(),
            failures: HashMap::new(),
            error: None,
            toast: None,
            dialog: None,
            pending_workspace_close: None,
            pending_quit: None,
            terminal_events: Vec::new(),
            searches: HashMap::new(),
            ime_preedit: None,
            content_bounds: LayoutRect::default(),
            settings: None,
            appearance,
            system_dark: true,
            scroll_remainder: HashMap::new(),
            flash_until: None,
            new_window: false,
            configuration_reloaded: false,
            close_window: false,
            quit: false,
            root_hidden: false,
            windows: Vec::new(),
            last_directory_refresh: None,
            closed_items: Vec::new(),
            native_menu: None,
            menu_viewport: egui::ViewportId::ROOT,
            ai_panel_visible: false,
            ai_view: kiterm_ui::AiUsageView::default(),
            ai_snapshot: Arc::default(),
            ai_monitor: None,
            ai_busy: false,
            ai_refresh_requested: false,
            last_ai_refresh: None,
            git_panel_visible: false,
            git_view: kiterm_ui::GitPanelView::default(),
            git_snapshot: Arc::default(),
            git_monitor: None,
            git_busy: false,
            git_refresh_requested: false,
            last_git_query: None,
            metrics_monitor: None,
            metric_history: Arc::default(),
        })
    }
    fn minimum_pane(&self) -> [f32; 2] {
        [
            MIN_PANE[0].max(self.preferences.terminal_padding * 2.0 + 50.0),
            MIN_PANE[1].max(
                self.preferences.header_height() + self.preferences.terminal_padding * 2.0 + 40.0,
            ),
        ]
    }
    fn geometry(&self) -> Geometry {
        self.manager
            .active()
            .map(|w| {
                w.layout.geometry(
                    self.content_bounds,
                    self.preferences.divider_width,
                    self.minimum_pane(),
                )
            })
            .unwrap_or_default()
    }
    fn split(&mut self, down: bool, ctx: &egui::Context) -> Result<()> {
        self.refresh_directories(ctx, true);
        let geometry = self.geometry();
        let mut workspace = self
            .manager
            .active()
            .context("No active workspace")?
            .clone();
        let rect = geometry
            .panes
            .iter()
            .find(|(id, _)| *id == workspace.active_pane)
            .context("Focused pane has no geometry")?
            .1;
        let enough_room = if down {
            rect.height >= self.minimum_pane()[1] * 2.0 + self.preferences.divider_width
        } else {
            rect.width >= self.minimum_pane()[0] * 2.0 + self.preferences.divider_width
        };
        if !enough_room {
            self.toast = Some(kiterm_ui::Toast::new(
                ctx,
                "Not enough room to split this pane; enlarge the window or close a pane",
            ));
            return Ok(());
        }
        let pane = if down {
            workspace.split_focused_pane_down()
        } else {
            workspace.split_focused_pane_right()
        }
        .context("Focused pane is missing from layout")?;
        let tab = workspace
            .panes
            .iter()
            .find(|p| p.id == pane)
            .and_then(|p| p.active_tab())
            .context("New pane has no terminal")?;
        let id = tab.id;
        let wake = ctx.clone();
        let session = Session::spawn(
            &self.preferences.shell,
            &tab.directory,
            Arc::new(move || wake.request_repaint()),
        )?;
        if let Some(active) = self.manager.active_mut() {
            *active = workspace;
        }
        self.sessions.insert(id, session);
        Ok(())
    }
    fn new_tab(&mut self, ctx: &egui::Context) -> Result<()> {
        self.refresh_directories(ctx, true);
        let directory = self
            .manager
            .active()
            .and_then(|w| w.active_pane())
            .and_then(|p| p.active_tab())
            .context("No focused terminal")?
            .directory
            .clone();
        let tab = kiterm_workspace::Tab::new(directory);
        let id = tab.id;
        let wake = ctx.clone();
        let session = Session::spawn(
            &self.preferences.shell,
            &tab.directory,
            Arc::new(move || wake.request_repaint()),
        )?;
        let pane = self
            .manager
            .active_mut()
            .and_then(|w| w.active_pane_mut())
            .context("No focused pane")?;
        pane.tabs.push(tab);
        pane.active_tab = id;
        self.sessions.insert(id, session);
        Ok(())
    }
    fn focus_pane(&mut self, id: Uuid) {
        if let Some(w) = self.manager.active_mut() {
            w.focus_pane(id);
        }
    }
    fn close_pane(&mut self, id: Uuid, ctx: &egui::Context) {
        self.refresh_directories(ctx, true);
        let geometry = self.geometry();
        if let Some(workspace) = self.manager.active().cloned() {
            if self
                .manager
                .active_mut()
                .is_some_and(|w| w.remove_pane(id, &geometry))
            {
                self.closed_items.push(ClosedItem::Pane {
                    workspace,
                    pane_id: id,
                });
            }
        }
    }
    fn close_workspace(&mut self, id: Uuid, ctx: &egui::Context) {
        self.refresh_directories(ctx, true);
        if let Some(index) = self.manager.workspaces.iter().position(|w| w.id == id) {
            let workspace = self.manager.workspaces[index].clone();
            if self.manager.close(id) {
                self.closed_items
                    .push(ClosedItem::Workspace { workspace, index });
            }
        }
    }
    fn reopen_last_closed(&mut self, ctx: &egui::Context) -> Result<()> {
        let Some(item) = self.closed_items.last().cloned() else {
            return Ok(());
        };
        let mut manager = self.manager.clone();
        let restored_tabs = match item {
            ClosedItem::Workspace { workspace, index } => {
                anyhow::ensure!(
                    !manager.workspaces.iter().any(|w| w.id == workspace.id),
                    "Workspace is already open"
                );
                let tabs: Vec<_> = workspace
                    .panes
                    .iter()
                    .flat_map(|p| p.tabs.clone())
                    .collect();
                manager.active_workspace = Some(workspace.id);
                manager
                    .workspaces
                    .insert(index.min(manager.workspaces.len()), workspace);
                tabs
            }
            ClosedItem::Pane {
                mut workspace,
                pane_id,
            } => {
                let pane_index = workspace
                    .panes
                    .iter()
                    .position(|p| p.id == pane_id)
                    .context("Closed pane metadata is missing")?;
                let pane = workspace.panes[pane_index].clone();
                let tabs = pane.tabs.clone();
                if let Some(current) = manager.workspaces.iter_mut().find(|w| w.id == workspace.id)
                {
                    anyhow::ensure!(
                        !current.panes.iter().any(|p| p.id == pane_id),
                        "Pane is already open"
                    );
                    let mut after_close = workspace.layout.clone();
                    anyhow::ensure!(
                        after_close.remove_pane(pane_id),
                        "Invalid closed pane layout"
                    );
                    if current.layout == after_close {
                        current.layout = workspace.layout;
                        current.zoomed = workspace.zoomed;
                    } else {
                        // Do not overwrite splits/ratios added since the close. Reattach
                        // beside the current focus when the old geometry no longer matches.
                        anyhow::ensure!(
                            current.layout.split(
                                current.active_pane,
                                pane_id,
                                Direction::Horizontal
                            ),
                            "Cannot restore pane into current layout"
                        );
                        current.zoomed = false;
                    }
                    current
                        .panes
                        .insert(pane_index.min(current.panes.len()), pane);
                    current.active_pane = pane_id;
                } else {
                    workspace.layout = kiterm_layout::Layout::Pane(pane_id);
                    workspace.panes = vec![pane];
                    workspace.active_pane = pane_id;
                    workspace.zoomed = false;
                    manager.workspaces.push(workspace.clone());
                }
                manager.active_workspace = Some(workspace.id);
                tabs
            }
        };
        manager.validate()?;
        let mut sessions = HashMap::new();
        for tab in restored_tabs {
            let wake = ctx.clone();
            let session = Session::spawn(
                &self.preferences.shell,
                &tab.directory,
                Arc::new(move || wake.request_repaint()),
            )
            .with_context(|| format!("Reopen terminal in {}", tab.directory.display()))?;
            sessions.insert(tab.id, session);
        }
        // Commit only after every shell starts. On failure the temporary sessions
        // are dropped and the history entry remains available for another attempt.
        self.manager = manager;
        self.sessions.extend(sessions);
        self.closed_items.pop();
        self.reconcile(ctx);
        self.persist();
        ctx.request_repaint();
        Ok(())
    }
    fn request_workspace_close(&mut self, id: Uuid, ctx: &egui::Context) {
        if !self.preferences.confirm_workspace_close {
            self.close_workspace(id, ctx);
            self.reconcile(ctx);
            self.persist();
            return;
        }
        if self.manager.workspaces.iter().any(|w| w.id == id)
            && self.pending_workspace_close.map(|(pending, _)| pending) != Some(id)
        {
            self.pending_workspace_close = Some((id, true));
        }
    }
    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.quit {
            return;
        }
        if self.preferences.confirm_quit {
            self.pending_quit.get_or_insert(true);
        } else {
            self.quit = true;
        }
        ctx.request_repaint();
    }
    fn quit_modal(&mut self, ctx: &egui::Context) {
        let Some(focus_cancel) = self.pending_quit else {
            return;
        };
        self.pending_quit = Some(false);
        let mut cancel = false;
        let mut confirm = false;
        let modal = egui::Modal::new(egui::Id::new(("confirm-quit", ctx.viewport_id())))
            .show(ctx, |ui| {
                ui.set_max_width(380.0);
                ui.heading("Quit Kiterm?");
                ui.label("All terminals and running processes in all windows will be terminated. Unsaved work may be lost.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let response = ui.button("Cancel");
                    if focus_cancel { response.request_focus(); }
                    cancel = response.clicked();
                    confirm = ui.button("Quit Kiterm").clicked();
                });
            });
        if cancel || modal.should_close() {
            self.pending_quit = None;
            ctx.request_repaint();
        } else if confirm {
            self.pending_quit = None;
            self.quit = true;
            ctx.request_repaint();
        }
    }
    fn workspace_close_modal(&mut self, ctx: &egui::Context) {
        let Some((id, focus_cancel)) = self.pending_workspace_close else {
            return;
        };
        let Some(workspace) = self.manager.workspaces.iter().find(|w| w.id == id) else {
            self.pending_workspace_close = None;
            return;
        };
        let name = workspace.name.clone();
        self.pending_workspace_close = Some((id, false));
        let mut cancel = false;
        let mut confirm = false;
        let modal=egui::Modal::new(egui::Id::new(("confirm-workspace-close",ctx.viewport_id(),id))).show(ctx,|ui| {
            ui.set_max_width(380.0);
            ui.heading("Close workspace?");
            ui.label(format!("Close “{name}”? All terminals and running processes in this workspace will be terminated."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let response=ui.button("Cancel");
                if focus_cancel {response.request_focus();}
                cancel=response.clicked();
                confirm=ui.button("Close workspace").clicked();
            });
        });
        if cancel || modal.should_close() {
            self.pending_workspace_close = None;
            ctx.request_repaint();
        } else if confirm {
            self.pending_workspace_close = None;
            self.close_workspace(id, ctx);
            self.reconcile(ctx);
            self.persist();
            ctx.request_repaint();
        }
    }
    fn reload_configuration(&mut self, ctx: &egui::Context) -> Result<()> {
        let text = std::fs::read_to_string(&self.config_path)?;
        let config = Config::parse(&text, &self.preferences)?;
        self.accept_configuration(config, ctx)?;
        self.configuration_reloaded = true;
        Ok(())
    }
    fn accept_configuration(&mut self, config: Config, ctx: &egui::Context) -> Result<()> {
        config.validate()?;
        let dispatcher = Dispatcher::new(&config.keybindings)?;
        let dark = ctx.system_theme() != Some(egui::Theme::Light);
        let colors = config.theme_colors(
            self.config_path
                .parent()
                .unwrap_or(std::path::Path::new(".")),
            dark,
        )?;
        self.preferences = config;
        self.dispatcher = dispatcher;
        self.appearance = colors;
        self.system_dark = dark;
        self.base_font_size = self.preferences.font_size;
        self.configure_sessions()?;
        self.apply_appearance(ctx);
        ctx.request_repaint();
        Ok(())
    }
    fn save_configuration(
        &mut self,
        config: Config,
        path: &std::path::Path,
        ctx: &egui::Context,
    ) -> Result<()> {
        config.validate()?;
        config.theme_colors(
            path.parent().unwrap_or(std::path::Path::new(".")),
            ctx.system_theme() != Some(egui::Theme::Light),
        )?;
        anyhow::ensure!(
            std::path::Path::new(&config.shell).is_file(),
            "Choose an existing shell executable"
        );
        anyhow::ensure!(
            config.working_directory.is_dir(),
            "Choose an existing working directory"
        );
        config.save(path)?;
        self.accept_configuration(config, ctx)?;
        self.configuration_reloaded = true;
        self.persist();
        Ok(())
    }
    fn configure_sessions(&mut self) -> Result<()> {
        let palette = kiterm_terminal::Palette {
            foreground: self.appearance.foreground.0,
            background: self.appearance.background.0,
            ansi: self.appearance.ansi.map(|c| c.0),
        };
        for session in self.sessions.values_mut() {
            session.configure(
                palette.clone(),
                self.preferences.scrollback_lines,
                cursor_shape(self.preferences.cursor_shape),
                self.preferences.cursor_blink,
            )?;
        }
        Ok(())
    }
    fn install_fonts(&self, ctx: &egui::Context, preview: Option<&str>) {
        let interface = if self.preferences.ui_font_family.is_empty() {
            None
        } else {
            kiterm_platform::font(&self.preferences.ui_font_family)
        };
        let mut fonts = kiterm_renderer::fonts_with_ui(
            kiterm_platform::font(&self.preferences.font_family),
            interface,
        );
        let mut sidebar_fonts = fonts.families[&egui::FontFamily::Proportional].clone();
        if let Some((bytes, index)) = kiterm_platform::bold_font(&self.preferences.ui_font_family) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = index;
            fonts
                .font_data
                .insert("sidebar-bold".into(), Arc::new(data));
            sidebar_fonts.insert(0, "sidebar-bold".into());
        }
        fonts
            .families
            .insert(egui::FontFamily::Name("sidebar-bold".into()), sidebar_fonts);
        if let Some(family) = preview {
            let mut fallbacks = fonts.families[&egui::FontFamily::Monospace].clone();
            fallbacks.retain(|name| name != "terminal");
            if let Some((bytes, index)) = kiterm_platform::font(family) {
                let mut data = egui::FontData::from_owned(bytes);
                data.index = index;
                fonts
                    .font_data
                    .insert("settings-preview".into(), Arc::new(data));
                fallbacks.insert(0, "settings-preview".into());
            }
            fonts
                .families
                .insert(egui::FontFamily::Name("settings-preview".into()), fallbacks);
        }
        ctx.set_fonts(fonts);
    }
    fn apply_visuals(&self, ctx: &egui::Context) {
        let colors = &self.appearance;
        ctx.style_mut(|s| {
            s.visuals = if colors.dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            s.visuals.panel_fill = ui_color(colors.sidebar);
            s.visuals.window_fill = ui_color(colors.header);
            s.visuals.override_text_color = Some(ui_color(colors.foreground));
            s.visuals.selection.bg_fill = ui_color(colors.accent);
            s.visuals.selection.stroke.color = ui_color(colors.foreground);
            s.visuals.widgets.inactive.fg_stroke.color = ui_color(colors.foreground);
            s.visuals.widgets.noninteractive.fg_stroke.color = ui_color(colors.muted);
            s.visuals.widgets.hovered.bg_fill = ui_color(colors.active_header);
            s.visuals.widgets.active.bg_fill = ui_color(colors.accent);
            s.spacing.item_spacing.y =
                if self.preferences.density == kiterm_config::Density::Compact {
                    4.0
                } else {
                    8.0
                };
            s.spacing.button_padding = Vec2::new(8.0, s.spacing.item_spacing.y);
            for (kind, size) in [
                (egui::TextStyle::Body, self.preferences.ui_font_size),
                (egui::TextStyle::Button, self.preferences.ui_font_size),
                (
                    egui::TextStyle::Small,
                    (self.preferences.ui_font_size - 3.0).max(8.0),
                ),
                (
                    egui::TextStyle::Heading,
                    self.preferences.ui_font_size + 6.0,
                ),
            ] {
                s.text_styles.insert(kind, egui::FontId::proportional(size));
            }
        });
    }
    fn apply_appearance(&self, ctx: &egui::Context) {
        self.apply_visuals(ctx);
        self.install_fonts(
            ctx,
            self.settings.as_ref().map(|s| s.draft.font_family.as_str()),
        );
    }

    fn report(&mut self, result: Result<()>) {
        if let Err(e) = result {
            tracing::error!(error = %e, "Application operation failed");
            self.error = Some(format!("{e:#}"));
        }
    }
    fn persist(&mut self) {
        let result = kiterm_persistence::save(
            &self.state_path,
            &State::new(self.manager.clone(), self.preferences.clone()),
        );
        self.report(result);
    }
    fn reconcile(&mut self, ctx: &egui::Context) {
        let wanted: Vec<_> = self
            .manager
            .workspaces
            .iter()
            .flat_map(|w| w.panes.iter())
            .flat_map(|p| p.tabs.iter())
            .map(|t| (t.id, t.directory.clone()))
            .collect();
        let ids: HashSet<_> = wanted.iter().map(|(id, _)| *id).collect();
        self.sessions.retain(|id, _| ids.contains(id));
        self.searches.retain(|id, _| ids.contains(id));
        self.scroll_remainder.retain(|id, _| ids.contains(id));
        self.failures.retain(|id, _| ids.contains(id));
        for (id, directory) in wanted {
            if self.sessions.contains_key(&id) || self.failures.contains_key(&id) {
                continue;
            }
            let ctx = ctx.clone();
            match Session::spawn(
                &self.preferences.shell,
                &directory,
                Arc::new(move || ctx.request_repaint()),
            ) {
                Ok(session) => {
                    self.sessions.insert(id, session);
                }
                Err(e) => {
                    self.failures.insert(
                        id,
                        format!("Cannot open shell in {}: {e:#}", directory.display()),
                    );
                }
            }
        }
        let result = self.configure_sessions();
        self.report(result);
    }
    fn active_pane(&self) -> Option<Uuid> {
        Some(self.manager.active()?.active_pane)
    }
    fn active_terminal(&self) -> Option<Uuid> {
        Some(self.manager.active()?.active_pane()?.active_tab)
    }
    fn active_directory(&self) -> PathBuf {
        self.manager
            .active()
            .and_then(|w| {
                w.active_pane()
                    .and_then(|p| p.active_tab())
                    .map(|t| t.directory.clone())
                    .or_else(|| Some(w.directory.clone()))
            })
            .unwrap_or_else(|| self.preferences.working_directory.clone())
    }
    fn command(&mut self, command: kiterm_ui::Command, ctx: &egui::Context) {
        ctx.request_repaint();
        match command {
            kiterm_ui::Command::Action(action) => self.action(action, ctx),
            kiterm_ui::Command::SidebarWidth(width) => {
                self.preferences.sidebar_width = width.clamp(150.0, 500.0);
            }
            kiterm_ui::Command::MoveWorkspace { id, target, after } => {
                if self.manager.reorder(id, target, after) {
                    self.persist();
                }
            }
            kiterm_ui::Command::SelectWorkspace(id) => {
                self.manager.select(id);
                self.last_directory_refresh = None;
                self.persist();
            }
            kiterm_ui::Command::FocusPane(id) => {
                self.focus_pane(id);
                self.persist();
            }
            kiterm_ui::Command::SelectTab(pane, id) => {
                self.focus_pane(pane);
                if let Some(p) = self.manager.active_mut().and_then(|w| w.active_pane_mut()) {
                    if p.tabs.iter().any(|t| t.id == id) {
                        p.active_tab = id;
                    }
                }
                self.persist();
            }
            kiterm_ui::Command::NewTab(pane) => {
                self.focus_pane(pane);
                self.action(Action::NewTab, ctx);
            }
            kiterm_ui::Command::PaneAction(pane, action) => {
                self.focus_pane(pane);
                self.action(action, ctx);
            }
            kiterm_ui::Command::CloseTab(pane, id) => {
                self.focus_pane(pane);
                self.close_tab(id, ctx);
                self.reconcile(ctx);
                self.persist();
            }
            kiterm_ui::Command::ClosePane(id) => {
                self.close_pane(id, ctx);
                self.reconcile(ctx);
                self.persist();
            }
        }
    }
    fn close_tab(&mut self, id: Uuid, ctx: &egui::Context) {
        let mut close_pane = None;
        let mut close_workspace = None;
        if let Some(w) = self.manager.active_mut() {
            if let Some(pane) = w
                .panes
                .iter_mut()
                .find(|p| p.tabs.iter().any(|t| t.id == id))
            {
                if pane.tabs.len() > 1 {
                    pane.close_tab(id);
                } else if w.panes.len() > 1 {
                    let pane_id = w
                        .panes
                        .iter()
                        .find(|p| p.tabs.iter().any(|t| t.id == id))
                        .map(|p| p.id);
                    close_pane = pane_id;
                } else {
                    close_workspace = Some(w.id);
                }
            }
        }
        if let Some(id) = close_pane {
            self.close_pane(id, ctx);
        }
        if let Some(id) = close_workspace {
            self.request_workspace_close(id, ctx);
        }
    }
    fn refresh_directories(&mut self, ctx: &egui::Context, force: bool) {
        let interval = std::time::Duration::from_secs(1);
        if !force
            && self
                .last_directory_refresh
                .is_some_and(|last| last.elapsed() < interval)
        {
            return;
        }
        self.last_directory_refresh = Some(std::time::Instant::now());
        let mut changed = false;
        for w in &mut self.manager.workspaces {
            for pane in &mut w.panes {
                for tab in &mut pane.tabs {
                    if let Some(session) = self.sessions.get(&tab.id).filter(|s| s.exited.is_none())
                    {
                        let remote = session.remote_destination();
                        if tab.remote != remote {
                            tab.remote = remote;
                            changed = true;
                        }
                        if let Some(pid) = session.process_id() {
                            if let Ok(directory) = kiterm_platform::process_directory(pid) {
                                if directory.is_absolute() && directory != tab.directory {
                                    tab.directory = directory;
                                    changed = true;
                                }
                            }
                        }
                    }
                }
            }
        }
        if changed {
            self.persist();
            ctx.request_repaint();
        }
    }
    fn action(&mut self, action: Action, ctx: &egui::Context) {
        if self.pending_quit.is_some() && action != Action::Quit {
            return;
        }
        ctx.request_repaint();
        use Action::*;
        match action {
            Find => {
                if let Some(id) = self.active_terminal() {
                    let search = self.searches.entry(id).or_default();
                    search.focus = true;
                }
                return;
            }
            ToggleAiUsage => {
                self.ai_panel_visible = !self.ai_panel_visible;
            }
            ToggleGitPanel => {
                self.refresh_directories(ctx, true);
                self.git_panel_visible = !self.git_panel_visible;
                if self.git_panel_visible {
                    self.git_refresh_requested = true;
                }
            }
            ReopenLastClosed => {
                let result = self.reopen_last_closed(ctx);
                self.report(result);
            }
            SplitRight | SplitDown => {
                let result = self.split(action == SplitDown, ctx);
                self.report(result);
            }
            FocusLeft | FocusRight | FocusUp | FocusDown => {
                let geometry = self.geometry();
                if let Some(tab) = self.manager.active_mut() {
                    match action {
                        FocusLeft => {
                            tab.focus_left(&geometry);
                        }
                        FocusRight => {
                            tab.focus_right(&geometry);
                        }
                        FocusUp => {
                            tab.focus_up(&geometry);
                        }
                        _ => {
                            tab.focus_down(&geometry);
                        }
                    }
                }
            }
            ResizePaneLeft | ResizePaneRight | ResizePaneUp | ResizePaneDown => {
                let geometry = self.geometry();
                let direction = match action {
                    ResizePaneLeft => Navigation::Left,
                    ResizePaneRight => Navigation::Right,
                    ResizePaneUp => Navigation::Up,
                    _ => Navigation::Down,
                };
                if let Some(tab) = self.manager.active_mut() {
                    tab.layout.resize_pane(
                        tab.active_pane,
                        direction,
                        self.preferences.pane_resize_step,
                        &geometry,
                    );
                }
            }
            EqualizeSplits => {
                if let Some(tab) = self.manager.active_mut() {
                    tab.layout.equalize_splits();
                }
            }
            ToggleSplitZoom => {
                if let Some(tab) = self.manager.active_mut() {
                    if tab.layout.panes().len() > 1 {
                        tab.zoomed = !tab.zoomed;
                    }
                }
            }
            FlashFocusedPane => {
                self.flash_until =
                    Some(std::time::Instant::now() + std::time::Duration::from_millis(350));
            }
            ClosePane => {
                if let Some(id) = self.active_pane() {
                    self.close_pane(id, ctx);
                }
            }
            SelectTab(number) => {
                if let Some(w) = self.manager.active_mut() {
                    w.select_tab(number);
                }
            }
            NewWindow => {
                self.new_window = true;
            }
            CloseWindow => {
                self.close_window = true;
            }
            Quit => {
                self.request_quit(ctx);
                return;
            }
            ToggleFullscreen => {
                let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
            OpenSettings => {
                if self.settings.is_some() {
                    return;
                }
                let result = Settings::new(
                    self.preferences.clone(),
                    ctx.system_theme() != Some(egui::Theme::Light),
                    self.config_path
                        .parent()
                        .unwrap_or(std::path::Path::new(".")),
                );
                match result {
                    Ok(settings) => {
                        self.install_fonts(ctx, Some(&settings.draft.font_family));
                        self.settings = Some(settings);
                    }
                    Err(e) => self.report(Err(e)),
                }
            }
            ReloadConfiguration => {
                let result = self.reload_configuration(ctx);
                self.report(result);
            }
            EditWorkspaceDescription => {
                if let Some(w) = self.manager.active() {
                    self.dialog = Some(Dialog {
                        workspace: Some(w.id),
                        name: w.description.clone(),
                        directory: String::new(),
                        focus: true,
                        description: true,
                    });
                }
            }
            NewWorkspace => {
                self.dialog = Some(Dialog {
                    workspace: None,
                    name: format!("Workspace {}", self.manager.workspaces.len() + 1),
                    directory: self.preferences.working_directory.display().to_string(),
                    focus: true,
                    description: false,
                });
            }
            RenameWorkspace => {
                if let Some(w) = self.manager.active() {
                    self.dialog = Some(Dialog {
                        workspace: Some(w.id),
                        name: w.name.clone(),
                        directory: w.directory.display().to_string(),
                        focus: true,
                        description: false,
                    });
                }
            }
            CloseWorkspace => {
                if let Some(id) = self.manager.active_workspace {
                    self.request_workspace_close(id, ctx);
                }
            }
            ToggleSidebar => self.preferences.sidebar_visible = !self.preferences.sidebar_visible,
            SelectWorkspace(n) => {
                let w = if n == 9 {
                    self.manager.workspaces.last()
                } else {
                    self.manager.workspaces.get(n.saturating_sub(1) as usize)
                };
                if let Some(w) = w {
                    let id = w.id;
                    self.manager.select(id);
                }
            }
            NextWorkspace => self.manager.cycle(1),
            PreviousWorkspace => self.manager.cycle(-1),
            NewTab => {
                let result = self.new_tab(ctx);
                self.report(result);
            }
            CloseTab => {
                if let Some(id) = self.active_terminal() {
                    self.close_tab(id, ctx);
                }
            }
            NextTab => {
                if let Some(w) = self.manager.active_mut() {
                    w.cycle_tab(1);
                }
            }
            PreviousTab => {
                if let Some(w) = self.manager.active_mut() {
                    w.cycle_tab(-1);
                }
            }
            IncreaseFont => {
                self.preferences.font_size = (self.preferences.font_size + 1.0).min(48.0)
            }
            DecreaseFont => {
                self.preferences.font_size = (self.preferences.font_size - 1.0).max(8.0)
            }
            ResetFont => self.preferences.font_size = self.base_font_size,
            Copy => {
                let result = (|| -> Result<()> {
                    if let Some(session) =
                        self.active_terminal().and_then(|id| self.sessions.get(&id))
                    {
                        if let Some(text) = session.selected_text()? {
                            kiterm_platform::copy(text)?;
                        }
                    }
                    Ok(())
                })();
                self.report(result);
                return;
            }
            Paste => {
                let result = (|| -> Result<()> {
                    let text = kiterm_platform::paste()?;
                    if let Some(session) = self
                        .active_terminal()
                        .and_then(|id| self.sessions.get_mut(&id))
                    {
                        session.paste(&text)?;
                    }
                    Ok(())
                })();
                self.report(result);
                return;
            }
            ClearScrollback => {
                let result = self
                    .active_terminal()
                    .and_then(|id| self.sessions.get_mut(&id))
                    .map(|s| s.clear_scrollback())
                    .unwrap_or(Ok(()));
                self.report(result);
                return;
            }
        }
        self.reconcile(ctx);
        self.persist();
    }
    fn dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let rename = dialog.workspace.is_some();
        let description = dialog.description;
        let mut submit = false;
        let mut cancel = false;
        egui::Window::new(
            egui::RichText::new(if description {
                "Workspace description"
            } else if rename {
                "Rename workspace"
            } else {
                "New workspace"
            })
            .size(16.0),
        )
        .id(egui::Id::new(("workspace-dialog", ctx.viewport_id())))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(360.0)
        .frame(
            egui::Frame::window(&ctx.style())
                .inner_margin(16.0)
                .corner_radius(6.0),
        )
        .show(ctx, |ui| {
            {
                let style = ui.style_mut();
                style.override_font_id = None;
                style.override_text_style = None;
                style
                    .text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
                style
                    .text_styles
                    .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
                style
                    .text_styles
                    .insert(egui::TextStyle::Monospace, egui::FontId::monospace(13.0));
                style.spacing.item_spacing = egui::vec2(12.0, 12.0);
                style.spacing.button_padding = egui::vec2(10.0, 6.0);
                style.spacing.interact_size.y = 30.0;
                style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(3);
                style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(3);
                style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(3);
            }
            ui.label(if description { "Description" } else { "Name" });
            let response = if description {
                ui.text_edit_multiline(&mut dialog.name)
            } else {
                ui.add_sized(
                    [ui.available_width(), 30.0],
                    egui::TextEdit::singleline(&mut dialog.name).font(egui::TextStyle::Body),
                )
            };
            if dialog.focus {
                response.request_focus();
                dialog.focus = false;
            }
            if !rename {
                ui.label("Working directory (absolute path)");
                ui.add_sized(
                    [ui.available_width(), 30.0],
                    egui::TextEdit::singleline(&mut dialog.directory),
                );
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    submit = ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(if description {
                                    "Save"
                                } else if rename {
                                    "Rename"
                                } else {
                                    "Create"
                                })
                                .strong(),
                            )
                            .fill(ui.visuals().selection.bg_fill),
                        )
                        .clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            submit |= !description && ui.input(|i| i.key_pressed(egui::Key::Enter));
            cancel |= ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        if cancel {
            self.dialog = None;
            return;
        }
        if submit {
            let result = (|| -> Result<()> {
                let dialog = self.dialog.as_ref().context("Missing dialog")?;
                anyhow::ensure!(
                    dialog.description || !dialog.name.trim().is_empty(),
                    "Workspace name cannot be empty"
                );
                if let Some(id) = dialog.workspace {
                    if dialog.description {
                        if let Some(w) = self.manager.workspaces.iter_mut().find(|w| w.id == id) {
                            w.description = dialog.name.clone();
                        }
                    } else {
                        self.manager.rename(id, dialog.name.clone());
                    }
                } else {
                    let path = PathBuf::from(&dialog.directory);
                    anyhow::ensure!(
                        path.is_absolute() && path.is_dir(),
                        "Choose an existing absolute directory"
                    );
                    self.manager
                        .create(dialog.name.clone(), path.canonicalize()?);
                }
                Ok(())
            })();
            if result.is_ok() {
                self.dialog = None;
                self.reconcile(ctx);
                self.persist();
            }
            self.report(result);
        }
    }
    fn terminal(&mut self, ui: &mut egui::Ui, id: Uuid, rect: Rect) {
        let response = ui.interact(
            rect,
            egui::Id::new(("terminal", id)),
            egui::Sense::click_and_drag(),
        );
        if !self.blocked() && (response.clicked() || response.drag_started()) {
            self.focus_pane(id);
            self.persist();
            ui.ctx().request_repaint();
        }
        let Some(terminal_id) = self
            .manager
            .active()
            .and_then(|w| w.panes.iter().find(|p| p.id == id))
            .map(|p| p.active_tab)
        else {
            return;
        };
        if let Some(error) = self.failures.get(&terminal_id) {
            ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(16.0)), |ui| {
                ui.colored_label(Color32::LIGHT_RED, error);
            });
            return;
        }
        let focused =
            self.active_pane() == Some(id) && ui.input(|i| i.viewport().focused.unwrap_or(true));
        let blocked = self.blocked();
        let terminal_input = focused
            && !blocked
            && !self
                .searches
                .get(&terminal_id)
                .is_some_and(|s| s.editing || s.focus);
        let Some(session) = self.sessions.get_mut(&terminal_id) else {
            return;
        };
        let font = egui::FontId::monospace(self.preferences.font_size);
        let cell = kiterm_renderer::cell_size_spaced(
            ui,
            &font,
            self.preferences.line_spacing,
            self.preferences.character_spacing,
        );
        let padding = self
            .preferences
            .terminal_padding
            .min(rect.width() / 2.0)
            .min(rect.height() / 2.0)
            .max(0.0);
        let area = rect.shrink(padding);
        let result = (|| -> Result<()> {
            session.resize(
                (area.width() / cell.x).floor().max(2.0) as u16,
                (area.height() / cell.y).floor().max(1.0) as u16,
            )?;
            let point = |p: egui::Pos2| -> (usize, usize) {
                (
                    ((p.y - area.top()) / cell.y).floor().max(0.0) as usize,
                    ((p.x - area.left()) / cell.x).floor().max(0.0) as usize,
                )
            };
            let (using_scrollbar, scrollbar_alpha) =
                if !blocked && self.preferences.scrollbar_visible {
                    scrollbar::interact(ui, terminal_id, rect, session)?
                } else {
                    (false, 0.0)
                };
            if !blocked {
                if !using_scrollbar {
                    if response.clicked_by(egui::PointerButton::Primary)
                        && ui.input(|i| i.modifiers.command)
                    {
                        if let Some(p) = response.interact_pointer_pos() {
                            let (r, c) = point(p);
                            if let Some(url) = session.link_at(r, c)? {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                            }
                        }
                    } else if response.triple_clicked_by(egui::PointerButton::Primary) {
                        if let Some(p) = response.interact_pointer_pos() {
                            let (r, c) = point(p);
                            session.select_line(r, c)?;
                        }
                    } else if response.double_clicked_by(egui::PointerButton::Primary) {
                        if let Some(p) = response.interact_pointer_pos() {
                            let (r, c) = point(p);
                            session.select_word(r, c)?;
                        }
                    } else if response.clicked_by(egui::PointerButton::Primary) {
                        // A plain click ends the copyable selection; without this,
                        // a stale highlight would swallow every later Ctrl+C copy.
                        session.clear_selection()?;
                    }
                    if response.drag_started() {
                        if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                            let (r, c) = point(p);
                            session.selection_start(
                                r.min((area.height() / cell.y).floor().max(1.0) as usize - 1),
                                c.min((area.width() / cell.x).floor().max(2.0) as usize - 1),
                            )?;
                        }
                    }
                    if response.dragged() {
                        if let Some(p) = response.interact_pointer_pos() {
                            let (r, c) = point(p);
                            session.selection_update(
                                r.min((area.height() / cell.y).floor().max(1.0) as usize - 1),
                                c.min((area.width() / cell.x).floor().max(2.0) as usize - 1),
                            )?;
                        }
                    }
                }
                if response.hovered() || using_scrollbar {
                    // Read raw wheel events instead of egui's smoothed delta:
                    // X11/Wayland mice report Line units, which egui dribbles
                    // across many frames and can stall between repaints — the
                    // "wheel click, not real scroll" feel on Linux.
                    let wheel = ui.input(|i| {
                        i.events
                            .iter()
                            .filter_map(|event| match event {
                                egui::Event::MouseWheel {
                                    unit,
                                    delta,
                                    modifiers,
                                    ..
                                } => Some((*unit, delta.y, *modifiers)),
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                    });
                    if wheel.iter().any(|(_, delta, _)| *delta != 0.0) {
                        let mode = session.mode()?;
                        // Convention (xterm/alacritty): Shift bypasses mouse
                        // reporting, so the user can always scroll the buffer.
                        let reporting = mode.intersects(
                            Mode::MOUSE_REPORT_CLICK | Mode::MOUSE_MOTION | Mode::MOUSE_DRAG,
                        );
                        let rows = (area.height() / cell.y).floor().max(1.0) as usize;
                        let pointer = ui.input(|i| i.pointer.interact_pos()).map(point);
                        let fallback =
                            session.snapshot().ok().and_then(|snapshot| snapshot.cursor);
                        let (row, column) = pointer.or(fallback).unwrap_or((0, 0));
                        let (report_row, report_column) = (row + 1, column + 1);
                        let remainder = self.scroll_remainder.entry(terminal_id).or_default();
                        for (unit, delta, modifiers) in wheel {
                            if delta == 0.0 {
                                continue;
                            }
                            // Shift forces the local path even while the app
                            // requests reports, exactly like xterm/alacritty.
                            let report = reporting && !modifiers.shift;
                            let lines = match unit {
                                egui::MouseWheelUnit::Line => delta,
                                egui::MouseWheelUnit::Page => delta * rows as f32,
                                egui::MouseWheelUnit::Point => delta / cell.y,
                            } * self.preferences.scroll_speed;
                            *remainder += lines;
                            let steps = remainder.trunc() as i32;
                            *remainder -= steps as f32;
                            if steps == 0 {
                                continue;
                            }
                            if report {
                                for _ in 0..steps.abs().min(50) {
                                    let sequence = input::wheel_report(
                                        mode,
                                        report_column,
                                        report_row,
                                        steps > 0,
                                        modifiers,
                                    );
                                    session.write(&sequence)?;
                                }
                            } else if mode.contains(Mode::ALT_SCREEN) {
                                let sequence = if steps > 0 { b"\x1bOA" } else { b"\x1bOB" };
                                for _ in 0..steps.abs().min(20) {
                                    session.write(sequence)?;
                                }
                            } else {
                                session.scroll(steps)?;
                            }
                        }
                    }
                }
            }
            let snapshot = session.snapshot()?;
            let mut cursor_visible = focused;
            if focused && self.preferences.cursor_blink {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                if (ui.input(|i| i.time) * 2.0) as u64 % 2 == 1 {
                    cursor_visible = false;
                }
            }
            kiterm_renderer::paint(
                ui,
                area,
                cell,
                &snapshot,
                &kiterm_renderer::PaintStyle {
                    cursor_visible,
                    font,
                    background: self.appearance.background.0,
                    selection_background: self.appearance.selection_background.0,
                    selection_foreground: self.appearance.selection_foreground.0,
                    cursor: self.appearance.cursor.0,
                },
            );
            scrollbar::paint(
                ui,
                rect,
                snapshot.scroll,
                ui_color(self.appearance.foreground),
                scrollbar_alpha,
            );
            if terminal_input && session.exited.is_none() {
                let (row, col) = snapshot.cursor.unwrap_or((0, 0));
                let cursor_pos = area.min + egui::vec2(col as f32 * cell.x, row as f32 * cell.y);
                ui.output_mut(|output| {
                    output.ime = Some(egui::output::IMEOutput {
                        rect: area,
                        cursor_rect: Rect::from_min_size(cursor_pos, egui::vec2(1.0, cell.y)),
                    });
                });
                if let Some((target, text)) = &self.ime_preedit {
                    if *target == terminal_id && !text.is_empty() {
                        let galley = ui.painter().layout_no_wrap(
                            text.clone(),
                            egui::FontId::monospace(self.preferences.font_size),
                            ui_color(self.appearance.foreground),
                        );
                        let preedit = Rect::from_min_size(cursor_pos, galley.size());
                        let painter = ui.painter().with_clip_rect(area);
                        painter.rect_filled(preedit, 0.0, ui_color(self.appearance.background));
                        painter.galley(cursor_pos, galley, ui_color(self.appearance.foreground));
                        painter.line_segment(
                            [preedit.left_bottom(), preedit.right_bottom()],
                            egui::Stroke::new(1.0_f32, ui_color(self.appearance.foreground)),
                        );
                    }
                }
            }
            if let Some(status) = &session.exited {
                ui.painter().text(
                    area.left_bottom(),
                    egui::Align2::LEFT_BOTTOM,
                    format!(
                        "[Shell exited: {status}]  {}",
                        kiterm_keybindings::action_hint(
                            &self.preferences.keybindings,
                            &[Action::CloseTab],
                            "Close tab"
                        )
                    ),
                    egui::FontId::monospace(12.0),
                    Color32::LIGHT_RED,
                );
            }
            Ok(())
        })();
        self.report(result);
    }
    fn input(&mut self, ctx: &egui::Context) {
        let events = std::mem::take(&mut self.terminal_events);
        let native_copy = events.iter().any(|e| matches!(e, Event::Copy));
        let native_paste = events.iter().any(|e| matches!(e, Event::Paste(_)));
        let produced_text = events
            .iter()
            .any(|e| matches!(e, Event::Text(_) | Event::Ime(egui::ImeEvent::Commit(_))));
        let mut handled_key = false;
        let mut current_modifiers = ctx.input(|i| i.modifiers);
        for event in events {
            if self.pending_quit.is_some() || self.quit {
                break;
            }
            let result = (|| -> Result<()> {
                match event {
                    Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers,
                        repeat,
                        ..
                    } => {
                        current_modifiers = modifiers;
                        if modifiers.mac_cmd
                            && ((key == egui::Key::C && native_copy)
                                || (key == egui::Key::V && native_paste))
                        {
                            return Ok(());
                        }
                        // X11 reports AltGr as Ctrl+Alt. When the press also produced
                        // text, it is AltGr input on layouts like es/de, not a shortcut.
                        let altgr_like = !cfg!(target_os = "macos")
                            && modifiers.ctrl
                            && modifiers.alt
                            && produced_text
                            && (key.name().chars().count() == 1 || key == egui::Key::Space);
                        let action = if altgr_like {
                            None
                        } else {
                            self.dispatch_event(key, physical_key, modifiers)
                        };
                        handled_key = action.is_some();
                        if let Some(action) = action {
                            if repeat
                                && matches!(
                                    action,
                                    Action::SplitRight
                                        | Action::SplitDown
                                        | Action::NewWindow
                                        | Action::NewTab
                                        | Action::NewWorkspace
                                        | Action::ReopenLastClosed
                                )
                            {
                                return Ok(());
                            }
                            self.action(action, ctx);
                        } else if let Some((id, session)) = self
                            .active_terminal()
                            .and_then(|id| self.sessions.get_mut(&id).map(|session| (id, session)))
                        {
                            let composing = self
                                .ime_preedit
                                .as_ref()
                                .is_some_and(|(target, text)| *target == id && !text.is_empty());
                            let altgr_text = modifiers.ctrl
                                && modifiers.alt
                                && produced_text
                                && (key.name().chars().count() == 1 || key == egui::Key::Space);
                            if session.exited.is_none() && !composing && !altgr_text {
                                if let Some(bytes) = input::encode(key, modifiers, session.mode()?)
                                {
                                    session.clear_selection()?;
                                    session.write(&bytes)?;
                                }
                            }
                        }
                    }
                    Event::Key {
                        pressed: false,
                        modifiers,
                        ..
                    } => {
                        current_modifiers = modifiers;
                        handled_key = false;
                    }
                    Event::Ime(egui::ImeEvent::Enabled) => {
                        self.ime_preedit = self.active_terminal().map(|id| (id, String::new()));
                    }
                    Event::Ime(egui::ImeEvent::Preedit(text)) => {
                        if let Some(id) = self.active_terminal() {
                            self.ime_preedit
                                .get_or_insert_with(|| (id, String::new()))
                                .1 = text;
                        }
                    }
                    Event::Ime(egui::ImeEvent::Disabled) => self.ime_preedit = None,
                    Event::Ime(egui::ImeEvent::Commit(text)) => {
                        let target = self.ime_preedit.take().map(|(id, _)| id);
                        if !handled_key
                            && target.is_none_or(|id| Some(id) == self.active_terminal())
                        {
                            if let Some(session) = self
                                .active_terminal()
                                .and_then(|id| self.sessions.get_mut(&id))
                            {
                                if session.exited.is_none() {
                                    session.clear_selection()?;
                                    session.write(text.as_bytes())?;
                                }
                            }
                        }
                    }
                    Event::Text(text) => {
                        if !handled_key
                            && !current_modifiers.mac_cmd
                            && (!current_modifiers.ctrl || current_modifiers.alt)
                            && !self.ime_preedit.as_ref().is_some_and(|(target, text)| {
                                Some(*target) == self.active_terminal() && !text.is_empty()
                            })
                        {
                            if let Some(session) = self
                                .active_terminal()
                                .and_then(|id| self.sessions.get_mut(&id))
                            {
                                if session.exited.is_none() {
                                    session.clear_selection()?;
                                    session.write(text.as_bytes())?;
                                }
                            }
                        }
                    }
                    Event::Copy => {
                        // macOS: only ⌘C reaches this event; the dispatcher owns the binding.
                        // Linux: egui-winit pre-translates Ctrl(+Shift)+C into this event and
                        // the Key event is never delivered, so held modifiers decide whether
                        // it is the Copy shortcut or a plain Ctrl+C. Terminal convention then
                        // applies: with a selection Ctrl+C copies, without one the shell must
                        // receive SIGINT.
                        let m = clipboard_event_modifiers(ctx);
                        match self.dispatcher.dispatch(egui::Key::C, m) {
                            Some(action) => self.action(action, ctx),
                            None if !cfg!(target_os = "macos") => {
                                if let Some(session) = self
                                    .active_terminal()
                                    .and_then(|id| self.sessions.get_mut(&id))
                                    .filter(|session| session.exited.is_none())
                                {
                                    match session.selected_text()? {
                                        Some(text) if !text.is_empty() => {
                                            kiterm_platform::copy(text)?;
                                        }
                                        _ => session.write(b"\x03")?,
                                    }
                                }
                            }
                            None => {}
                        }
                    }
                    Event::Cut => {
                        let m = clipboard_event_modifiers(ctx);
                        match self.dispatcher.dispatch(egui::Key::X, m) {
                            Some(action) => self.action(action, ctx),
                            None if !cfg!(target_os = "macos") => {
                                if let Some(session) = self
                                    .active_terminal()
                                    .and_then(|id| self.sessions.get_mut(&id))
                                    .filter(|session| session.exited.is_none())
                                {
                                    session.clear_selection()?;
                                    session.write(b"\x18")?;
                                }
                            }
                            None => {}
                        }
                    }
                    Event::Paste(text) => {
                        let m = clipboard_event_modifiers(ctx);
                        match self.dispatcher.dispatch(egui::Key::V, m) {
                            Some(Action::Paste) => {
                                if let Some(session) = self
                                    .active_terminal()
                                    .and_then(|id| self.sessions.get_mut(&id))
                                {
                                    session.clear_selection()?;
                                    session.paste(&text)?;
                                }
                            }
                            Some(action) => self.action(action, ctx),
                            None if !cfg!(target_os = "macos") => {
                                // The typical Ctrl+V pastes the clipboard (egui-winit
                                // already read it); Session::paste honors bracketed paste.
                                if let Some(session) = self
                                    .active_terminal()
                                    .and_then(|id| self.sessions.get_mut(&id))
                                    .filter(|session| session.exited.is_none())
                                {
                                    session.clear_selection()?;
                                    session.paste(&text)?;
                                }
                            }
                            None => {}
                        }
                    }
                    _ => {}
                }
                Ok(())
            })();
            self.report(result);
            if self.blocked() {
                break;
            }
        }
    }
    fn dispatch_event(
        &self,
        key: egui::Key,
        physical: Option<egui::Key>,
        m: egui::Modifiers,
    ) -> Option<Action> {
        // Logical first: layouts often produce a different shifted symbol for the
        // very key a shortcut names (es: Shift+',' is ';'), and egui then reports
        // that symbol instead. Retrying the layout-independent physical position
        // keeps bindings true to the key the user pressed.
        self.dispatcher.dispatch(key, m).or_else(|| {
            physical
                .filter(|other| *other != key)
                .and_then(|other| self.dispatcher.dispatch(other, m))
        })
    }
    fn sync_session_visibility(&mut self, ctx: &egui::Context) {
        let window_visible =
            !self.root_hidden && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let workspace = self.manager.active();
        let mut errors = Vec::new();
        for (id, session) in &self.sessions {
            let visible = window_visible
                && workspace.is_some_and(|w| {
                    w.panes.iter().any(|pane| {
                        pane.active_tab == *id && (!w.zoomed || w.active_pane == pane.id)
                    })
                });
            if let Err(error) = session.set_visible(visible) {
                errors.push(error);
            }
        }
        for error in errors {
            self.report(Err(error));
        }
    }
    fn draw(&mut self, ctx: &egui::Context) {
        self.sync_session_visibility(ctx);
        let active = self.active_terminal();
        let blocked = self.blocked();
        if blocked
            || active.is_some_and(|id| self.searches.get(&id).is_some_and(|s| s.editing || s.focus))
        {
            self.ime_preedit = None;
        }
        for (id, search) in &mut self.searches {
            if Some(*id) != active || blocked {
                search.editing = false;
                search.focus = false;
            }
        }
        if self.blocked()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            if self.pending_quit.is_some() {
                self.pending_quit = None;
            } else if self.pending_workspace_close.is_some() {
                self.pending_workspace_close = None;
            } else if self.settings.take().is_some() {
                self.install_fonts(ctx, None);
            } else {
                self.dialog = None;
            }
            ctx.request_repaint();
        }
        let dark = ctx.system_theme() != Some(egui::Theme::Light);
        if self.preferences.theme == Theme::System && self.system_dark != dark {
            self.system_dark = dark;
            match self.preferences.theme_colors(
                self.config_path
                    .parent()
                    .unwrap_or(std::path::Path::new(".")),
                dark,
            ) {
                Ok(colors) => {
                    self.appearance = colors;
                    self.apply_visuals(ctx);
                    let result = self.configure_sessions();
                    self.report(result);
                }
                Err(e) => self.report(Err(e)),
            }
        }
        let mut errors = Vec::new();
        for session in self.sessions.values_mut() {
            if let Err(e) = session.poll() {
                errors.push(e);
            }
        }
        for error in errors {
            self.report(Err(error));
        }
        // Also recheck child status after EOF; output events drive normal redraws.
        if self.sessions.values().any(|s| s.awaiting_exit()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.refresh_directories(ctx, false);
        if !self.sessions.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        let now = chrono::Local::now();
        let clock = now.format("%Y-%m-%d %H:%M:%S").to_string();
        let compact_clock = now.format("%d/%m %H:%M").to_string();
        kiterm_ui::status_footer(
            ctx,
            &self.metric_history,
            &clock,
            &compact_clock,
            &self.appearance,
        );
        if self.ai_panel_visible {
            let response = kiterm_ui::ai_usage_panel(
                ctx,
                &self.ai_snapshot,
                self.ai_busy,
                &mut self.ai_view,
                &self.appearance,
                &self.preferences.keybindings,
            );
            if response.close {
                self.ai_panel_visible = false;
                ctx.request_repaint();
            }
            self.ai_refresh_requested |= response.refresh;
        }
        if self.git_panel_visible {
            let current_dir = self.active_directory();
            let response = kiterm_ui::git_panel(
                ctx,
                &current_dir,
                &self.git_snapshot,
                self.git_busy,
                &mut self.git_view,
                &self.appearance,
                &self.preferences.keybindings,
            );
            if response.close {
                self.git_panel_visible = false;
                ctx.request_repaint();
            }
            self.git_refresh_requested |= response.refresh;
        }
        let blocked = self.blocked();
        for command in kiterm_ui::chrome(ctx, &self.manager, &self.preferences, &self.appearance) {
            if !blocked {
                self.command(command, ctx);
            }
        }
        if let Some(error) = self.error.clone() {
            egui::TopBottomPanel::bottom(egui::Id::new(("error", ctx.viewport_id()))).show(
                ctx,
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(Color32::LIGHT_RED, error);
                        if ui.button("Dismiss").clicked() {
                            self.error = None;
                        }
                    });
                },
            );
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(kiterm_renderer::background_color(
                self.appearance.background.0,
                self.preferences.background_opacity,
            )))
            .show(ctx, |ui| {
                self.content_bounds = layout_rect(ui.available_rect_before_wrap());
                if self.manager.active().is_some() {
                    self.draw_panes(ui);
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label(kiterm_keybindings::action_hint(
                            &self.preferences.keybindings,
                            &[Action::NewWorkspace],
                            "Create a workspace",
                        ));
                    });
                }
            });
        self.dropped_files(ctx);
        self.input(ctx);
        if self.pending_quit.is_some() {
            self.quit_modal(ctx);
        } else {
            self.dialog(ctx);
            self.settings_ui(ctx);
            self.workspace_close_modal(ctx);
        }
        if self.toast.as_ref().is_some_and(|toast| !toast.show(ctx)) {
            self.toast = None;
        }
        self.sync_session_visibility(ctx);
        self.sync_focus(ctx);
    }
    fn blocked(&self) -> bool {
        self.dialog.is_some()
            || self.settings.is_some()
            || self.pending_workspace_close.is_some()
            || self.pending_quit.is_some()
    }
    fn capture_events(&mut self, events: &mut Vec<Event>) {
        self.terminal_events.clear();
        let search_id = self
            .active_terminal()
            .filter(|id| self.searches.contains_key(id));
        if let Some(id) = search_id {
            if events.iter().any(|event| {
                matches!(event,Event::PointerButton {pos,pressed:true,..}
                if self.searches[&id].rect.is_some_and(|rect|!rect.contains(*pos)))
            }) {
                if let Some(search) = self.searches.get_mut(&id) {
                    search.editing = false;
                    search.focus = false;
                }
            }
        }
        let searching =
            search_id.is_some_and(|id| self.searches[&id].editing || self.searches[&id].focus);
        let blocked = self.blocked();
        events.retain(|event| {
            let keyboard = matches!(
                event,
                Event::Key { .. }
                    | Event::Text(_)
                    | Event::Copy
                    | Event::Cut
                    | Event::Paste(_)
                    | Event::Ime(_)
            );
            let global = match event {
                Event::Key {
                    key,
                    physical_key,
                    modifiers,
                    pressed: true,
                    ..
                } => matches!(
                    self.dispatch_event(*key, *physical_key, *modifiers),
                    Some(
                        Action::OpenSettings
                            | Action::ReloadConfiguration
                            | Action::NewWindow
                            | Action::CloseWindow
                            | Action::ToggleFullscreen
                            | Action::Quit
                    )
                ) && (self.pending_quit.is_none()
                    || self.dispatch_event(*key, *physical_key, *modifiers) == Some(Action::Quit)),
                _ => false,
            };
            let modal_escape=blocked && matches!(event,
                Event::Key {key:egui::Key::Escape,modifiers,..} if *modifiers==egui::Modifiers::NONE);
            let action=match event {
                Event::Key {key,physical_key,modifiers,pressed:true,..}=>self.dispatch_event(*key,*physical_key,*modifiers),
                _=>None,
            };
            let app_shortcut=action.is_some_and(|action|!matches!(action,Action::Copy|Action::Paste));
            let search_escape=search_id.is_some() && matches!(event,Event::Key {key:egui::Key::Escape,..});
            let capture = keyboard && !modal_escape && (!blocked || global)
                && (!searching || app_shortcut) && !search_escape;
            if capture {
                self.terminal_events.push(event.clone());
            }
            !capture
        });
    }
    fn sync_focus(&mut self, ctx: &egui::Context) {
        let active = self.active_terminal();
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true)) && !self.blocked();
        let mut errors = Vec::new();
        for (id, session) in &mut self.sessions {
            if let Err(e) = session.set_focused(focused && Some(*id) == active) {
                errors.push(e);
            }
        }
        for e in errors {
            self.report(Err(e));
        }
    }
    fn draw_panes(&mut self, ui: &mut egui::Ui) {
        if ui.input(|i| i.viewport().minimized.unwrap_or(false)) {
            return;
        }
        let Some(workspace) = self.manager.active() else {
            return;
        };
        let (workspace_id, zoomed, active) =
            (workspace.id, workspace.zoomed, workspace.active_pane);
        let multiple = workspace.panes.len() > 1;
        let mut geometry = self.geometry();
        let mut resized = false;
        if !zoomed {
            for d in &geometry.dividers {
                let rect = ui_rect(d.rect);
                let response = ui.interact(
                    rect,
                    egui::Id::new(("divider", workspace_id, &d.path)),
                    if self.blocked() {
                        egui::Sense::hover()
                    } else {
                        egui::Sense::drag()
                    },
                );
                if response.hovered() || response.dragged() {
                    ui.ctx()
                        .set_cursor_icon(if d.direction == Direction::Horizontal {
                            egui::CursorIcon::ResizeHorizontal
                        } else {
                            egui::CursorIcon::ResizeVertical
                        });
                }
                if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let offset = if d.direction == Direction::Horizontal {
                            pos.x - d.bounds.x - d.rect.width / 2.0
                        } else {
                            pos.y - d.bounds.y - d.rect.height / 2.0
                        };
                        if d.span > 0.0 {
                            if let Some(tab) = self.manager.active_mut() {
                                resized |=
                                    tab.layout.resize_split(&d.path, offset / d.span, &geometry);
                            }
                        }
                    }
                }
                if response.drag_stopped() {
                    self.persist();
                }
                let color = if response.hovered() || response.dragged() {
                    ui_color(self.appearance.accent)
                } else {
                    ui_color(self.appearance.divider)
                };
                ui.painter().rect_filled(rect, 0.0, color);
            }
        }
        if resized {
            geometry = self.geometry();
            ui.ctx().request_repaint();
        }
        let panes = if zoomed {
            vec![(active, self.content_bounds)]
        } else {
            geometry.panes
        };
        let flash = self
            .flash_until
            .is_some_and(|time| std::time::Instant::now() < time);
        if flash {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(30));
        }
        let mut close = None;
        let mut menu_action = None;
        let mut commands = Vec::new();
        let home = kiterm_platform::home();
        for (id, rect) in panes {
            let rect = ui_rect(rect);
            let header = Rect::from_min_max(
                rect.min,
                egui::pos2(
                    rect.right(),
                    (rect.top() + self.preferences.header_height()).min(rect.bottom()),
                ),
            );
            let terminal_rect =
                Rect::from_min_max(egui::pos2(rect.left(), header.bottom()), rect.max);
            if let Some(pane) = self
                .manager
                .active()
                .and_then(|w| w.panes.iter().find(|p| p.id == id))
            {
                commands.extend(kiterm_ui::pane_header(
                    ui,
                    header,
                    pane,
                    multiple,
                    !self.blocked(),
                    &kiterm_ui::PaneHeaderStyle {
                        background: ui_color(self.appearance.header),
                        selection: (self.active_pane() == Some(id)).then(|| {
                            ui_color(if flash {
                                self.appearance.accent
                            } else {
                                self.appearance.foreground
                            })
                        }),
                        config: &self.preferences,
                        colors: &self.appearance,
                        home: &home,
                    },
                ));
            }
            ui.scope_builder(
                egui::UiBuilder::new().id_salt(id).max_rect(terminal_rect),
                |ui| self.terminal(ui, id, terminal_rect),
            );
            self.search_bar(ui, id, terminal_rect);
            if !self.blocked() {
                // egui 0.32 popups only react to responses whose sense includes clicks:
                // a hover-only id never reports `secondary_clicked`, so right-clicks died
                // silently. Re-interacting the terminal's own id keeps its hit order and
                // cannot steal primary clicks (same id) from focus, drag-select or links.
                let response = ui.interact(
                    terminal_rect,
                    egui::Id::new(("terminal", id)),
                    egui::Sense::click_and_drag(),
                );
                let has_selection = self
                    .manager
                    .active()
                    .and_then(|w| w.panes.iter().find(|p| p.id == id))
                    .and_then(|p| self.sessions.get(&p.active_tab))
                    .and_then(|session| session.selected_text().ok().flatten())
                    .is_some_and(|text| !text.is_empty());
                response.context_menu(|ui| {
                    if ui
                        .add_enabled(has_selection, egui::Button::new("Copy"))
                        .clicked()
                    {
                        menu_action = Some((id, Action::Copy));
                        ui.close();
                    }
                    if ui.button("Paste").clicked() {
                        menu_action = Some((id, Action::Paste));
                        ui.close();
                    }
                    ui.separator();
                    for (label, action) in [
                        ("Split right", Action::SplitRight),
                        ("Split down", Action::SplitDown),
                        ("Equalize splits", Action::EqualizeSplits),
                        ("Toggle pane zoom", Action::ToggleSplitZoom),
                    ] {
                        if ui.button(label).clicked() {
                            menu_action = Some((id, action));
                            ui.close();
                        }
                    }
                    if multiple && ui.button("Close pane").clicked() {
                        close = Some(id);
                        ui.close();
                    }
                });
            }
        }
        for command in commands {
            self.command(command, ui.ctx());
        }
        if let Some(id) = close {
            self.close_pane(id, ui.ctx());
            self.reconcile(ui.ctx());
            self.persist();
            ui.ctx().request_repaint();
        }
        if let Some((id, action)) = menu_action {
            self.focus_pane(id);
            self.action(action, ui.ctx());
        }
    }
    fn settings_ui(&mut self, ctx: &egui::Context) {
        let Some(mut settings) = self.settings.take() else {
            return;
        };
        let response = settings.show(ctx);
        if response.font_changed {
            self.install_fonts(ctx, Some(&settings.draft.font_family));
        }
        if response.save {
            let result = settings
                .candidate()
                .and_then(|config| self.save_configuration(config, &self.config_path.clone(), ctx));
            match result {
                Ok(()) => {
                    settings.error = None;
                    self.toast = Some(kiterm_ui::Toast::new(ctx, "Settings saved"));
                    self.install_fonts(ctx, Some(&settings.draft.font_family));
                }
                Err(e) => settings.error = Some(format!("{e:#}")),
            }
        }
        if response.close {
            self.install_fonts(ctx, None);
        } else {
            self.settings = Some(settings);
        }
    }
    fn propagate_configuration(&mut self, ctx: &egui::Context) {
        let mut config = if std::mem::take(&mut self.configuration_reloaded) {
            Some(self.preferences.clone())
        } else {
            None
        };
        for (_, window) in &mut self.windows {
            if std::mem::take(&mut window.configuration_reloaded) {
                config = Some(window.preferences.clone());
            }
        }
        if let Some(config) = config {
            // The originating window already validated config and applied shared fonts/style.
            if let Ok(colors) = config.theme_colors(
                self.config_path
                    .parent()
                    .unwrap_or(std::path::Path::new(".")),
                ctx.system_theme() != Some(egui::Theme::Light),
            ) {
                self.appearance = colors;
            }
            self.preferences = config.clone();
            let result = self.configure_sessions();
            self.report(result);
            self.base_font_size = config.font_size;
            match Dispatcher::new(&config.keybindings) {
                Ok(d) => self.dispatcher = d,
                Err(e) => {
                    self.report(Err(e));
                    return;
                }
            }
            self.persist();
            for (_, window) in &mut self.windows {
                window.appearance = self.appearance.clone();
                window.preferences = config.clone();
                let result = window.configure_sessions();
                window.report(result);
                window.base_font_size = config.font_size;
                window.dispatcher = self.dispatcher.clone();
                window.persist();
            }
            ctx.request_repaint();
        }
    }
    fn native_menu_action(
        &mut self,
        command: kiterm_platform::SettingsMenuAction,
        ctx: &egui::Context,
    ) {
        let action = match command {
            kiterm_platform::SettingsMenuAction::OpenSettings => Action::OpenSettings,
            kiterm_platform::SettingsMenuAction::ReloadConfiguration => Action::ReloadConfiguration,
            kiterm_platform::SettingsMenuAction::Quit => Action::Quit,
        };
        let focused = ctx.input(|i| {
            i.raw
                .viewports
                .iter()
                .find_map(|(id, info)| (info.focused == Some(true)).then_some(*id))
        });
        let focused = focused.unwrap_or(self.menu_viewport);
        self.menu_viewport = focused;
        if let Some((_, window)) = self.windows.iter_mut().find(|(id, _)| *id == focused) {
            window.action(action, ctx);
        } else if self.root_hidden {
            if let Some((_, window)) = self.windows.first_mut() {
                window.action(action, ctx);
            }
        } else {
            self.action(action, ctx);
        }
    }

    fn poll_git_monitor(&mut self, ctx: &egui::Context) {
        if self.git_panel_visible {
            let current_dir = self.active_directory();
            let query = (current_dir.clone(), self.git_view.year);
            let query_changed = self.last_git_query.as_ref() != Some(&query);
            let refresh = std::mem::take(&mut self.git_refresh_requested);
            if query_changed || refresh {
                self.last_git_query = Some(query);
                if self.git_monitor.is_none() {
                    match kiterm_platform::git::Monitor::start() {
                        Ok(monitor) => self.git_monitor = Some(monitor),
                        Err(error) => self.report(Err(error.into())),
                    }
                }
                if let Some(monitor) = &self.git_monitor {
                    monitor.refresh(current_dir, self.git_view.year);
                }
            }
        }
        if let Some(monitor) = &self.git_monitor {
            self.git_snapshot = monitor.snapshot();
            self.git_busy = monitor.is_busy();
            if self.git_busy {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
    }

    fn draw_windows(&mut self, ctx: &egui::Context) {
        self.propagate_configuration(ctx);
        let mut requests = Vec::new();
        if std::mem::take(&mut self.new_window) {
            requests.push(self.preferences.clone());
        }
        for (_, window) in &mut self.windows {
            if std::mem::take(&mut window.new_window) {
                requests.push(window.preferences.clone());
            }
        }
        for preferences in requests {
            let uuid = Uuid::new_v4();
            let id = egui::ViewportId::from_hash_of(uuid);
            let mut manager = WorkspaceManager::default();
            manager.create("Workspace 1".into(), preferences.working_directory.clone());
            let path = self
                .state_path
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .join("windows")
                .join(format!("{uuid}.json"));
            match App::new(manager, preferences, path) {
                Ok(mut window) => {
                    window.reconcile(ctx);
                    self.windows.push((id, window));
                }
                Err(e) => self.report(Err(e)),
            }
        }
        for (id, window) in &mut self.windows {
            window.metric_history.clone_from(&self.metric_history);
            window.ai_snapshot = self.ai_snapshot.clone();
            window.ai_busy = self.ai_busy;
            window.poll_git_monitor(ctx);
            ctx.show_viewport_immediate(
                *id,
                egui::ViewportBuilder {
                    icon: ctx.data_mut(|data| {
                        data.get_temp::<Arc<egui::IconData>>(egui::Id::new("kiterm-app-icon"))
                    }),
                    ..egui::ViewportBuilder::default()
                }
                .with_title("Kiterm")
                .with_transparent(true)
                .with_inner_size([1200.0, 760.0])
                .with_min_inner_size([640.0, 360.0]),
                |ctx, _| {
                    ctx.input_mut(|i| window.capture_events(&mut i.events));
                    window.draw(ctx);
                    if ctx.input(|i| i.viewport().close_requested()) {
                        window.close_window = true;
                    }
                },
            );
        }
        self.quit |= self.windows.iter().any(|(_, w)| w.quit);
        let previous_count = self.windows.len();
        self.windows.retain_mut(|(_, window)| {
            if window.close_window {
                window.git_monitor.take();
                window.persist();
                window.sessions.clear();
                false
            } else {
                true
            }
        });
        if self.windows.len() != previous_count {
            ctx.request_repaint();
        }
        if !self.quit
            && !self.root_hidden
            && (self.close_window || ctx.input(|i| i.viewport().close_requested()))
        {
            self.persist();
            self.sessions.clear();
            self.close_window = false;
            if self.windows.is_empty() {
                self.quit = true;
            } else {
                self.root_hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        if self.root_hidden && self.windows.is_empty() {
            self.quit = true;
        }
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self
            .windows
            .iter()
            .any(|(_, w)| w.new_window || w.close_window || w.quit || w.configuration_reloaded)
        {
            ctx.request_repaint();
        }
    }
}
fn layout_rect(rect: Rect) -> LayoutRect {
    LayoutRect {
        x: rect.left(),
        y: rect.top(),
        width: rect.width().max(0.0),
        height: rect.height().max(0.0),
    }
}
/// The modifier state egui-winit attributed to a synthesized clipboard command.
/// macOS reports ⌘ here. On X11/Wayland egui-winit pre-translates Ctrl (and
/// any co-held Shift/Alt) into Copy/Cut/Paste events without preserving them,
/// so the live held-modifier state reconstructs the real chord.
fn clipboard_event_modifiers(ctx: &egui::Context) -> egui::Modifiers {
    if cfg!(target_os = "macos") {
        egui::Modifiers {
            mac_cmd: true,
            command: true,
            ..egui::Modifiers::NONE
        }
    } else {
        let held = ctx.input(|i| i.modifiers);
        egui::Modifiers {
            ctrl: true,
            command: true,
            shift: held.shift,
            alt: held.alt,
            ..egui::Modifiers::NONE
        }
    }
}
fn ui_rect(rect: LayoutRect) -> Rect {
    Rect::from_min_size(
        egui::pos2(rect.x, rect.y),
        egui::vec2(rect.width, rect.height),
    )
}
impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // The OS compositor must see through unpainted pixels in every viewport.
        [0.0; 4]
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.capture_events(&mut raw.events);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // A single lazy worker serves all windows; never scan private histories on startup.
        let visible = (!self.root_hidden && self.ai_panel_visible)
            || self.windows.iter().any(|(_, w)| w.ai_panel_visible);
        let mut refresh = std::mem::take(&mut self.ai_refresh_requested);
        for (_, window) in &mut self.windows {
            refresh |= std::mem::take(&mut window.ai_refresh_requested);
        }
        let due = self
            .last_ai_refresh
            .is_none_or(|t| t.elapsed() >= std::time::Duration::from_secs(60));
        if visible && (due || refresh) {
            self.last_ai_refresh = Some(std::time::Instant::now());
            if self.ai_monitor.is_none() {
                match kiterm_platform::ai_usage::Monitor::start() {
                    Ok(monitor) => self.ai_monitor = Some(monitor),
                    Err(error) => self.report(Err(error.into())),
                }
            }
            if let Some(monitor) = &self.ai_monitor {
                monitor.refresh();
            }
        }
        if let Some(monitor) = &self.ai_monitor {
            self.ai_snapshot = monitor.snapshot();
            self.ai_busy = monitor.is_busy();
        }
        if visible {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if let Some(monitor) = &self.metrics_monitor {
            self.metric_history = monitor.samples();
        }
        if let Some(focused) = ctx.input(|i| {
            i.raw
                .viewports
                .iter()
                .find_map(|(id, info)| (info.focused == Some(true)).then_some(*id))
        }) {
            self.menu_viewport = focused;
        }
        if let Some(menu) = &self.native_menu {
            for command in menu.take_actions() {
                self.native_menu_action(command, ctx);
            }
        }
        if !self.root_hidden {
            self.poll_git_monitor(ctx);
            self.draw(ctx);
        }
        self.draw_windows(ctx);
    }
    fn on_exit(&mut self) {
        self.ai_monitor.take();
        self.git_monitor.take();
        self.metrics_monitor.take();
        self.persist();
        self.sessions.clear();
        for (_, window) in &mut self.windows {
            window.git_monitor.take();
            window.persist();
            window.sessions.clear();
        }
    }
}

fn ui_color(value: kiterm_config::Color) -> Color32 {
    let [r, g, b] = value.0;
    Color32::from_rgb(r, g, b)
}
fn cursor_shape(shape: kiterm_config::CursorShape) -> kiterm_terminal::CursorStyle {
    match shape {
        kiterm_config::CursorShape::Block => kiterm_terminal::CursorStyle::Block,
        kiterm_config::CursorShape::Beam => kiterm_terminal::CursorStyle::Beam,
        kiterm_config::CursorShape::Underline => kiterm_terminal::CursorStyle::Underline,
    }
}

#[cfg(test)]
mod tests;
