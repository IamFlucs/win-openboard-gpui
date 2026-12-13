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
        CopyCommitId,
        OpenCommit,
        ToggleCommitDate,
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
        KeyBinding::new("ctrl-alt-c", CopyCommitId, c),
        KeyBinding::new("ctrl-alt-o", OpenCommit, c),
        KeyBinding::new("ctrl-alt-d", ToggleCommitDate, c),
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
        // AZERTY: the same keys without Shift type & é " ' ( - è _ ç à.
        KeyBinding::new("ctrl-à", GoHome, c),
        KeyBinding::new("ctrl-&", TabOverview, c),
        KeyBinding::new("ctrl-é", TabBoard, c),
        KeyBinding::new("ctrl-\"", TabModules, c),
        KeyBinding::new("ctrl-'", TabLabels, c),
        KeyBinding::new("alt-&", GoProject1, c),
        KeyBinding::new("alt-é", GoProject2, c),
        KeyBinding::new("alt-\"", GoProject3, c),
        KeyBinding::new("alt-'", GoProject4, c),
        KeyBinding::new("alt-(", GoProject5, c),
        KeyBinding::new("alt--", GoProject6, c),
        KeyBinding::new("alt-è", GoProject7, c),
        KeyBinding::new("alt-_", GoProject8, c),
        KeyBinding::new("alt-ç", GoProject9, c),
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
    /// Any of these priorities and any of these types; empty lets every one through.
    pub priority: Vec<Priority>,
    pub kind: Vec<TaskKind>,
    pub text: String,
}

impl Filters {
    pub fn active(&self) -> bool {
        !self.labels.is_empty()
            || self.module.is_some()
            || !self.priority.is_empty()
            || !self.kind.is_empty()
            || !self.text.trim().is_empty()
    }

