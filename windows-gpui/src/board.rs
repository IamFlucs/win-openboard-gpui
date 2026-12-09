//! Work items: the toolbar (filter, view, Filters and Display menus), the List view, and the
//! Kanban board with its lanes and drag and drop.

use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::{Lane, PinKind, Project, TaskItem, TaskStatus};

use crate::app::{DraggedCard, DropTarget, OpenBoard};
use crate::data::Data;
use crate::pages::{task_chips, task_row};
use crate::settings::Settings;
use crate::theme::{self, Palette, icon};
use crate::ui::{View, call, eid, item, line};

const LANE_WIDTH: f32 = 286.0;

impl OpenBoard {
    pub fn render_items(&mut self, p: &Project, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let view = cx.entity().downgrade();
        let tasks: Vec<TaskItem> = data.tasks(&p.id).iter().filter(|t| self.filters.matches(&data, t)).cloned().collect();
        if !cx.has_active_drag() {
            self.drop = None;
        }

        let filters_on = self.filters.active();
        let toolbar = h_flex()
            .flex_shrink_0()
            .gap(px(8.))
            .h(px(48.))
            .pl(px(18.))
            .pr(px(14.))
            .border_b_1()
            .border_color(palette.card_border)
            .child(icon(Lucide::Layers, 16., palette.muted))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("Board"))
            .child(theme::count_badge(&palette, tasks.len(), true))
            .when(filters_on, |d| {
                d.child(
                    Button::new("clear-filters")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .label("Clear filters")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.filters = Default::default();
                            this.inputs.filter.update(cx, |s, cx| s.set_value("", window, cx));
                            cx.notify();
                        })),
                )
            })
            .child(div().flex_1())
            .child(Input::new(&self.inputs.filter).small().w(px(170.)).rounded_full().prefix(icon(IconName::Search, 14., palette.muted)))
            // Pills like the Mac app: label buttons and round icon buttons on a light fill.
            .child(
                pill(Button::new("view-toggle"), &palette)
                    .px(px(14.))
                    .icon(icon(if self.settings.list_view { Lucide::List } else { Lucide::Columns3 }, 15., palette.text))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(if self.settings.list_view { "List" } else { "Kanban" }))
                    .tooltip("Switch Kanban / List (Ctrl+L)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.list_view = !this.settings.list_view;
                        cx.notify();
                    })),
            )
            .child(
                pill(Button::new("filters"), &palette)
                    .w(px(34.))
                    .icon(icon(Lucide::ListFilter, 15., if filters_on { palette.accent } else { palette.text }))
                    .tooltip("Filters")
                    .dropdown_menu({
                        let (view, pid) = (view.clone(), p.id.clone());
                        // As tall as the window allows, scrolling only past that.
                        move |menu, window, cx| {
                            let max_h = window.viewport_size().height - px(140.);
                            filter_menu(menu, &view, &pid, max_h, cx)
                        }
                    }),
            )
            .child(
                pill(Button::new("display"), &palette)
                    .w(px(34.))
                    .icon(icon(Lucide::SlidersHorizontal, 15., palette.text))
                    .tooltip("Display")
                    .dropdown_menu({
                        let view = view.clone();
                        move |menu, _, cx| display_menu(menu, &view, cx)
                    }),
            )
            .child(
                pill(Button::new("add-item"), &palette)
                    .px(px(16.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Add work item"))
                    .tooltip("Ctrl+N")
                    .on_click(cx.listener(|this, _, window, cx| this.new_task_dialog(None, window, cx))),
            );

        let body = if self.settings.list_view {
            self.render_list(p, &tasks, cx).into_any_element()
        } else {
            self.render_board(p, &tasks, cx).into_any_element()
        };
        v_flex().size_full().child(toolbar).child(div().flex_1().min_h_0().child(body))
    }

    fn visible_lanes(&self, p: &Project) -> Vec<Lane> {
        self.data.lanes(&p.id).iter().filter(|l| self.settings.show_backlog || l.status != TaskStatus::Backlog).cloned().collect()
    }

    // ----- List -----

    fn render_list(&mut self, p: &Project, tasks: &[TaskItem], cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
        let view = cx.entity().downgrade();
        let sections = self.visible_lanes(p).into_iter().map(|lane| {
            let lane_tasks: Vec<&TaskItem> = tasks.iter().filter(|t| t.lane_id == lane.id).collect();
            let lane_id = lane.id.clone();
            v_flex()
                .mb(px(14.))
                .child(
                    h_flex()
                        .gap(px(8.))
                        .h(px(32.))
                        .child(theme::status_icon(lane.status, 16.))
                        .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(lane.name.clone()))
                        .child(theme::chip(&palette).child(lane_tasks.len().to_string()))
                        .child(
                            Button::new(eid("list-add", &lane.id))
                                .ghost()
                                .xsmall()
                                .icon(IconName::Plus)
                                .tooltip("New work item in this lane")
                                .on_click(cx.listener(move |this, _, window, cx| this.new_task_dialog(Some(lane_id.clone()), window, cx))),
                        ),
                )
                .children(lane_tasks.into_iter().map(|t| {
                    let id = t.id.clone();
                    let selected = self.selected.as_deref() == Some(t.id.as_str());
                    task_row(&palette, &self.settings, &data, t, selected, false, &t.id)
                        .on_click(cx.listener(move |this, _, window, cx| this.select(Some(id.clone()), window, cx)))
                        .context_menu({
                            let (view, data, t) = (view.clone(), data.clone(), t.clone());
                            move |menu, window, cx| task_menu(menu, &view, &data, &t, window, cx)
                        })
                }))
        });
        div().id(eid("list", &p.id)).size_full().overflow_y_scroll().child(v_flex().px(px(18.)).py(px(10.)).children(sections))
    }

    // ----- Kanban -----

    fn render_board(&mut self, p: &Project, tasks: &[TaskItem], cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let lanes = self.visible_lanes(p);
        let columns: Vec<AnyElement> = lanes
            .iter()
            .map(|lane| {
                let lane_tasks: Vec<TaskItem> = tasks.iter().filter(|t| t.lane_id == lane.id).cloned().collect();
                self.lane_column(lane, lane_tasks, &palette, cx).into_any_element()
            })
            .collect();
        let add_lane = if self.adding_lane {
            div().flex_shrink_0().w(px(220.)).p(px(10.)).child(Input::new(&self.inputs.new_lane)).into_any_element()
        } else {
            Button::new("add-lane")
                .ghost()
                .icon(IconName::Plus)
                .label("Add lane")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.adding_lane = true;
                    OpenBoard::edit_field(&this.inputs.new_lane, "", window, cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        // Shift+wheel scrolls the lanes sideways, even over a lane's own vertical list (which would
        // otherwise take the wheel first): caught on the way down, before the lanes see it.
        let scroll = self.board_scroll.clone();
        let wheel = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let scroll = scroll.clone();
                window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !bounds.contains(&e.position) {
                        return;
                    }
                    // Without Shift the board never moves sideways (a trackpad's sideways part
                    // included): whatever moved it is undone before the next frame is drawn.
                    if !e.modifiers.shift {
                        let saved = scroll.offset().x;
                        let scroll = scroll.clone();
                        window.on_next_frame(move |_, _| {
                            let now = scroll.offset();
                            if now.x != saved {
                                scroll.set_offset(point(saved, now.y));
                            }
                        });
                        return;
                    }
                    let delta = e.delta.pixel_delta(px(20.));
                    let step = if delta.x != px(0.) { delta.x } else { delta.y };
                    let offset = scroll.offset();
                    let x = (offset.x + step).clamp(-scroll.max_offset().x, px(0.));
                    scroll.set_offset(point(x, offset.y));
                    window.refresh();
                    cx.stop_propagation();
                });
            },
        )
        .absolute()
        .size_full();
        div()
            .id(eid("board", &p.id))
            .relative()
            .size_full()
            .overflow_x_scroll()
            // The wheel scrolls only along an axis that overflows: never sideways here.
            .restrict_scroll_to_axis()
            .track_scroll(&self.board_scroll)
            // A row, so the lanes keep their width and overflow sideways (a block child would take the
            // board's width and leave nothing to scroll).
            .flex()
            .child(wheel)
            .child(h_flex().flex_shrink_0().items_start().h_full().p(px(14.)).gap(px(12.)).children(columns).child(add_lane))
    }

    fn lane_column(&mut self, lane: &Lane, tasks: Vec<TaskItem>, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        
        let view = cx.entity().downgrade();
        let dragging = cx.has_active_drag();
        let drop_here = self.drop.as_ref().filter(|d| d.lane_id == lane.id && dragging).map(|d| d.index);
        let dragged_id = self.drop.as_ref().filter(|_| dragging).map(|d| d.task_id.clone());

        // Header: state, name (double-click renames), count, add and menu.
        let name: AnyElement = if self.renaming_lane.as_deref() == Some(lane.id.as_str()) {
            Input::new(&self.inputs.rename_lane).small().w(px(150.)).into_any_element()
        } else {
            let (id, name) = (lane.id.clone(), lane.name.clone());
            div()
                .id(eid("lane-name", &lane.id))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(line(lane.name.clone()))
                .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    if e.click_count() >= 2 {
                        this.renaming_lane = Some(id.clone());
                        OpenBoard::edit_field(&this.inputs.rename_lane, &name, window, cx);
                        cx.notify();
                    }
                }))
                .into_any_element()
        };
        let lane_id = lane.id.clone();
        let header = h_flex()
            .gap(px(8.))
            .h(px(30.))
            .child(theme::status_icon(lane.status, 16.))
            .child(name)
            .child(theme::count_badge(palette, tasks.len(), false))
            .child(div().flex_1())
            .child(
                Button::new(eid("lane-add", &lane.id))
                    .ghost()
                    .xsmall()
                    .child(theme::thin_plus(14., palette.muted))
                    .tooltip("New work item")
                    // The full sheet, with this lane's status already chosen.
                    .on_click(cx.listener(move |this, _, window, cx| this.new_task_dialog(Some(lane_id.clone()), window, cx))),
            )
            .child(Button::new(eid("lane-menu", &lane.id)).ghost().xsmall().child(theme::ellipsis(palette.accent)).dropdown_menu({
                let (view, lane) = (view.clone(), lane.clone());
                move |menu, window, cx| lane_menu(menu, &view, &lane, window, cx)
            }));

        // Cards, with the drop line where the dragged card would land.
        let mut cards: Vec<AnyElement> = Vec::new();
        let mut slot = 0;
        for t in &tasks {
            let is_dragged = dragged_id.as_deref() == Some(t.id.as_str());
            if !is_dragged {
                if drop_here == Some(slot) {
                    cards.push(drop_line(palette).into_any_element());
                }
                slot += 1;
            }
            cards.push(self.card(t, is_dragged, palette, cx).into_any_element());
        }
        if drop_here == Some(slot) {
            cards.push(drop_line(palette).into_any_element());
        }
        // An empty lane shows where cards go.
        if tasks.is_empty() && drop_here.is_none() {
            cards.push(
                div()
                    .h(px(72.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .relative()
                    .child(theme::dashed_outline(palette.muted.opacity(0.5), 10.))
                    .text_size(px(13.))
                    .text_color(palette.muted)
                    .child("Drop tasks here")
                    .into_any_element(),
            );
        }
        let inline: AnyElement = if self.inline_lane.as_deref() == Some(lane.id.as_str()) {
            Input::new(&self.inputs.inline_task).into_any_element()
        } else {
            let lane_id = lane.id.clone();
            let button = Button::new(eid("lane-new", &lane.id))
                .ghost()
                .small()
                .icon(IconName::Plus)
                .label("New task")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.inline_lane = Some(lane_id.clone());
                    OpenBoard::edit_field(&this.inputs.inline_task, "", window, cx);
                    cx.notify();
                }));
            // On the left of the lane, under the cards.
            h_flex().w_full().child(button).into_any_element()
        };
        let list = if self.settings.new_task_top {
            v_flex().gap(px(6.)).child(inline).children(cards)
        } else {
            v_flex().gap(px(6.)).children(cards).child(inline)
        };

        // Dropping: the lane under the pointer computes the slot from the cards' last bounds.
        let others: Vec<String> = tasks.iter().map(|t| t.id.clone()).collect();
        let bounds = self.card_bounds.clone();
        let (lane_for_move, lane_for_drop) = (lane.id.clone(), lane.id.clone());
        v_flex()
            .id(eid("lane", &lane.id))
            .flex_shrink_0()
            .w(px(LANE_WIDTH))
            .h_full()
            .p(px(10.))
            .gap(px(6.))
            .rounded(px(12.))
            .bg(palette.lane)
            .child(header)
            .child(div().id(eid("lane-scroll", &lane.id)).flex_1().min_h_0().overflow_y_scroll().child(list.pb(px(4.))))
            .on_drag_move(cx.listener(move |this, e: &DragMoveEvent<DraggedCard>, _, cx| {
                let pos = e.event.position;
                if !e.bounds.contains(&pos) {
                    return;
                }
                let dragged = e.drag(cx).task_id.clone();
                let bounds = bounds.borrow();
                let mut index = 0;
                let mut line_y = e.bounds.top() + px(48.);
                for id in others.iter().filter(|id| **id != dragged) {
                    if let Some(b) = bounds.get(id) {
                        if b.center().y < pos.y {
                            index += 1;
                            line_y = b.bottom() + px(3.);
                        }
                    }
                }
                let target = DropTarget { task_id: dragged, lane_id: lane_for_move.clone(), index, line_y };
                if this.drop.as_ref() != Some(&target) {
                    this.drop = Some(target);
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(move |this, card: &DraggedCard, _, cx| {
                let index = this.drop.as_ref().filter(|d| d.lane_id == lane_for_drop).map(|d| d.index).unwrap_or(0);
                this.drop = None;
                this.move_task(card.task_id.clone(), lane_for_drop.clone(), index, cx);
            }))
    }

    fn card(&mut self, t: &TaskItem, is_dragged: bool, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.data.clone();
        let view = cx.entity().downgrade();
        let selected = self.selected.as_deref() == Some(t.id.as_str());
        let id = t.id.clone();
        let bounds = self.card_bounds.clone();
        let bounds_id = t.id.clone();
        let (task, preview_data, settings, preview_palette) = (t.clone(), data.clone(), self.settings.clone(), *palette);
        let hover_border = palette.accent.opacity(0.5);
        card_body(palette, &self.settings, &data, t, selected)
            .id(eid("card", &t.id))
            .cursor_grab()
            .when(!selected, |d| d.hover(move |s| s.border_color(hover_border)))
            .when(is_dragged, |d| d.opacity(0.35))
            .on_click(cx.listener(move |this, _, window, cx| this.select(Some(id.clone()), window, cx)))
            .on_drag(DraggedCard { task_id: t.id.clone(), width: px(LANE_WIDTH - 20.) }, move |card, _, _, cx| {
                let preview = CardPreview {
                    width: card.width,
                    task: task.clone(),
                    data: preview_data.clone(),
                    settings: settings.clone(),
                    palette: preview_palette,
                };
                cx.new(|_| preview)
            })
            .on_drag_move(move |e: &DragMoveEvent<DraggedCard>, _, _| {
                bounds.borrow_mut().insert(bounds_id.clone(), e.bounds);
            })
            .context_menu({
                let (view, data, t) = (view.clone(), data.clone(), t.clone());
                move |menu, window, cx| task_menu(menu, &view, &data, &t, window, cx)
            })
    }
}

fn drop_line(palette: &Palette) -> Div {
    div().h(px(3.)).mx(px(4.)).rounded(px(2.)).bg(palette.accent)
}

/// A card's contents, shared by the board and the card under the pointer while dragging.
pub fn card_body(palette: &Palette, settings: &Settings, data: &Data, t: &TaskItem, selected: bool) -> Div {
    let done = t.status == TaskStatus::Done;
    v_flex()
        .gap(px(5.))
        .p(px(if settings.compact { 8. } else { 12. }))
        .rounded(px(10.))
        .bg(palette.task_card)
        .border_color(if selected { palette.accent } else { palette.card_border })
        .when(selected, |d| d.border_2())
        .when(!selected, |d| d.border_1())
        .child(
            h_flex()
                .gap(px(6.))
                .child(theme::kind_icon(t.kind))
                .child(div().text_size(px(12.)).text_color(palette.muted).child(data.key(t)))
                .child(div().flex_1())
                .when(done, |d| d.child(theme::status_icon(TaskStatus::Done, 14.))),
        )
        .child(div().text_size(px(14.5)).when(done, |d| d.line_through().text_color(palette.muted)).child(t.title.clone()))
        .child(div().flex().flex_wrap().gap(px(4.)).children(task_chips(palette, settings, data, t, false)))
}

/// What follows the pointer while a card is dragged.
pub struct CardPreview {
    width: Pixels,
    task: TaskItem,
    data: Rc<Data>,
    settings: Settings,
    palette: Palette,
}

impl Render for CardPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card_body(&self.palette, &self.settings, &self.data, &self.task, false)
            .w(self.width)
            .shadow_lg()
            .text_color(self.palette.text)
            .text_size(px(14.))
    }
}

