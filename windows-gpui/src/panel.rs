//! The selected work item, on the right: Details (title, properties, notes) and History.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::date_picker::DatePicker;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::{PinKind, Project, TaskItem, TaskStatus};

use crate::app::{OpenBoard, PanelTab};
use crate::data::Data;
use crate::theme::{self, Palette, icon, mix};
use crate::ui::{glass, hover_bg, muted, tinted};
use std::rc::Rc;
use crate::util;

impl OpenBoard {
    pub fn render_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.data.clone();
        let Some(task) = self.selected_task() else { return div().into_any_element() };
        let Some(project) = data.project(&task.project_id).cloned() else { return div().into_any_element() };
        // The panel takes the project's light or dark look, like the sidebar.
        let palette = theme::sidebar_palette(Some(&project), cx);
        let pinned = data.pins(&project.id).iter().any(|p| p.item_id == task.id);

        let current = self.tab;
        let tab = |id: &'static str, label: &'static str, which: PanelTab, cx: &mut Context<Self>| {
            let on = which == current;
            div()
                .id(id)
                .flex_1()
                .h(px(26.))
                .px(px(12.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(on, |d| d.text_color(white()))
                .when(!on, |d| d.text_color(palette.text).hover(|d| d.bg(hover_bg(&palette))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.tab != which {
                        this.tab_switch = (this.tab, this.tab_switch.1 + 1);
                        this.tab = which;
                    }
                    cx.notify();
                }))
        };
        // The blue pill slides under the tabs from the one left to the one picked.
        let slot = |t: PanelTab| if t == PanelTab::Details { 0. } else { 0.5 };
        let (from, to) = (slot(self.tab_switch.0), slot(self.tab));
        let switch_count = self.tab_switch.1;
        let pill = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(relative(0.5))
            .left(relative(to))
            .rounded_full()
            .bg(palette.accent)
            .shadow_xs()
            .with_animation(
                ElementId::NamedInteger("tab-pill".into(), switch_count as u64),
                Animation::new(std::time::Duration::from_millis(260)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |d, t| d.left(relative(from + (to - from) * t)),
            );
        let (tid, pid) = (task.id.clone(), project.id.clone());
        let open_id = task.id.clone();
        let tabs = glass(h_flex().flex_1().p(px(3.)).rounded_full(), &palette).child(
            h_flex()
                .flex_1()
                .relative()
                .child(pill)
                .child(tab("tab-details", "Details", PanelTab::Details, cx))
                .child(tab("tab-history", "History", PanelTab::History, cx)),
        );
        let bar = h_flex()
            .gap(px(6.))
            .h(px(36.))
            .child(tabs)
            .child(
                round_button("pin", cx, if pinned { Lucide::PinOff } else { Lucide::Pin }, &palette)
                    .tooltip(if pinned { "Unpin" } else { "Pin to sidebar" })
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_pin(PinKind::Task, &tid, &pid, cx))),
            )
            .child(
                round_button("expand-task", cx, Lucide::Maximize2, &palette)
                    .tooltip("Open (Ctrl+O)")
                    .on_click(cx.listener(move |this, _, window, cx| crate::dialogs::open_edit_task(this, &open_id, window, cx))),
            )
            .child(
                round_button("close-panel", cx, Lucide::X, &palette)
                    .tooltip("Close (Esc)")
                    .on_click(cx.listener(|this, _, window, cx| this.select(None, window, cx))),
            );

