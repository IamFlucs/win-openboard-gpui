//! Everything shown over the window, one at a time: Ctrl+K search, the new work item and
//! project forms, Settings, Import, and the confirmations. Each form is its own small view that
//! calls back into `OpenBoard`.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::color_picker::ColorPickerState;
use gpui_kit::component::date_picker::{DatePicker, DatePickerState};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::slider::SliderState;
use gpui_kit::component::{IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::{
    ImportMode, Lane, NewProject, Priority, Project, ProjectStore, SearchResults, TaskItem, TaskKind, TaskStatus,
    ThemeMode as SidebarMode,
};

use crate::app::{Command, OpenBoard};
use crate::data::Data;
use crate::settings::{Appearance, Page};
use crate::theme::{self, Palette, icon};
use crate::ui::{View, line, muted};
use crate::util;

/// Opens a dialog in place of whatever was open.
fn open(window: &mut Window, cx: &mut App, build: impl Fn(gpui_kit::component::dialog::Dialog, &mut Window, &mut App) -> gpui_kit::component::dialog::Dialog + 'static) {
    window.close_all_dialogs(cx);
    window.open_dialog(cx, build);
}

/// Puts the caret in a field once the dialog is on screen.
fn focus_later(field: &Entity<InputState>, window: &mut Window, cx: &mut App) {
    let field = field.clone();
    window.defer(cx, move |window, cx| field.update(cx, |s, cx| s.focus(window, cx)));
}

// =====================================================================================
// Ctrl+K
// =====================================================================================

#[derive(Clone)]
enum Hit {
    Command(&'static str, Command),
    Project(Project),
    Task(TaskItem),
    Module(String, String, String),
}

fn commands() -> Vec<(&'static str, Command)> {
    vec![
        ("New work item", Command::NewTask),
        ("New project", Command::NewProject),
        ("Go to Home", Command::Home),
        ("Overview", Command::Page(Page::Overview)),
        ("Board", Command::Page(Page::Items)),
        ("Modules", Command::Page(Page::Modules)),
        ("Labels", Command::Page(Page::Labels)),
        ("Archived work items", Command::Page(Page::Archived)),
        ("Switch Kanban / List", Command::ToggleView),
        ("Show or hide the sidebar", Command::ToggleSidebar),
        ("Project settings", Command::ProjectSettings),
        ("Settings", Command::Settings),
        ("Export everything…", Command::ExportAll),
        ("Export this project…", Command::ExportProject),
        ("Import…", Command::Import),
        ("Appearance: Light", Command::Appearance(Appearance::Light)),
        ("Appearance: Dark", Command::Appearance(Appearance::Dark)),
        ("Appearance: System", Command::Appearance(Appearance::System)),
    ]
}

pub struct SearchPalette {
    app: View,
    store: Arc<ProjectStore>,
    data: Rc<Data>,
    input: Entity<InputState>,
    results: SearchResults,
    selected: usize,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl SearchPalette {
    fn hits(&self, cx: &App) -> Vec<Hit> {
        let q = self.input.read(cx).value().trim().to_lowercase();
        let mut hits: Vec<Hit> = Vec::new();
        for (name, c) in commands() {
            if q.is_empty() || q.split_whitespace().all(|w| name.to_lowercase().contains(w)) {
                if q.is_empty() && hits.len() >= 6 {
                    break;
                }
                hits.push(Hit::Command(name, c));
            }
        }
        hits.extend(self.results.projects.iter().cloned().map(Hit::Project));
        hits.extend(self.results.tasks.iter().cloned().map(Hit::Task));
        hits.extend(self.results.modules.iter().map(|m| Hit::Module(m.project_id.clone(), m.id.clone(), m.name.clone())));
        hits
    }

    fn choose(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let command = match self.hits(cx).into_iter().nth(i) {
            Some(Hit::Command(_, c)) => c,
            Some(Hit::Project(p)) => Command::OpenProject(p.id),
            Some(Hit::Task(t)) => Command::OpenTask(t.id),
            Some(Hit::Module(p, m, _)) => Command::OpenModule(p, m),
            None => return,
        };
        window.close_dialog(cx);
        let _ = self.app.update(cx, |app, cx| app.run(command, window, cx));
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.hits(cx).len();
        match e.keystroke.key.as_str() {
            "down" => self.selected = (self.selected + 1).min(count.saturating_sub(1)),
            "up" => self.selected = self.selected.saturating_sub(1),
            // Enter reaches the field as its own action, not as a key: see `InputEvent::PressEnter`.
            _ => return,
        }
        cx.stop_propagation();
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }
}

impl Render for SearchPalette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let hits = self.hits(cx);
        let mut section = "";
        let rows: Vec<AnyElement> = hits
            .iter()
            .enumerate()
            .map(|(i, hit)| {
                let group = match hit {
                    Hit::Command(..) => "Commands",
                    Hit::Project(_) => "Projects",
                    Hit::Task(_) => "Work items",
                    Hit::Module(..) => "Modules",
                };
                let header = (group != section).then(|| {
                    section = group;
                    div().pt(px(8.)).pb(px(2.)).px(px(8.)).text_size(px(12.)).text_color(palette.muted).child(group)
                });
                let content = match hit {
                    Hit::Command(name, _) => h_flex()
                        .gap(px(10.))
                        .child(icon(Lucide::Command, 14., palette.muted))
                        .child(line(name.to_string()).flex_1()),
                    Hit::Project(p) => h_flex()
                        .gap(px(10.))
                        .child(theme::project_badge(p, 18.))
                        .child(line(p.name.clone()).flex_1())
                        .child(muted(&palette, p.key.clone())),
                    Hit::Task(t) => {
                        let project = self.data.project(&t.project_id).map(|p| p.name.clone()).unwrap_or_default();
                        h_flex()
                            .gap(px(10.))
                            .child(theme::kind_icon(t.kind))
                            .child(div().flex_shrink_0().w(px(100.)).whitespace_nowrap().text_color(palette.muted).child(self.data.key(t)))
                            .child(line(t.title.clone()).flex_1())
                            .child(muted(&palette, project))
                    }
                    Hit::Module(p, _, name) => {
                        let project = self.data.project(p).map(|p| p.name.clone()).unwrap_or_default();
                        h_flex()
                            .gap(px(10.))
                            .child(icon(Lucide::Package, 14., palette.muted))
                            .child(line(name.clone()).flex_1())
                            .child(muted(&palette, project))
                    }
                };
                let selected = i == self.selected;
                v_flex()
                    .children(header)
                    .child(
                        div()
                            .id(("hit", i))
                            .h(px(32.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .when(selected, |d| d.bg(palette.selected))
                            .child(content.w_full())
                            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                                if this.selected != i {
                                    this.selected = i;
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| this.choose(i, window, cx))),
                    )
                    .into_any_element()
            })
            .collect();
        v_flex()
            .capture_key_down(cx.listener(Self::on_key))
            // The dialog binds Enter to its Confirm, which only closes it: Enter runs the highlighted row.
            .on_action(cx.listener(|this, _: &gpui_kit::component::dialog::Confirm, window, cx| {
                if this.selected < this.hits(cx).len() {
                    this.choose(this.selected, window, cx);
                }
            }))
            .child(
                Input::new(&self.input)
                    .appearance(false)
                    .large()
                    .prefix(icon(IconName::Search, 18., palette.muted)),
            )
            .child(div().h(px(1.)).my(px(6.)).bg(palette.card_border))
            .child(
                div()
                    .id("search-results")
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(rows)
                    .when(hits.is_empty(), |d| d.child(muted(&palette, "Nothing found.").p(px(8.)))),
            )
    }
}

pub fn open_search(app: &mut OpenBoard, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    let (store, data) = (app.store.clone(), app.data.clone());
    let palette = cx.new(|cx| {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search work items, projects, modules, or run a command…"));
        let sub = cx.subscribe_in(&input, window, |this: &mut SearchPalette, state, event: &InputEvent, _, cx| match event {
            InputEvent::Change => {
                let q = state.read(cx).value().to_string();
                this.results = this.store.search(q, 30).unwrap_or_default();
                this.selected = 0;
                cx.notify();
            }
            _ => {}
        });
        SearchPalette {
            app: view,
            store,
            data,
            input,
            results: SearchResults::default(),
            selected: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: vec![sub],
        }
    });
    let input = palette.read(cx).input.clone();
    open(window, cx, move |dialog, window, _| {
        // Wider when the window has room: 640 at least, up to 860.
        let width = (window.viewport_size().width - px(160.)).clamp(px(640.), px(860.));
        dialog.w(width).margin_top(px(90.)).close_button(false).child(palette.clone())
    });
    focus_later(&input, window, cx);
}

// =====================================================================================
// New work item
// =====================================================================================

pub struct NewTaskForm {
    app: View,
    data: Rc<Data>,
    project: String,
    lane: String,
    kind: TaskKind,
    priority: Priority,
    labels: Vec<String>,
    module: Option<String>,
    another: bool,
    /// The work item being edited (Ctrl+O), or `None` when creating one.
    editing: Option<TaskItem>,
    title: Entity<InputState>,
    notes: Entity<crate::notes::NotesEditor>,
    due: Entity<DatePickerState>,
    _subscriptions: Vec<Subscription>,
}

impl NewTaskForm {
    fn reset_project(&mut self, project: &str) {
        let lanes = self.data.lanes(project);
        self.project = project.to_string();
        self.lane = lanes
            .iter()
            .find(|l| l.status == TaskStatus::Todo)
            .or_else(|| lanes.first())
            .map(|l| l.id.clone())
            .unwrap_or_default();
        self.labels.clear();
        self.module = None;
    }

    /// Saves the edited work item: its fields, labels and lane, as one edit each.
    fn save(&mut self, original: TaskItem, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        let notes = self.notes.read(cx).value().to_string();
        let due = self.due.read(cx).date().start().map(util::date_string);
        let (lane, kind, priority, module, labels) =
            (self.lane.clone(), self.kind, self.priority, self.module.clone(), self.labels.clone());
        let saved = self.app.update(cx, |app, cx| {
            // The panel's own unsaved title or notes would otherwise overwrite this save.
            app.flush_editor(cx);
            let id = original.id.clone();
            let current = app.data.task(&id).cloned().unwrap_or(original.clone());
            let edited = TaskItem { title, notes, kind, priority, module_id: module, due_date: due, ..current.clone() };
            if edited != current {
                app.exec(cx, |s| s.update_task(edited))?;
            }
            if labels != current.label_ids {
                let id = id.clone();
                app.exec(cx, |s| s.set_task_labels(id, labels))?;
            }
            if lane != current.lane_id {
                let id = id.clone();
                app.exec(cx, |s| s.move_task(id, lane, 0))?;
            }
            app.reload(window, cx);
            app.select(Some(id), window, cx);
            Some(())
        });
        if let Ok(Some(())) = saved {
            window.close_dialog(cx);
        }
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(original) = self.editing.clone() {
            return self.save(original, window, cx);
        }
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            return;
        }
        let notes = self.notes.read(cx).value().to_string();
        let due = self.due.read(cx).date().start().map(util::date_string);
        let (lane, kind, priority, module, labels, another) =
            (self.lane.clone(), self.kind, self.priority, self.module.clone(), self.labels.clone(), self.another);
        let created = self.app.update(cx, |app, cx| {
            let top = app.settings.new_task_top;
            let task = app.exec(cx, |s| s.create_task(lane, title, top))?;
            app.reveal_all(cx);
            let edited = TaskItem { notes, kind, priority, module_id: module, due_date: due, ..task.clone() };
            if edited != task {
                app.exec(cx, |s| s.update_task(edited));
            }
            if !labels.is_empty() {
                let id = task.id.clone();
                app.exec(cx, |s| s.set_task_labels(id, labels));
            }
            app.reload(window, cx);
            if another {
                let key = app.data.task(&task.id).map(|t| app.data.key(t)).unwrap_or_default();
                app.info(format!("Created {key}"), cx);
            } else {
                app.open_project(&task.project_id, window, cx);
                app.page = Page::Items;
                app.select(Some(task.id.clone()), window, cx);
            }
            Some(task)
        });
        if let Ok(Some(_)) = created {
            if another {
                self.title.update(cx, |s, cx| s.set_value("", window, cx));
                self.notes.update(cx, |s, cx| s.set_value("", cx));
                self.title.update(cx, |s, cx| s.focus(window, cx));
            } else {
                window.close_dialog(cx);
            }
        }
    }
}

impl Render for NewTaskForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let form = cx.entity().downgrade();
        let project_name = data.project(&self.project).map(|p| p.name.clone()).unwrap_or_default();
        let lane_name = data.lane(&self.project, &self.lane).map(|l| l.name.clone()).unwrap_or_default();
        let lane_status = data.lane(&self.project, &self.lane).map(|l| l.status).unwrap_or(TaskStatus::Todo);
        let module_name = self
            .module
            .as_deref()
            .and_then(|m| data.module(&self.project, m))
            .map(|m| m.name.clone())
            .unwrap_or_else(|| "No module".into());
        let can_create = !self.title.read(cx).value().trim().is_empty();

        let pick = |form: &WeakEntity<NewTaskForm>, f: Rc<dyn Fn(&mut NewTaskForm)>| {
            let form = form.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = form.update(cx, |this, cx| {
                    f(this);
                    cx.notify();
                });
            }
        };

        let projects = {
            let (form, data, current) = (form.clone(), data.clone(), self.project.clone());
            Button::new("nt-project").ghost().small().label(project_name).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
                for p in &data.projects {
                    let id = p.id.clone();
                    menu = menu.item(
                        PopupMenuItem::new(p.name.clone())
                            .checked(p.id == current)
                            .on_click(pick(&form, Rc::new(move |this: &mut NewTaskForm| this.reset_project(&id)))),
                    );
                }
                menu
            })
        };
        let lanes = {
            let (form, lanes, current) = (form.clone(), data.lanes(&self.project).clone(), self.lane.clone());
            pill("nt-lane").child(theme::status_icon(lane_status, 13.)).child(lane_name).dropdown_menu(move |mut menu, _, _| {
                for l in &lanes {
                    let id = l.id.clone();
                    menu = menu.item(
                        PopupMenuItem::new(l.name.clone())
                            .checked(l.id == current)
                            .on_click(pick(&form, Rc::new(move |this: &mut NewTaskForm| this.lane = id.clone()))),
                    );
                }
                menu
            })
        };
        let kinds = {
            let (form, current) = (form.clone(), self.kind);
            pill("nt-kind")
                .icon(theme::kind_icon(self.kind))
                .label(theme::kind_name(self.kind))
                .dropdown_menu(move |mut menu, _, _| {
                    for k in theme::KINDS {
                        menu = menu.item(
                            PopupMenuItem::new(theme::kind_name(k))
                                .icon(theme::kind_icon(k))
                                .checked(k == current)
                                .on_click(pick(&form, Rc::new(move |this: &mut NewTaskForm| this.kind = k))),
                        );
                    }
                    menu
                })
        };
        let priorities = {
            let (form, current) = (form.clone(), self.priority);
            pill("nt-priority")
                .child(theme::priority_icon(self.priority, &palette))
                .child(theme::priority_name(self.priority))
                .dropdown_menu(move |mut menu, _, _| {
                    for p in theme::PRIORITIES {
                        menu = menu.item(
                            PopupMenuItem::new(theme::priority_name(p))
                                .checked(p == current)
                                .on_click(pick(&form, Rc::new(move |this: &mut NewTaskForm| this.priority = p))),
                        );
                    }
                    menu
                })
        };
        let labels = {
            let (form, all, chosen) = (form.clone(), data.labels(&self.project).clone(), self.labels.clone());
            let text = match self.labels.len() {
                0 => "Labels".to_string(),
                1 => "1 label".to_string(),
                n => format!("{n} labels"),
            };
            pill("nt-labels").icon(icon(Lucide::Tag, 14., palette.text)).label(text).dropdown_menu(
                move |mut menu, _, _| {
                    if all.is_empty() {
                        menu = menu.label("No labels in this project yet.");
                    }
                    for l in &all {
                        let (id, color, name) = (l.id.clone(), theme::named_color(&l.color), l.name.clone());
                        menu = menu.item(
                            PopupMenuItem::element(move |_, _| h_flex().gap(px(8.)).child(theme::dot(color, 9.)).child(name.clone()))
                                .checked(chosen.contains(&l.id))
                                .on_click(pick(
                                    &form,
                                    Rc::new(move |this: &mut NewTaskForm| {
                                        if this.labels.contains(&id) {
                                            this.labels.retain(|x| x != &id);
                                        } else {
                                            this.labels.push(id.clone());
                                        }
                                    }),
                                )),
                        );
                    }
                    menu
                },
            )
        };
        let modules = {
            let (form, all, current) = (form.clone(), data.modules(&self.project).clone(), self.module.clone());
            pill("nt-module").icon(icon(Lucide::Package, 14., palette.text)).label(module_name).dropdown_menu(
                move |mut menu, _, _| {
                    menu = menu.item(
                        PopupMenuItem::new("No module")
                            .checked(current.is_none())
                            .on_click(pick(&form, Rc::new(|this: &mut NewTaskForm| this.module = None))),
                    );
                    for m in &all {
                        let id = m.id.clone();
                        menu = menu.item(
                            PopupMenuItem::new(m.name.clone())
                                .checked(current.as_deref() == Some(m.id.as_str()))
                                .on_click(pick(&form, Rc::new(move |this: &mut NewTaskForm| this.module = Some(id.clone())))),
                        );
                    }
                    menu
                },
            )
        };

        let editing = self.editing.as_ref().map(|t| data.key(t));
        self.notes.update(cx, |e, _| e.palette = palette);
        let badge = data.project(&self.project).map(|p| theme::project_badge(p, 18.));
        // Everything in the sheet reads semibold, like its buttons; the notes keep their own weights.
        v_flex()
            .gap(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(match &editing {
                Some(key) => h_flex()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .children(badge)
                    .child(muted(&palette, project_name_for(&data, &self.project)))
                    .child(icon(Lucide::ChevronRight, 12., palette.muted))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(palette.text).child(key.clone())),
                None => h_flex().gap(px(6.)).children(badge).child(projects).child(muted(&palette, "›  New work item")),
            })
            .child(
                Input::new(&self.title)
                    .appearance(false)
                    .large()
                    .px_0()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.text),
            )
            .child(div().max_h(px(420.)).id("nt-notes").overflow_y_scroll().font_weight(FontWeight::NORMAL).child(self.notes.clone()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(lanes)
                    .child(kinds)
                    .child(priorities)
                    .child(labels)
                    .child(modules)
                    .child(
                        h_flex()
                            .h(px(28.))
                            .pl(px(10.))
                            .pr(px(4.))
                            .gap(px(4.))
                            .rounded_full()
                            .border_1()
                            .border_color(palette.card_border)
                            .child(icon(Lucide::Calendar, 14., palette.text))
                            .child(
                                DatePicker::new(&self.due)
                                    .small()
                                    .appearance(false)
                                    .cleanable(true)
                                    .placeholder("Due date")
                                    .w(px(130.)),
                            ),
                    ),
            )
            // A rule over the buttons, as on the Mac sheet.
            .child(div().mt(px(4.)).h(px(1.)).bg(palette.card_border))
            .child(
                h_flex()
                    .gap(px(8.))
                    // Create more, on the left: the sheet stays open for the next one. 
                    .when(editing.is_none(), |d| {
                        d.child(
                            h_flex()
                                .id("nt-another-row")
                                .gap(px(8.))
                                .child("Create more")
                                .child(crate::ui::toggle("nt-another", self.another, cx.listener(
                                    |this, checked: &bool, _, cx| {
                                        this.another = *checked;
                                        cx.notify();
                                    },
                                ))),
                        )
                    })
                    .child(div().flex_1())
                    .child(
                        Button::new("nt-cancel")
                            .outline()
                            .rounded(px(999.))
                            .px(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("nt-create")
                            .outline()
                            .rounded(px(999.))
                            .px(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .label(if editing.is_some() { "Save" } else { "Create" })
                            .disabled(!can_create)
                            .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
                    ),
            )
    }
}

/// A rounded, outlined chip that opens a menu: status, type, priority, labels, module.
fn pill(id: &'static str) -> Button {
    Button::new(id).outline().small().rounded(px(999.)).px(px(12.)).gap(px(6.)).font_weight(FontWeight::SEMIBOLD)
}

fn project_name_for(data: &Data, project: &str) -> String {
    data.project(project).map(|p| p.name.clone()).unwrap_or_default()
}

/// The selected work item in the full-size sheet (Ctrl+O): every field, saved together.
pub fn open_edit_task(app: &mut OpenBoard, id: &str, window: &mut Window, cx: &mut Context<OpenBoard>) {
    app.flush_editor(cx);
    let Some(task) = app.data.task(id).cloned() else { return };
    let project = task.project_id.clone();
    open_new_task(app, &project, None, None, Some(task), window, cx);
}

pub fn open_new_task(
    app: &mut OpenBoard,
    project: &str,
    lane: Option<String>,
    module: Option<String>,
    editing: Option<TaskItem>,
    window: &mut Window,
    cx: &mut Context<OpenBoard>,
) {
    let view = cx.entity().downgrade();
    let data = app.data.clone();
    let project = project.to_string();
    let form = cx.new(|cx| {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let notes = cx.new(|cx| {
            let mut editor = crate::notes::NotesEditor::new(window, cx);
            editor.min_height = 140.;
            editor
        });
        let due = cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"));
        let subs = vec![
            cx.subscribe_in(&notes, window, |this: &mut NewTaskForm, _, event: &crate::notes::NotesEvent, window, cx| {
                if let crate::notes::NotesEvent::ExitUp = event {
                    this.title.update(cx, |s, cx| s.focus(window, cx));
                }
            }),
            // Tab or Down in the title goes on to the notes.
            {
                let (title, notes) = (title.clone(), notes.clone());
                cx.intercept_keystrokes(move |event, window, cx| {
                    let k = &event.keystroke;
                    if !title.read(cx).focus_handle(cx).is_focused(window) || k.modifiers.control || k.modifiers.alt || k.modifiers.shift {
                        return;
                    }
                    if k.key == "tab" || k.key == "down" {
                        notes.update(cx, |n, cx| n.focus_start(window, cx));
                        cx.stop_propagation();
                    }
                })
            },
            cx.subscribe_in(&title, window, |this: &mut NewTaskForm, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.create(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ];
        let mut form = NewTaskForm {
            app: view,
            data,
            project: String::new(),
            lane: String::new(),
            kind: TaskKind::Task,
            priority: Priority::NoPriority,
            labels: Vec::new(),
            module: None,
            another: false,
            editing: None,
            title,
            notes,
            due,
            _subscriptions: subs,
        };
        form.reset_project(&project);
        if let Some(lane) = lane {
            form.lane = lane;
        }
        form.module = module;
        if let Some(t) = editing {
            form.lane = t.lane_id.clone();
            form.kind = t.kind;
            form.priority = t.priority;
            form.labels = t.label_ids.clone();
            form.module = t.module_id.clone();
            form.title.update(cx, |s, cx| s.set_value(t.title.clone(), window, cx));
            form.notes.update(cx, |s, cx| s.set_value(t.notes.clone(), cx));
            let due = t.due_date.as_deref().and_then(util::parse_date);
            form.due.update(cx, |s, cx| s.set_date(gpui_kit::component::calendar::Date::Single(due), window, cx));
            form.editing = Some(t);
        }
        form
    });
    let title = form.read(cx).title.clone();
    // Editing gets the full-size sheet, like the Mac app's (820 wide); creating keeps the compact one.
    // Wide enough to keep every property on one line when the window allows it.
    let width = (f32::from(window.viewport_size().width) - 120.).clamp(560., 880.);
    // Both sit in the middle of the window, like the Mac sheet.
    open(window, cx, move |dialog, _, _| dialog.w(px(width)).centered().close_button(false).child(form.clone()));
    focus_later(&title, window, cx);
}

// =====================================================================================
// Project
// =====================================================================================

pub struct ProjectForm {
    app: View,
    store: Arc<ProjectStore>,
    original: Option<Project>,
    name: Entity<InputState>,
    key: Entity<InputState>,
    notes: Entity<InputState>,
    /// The local Git working tree; `repository_was` is what the store had when the form opened.
    repository: Entity<InputState>,
    repository_was: String,
    /// The SF Symbol name of the picked icon (`theme::PROJECT_ICONS`), or empty for the name's letter.
    icon: String,
    key_edited: bool,
    color: String,
    theme_colors: Vec<Entity<ColorPickerState>>,
    mode: SidebarMode,
    intensity: Entity<SliderState>,
    _subscriptions: Vec<Subscription>,
}

impl ProjectForm {
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        let key = self.key.read(cx).value().trim().to_ascii_uppercase();
        let icon = self.icon.clone();
        let theme_colors: Vec<String> =
            self.theme_colors.iter().filter_map(|c| c.read(cx).value()).map(theme::to_hex).collect();
        let intensity = self.intensity.read(cx).value().end().round() as i64;
        let notes = self.notes.read(cx).value().trim().to_string();
        let repository = self.repository.read(cx).value().trim().to_string();
        let repository_changed = repository != self.repository_was;
        let link = move |app: &mut OpenBoard, id: String, cx: &mut Context<OpenBoard>| {
            !repository_changed || app.exec(cx, |s| s.set_project_repository(id, Some(repository.clone()))).is_some()
        };
        let (color, mode, original) = (self.color.clone(), self.mode, self.original.clone());
        let saved = self.app.update(cx, |app, cx| match original {
            Some(p) => {
                // A path Git doesn't accept keeps the sheet open, with the reason shown.
                if !link(app, p.id.clone(), cx) {
                    return false;
                }
                // Colors and transparency belong to the theme window: only the name, key,
                // description and icon change here, on the project as it is now.
                let current = app.data.project(&p.id).cloned().unwrap_or(p);
                let updated = Project { name, notes, key, icon, ..current };
                app.exec(cx, |s| s.update_project(updated)).is_some()
            }
            None => {
                let draft = NewProject {
                    name,
                    key,
                    icon,
                    color,
                    theme_colors,
                    theme_mode: mode,
                    theme_intensity: intensity,
                    theme_grain: 0,
                };
                match app.exec(cx, |s| s.create_project_from(draft)) {
                    Some(p) => {
                        if !notes.is_empty() {
                            app.exec(cx, |s| s.update_project(Project { notes, ..p.clone() }));
                        }
                        link(app, p.id.clone(), cx);
                        app.reload(window, cx);
                        app.open_project(&p.id, window, cx);
                        app.page = Page::Items;
                        true
                    }
                    None => false,
                }
            }
        });
        if matches!(saved, Ok(true)) {
            window.close_dialog(cx);
        }
    }

    fn add_color(&mut self, color: Hsla, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.new(|cx| ColorPickerState::new(window, cx).default_value(color));
        self.theme_colors.push(state);
        cx.notify();
    }
}

impl Render for ProjectForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let editing = self.original.is_some();
        let key = self.key.read(cx).value().trim().to_ascii_uppercase();
        let can_save = !self.name.read(cx).value().trim().is_empty();

        // Line icons, eleven a row, the picked one on the project's color; the first cell clears it.
        let picked = self.icon.clone();
        let project_color = theme::named_color(&self.color);
        // The project as the sidebar will show it: its tile, its name, and how its work items read.
        let letter = self.name.read(cx).value().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "A".into());
        let tile = div()
            .flex_shrink_0()
            .size(px(40.))
            .rounded(px(10.))
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::project_gradient(project_color))
            .shadow(vec![BoxShadow {
                color: project_color.opacity(0.35),
                offset: point(px(0.), px(2.)),
                blur_radius: px(8.),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(match theme::project_lucide_name(&picked) {
                Some(glyph) => icon(glyph, 20., white()).into_any_element(),
                None => div().text_size(px(17.)).font_weight(FontWeight::BOLD).text_color(white()).child(letter).into_any_element(),
            });
        // The icons, the bin first for the name's letter; the grid scrolls past four rows.
        let hover = crate::ui::hover_bg(&palette);
        let cell = |selected: bool| {
            div()
                .size(px(34.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(selected, |d| d.bg(project_color))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
        };
        let icons = settings_group(
            &palette,
            vec![
                div()
                    .id("project-icons")
                    .p(px(10.))
                    .max_h(px(4. * 34. + 3. * 4. + 20.))
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(4.))
                            .child(
                                cell(picked.is_empty())
                                    .id("icon-none")
                                    .child(icon(Lucide::Trash, 15., if picked.is_empty() { white() } else { palette.muted }))
                                    .tooltip(|window, cx| gpui_kit::component::tooltip::Tooltip::new("No icon: the name's first letter").build(window, cx))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.icon.clear();
                                        cx.notify();
                                    })),
                            )
                            .children(theme::PROJECT_ICONS.iter().map(|(name, lucide)| {
                                let selected = theme::project_lucide_name(&picked) == Some(*lucide);
                                cell(selected)
                                    .id(SharedString::from(format!("icon-{name}")))
                                    .child(icon(*lucide, 17., if selected { white() } else { palette.text }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.icon = name.to_string();
                                        cx.notify();
                                    }))
                            })),
                    )
                    .into_any_element(),
            ],
        );
        // Colors, light or dark, intensity and grain: the theme window, beside the sidebar.
        let theme_id = self.original.as_ref().map(|p| p.id.clone());
        let theme_button = h_flex().child(
            Button::new("project-edit-theme")
                .small()
                .outline()
                .rounded(px(999.))
                .icon(icon(Lucide::Palette, 14., palette.text))
                .label("Edit Theme…")
                .disabled(theme_id.is_none())
                .on_click(cx.listener(move |this, _, window, cx| {
                    let Some(id) = theme_id.clone() else { return };
                    window.close_dialog(cx);
                    let _ = this.app.update(cx, |app, cx| {
                        app.open_project(&id, window, cx);
                        app.toggle_theme_editor(Some(id), cx);
                    });
                })),
        );
        let theme_note = div()
            .px(px(4.))
            .text_size(px(12.))
            .text_color(palette.muted)
            .child("Opens beside the sidebar: colors, light or dark, intensity and grain, shown live.");
        // An empty key shows the field's gray example (its placeholder).
        let shown_key = if key.is_empty() { "WEB".to_string() } else { key.clone() };
        let header = settings_group(
            &palette,
            vec![
                h_flex()
                    .gap(px(12.))
                    .p(px(12.))
                    .child(tile)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(Input::new(&self.name).appearance(false)))
                            .child(muted(&palette, format!("Work items show as {shown_key}-12")).px(px(10.))),
                    )
                    .into_any_element(),
            ],
        );
        let field = |state: &Entity<InputState>, width: f32| div().w(px(width)).child(Input::new(state).small());
        let details = settings_group(
            &palette,
            vec![
                settings_row("Key", field(&self.key, 120.)).into_any_element(),
                settings_row("Description", field(&self.notes, 300.)).into_any_element(),
            ],
        );

        let section = |text: &'static str| div().px(px(4.)).mt(px(4.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(text);

        // Git repository: where commit IDs resolve. The path stays on this computer.
        let linked = !self.repository.read(cx).value().trim().is_empty();
        let repository = settings_group(
            &palette,
            vec![
                settings_row("Local path", field(&self.repository, 330.)).into_any_element(),
                h_flex()
                    .px(px(16.))
                    .py(px(8.))
                    .child(
                        Button::new("choose-repository").small().outline().rounded(px(999.)).label("Choose Folder…").on_click(cx.listener(
                            |_this, _, window, cx| {
                                let paths = cx.prompt_for_paths(PathPromptOptions {
                                    files: false,
                                    directories: true,
                                    multiple: false,
                                    prompt: Some("Choose".into()),
                                });
                                cx.spawn_in(window, async move |this, cx| {
                                    let Ok(Ok(Some(paths))) = paths.await else { return };
                                    let Some(path) = paths.into_iter().next() else { return };
                                    let _ = this.update_in(cx, |this, window, cx| {
                                        let shown = path.display().to_string();
                                        this.repository.update(cx, |s, cx| s.set_value(shown, window, cx));
                                        cx.notify();
                                    });
                                })
                                .detach();
                            },
                        )),
                    )
                    .child(div().flex_1())
                    .child(Button::new("unlink-repository").small().outline().rounded(px(999.)).label("Unlink").disabled(!linked).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.repository.update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        }),
                    ))
                    .into_any_element(),
            ],
        );
        let repository_note = div().px(px(4.)).text_size(px(12.)).text_color(palette.muted).child(
            "Commit IDs resolve against this working tree. Git supplies the full hash and read-only committer timestamp. The path stays on this computer: exports leave it out.",
        );

        let manage = self.original.clone().map(|p| {
            let (p1, p2) = (p.clone(), p);
            settings_group(
                &palette,
                vec![settings_row(
                    v_flex()
                        .child("Archive or delete")
                        .child(div().text_size(px(12.)).text_color(palette.muted).child("Archived projects can be restored from Settings → Data.")),
                    h_flex()
                        .gap(px(8.))
                        .child(Button::new("archive-project").small().outline().rounded(px(999.)).label("Archive").on_click(cx.listener(
                            move |this, _, window, cx| {
                                let id = p1.id.clone();
                                let _ = this.app.update(cx, |app, cx| app.exec(cx, |s| s.set_project_archived(id, true)));
                                window.close_dialog(cx);
                            },
                        )))
                        .child(Button::new("delete-project").small().danger().rounded(px(999.)).label("Delete…").on_click(cx.listener(
                            move |this, _, window, cx| {
                                let (id, name) = (p2.id.clone(), p2.name.clone());
                                let _ = this.app.update(cx, |app, cx| open_delete_project(app, id, name, window, cx));
                            },
                        ))),
                )
                .into_any_element()],
            )
        });

        // The form scrolls when the window is too short for it; the buttons stay below.
        let max_h = window.viewport_size().height - px(190.);
        v_flex()
            .gap(px(12.))
            .child(div().text_center().font_weight(FontWeight::SEMIBOLD).text_color(palette.muted).child(if editing { "Project settings" } else { "New project" }))
            .child(
                v_flex()
                    .id("project-form")
                    .max_h(max_h)
                    .overflow_y_scroll()
                    .gap(px(10.))
                    .child(header)
                    .child(details)
                    .child(section("Icon"))
                    .child(icons)
                    .child(section("Theme"))
                    .child(theme_button)
                    .child(theme_note)
                    .child(section("Git repository"))
                    .child(repository)
                    .child(repository_note)
                    .children(manage),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(div().flex_1())
                    .child(Button::new("project-cancel").outline().rounded(px(999.)).px(px(16.)).label("Cancel").on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(
                        Button::new("project-save")
                            .primary()
                            .rounded(px(999.))
                            .px(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .label(if editing { "Save" } else { "Create" })
                            .disabled(!can_save)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                    ),
            )
    }
}