// ----- Menus -----

/// Right-click on a card or a list row.
pub fn task_menu(menu: PopupMenu, view: &View, data: &Data, t: &TaskItem, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let done = t.status == TaskStatus::Done;
    let pinned = data.pins(&t.project_id).iter().any(|p| p.item_id == t.id);
    let lanes = data.lanes(&t.project_id).clone();
    let key = data.key(t);
    let (t1, t2, t3, t4, t5, t6, t7) = (t.clone(), t.clone(), t.clone(), t.clone(), t.clone(), t.clone(), t.clone());
    let move_view = view.clone();
    let prio_view = view.clone();
    menu.item(item("Open", view, move |this, window, cx| this.select(Some(t1.id.clone()), window, cx)))
        .submenu("Move to", window, cx, move |mut menu, _, _| {
            for lane in &lanes {
                let (id, lane_id) = (t2.id.clone(), lane.id.clone());
                menu = menu.item(
                    PopupMenuItem::new(lane.name.clone())
                        .checked(lane.id == t2.lane_id)
                        .disabled(lane.id == t2.lane_id)
                        .on_click(call(&move_view, move |this, _, cx| this.move_task(id.clone(), lane_id.clone(), 0, cx))),
                );
            }
            menu
        })
        .submenu("Priority", window, cx, move |mut menu, _, _| {
            for pr in theme::PRIORITIES {
                let task = t3.clone();
                menu = menu.item(
                    PopupMenuItem::new(theme::priority_name(pr))
                        .checked(task.priority == pr)
                        .on_click(call(&prio_view, move |this, _, cx| this.update_task(TaskItem { priority: pr, ..task.clone() }, cx))),
                );
            }
            menu
        })
        .item(item(if done { "Mark not done" } else { "Mark done" }, view, move |this, _, cx| {
            let id = t4.id.clone();
            this.exec(cx, |s| s.set_task_status(id, if done { TaskStatus::Todo } else { TaskStatus::Done }));
        }))
        .item(item(if pinned { "Unpin" } else { "Pin to sidebar" }, view, move |this, _, cx| {
            this.toggle_pin(PinKind::Task, &t5.id, &t5.project_id, cx)
        }))
        .item(item("Copy id", view, move |this, _, cx| this.copy_text(key.clone(), cx)))
        .separator()
        .item(item("Archive", view, move |this, _, cx| {
            let id = t6.id.clone();
            this.exec(cx, |s| s.archive_task(id));
        }))
        .item(
            PopupMenuItem::new("Delete…")
                .danger()
                .on_click(call(view, move |this, window, cx| this.confirm_delete_task(&t7.id, window, cx))),
        )
}

