//! The selected work item, on the right: Details (title, properties, notes) and History.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::date_picker::DatePicker;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::{PinKind, Project, TaskItem, TaskStatus};

use crate::app::{OpenBoard, PanelTab};
use crate::menus::{Entry, Side};
use crate::data::Data;
use crate::theme::{self, Palette, icon};
use crate::ui::{glass, hover_bg, muted, tinted};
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
                .when(!on, |d| d.text_color(palette.text))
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
                // Ease-out (a quartic-like Bézier curve): it leaves at full speed and settles gently.
                Animation::new(std::time::Duration::from_millis(340)).with_easing(|t| cubic_bezier(0.25, 1., 0.5, 1., t)),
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
                round_button_flipped("expand-task", cx, Lucide::Maximize2, &palette)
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
            PanelTab::History => self.history_list(&palette).into_any_element(),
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

    fn details(&mut self, data: &Data, project: &Project, task: &TaskItem, palette: &Palette, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                            this.reveal_all(cx);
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
            self.menu_picker("status", button, entries, palette, Side::Right, cx)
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
            self.menu_picker("kind", button, entries, palette, Side::Right, cx)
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
            self.menu_picker("priority", button, entries, palette, Side::Right, cx)
        };
        let labels = {
            let chips = task.label_ids.iter().filter_map(|id| data.label(&task.project_id, id)).map(|l| {
                let color = theme::named_color(&l.color);
                // A name too long for the row is cut short with an ellipsis.
                h_flex()
                    .gap(px(5.))
                    .h(px(22.))
                    .px(px(8.))
                    .max_w_full()
                    .min_w_0()
                    .rounded_full()
                    .bg(color.opacity(if p.dark { 0.24 } else { 0.14 }))
                    .text_size(px(12.))
                    .text_color(palette.text)
                    .child(div().flex_shrink_0().child(theme::dot(color, 7.)))
                    .child(div().min_w_0().truncate().child(l.name.clone()))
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
            // The chips wrap in the room left; the + stays put at the top right, and its menu with it.
            h_flex()
                .flex_1()
                .min_w_0()
                .items_start()
                .gap(px(6.))
                .child(div().flex_1().min_w_0().flex().flex_wrap().justify_end().items_center().gap(px(4.)).children(chips))
                .child(div().flex_shrink_0().child(self.menu_picker("labels", button, entries, palette, Side::Right, cx)))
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
            self.menu_picker("module", button, entries, palette, Side::Right, cx)
        };
        let properties = group(palette)
            .child(property(palette, Lucide::CircleDashed, "Status", status.into_any_element(), true))
            .child(property(palette, Lucide::LayoutGrid, "Type", kind.into_any_element(), true))
            .child(property(palette, Lucide::ChartNoAxesColumnIncreasing, "Priority", priority.into_any_element(), true))
            .child(property(palette, Lucide::Tag, "Labels", labels.into_any_element(), true))
            .child(property(palette, Lucide::Calendar, "Due date", due_switch.into_any_element(), has_due))
            .when_some(due_field, |d, field| d.child(h_flex().px(px(12.)).py(px(8.)).justify_end().child(field)).child(divider(palette)))
            .child(property(palette, Lucide::Package, "Module", module.into_any_element(), false));

        // ----- Completed, Committed, Commit ID -----
        let commits = self.commit_rows(data, task, palette, window, cx);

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
            .text_size(px(12.5))
            .text_color(palette.muted)
            .child(stamp("Created", task.created_at));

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
                    .child(div().text_size(px(12.5)).text_color(palette.danger).child("Delete…"))
                    .on_click(cx.listener(move |this, _, window, cx| this.confirm_delete_task(&id3, window, cx))),
            );

        v_flex().gap(px(10.)).pb(px(6.)).child(header).child(properties).children(commits).child(notes).child(dates).child(actions)
    }

    /// When the work item was completed and the Git commit behind it, together above the notes. The
    /// commit rows show once the project has a repository (or the item already has a commit).
    fn commit_rows(&mut self, data: &Data, task: &TaskItem, palette: &Palette, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let linked = data.repositories.contains_key(&task.project_id);
        let commit = task.commit_id.clone();
        let with_commit = linked || commit.is_some();
        if task.completed_at.is_none() && !with_commit {
            return None;
        }
        let value = |text: String| div().text_size(px(13.)).text_color(palette.text).child(text);
        let mut rows: Vec<(AnyElement, &'static str, AnyElement)> = Vec::new();
        if let Some(at) = task.completed_at {
            rows.push((icon(Lucide::CircleCheck, 15., palette.muted).into_any_element(), "Completed", value(util::format_millis(at)).into_any_element()));
        }
        if with_commit && self.settings.show_commit_date {
            let date = task.commit_date.as_deref().map(util::format_commit_date).unwrap_or_else(|| "—".into());
            let shown = div()
                .id("commit-date")
                .when(commit.is_some(), |d| d.cursor_pointer().hover(|s| s.underline()))
                .child(value(date))
                .on_click(cx.listener(|this, _, window, cx| this.open_commit(window, cx)));
            let shown = match &task.commit_date {
                Some(iso) => {
                    let tip = format!("Open commit · {iso}");
                    shown.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)).into_any_element()
                }
                None => shown.into_any_element(),
            };
            rows.push((theme::committed_icon(palette.muted, 15.).into_any_element(), "Committed", shown));
        }
        if with_commit {
            let control = if self.editing_commit || (commit.is_none() && linked) {
                {
                // A bare field like the notes: no box, the same size of text, and a faint prompt.
                // The prompt goes as soon as the field has the caret, as in the notes.
                let state = self.inputs.commit.read(cx);
                let empty = state.value().is_empty() && !state.focus_handle(cx).is_focused(window);
                div()
                    .w(px(150.))
                    .relative()
                    .when(empty, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(8.))
                                .top_0()
                                .bottom_0()
                                .flex()
                                .items_center()
                                .text_size(px(14.))
                                .text_color(theme::ghost(palette))
                                .child("Add commit…"),
                        )
                    })
                    .child(Input::new(&self.inputs.commit).small().appearance(false))
                    .into_any_element()
            }
            } else if let Some(id) = commit.clone() {
                let short: String = id.chars().take(7).collect();
                let has_date = self.settings.show_commit_date;
                h_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .id("commit-id")
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .cursor_pointer()
                            .hover(|s| s.bg(hover_bg(palette)))
                            .font_family("Consolas")
                            .text_size(px(13.))
                            .text_color(palette.text)
                            .child(short)
                            .tooltip(|window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new("Click to copy the full hash (Ctrl+Alt+C). Right-click for more.").build(window, cx)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.copy_commit(cx)))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(|this, e: &MouseDownEvent, _, cx| this.open_context_glass("commit-ctx".into(), e.position, cx)),
                            ),
                    )
                    .children(self.context_glass("commit-ctx", commit_entries(has_date), palette, cx))
                    .child({
                        let button = Button::new("commit-menu").ghost().xsmall().icon(icon(Lucide::Ellipsis, 13., palette.muted));
                        self.menu_picker("commit-menu", button, commit_entries(has_date), palette, Side::Right, cx)
                    })
                    .into_any_element()
            } else {
                // A commit kept from before the repository was unlinked shows above; without either,
                // this says where to link one.
                div()
                    .id("commit-link-repo")
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(palette.muted)
                    .hover(|s| s.underline())
                    .child("Link a repository in Project settings")
                    .on_click(cx.listener(|this, _, window, cx| this.run(crate::app::Command::ProjectSettings, window, cx)))
                    .into_any_element()
            };
            rows.push((theme::commit_id_icon(palette.muted, 15.).into_any_element(), "Commit ID", control));
        }
        let count = rows.len();
        // Rules between the rows, none under the last.
        let g = group(palette).children(rows.into_iter().enumerate().map(|(i, (glyph, title, control))| property_with(palette, glyph, title, control, i + 1 < count)));
        Some(g)
    }

    /// One card per change, newest first: the field's icon and name, who made it when it was not
    /// you, the date on the right, then the old value and, under an arrow, the new one.
    fn history_list(&self, palette: &Palette) -> impl IntoElement {
        let p = *palette;
        let none = move || div().italic().text_color(p.muted).child("None");
        // Thinner cards in the compact density, as on the board; the space between them stays.
        let gap = 6.;
        let (pad_y, pad_x, inner) = if self.settings.compact { (5., 9., 2.) } else { (8., 11., 3.) };
        v_flex()
            .gap(px(gap))
            .when(self.history.is_empty(), |d| d.child(group(palette).p(px(12.)).child(muted(palette, "No changes yet."))))
            // The store gives them oldest first.
            .children(self.history.iter().rev().map(|change| {
                let head = h_flex()
                    .gap(px(8.))
                    .child(div().w(px(16.)).flex().justify_center().child(field_icon(&change.field, palette)))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(pretty_field(&change.field)))
                    .when(!change.actor.is_empty(), |d| d.child(actor_tag(&change.actor, palette)))
                    .child(div().flex_1())
                    .child(div().flex_shrink_0().text_size(px(11.5)).text_color(palette.muted).child(util::format_millis(change.at)));
                let body: AnyElement = match change.field.as_str() {
                    "created" => div().text_color(palette.muted).child(format!("In {}", change.new_value)).into_any_element(),
                    "archived" | "restored" => div().text_color(palette.muted).child(if change.field == "archived" { "Archived" } else { "Restored" }).into_any_element(),
                    _ => {
                        // Only the part of a text that moved, a few lines at most.
                        let (old_text, new_text) = changed_part(&change.old_value, &change.new_value);
                        // Only what was taken out is struck through; what came in is marked.
                        let (removed, added) = word_diff(&old_text, &new_text);
                        let strike = HighlightStyle { strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: None }), ..Default::default() };
                        let mark = HighlightStyle { background_color: Some(palette.accent.opacity(0.22)), ..Default::default() };
                        let diffed = !removed.is_empty() || !added.is_empty();
                        // Nothing in common: the old value is struck through whole, as before.
                        let removed = if diffed || old_text.is_empty() { removed } else { vec![0..old_text.len()] };
                        let only_added = diffed && removed.is_empty();
                        let only_removed = diffed && added.is_empty();
                        let old = if change.old_value.is_empty() {
                            none()
                        } else {
                            div().text_color(palette.muted).text_ellipsis().line_clamp(MAX_LINES).child(StyledText::new(old_text).with_highlights(removed.into_iter().map(|r| (r, strike))))
                        };
                        let new = if change.new_value.is_empty() {
                            none()
                        } else {
                            div().text_ellipsis().line_clamp(MAX_LINES).child(StyledText::new(new_text).with_highlights(added.into_iter().map(|r| (r, mark))))
                        };
                        v_flex()
                            .gap(px(1.))
                            // Text only added: the old version adds nothing, the new one shows it.
                            .when(!only_added, |d| d.child(old))
                            .when(!only_removed, |d| d.child(h_flex().items_start().gap(px(6.)).child(div().pt(px(2.)).child(icon(Lucide::CornerDownRight, 13., theme::ghost(palette)))).child(new.flex_1().min_w_0())))
                            .into_any_element()
                    }
                };
                // The change sits flush left, under the icon.
                group(palette).py(px(pad_y)).px(px(pad_x)).gap(px(inner)).text_size(px(13.)).child(head).child(body)
            }))
    }
}