pub fn open_project(app: &mut OpenBoard, original: Option<Project>, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    let store = app.store.clone();
    let count = app.data.projects.len();
    let form = cx.new(|cx| {
        let p = original.clone();
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Personal Website").default_value(p.as_ref().map(|p| p.name.clone()).unwrap_or_default())
        });
        let key = cx.new(|cx| InputState::new(window, cx).placeholder("WEB").default_value(p.as_ref().map(|p| p.key.clone()).unwrap_or_default()));
        let notes = cx.new(|cx| {
            InputState::new(window, cx).placeholder("What this project is for").default_value(p.as_ref().map(|p| p.notes.clone()).unwrap_or_default())
        });
        let repository_was = p.as_ref().and_then(|p| store.project_repository(p.id.clone()).ok().flatten()).unwrap_or_default();
        let repository =
            cx.new(|cx| InputState::new(window, cx).placeholder("C:\\path\\to\\repository").default_value(repository_was.clone()));
        let color = match &p {
            Some(p) => p.color.clone(),
            None => theme::COLOR_NAMES[(count * 3 + 8) % theme::COLOR_NAMES.len()].to_string(),
        };
        let first_colors: Vec<Hsla> = match &p {
            Some(p) if !p.theme_colors.is_empty() => p.theme_colors.iter().filter_map(|c| theme::hex(c)).collect(),
            _ => vec![theme::named_color(&color)],
        };
        let intensity_value = p.as_ref().map(|p| p.theme_intensity).unwrap_or(50) as f32;
        let intensity = cx.new(|_| SliderState::new().min(0.).max(100.).step(1.).default_value(intensity_value));
        let subs = vec![
            cx.subscribe_in(&name, window, |this: &mut ProjectForm, state, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    if !this.key_edited {
                        let suggestion = this.store.suggest_project_key(state.read(cx).value().to_string()).unwrap_or_default();
                        this.key.update(cx, |s, cx| s.set_value(suggestion, window, cx));
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.save(window, cx),
                _ => {}
            }),
            cx.subscribe_in(&key, window, |this: &mut ProjectForm, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.key_edited = true;
                    cx.notify();
                }
            }),
        ];
        let mut form = ProjectForm {
            app: view,
            store,
            key_edited: p.is_some(),
            mode: p.as_ref().map(|p| p.theme_mode).unwrap_or(SidebarMode::Auto),
            icon: p.as_ref().map(|p| p.icon.clone()).unwrap_or_default(),
            original: p,
            name,
            key,
            notes,
            repository,
            repository_was,
            color,
            theme_colors: Vec::new(),
            intensity,
            _subscriptions: subs,
        };
        for c in first_colors.into_iter().take(3) {
            form.add_color(c, window, cx);
        }
        form
    });
    let name = form.read(cx).name.clone();
    open(window, cx, move |dialog, _, _| dialog.w(px(620.)).margin_top(px(40.)).close_button(false).child(form.clone()));
    focus_later(&name, window, cx);
}