fn lane_menu(menu: PopupMenu, view: &View, lane: &Lane, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(app) = view.upgrade() else { return menu };
    let lanes = app.read(cx).data.lanes(&lane.project_id).clone();
    let (l1, l2, l3, l4, l5) = (lane.clone(), lane.clone(), lane.clone(), lane.clone(), lane.clone());
    let type_view = view.clone();
    let mut menu = menu
        .item(item("New work item…", view, move |this, window, cx| this.new_task_dialog(Some(l1.id.clone()), window, cx)))
        .item(item("Rename", view, move |this, window, cx| {
            this.renaming_lane = Some(l2.id.clone());
            OpenBoard::edit_field(&this.inputs.rename_lane, &l2.name, window, cx);
            cx.notify();
        }));
    if lane.status != TaskStatus::Backlog {
        menu = menu.submenu("Lane type", window, cx, move |mut menu, _, _| {
            for s in theme::BOARD_STATUSES {
                let id = l3.id.clone();
                menu = menu.item(
                    PopupMenuItem::new(theme::status_name(s))
                        .checked(l3.status == s)
                        .on_click(call(&type_view, move |this, _, cx| {
                            let id = id.clone();
                            this.exec(cx, |st| st.set_lane_status(id, s));
                        })),
                );
            }
            menu
        });
    }
    // move_lane counts board lanes only (the backlog is not one), so work out this lane's place among them.
    let board: Vec<&Lane> = lanes.iter().filter(|l| l.status != TaskStatus::Backlog).collect();
    let place = board.iter().position(|l| l.id == lane.id);
    if let Some(b) = place.filter(|b| *b > 0) {
        let id = lane.id.clone();
        menu = menu.item(item("Move left", view, move |this, _, cx| {
            let id = id.clone();
            this.exec(cx, |s| s.move_lane(id, (b - 1) as u32));
        }));
    }
    if let Some(b) = place.filter(|b| b + 1 < board.len()) {
        let id = lane.id.clone();
        menu = menu.item(item("Move right", view, move |this, _, cx| {
            let id = id.clone();
            this.exec(cx, |s| s.move_lane(id, (b + 1) as u32));
        }));
    }
    if lane.status != TaskStatus::Backlog {
        let target = lanes
            .iter()
            .find(|l| l.id != l4.id && l.status == l4.status)
            .or_else(|| lanes.iter().find(|l| l.id != l4.id))
            .map(|l| l.id.clone())
            .unwrap_or_default();
        menu = menu.separator().item(PopupMenuItem::new("Delete lane…").danger().on_click(call(view, move |this, window, cx| {
            crate::dialogs::open_delete_lane(this, l5.clone(), target.clone(), window, cx)
        })));
    }
    menu
}