/// The icon for a changed field, as in the Details tab.
fn field_icon(field: &str, palette: &Palette) -> AnyElement {
    let c = palette.muted;
    let glyph = match field {
        "priority" => return theme::priority_bars(c).into_any_element(),
        "commit ID" => return theme::commit_id_icon(c, 15.).into_any_element(),
        "commit date" => return theme::committed_icon(c, 15.).into_any_element(),
        "title" => Lucide::TextCursorInput,
        "notes" => Lucide::FileText,
        "status" | "lane" => Lucide::CircleDashed,
        "type" | "kind" => Lucide::LayoutGrid,
        "labels" => Lucide::Tag,
        "module" => Lucide::Package,
        "due date" => Lucide::Calendar,
        "created" => Lucide::CirclePlus,
        "archived" => Lucide::Archive,
        "restored" => Lucide::ArchiveRestore,
        "cycle" => Lucide::RefreshCw,
        _ => Lucide::Pencil,
    };
    icon(glyph, 15., c).into_any_element()
}

/// Who made a change, when it was not you: a small capsule beside the field's name, darker than
/// the card with a thin light edge.
fn actor_tag(actor: &str, palette: &Palette) -> Div {
    let (fill, edge) = if palette.dark { (black().opacity(0.28), white().opacity(0.22)) } else { (palette.text.opacity(0.07), palette.text.opacity(0.22)) };
    div()
        .flex_shrink_0()
        .px(px(7.))
        .rounded_full()
        .bg(fill)
        .border_1()
        .border_color(edge)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(palette.text)
        .child(actor.to_string())
}