// =====================================================================================
// Settings
// =====================================================================================

/// A row of a settings group: the name on the left, its control on the right.
pub fn settings_row(label: impl IntoElement, control: impl IntoElement) -> Div {
    h_flex().min_h(px(44.)).px(px(16.)).py(px(8.)).gap(px(12.)).child(div().flex_1().min_w_0().child(label)).child(div().flex_shrink_0().child(control))
}

/// Rows in a rounded box with thin rules between them, like a grouped form on the Mac.
pub fn settings_group(palette: &Palette, rows: Vec<AnyElement>) -> Div {
    let rule = palette.text.opacity(if palette.dark { 0.10 } else { 0.08 });
    let count = rows.len();
    v_flex()
        .rounded(px(10.))
        .border_1()
        .border_color(palette.card_border)
        .bg(palette.text.opacity(if palette.dark { 0.04 } else { 0.025 }))
        .children(rows.into_iter().enumerate().map(move |(i, row)| {
            div().child(row).when(i + 1 < count, |d| d.child(div().mx(px(16.)).h(px(1.)).bg(rule)))
        }))
}

/// Every segmented control's width, whatever its number of choices, so they line up.
pub const SEGMENTED_WIDTH: f32 = 270.;

/// A segmented control: one choice out of a few, the chosen one raised. The choices share the
/// width equally.
pub fn segmented(palette: &Palette, id: &'static str, items: Vec<(&'static str, bool, Rc<dyn Fn(&mut App)>)>) -> impl IntoElement {
    let raised = if palette.dark { white().opacity(0.16) } else { white() };
    h_flex()
        .w(px(SEGMENTED_WIDTH))
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(8.))
        .bg(palette.text.opacity(if palette.dark { 0.08 } else { 0.06 }))
        .children(items.into_iter().enumerate().map(|(i, (label, on, pick))| {
            div()
                .id((id, i))
                .flex_1()
                .min_w_0()
                .text_center()
                .truncate()
                .px(px(6.))
                .py(px(4.))
                .rounded(px(6.))
                .cursor_pointer()
                .text_size(px(13.))
                .when(on, |d| {
                    d.bg(raised).font_weight(FontWeight::MEDIUM).shadow(vec![BoxShadow {
                        color: hsla(0., 0., 0., 0.15),
                        offset: point(px(0.), px(1.)),
                        blur_radius: px(2.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                })
                .child(label)
                .on_click(move |_, _, cx| pick(cx))
        }))
}

pub fn open_settings(app: &mut OpenBoard, window: &mut Window, cx: &mut Context<OpenBoard>) {
    crate::settings_window::open(app, None, window, cx);
}

/// `appearance`: open on the Appearance pane (test views only).
pub fn open_settings_at(app: &mut OpenBoard, appearance: bool, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let pane = appearance.then_some(crate::settings::SettingsTab::Appearance);
    crate::settings_window::open(app, pane, window, cx);
}

// =====================================================================================
// Commit details
// =====================================================================================

/// What Git says about a linked commit: `git show --stat`, read-only, with Copy and GitHub links.
pub fn open_commit(details: openboard_core::CommitDetails, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    open(window, cx, move |dialog, window, cx| {
        let palette = Palette::of(cx);
        let max_h = window.viewport_size().height - px(260.);
        let (id, url) = (details.id.clone(), details.github_url.clone());
        let view = view.clone();
        dialog
            .w(px(720.))
            .margin_top(px(50.))
            .child(
                v_flex()
                    .gap(px(10.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Commit {}", &details.id[..7.min(details.id.len())])))
                    .child(muted(&palette, details.repository.clone()).text_size(px(12.)))
                    .child(
                        div()
                            .id("commit-text")
                            .max_h(max_h)
                            .overflow_y_scroll()
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(palette.text.opacity(if palette.dark { 0.06 } else { 0.04 }))
                            .font_family("Consolas")
                            .text_size(px(12.5))
                            .children(details.text.lines().map(|line| div().whitespace_nowrap().child(if line.is_empty() { " ".to_string() } else { line.to_string() }))),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(div().flex_1())
                            .when_some(url, |d, url| {
                                d.child(Button::new("commit-github").outline().rounded(px(999.)).label("Open on GitHub").on_click(move |_, _, cx| cx.open_url(&url)))
                            })
                            .child(Button::new("commit-copy").outline().rounded(px(999.)).label("Copy Full ID").on_click(move |_, _, cx| {
                                let id = id.clone();
                                let _ = view.update(cx, |app, cx| {
                                    app.copy_text(id.clone(), cx);
                                    app.info(format!("Copied {id}"), cx);
                                });
                            }))
                            .child(Button::new("commit-close").primary().rounded(px(999.)).label("Close").on_click(|_, window, cx| window.close_dialog(cx))),
                    ),
            )
    });
}

// =====================================================================================
// Confirmations and Import
// =====================================================================================

pub fn open_delete_task(_app: &mut OpenBoard, id: String, title: String, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    window.close_all_dialogs(cx);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (view, id) = (view.clone(), id.clone());
        alert
            .title("Delete work item?")
            .description(format!("“{title}” and its history will be deleted for good. Archive it instead to keep it."))
            .show_cancel(true)
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, window, cx| {
                let id = id.clone();
                let _ = view.update(cx, |app, cx| {
                    if app.selected.as_deref() == Some(id.as_str()) {
                        app.select(None, window, cx);
                    }
                    app.exec(cx, |s| s.delete_task(id));
                });
                true
            })
    });
}

pub fn open_delete_project(_app: &mut OpenBoard, id: String, name: String, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    window.close_all_dialogs(cx);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (view, id) = (view.clone(), id.clone());
        alert
            .title("Delete project?")
            .description(format!(
                "“{name}”, its lanes, labels, modules and every work item will be deleted for good. Archive it instead to keep it."
            ))
            .show_cancel(true)
            .ok_text("Delete project")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, window, cx| {
                let id = id.clone();
                let _ = view.update(cx, |app, cx| {
                    app.select(None, window, cx);
                    app.exec(cx, |s| s.delete_project(id));
                });
                true
            })
    });
}