        let body = match self.tab {
            PanelTab::Details => self.details(&data, &project, &task, &palette, window, cx).into_any_element(),
            PanelTab::History => group(&palette).p(px(12.)).child(self.history_list(&palette)).into_any_element(),
        };
        v_flex()
            .size_full()
            .pt(px(8.))
            .pr(px(10.))
            .pb(px(8.))
            .text_color(palette.text)
            .child(bar)
            // The content fades in under the sliding tab.
            .child(div().id("panel-scroll").flex_1().min_h_0().mt(px(8.)).overflow_y_scroll().child(
                div().child(body).with_animation(
                    ElementId::NamedInteger("tab-fade".into(), switch_count as u64),
                    Animation::new(std::time::Duration::from_millis(220)),
                    |d, t| d.opacity(t),
                ),
            ))
            .into_any_element()
    }

    fn details(&mut self, data: &Data, project: &Project, task: &TaskItem, palette: &Palette, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = data.key(task);
        let lane_name = data.lane(&task.project_id, &task.lane_id).map(|l| l.name.clone()).unwrap_or_default();
        let p = *palette;

        // ----- Breadcrumb and title -----
        let breadcrumb = h_flex()
            .gap(px(6.))
            .text_size(px(12.5))
            .text_color(palette.muted)
            .child(theme::project_badge(project, 16.))
            .child(project.name.clone())
            .child(icon(Lucide::ChevronRight, 11., palette.muted))
            .child(div().text_color(palette.text).child(key.clone()))
            .child(div().flex_1())
            .child(
                round_button("copy-id", cx, Lucide::Copy, palette)
                    .tooltip("Copy id")
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_text(key.clone(), cx))),
            );
        let archived = task.archived_at.is_some();
        let id1 = task.id.clone();
        let header = group(palette)
            .p(px(12.))
            .gap(px(6.))
            .child(breadcrumb)
            // The size goes on a wrapper too: the field measures its rows with the inherited line height.
            .child(
                div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(
                    Textarea::new(&self.inputs.title)
                        .appearance(false)
                        .xsmall()
                        .mx(px(-4.))
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text),
                ),
            )
            .when(archived, |d| {
                d.child(
                    h_flex().gap(px(8.)).child(muted(palette, "This work item is archived.")).child(
                        capsule("restore", palette, cx).child(label(palette, "Restore")).on_click(cx.listener(move |this, _, _, cx| {
                            let id = id1.clone();
                            this.exec(cx, |s| s.restore_task(id));
                        })),
                    ),
                )
            });

        // ----- Properties -----
        // Each picker opens a glass menu drawn by us, in the panel's light or dark look.
        let status = {
            let entries = data
                .lanes(&task.project_id)
                .iter()
                .map(|lane| {
                    let (id, lane_id) = (task.id.clone(), lane.id.clone());
                    Entry::new(lane.name.clone(), lane.id == task.lane_id, move |this, cx| this.move_task(id.clone(), lane_id.clone(), 0, cx))
                })
                .collect();
            let button = picker("status", palette, cx, Some(theme::status_icon(task.status, 13.).into_any_element()), lane_name);
            self.menu_picker("status", button, entries, palette, cx)
        };
        let kind = {
            let entries = theme::KINDS
                .into_iter()
                .map(|k| {
                    let t = task.clone();
                    Entry::new(theme::kind_name(k), t.kind == k, move |this, cx| this.update_task(TaskItem { kind: k, ..t.clone() }, cx))
                        .lead(move || theme::kind_icon(k).into_any_element())
                })
                .collect();
            let button = picker("kind", palette, cx, Some(theme::kind_icon(task.kind).into_any_element()), theme::kind_name(task.kind));
            self.menu_picker("kind", button, entries, palette, cx)
        };
        let priority = {
            let entries = theme::PRIORITIES
                .into_iter()
                .map(|pr| {
                    let t = task.clone();
                    Entry::new(theme::priority_name(pr), t.priority == pr, move |this, cx| this.update_task(TaskItem { priority: pr, ..t.clone() }, cx))
                        .lead(move || theme::priority_icon(pr, &p).into_any_element())
                })
                .collect();
            let button = picker("priority", palette, cx, Some(theme::priority_icon(task.priority, palette).into_any_element()), theme::priority_name(task.priority));
            self.menu_picker("priority", button, entries, palette, cx)
        };
        let labels = {
            let chips = task.label_ids.iter().filter_map(|id| data.label(&task.project_id, id)).map(|l| {
                let color = theme::named_color(&l.color);
                h_flex()
                    .gap(px(5.))
                    .h(px(22.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(color.opacity(if p.dark { 0.24 } else { 0.14 }))
                    .text_size(px(12.))
                    .text_color(palette.text)
                    .child(theme::dot(color, 7.))
                    .child(l.name.clone())
            });
            let entries = data
                .labels(&task.project_id)
                .iter()
                .map(|l| {
                    let (t, lid) = (task.clone(), l.id.clone());
                    let color = theme::named_color(&l.color);
                    Entry::new(l.name.clone(), t.label_ids.contains(&l.id), move |this, cx| {
                        let mut ids = t.label_ids.clone();
                        if ids.contains(&lid) {
                            ids.retain(|x| x != &lid);
                        } else {
                            ids.push(lid.clone());
                        }
                        let id = t.id.clone();
                        this.exec(cx, |s| s.set_task_labels(id, ids));
                    })
                    .lead(move || theme::dot(color, 9.).into_any_element())
                    .keep_open()
                })
                .collect();
            let button = glass(tinted(Button::new("labels-add").xsmall(), palette, cx).rounded(px(999.)).size(px(22.)).p_0().justify_center(), palette)
                .child(theme::thin_plus(12., palette.text))
                .tooltip("Labels");
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .items_center()
                .gap(px(4.))
                .children(chips)
                .child(self.menu_picker("labels", button, entries, palette, cx))
        };
        let has_due = task.due_date.is_some();
        let due_task = task.clone();
        let due_switch = crate::ui::toggle("due-switch", has_due, cx.listener(move |this, on: &bool, _, cx| {
            let due_date = on.then(|| util::date_string(util::today()));
            this.update_task(TaskItem { due_date, ..due_task.clone() }, cx);
        }));
        let due_field = task.due_date.clone().map(|due| {
            let late = util::is_overdue(&due) && task.status != TaskStatus::Done;
            h_flex()
                .gap(px(8.))
                .child(div().text_size(px(12.)).text_color(if late { palette.danger } else { palette.muted }).child(util::due_label(&due)))
                .child(
                    glass(DatePicker::new(&self.inputs.due).xsmall().appearance(false).placeholder("Date"), palette)
                        .w(px(124.))
                        .h(px(24.))
                        .rounded(px(999.))
                        .px(px(10.))
                        .text_color(palette.text),
                )
        });
        let module = {
            let name = task
                .module_id
                .as_deref()
                .and_then(|m| data.module(&task.project_id, m))
                .map(|m| m.name.clone())
                .unwrap_or_else(|| "None".into());
            let t0 = task.clone();
            let mut entries = vec![Entry::new("None", task.module_id.is_none(), move |this, cx| {
                this.update_task(TaskItem { module_id: None, ..t0.clone() }, cx)
            })];
            entries.extend(data.modules(&task.project_id).iter().map(|m| {
                let (t, mid) = (task.clone(), m.id.clone());
                Entry::new(m.name.clone(), task.module_id.as_deref() == Some(m.id.as_str()), move |this, cx| {
                    this.update_task(TaskItem { module_id: Some(mid.clone()), ..t.clone() }, cx)
                })
            }));
            let button = picker("module", palette, cx, None, name);
            self.menu_picker("module", button, entries, palette, cx)
        };
        let properties = group(palette)
            .child(property(palette, Lucide::CircleDashed, "Status", status.into_any_element(), true))
            .child(property(palette, Lucide::LayoutGrid, "Type", kind.into_any_element(), true))
            .child(property(palette, Lucide::ChartNoAxesColumnIncreasing, "Priority", priority.into_any_element(), true))
            .child(property(palette, Lucide::Tag, "Labels", labels.into_any_element(), true))
            .child(property(palette, Lucide::Calendar, "Due date", due_switch.into_any_element(), has_due))
            .when_some(due_field, |d, field| d.child(h_flex().px(px(12.)).py(px(8.)).justify_end().child(field)).child(divider(palette)))
            .child(property(palette, Lucide::Package, "Module", module.into_any_element(), false));

        // ----- Notes -----
        let notes = group(palette)
            .p(px(12.))
            .gap(px(8.))
            .child(
                h_flex()
                    .justify_between()
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("Notes"))
                    .when(self.title_dirty || self.notes_dirty, |d| d.child(div().text_size(px(11.)).text_color(palette.muted).child("Saving…"))),
            )
            .child(
                {
                    self.inputs.notes.update(cx, |e, _| e.palette = p);
                    self.inputs.notes.clone()
                },
            );

        // ----- Dates and actions -----
        let stamp = |name: &'static str, at: i64| {
            h_flex()
                .justify_between()
                .child(name)
                .child(div().text_color(p.text).child(util::format_millis(at)))
        };
        let dates = group(palette)
            .p(px(12.))
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(palette.muted)
            .child(stamp("Created", task.created_at))
            .when_some(task.completed_at, |d, at| d.child(stamp("Completed", at)));

        let done = task.status == TaskStatus::Done;
        let (id2, id3) = (task.id.clone(), task.id.clone());
        let actions = h_flex()
            .gap(px(6.))
            .flex_wrap()
            .when(!archived, |d| {
                d.child(
                    capsule("mark-done", palette, cx)
                        .child(icon(if done { Lucide::RotateCcw } else { Lucide::Check }, 13., palette.text))
                        .child(label(palette, if done { "Reopen" } else { "Mark done" }))
                        .tooltip("Ctrl+Enter")
                        .on_click(cx.listener(|this, _, _, cx| this.mark_done(cx))),
                )
                .child(
                    capsule("archive", palette, cx)
                        .child(icon(Lucide::Archive, 13., palette.text))
                        .child(label(palette, "Archive"))
                        .tooltip("Ctrl+Shift+A")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let id = id2.clone();
                            this.exec(cx, |s| s.archive_task(id));
                        })),
                )
            })
            .child(
                capsule("delete-task", palette, cx)
                    .child(icon(Lucide::Trash, 13., palette.danger))
                    .child(div().text_color(palette.danger).child("Delete…"))
                    .on_click(cx.listener(move |this, _, window, cx| this.confirm_delete_task(&id3, window, cx))),
            );

        v_flex().gap(px(10.)).pb(px(6.)).child(header).child(properties).child(notes).child(dates).child(actions)
    }

    fn history_list(&self, palette: &Palette) -> impl IntoElement {
        v_flex()
            .when(self.history.is_empty(), |d| d.child(muted(palette, "No changes yet.")))
            // Newest first: the store gives them oldest first.
            .children(self.history.iter().rev().map(|change| {
                let old = if change.old_value.is_empty() { "—".to_string() } else { short(&change.old_value) };
                let new = if change.new_value.is_empty() { "—".to_string() } else { short(&change.new_value) };
                v_flex()
                    .py(px(8.))
                    .gap(px(2.))
                    .border_b_1()
                    .border_color(palette.card_border)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(pretty_field(&change.field)))
                            .child(div().text_color(palette.muted).line_through().child(old))
                            .child(icon(Lucide::MoveRight, 12., palette.muted))
                            .child(new),
                    )
                    .child(div().text_size(px(11.)).text_color(palette.muted).child(util::format_millis(change.at)))
            }))
    }
}