fn filter_menu(menu: PopupMenu, view: &View, pid: &str, max_h: Pixels, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(app) = view.upgrade() else { return menu };
    let app = app.read(cx);
    let (data, f) = (app.data.clone(), app.filters.clone());
    // A long list scrolls inside the menu when the window is too short for it.
    let mut menu = menu.scrollable(true).max_h(max_h).label("Labels");
    for l in data.labels(pid) {
        let id = l.id.clone();
        let color = theme::named_color(&l.color);
        let name = l.name.clone();
        menu = menu.item(
            PopupMenuItem::element(move |_, _| h_flex().gap(px(8.)).child(theme::dot(color, 9.)).child(name.clone()))
                .checked(f.labels.contains(&l.id))
                .on_click(call(view, move |this, _, cx| {
                    if this.filters.labels.contains(&id) {
                        this.filters.labels.retain(|x| x != &id);
                    } else {
                        this.filters.labels.push(id.clone());
                    }
                    cx.notify();
                })),
        );
    }
    menu = menu.separator().label("Module").item(
        PopupMenuItem::new("Any").checked(f.module.is_none()).on_click(call(view, |this, _, cx| {
            this.filters.module = None;
            cx.notify();
        })),
    );
    for m in data.modules(pid) {
        let id = m.id.clone();
        menu = menu.item(
            PopupMenuItem::new(m.name.clone()).checked(f.module.as_deref() == Some(m.id.as_str())).on_click(call(
                view,
                move |this, _, cx| {
                    this.filters.module = Some(id.clone());
                    cx.notify();
                },
            )),
        );
    }
    menu = menu.separator().label("Priority").item(
        PopupMenuItem::new("Any").checked(f.priority.is_none()).on_click(call(view, |this, _, cx| {
            this.filters.priority = None;
            cx.notify();
        })),
    );
    for pr in theme::PRIORITIES {
        menu = menu.item(PopupMenuItem::new(theme::priority_name(pr)).checked(f.priority == Some(pr)).on_click(call(
            view,
            move |this, _, cx| {
                this.filters.priority = Some(pr);
                cx.notify();
            },
        )));
    }
    menu = menu.separator().label("Type").item(
        PopupMenuItem::new("Any").checked(f.kind.is_none()).on_click(call(view, |this, _, cx| {
            this.filters.kind = None;
            cx.notify();
        })),
    );
    for k in theme::KINDS {
        menu = menu.item(
            PopupMenuItem::new(theme::kind_name(k))
                .icon(theme::kind_icon(k))
                .checked(f.kind == Some(k))
                .on_click(call(view, move |this, _, cx| {
                    this.filters.kind = Some(k);
                    cx.notify();
                })),
        );
    }
    menu.separator().item(item("Clear", view, |this, window, cx| {
        this.filters = Default::default();
        this.inputs.filter.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }))
}

