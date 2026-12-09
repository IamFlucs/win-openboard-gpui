//! Window settings, kept in `settings.json` next to the data file.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// Animations: as Windows says (Accessibility → Visual effects → Animation effects), or always or
/// never whatever it says.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Motion {
    #[default]
    System,
    On,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Page {
    #[default]
    Home,
    Overview,
    Items,
    Modules,
    Labels,
    Archived,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Overview => "Overview",
            Page::Items => "Board",
            Page::Modules => "Modules",
            Page::Labels => "Labels",
            Page::Archived => "Archived",
        }
    }
}

/// Where a project was left: its page and the label or module it was filtered by, to come back to
/// when the project is opened again.
#[derive(Clone, PartialEq, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct ProjectView {
    pub page: Page,
    pub labels: Vec<String>,
    pub module: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub motion: Motion,
    pub show_backlog: bool,
    pub new_task_top: bool,
    pub compact: bool,
    pub list_view: bool,
    pub show_sidebar: bool,
    pub show_frame: bool,
    pub card_labels: bool,
    pub card_module: bool,
    pub card_due: bool,
    pub card_priority: bool,
    pub last_project: Option<String>,
    pub page: Page,
    pub collapsed: Vec<String>,
    /// Each project's last view, by project id.
    pub project_views: std::collections::HashMap<String, ProjectView>,
    pub sidebar_width: f32,
    pub panel_width: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            appearance: Appearance::System,
            motion: Motion::System,
            show_backlog: true,
            new_task_top: false,
            compact: false,
            list_view: false,
            show_sidebar: true,
            show_frame: true,
            card_labels: true,
            card_module: true,
            card_due: true,
            card_priority: true,
            last_project: None,
            page: Page::Home,
            collapsed: Vec::new(),
            project_views: Default::default(),
            sidebar_width: 250.0,
            panel_width: 400.0,
        }
    }
}

impl Settings {
    pub fn path(store_path: &Path) -> PathBuf {
        store_path.with_file_name("settings.json")
    }

    pub fn load(store_path: &Path) -> Settings {
        std::fs::read_to_string(Self::path(store_path))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, store_path: &Path) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(store_path), json);
        }
    }
}
