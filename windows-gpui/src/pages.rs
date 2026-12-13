//! The pages: Home, a project's Overview, Modules, Labels and Archived, plus the page header and
//! the work item row shared with the List view. Work items as Kanban or List are in `board.rs`.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use openboard_core::{Module, PinKind, Priority, Project, TaskItem, TaskLabel, TaskStatus};

use crate::app::{Command, Filters, OpenBoard};
use crate::data::Data;

use crate::settings::{Page, Settings};
use crate::theme::{self, Palette, icon, percent, progress_bar};
use crate::ui::{View, call, card_title, eid, line, muted, window_controls};
use crate::util;

impl OpenBoard {
    pub fn render_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match (self.page, self.current_project()) {
            (Page::Home, _) | (_, None) => self.render_home(window, cx).into_any_element(),
            (page, Some(p)) => {
                let body = match page {
                    Page::Overview => self.render_overview(&p, window, cx).into_any_element(),
                    Page::Items => self.render_items(&p, window, cx).into_any_element(),
                    Page::Modules => self.render_modules(&p, cx).into_any_element(),
                    Page::Labels => self.render_labels(&p, cx).into_any_element(),
                    Page::Archived => self.render_archived(&p, cx).into_any_element(),
                    Page::Home => div().into_any_element(),
                };
                v_flex().size_full().child(self.page_header(&p, page, window, cx)).child(div().flex_1().min_h_0().child(body)).into_any_element()
            }
        }
    }

    /// With the sidebar hidden, the window buttons and the button that brings it back move here.
    fn show_sidebar_button(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        (!self.settings.show_sidebar).then(|| {
            h_flex().gap(px(12.)).child(window_controls(window)).child(
                Button::new("show-sidebar")
                    .ghost()
                    .small()
                    .icon(IconName::PanelLeft)
                    .tooltip("Show sidebar (Ctrl+S)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.show_sidebar = true;
                        cx.notify();
                    })),
            )
        })
    }

    fn page_header(&mut self, p: &Project, page: Page, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let module = self.filters.module.as_deref().and_then(|m| self.data.module(&p.id, m)).filter(|_| page == Page::Items).cloned();
        let pid = p.id.clone();
        h_flex()
            .flex_shrink_0()
            .gap(px(10.))
            .h(px(52.))
            .pl(px(18.))
            .pr(px(14.))
            .border_b_1()
            .border_color(palette.card_border)
            .children(self.show_sidebar_button(window, cx))
            // Change Icon opens the icons under the badge; Rename turns the name into a field.
            .child({
                let icons = self.title_icons_open.then(|| {
                    let accent = theme::project_color(p);
                    let id = p.id.clone();
                    self.icon_picker(
                        "title",
                        &p.icon,
                        accent,
                        &palette,
                        std::rc::Rc::new(move |this: &mut OpenBoard, name: &str, cx: &mut Context<OpenBoard>| {
                            this.title_icons_open = false;
                            if let Some(p) = this.data.project(&id).cloned() {
                                let icon = name.to_string();
                                this.exec(cx, |s| s.update_project(Project { icon, ..p }));
                            }
                            cx.notify();
                        }),
                        std::rc::Rc::new(|this: &mut OpenBoard, cx: &mut Context<OpenBoard>| {
                            this.title_icons_open = false;
                            cx.notify();
                        }),
                        cx,
                    )
                });
                div().relative().child(theme::project_badge(p, 26.)).children(icons)
            })
            .child(if self.renaming_project {
                div().w(px(240.)).child(Input::new(&self.inputs.rename_project)).into_any_element()
            } else {
                div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(p.name.clone()).into_any_element()
            })
            .child(icon(Lucide::ChevronRight, 14., palette.faint))
            .child(
                h_flex()
                    .gap(px(6.))
                    .text_size(px(15.))
                    .text_color(palette.muted)
                    .when_some(page_icon(page), |d, glyph| d.child(icon(glyph, 15., palette.muted)))
                    .child(page.title()),
            )
            .when_some(module, |d, m| {
                d.child(icon(Lucide::ChevronRight, 14., palette.faint)).child(
                    h_flex()
                        .gap(px(6.))
                        .text_size(px(15.))
                        .text_color(palette.muted)
                        .child(icon(Lucide::Package, 14., palette.muted))
                        .child(m.name.clone()),
                )
            })
            // Rows on the board: a chip that names them, and its x turns them off.
            .when(page == Page::Items && !self.settings.list_view && self.settings.swimlanes != crate::settings::Swimlanes::None, |d| {
                d.child(
                    h_flex()
                        .id("swimlanes-chip")
                        .gap(px(5.))
                        .h(px(22.))
                        .pl(px(9.))
                        .pr(px(5.))
                        .rounded_full()
                        .bg(palette.muted.opacity(if palette.dark { 0.2 } else { 0.12 }))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("Swimlanes: {}", self.settings.swimlanes.name()))
                        .child(
                            div()
                                .id("swimlanes-off")
                                .size(px(14.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(palette.muted)
                                .cursor_pointer()
                                .child(icon(Lucide::X, 9., palette.page))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.swimlanes = crate::settings::Swimlanes::None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(self.menu_picker(
                "page-project-menu",
                Button::new("page-project-menu").ghost().small().child(theme::ellipsis(palette.accent)),
                crate::sidebar::project_entries(&pid),
                &palette,
                crate::menus::Side::Right,
                cx,
            ))
    }

    // ----- Home -----

    fn render_home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();

        let open: Vec<&TaskItem> = data.all_tasks().filter(|t| t.status != TaskStatus::Done).collect();
        let mut overdue: Vec<&TaskItem> = open.iter().copied().filter(|t| t.due_date.as_deref().is_some_and(util::is_overdue)).collect();
        overdue.sort_by(|a, b| a.due_date.cmp(&b.due_date));
        let mut week: Vec<&TaskItem> = open.iter().copied().filter(|t| t.due_date.as_deref().is_some_and(util::due_this_week)).collect();
        week.sort_by(|a, b| a.due_date.cmp(&b.due_date));
        let doing: Vec<&TaskItem> = open.iter().copied().filter(|t| t.status == TaskStatus::Doing).collect();

        let mut content = v_flex()
            .w_full()
            .max_w(px(1180.))
            .gap(px(14.))
            .children(self.show_sidebar_button(window, cx))
            .child(
                v_flex()
                    .mb(px(8.))
                    .child(div().text_size(px(30.)).font_weight(FontWeight::SEMIBOLD).child(util::greeting()))
                    .child(div().text_size(px(15.)).text_color(palette.muted).child(util::long_today())),
            );

        if data.projects.is_empty() {
            content = content.child(
                theme::card(&palette)
                    .gap(px(8.))
                    .child(div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child("Welcome to OpenBoard"))
                    .child("Plan, organize and execute: create a project, or import an OpenBoard export.")
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .mt(px(6.))
                            .child(
                                Button::new("welcome-new")
                                    .primary()
                                    .label("New project")
                                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::NewProject, window, cx))),
                            )
                            .child(
                                Button::new("welcome-import")
                                    .label("Import…")
                                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::Import, window, cx))),
                            )
                            .child(Button::new("welcome-sample").label("Load sample data").on_click(cx.listener(
                                |this, _, window, cx| {
                                    let sample = include_str!("../samples/sample-data.json").to_string();
                                    this.do_import(sample, openboard_core::ImportMode::Merge, window, cx);
                                },
                            ))),
                    ),
            );
        } else {
            content = content
                .child(
                    h_flex()
                        .items_start()
                        .gap(px(14.))
                        .child(self.home_card("overdue", icon(IconName::TriangleAlert, 16., palette.danger), "Overdue", &overdue, "Nothing overdue.", cx).flex_1().min_w_0())
                        .child(self.home_card("week", icon(Lucide::CalendarDays, 16., palette.accent), "Due this week", &week, "Nothing due this week.", cx).flex_1().min_w_0()),
                )
                .child(self.home_card("doing", theme::status_icon(TaskStatus::Doing, 16.), "In progress", &doing, "Nothing in progress.", cx))
                .child(
                    theme::card(&palette).child(card_title(icon(Lucide::SquareKanban, 16., palette.muted), "Projects")).child(
                        div().flex().flex_wrap().gap(px(12.)).children(data.projects.iter().map(|p| {
                            let (done, total) = Data::progress(data.tasks(&p.id));
                            let id = p.id.clone();
                            v_flex()
                                .id(eid("tile", &p.id))
                                .w(px(300.))
                                .p(px(14.))
                                .gap(px(8.))
                                .rounded(px(10.))
                                .bg(palette.lane)
                                .cursor_pointer()
                                .hover(|s| s.bg(palette.selected))
                                .child(
                                    h_flex()
                                        .gap(px(8.))
                                        .child(theme::project_badge(p, 24.))
                                        .child(line(p.name.clone()).flex_1().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD))
                                        .child(div().text_size(px(11.)).text_color(palette.muted).child(p.key.clone())),
                                )
                                .child(progress_bar(&palette, done, total, theme::project_color(p)))
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .text_size(px(12.))
                                        .text_color(palette.muted)
                                        .child(format!("{} open", total - done))
                                        .child(percent(done, total)),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| this.run(Command::OpenProject(id.clone()), window, cx)))
                        })),
                    ),
                );
        }

        div()
            .id("home")
            .size_full()
            .overflow_y_scroll()
            .child(div().flex().justify_center().px(px(28.)).pt(px(36.)).pb(px(24.)).child(content))
    }

    fn home_card(&self, id: &str, icon: impl IntoElement, title: &str, tasks: &[&TaskItem], empty: &str, cx: &mut Context<Self>) -> Div {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        theme::card(&palette)
            .child(card_title(icon, title.to_string()))
            .when(tasks.is_empty(), |d| d.child(muted(&palette, empty.to_string())))
            .children(tasks.iter().take(12).map(|t| {
                let tid = t.id.clone();
                task_row(&palette, &self.settings, &data, t, self.selected.as_deref() == Some(t.id.as_str()), true, &format!("{id}-{}", t.id))
                    .on_click(cx.listener(move |this, _, window, cx| this.open_task(&tid, window, cx)))
            }))
    }

    // ----- Overview -----

    fn render_overview(&mut self, p: &Project, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let tasks = data.tasks(&p.id);
        if self.overview_project.as_deref() != Some(p.id.as_str()) {
            self.overview_project = Some(p.id.clone());
            let notes = p.notes.clone();
            self.inputs.overview_notes.update(cx, |s, cx| s.set_value(notes, window, cx));
        }

        // The page's width, to rearrange the cards in a narrow window: what the window leaves
        // after the sidebar, the open panel and the page's margins.
        let mut room = f32::from(window.viewport_size().width) - 56.;
        if self.settings.show_sidebar {
            room -= self.settings.sidebar_width;
        }
        if self.selected.is_some() {
            room -= self.settings.panel_width;
        }
        let four_stats = room >= 640.;
        let two_columns = room >= 720.;

        let count = |s: TaskStatus| tasks.iter().filter(|t| t.status == s).count();
        let open = tasks.iter().filter(|t| t.status != TaskStatus::Done).count();
        let overdue =
            tasks.iter().filter(|t| t.status != TaskStatus::Done && t.due_date.as_deref().is_some_and(util::is_overdue)).count();
        let done_color = theme::status_color(TaskStatus::Done);
        let doing_color = theme::status_color(TaskStatus::Doing);

        // ----- Numbers -----
        let stat = |lead: AnyElement, name: &'static str, tint: Option<Hsla>, n: usize| {
            theme::card(&palette)
                .flex_1()
                .min_w_0()
                .px(px(14.))
                .py(px(12.))
                .gap(px(6.))
                .child(
                    h_flex()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tint.unwrap_or(palette.muted))
                        .child(lead)
                        .child(line(name)),
                )
                .child(div().text_size(px(26.)).font_weight(FontWeight::SEMIBOLD).child(n.to_string()))
        };
        let stats = [
            stat(theme::status_icon(TaskStatus::Todo, 13.).into_any_element(), "Open", None, open),
            stat(theme::status_icon(TaskStatus::Doing, 13.).into_any_element(), "In progress", Some(doing_color), count(TaskStatus::Doing)),
            stat(icon(Lucide::CircleAlert, 13., palette.danger).into_any_element(), "Overdue", Some(palette.danger), overdue),
            stat(theme::status_icon(TaskStatus::Done, 13.).into_any_element(), "Done", Some(done_color), count(TaskStatus::Done)),
        ];
        let stats = if four_stats {
            h_flex().gap(px(12.)).children(stats).into_any_element()
        } else {
            let [a, b, c, d] = stats;
            v_flex()
                .gap(px(12.))
                .child(h_flex().gap(px(12.)).child(a).child(b))
                .child(h_flex().gap(px(12.)).child(c).child(d))
                .into_any_element()
        };

        // ----- Progress: one bar split by state -----
        let (done, total) = Data::progress(tasks);
        let parts = [
            (TaskStatus::Done, "Done", done_color),
            (TaskStatus::Doing, "In Progress", doing_color),
            (TaskStatus::Todo, "To Do", palette.muted),
            (TaskStatus::Backlog, "Backlog", palette.faint.opacity(0.55)),
        ];
        let bar = h_flex().w_full().h(px(8.)).gap(px(3.)).children(parts.iter().filter(|(s, ..)| count(*s) > 0).map(|(s, _, c)| {
            div().h_full().rounded(px(4.)).bg(*c).flex_grow(count(*s) as f32).flex_basis(px(0.)).min_w(px(6.))
        }));
        let bar = if total == 0 { div().w_full().h(px(8.)).rounded(px(4.)).bg(palette.progress_back).into_any_element() } else { bar.into_any_element() };
        let legend = h_flex()
            .gap(px(14.))
            .flex_wrap()
            .text_size(px(12.))
            .text_color(palette.muted)
            .children(parts.iter().map(|(s, name, c)| h_flex().gap(px(6.)).child(theme::dot(*c, 8.)).child(format!("{name} {}", count(*s)))));
        let progress = theme::card(&palette)
            .gap(px(12.))
            .child(card_title(icon(Lucide::ChartNoAxesColumnIncreasing, 16., palette.text), "Progress").mb(px(0.)))
            .child(bar)
            .child(
                h_flex()
                    .gap(px(12.))
                    .items_start()
                    .child(legend.flex_1().min_w_0())
                    .child(div().flex_shrink_0().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(format!("{} done", percent(done, total)))),
            );

        // ----- Due soon and recently completed -----
        let small_row = |t: &TaskItem, trailing: Vec<AnyElement>, faded: bool, id: &str, cx: &mut Context<Self>| {
            let tid = t.id.clone();
            h_flex()
                .id(eid(id, &t.id))
                .gap(px(10.))
                .h(px(28.))
                .px(px(6.))
                .mx(px(-6.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|s| s.bg(palette.hover))
                .child(theme::kind_icon(t.kind))
                .child(div().flex_shrink_0().w(px(56.)).text_size(px(12.)).text_color(palette.muted).child(line(data.key(t))))
                .child(line(t.title.clone()).flex_1().text_size(px(13.)).when(faded, |d| d.text_color(palette.muted)))
                .child(h_flex().flex_shrink_0().gap(px(6.)).children(trailing))
                .on_click(cx.listener(move |this, _, window, cx| this.open_task(&tid, window, cx)))
        };
        let mut due: Vec<&TaskItem> = tasks.iter().filter(|t| t.status != TaskStatus::Done && t.due_date.is_some()).collect();
        due.sort_by(|a, b| a.due_date.cmp(&b.due_date));
        let due_rows: Vec<AnyElement> = due
            .iter()
            .take(6)
            .map(|t| {
                let d = t.due_date.clone().unwrap_or_default();
                let late = util::is_overdue(&d);
                let color = if late { palette.danger } else { palette.muted };
                let mut trailing = Vec::new();
                if t.priority != Priority::NoPriority {
                    trailing.push(theme::priority_icon(t.priority, &palette).into_any_element());
                }
                trailing.push(
                    theme::chip(&palette)
                        .text_color(color)
                        .when(late, |c| c.border_color(palette.danger.opacity(0.5)))
                        .child(icon(Lucide::Calendar, 11., color))
                        .child(util::due_label(&d))
                        .into_any_element(),
                );
                small_row(t, trailing, false, "ov-due", cx).into_any_element()
            })
            .collect();
        let due_card = theme::card(&palette)
            .flex_1()
            .min_w_0()
            .child(card_title(icon(Lucide::CalendarDays, 16., palette.text), "Due soon"))
            .when(due_rows.is_empty(), |d| d.child(muted(&palette, "Nothing has a due date.")))
            .children(due_rows);

        let mut finished: Vec<&TaskItem> = tasks.iter().filter(|t| t.status == TaskStatus::Done).collect();
        finished.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        let finished_rows: Vec<AnyElement> =
            finished.iter().take(6).map(|t| small_row(t, Vec::new(), true, "ov-done", cx).into_any_element()).collect();
        let finished_card = theme::card(&palette)
            .flex_1()
            .min_w_0()
            .child(card_title(icon(Lucide::CircleCheck, 16., palette.text), "Recently completed"))
            .when(finished_rows.is_empty(), |d| d.child(muted(&palette, "Nothing finished yet.")))
            .children(finished_rows);

        // ----- Labels and modules: how much of each is done -----
        let meter = |id: SharedString, lead: Option<AnyElement>, name: String, d: usize, n: usize| {
            v_flex()
                .id(id)
                .gap(px(6.))
                .py(px(4.))
                .cursor_pointer()
                .child(
                    h_flex()
                        .gap(px(8.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .children(lead)
                        .child(line(name).flex_1())
                        .child(div().text_size(px(11.)).text_color(palette.muted).child(format!("{d}/{n}"))),
                )
                .child(progress_bar(&palette, d, n, palette.accent))
        };
        let labels: Vec<AnyElement> = data
            .labels(&p.id)
            .iter()
            .map(|l| {
                let lt: Vec<TaskItem> = tasks.iter().filter(|t| t.label_ids.contains(&l.id)).cloned().collect();
                let (d, n) = Data::progress(&lt);
                let lid = l.id.clone();
                meter(SharedString::from(format!("ov-label-{}", l.id)), Some(theme::dot(theme::named_color(&l.color), 8.).into_any_element()), l.name.clone(), d, n)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.page = Page::Items;
                        this.filters = Filters { labels: vec![lid.clone()], ..Default::default() };
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let labels_card = theme::card(&palette)
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(card_title(icon(Lucide::Tag, 16., palette.text), "Labels"))
            .when(labels.is_empty(), |d| d.child(muted(&palette, "No labels yet.")))
            .children(labels);
        let modules: Vec<AnyElement> = data
            .modules(&p.id)
            .iter()
            .map(|m| {
                let mt: Vec<TaskItem> = tasks.iter().filter(|t| t.module_id.as_deref() == Some(m.id.as_str())).cloned().collect();
                let (d, n) = Data::progress(&mt);
                let (pid, mid) = (p.id.clone(), m.id.clone());
                meter(SharedString::from(format!("ov-module-{}", m.id)), None, m.name.clone(), d, n)
                    .on_click(cx.listener(move |this, _, window, cx| this.run(Command::OpenModule(pid.clone(), mid.clone()), window, cx)))
                    .into_any_element()
            })
            .collect();
        let modules_card = theme::card(&palette)
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(card_title(icon(Lucide::Package, 16., palette.text), "Modules"))
            .when(modules.is_empty(), |d| d.child(muted(&palette, "No modules yet.")))
            .children(modules);

        // Side by side when there is room, one under the other when not.
        let pair = |a: Div, b: Div| {
            if two_columns {
                h_flex().items_start().gap(px(14.)).child(a).child(b).into_any_element()
            } else {
                v_flex().gap(px(14.)).child(a).child(b).into_any_element()
            }
        };

        let header = h_flex()
            .gap(px(14.))
            .items_start()
            .child(theme::project_badge(p, 48.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(p.name.clone()))
                    // The description, edited in place.
                    .child(div().mx(px(-4.)).text_color(palette.muted).child(Textarea::new(&self.inputs.overview_notes).appearance(false).xsmall().text_color(palette.muted)))
                    .child(div().text_size(px(11.)).text_color(palette.faint).child(format!("Key {}  ·  created {}", p.key, util::format_millis(p.created_at)))),
            )
            .child(
                Button::new("ov-settings")
                    .outline()
                    .small()
                    .rounded(px(999.))
                    .px(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .label("Edit project…")
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::ProjectSettings, window, cx))),
            );

        div().id("overview").size_full().overflow_y_scroll().child(
            v_flex()
                .px(px(28.))
                .py(px(22.))
                .gap(px(14.))
                .max_w(px(1180.))
                .child(header)
                .child(stats)
                .child(progress)
                .child(pair(due_card, finished_card))
                .child(pair(labels_card, modules_card)),
        )
    }

    // ----- Modules -----

    fn render_modules(&mut self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let tasks = data.tasks(&p.id);
        let modules = data.modules(&p.id);

        let add = h_flex()
            .gap(px(8.))
            .child(Input::new(&self.inputs.module_name).w(px(220.)))
            .child(Input::new(&self.inputs.module_desc).w(px(320.)))
            .child(
                Button::new("add-module")
                    .primary()
                    .label("Add module")
                    .on_click(cx.listener(|this, _, window, cx| this.add_module(window, cx))),
            );

        let cards = modules.iter().enumerate().map(|(i, m)| {
            let mt: Vec<TaskItem> = tasks.iter().filter(|t| t.module_id.as_deref() == Some(m.id.as_str())).cloned().collect();
            let (done, total) = Data::progress(&mt);
            let card = theme::card(&palette).gap(px(6.));
            if self.editing_module.as_deref() == Some(m.id.as_str()) {
                let m2 = m.clone();
                return card
                    .child(Input::new(&self.inputs.edit_module_name).w(px(300.)))
                    .child(Input::new(&self.inputs.edit_module_desc))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(Button::new("module-save").primary().small().label("Save").on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let name = this.inputs.edit_module_name.read(cx).value().trim().to_string();
                                    let description = this.inputs.edit_module_desc.read(cx).value().trim().to_string();
                                    this.editing_module = None;
                                    if !name.is_empty() {
                                        this.exec(cx, |s| s.update_module(Module { name, description, ..m2.clone() }));
                                    }
                                    cx.notify();
                                },
                            )))
                            .child(Button::new("module-cancel").small().label("Cancel").on_click(cx.listener(|this, _, _, cx| {
                                this.editing_module = None;
                                cx.notify();
                            }))),
                    );
            }
            let (pid, mid) = (p.id.clone(), m.id.clone());
            let pinned = data.pins(&p.id).iter().any(|x| x.item_id == m.id);
            let previous_place = (i > 0).then(|| (i - 1) as u32);
            let menu = self.menu_picker(
                SharedString::from(format!("module-menu:{}", m.id)),
                Button::new(eid("module-menu", &m.id)).ghost().xsmall().child(theme::ellipsis(palette.accent)),
                module_entries(m, &p.id, pinned, previous_place),
                &palette,
                crate::menus::Side::Right,
                cx,
            );
            card.child(
                h_flex()
                    .gap(px(8.))
                    .child(icon(Lucide::Package, 16., palette.muted))
                    .child(
                        div()
                            .id(eid("module-name", &m.id))
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|s| s.underline())
                            .child(m.name.clone())
                            .on_click(cx.listener(move |this, _, window, cx| this.run(Command::OpenModule(pid.clone(), mid.clone()), window, cx))),
                    )
                    .child(div().flex_1())
                    .child(muted(&palette, format!("{done}/{total} done · {}", percent(done, total))))
                    .child(menu),
            )
            .when(!m.description.is_empty(), |d| d.child(muted(&palette, m.description.clone())))
            .child(progress_bar(&palette, done, total, theme::project_color(p)))
        });

        div().id("modules").size_full().overflow_y_scroll().child(
            v_flex()
                .px(px(28.))
                .py(px(20.))
                .gap(px(10.))
                .child(add)
                .child(div().h(px(4.)))
                .when(modules.is_empty(), |d| {
                    d.child(muted(&palette, "No modules yet. Modules group work items into parts of the project, like Launch or Blog."))
                })
                .children(cards),
        )
    }

    // ----- Labels -----

    fn render_labels(&mut self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let tasks = data.tasks(&p.id);
        let view = cx.entity().downgrade();
        let labels = data.labels(&p.id);

        let new_color = self.new_label_color.clone();
        let add = h_flex()
            .gap(px(8.))
            .child(color_button("new-label-color", &new_color, &view, |this, color, _, cx| {
                this.new_label_color = color;
                cx.notify();
            }))
            .child(Input::new(&self.inputs.label_name).w(px(240.)))
            .child(
                Button::new("add-label")
                    .primary()
                    .label("Add label")
                    .on_click(cx.listener(|this, _, window, cx| this.add_label(window, cx))),
            );

        let rows = labels.iter().map(|l| {
            let n = tasks.iter().filter(|t| t.label_ids.contains(&l.id)).count();
            let done = tasks.iter().filter(|t| t.label_ids.contains(&l.id) && t.status == TaskStatus::Done).count();
            let editing = self.editing_label.as_deref() == Some(l.id.as_str());
            let (l1, l2, l3, l4) = (l.clone(), l.clone(), l.clone(), l.clone());
            h_flex()
                .gap(px(10.))
                .py(px(8.))
                .border_b_1()
                .border_color(palette.card_border)
                .child(color_button(&format!("label-color-{}", l.id), &l.color, &view, move |this, color, _, cx| {
                    this.exec(cx, |s| s.update_label(TaskLabel { color, ..l1.clone() }));
                }))
                .child(if editing {
                    Input::new(&self.inputs.edit_label).w(px(220.)).into_any_element()
                } else {
                    div()
                        .id(eid("label-name", &l.id))
                        .text_size(px(15.))
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .child(l.name.clone())
                        .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                            if e.click_count() >= 2 {
                                this.editing_label = Some(l2.id.clone());
                                OpenBoard::edit_field(&this.inputs.edit_label, &l2.name, window, cx);
                            } else {
                                this.page = Page::Items;
                                this.filters = Filters { labels: vec![l2.id.clone()], ..Default::default() };
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .child(div().flex_1())
                // Progress on the same line, so the row keeps its height: count, bar, percent.
                .child(muted(&palette, format!("{done} of {n} done")).text_size(px(12.)).flex_shrink_0())
                .child(div().w(px(160.)).flex_shrink_0().child(progress_bar(&palette, done, n, palette.accent)))
                .child(div().w(px(38.)).flex_shrink_0().text_right().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).child(percent(done, n)))
                .child(Button::new(eid("label-rename", &l.id)).ghost().xsmall().icon(Lucide::SquarePen).tooltip("Rename").on_click(
                    cx.listener(move |this, _, window, cx| {
                        this.editing_label = Some(l3.id.clone());
                        OpenBoard::edit_field(&this.inputs.edit_label, &l3.name, window, cx);
                        cx.notify();
                    }),
                ))
                .child(Button::new(eid("label-delete", &l.id)).ghost().xsmall().icon(Lucide::Trash).tooltip("Delete label").on_click(
                    cx.listener(move |this, _, _, cx| {
                        let id = l4.id.clone();
                        this.exec(cx, |s| s.delete_label(id));
                    }),
                ))
        });

        div().id("labels").size_full().overflow_y_scroll().child(
            v_flex().px(px(28.)).py(px(20.)).gap(px(14.)).child(add).child(
                theme::card(&palette)
                    .py(px(8.))
                    .when(labels.is_empty(), |d| d.child(muted(&palette, "No labels yet.")))
                    .children(rows),
            ),
        )
    }

    // ----- Archived -----

    fn render_archived(&mut self, p: &Project, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let list = data.archived(&p.id);
        let rows = list.iter().map(|t| {
            let (a, b, c) = (t.id.clone(), t.id.clone(), t.id.clone());
            h_flex()
                .gap(px(10.))
                .py(px(8.))
                .border_b_1()
                .border_color(palette.card_border)
                .child(theme::kind_icon(t.kind))
                .child(muted(&palette, data.key(t)))
                .child(
                    div()
                        .id(eid("archived", &t.id))
                        .flex_1()
                        .min_w_0()
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .child(line(t.title.clone()))
                        .on_click(cx.listener(move |this, _, window, cx| this.select(Some(a.clone()), window, cx))),
                )
                .when_some(t.archived_at, |d, at| {
                    d.child(div().text_size(px(12.)).text_color(palette.muted).child(format!("archived {}", util::format_millis(at))))
                })
                .child(Button::new(eid("restore", &t.id)).small().label("Restore").on_click(cx.listener(move |this, _, _, cx| {
                    let id = b.clone();
                    this.exec(cx, |s| s.restore_task(id));
                    this.reveal_all(cx);
                })))
                .child(
                    Button::new(eid("delete", &t.id))
                        .small()
                        .danger()
                        .label("Delete…")
                        .on_click(cx.listener(move |this, _, window, cx| this.confirm_delete_task(&c, window, cx))),
                )
        });
        div().id("archived").size_full().overflow_y_scroll().child(
            v_flex()
                .px(px(28.))
                .py(px(20.))
                .child(muted(&palette, "Archived work items are off the board and out of search. Their history is kept.").mb(px(10.)))
                .when(list.is_empty(), |d| d.child(muted(&palette, "Nothing archived.")))
                .children(rows),
        )
    }
}

/// The module card's menu.
fn module_entries(m: &Module, pid: &str, pinned: bool, previous_place: Option<u32>) -> Vec<crate::menus::Entry> {
    use crate::menus::Entry;
    let (m1, m2, m3, m4, m5) = (m.clone(), m.clone(), m.clone(), m.clone(), m.clone());
    let (p1, p2) = (pid.to_string(), pid.to_string());
    let mut entries = vec![
        Entry::act("Show work items", move |this, window, cx| this.run(Command::OpenModule(p1.clone(), m1.id.clone()), window, cx)),
        Entry::act("Edit", move |this, window, cx| {
            this.editing_module = Some(m2.id.clone());
            OpenBoard::edit_field(&this.inputs.edit_module_desc, &m2.description, window, cx);
            OpenBoard::edit_field(&this.inputs.edit_module_name, &m2.name, window, cx);
            cx.notify();
        }),
        Entry::new(if pinned { "Unpin" } else { "Pin to sidebar" }, false, move |this, cx| this.toggle_pin(PinKind::Module, &m3.id, &p2, cx)),
    ];
    if let Some(place) = previous_place {
        entries.push(Entry::new("Move up", false, move |this, cx| {
            let id = m4.id.clone();
            this.exec(cx, |s| s.move_module(id, place));
        }));
    }
    entries.push(Entry::Separator);
    entries.push(
        Entry::new("Delete module", false, move |this, cx| {
            let id = m5.id.clone();
            this.exec(cx, |s| s.delete_module(id));
        })
        .danger(),
    );
    entries
}

/// A button showing a color dot that opens the list of named colors.
fn color_button(
    id: &str,
    current: &str,
    view: &View,
    on_pick: impl Fn(&mut OpenBoard, String, &mut Window, &mut Context<OpenBoard>) + Clone + 'static,
) -> impl IntoElement {
    let view = view.clone();
    let current = current.to_string();
    Button::new(SharedString::from(id.to_string()))
        .ghost()
        .small()
        .child(theme::dot(theme::named_color(&current), 12.))
        .dropdown_menu(move |mut menu, _, _| {
            for name in theme::COLOR_NAMES {
                let pick = on_pick.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        h_flex().gap(px(8.)).child(theme::dot(theme::named_color(name), 10.)).child(name)
                    })
                    .checked(current == name)
                    .on_click(call(&view, move |this, window, cx| pick(this, name.to_string(), window, cx))),
                );
            }
            menu
        })
}

