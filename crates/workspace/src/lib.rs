use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};
use kiterm_layout::{Direction, Geometry, Layout, Navigation};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::PathBuf};
use uuid::Uuid;

/// One independent shell/emulator session in a pane's local tab strip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: Uuid,
    pub name: Option<String>,
    #[serde(skip)]
    pub remote: Option<String>,
    pub directory: PathBuf,
}
impl Tab {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: None,
            remote: None,
            directory,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pane {
    pub id: Uuid,
    pub tabs: Vec<Tab>,
    pub active_tab: Uuid,
}
impl Pane {
    pub fn new(directory: PathBuf) -> Self {
        let tab = Tab::new(directory);
        Self {
            id: Uuid::new_v4(),
            active_tab: tab.id,
            tabs: vec![tab],
        }
    }
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active_tab)
    }
    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == self.active_tab)
    }
    pub fn add_tab(&mut self, directory: PathBuf) -> Uuid {
        let tab = Tab::new(directory);
        let id = tab.id;
        self.tabs.push(tab);
        self.active_tab = id;
        id
    }
    pub fn select_tab(&mut self, number: u8) -> bool {
        let tab = if number == 9 {
            self.tabs.last()
        } else {
            number
                .checked_sub(1)
                .and_then(|n| self.tabs.get(n as usize))
        };
        if let Some(tab) = tab {
            self.active_tab = tab.id;
            true
        } else {
            false
        }
    }
    pub fn close_tab(&mut self, id: Uuid) -> bool {
        if self.tabs.len() == 1 {
            return false;
        }
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        self.tabs.remove(index);
        if self.active_tab == id {
            self.active_tab = self.tabs[index.min(self.tabs.len() - 1)].id;
        }
        true
    }
    pub fn cycle_tab(&mut self, delta: isize) {
        if let Some(i) = self.tabs.iter().position(|t| t.id == self.active_tab) {
            self.active_tab =
                self.tabs[(i as isize + delta).rem_euclid(self.tabs.len() as isize) as usize].id;
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    pub directory: PathBuf,
    #[serde(default)]
    pub description: String,
    pub created_at: DateTime<Utc>,
    pub layout: Layout,
    pub panes: Vec<Pane>,
    pub active_pane: Uuid,
    #[serde(default)]
    pub zoomed: bool,
}
impl Workspace {
    pub fn new(name: String, directory: PathBuf) -> Self {
        let pane = Pane::new(directory.clone());
        Self {
            id: Uuid::new_v4(),
            name,
            directory,
            description: String::new(),
            created_at: Utc::now(),
            layout: Layout::Pane(pane.id),
            active_pane: pane.id,
            panes: vec![pane],
            zoomed: false,
        }
    }
    pub fn active_pane(&self) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id == self.active_pane)
    }
    pub fn active_pane_mut(&mut self) -> Option<&mut Pane> {
        self.panes.iter_mut().find(|p| p.id == self.active_pane)
    }
    pub fn add_tab(&mut self) -> Option<Uuid> {
        let dir = self.active_pane()?.active_tab()?.directory.clone();
        Some(self.active_pane_mut()?.add_tab(dir))
    }
    pub fn select_tab(&mut self, number: u8) -> bool {
        self.active_pane_mut().is_some_and(|p| p.select_tab(number))
    }
    pub fn cycle_tab(&mut self, delta: isize) {
        if let Some(p) = self.active_pane_mut() {
            p.cycle_tab(delta);
        }
    }
}
impl Workspace {
    pub fn split_focused_pane_right(&mut self) -> Option<Uuid> {
        self.split_focused(Direction::Horizontal)
    }
    pub fn split_focused_pane_down(&mut self) -> Option<Uuid> {
        self.split_focused(Direction::Vertical)
    }
    fn split_focused(&mut self, direction: Direction) -> Option<Uuid> {
        let pane_state = Pane::new(self.active_pane()?.active_tab()?.directory.clone());
        let pane = pane_state.id;
        if !self.layout.split(self.active_pane, pane, direction) {
            return None;
        }
        self.panes.push(pane_state);
        self.active_pane = pane;
        self.zoomed = false;
        Some(pane)
    }
    pub fn focus_pane(&mut self, pane: Uuid) -> bool {
        if !self.layout.panes().contains(&pane) {
            return false;
        }
        self.active_pane = pane;
        true
    }
    pub fn focus_left(&mut self, geometry: &Geometry) -> bool {
        self.focus_direction(Navigation::Left, geometry)
    }
    pub fn focus_right(&mut self, geometry: &Geometry) -> bool {
        self.focus_direction(Navigation::Right, geometry)
    }
    pub fn focus_up(&mut self, geometry: &Geometry) -> bool {
        self.focus_direction(Navigation::Up, geometry)
    }
    pub fn focus_down(&mut self, geometry: &Geometry) -> bool {
        self.focus_direction(Navigation::Down, geometry)
    }
    fn focus_direction(&mut self, direction: Navigation, geometry: &Geometry) -> bool {
        geometry
            .neighbor(self.active_pane, direction)
            .is_some_and(|id| self.focus_pane(id))
    }
    pub fn remove_pane(&mut self, pane: Uuid, geometry: &Geometry) -> bool {
        let neighbor = [
            Navigation::Left,
            Navigation::Right,
            Navigation::Up,
            Navigation::Down,
        ]
        .into_iter()
        .filter_map(|d| geometry.neighbor(pane, d))
        .min_by(|a, b| {
            let origin = geometry
                .panes
                .iter()
                .find(|(id, _)| *id == pane)
                .map(|(_, r)| r.center())
                .unwrap_or([0.0, 0.0]);
            let distance = |id: &Uuid| {
                geometry
                    .panes
                    .iter()
                    .find(|(p, _)| p == id)
                    .map(|(_, r)| {
                        let p = r.center();
                        (p[0] - origin[0]).powi(2) + (p[1] - origin[1]).powi(2)
                    })
                    .unwrap_or(f32::INFINITY)
            };
            distance(a).total_cmp(&distance(b))
        });
        if !self.layout.remove_pane(pane) {
            return false;
        }
        self.panes.retain(|p| p.id != pane);
        if self.active_pane == pane {
            self.active_pane = neighbor
                .filter(|id| self.layout.panes().contains(id))
                .unwrap_or_else(|| self.layout.panes()[0]);
        }
        if self.layout.panes().len() == 1 {
            self.zoomed = false;
        }
        true
    }
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkspaceManager {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: Option<Uuid>,
}
impl WorkspaceManager {
    pub fn active(&self) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|w| Some(w.id) == self.active_workspace)
    }
    pub fn active_mut(&mut self) -> Option<&mut Workspace> {
        self.workspaces
            .iter_mut()
            .find(|w| Some(w.id) == self.active_workspace)
    }
    pub fn create(&mut self, name: String, directory: PathBuf) -> Uuid {
        let workspace = Workspace::new(name, directory);
        let id = workspace.id;
        self.workspaces.push(workspace);
        self.active_workspace = Some(id);
        id
    }
    pub fn select(&mut self, id: Uuid) -> bool {
        if self.workspaces.iter().any(|w| w.id == id) {
            self.active_workspace = Some(id);
            true
        } else {
            false
        }
    }
    /// Move a workspace before/after another without changing active IDs or sessions.
    pub fn reorder(&mut self, id: Uuid, target: Uuid, after: bool) -> bool {
        if id == target {
            return false;
        }
        let Some(from) = self.workspaces.iter().position(|w| w.id == id) else {
            return false;
        };
        let Some(to) = self.workspaces.iter().position(|w| w.id == target) else {
            return false;
        };
        let gap = to + usize::from(after);
        let insertion = gap - usize::from(from < gap);
        if insertion == from {
            return false;
        }
        let workspace = self.workspaces.remove(from);
        self.workspaces.insert(insertion, workspace);
        true
    }
    pub fn close(&mut self, id: Uuid) -> bool {
        let Some(index) = self.workspaces.iter().position(|w| w.id == id) else {
            return false;
        };
        self.workspaces.remove(index);
        if self.active_workspace == Some(id) {
            self.active_workspace = self
                .workspaces
                .get(index.min(self.workspaces.len().saturating_sub(1)))
                .map(|w| w.id);
        }
        true
    }
    pub fn rename(&mut self, id: Uuid, name: String) -> bool {
        if name.trim().is_empty() {
            return false;
        }
        if let Some(w) = self.workspaces.iter_mut().find(|w| w.id == id) {
            w.name = name;
            true
        } else {
            false
        }
    }
    pub fn cycle(&mut self, delta: isize) {
        if let Some(i) = self
            .workspaces
            .iter()
            .position(|w| Some(w.id) == self.active_workspace)
        {
            self.active_workspace = Some(
                self.workspaces
                    [(i as isize + delta).rem_euclid(self.workspaces.len() as isize) as usize]
                    .id,
            );
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.workspaces.is_empty() == self.active_workspace.is_none(),
            "Invalid active workspace"
        );
        ensure!(
            self.workspaces.is_empty() || self.active().is_some(),
            "Missing active workspace"
        );
        let mut ids = HashSet::new();
        for w in &self.workspaces {
            ensure!(ids.insert(w.id), "Duplicate workspace ID");
            ensure!(
                !w.name.trim().is_empty() && w.directory.is_absolute(),
                "Invalid workspace metadata"
            );
            ensure!(w.layout.valid(), "Invalid split ratio");
            let leaves = w.layout.panes();
            let pane_ids: HashSet<_> = w.panes.iter().map(|p| p.id).collect();
            ensure!(
                leaves.len() == w.panes.len()
                    && leaves.iter().copied().collect::<HashSet<_>>() == pane_ids,
                "Layout/pane mismatch"
            );
            ensure!(
                !w.panes.is_empty() && w.active_pane().is_some(),
                "Invalid active pane"
            );
            for pane in &w.panes {
                ensure!(ids.insert(pane.id), "Duplicate pane ID");
                ensure!(
                    !pane.tabs.is_empty() && pane.active_tab().is_some(),
                    "Invalid active terminal"
                );
                for tab in &pane.tabs {
                    ensure!(ids.insert(tab.id), "Duplicate terminal ID");
                    ensure!(tab.directory.is_absolute(), "Invalid terminal directory");
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn geometry(w: &Workspace) -> Geometry {
        w.layout.geometry(
            kiterm_layout::Rect {
                x: 0.0,
                y: 0.0,
                width: 1000.0,
                height: 600.0,
            },
            6.0,
            [160.0, 100.0],
        )
    }
    #[test]
    fn splits_inherit_the_focused_terminal_directory_not_the_workspace_root() {
        let mut w = Workspace::new("A".into(), "/workspace".into());
        let parent = w.active_pane;
        w.active_pane_mut()
            .unwrap()
            .add_tab("/workspace/www/html".into());
        let right = w.split_focused_pane_right().unwrap();
        assert_eq!(
            w.active_pane().unwrap().active_tab().unwrap().directory,
            PathBuf::from("/workspace/www/html")
        );
        w.active_pane_mut()
            .unwrap()
            .active_tab_mut()
            .unwrap()
            .directory = "/different/project".into();
        let down = w.split_focused_pane_down().unwrap();
        assert_ne!(right, down);
        assert_eq!(
            w.active_pane().unwrap().active_tab().unwrap().directory,
            PathBuf::from("/different/project")
        );
        w.focus_pane(parent);
        assert!(w.select_tab(1));
        w.split_focused_pane_down().unwrap();
        assert_eq!(
            w.active_pane().unwrap().active_tab().unwrap().directory,
            PathBuf::from("/workspace")
        );
        assert_eq!(w.directory, PathBuf::from("/workspace"));
    }
    #[test]
    fn local_tabs_do_not_change_other_panes_or_layout() {
        let mut w = Workspace::new("A".into(), "/tmp".into());
        let a = w.active_pane;
        let a_tab = w.active_pane().unwrap().active_tab;
        let b = w.split_focused_pane_right().unwrap();
        let layout = w.layout.clone();
        let original = w.active_pane().unwrap().active_tab;
        let new = w.add_tab().unwrap();
        assert_eq!(w.active_pane, b);
        assert_eq!(w.layout, layout);
        assert_eq!(w.panes.iter().find(|p| p.id == a).unwrap().tabs.len(), 1);
        assert!(w.select_tab(1));
        assert_eq!(w.active_pane().unwrap().active_tab, original);
        w.cycle_tab(1);
        assert_eq!(w.active_pane().unwrap().active_tab, new);
        assert!(w.active_pane_mut().unwrap().close_tab(new));
        assert!(!w.active_pane_mut().unwrap().close_tab(original));
        w.focus_pane(a);
        assert_eq!(w.active_pane().unwrap().active_tab, a_tab);
    }
    #[test]
    fn splits_focus_collapse_and_last_pane_invariants() {
        let mut w = Workspace::new("A".into(), "/tmp".into());
        let a = w.active_pane;
        let b = w.split_focused_pane_right().unwrap();
        let c = w.split_focused_pane_down().unwrap();
        let g = geometry(&w);
        assert!(w.focus_up(&g));
        assert_eq!(w.active_pane, b);
        assert!(w.focus_left(&g));
        assert_eq!(w.active_pane, a);
        assert!(!w.focus_left(&g));
        assert!(w.focus_right(&g));
        assert!(w.focus_down(&g));
        assert_eq!(w.active_pane, c);
        w.zoomed = true;
        assert!(w.remove_pane(c, &g));
        assert_eq!(w.active_pane, b);
        assert!(w.remove_pane(a, &geometry(&w)));
        assert!(!w.zoomed);
        assert_eq!(w.layout, Layout::Pane(b));
        assert!(!w.remove_pane(b, &geometry(&w)));
    }
    #[test]
    fn workspace_creation_switch_rename_close_preserve_local_tabs() {
        let mut m = WorkspaceManager::default();
        let a = m.create("A".into(), "/tmp".into());
        let tab = m.active_mut().unwrap().add_tab().unwrap();
        let b = m.create("B".into(), "/tmp".into());
        assert!(m.select(a));
        assert_eq!(m.active().unwrap().active_pane().unwrap().active_tab, tab);
        m.cycle(1);
        assert_eq!(m.active_workspace, Some(b));
        assert!(m.rename(b, "New name".into()));
        assert!(m.close(b));
        assert_eq!(m.active_workspace, Some(a));
        m.validate().unwrap();
        assert!(!m.select(Uuid::new_v4()));
        assert!(m.close(a));
        m.validate().unwrap();
    }
    #[test]
    fn validates_layout_and_terminal_identity() {
        let mut m = WorkspaceManager::default();
        m.create("A".into(), "/tmp".into());
        m.active_mut().unwrap().split_focused_pane_right();
        m.validate().unwrap();
        let w = m.active_mut().unwrap();
        w.panes[1].tabs[0].id = w.panes[0].tabs[0].id;
        assert!(m.validate().is_err());
    }
    #[test]
    fn reorder_workspaces_preserves_identity_selection_and_valid_order() {
        let mut manager = WorkspaceManager::default();
        let a = manager.create("A".into(), "/tmp".into());
        let b = manager.create("B".into(), "/tmp".into());
        let c = manager.create("C".into(), "/tmp".into());
        manager.select(b);
        let terminals = manager
            .workspaces
            .iter()
            .flat_map(|w| w.panes.iter().map(|p| p.active_tab))
            .collect::<HashSet<_>>();
        assert!(manager.reorder(a, c, true));
        assert_eq!(
            manager.workspaces.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![b, c, a]
        );
        assert!(manager.reorder(a, b, false));
        assert_eq!(
            manager.workspaces.iter().map(|w| w.id).collect::<Vec<_>>(),
            vec![a, b, c]
        );
        assert!(!manager.reorder(a, b, false));
        assert!(!manager.reorder(a, a, true));
        assert!(!manager.reorder(Uuid::new_v4(), c, true));
        assert!(!manager.reorder(a, Uuid::new_v4(), false));
        assert_eq!(manager.active_workspace, Some(b));
        assert_eq!(
            manager
                .workspaces
                .iter()
                .flat_map(|w| w.panes.iter().map(|p| p.active_tab))
                .collect::<HashSet<_>>(),
            terminals
        );
        manager.validate().unwrap();
    }
}