fn pretty_field(field: &str) -> String {
    match field {
        "kind" => "Type".into(),
        "due_date" => "Due date".into(),
        "lane" => "Status".into(),
        other => {
            let mut s = other.replace('_', " ");
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
    }
}

fn short(value: &str) -> String {
    let line = value.lines().next().unwrap_or("");
    if line.chars().count() > 80 || value.lines().count() > 1 {
        format!("{}…", line.chars().take(80).collect::<String>())
    } else {
        line.to_string()
    }
}

/// A glass card holding a group of the panel's parts, as on the Mac.
fn group(palette: &Palette) -> Div {
    glass(v_flex().w_full().rounded(px(14.)), palette)
}

fn divider(palette: &Palette) -> Div {
    div().ml(px(40.)).mr(px(12.)).h(px(1.)).bg(palette.text.opacity(if palette.dark { 0.10 } else { 0.08 }))
}

/// One property row: icon, name, and its control on the right.
fn property(palette: &Palette, name: Lucide, title: &'static str, control: AnyElement, rule: bool) -> Div {
    v_flex()
        .child(
            h_flex()
                .min_h(px(40.))
                .px(px(12.))
                .py(px(6.))
                .gap(px(10.))
                .child(div().w(px(18.)).flex().justify_center().child(icon(name, 15., palette.muted)))
                .child(div().flex_shrink_0().text_size(px(13.)).text_color(palette.text).child(title))
                .child(div().flex_1().min_w_0().flex().justify_end().child(control)),
        )
        .when(rule, |d| d.child(divider(palette)))
}

fn label(palette: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(12.5)).text_color(palette.text).child(text.into())
}