/// The chips at the end of a list row or under a card's title.
pub fn task_chips(palette: &Palette, settings: &Settings, data: &Data, t: &TaskItem, show_project: bool) -> Vec<AnyElement> {
    let mut chips: Vec<AnyElement> = Vec::new();
    if settings.card_priority && t.priority != Priority::NoPriority {
        chips.push(theme::chip(palette).px(px(4.)).child(theme::priority_icon(t.priority, palette)).into_any_element());
    }
    if settings.card_labels {
        for id in &t.label_ids {
            if let Some(l) = data.label(&t.project_id, id) {
                chips.push(
                    theme::chip(palette)
                        .child(theme::dot(theme::named_color(&l.color), 7.))
                        .child(l.name.clone())
                        .into_any_element(),
                );
            }
        }
    }
    if settings.card_module {
        if let Some(m) = t.module_id.as_deref().and_then(|m| data.module(&t.project_id, m)) {
            chips.push(theme::chip(palette).child(icon(Lucide::Package, 12., palette.muted)).child(m.name.clone()).into_any_element());
        }
    }
    if settings.card_due {
        if let Some(due) = &t.due_date {
            let late = util::is_overdue(due) && t.status != TaskStatus::Done;
            let color = if late { palette.danger } else { palette.muted };
            chips.push(
                theme::chip(palette)
                    .text_color(color)
                    .child(icon(Lucide::Calendar, 12., color))
                    .child(util::due_label(due))
                    .into_any_element(),
            );
        }
    }
    if show_project {
        if let Some(p) = data.project(&t.project_id) {
            chips.push(theme::project_badge(p, 18.).into_any_element());
        }
    }
    chips
}