fn display_menu(menu: PopupMenu, view: &View, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let Some(app) = view.upgrade() else { return menu };
    let s = app.read(cx).settings.clone();
    let toggle = |label: &'static str, on: bool, f: fn(&mut Settings)| {
        PopupMenuItem::new(label).checked(on).on_click(call(view, move |this, _, cx| {
            f(&mut this.settings);
            cx.notify();
        }))
    };
    menu.item(toggle("Show Backlog column", s.show_backlog, |s| s.show_backlog = !s.show_backlog))
        .item(toggle("Compact cards", s.compact, |s| s.compact = !s.compact))
        .item(toggle("New work items at the top of a lane", s.new_task_top, |s| s.new_task_top = !s.new_task_top))
        .separator()
        .label("Cards show")
        .item(toggle("Priority", s.card_priority, |s| s.card_priority = !s.card_priority))
        .item(toggle("Labels", s.card_labels, |s| s.card_labels = !s.card_labels))
        .item(toggle("Module", s.card_module, |s| s.card_module = !s.card_module))
        .item(toggle("Due date", s.card_due, |s| s.card_due = !s.card_due))
}

/// A toolbar pill: fully rounded, light fill, thin edge, soft shadow.
fn pill(button: Button, palette: &Palette) -> Button {
    button
        .small()
        .h(px(34.))
        .rounded_full()
        .bg(if palette.dark { white().opacity(0.08) } else { white() })
        .border_1()
        .border_color(palette.card_border)
        .shadow_xs()
}
