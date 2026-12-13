//! Swimlanes: the Kanban board split into rows, one per module, priority or label, each row
//! with a cell under every lane. Dropping a card in a cell moves it to that lane and gives it that
//! row's module, priority or label.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use openboard_core::{Priority, Project, TaskItem};

use crate::app::{DraggedCard, OpenBoard};
use crate::settings::Swimlanes;
use crate::theme::{self, Palette, icon};
use crate::ui::eid;

const LANE_WIDTH: f32 = 286.0;
const GAP: f32 = 12.0;

/// One row: what it groups by, and how it is titled.
#[derive(Clone)]
struct Row {
    key: String,
    title: String,
    group: Group,
}

#[derive(Clone, PartialEq)]
enum Group {
    Module(Option<String>),
    Priority(Priority),
    /// A label's id, or `None` for work items without one.
    Label(Option<String>, String),
}

impl Group {
    fn matches(&self, t: &TaskItem) -> bool {
        match self {
            Group::Module(m) => t.module_id == *m,
            Group::Priority(p) => t.priority == *p,
            Group::Label(Some(id), _) => t.label_ids.contains(id),
            Group::Label(None, _) => t.label_ids.is_empty(),
        }
    }
}

/// A swimlane cell's name, for the drop slot: its lane and its row.
fn cell_key(lane: &str, row: &str) -> String {
    format!("{lane}::{row}")
}

impl OpenBoard {
    fn swimlane_rows(&self, pid: &str) -> Vec<Row> {
        match self.settings.swimlanes {
            Swimlanes::None => Vec::new(),
            Swimlanes::Module => self
                .data
                .modules(pid)
                .iter()
                .map(|m| Row { key: format!("module:{}", m.id), title: format!("Module: {}", m.name), group: Group::Module(Some(m.id.clone())) })
                .chain([Row { key: "module:none".into(), title: "No Module".into(), group: Group::Module(None) }])
                .collect(),
            Swimlanes::Priority => theme::PRIORITIES
                .into_iter()
                .rev()
                .map(|p| Row { key: format!("priority:{p:?}"), title: theme::priority_name(p).into(), group: Group::Priority(p) })
                .collect(),
            Swimlanes::Label => self
                .data
                .labels(pid)
                .iter()
                .map(|l| Row { key: format!("label:{}", l.id), title: l.name.clone(), group: Group::Label(Some(l.id.clone()), l.color.clone()) })
                .chain([Row { key: "label:none".into(), title: "No Label".into(), group: Group::Label(None, String::new()) }])
                .collect(),
        }
    }