const MAX_LINES: usize = 4;

/// The part of a text that changed, old then new: the lines shared at the start and the end are
/// dropped, and inside one long line only the moved words are kept, with "…" for what was cut.
fn changed_part(old: &str, new: &str) -> (String, String) {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    if a.len() == 1 && b.len() == 1 {
        let (x, y) = words_changed(a[0], b[0]);
        return (clip(&x), clip(&y));
    }
    // Lines only added (or only taken out): the other side has nothing to show.
    (clip(&a.join("\n")), clip(&b.join("\n")))
}

/// The byte ranges taken out of `old` and put into `new`, word by word (longest common
/// subsequence of words and the spaces between them).
///
/// With no word in common (or one side empty) there is nothing to point at: both lists are empty
/// and the caller strikes the whole old value.
fn word_diff(old: &str, new: &str) -> (Vec<std::ops::Range<usize>>, Vec<std::ops::Range<usize>>) {
    fn tokens(s: &str) -> Vec<std::ops::Range<usize>> {
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        // Words, runs of spaces, and each mark of punctuation on its own ("for." is "for" ".").
        let class = |c: char| if c.is_alphanumeric() || c == '_' || c == '\'' { 0 } else if c.is_whitespace() { 1 } else { 2 };
        let mut last = None;
        for (i, c) in s.char_indices() {
            let k = class(c);
            match out.last_mut() {
                Some(r) if last == Some(k) && k != 2 => r.end = i + c.len_utf8(),
                _ => out.push(i..i + c.len_utf8()),
            }
            last = Some(k);
        }
        out
    }
    let (a, b) = (tokens(old), tokens(new));
    let (n, m) = (a.len(), b.len());
    let mut lcs = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[i][j] = if old[a[i].clone()] == new[b[j].clone()] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    let push = |list: &mut Vec<std::ops::Range<usize>>, r: std::ops::Range<usize>, text: &str| {
        if text[r.clone()].trim().is_empty() {
            return;
        }
        match list.last_mut() {
            Some(last) if text[last.end..r.start].trim().is_empty() => last.end = r.end,
            _ => list.push(r),
        }
    };
    let (mut i, mut j) = (0, 0);
    let mut shared = false;
    while i < n || j < m {
        if i < n && j < m && old[a[i].clone()] == new[b[j].clone()] {
            shared |= !old[a[i].clone()].trim().is_empty();
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[i][j + 1] >= lcs[i + 1][j]) {
            push(&mut added, b[j].clone(), new);
            j += 1;
        } else {
            push(&mut removed, a[i].clone(), old);
            i += 1;
        }
    }
    if !shared {
        return (Vec::new(), Vec::new());
    }
    (removed, added)
}