/// One line: type, id, title, then its chips on the right.
pub fn task_row(palette: &Palette, settings: &Settings, data: &Data, t: &TaskItem, selected: bool, show_project: bool, id: &str) -> Stateful<Div> {
    let hover = palette.hover;
    h_flex()
        .id(eid("row", id))
        .gap(px(8.))
        .h(px(32.))
        .px(px(6.))
        .rounded(px(6.))
        .cursor_pointer()
        .when(selected, |d| d.bg(palette.selected))
        .when(!selected, |d| d.hover(move |s| s.bg(hover)))
        .child(theme::kind_icon(t.kind))
        .child(div().flex_shrink_0().w(px(62.)).text_size(px(13.)).text_color(palette.muted).child(line(data.key(t))))
        .child(line(t.title.clone()).flex_1().when(t.status == TaskStatus::Done, |d| {
            let d = d.text_color(palette.muted);
            if settings.strike_done { d.line_through() } else { d }
        }))
        .child(h_flex().flex_shrink_0().gap(px(4.)).children(task_chips(palette, settings, data, t, show_project)))
}


/// The sidebar icon of a page, shown beside its name in the page header.
fn page_icon(page: Page) -> Option<Lucide> {
    Some(match page {
        Page::Overview => Lucide::LayoutGrid,
        Page::Items => Lucide::Layers,
        Page::Modules => Lucide::Package,
        Page::Labels => Lucide::Tag,
        Page::Archived => Lucide::Archive,
        _ => return None,
    })
}