pub struct DeleteLaneForm {
    app: View,
    lane: Lane,
    lanes: Vec<Lane>,
    target: String,
}

impl Render for DeleteLaneForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target_name = self.lanes.iter().find(|l| l.id == self.target).map(|l| l.name.clone()).unwrap_or_default();
        let form = cx.entity().downgrade();
        let choices: Vec<Lane> = self.lanes.iter().filter(|l| l.id != self.lane.id).cloned().collect();
        let current = self.target.clone();
        v_flex()
            .gap(px(10.))
            .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(format!("Delete the lane “{}”?", self.lane.name)))
            .child(
                h_flex().gap(px(8.)).child("Its work items move to:").child(
                    Button::new("lane-target").small().label(target_name).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
                        for l in &choices {
                            let (form, id) = (form.clone(), l.id.clone());
                            menu = menu.item(PopupMenuItem::new(l.name.clone()).checked(l.id == current).on_click(move |_, _, cx| {
                                let _ = form.update(cx, |this, cx| {
                                    this.target = id.clone();
                                    cx.notify();
                                });
                            }));
                        }
                        menu
                    }),
                ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(div().flex_1())
                    .child(Button::new("lane-cancel").label("Cancel").on_click(|_, window, cx| window.close_dialog(cx)))
                    .child(Button::new("lane-delete").danger().label("Delete lane").on_click(cx.listener(|this, _, window, cx| {
                        let (id, target) = (this.lane.id.clone(), this.target.clone());
                        let _ = this.app.update(cx, |app, cx| app.exec(cx, |s| s.delete_lane(id, target)));
                        window.close_dialog(cx);
                    }))),
            )
    }
}