    pub fn render_swimlanes(&mut self, p: &Project, tasks: &[TaskItem], cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let lanes = self.visible_lanes(p);
        if !cx.has_active_drag() {
            self.dragging_card = None;
        }
        let dragged = self.dragging_card.clone();
        let width = lanes.len() as f32 * (LANE_WIDTH + GAP) - GAP;

        // The lanes' headers stay on top while the rows scroll under them.
        let headers: Vec<AnyElement> = lanes
            .iter()
            .map(|lane| {
                let count = tasks.iter().filter(|t| t.lane_id == lane.id).count();
                let header = self.lane_header(lane, count, &palette, cx);
                div().flex_shrink_0().w(px(LANE_WIDTH)).p(px(10.)).rounded(px(12.)).bg(palette.lane).child(header).into_any_element()
            })
            .collect();

        let mut sections: Vec<AnyElement> = Vec::new();
        for row in self.swimlane_rows(&p.id) {
            let in_row: Vec<&TaskItem> = tasks.iter().filter(|t| row.group.matches(t)).collect();
            let folded = self.swimlanes_folded.contains(&row.key);
            let indicator = match &row.group {
                Group::Module(m) => icon(Lucide::Package, 15., if m.is_some() { palette.text } else { palette.muted }).into_any_element(),
                Group::Priority(p) => theme::priority_icon(*p, &palette).into_any_element(),
                Group::Label(Some(_), color) => theme::dot(theme::named_color(color), 9.).into_any_element(),
                Group::Label(None, _) => icon(Lucide::Tag, 14., palette.muted).into_any_element(),
            };
            let key = row.key.clone();
            let head = h_flex()
                .id(eid("swim-head", &row.key))
                .gap(px(8.))
                .px(px(12.))
                .py(px(9.))
                .cursor_pointer()
                .child(icon(if folded { Lucide::ChevronRight } else { Lucide::ChevronDown }, 13., palette.muted))
                .child(indicator)
                .child(div().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(row.title.clone()))
                .child(theme::count_badge(&palette, in_row.len(), false).map(|b| b.child(if in_row.len() == 1 { " item" } else { " items" })))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.swimlanes_folded.remove(&key) {
                        this.swimlanes_folded.insert(key.clone());
                    }
                    cx.notify();
                }));
            let mut section = v_flex().w(px(width)).rounded(px(12.)).bg(palette.lane.opacity(0.6)).border_1().border_color(palette.card_border).child(head);
            if !folded {
                let mut cells: Vec<AnyElement> = Vec::new();
                for lane in &lanes {
                    let here: Vec<TaskItem> = in_row.iter().filter(|t| t.lane_id == lane.id).map(|t| (*t).clone()).collect();
                    let key = cell_key(&lane.id, &row.key);
                    let (mut cards, drop_here) = self.drop_cards(&key, &here, &palette, cx);
                    if here.iter().all(|t| dragged.as_deref() == Some(t.id.as_str())) && !drop_here {
                        cards.push(
                            div()
                                .h(px(56.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .relative()
                                .child(theme::dashed_outline(palette.muted.opacity(0.45), 10.))
                                .text_size(px(13.))
                                .text_color(palette.muted)
                                .child("Empty")
                                .into_any_element(),
                        );
                    }
                    let others: Vec<String> = here.iter().map(|t| t.id.clone()).collect();
                    let (lane_id, row_key, group, move_key, drop_key) = (lane.id.clone(), row.key.clone(), row.group.clone(), key.clone(), key.clone());
                    let from_key = row.key.clone();
                    cells.push(
                        div()
                            .id(eid("swim-cell", &key))
                            .flex_shrink_0()
                            .w(px(LANE_WIDTH))
                            .p(px(4.))
                            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, _| this.swim_from = Some(from_key.clone())))
                            .on_drag_move(cx.listener(move |this, e: &DragMoveEvent<DraggedCard>, _, cx| {
                                this.track_drop(&move_key, &others, e, cx);
                            }))
                            .on_drop(cx.listener(move |this, card: &DraggedCard, _, cx| {
                                this.drop_in_swimlane(card.task_id.clone(), &lane_id, &row_key, &drop_key, &group, cx);
                            }))
                            .child(v_flex().gap(px(6.)).children(cards))
                            .into_any_element(),
                    );
                }
                section = section.child(div().h(px(1.)).bg(palette.card_border)).child(h_flex().items_start().gap(px(GAP)).py(px(10.)).children(cells));
            }
            sections.push(section.into_any_element());
        }

        let rows = v_flex().gap(px(10.)).pb(px(14.)).children(sections);
        let rows = self.lane_scroller(&format!("swim:{}", p.id), rows, cx).into_any_element();
        div()
            .id(eid("swimlanes", &p.id))
            .relative()
            .size_full()
            .overflow_x_scroll()
            // The wheel scrolls only along an axis that overflows: never sideways here.
            .restrict_scroll_to_axis()
            .track_scroll(&self.board_scroll)
            .flex()
            .child(self.board_wheel())
            .child(
                v_flex()
                    .flex_shrink_0()
                    .w(px(width + 28.))
                    .h_full()
                    .p(px(14.))
                    .gap(px(10.))
                    .child(h_flex().flex_shrink_0().gap(px(GAP)).children(headers))
                    .child(rows),
            )
            // Held near the rows' top or bottom, a card scrolls them.
            .on_drag_move(cx.listener(|this, e: &DragMoveEvent<DraggedCard>, _, _| this.drag_pointer = Some(e.event.position)))
            .into_any_element()
    }

    /// Where a card picked up in a swimlane came from: its cell, and its place among the cell's cards.
    pub fn swim_origin(&self, id: &str) -> Option<(String, usize)> {
        let t = self.data.task(id)?;
        let row = self.swimlane_rows(&t.project_id).into_iter().find(|r| self.swim_from.as_deref() == Some(r.key.as_str()))?;
        let cutoff = self.settings.done_window.cutoff_ms();
        let index = self
            .data
            .tasks(&t.project_id)
            .iter()
            .filter(|x| x.lane_id == t.lane_id && row.group.matches(x) && self.filters.matches(&self.data, x))
            .filter(|x| !(x.status == openboard_core::TaskStatus::Done && cutoff.is_some_and(|c| x.completed_at.is_some_and(|at| at < c))))
            .take_while(|x| x.id != id)
            .count();
        Some((cell_key(&t.lane_id, &row.key), index))
    }

    /// A card dropped in a cell: to the end of that row's cards in the lane, with the row's
    /// module, priority or label (a label row swaps the label it was picked up under).
    fn drop_in_swimlane(&mut self, id: String, lane_id: &str, row_key: &str, key: &str, group: &Group, cx: &mut Context<Self>) {
        self.dragging_card = None;
        let slot = self.drop.take().filter(|d| d.lane_id == key).map(|d| d.index);
        self.slot_from = None;
        let from = self.swim_from.take();
        let Some(task) = self.data.task(&id).cloned() else { return };
        let lane: Vec<&TaskItem> = self.data.tasks(&task.project_id).iter().filter(|t| t.lane_id == lane_id && t.id != id).collect();
        // The slot is among the cell's cards as shown; in the whole lane, it is before the card
        // that follows it, or after the cell's last one.
        let cutoff = self.settings.done_window.cutoff_ms();
        let shown: Vec<&&TaskItem> = lane
            .iter()
            .filter(|t| group.matches(t) && self.filters.matches(&self.data, t))
            .filter(|t| !(t.status == openboard_core::TaskStatus::Done && cutoff.is_some_and(|c| t.completed_at.is_some_and(|at| at < c))))
            .collect();
        let at = |t: &TaskItem| lane.iter().position(|x| x.id == t.id).unwrap_or(lane.len());
        let index = match slot {
            Some(i) if i < shown.len() => at(shown[i]),
            _ => shown.last().map(|t| at(t) + 1).or_else(|| lane.iter().rposition(|t| group.matches(t)).map(|i| i + 1)).unwrap_or(lane.len()),
        };
        let lane_id = lane_id.to_string();
        let group = group.clone();
        let from_label = from.filter(|k| k != row_key).and_then(|k| k.strip_prefix("label:").map(str::to_string)).filter(|k| k != "none");
        self.exec(cx, move |s| {
            let moved = s.move_task(id.clone(), lane_id, index as u32)?;
            match group {
                Group::Module(m) if moved.module_id != m => {
                    s.update_task(TaskItem { module_id: m, ..moved })?;
                }
                Group::Priority(p) if moved.priority != p => {
                    s.update_task(TaskItem { priority: p, ..moved })?;
                }
                Group::Label(to, _) => {
                    let mut ids = moved.label_ids.clone();
                    match to {
                        Some(to) => {
                            ids.retain(|l| Some(l) != from_label.as_ref());
                            if !ids.contains(&to) {
                                ids.push(to);
                            }
                        }
                        None => ids.clear(),
                    }
                    if ids != moved.label_ids {
                        s.set_task_labels(id, ids)?;
                    }
                }
                _ => {}
            }
            Ok(())
        });
    }
}
