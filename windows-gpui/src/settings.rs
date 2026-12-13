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

/// How light the Light appearance is: Soft (softer grays) or Bright (near white pages).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum LightStyle {
    #[serde(alias = "Standard")]
    Soft,
    #[default]
    #[serde(alias = "Lighter")]
    Bright,
}

/// How dark the Dark appearance is: Soft (mid grays, dark cards) or Deep (near black).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum DarkStyle {
    #[serde(alias = "Standard")]
    Soft,
    #[default]
    #[serde(alias = "Darker")]
    Deep,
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

/// The panes of the Settings window, in their order.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum SettingsTab {
    #[default]
    General,
    Appearance,
    Sidebar,
    Board,
    Data,
    Icon,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 6] =
        [SettingsTab::General, SettingsTab::Appearance, SettingsTab::Sidebar, SettingsTab::Board, SettingsTab::Data, SettingsTab::Icon];

    pub fn title(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Appearance => "Appearance",
            SettingsTab::Sidebar => "Sidebar",
            SettingsTab::Board => "Board",
            SettingsTab::Data => "Data",
            SettingsTab::Icon => "Icon",
        }
    }
}

/// The page frame when the window is maximized or full screen.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum FullScreenFrame {
    #[default]
    Keep,
    Hide,
}

/// Where a project's theme colors show.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum ThemeTint {
    #[default]
    Window,
    Sidebar,
    Off,
}

/// The Kanban board split into rows: one per module, priority or label.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum Swimlanes {
    #[default]
    None,
    Module,
    Priority,
    Label,
}

impl Swimlanes {
    pub fn name(self) -> &'static str {
        match self {
            Swimlanes::None => "None",
            Swimlanes::Module => "Module",
            Swimlanes::Priority => "Priority",
            Swimlanes::Label => "Label",
        }
    }
}

/// How far back Done lanes go.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum DoneWindow {
    Week,
    #[default]
    Month,
    All,
}

impl DoneWindow {
    /// Done work items completed before this moment (ms) stay off the board.
    pub fn cutoff_ms(self) -> Option<i64> {
        let days = match self {
            DoneWindow::Week => 7,
            DoneWindow::Month => 30,
            DoneWindow::All => return None,
        };
        Some(jiff::Timestamp::now().as_millisecond() - days * 86_400_000)
    }
}

/// The app icon's drawing, as in the Mac and WinUI apps.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
pub enum AppIconStyle {
    #[default]
    Columns,
    Roadmap,
    Check,
    Stack,
    Cycle,
    Forward,
    Modules,
    Progress,
    Checklist,
    Focus,
}

impl AppIconStyle {
    pub const ALL: [AppIconStyle; 10] = [
        AppIconStyle::Columns,
        AppIconStyle::Roadmap,
        AppIconStyle::Check,
        AppIconStyle::Stack,
        AppIconStyle::Cycle,
        AppIconStyle::Forward,
        AppIconStyle::Modules,
        AppIconStyle::Progress,
        AppIconStyle::Checklist,
        AppIconStyle::Focus,
    ];

    pub fn title(self) -> &'static str {
        match self {
            AppIconStyle::Columns => "Columns",
            AppIconStyle::Roadmap => "Roadmap",
            AppIconStyle::Check => "Check",
            AppIconStyle::Stack => "Stack",
            AppIconStyle::Cycle => "Cycle",
            AppIconStyle::Forward => "Forward",
            AppIconStyle::Modules => "Modules",
            AppIconStyle::Progress => "Progress",
            AppIconStyle::Checklist => "Checklist",
            AppIconStyle::Focus => "Focus",
        }
    }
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
    /// Cards show their type icon and ID (WEB-12) on top.
    pub card_key: bool,
    /// The work item panel shows the linked commit's date (Ctrl+Alt+D).
    pub show_commit_date: bool,
    pub last_project: Option<String>,
    pub page: Page,
    pub collapsed: Vec<String>,
    /// Each project's last view, by project id.
    pub project_views: std::collections::HashMap<String, ProjectView>,
    pub sidebar_width: f32,
    pub panel_width: f32,
    /// The Settings window opens on the pane it was left on.
    pub settings_tab: SettingsTab,
    /// Delete asks first.
    pub confirm_deletes: bool,
    /// The page frame: its width and the page's corner radius, in pixels.
    pub frame_width: f32,
    pub page_corners: f32,
    pub frame_full_screen: FullScreenFrame,
    /// Grain on the frame and the page's background (not on lanes, cards or buttons).
    pub page_grain: bool,
    /// The look of each appearance; with System, the one in use follows Windows.
    pub light_style: LightStyle,
    pub dark_style: DarkStyle,
    /// With the sidebar hidden, pointing at the window's left edge slides it in.
    pub sidebar_peek: bool,
    pub theme_tint: ThemeTint,
    /// Shift+wheel or a sideways swipe over the sidebar goes to the next or previous project.
    pub scroll_projects: bool,
    /// The sidebar lists the project's modules and labels.
    pub sidebar_sections: bool,
    pub done_window: DoneWindow,
    pub swimlanes: Swimlanes,
    /// Done work items' titles are struck through (else only grayed).
    pub strike_done: bool,
    pub auto_backup: bool,
    pub app_icon: AppIconStyle,
    /// The icon's tile: white (false) or black (true).
    pub app_icon_dark: bool,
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
            card_key: true,
            show_commit_date: true,
            last_project: None,
            page: Page::Home,
            collapsed: Vec::new(),
            project_views: Default::default(),
            sidebar_width: 250.0,
            panel_width: 400.0,
            settings_tab: SettingsTab::General,
            confirm_deletes: true,
            frame_width: 8.0,
            page_corners: 12.0,
            frame_full_screen: FullScreenFrame::Keep,
            page_grain: false,
            light_style: LightStyle::Bright,
            dark_style: DarkStyle::Deep,
            sidebar_peek: true,
            theme_tint: ThemeTint::Window,
            scroll_projects: true,
            sidebar_sections: true,
            done_window: DoneWindow::Month,
            swimlanes: Swimlanes::None,
            strike_done: true,
            auto_backup: true,
            app_icon: AppIconStyle::Columns,
            app_icon_dark: false,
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