/// A glass capsule button, its content colored by the panel rather than the app theme.
fn capsule(id: &'static str, palette: &Palette, cx: &App) -> Button {
    glass(tinted(Button::new(id).small(), palette, cx).rounded(px(999.)).px(px(10.)).gap(px(6.)), palette)
}

/// A capsule picker: the current value and the up-down chevrons.
fn picker(id: &'static str, palette: &Palette, cx: &App, lead: Option<AnyElement>, value: impl Into<SharedString>) -> Button {
    capsule(id, palette, cx).children(lead).child(label(palette, value)).child(icon(Lucide::ChevronsUpDown, 11., palette.muted))
}

/// A round glass button with one icon, for the panel's toolbar.
fn round_button(id: &'static str, cx: &App, name: Lucide, palette: &Palette) -> Button {
    glass(tinted(Button::new(id).xsmall(), palette, cx).rounded(px(999.)).size(px(26.)).p_0().justify_center(), palette).child(icon(name, 13., palette.text))
}

type Pick = Rc<dyn Fn(&mut OpenBoard, &mut Context<OpenBoard>)>;

/// One row of a glass menu.
struct Entry {
    label: SharedString,
    checked: bool,
    lead: Option<Box<dyn Fn() -> AnyElement>>,
    keep_open: bool,
    pick: Pick,
}