#[cfg(test)]
mod diff_tests {
    #[test]
    fn added_sentence_removes_nothing() {
        let (removed, added) = super::word_diff("Visitors never see it.", "Visitors never see it. A new line here.");
        assert!(removed.is_empty());
        assert_eq!(&"Visitors never see it. A new line here."[added[0].clone()], "A new line here.");
    }

    #[test]
    fn punctuation_stays_apart() {
        let (removed, added) = super::word_diff("what it is for. Visitors", "what it is for later on. Visitors");
        assert!(removed.is_empty());
        assert_eq!(&"what it is for later on. Visitors"[added[0].clone()], "later on");
    }

    #[test]
    fn nothing_in_common() {
        assert_eq!(super::word_diff("Dark mode", "Hero section"), (vec![], vec![]));
    }

    #[test]
    fn changed_word() {
        let (removed, added) = super::word_diff("a red car", "a blue car");
        assert_eq!(&"a red car"[removed[0].clone()], "red");
        assert_eq!(&"a blue car"[added[0].clone()], "blue");
    }
}

/// Two versions of one line cut down to the words that differ, with a few words around them.
fn words_changed(old: &str, new: &str) -> (String, String) {
    if old.chars().count() <= 60 && new.chars().count() <= 60 {
        return (old.to_string(), new.to_string());
    }
    let (a, b): (Vec<&str>, Vec<&str>) = (old.split(' ').collect(), new.split(' ').collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..].iter().rev().zip(b[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    const AROUND: usize = 5;
    let cut = |w: &[&str]| {
        let from = head.saturating_sub(AROUND);
        let to = (w.len() - tail + AROUND).min(w.len());
        let mut s = w[from..to].join(" ");
        if from > 0 {
            s = format!("…{s}");
        }
        if to < w.len() {
            s.push('…');
        }
        s
    };
    (cut(&a), cut(&b))
}

/// A value cut short enough to lay out quickly; the view clamps it to `MAX_LINES` and ends it
/// with "…" when it goes on.
fn clip(value: &str) -> String {
    let text = value.lines().take(MAX_LINES * 2).collect::<Vec<_>>().join("\n");
    if text.chars().count() > 500 { text.chars().take(500).collect() } else { text }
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

/// A glass card holding a group of the panel's parts, as on the Mac.
fn group(palette: &Palette) -> Div {
    glass(v_flex().w_full().rounded(px(14.)), palette)
}

fn divider(palette: &Palette) -> Div {
    div().ml(px(40.)).mr(px(12.)).h(px(1.)).bg(palette.text.opacity(if palette.dark { 0.10 } else { 0.08 }))
}

/// One property row: icon, name, and its control on the right.
/// The commit's glass menu: change, unlink, view, copy, and whether its date shows.
fn commit_entries(has_date: bool) -> Vec<Entry> {
    vec![
        Entry::act("Change Commit…", |this, window, cx| this.edit_commit(window, cx)).glyph(Lucide::SquarePen),
        Entry::new("Unlink Commit", false, |this, cx| {
            if let Some(task) = this.selected_task() {
                this.editing_commit = false;
                this.update_task(TaskItem { commit_id: None, ..task }, cx);
            }
        })
        .glyph(Lucide::Unlink),
        Entry::Separator,
        Entry::act("View Commit", |this, window, cx| this.open_commit(window, cx)).glyph(Lucide::Eye).hint("Ctrl+Alt+O"),
        Entry::new("Copy Full Commit ID", false, |this, cx| this.copy_commit(cx)).glyph(Lucide::Copy).hint("Ctrl+Alt+C"),
        Entry::new("Show Commit Date", has_date, |this, _| this.settings.show_commit_date = !this.settings.show_commit_date)
            .glyph(Lucide::CalendarClock)
            .hint("Ctrl+Alt+D"),
    ]
}

fn property(palette: &Palette, name: Lucide, title: &'static str, control: AnyElement, rule: bool) -> Div {
    property_with(palette, icon(name, 15., palette.muted).into_any_element(), title, control, rule)
}

/// A property row with its own drawn icon.
fn property_with(palette: &Palette, glyph: AnyElement, title: &'static str, control: AnyElement, rule: bool) -> Div {
    v_flex()
        .child(
            h_flex()
                .min_h(px(40.))
                .px(px(12.))
                .py(px(6.))
                .gap(px(10.))
                .child(div().w(px(18.)).flex().justify_center().child(glyph))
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
/// The y of a cubic Bézier easing curve from (0, 0) to (1, 1) at x = `t`, as in CSS.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let at = |a: f32, b: f32, s: f32| 3. * a * s * (1. - s).powi(2) + 3. * b * s * s * (1. - s) + s.powi(3);
    // Find the curve's parameter whose x is t (by halving), then read its y.
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.;
        if at(x1, x2, mid) < t { lo = mid } else { hi = mid }
    }
    at(y1, y2, (lo + hi) / 2.)
}

/// A round glass button. An even-sized icon in an even-sized circle lands on whole pixels, centered.
fn round_button(id: &'static str, cx: &App, name: Lucide, palette: &Palette) -> Button {
    round_with(id, cx, icon(name, 14., palette.text), palette)
}

/// The same, its icon mirrored left to right.
fn round_button_flipped(id: &'static str, cx: &App, name: Lucide, palette: &Palette) -> Button {
    round_with(id, cx, icon(name, 14., palette.text).transform(Transformation::scale(gpui_kit::size(-1., 1.))), palette)
}

/// The Details/History switch's height (its 26 px tabs, 3 px of padding and the 1 px glass
/// border on each side); the round buttons beside it match it.
const TAB_BAR_HEIGHT: f32 = 34.;

fn round_with(id: &'static str, cx: &App, glyph: gpui_kit::component::Icon, palette: &Palette) -> Button {
    glass(tinted(Button::new(id).xsmall(), palette, cx).rounded(px(999.)).size(px(TAB_BAR_HEIGHT)).p_0().gap_0().items_center().justify_center(), palette)
        .child(div().size(px(14.)).flex().items_center().justify_center().child(glyph))
}