pub fn open_delete_lane(app: &mut OpenBoard, lane: Lane, target: String, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    let lanes = app.data.lanes(&lane.project_id).clone();
    let form = cx.new(|_| DeleteLaneForm { app: view, lane, lanes, target });
    open(window, cx, move |dialog, _, _| dialog.w(px(440.)).child(form.clone()));
}

pub fn open_import(_app: &mut OpenBoard, json: String, name: String, window: &mut Window, cx: &mut Context<OpenBoard>) {
    let view = cx.entity().downgrade();
    let json = Rc::new(json);
    open(window, cx, move |dialog, _, _| {
        let (v1, v2, j1, j2) = (view.clone(), view.clone(), json.clone(), json.clone());
        dialog.w(px(460.)).child(
            v_flex()
                .gap(px(10.))
                .child(div().text_size(px(17.)).font_weight(FontWeight::SEMIBOLD).child(format!("Import “{name}”")))
                .child("Merge adds what the file holds and updates items with the same id. Replace deletes everything here first.")
                .child(
                    h_flex()
                        .gap(px(8.))
                        .child(div().flex_1())
                        .child(Button::new("import-cancel").label("Cancel").on_click(|_, window, cx| window.close_dialog(cx)))
                        .child(Button::new("import-replace").danger().label("Replace everything").on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let json = (*j1).clone();
                            let _ = v1.update(cx, |app, cx| app.do_import(json, ImportMode::Replace, window, cx));
                        }))
                        .child(Button::new("import-merge").primary().label("Merge").on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let json = (*j2).clone();
                            let _ = v2.update(cx, |app, cx| app.do_import(json, ImportMode::Merge, window, cx));
                        })),
                ),
        )
    });
}