impl Entry {
    fn new(label: impl Into<SharedString>, checked: bool, pick: impl Fn(&mut OpenBoard, &mut Context<OpenBoard>) + 'static) -> Self {
        Self { label: label.into(), checked, lead: None, keep_open: false, pick: Rc::new(pick) }
    }

    fn lead(mut self, lead: impl Fn() -> AnyElement + 'static) -> Self {
        self.lead = Some(Box::new(lead));
        self
    }

    /// The menu stays open after a pick (labels: several can be ticked in a row).
    fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }
}

impl OpenBoard {
    /// A button that opens a glass menu under it, right-aligned.
    fn menu_picker(&mut self, id: &'static str, button: Button, entries: Vec<Entry>, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let open = self.panel_menu == Some(id);
        let button = button.on_click(cx.listener(move |this, _, _, cx| {
            // A click on the button of the menu that just closed (from this same press) keeps it closed.
            let just_closed = this.menu_closed.is_some_and(|(m, at)| m == id && at.elapsed().as_millis() < 300);
            this.panel_menu = if this.panel_menu == Some(id) || just_closed { None } else { Some(id) };
            cx.notify();
        }));
        let p = *palette;
        let menu = open.then(|| {
            let (bg, edge) = if p.dark {
                (mix(hsla(0., 0., 0.14, 1.), p.tint.unwrap_or(white()), 0.12).opacity(0.90), white().opacity(0.14))
            } else {
                (mix(white(), p.tint.unwrap_or(white()), 0.06).opacity(0.92), white())
            };
            let hover = hover_bg(&p);
            let rows = entries.into_iter().enumerate().map(|(i, e)| {
                let pick = e.pick.clone();
                let keep = e.keep_open;
                h_flex()
                    .id(("menu-row", i))
                    .h(px(28.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(div().w(px(14.)).flex().justify_center().when(e.checked, |d| d.child(icon(Lucide::Check, 13., p.accent))))
                    .children(e.lead.map(|lead| lead()))
                    .child(div().flex_1().whitespace_nowrap().child(e.label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !keep {
                            this.panel_menu = None;
                        }
                        pick(this, cx);
                        cx.notify();
                    }))
            });
            let list = v_flex()
                .id(("glass-menu", 0usize))
                .occlude()
                .mt(px(6.))
                .min_w(px(170.))
                .p(px(4.))
                .rounded(px(12.))
                .bg(bg)
                .border_1()
                .border_color(edge)
                .shadow(vec![BoxShadow {
                    color: hsla(0., 0., 0., if p.dark { 0.45 } else { 0.18 }),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .text_size(px(13.))
                .text_color(p.text)
                .children(rows)
                .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                    if this.panel_menu == Some(id) {
                        this.panel_menu = None;
                        this.menu_closed = Some((id, std::time::Instant::now()));
                        cx.notify();
                    }
                }));
            div()
                .absolute()
                .top_full()
                .right_0()
                .child(deferred(anchored().anchor(Anchor::TopRight).snap_to_window_with_margin(px(8.)).child(list)).with_priority(3))
        });
        div().relative().child(button).children(menu).into_any_element()
    }
}
