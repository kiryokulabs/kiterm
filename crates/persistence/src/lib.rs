use anyhow::{ensure, Context, Result};
use kiterm_config::Config;
use kiterm_workspace::WorkspaceManager;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::Path,
};
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 2;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub schema_version: u32,
    pub manager: WorkspaceManager,
    pub preferences: Config,
}
impl State {
    pub fn new(manager: WorkspaceManager, preferences: Config) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            manager,
            preferences,
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == SCHEMA_VERSION,
            "Unsupported state schema {} (expected {})",
            self.schema_version,
            SCHEMA_VERSION
        );
        self.manager.validate()?;
        self.preferences.validate()
    }
}
pub fn load(path: &Path) -> Result<Option<State>> {
    match fs::read(path) {
        Ok(bytes) => {
            let value: serde_json::Value =
                serde_json::from_slice(&bytes).context("Invalid state JSON")?;
            let version = value
                .get("schema_version")
                .and_then(|v| v.as_u64())
                .context("Missing state schema version")?;
            let state = match version {
                1 => migrate_v1(serde_json::from_value(value).context("Invalid version 1 state")?)?,
                n if n == u64::from(SCHEMA_VERSION) => {
                    serde_json::from_value(value).context("Invalid state JSON")?
                }
                _ => {
                    anyhow::bail!("Unsupported state schema {version} (expected {SCHEMA_VERSION})")
                }
            };
            state.validate()?;
            if version == 1 {
                // Atomic replacement below leaves this hard-linked original untouched.
                match fs::hard_link(path, path.with_extension("v1.json")) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e).context("Back up version 1 state before migration"),
                }
                save(path, &state)?;
            }
            Ok(Some(state))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub fn save(path: &Path, state: &State) -> Result<()> {
    state.validate()?;
    let parent = path
        .parent()
        .context("State file needs a parent directory")?;
    fs::create_dir_all(parent)?;
    let temp = parent.join(format!(".state-{}.tmp", Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(state)?)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
// Old workspace-wide tabs become terminals in panes. Preserve the active split
// geometry; fold inactive global tabs' terminals into its focused pane.
#[derive(Deserialize)]
struct LegacyState {
    manager: LegacyManager,
    preferences: Config,
}
#[derive(Deserialize)]
struct LegacyManager {
    workspaces: Vec<LegacyWorkspace>,
    active_workspace: Option<Uuid>,
}
#[derive(Deserialize)]
struct LegacyWorkspace {
    id: Uuid,
    name: String,
    directory: std::path::PathBuf,
    created_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    description: String,
    tabs: Vec<LegacyTab>,
    active_tab: Uuid,
}
#[derive(Deserialize)]
struct LegacyTab {
    id: Uuid,
    name: Option<String>,
    layout: kiterm_layout::Layout,
    active_pane: Uuid,
    #[serde(default)]
    zoomed: bool,
}
fn migrate_v1(old: LegacyState) -> Result<State> {
    use kiterm_workspace::{Pane, Tab, Workspace};
    let mut workspaces = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for old in old.manager.workspaces {
        ensure!(ids.insert(old.id), "Duplicate legacy workspace ID");
        let active = old
            .tabs
            .iter()
            .find(|t| t.id == old.active_tab)
            .context("Missing legacy active tab")?;
        let mut workspace = Workspace {
            id: old.id,
            name: old.name.clone(),
            directory: old.directory.clone(),
            description: old.description.clone(),
            created_at: old.created_at,
            layout: active.layout.clone(),
            active_pane: active.active_pane,
            zoomed: active.zoomed,
            panes: Vec::new(),
        };
        for pane in workspace.layout.panes() {
            let tab = Tab::new(old.directory.clone());
            workspace.panes.push(Pane {
                id: pane,
                active_tab: tab.id,
                tabs: vec![Tab {
                    name: active.name.clone(),
                    ..tab
                }],
            });
        }
        ensure!(
            workspace.active_pane().is_some(),
            "Missing legacy active pane"
        );
        for tab in old.tabs {
            ensure!(
                ids.insert(tab.id) && tab.layout.valid(),
                "Invalid legacy tab"
            );
            let panes = tab.layout.panes();
            ensure!(
                panes.contains(&tab.active_pane),
                "Invalid legacy pane focus"
            );
            for pane in panes {
                ensure!(ids.insert(pane), "Duplicate legacy pane ID");
                if tab.id != old.active_tab {
                    let terminal = Tab {
                        name: tab.name.clone(),
                        ..Tab::new(old.directory.clone())
                    };
                    workspace
                        .active_pane_mut()
                        .context("Missing migration target pane")?
                        .tabs
                        .push(terminal);
                }
            }
        }
        workspaces.push(workspace);
    }
    Ok(State::new(
        WorkspaceManager {
            workspaces,
            active_workspace: old.manager.active_workspace,
        },
        old.preferences,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn directory() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kiterm-state-{}", Uuid::new_v4()))
    }
    #[test]
    fn local_tabs_split_layout_and_active_ids_round_trip_atomically() {
        let dir = directory();
        let path = dir.join("state.json");
        let mut m = WorkspaceManager::default();
        m.create("Test".into(), "/tmp".into());
        let w = m.active_mut().unwrap();
        w.description = "Project".into();
        w.split_focused_pane_right();
        w.add_tab();
        w.zoomed = true;
        let state = State::new(m, Config::default());
        save(&path, &state).unwrap();
        save(&path, &state).unwrap();
        let loaded = load(&path).unwrap().unwrap();
        let w = loaded.manager.active().unwrap();
        assert_eq!(w.panes.len(), 2);
        assert_eq!(w.active_pane().unwrap().tabs.len(), 2);
        assert!(w.zoomed);
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&state).unwrap()
        );
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let mut invalid = state;
        invalid.schema_version = 999;
        assert!(save(&path, &invalid).is_err());
        assert_eq!(load(&path).unwrap().unwrap().schema_version, SCHEMA_VERSION);
        fs::remove_dir_all(dir).unwrap();
    }
    fn old_state() -> serde_json::Value {
        let workspace = Uuid::new_v4();
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        json!({"schema_version":1,"preferences":Config::default(),"manager":{"active_workspace":workspace,"workspaces":[{
            "id":workspace,"name":"Legacy","directory":"/tmp","created_at":"2026-01-01T00:00:00Z","active_tab":first,
            "tabs":[{"id":first,"name":null,"active_pane":b,"layout":{"Split":{"direction":"Horizontal","ratio":0.5,"first":{"Pane":a},"second":{"Pane":b}}}},
                    {"id":second,"name":"Old terminal","active_pane":c,"layout":{"Pane":c}}]
        }]}})
    }
    #[test]
    fn migrate_v1_keeps_active_geometry_and_every_terminal_with_backup() {
        let dir = directory();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        let value = old_state();
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        let restored = load(&path).unwrap().unwrap();
        restored.validate().unwrap();
        assert_eq!(restored.schema_version, 2);
        let w = restored.manager.active().unwrap();
        assert_eq!(w.panes.len(), 2);
        assert_eq!(w.active_pane().unwrap().tabs.len(), 2);
        assert_eq!(w.panes.iter().map(|p| p.tabs.len()).sum::<usize>(), 3);
        assert_eq!(
            serde_json::to_value(&w.layout).unwrap(),
            value["manager"]["workspaces"][0]["tabs"][0]["layout"]
        );
        assert_eq!(fs::read(path.with_extension("v1.json")).unwrap(), bytes);
        assert_eq!(load(&path).unwrap().unwrap().schema_version, 2);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn unknown_and_corrupt_state_never_overwrites_original() {
        let dir = directory();
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");
        for bytes in [b"{ broken".as_slice(), b"{\"schema_version\":999}"] {
            fs::write(&path, bytes).unwrap();
            assert!(load(&path).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
        let mut value = old_state();
        value["manager"]["workspaces"][0]["active_tab"] = json!(Uuid::new_v4());
        let bytes = serde_json::to_vec(&value).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(load(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(!path.with_extension("v1.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
