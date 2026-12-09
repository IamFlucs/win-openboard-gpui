//! The window's state, every call into the store, commands and shortcuts, and the root layout.
//! The pieces of the window live in `sidebar.rs`, `pages.rs`, `board.rs` and `panel.rs`; what
//! opens over it in `dialogs.rs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::calendar::Date as PickerDate;
use gpui_kit::component::date_picker::{DatePickerEvent, DatePickerState};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{Theme, ThemeMode, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use openboard_core::{
    CoreError, ImportMode, PinKind, Priority, Project, ProjectStore, TaskChange, TaskItem, TaskKind, TaskStatus,
};

use crate::data::Data;
use crate::dialogs;
use crate::settings::{Appearance, Motion, Page, ProjectView, Settings};
use crate::theme::{self, Palette};
use crate::util;

actions!(
    openboard,
    [
        Search,
        NewTask,
        NewProject,
        OpenSettings,
        ExportAll,
        ExportProject,
        Import,
        NextProject,
        PrevProject,
        ProjectSettings,
        GoHome,
        GoProject1,
        GoProject2,
        GoProject3,
        GoProject4,
        GoProject5,
        GoProject6,
        GoProject7,
        GoProject8,
        GoProject9,
        ToggleSidebar,
        ToggleView,
        NextLane,
        PrevLane,
        MarkDone,
        RenameTask,
        ArchiveTask,
        DeleteTask,
        Deselect,
        Quit,
        ChangeIcon,
        RenameProject,
        EditTheme,
        NewModule,
        ManageProjects,
        ArchiveProject,
        AllProjects,
        TogglePageFrame,
        TabOverview,
        TabBoard,
        TabModules,
        TabLabels,
        Bold,
        Italic,
        OpenTask,
        GoBack,
        GoForward,
    ]
);

/// The shortcuts, matched to the Mac app's (`AppCommands.swift`): ⌘ is Ctrl, and ⌥⌘ and ⌃⌘ are
/// Ctrl+Alt; ⌃1…9 (go to a project) is Alt+1…9. `SHORTCUTS.md` lists them; keep it in step.
/// Those that act on the selected work item are skipped while typing (see `typing`).
pub fn key_bindings() -> Vec<KeyBinding> {
    let c = Some("OpenBoard");
    vec![
        // File
        KeyBinding::new("ctrl-n", NewTask, c),
        KeyBinding::new("ctrl-shift-n", NewProject, c),
        KeyBinding::new("ctrl-shift-i", Import, c),
        KeyBinding::new("ctrl-shift-e", ExportAll, c),
        KeyBinding::new("ctrl-,", OpenSettings, c),
        KeyBinding::new("ctrl-q", Quit, None),
        // Project
        KeyBinding::new("ctrl-alt-i", ChangeIcon, c),
        KeyBinding::new("ctrl-alt-r", RenameProject, c),
        KeyBinding::new("ctrl-shift-t", EditTheme, c),
        KeyBinding::new("ctrl-alt-,", ProjectSettings, c),
        KeyBinding::new("ctrl-alt-m", NewModule, c),
        KeyBinding::new("ctrl-alt-e", ExportProject, c),
        KeyBinding::new("ctrl-alt-p", ManageProjects, c),
        KeyBinding::new("ctrl-alt-a", ArchiveProject, c),
        // View
        KeyBinding::new("ctrl-k", Search, c),
        KeyBinding::new("ctrl-0", GoHome, c),
        KeyBinding::new("ctrl-1", TabOverview, c),
        KeyBinding::new("ctrl-2", TabBoard, c),
        KeyBinding::new("ctrl-3", TabModules, c),
        KeyBinding::new("ctrl-4", TabLabels, c),
        KeyBinding::new("ctrl-alt-right", NextProject, c),
        KeyBinding::new("ctrl-alt-left", PrevProject, c),
        KeyBinding::new("ctrl-right", NextProject, c),
        KeyBinding::new("ctrl-left", PrevProject, c),
        KeyBinding::new("ctrl-p", AllProjects, c),
        KeyBinding::new("alt-1", GoProject1, c),
        KeyBinding::new("alt-2", GoProject2, c),
        KeyBinding::new("alt-3", GoProject3, c),
        KeyBinding::new("alt-4", GoProject4, c),
        KeyBinding::new("alt-5", GoProject5, c),
        KeyBinding::new("alt-6", GoProject6, c),
        KeyBinding::new("alt-7", GoProject7, c),
        KeyBinding::new("alt-8", GoProject8, c),
        KeyBinding::new("alt-9", GoProject9, c),
        KeyBinding::new("ctrl-alt-f", TogglePageFrame, c),
        KeyBinding::new("ctrl-s", ToggleSidebar, c),
        KeyBinding::new("ctrl-l", ToggleView, c),
        // Task
        KeyBinding::new("ctrl-o", OpenTask, c),
        KeyBinding::new("ctrl-shift-r", RenameTask, c),
        KeyBinding::new("f2", RenameTask, c),
        KeyBinding::new("ctrl-]", NextLane, c),
        KeyBinding::new("ctrl-[", PrevLane, c),
        KeyBinding::new("ctrl-enter", MarkDone, c),
        KeyBinding::new("ctrl-shift-a", ArchiveTask, c),
        KeyBinding::new("delete", DeleteTask, c),
        KeyBinding::new("escape", Deselect, c),
        // Notes (Markdown)
        // Back and forward through the pages seen, like a browser (also the mouse thumb buttons).
        KeyBinding::new("alt-left", GoBack, c),
        KeyBinding::new("alt-right", GoForward, c),
        KeyBinding::new("ctrl-b", Bold, Some("NotesEditor")),
        KeyBinding::new("ctrl-i", Italic, Some("NotesEditor")),
    ]
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum PanelTab {
    Details,
    History,
}

/// A place in the window for Back and Forward: the project, its page, and the label or module it
/// is filtered by. Typed filter text and the other filters are not places.
#[derive(Clone, PartialEq)]
struct NavSpot {
    project: Option<String>,
    page: Page,
    labels: Vec<String>,
    module: Option<String>,
}

#[derive(Default, Clone)]
pub struct Filters {
    pub labels: Vec<String>,
    pub module: Option<String>,
    pub priority: Option<Priority>,
    pub kind: Option<TaskKind>,
    pub text: String,
}

impl Filters {
    pub fn active(&self) -> bool {
        !self.labels.is_empty()
            || self.module.is_some()
            || self.priority.is_some()
            || self.kind.is_some()
            || !self.text.trim().is_empty()
    }

    pub fn matches(&self, data: &Data, t: &TaskItem) -> bool {
        if !self.labels.is_empty() && !self.labels.iter().any(|l| t.label_ids.contains(l)) {
            return false;
        }
        if self.module.is_some() && t.module_id != self.module {
            return false;
        }
        if self.priority.is_some_and(|p| p != t.priority) || self.kind.is_some_and(|k| k != t.kind) {
            return false;
        }
        let text = self.text.trim().to_lowercase();
        text.is_empty()
            || text
                .split_whitespace()
                .all(|w| t.title.to_lowercase().contains(w) || data.key(t).to_lowercase().contains(w))
    }
}

#[derive(Clone)]
pub enum Command {
    NewTask,
    NewProject,
    Home,
    Settings,
    ExportAll,
    ExportProject,
    Import,
    ToggleSidebar,
    ToggleView,
    Page(Page),
    OpenProject(String),
    OpenTask(String),
    OpenModule(String, String),
    ProjectSettings,
    Appearance(Appearance),
}

/// A work item card being dragged on the board.
#[derive(Clone)]
pub struct DraggedCard {
    pub task_id: String,
    pub width: Pixels,
}

/// Where the dragged card would land: lane, slot among the lane's other cards, and the y of the gap.
#[derive(Clone, PartialEq)]
pub struct DropTarget {
    pub task_id: String,
    pub lane_id: String,
    pub index: usize,
    pub line_y: Pixels,
}

/// The sidebar's or the task panel's edge being dragged.
#[derive(Clone, Copy)]
pub enum Resize {
    Sidebar,
    Panel,
}

/// Nothing to show: the drag preview of an edge.
pub struct Empty;
impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Every retained text field of the window.
pub struct Inputs {
    pub filter: Entity<InputState>,
    pub inline_task: Entity<InputState>,
    pub new_lane: Entity<InputState>,
    pub rename_lane: Entity<InputState>,
    pub overview_notes: Entity<TextareaState>,
    pub module_name: Entity<InputState>,
    pub module_desc: Entity<InputState>,
    pub edit_module_name: Entity<InputState>,
    pub edit_module_desc: Entity<InputState>,
    pub label_name: Entity<InputState>,
    pub edit_label: Entity<InputState>,
    pub title: Entity<TextareaState>,
    pub notes: Entity<crate::notes::NotesEditor>,
    pub due: Entity<DatePickerState>,
}

/// A label lifted for reordering: the order while it moves, the pointer's height, and where on the
/// row it was grabbed.
pub struct LabelDrag {
    pub id: String,
    pub order: Vec<String>,
    pub y: Pixels,
    pub grab: Pixels,
}

pub struct OpenBoard {
    pub store: Arc<ProjectStore>,
    pub store_path: PathBuf,
    pub data: Rc<Data>,
    version: i64,
    pub dirty: bool,
    pub settings: Settings,
    saved_settings: Settings,
    applied_appearance: Option<(Appearance, bool)>,
    applied_motion: Option<Motion>,
    pub project: Option<String>,
    pub page: Page,
    pub selected: Option<String>,
    pub tab: PanelTab,
    /// The tab the panel left and a count that restarts the tab slide on every switch.
    pub tab_switch: (PanelTab, usize),
    pub history: Vec<TaskChange>,
    pub filters: Filters,
    pub focus: FocusHandle,
    pub inputs: Inputs,
    /// The selected work item's title or notes changed and aren't saved yet.
    pub title_dirty: bool,
    pub notes_dirty: bool,
    /// The panel's open glass menu (status, type…), and the last one closed with when, so a click
    /// on its own button closes it instead of reopening it.
    pub panel_menu: Option<&'static str>,
    pub menu_closed: Option<(&'static str, std::time::Instant)>,
    save_task: Option<Task<()>>,
    /// The project whose notes the Overview field holds.
    pub overview_project: Option<String>,
    pub inline_lane: Option<String>,
    pub adding_lane: bool,
    pub renaming_lane: Option<String>,
    pub editing_module: Option<String>,
    pub editing_label: Option<String>,
    pub new_label_color: String,
    pub drop: Option<DropTarget>,
    /// The board's sideways scroll, so Shift+wheel can move it from over a lane.
    pub board_scroll: ScrollHandle,
    pub card_bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    pending_toast: Option<(String, bool)>,
    test_view: Option<String>,
    /// The bottom bar's selection slide: from and to project index, and a count that restarts the
    /// animation on every change.
    pub slide: (usize, usize, usize),
    /// The project the sidebar showed before the last carousel move, and when it moved: its menus
    /// slide out while the new ones slide in.
    pub slide_prev: Option<(String, std::time::Instant)>,
    /// Where the window has been, for Back and Forward: the places left behind, the places gone
    /// back from, and the place shown at the last render.
    nav_back: Vec<NavSpot>,
    nav_forward: Vec<NavSpot>,
    nav_last: Option<NavSpot>,
    /// The sidebar and the task panel fold in and out: shown or not, and since when.
    sidebar_anim: (bool, Option<std::time::Instant>),
    panel_anim: (bool, Option<std::time::Instant>),
    /// The work item the panel showed last, drawn while the panel folds away.
    panel_last: Option<String>,
    /// A label pressed in the sidebar and where (moving it a little starts dragging it).
    pub label_press: Option<(String, Pixels)>,
    pub label_drag: Option<LabelDrag>,
    /// Where the sidebar's label rows start, measured each frame.
    pub label_top: Rc<std::cell::Cell<Pixels>>,
    /// Rows the lifted label just passed, with the offset each slides in from, and a count that
    /// restarts their animation.
    pub label_shift: (HashMap<String, f32>, usize),
    /// The click that ends a label drag doesn't also open the label.
    pub label_click_eaten: bool,
    /// The open theme editor (Ctrl+Shift+T), whose draft the window shows live.
    pub theme_editor: Option<crate::theme_editor::ThemeEditor>,
    blur_applied: bool,
    _subscriptions: Vec<Subscription>,
    _poll: Task<()>,
}

impl OpenBoard {
    pub fn new(store: Arc<ProjectStore>, store_path: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let inputs = Inputs {
            filter: input("Filter", window, cx),
            inline_task: input("Title, then Enter", window, cx),
            new_lane: input("Lane name, then Enter", window, cx),
            rename_lane: input("Lane name", window, cx),
            overview_notes: cx.new(|cx| {
                TextareaState::new(window, cx).placeholder("No description yet.").auto_grow(1, 12)
            }),
            module_name: input("New module name", window, cx),
            module_desc: input("Description (optional)", window, cx),
            edit_module_name: input("Name", window, cx),
            edit_module_desc: input("Description", window, cx),
            label_name: input("New label name", window, cx),
            edit_label: input("Label name", window, cx),
            title: cx.new(|cx| TextareaState::new(window, cx).placeholder("Title").auto_grow(1, 6)),
            notes: cx.new(|cx| crate::notes::NotesEditor::new(window, cx)),
            due: cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d")),
        };
        let subscriptions = Self::subscribe(&inputs, window, cx);
        let settings = Settings::load(&store_path);
        let settings_show_sidebar = settings.show_sidebar;
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| this.poll(cx));
                if alive.is_err() {
                    break;
                }
            }
        });
        let mut app = OpenBoard {
            store,
            store_path,
            data: Rc::new(Data::default()),
            version: 0,
            dirty: false,
            saved_settings: settings.clone(),
            applied_motion: None,
            settings,
            applied_appearance: None,
            project: None,
            page: Page::Home,
            selected: None,
            tab: PanelTab::Details,
            tab_switch: (PanelTab::Details, 0),
            history: Vec::new(),
            filters: Filters::default(),
            focus: cx.focus_handle(),
            inputs,
            title_dirty: false,
            notes_dirty: false,
            panel_menu: None,
            menu_closed: None,
            save_task: None,
            overview_project: None,
            inline_lane: None,
            adding_lane: false,
            renaming_lane: None,
            editing_module: None,
            editing_label: None,
            new_label_color: "blue".into(),
            drop: None,
            board_scroll: ScrollHandle::new(),
            card_bounds: Rc::default(),
            pending_toast: None,
            test_view: std::env::var("OPENBOARD_TEST_VIEW").ok(),
            slide: (0, 0, 0),
            slide_prev: None,
            nav_back: Vec::new(),
            nav_forward: Vec::new(),
            nav_last: None,
            sidebar_anim: (settings_show_sidebar, None),
            panel_anim: (false, None),
            panel_last: None,
            label_press: None,
            label_drag: None,
            label_top: Rc::new(std::cell::Cell::new(px(0.))),
            label_shift: (HashMap::new(), 0),
            label_click_eaten: false,
            theme_editor: None,
            blur_applied: false,
            _subscriptions: subscriptions,
            _poll: poll,
        };
        app.reload(window, cx);
        app.page = app.settings.page;
        app.project = app
            .settings
            .last_project
            .clone()
            .filter(|id| app.data.project(id).is_some())
            .or_else(|| app.data.projects.first().map(|p| p.id.clone()));
        if app.project.is_none() {
            app.page = Page::Home;
        } else if app.page == Page::Home {
            app.page = Page::Overview;
        }
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.settings.appearance == Appearance::System {
                this.applied_appearance = None;
                this.apply_appearance(window, cx);
            }
        })
        .detach();
        app.focus.focus(window, cx);
        app
    }

    /// What each text field does when it changes, gets Enter, or loses focus.
    fn subscribe(inputs: &Inputs, window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        vec![
            cx.subscribe_in(&inputs.filter, window, |this, state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.filters.text = state.read(cx).value().to_string();
                    cx.notify();
                }
            }),
            cx.subscribe_in(&inputs.inline_task, window, |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let title = state.read(cx).value().trim().to_string();
                    if let (Some(lane), false) = (this.inline_lane.clone(), title.is_empty()) {
                        let top = this.settings.new_task_top;
                        this.exec(cx, |s| s.create_task(lane, title, top));
                        state.update(cx, |s, cx| s.set_value("", window, cx));
                    }
                }
                InputEvent::Blur => {
                    if state.read(cx).value().trim().is_empty() {
                        this.inline_lane = None;
                        cx.notify();
                    }
                }
                _ => {}
            }),
            cx.subscribe_in(&inputs.new_lane, window, |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let name = state.read(cx).value().trim().to_string();
                    if let (Some(pid), false) = (this.project.clone(), name.is_empty()) {
                        this.exec(cx, |s| s.create_lane(pid, name, TaskStatus::Todo));
                    }
                    this.adding_lane = false;
                    state.update(cx, |s, cx| s.set_value("", window, cx));
                    this.focus.focus(window, cx);
                }
                InputEvent::Blur => {
                    this.adding_lane = false;
                    cx.notify();
                }
                _ => {}
            }),
            cx.subscribe_in(&inputs.rename_lane, window, |this, state, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let name = state.read(cx).value().trim().to_string();
                    if let (Some(id), false) = (this.renaming_lane.take(), name.is_empty()) {
                        this.exec(cx, |s| s.rename_lane(id, name));
                    }
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.focus.focus(window, cx);
                    }
                    cx.notify();
                }
            }),
            cx.subscribe_in(&inputs.overview_notes, window, |this, state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Blur) {
                    let notes = state.read(cx).value().to_string();
                    if let Some(p) = this.overview_project.as_ref().and_then(|id| this.data.project(id)).cloned() {
                        if p.notes != notes {
                            this.exec(cx, |s| s.update_project(Project { notes, ..p }));
                        }
                    }
                }
            }),
            cx.subscribe_in(&inputs.module_name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_module(window, cx);
                }
            }),
            cx.subscribe_in(&inputs.label_name, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_label(window, cx);
                }
            }),
            cx.subscribe_in(&inputs.edit_label, window, |this, state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let name = state.read(cx).value().trim().to_string();
                    let label = this.editing_label.take().and_then(|id| {
                        this.data.labels.values().flatten().find(|l| l.id == id).cloned()
                    });
                    if let Some(l) = label.filter(|l| !name.is_empty() && name != l.name) {
                        this.exec(cx, |s| s.update_label(openboard_core::TaskLabel { name, ..l }));
                    }
                    cx.notify();
                }
            }),
            cx.subscribe_in(&inputs.title, window, |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let value = state.read(cx).value();
                    if value.contains(['\r', '\n']) {
                        // Enter saves instead of adding a line.
                        let clean = value.replace(['\r', '\n'], "");
                        state.update(cx, |s, cx| s.set_value(clean, window, cx));
                        this.title_dirty = true;
                        this.flush_editor(cx);
                        this.focus.focus(window, cx);
                    } else {
                        this.title_dirty = true;
                        this.schedule_save(window, cx);
                    }
                }
                InputEvent::Blur => this.flush_editor(cx),
                _ => {}
            }),
            cx.subscribe_in(&inputs.notes, window, |this, _, event: &crate::notes::NotesEvent, window, cx| match event {
                crate::notes::NotesEvent::Change => {
                    this.notes_dirty = true;
                    this.schedule_save(window, cx);
                }
                crate::notes::NotesEvent::ExitUp => {
                    this.inputs.title.update(cx, |s, cx| {
                        s.focus(window, cx);
                        let end = s.value().len();
                        s.set_selected_range(end..end, cx);
                    });
                }
                crate::notes::NotesEvent::Blur => {
                    // Esc leaves the notes: the board takes the keyboard back.
                    if window.focused(cx).is_none() {
                        this.focus.focus(window, cx);
                    }
                    this.flush_editor(cx)
                }
            }),
            // Tab, or Down at the end of the title, goes on to the notes.
            {
                let view = cx.entity().downgrade();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let _ = view.update(cx, |this, cx| {
                        let k = &event.keystroke;
                        let title = this.inputs.title.read(cx);
                        if !title.focus_handle(cx).is_focused(window) || k.modifiers.control || k.modifiers.alt || k.modifiers.shift {
                            return;
                        }
                        let at_end = title.cursor() == title.value().len();
                        if k.key == "tab" || (k.key == "down" && at_end) {
                            this.inputs.notes.update(cx, |n, cx| n.focus_start(window, cx));
                            cx.stop_propagation();
                        }
                    });
                })
            },
            cx.subscribe_in(&inputs.due, window, |this, _, event: &DatePickerEvent, _, cx| {
                let DatePickerEvent::Change(value) = event;
                let due = value.date().start().map(util::date_string);
                if let Some(task) = this.selected_task().filter(|t| t.due_date != due) {
                    this.update_task(TaskItem { due_date: due, ..task }, cx);
                }
            }),
        ]
    }

    // ----- Store -----

    /// Runs one store call; a failure shows as a message instead of stopping anything.
    pub fn exec<T>(&mut self, cx: &mut Context<Self>, call: impl FnOnce(&ProjectStore) -> Result<T, CoreError>) -> Option<T> {
        match call(&self.store) {
            Ok(value) => {
                self.dirty = true;
                cx.notify();
                Some(value)
            }
            Err(error) => {
                self.error(error.to_string(), cx);
                None
            }
        }
    }

    pub fn error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.pending_toast = Some((message.into(), true));
        cx.notify();
    }

    pub fn info(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.pending_toast = Some((message.into(), false));
        cx.notify();
    }

    /// Loads everything again and brings the open work item's fields up to date.
    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match Data::load(&self.store) {
            Ok(data) => self.data = Rc::new(data),
            Err(e) => self.error(e.to_string(), cx),
        }
        self.version = self.store.data_version().unwrap_or(self.version);
        self.dirty = false;
        if let Some(p) = &self.project {
            if self.data.project(p).is_none() {
                self.project = self.data.projects.first().map(|p| p.id.clone());
                if self.project.is_none() {
                    self.page = Page::Home;
                }
            }
        }
        match self.selected_task() {
            Some(task) => {
                self.history = self.store.task_history(task.id.clone()).unwrap_or_default();
                self.history.reverse();
                if !self.title_dirty && self.inputs.title.read(cx).value() != task.title {
                    self.inputs.title.update(cx, |s, cx| s.set_value(task.title.clone(), window, cx));
                }
                if !self.notes_dirty && self.inputs.notes.read(cx).value() != task.notes {
                    self.inputs.notes.update(cx, |s, cx| s.set_value(task.notes.clone(), cx));
                }
                self.set_due_field(&task, window, cx);
            }
            None => {
                self.selected = None;
                self.title_dirty = false;
                self.notes_dirty = false;
            }
        }
        cx.notify();
    }

    /// Another program (the `openboard-cli` agent command) may write the same file: check
    /// SQLite's data_version once a second and reload when it moved.
    fn poll(&mut self, cx: &mut Context<Self>) {
        if let Ok(v) = self.store.data_version() {
            if v != self.version {
                self.dirty = true;
                cx.notify();
            }
        }
    }

    // ----- Navigation and selection -----

    /// The project whose theme the window shows: none on Home, the theme editor's draft while open.
    pub fn shown_project(&self) -> Option<Project> {
        if self.page == Page::Home { None } else { self.theme_preview(self.current_project()) }
    }

    pub fn current_project(&self) -> Option<Project> {
        self.project.as_ref().and_then(|id| self.data.project(id).cloned())
    }

    pub fn selected_task(&self) -> Option<TaskItem> {
        self.selected.as_ref().and_then(|id| self.data.task(id)).cloned()
    }

    fn nav_spot(&self) -> NavSpot {
        NavSpot { project: self.project.clone(), page: self.page, labels: self.filters.labels.clone(), module: self.filters.module.clone() }
    }

    /// Notes a move to a new place: the old one goes on the Back list and Forward is cleared.
    fn track_nav(&mut self) {
        let now = self.nav_spot();
        if let Some(last) = self.nav_last.take()
            && last != now
        {
            self.nav_back.push(last);
            if self.nav_back.len() > 100 {
                self.nav_back.remove(0);
            }
            self.nav_forward.clear();
        }
        self.nav_last = Some(now);
    }

    /// Back (or Forward) to the place before (or after) this one.
    fn go_nav(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.track_nav();
        let target = if back { self.nav_back.pop() } else { self.nav_forward.pop() };
        let Some(spot) = target else { return };
        let here = self.nav_spot();
        if back { self.nav_forward.push(here) } else { self.nav_back.push(here) }
        // A project deleted since then is skipped.
        if let Some(id) = &spot.project
            && self.data.projects.iter().any(|p| &p.id == id)
            && self.project.as_deref() != Some(id.as_str())
        {
            self.open_project(id, window, cx);
        }
        self.page = spot.page;
        self.filters.labels = spot.labels;
        self.filters.module = spot.module;
        self.nav_last = Some(self.nav_spot());
        cx.notify();
    }

    pub fn open_project(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let index = |p: Option<&str>| p.and_then(|p| self.data.projects.iter().position(|x| x.id == p));
        if let (Some(from), Some(to)) = (index(self.project.as_deref()), index(Some(id)))
            && from != to
        {
            self.slide = (from, to, self.slide.2 + 1);
            self.slide_prev = self.project.clone().map(|p| (p, std::time::Instant::now()));
        }
        if self.project.as_deref() != Some(id) {
            // Leave this project's view for next time, and come back to the other's.
            if let Some(old) = self.project.clone()
                && self.page != Page::Home
            {
                let view = ProjectView { page: self.page, labels: self.filters.labels.clone(), module: self.filters.module.clone() };
                self.settings.project_views.insert(old, view);
            }
            let view = self.settings.project_views.get(id).cloned().unwrap_or(ProjectView { page: Page::Items, ..Default::default() });
            // A label or module deleted since then no longer filters.
            let labels = view.labels.into_iter().filter(|l| self.data.labels(id).iter().any(|x| x.id == *l)).collect();
            let module = view.module.filter(|m| self.data.module(id, m).is_some());
            self.filters = Filters { labels, module, ..Default::default() };
            self.page = if view.page == Page::Home { Page::Items } else { view.page };
            self.inputs.filter.update(cx, |s, cx| s.set_value("", window, cx));
            self.select(None, window, cx);
        }
        self.project = Some(id.to_string());
        if self.page == Page::Home {
            self.page = Page::Items;
        }
        cx.notify();
    }

    pub fn step_project(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.data.projects.iter().map(|p| p.id.clone()).collect();
        if ids.is_empty() {
            return;
        }
        // No wrapping: the selection slides toward the end the arrow points at and stops there.
        let i = self.project.as_ref().and_then(|p| ids.iter().position(|x| x == p)).unwrap_or(0) as i32;
        let next = (i + delta).clamp(0, ids.len() as i32 - 1) as usize;
        self.open_project(&ids[next], window, cx);
    }

    pub fn set_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == Page::Home || self.project.is_some() {
            self.page = page;
        }
        cx.notify();
    }

    pub fn select(&mut self, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        self.selected = id.clone();
        self.tab = PanelTab::Details;
        self.title_dirty = false;
        self.notes_dirty = false;
        self.panel_menu = None;
        self.history.clear();
        if let Some(task) = self.selected_task() {
            self.inputs.title.update(cx, |s, cx| s.set_value(task.title.clone(), window, cx));
            self.inputs.notes.update(cx, |s, cx| s.set_value(task.notes.clone(), cx));
            self.set_due_field(&task, window, cx);
            self.history = self.store.task_history(task.id.clone()).unwrap_or_default();
            self.history.reverse();
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    fn set_due_field(&mut self, task: &TaskItem, window: &mut Window, cx: &mut Context<Self>) {
        let due = task.due_date.as_deref().and_then(util::parse_date);
        if self.inputs.due.read(cx).date().start() != due {
            self.inputs.due.update(cx, |s, cx| s.set_date(PickerDate::Single(due), window, cx));
        }
    }

    pub fn open_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.data.task(id).cloned() else { return };
        if self.project.as_deref() != Some(task.project_id.as_str()) {
            self.filters = Filters::default();
        }
        self.project = Some(task.project_id.clone());
        if task.archived_at.is_some() {
            self.page = Page::Archived;
        } else if self.page != Page::Items {
            self.page = Page::Items;
        }
        self.select(Some(task.id), window, cx);
    }

    /// Saves the title and notes 2 s after the last keystroke.
    pub(crate) fn schedule_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let _ = this.update(cx, |this, cx| this.flush_editor(cx));
        }));
        cx.notify();
    }

    pub fn flush_editor(&mut self, cx: &mut Context<Self>) {
        self.save_task = None;
        if !self.title_dirty && !self.notes_dirty {
            return;
        }
        let Some(task) = self.selected_task() else { return };
        let title = self.inputs.title.read(cx).value().trim().to_string();
        let notes = self.inputs.notes.read(cx).value().to_string();
        self.title_dirty = false;
        self.notes_dirty = false;
        if title.is_empty() {
            // An empty title isn't saved: the field gets the old one back on the next reload.
            self.dirty = true;
            cx.notify();
            return;
        }
        if title != task.title || notes != task.notes {
            self.exec(cx, |s| s.update_task(TaskItem { title, notes, ..task }));
        }
    }

    pub fn update_task(&mut self, task: TaskItem, cx: &mut Context<Self>) {
        self.exec(cx, |s| s.update_task(task));
    }

    /// The previous or next lane in board order (Ctrl+[ and Ctrl+]).
    pub fn shift_lane(&mut self, delta: i32, cx: &mut Context<Self>) {
        let Some(task) = self.selected_task() else { return };
        let lanes = self.data.lanes(&task.project_id).clone();
        let Some(i) = lanes.iter().position(|l| l.id == task.lane_id) else { return };
        let j = i as i32 + delta;
        if j < 0 || j >= lanes.len() as i32 {
            return;
        }
        let lane = lanes[j as usize].id.clone();
        self.exec(cx, |s| s.move_task(task.id, lane, 0));
    }

    pub fn mark_done(&mut self, cx: &mut Context<Self>) {
        let Some(task) = self.selected_task() else { return };
        let status = if task.status == TaskStatus::Done { TaskStatus::Todo } else { TaskStatus::Done };
        self.exec(cx, |s| s.set_task_status(task.id, status));
    }

    pub fn move_task(&mut self, id: String, lane: String, index: usize, cx: &mut Context<Self>) {
        self.exec(cx, |s| s.move_task(id, lane, index as u32));
    }

    pub fn toggle_pin(&mut self, kind: PinKind, item: &str, project: &str, cx: &mut Context<Self>) {
        let pinned = self.data.pins(project).iter().any(|p| p.item_id == item);
        let item = item.to_string();
        if pinned {
            self.exec(cx, |s| s.unpin_item(kind, item));
        } else {
            self.exec(cx, |s| s.pin_item(kind, item).map(|_| ()));
        }
    }

    pub fn copy_text(&self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    pub fn add_module(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.inputs.module_name.read(cx).value().trim().to_string();
        let desc = self.inputs.module_desc.read(cx).value().trim().to_string();
        let Some(pid) = self.project.clone() else { return };
        if name.is_empty() {
            return;
        }
        if self.exec(cx, |s| s.create_module(pid, name, desc)).is_some() {
            self.inputs.module_name.update(cx, |s, cx| s.set_value("", window, cx));
            self.inputs.module_desc.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    pub fn add_label(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.inputs.label_name.read(cx).value().trim().to_string();
        let Some(pid) = self.project.clone() else { return };
        if name.is_empty() {
            return;
        }
        let color = self.new_label_color.clone();
        if self.exec(cx, |s| s.create_label(pid, name, color)).is_some() {
            self.inputs.label_name.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    /// Shows a field in place and puts the caret in it.
    pub fn edit_field<S>(entity: &Entity<S>, value: &str, window: &mut Window, cx: &mut App)
    where
        S: FieldState,
    {
        let value = value.to_string();
        entity.update(cx, |s, cx| s.fill_and_focus(value, window, cx));
    }

    pub fn new_task_dialog(&mut self, lane: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let project = match self.current_project().or_else(|| self.data.projects.first().cloned()) {
            Some(p) => p,
            None => return dialogs::open_project(self, None, window, cx),
        };
        let module = self.filters.module.clone();
        dialogs::open_new_task(self, &project.id, lane, module, None, window, cx);
    }

    // ----- Commands (menus, shortcuts, Ctrl+K) -----

    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::NewTask => self.new_task_dialog(None, window, cx),
            Command::NewProject => dialogs::open_project(self, None, window, cx),
            Command::Home => {
                // Overview is the landing page; Home only greets a store with no projects.
                self.page = if self.project.is_some() { Page::Overview } else { Page::Home };
                self.select(None, window, cx);
            }
            Command::Settings => dialogs::open_settings(self, window, cx),
            Command::ExportAll => self.export(None, cx),
            Command::ExportProject => self.export(self.project.clone(), cx),
            Command::Import => self.import(window, cx),
            Command::ToggleSidebar => self.settings.show_sidebar = !self.settings.show_sidebar,
            Command::ToggleView => {
                self.settings.list_view = !self.settings.list_view;
                if self.project.is_some() {
                    self.page = Page::Items;
                }
            }
            Command::Page(page) => self.set_page(page, cx),
            Command::OpenProject(id) => {
                self.open_project(&id, window, cx);
                self.page = Page::Items;
            }
            Command::OpenTask(id) => self.open_task(&id, window, cx),
            Command::OpenModule(project, module) => {
                self.open_project(&project, window, cx);
                self.filters = Filters { module: Some(module), ..Default::default() };
                self.inputs.filter.update(cx, |s, cx| s.set_value("", window, cx));
                self.page = Page::Items;
            }
            Command::ProjectSettings => {
                if let Some(p) = self.current_project() {
                    dialogs::open_project(self, Some(p), window, cx);
                }
            }
            Command::Appearance(a) => self.settings.appearance = a,
        }
        cx.notify();
    }

    pub fn export(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        let (json, name) = match &project {
            Some(id) => {
                let key = self.data.project(id).map(|p| p.key.clone()).unwrap_or_default();
                (self.store.export_project_json(id.clone()), format!("OpenBoard-{key}-{}.json", util::today()))
            }
            None => (self.store.export_json(), format!("OpenBoard-{}.json", util::today())),
        };
        let json = match json {
            Ok(j) => j,
            Err(e) => return self.error(e.to_string(), cx),
        };
        let dir = std::env::var("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")).unwrap_or_default();
        let path = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else { return };
            let result = std::fs::write(&path, json);
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.info(format!("Exported to {}", path.display()), cx),
                Err(e) => this.error(e.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let read = std::fs::read_to_string(&path);
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = this.update_in(cx, |this, window, cx| match read {
                Ok(json) => dialogs::open_import(this, json, name, window, cx),
                Err(e) => this.error(e.to_string(), cx),
            });
        })
        .detach();
    }

    pub fn do_import(&mut self, json: String, mode: ImportMode, window: &mut Window, cx: &mut Context<Self>) {
        self.flush_editor(cx);
        if let Some(summary) = self.exec(cx, |s| s.import_json(json, mode)) {
            self.info(format!("Imported {} projects and {} work items.", summary.projects, summary.tasks), cx);
            self.reload(window, cx);
            if self.project.is_none() {
                self.project = self.data.projects.first().map(|p| p.id.clone());
            }
        }
    }

    pub fn confirm_delete_task(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(t) = self.data.task(id) {
            let (id, title) = (t.id.clone(), t.title.clone());
            dialogs::open_delete_task(self, id, title, window, cx);
        }
    }

    // ----- Shortcuts -----

    /// True while a text field has the keyboard.
    fn typing(window: &Window) -> bool {
        window.context_stack().iter().any(|c| c.contains("Input"))
    }

    fn go_project(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(p) = self.data.projects.get(i).map(|p| p.id.clone()) {
            self.open_project(&p, window, cx);
        }
    }

    fn on_task_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>, f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>)) {
        if Self::typing(window) || self.selected.is_none() {
            cx.propagate();
            return;
        }
        f(self, window, cx);
    }

    fn actions(&self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &Search, window, cx| dialogs::open_search(this, window, cx)))
            .on_action(cx.listener(|this, _: &NewTask, window, cx| this.run(Command::NewTask, window, cx)))
            .on_action(cx.listener(|this, _: &NewProject, window, cx| this.run(Command::NewProject, window, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.run(Command::Settings, window, cx)))
            .on_action(cx.listener(|this, _: &ExportAll, window, cx| this.run(Command::ExportAll, window, cx)))
            .on_action(cx.listener(|this, _: &ExportProject, window, cx| this.run(Command::ExportProject, window, cx)))
            .on_action(cx.listener(|this, _: &Import, window, cx| this.run(Command::Import, window, cx)))
            .on_action(cx.listener(|this, _: &NextProject, window, cx| {
                if Self::typing(window) {
                    return cx.propagate();
                }
                this.step_project(1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PrevProject, window, cx| {
                if Self::typing(window) {
                    return cx.propagate();
                }
                this.step_project(-1, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ProjectSettings, window, cx| this.run(Command::ProjectSettings, window, cx)))
            .on_action(cx.listener(|this, _: &GoHome, window, cx| this.run(Command::Home, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject1, window, cx| this.go_project(0, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject2, window, cx| this.go_project(1, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject3, window, cx| this.go_project(2, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject4, window, cx| this.go_project(3, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject5, window, cx| this.go_project(4, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject6, window, cx| this.go_project(5, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject7, window, cx| this.go_project(6, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject8, window, cx| this.go_project(7, window, cx)))
            .on_action(cx.listener(|this, _: &GoProject9, window, cx| this.go_project(8, window, cx)))
            .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
                if Self::typing(window) {
                    return cx.propagate();
                }
                this.run(Command::ToggleSidebar, window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleView, window, cx| {
                if Self::typing(window) {
                    return cx.propagate();
                }
                this.run(Command::ToggleView, window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextLane, window, cx| this.on_task_shortcut(window, cx, |t, _, cx| t.shift_lane(1, cx))))
            .on_action(cx.listener(|this, _: &PrevLane, window, cx| this.on_task_shortcut(window, cx, |t, _, cx| t.shift_lane(-1, cx))))
            .on_action(cx.listener(|this, _: &MarkDone, window, cx| this.on_task_shortcut(window, cx, |t, _, cx| t.mark_done(cx))))
            .on_action(cx.listener(|this, _: &RenameTask, window, cx| {
                this.on_task_shortcut(window, cx, |t, window, cx| {
                    t.inputs.title.update(cx, |s, cx| s.focus(window, cx));
                })
            }))
            .on_action(cx.listener(|this, _: &ArchiveTask, window, cx| {
                this.on_task_shortcut(window, cx, |t, _, cx| {
                    if let Some(id) = t.selected.clone() {
                        t.exec(cx, |s| s.archive_task(id));
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &DeleteTask, window, cx| {
                this.on_task_shortcut(window, cx, |t, window, cx| {
                    if let Some(id) = t.selected.clone() {
                        t.confirm_delete_task(&id, window, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &Deselect, window, cx| {
                if this.theme_editor.is_some() {
                    return this.close_theme_editor(cx);
                }
                if this.panel_menu.take().is_some() {
                    return cx.notify();
                }
                this.on_task_shortcut(window, cx, |t, window, cx| t.select(None, window, cx))
            }))
            .on_action(cx.listener(|this, _: &ChangeIcon, window, cx| this.run(Command::ProjectSettings, window, cx)))
            .on_action(cx.listener(|this, _: &RenameProject, window, cx| this.run(Command::ProjectSettings, window, cx)))
            .on_action(cx.listener(|this, _: &EditTheme, _, cx| this.toggle_theme_editor(None, cx)))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_nav(true, window, cx)))
            .on_action(cx.listener(|this, _: &GoForward, window, cx| this.go_nav(false, window, cx)))
            // The mouse's thumb buttons.
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(|this, _, window, cx| this.go_nav(true, window, cx)))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), cx.listener(|this, _, window, cx| this.go_nav(false, window, cx)))
            .on_action(cx.listener(|this, _: &NewModule, window, cx| {
                if this.project.is_some() {
                    this.page = Page::Modules;
                    let field = this.inputs.module_name.clone();
                    window.defer(cx, move |window, cx| field.update(cx, |s, cx| s.focus(window, cx)));
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &ManageProjects, window, cx| this.run(Command::Settings, window, cx)))
            .on_action(cx.listener(|this, _: &ArchiveProject, _, cx| {
                if let Some(id) = this.project.clone() {
                    this.exec(cx, |s| s.set_project_archived(id, true));
                }
            }))
            .on_action(cx.listener(|this, _: &AllProjects, window, cx| dialogs::open_search(this, window, cx)))
            .on_action(cx.listener(|this, _: &TogglePageFrame, _, cx| {
                this.settings.show_frame = !this.settings.show_frame;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &TabOverview, window, cx| this.run(Command::Page(Page::Overview), window, cx)))
            .on_action(cx.listener(|this, _: &TabBoard, window, cx| {
                // Like the sidebar's Board row: the whole board, no label or module filter.
                this.filters.labels.clear();
                this.filters.module = None;
                this.run(Command::Page(Page::Items), window, cx)
            }))
            .on_action(cx.listener(|this, _: &TabModules, window, cx| this.run(Command::Page(Page::Modules), window, cx)))
            .on_action(cx.listener(|this, _: &TabLabels, window, cx| this.run(Command::Page(Page::Labels), window, cx)))
            .on_action(cx.listener(|this, _: &OpenTask, window, cx| {
                this.on_task_shortcut(window, cx, |t, window, cx| {
                    if let Some(id) = t.selected.clone() {
                        dialogs::open_edit_task(t, &id, window, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &Quit, _, cx| {
                this.flush_editor(cx);
                this.settings.save(&this.store_path);
                cx.quit();
            }))
    }

    // ----- Appearance -----

    fn apply_motion(&mut self, cx: &mut Context<Self>) {
        use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
        if self.applied_motion == Some(self.settings.motion) {
            return;
        }
        self.applied_motion = Some(self.settings.motion);
        let preference = match self.settings.motion {
            Motion::System => ReduceMotionPreference::System,
            Motion::On => ReduceMotionPreference::Allow,
            Motion::Off => ReduceMotionPreference::Reduce,
        };
        set_reduce_motion_preference(preference, cx);
    }

    fn apply_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let system_dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        let key = (self.settings.appearance, system_dark);
        if self.applied_appearance == Some(key) {
            return;
        }
        self.applied_appearance = Some(key);
        let mode = match self.settings.appearance {
            Appearance::System => if system_dark { ThemeMode::Dark } else { ThemeMode::Light },
            Appearance::Light => ThemeMode::Light,
            Appearance::Dark => ThemeMode::Dark,
        };
        window.defer(cx, move |window, cx| {
            Theme::change(mode, Some(window), cx);
            if let Some(family) = theme::ui_font(cx) {
                Theme::global_mut(cx).font_family = family;
                window.refresh();
            }
        });
    }

    /// Test runs only: `OPENBOARD_TEST_VIEW` opens a view at start (items, list, task, overview,
    /// modules, labels, home, search, newtask, settings, project), optionally with `light`,
    /// `dark` and `pN` (the Nth project).
    fn run_test_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.test_view.take() else { return };
        for part in view.split(',') {
            match part {
                "items" => {
                    self.page = Page::Items;
                    self.settings.list_view = false;
                }
                "list" => {
                    self.page = Page::Items;
                    self.settings.list_view = true;
                }
                "overview" => self.page = Page::Overview,
                "modules" => self.page = Page::Modules,
                "labels" => self.page = Page::Labels,
                "home" => self.page = Page::Home,
                "task" => {
                    self.page = Page::Items;
                    self.settings.list_view = false;
                    let id = self.project.as_ref().and_then(|p| {
                        self.data.tasks(p).iter().find(|t| t.status == TaskStatus::Doing).map(|t| t.id.clone())
                    });
                    self.select(id, window, cx);
                }
                "search" => dialogs::open_search(self, window, cx),
                "newtask" => self.new_task_dialog(None, window, cx),
                "settings" => dialogs::open_settings(self, window, cx),
                "appearance" => dialogs::open_settings_at(self, true, window, cx),
                "theme" => self.toggle_theme_editor(None, cx),
                "newproject" => self.run(Command::NewProject, window, cx),
                "project" => self.run(Command::ProjectSettings, window, cx),
                "light" => self.settings.appearance = Appearance::Light,
                "dark" => self.settings.appearance = Appearance::Dark,
                other => {
                    if let Some(i) = other.strip_prefix('p').and_then(|n| n.parse::<usize>().ok()) {
                        if let Some(p) = self.data.projects.get(i).map(|p| p.id.clone()) {
                            self.project = Some(p);
                        }
                    }
                }
            }
        }
    }

    /// Saves the settings whenever they changed.
    fn keep_settings(&mut self) {
        self.settings.last_project = self.project.clone();
        self.settings.page = self.page;
        if self.settings != self.saved_settings {
            self.settings.save(&self.store_path);
            self.saved_settings = self.settings.clone();
        }
    }
}

/// `set_value` and `focus` on any retained text field.
pub trait FieldState: 'static + Sized {
    fn fill_and_focus(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>);
}

impl FieldState for InputState {
    fn fill_and_focus(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.set_value(value, window, cx);
        self.focus(window, cx);
    }
}

impl Render for OpenBoard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.test_view.is_some() {
            self.run_test_view(window, cx);
        }
        if self.dirty {
            self.reload(window, cx);
        }
        self.track_nav();
        self.apply_appearance(window, cx);
        self.apply_motion(cx);
        if !self.blur_applied {
            // The theme's transparency shows the desktop, blurred, through the window background.
            // gpui-kit's root paints the theme's opaque background over everything: clear it.
            window.set_background_appearance(WindowBackgroundAppearance::Blurred);
            window.defer(cx, |window, cx| {
                if let Some(Some(root)) = window.root::<gpui_kit::base::Root>() {
                    root.update(cx, |root, cx| {
                        root.style().background = Some(transparent_black().into());
                        cx.notify();
                    });
                }
            });
            self.blur_applied = true;
        }
        self.keep_settings();
        if let Some((message, is_error)) = self.pending_toast.take() {
            window.defer(cx, move |window, cx| {
                let note = if is_error { Notification::error(message) } else { Notification::info(message) };
                window.push_notification(note, cx);
            });
        }

        let palette = Palette::of(cx);
        let project = self.shown_project();
        // The window background follows the project's sidebar look (Auto, Light, Dark).
        let look = theme::sidebar_palette(project.as_ref(), cx);
        let frame = if self.settings.show_frame { 8.0 } else { 0.0 };
        let show_sidebar = self.settings.show_sidebar;
        let show_panel = self.selected.is_some();
        // The sidebar and the panel fold: how much of each shows (0 hidden, 1 open).
        let motion = self.settings.motion != Motion::Off;
        let now = std::time::Instant::now();
        if self.sidebar_anim.0 != show_sidebar {
            self.sidebar_anim = (show_sidebar, motion.then_some(now));
        }
        if self.panel_anim.0 != show_panel {
            self.panel_anim = (show_panel, motion.then_some(now));
        }
        if show_panel {
            self.panel_last = self.selected.clone();
        }
        let amount = |(shown, since): (bool, Option<std::time::Instant>)| {
            let t = since.map_or(1., |at| (at.elapsed().as_secs_f32() / FOLD.as_secs_f32()).min(1.));
            let eased = 1. - (1. - t).powi(3);
            (if shown { eased } else { 1. - eased }, t < 1.)
        };
        let (sidebar_amount, sidebar_moving) = amount(self.sidebar_anim);
        let (panel_amount, panel_moving) = amount(self.panel_anim);
        if sidebar_moving || panel_moving {
            window.request_animation_frame();
        }
        let sidebar_on = sidebar_amount > 0.;
        let panel_on = panel_amount > 0.;

        let page = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .py(px(frame))
            // The frame's margin grows as the sidebar or panel folds away, so the page doesn't jump
            // back by it once they are gone.
            .pl(px(frame * (1. - sidebar_amount)))
            .pr(px(frame * (1. - panel_amount)))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(palette.page)
                    .when(frame > 0.0, |d| d.rounded(px(12.)).shadow_sm())
                    .child(self.render_page(window, cx)),
            );

        let root = div()
            .id("openboard")
            .key_context("OpenBoard")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .bg(theme::background(&look, project.as_ref()))
            .text_color(palette.text)
            .text_size(px(14.))
            // A lifted sidebar label follows the pointer anywhere in the window.
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left) && this.label_press.is_some() {
                    this.press_label_move(e.position.y, cx);
                }
                if this.label_drag.is_some() {
                    this.drag_label_to(e.position.y, cx);
                }

            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.end_label_drag(cx)))
            .on_drag_move(cx.listener(|this, e: &DragMoveEvent<Resize>, _, cx| {
                let x = e.event.position.x - e.bounds.left();
                match e.drag(cx) {
                    Resize::Sidebar => this.settings.sidebar_width = f32::from(x).clamp(210.0, 330.0),
                    Resize::Panel => {
                        this.settings.panel_width = f32::from(e.bounds.size.width - x).clamp(330.0, 640.0)
                    }
                }
                cx.notify();
            }))
            // Under everything: the third theme color and the grain.
            .when_some(theme::third_color_layer(&look, project.as_ref()), |d, layer| {
                d.child(div().absolute().top_0().left_0().size_full().bg(layer))
            })
            .when_some(crate::theme_editor::grain_layer(project.as_ref(), look.dark, window.viewport_size()), |d, grain| {
                d.child(grain)
            })
            .when(sidebar_on, |d| {
                // The sidebar slides out to the left: its box narrows over content of full width.
                let width = self.settings.sidebar_width;
                d.child(
                    div()
                        .flex_shrink_0()
                        .text_color(look.text)
                        .w(px(width * sidebar_amount))
                        .h_full()
                        .overflow_hidden()
                        .child(div().w(px(width)).h_full().ml(px(-width * (1. - sidebar_amount))).child(self.render_sidebar(window, cx))),
                )
                .child(edge("sidebar-edge", Resize::Sidebar).w(px(6. * sidebar_amount)))
            })
            .child(page)
            .when(panel_on, |d| {
                // Folding away, the panel still shows the work item it had.
                let width = self.settings.panel_width;
                let current = self.selected.clone();
                if current.is_none() {
                    self.selected = self.panel_last.clone();
                }
                let panel = self.render_panel(window, cx).into_any_element();
                self.selected = current;
                d.child(edge("panel-edge", Resize::Panel).w(px(6. * panel_amount))).child(
                    div()
                        .flex_shrink_0()
                        .w(px(width * panel_amount))
                        .h_full()
                        .overflow_hidden()
                        .child(div().w(px(width)).h_full().child(panel)),
                )
            })
            .children(self.render_theme_editor(window, cx));
        self.actions(root, cx)
    }
}

/// How long the sidebar and the task panel take to fold in or out.
const FOLD: std::time::Duration = std::time::Duration::from_millis(260);

/// The draggable edge between the sidebar or the task panel and the page.
fn edge(id: &'static str, which: Resize) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(6.))
        .h_full()
        .cursor_col_resize()
        .on_drag(which, |_, _, _, cx| cx.new(|_| Empty))
}