    pub fn matches(&self, data: &Data, t: &TaskItem) -> bool {
        if !self.labels.is_empty() && !self.labels.iter().any(|l| t.label_ids.contains(l)) {
            return false;
        }
        if self.module.is_some() && t.module_id != self.module {
            return false;
        }
        if (!self.priority.is_empty() && !self.priority.contains(&t.priority)) || (!self.kind.is_empty() && !self.kind.contains(&t.kind)) {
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
    /// The work item panel's commit ID while it is being typed.
    pub commit: Entity<InputState>,
    pub inline_task: Entity<InputState>,
    pub new_lane: Entity<InputState>,
    pub new_project_name: Entity<InputState>,
    /// The project's name while it is renamed in the page header.
    pub rename_project: Entity<InputState>,
    pub new_project_key: Entity<InputState>,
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

/// A sidebar label or module lifted for reordering: the order while it moves, the pointer's height,
/// and where on the row it was grabbed.
pub struct LabelDrag {
    pub id: String,
    /// A module rather than a label.
    pub modules: bool,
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
    /// The open glass menu (`menus.rs`), by name, and where a right-click one opened.
    pub glass_menu: Option<SharedString>,
    /// The Settings window, while it is open.
    pub settings_window: Option<AnyWindowHandle>,
    /// Wheel travel over the sidebar toward the next project, and when it last switched.
    pub project_swipe: f32,
    pub project_swiped: Option<std::time::Instant>,
    /// The hidden sidebar shows over the page while the pointer is on it.
    pub sidebar_peek_open: bool,
    pub glass_menu_at: Point<Pixels>,
    /// The submenu open in the glass menu (its row), and where it was drawn.
    pub glass_sub: Option<usize>,
    pub glass_sub_bounds: Rc<std::cell::Cell<Option<Bounds<Pixels>>>>,
    pub menu_closed: Option<(SharedString, std::time::Instant)>,
    save_task: Option<Task<()>>,
    /// The project whose notes the Overview field holds.
    pub overview_project: Option<String>,
    pub inline_lane: Option<String>,
    pub adding_lane: bool,
    pub renaming_lane: Option<String>,
    pub editing_module: Option<String>,
    pub editing_label: Option<String>,
    /// The panel's commit ID shows as a field rather than the short hash.
    pub editing_commit: bool,
    pub new_label_color: String,
    pub drop: Option<DropTarget>,
    /// The board's sideways scroll, so Shift+wheel can move it from over a lane.
    pub board_scroll: ScrollHandle,
    /// The filter field is emptied on the next render (it needs the window).
    pub clear_filter_text: bool,
    /// When the board last got a vertical wheel move: tells a thumb wheel from a trackpad's drift.
    pub board_wheel_at: Rc<std::cell::Cell<Option<std::time::Instant>>>,
    /// Each lane's own smooth scroll (`board.rs`, `LaneScroll`).
    pub lane_scroll: Rc<RefCell<HashMap<String, crate::board::LaneScroll>>>,
    pub lane_frame_due: bool,
    pub card_bounds: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    /// The card being dragged, and where its slot was before the last move (lane, index) with a
    /// count that restarts the other cards' slide each time the slot moves.
    pub dragging_card: Option<String>,
    pub slot_from: Option<(String, usize)>,
    pub slot_moves: u64,
    /// Which way the dragging pointer is heading (1 down, -1 up, 0 not yet), with the farthest
    /// point reached that way.
    pub drag_dir: i8,
    /// Where the pointer is while a card is dragged (lanes scroll when it nears their ends).
    pub drag_pointer: Option<Point<Pixels>>,
    /// The Add work item button: whether it was last drawn as a lone +, and how many times it
    /// has changed (each change plays its grow or shrink).
    pub add_narrow: bool,
    /// The Display button, labeled or reduced to its icon, as the Add button.
    pub display_narrow: bool,
    pub display_morphs: u64,
    /// Swimlane rows folded shut, by key ("module:<id>", "priority:high", …).
    pub swimlanes_folded: std::collections::HashSet<String>,
    /// The swimlane a card was picked up in (a label row tells which label it leaves).
    pub swim_from: Option<String>,
    pub add_morphs: u64,
    pub drag_extreme: Option<Pixels>,
    pub drag_press: Pixels,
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
    /// The pressed sidebar row: label or module id, the pointer's height, and whether it is a module.
    pub label_press: Option<(String, Pixels, bool)>,
    pub label_drag: Option<LabelDrag>,
    /// Where the sidebar's label rows start, measured each frame.
    pub label_top: Rc<std::cell::Cell<Pixels>>,
    /// Where the sidebar's module rows start.
    pub module_top: Rc<std::cell::Cell<Pixels>>,
    /// Rows the lifted label just passed, with the offset each slides in from, and a count that
    /// restarts their animation.
    pub label_shift: (HashMap<String, f32>, usize),
    /// The click that ends a label drag doesn't also open the label.
    pub label_click_eaten: bool,
    /// The open theme editor (Ctrl+Shift+T), whose draft the window shows live.
    pub theme_editor: Option<crate::theme_editor::ThemeEditor>,
    /// The new project the sidebar is making (`new_project.rs`).
    pub new_project: Option<crate::new_project::NewProjectDraft>,
    /// The page header's title: being renamed, or showing the icon picker.
    pub renaming_project: bool,
    pub title_icons_open: bool,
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
            commit: input("", window, cx),
            inline_task: input("Title, then Enter", window, cx),
            new_lane: input("Lane name, then Enter", window, cx),
            new_project_name: input("Project name", window, cx),
            rename_project: input("Project name", window, cx),
            new_project_key: input("PRJ", window, cx),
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
        crate::app_icon::apply(window, settings.app_icon, settings.app_icon_dark);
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
            glass_menu: None,
            settings_window: None,
            project_swipe: 0.,
            project_swiped: None,
            sidebar_peek_open: false,
            glass_menu_at: Point::default(),
            glass_sub: None,
            glass_sub_bounds: Rc::default(),
            menu_closed: None,
            save_task: None,
            overview_project: None,
            inline_lane: None,
            adding_lane: false,
            renaming_lane: None,
            editing_module: None,
            editing_label: None,
            editing_commit: false,
            new_label_color: "blue".into(),
            drop: None,
            board_scroll: ScrollHandle::new(),
            clear_filter_text: false,
            board_wheel_at: Rc::default(),
            card_bounds: Rc::default(),
            dragging_card: None,
            lane_scroll: Rc::default(),
            lane_frame_due: false,
            slot_from: None,
            slot_moves: 0,
            drag_dir: 0,
            drag_pointer: None,
            add_narrow: false,
            display_narrow: false,
            display_morphs: 0,
            swimlanes_folded: Default::default(),
            swim_from: None,
            add_morphs: 0,
            drag_extreme: None,
            drag_press: px(0.),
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
            module_top: Rc::new(std::cell::Cell::new(px(0.))),
            label_shift: (HashMap::new(), 0),
            label_click_eaten: false,
            theme_editor: None,
            new_project: None,
            renaming_project: false,
            title_icons_open: false,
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
            cx.subscribe_in(&inputs.commit, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.save_commit(cx);
                    this.focus.focus(window, cx);
                }
                InputEvent::Blur => this.save_commit(cx),
                _ => {}
            }),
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
                        this.reveal_all(cx);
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
            cx.subscribe_in(&inputs.rename_project, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.finish_rename_project(cx);
                    // The field is gone: the board takes the keyboard back, so shortcuts still work.
                    window.focus(&this.focus, cx);
                }
                InputEvent::Blur => this.finish_rename_project(cx),
                _ => {}
            }),
            cx.subscribe_in(&inputs.new_project_name, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.new_project_named(window, cx),
                InputEvent::PressEnter { .. } => this.create_new_project(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&inputs.new_project_key, window, |this, state, event: &InputEvent, window, cx| match event {
                // Typed in by hand once it differs from what the name suggests.
                InputEvent::Change => {
                    let name = this.inputs.new_project_name.read(cx).value().to_string();
                    let suggested = if name.trim().is_empty() { String::new() } else { this.store.suggest_project_key(name).unwrap_or_default() };
                    let typed = state.read(cx).value().to_string();
                    if let Some(np) = this.new_project.as_mut() {
                        np.key_edited = typed != suggested;
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.create_new_project(window, cx),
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
        // A label or module deleted while it filters the board drops out of the filter.
        if let Some(p) = self.project.clone() {
            let data = self.data.clone();
            self.filters.labels.retain(|l| data.label(&p, l).is_some());
            if self.filters.module.as_deref().is_some_and(|m| data.module(&p, m).is_none()) {
                self.filters.module = None;
            }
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

    /// Ctrl+Alt+M and the project menu: the Modules page with its name field ready.
    pub fn new_module(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.is_some() {
            self.page = Page::Modules;
            let field = self.inputs.module_name.clone();
            window.defer(cx, move |window, cx| field.update(cx, |s, cx| s.focus(window, cx)));
            cx.notify();
        }
    }

    /// The project's icons open under its title in the page header.
    pub fn change_project_icon(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_project(id, window, cx);
        if self.page == Page::Home {
            self.page = Page::Items;
        }
        self.title_icons_open = true;
        cx.notify();
    }

    /// The project's title turns into a text field in the page header.
    pub fn rename_project(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_project(id, window, cx);
        if self.page == Page::Home {
            self.page = Page::Items;
        }
        let name = self.data.project(id).map(|p| p.name.clone()).unwrap_or_default();
        self.renaming_project = true;
        OpenBoard::edit_field(&self.inputs.rename_project, &name, window, cx);
        // The whole name selected, so typing replaces it: once the field is on screen (next
        // frame), since the action goes to the field that holds the keyboard.
        let field = self.inputs.rename_project.clone();
        cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(40)).await;
            let _ = cx.update(|window, cx| {
                field.update(cx, |s, cx| s.focus(window, cx));
                window.dispatch_action(Box::new(gpui_kit::component::input::SelectAll), cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Enter or a click elsewhere keeps the new name; an empty one keeps the old.
    pub fn finish_rename_project(&mut self, cx: &mut Context<Self>) {
        if !self.renaming_project {
            return;
        }
        self.renaming_project = false;
        let name = self.inputs.rename_project.read(cx).value().trim().to_string();
        if let Some(p) = self.current_project().filter(|p| !name.is_empty() && p.name != name) {
            self.exec(cx, |s| s.update_project(Project { name, ..p }));
        }
        cx.notify();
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
        self.glass_menu = None;
        self.history.clear();
        self.editing_commit = false;
        Self::edit_field(&self.inputs.commit, "", window, cx);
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

    /// The typed commit ID: resolved by Git in the project's repository, or unlinked when empty.
    pub fn save_commit(&mut self, cx: &mut Context<Self>) {
        let editing = std::mem::take(&mut self.editing_commit);
        let Some(task) = self.selected_task() else { return };
        // With a commit linked, the field only shows (and only counts) after "Change Commit…".
        if !editing && task.commit_id.is_some() {
            return;
        }
        let typed = self.inputs.commit.read(cx).value().trim().to_string();
        let unchanged = match &task.commit_id {
            Some(full) => !typed.is_empty() && full.starts_with(&typed.to_ascii_lowercase()),
            None => typed.is_empty(),
        };
        if !unchanged {
            let commit_id = (!typed.is_empty()).then_some(typed);
            self.update_task(TaskItem { commit_id, ..task }, cx);
        }
        cx.notify();
    }

    /// Shows the commit field, filled with the linked commit when there is one.
    pub fn edit_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.selected_task() else { return };
        self.editing_commit = true;
        let value = task.commit_id.clone().unwrap_or_default();
        Self::edit_field(&self.inputs.commit, &value, window, cx);
        cx.notify();
    }

    pub fn copy_commit(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.selected_task().and_then(|t| t.commit_id) {
            self.copy_text(id.clone(), cx);
            self.info(format!("Copied {id}"), cx);
        }
    }

    /// The selected work item's commit, as Git shows it.
    pub fn open_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = self.selected_task() else { return };
        let Some(id) = task.commit_id.clone() else { return };
        if let Some(details) = self.exec(cx, |s| s.commit_details(task.project_id.clone(), id)) {
            dialogs::open_commit(details, window, cx);
        }
    }

    /// A new or restored work item must show: every filter goes, the sidebar's module or label too.
    pub fn reveal_all(&mut self, cx: &mut Context<Self>) {
        if self.filters.active() {
            self.filters = Filters::default();
            self.clear_filter_text = true;
            cx.notify();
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
            None => return self.start_new_project(window, cx),
        };
        let module = self.filters.module.clone();
        dialogs::open_new_task(self, &project.id, lane, module, None, window, cx);
    }

    // ----- Commands (menus, shortcuts, Ctrl+K) -----

    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        match command {
            Command::NewTask => self.new_task_dialog(None, window, cx),
            Command::NewProject => self.start_new_project(window, cx),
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
        // "Ask before deleting tasks" off: gone at once.
        if !self.settings.confirm_deletes {
            let id = id.to_string();
            if self.selected.as_deref() == Some(id.as_str()) {
                self.select(None, window, cx);
            }
            self.exec(cx, |s| s.delete_task(id));
            return;
        }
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
                if this.glass_menu.take().is_some() {
                    return cx.notify();
                }
                if this.title_icons_open {
                    this.title_icons_open = false;
                    return cx.notify();
                }
                this.on_task_shortcut(window, cx, |t, window, cx| t.select(None, window, cx))
            }))
            .on_action(cx.listener(|this, _: &ChangeIcon, window, cx| {
                if let Some(id) = this.project.clone() {
                    this.change_project_icon(&id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RenameProject, window, cx| {
                if let Some(id) = this.project.clone() {
                    this.rename_project(&id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditTheme, _, cx| this.toggle_theme_editor(None, cx)))
            .on_action(cx.listener(|this, _: &GoBack, window, cx| this.go_nav(true, window, cx)))
            .on_action(cx.listener(|this, _: &GoForward, window, cx| this.go_nav(false, window, cx)))
            // The mouse's thumb buttons.
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Back), cx.listener(|this, _, window, cx| this.go_nav(true, window, cx)))
            .on_mouse_down(MouseButton::Navigate(NavigationDirection::Forward), cx.listener(|this, _, window, cx| this.go_nav(false, window, cx)))
            .on_action(cx.listener(|this, _: &NewModule, window, cx| this.new_module(window, cx)))
            .on_action(cx.listener(|this, _: &ManageProjects, window, cx| this.run(Command::Settings, window, cx)))
            .on_action(cx.listener(|this, _: &ArchiveProject, _, cx| {
                if let Some(id) = this.project.clone() {
                    this.exec(cx, |s| s.set_project_archived(id, true));
                }
            }))
            .on_action(cx.listener(|this, _: &AllProjects, window, cx| dialogs::open_search(this, window, cx)))
            .on_action(cx.listener(|this, _: &CopyCommitId, _, cx| this.copy_commit(cx)))
            .on_action(cx.listener(|this, _: &OpenCommit, window, cx| this.open_commit(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleCommitDate, _, cx| {
                this.settings.show_commit_date = !this.settings.show_commit_date;
                cx.notify();
            }))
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
    /// `dark`, `pN` (the Nth project) and `tN` (its work item N).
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
                "swim-module" => self.settings.swimlanes = crate::settings::Swimlanes::Module,
                "swim-priority" => self.settings.swimlanes = crate::settings::Swimlanes::Priority,
                "swim-label" => self.settings.swimlanes = crate::settings::Swimlanes::Label,
                "nostrike" => self.settings.strike_done = false,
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
                // `tN`: the work item numbered N in the open project.
                t if t.starts_with('t') && t[1..].parse::<i64>().is_ok() => {
                    let number: i64 = t[1..].parse().unwrap_or(0);
                    self.page = Page::Items;
                    self.settings.list_view = false;
                    let id = self.project.as_ref().and_then(|p| self.data.tasks(p).iter().find(|t| t.number == number).map(|t| t.id.clone()));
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
        if std::mem::take(&mut self.clear_filter_text) {
            self.inputs.filter.update(cx, |s, cx| s.set_value("", window, cx));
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

        theme::set_styles(
            self.settings.light_style == crate::settings::LightStyle::Soft,
            self.settings.dark_style == crate::settings::DarkStyle::Soft,
        );
        let palette = Palette::of(cx);
        let project = self.shown_project();
        // The window background follows the project's sidebar look (Auto, Light, Dark).
        let look = theme::sidebar_palette(project.as_ref(), cx);
        // Maximized or full screen, the frame can step aside ("In full screen").
        let full = window.is_maximized() || window.is_fullscreen();
        let frame_hidden = full && self.settings.frame_full_screen == crate::settings::FullScreenFrame::Hide;
        let frame = if self.settings.show_frame && !frame_hidden { self.settings.frame_width } else { 0.0 };
        let corners = self.settings.page_corners;
        // "Grain" (Settings → Page frame): the theme's grain, or a light one when it has none, on
        // the frame and the page's background.
        let page_grain = self.settings.page_grain.then(|| {
            let g = crate::theme_editor::project_grain(project.as_ref());
            if g > 0. { g } else { 0.6 }
        });
        // Where the project's colors show: the whole window, the sidebar only, or nowhere.
        let tint = self.settings.theme_tint;
        let themed = if tint == crate::settings::ThemeTint::Off { None } else { project.clone() };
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
            .when(tint == crate::settings::ThemeTint::Sidebar, |d| d.bg(look.base))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .bg(palette.page)
                    .relative()
                    .when(frame > 0.0, |d| d.rounded(px(corners)).shadow_sm())
                    // Under the page's content: lanes, cards and buttons stay clean above it.
                    .when_some(page_grain.and_then(|g| crate::theme_editor::grain_tiles(g, palette.dark, window.viewport_size())), |d, grain| d.child(grain))
                    .child(self.render_page(window, cx)),
            );

        let root = div()
            .id("openboard")
            .key_context("OpenBoard")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .bg(theme::background(&look, themed.as_ref()))
            .text_color(palette.text)
            .text_size(px(14.))
            // A lifted sidebar label or module follows the pointer anywhere in the window.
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
            .when_some(theme::third_color_layer(&look, themed.as_ref()), |d, layer| {
                d.child(div().absolute().top_0().left_0().size_full().bg(layer))
            })
            .when_some(
                match page_grain {
                    Some(g) => crate::theme_editor::grain_tiles(g, look.dark, window.viewport_size()),
                    None => crate::theme_editor::grain_layer(themed.as_ref(), look.dark, window.viewport_size()),
                },
                |d, grain| d.child(grain),
            )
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
            .children(self.render_peek(sidebar_on, &look, themed.as_ref(), window, cx))
            .children(self.render_theme_editor(window, cx));
        self.actions(root, cx)
    }
}

impl OpenBoard {
    /// With the sidebar hidden, a thin strip on the window's left edge: pointing at it slides the
    /// sidebar in over the page, and it goes again once the pointer leaves it.
    fn render_peek(&mut self, sidebar_on: bool, look: &Palette, themed: Option<&Project>, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if sidebar_on || !self.settings.sidebar_peek {
            self.sidebar_peek_open = false;
            return None;
        }
        if !self.sidebar_peek_open {
            return Some(
                div()
                    .id("sidebar-peek-edge")
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(6.))
                    .h_full()
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.sidebar_peek_open = true;
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
            );
        }
        let width = self.settings.sidebar_width;
        let leave = cx.listener(|this, hovered: &bool, _, cx| {
            if !*hovered {
                this.sidebar_peek_open = false;
                cx.notify();
            }
        });
        let sidebar = self.render_sidebar(window, cx).into_any_element();
        Some(
            div()
                .id("sidebar-peek")
                .occlude()
                .absolute()
                .top(px(6.))
                .bottom(px(6.))
                .left(px(6.))
                .w(px(width))
                .rounded(px(12.))
                .overflow_hidden()
                .bg(theme::background(look, themed))
                .border_1()
                .border_color(white().opacity(if look.dark { 0.12 } else { 0.6 }))
                .shadow_lg()
                .text_color(look.text)
                .on_hover(leave)
                .child(sidebar)
                .into_any_element(),
        )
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
