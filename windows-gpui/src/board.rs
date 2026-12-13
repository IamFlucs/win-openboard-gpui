//! Work items: the toolbar (filter, view, Filters and Display menus), the List view, and the
//! Kanban board with its lanes and drag and drop.

use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::{Lane, PinKind, Project, TaskItem, TaskStatus};

use crate::app::{DraggedCard, DropTarget, Filters, OpenBoard};
use crate::menus::{Entry, Side};
use crate::data::Data;
use crate::pages::{task_chips, task_row};
use crate::settings::{Settings, Swimlanes};
use crate::theme::{self, Palette, icon};
use crate::ui::{eid, line};

const LANE_WIDTH: f32 = 286.0;

impl OpenBoard {
    pub fn render_items(&mut self, p: &Project, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The page's width: the window less the sidebar and the panel when they show. Narrow, the
        // Add button keeps only its +.
        let page_width = f32::from(window.viewport_size().width)
            - if self.settings.show_sidebar { self.settings.sidebar_width } else { 0. }
            - if self.selected.is_some() { self.settings.panel_width } else { 0. };
        // Space runs out right to left: Display drops its words first, then Add work item.
        let display_narrow = page_width < 1060.;
        let narrow = page_width < 900.;
        let data = self.data.clone();
        // Done lanes leave out what was finished before "Done lanes show" reaches back.
        let cutoff = self.settings.done_window.cutoff_ms();
        let shown = |t: &&TaskItem| !(t.status == TaskStatus::Done && cutoff.is_some_and(|c| t.completed_at.is_some_and(|at| at < c)));
        let tasks: Vec<TaskItem> = data.tasks(&p.id).iter().filter(shown).filter(|t| self.filters.matches(&data, t)).cloned().collect();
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
            // Four filters side by side in one capsule, each with its own menu and its own Clear.
            .child(self.filter_buttons(&p.id, &palette, cx))
            .child({
                let open = self.glass_menu.as_deref() == Some("display");
                // Like Add work item: narrow, the icon alone in a circle; it grows into the
                // labeled button and shrinks back.
                if display_narrow != self.display_narrow {
                    self.display_narrow = display_narrow;
                    self.display_morphs += 1;
                }
                let wide = text_width(window, "Display", 14., FontWeight::SEMIBOLD) + 2. * 14. + 15. + 13. + 2. * 6. + 2.;
                let (from, to) = if display_narrow { (wide, 34.) } else { (34., wide) };
                let button = pill(Button::new("display"), &palette)
                    .selected(open)
                    .h(px(34.))
                    .p_0()
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .flex_shrink_0()
                            .gap(px(6.))
                            .when(!display_narrow, |d| d.px(px(14.)))
                            .child(icon(Lucide::SlidersHorizontal, 15., palette.text))
                            .when(!display_narrow, |d| {
                                d.child(div().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).child("Display"))
                                    .child(icon(Lucide::ChevronDown, 13., palette.muted))
                            }),
                    )
                    .when(display_narrow && !open, |b| b.tooltip("Display"))
                    .on_click(self.menu_click("display".into(), cx));
                let button = if self.display_morphs > 1 && self.settings.motion != crate::settings::Motion::Off {
                    button
                        .with_animation(
                            ElementId::NamedInteger("display-morph".into(), self.display_morphs),
                            Animation::new(MORPH).with_easing(ease_out_quint()),
                            move |b, t| b.w(px(from + (to - from) * t)),
                        )
                        .into_any_element()
                } else {
                    button.w(px(to)).into_any_element()
                };
                let entries = self.display_entries();
                self.menu_picker_any("display", button, entries, &palette, Side::Right, cx)
            })
            .child({
                // Narrow, a round button with the + in its middle; it grows into the labeled one
                // and shrinks back.
                if narrow != self.add_narrow {
                    self.add_narrow = narrow;
                    self.add_morphs += 1;
                }
                let label = "Add work item";
                let run = TextRun {
                    len: label.len(),
                    font: Font { weight: FontWeight::SEMIBOLD, ..window.text_style().font() },
                    color: palette.text,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let wide = f32::from(window.text_system().layout_line(label, px(14.), &[run], None).width).ceil() + 2. * 16. + 2.;
                let (from, to) = if narrow { (wide, 34.) } else { (34., wide) };
                let button = pill(Button::new("add-item"), &palette)
                    .h(px(34.))
                    .p_0()
                    .justify_center()
                    .overflow_hidden()
                    .when(narrow, |b| b.child(theme::thin_plus(16., palette.text)))
                    .when(!narrow, |b| b.child(div().flex_shrink_0().whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).child(label)))
                    .tooltip(if narrow { "Add work item (Ctrl+N)" } else { "Ctrl+N" })
                    .on_click(cx.listener(|this, _, window, cx| this.new_task_dialog(None, window, cx)));
                if self.add_morphs > 1 && self.settings.motion != crate::settings::Motion::Off {
                    button
                        .with_animation(
                            ElementId::NamedInteger("add-item-morph".into(), self.add_morphs),
                            Animation::new(MORPH).with_easing(ease_out_quint()),
                            move |b, t| b.w(px(from + (to - from) * t)),
                        )
                        .into_any_element()
                } else {
                    button.w(px(to)).into_any_element()
                }
            });

        let body = if self.settings.list_view {
            self.render_list(p, &tasks, cx).into_any_element()
        } else {
            self.render_board(p, &tasks, cx).into_any_element()
        };
        let menu = self.task_context(&palette, cx);
        v_flex().size_full().child(toolbar).child(div().flex_1().min_h_0().child(body)).children(menu)
    }

    /// The right-click menu of a card or a list row, when one is open.
    fn task_context(&mut self, palette: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let key = self.glass_menu.clone().filter(|k| k.starts_with("task-menu:"))?;
        let t = self.data.task(&key["task-menu:".len()..])?.clone();
        let entries = task_entries(&self.data, &t);
        self.context_glass(&key, entries, palette, cx)
    }

    pub fn visible_lanes(&self, p: &Project) -> Vec<Lane> {
        self.data.lanes(&p.id).iter().filter(|l| self.settings.show_backlog || l.status != TaskStatus::Backlog).cloned().collect()
    }

    // ----- List -----

    fn render_list(&mut self, p: &Project, tasks: &[TaskItem], cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let data = self.data.clone();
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
                        .on_mouse_down(MouseButton::Right, {
                            let key = format!("task-menu:{}", t.id);
                            cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_context_glass(key.clone(), e.position, cx))
                        })
                }))
        });
        div().id(eid("list", &p.id)).size_full().overflow_y_scroll().child(v_flex().px(px(18.)).py(px(10.)).children(sections))
    }

    // ----- Kanban -----

    fn render_board(&mut self, p: &Project, tasks: &[TaskItem], cx: &mut Context<Self>) -> AnyElement {
        if self.settings.swimlanes != crate::settings::Swimlanes::None {
            return self.render_swimlanes(p, tasks, cx);
        }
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
        let wheel = self.board_wheel();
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
            .into_any_element()
    }

    /// Shift+wheel, or a sideways wheel (the thumb wheel of an MX Master), scrolls the board
    /// sideways, even over a lane's own vertical list (which would otherwise take the wheel
    /// first): caught on the way down, before the lanes see it.
    pub fn board_wheel(&self) -> impl IntoElement + use<> {
        let scroll = self.board_scroll.clone();
        let vertical_at = self.board_wheel_at.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let scroll = scroll.clone();
                let vertical_at = vertical_at.clone();
                window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || !bounds.contains(&e.position) {
                        return;
                    }
                    let delta = e.delta.pixel_delta(px(20.));
                    // A trackpad mixes sideways moves into a vertical scroll; a thumb wheel sends
                    // them alone. So a sideways move counts only away from any vertical one.
                    if delta.y != px(0.) {
                        vertical_at.set(Some(std::time::Instant::now()));
                    }
                    let drift = vertical_at.get().is_some_and(|at| at.elapsed().as_millis() < 250);
                    if !e.modifiers.shift && delta.x == px(0.) {
                        return;
                    }
                    if !e.modifiers.shift && drift {
                        if delta.y == px(0.) {
                            cx.stop_propagation();
                            return;
                        }
                        // Both directions in one event: the lane takes the vertical part, and the
                        // board's sideways move is undone before the next frame is drawn.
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
        .size_full()
    }

    fn lane_column(&mut self, lane: &Lane, tasks: Vec<TaskItem>, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let header = self.lane_header(lane, tasks.len(), palette, cx);
        let (mut cards, drop_here) = self.drop_cards(&lane.id, &tasks, palette, cx);
        // An empty lane shows where cards go.
        if tasks.is_empty() && !drop_here {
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
                    .child("Empty")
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
            .child(self.lane_scroller(&lane.id, list.pb(px(4.)), cx))
            .on_drag_move(cx.listener(move |this, e: &DragMoveEvent<DraggedCard>, _, cx| {
                this.track_drop(&lane_for_move, &others, e, cx);
            }))
            .on_drop(cx.listener(move |this, card: &DraggedCard, _, cx| {
                let index = this.drop.as_ref().filter(|d| d.lane_id == lane_for_drop).map(|d| d.index).unwrap_or(0);
                this.drop = None;
                this.dragging_card = None;
                this.slot_from = None;
                this.move_task(card.task_id.clone(), lane_for_drop.clone(), index, cx);
            }))
    }

    /// The cards of one place to drop on (a lane, or a swimlane's cell, named by `key`), with a
    /// blue slot where the dragged card would land. The dragged card leaves; the others slide to
    /// make room each time the slot moves (`slot_from`). Also says whether the slot is here.
    pub fn drop_cards(&mut self, key: &str, tasks: &[TaskItem], palette: &Palette, cx: &mut Context<Self>) -> (Vec<AnyElement>, bool) {
        
        let dragging = cx.has_active_drag();
        if !dragging {
            self.dragging_card = None;
        }
        let dragged_id = self.dragging_card.clone().filter(|_| dragging);
        // Where the card would land; before the pointer reaches a lane, the slot it came from.
        let origin = dragged_id.as_ref().and_then(|id| {
            tasks.iter().find(|t| t.id == *id)?;
            Some((key.to_string(), tasks.iter().take_while(|x| x.id != *id).count()))
        });
        let target = match (&self.drop, &dragged_id) {
            (Some(d), Some(_)) => Some((d.lane_id.clone(), d.index)),
            // Swimlanes: a card with two labels sits in two cells, so where it was picked up counts.
            (None, Some(_)) if self.settings.swimlanes != crate::settings::Swimlanes::None => self.slot_from.clone(),
            (None, Some(_)) => origin.clone().or_else(|| self.slot_from.clone()),
            _ => None,
        };
        let drop_here = target.as_ref().filter(|(l, _)| *l == key).map(|(_, i)| *i);


        // Cards, with a blue slot where the dragged card would land. The dragged card leaves the
        // lane; the others slide to make room each time the slot moves (`slot_from`).
        let slot_h = dragged_id.as_ref().and_then(|id| self.card_bounds.borrow().get(id).map(|b| f32::from(b.size.height))).unwrap_or(72.);
        let step = slot_h + 6.;
        let from = self.slot_from.clone();
        let moves = self.slot_moves;
        let mut cards: Vec<AnyElement> = Vec::new();
        let mut slot = 0;
        for t in tasks {
            if dragged_id.as_deref() == Some(t.id.as_str()) {
                continue;
            }
            if drop_here == Some(slot) {
                cards.push(drop_slot(palette, slot_h).into_any_element());
            }
            let below_before = from.as_ref().is_some_and(|(l, i)| *l == key && *i <= slot);
            let below_now = drop_here.is_some_and(|i| i <= slot);
            let shift = (f32::from(u8::from(below_before)) - f32::from(u8::from(below_now))) * step;
            // Its place in this drop area: a card with two labels shows in two swimlanes, so its
            // bounds are kept per area as well as per card.
            let bounds = self.card_bounds.clone();
            let place = format!("{key}|{}", t.id);
            let card = div().relative().child(self.card(t, false, palette, cx)).child(
                canvas(
                    move |b, _, _| {
                        bounds.borrow_mut().insert(place.clone(), b);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
            cards.push(if shift != 0. && dragging {
                div()
                    .relative()
                    .child(card)
                    .with_animation(
                        ElementId::NamedInteger(format!("card-slide-{}", t.id).into(), moves),
                        Animation::new(std::time::Duration::from_millis(480)).with_easing(ease_out_quint()),
                        move |card, t| card.top(px(shift * (1. - t))),
                    )
                    .into_any_element()
            } else {
                card.into_any_element()
            });
            slot += 1;
        }
        if drop_here == Some(slot) {
            cards.push(drop_slot(palette, slot_h).into_any_element());
        }
        (cards, drop_here.is_some())
    }

    /// The pointer moved over a place to drop on: the slot follows it. The card the pointer
    /// reaches swaps with the dragged one.
    pub fn track_drop(&mut self, key: &str, others: &[String], e: &DragMoveEvent<DraggedCard>, cx: &mut Context<Self>) {
        let pos = e.event.position;
        self.drag_pointer = Some(pos);
        if !e.bounds.contains(&pos) {
            return;
        }
        let dragged = e.drag(cx).task_id.clone();
        let bounds = self.card_bounds.clone();
        let bounds = bounds.borrow();
        // Which way the pointer is heading; turning back takes 8 px, so a shaky hand
        // doesn't swap a card back and forth.
        // Before any move, from where the card was pressed.
        let extreme = self.drag_extreme.unwrap_or(self.drag_press);
        if self.drag_dir >= 0 && pos.y > extreme {
            (self.drag_dir, self.drag_extreme) = (1, Some(pos.y));
        } else if self.drag_dir <= 0 && pos.y < extreme {
            (self.drag_dir, self.drag_extreme) = (-1, Some(pos.y));
        } else if (pos.y - extreme).abs() > px(8.) {
            (self.drag_dir, self.drag_extreme) = (-self.drag_dir, Some(pos.y));
        } else if self.drag_extreme.is_none() {
            self.drag_extreme = Some(pos.y);
        }
        let lane_cards: Vec<Bounds<Pixels>> =
            others
                .iter()
                .filter(|id| **id != dragged)
                .map(|id| bounds.get(&format!("{key}|{id}")).or_else(|| bounds.get(id)).copied().unwrap_or_default())
                .collect();
        let current = match &self.drop {
            Some(d) => (d.lane_id == key).then_some(d.index),
            None => self.slot_from.as_ref().filter(|(l, _)| *l == key).map(|(_, i)| *i),
        };
        // Coming in from another lane, the slot goes under the cards above the pointer.
        // Within the lane, the card the pointer reaches on its way swaps with it.
        let index = match current {
            None => lane_cards.iter().filter(|b| b.center().y < pos.y).count(),
            Some(mut index) => {
                if self.drag_dir > 0 {
                    while index < lane_cards.len() && lane_cards[index].top() <= pos.y {
                        index += 1;
                    }
                } else if self.drag_dir < 0 {
                    while index > 0 && lane_cards[index - 1].bottom() >= pos.y {
                        index -= 1;
                    }
                }
                index.min(lane_cards.len())
            }
        };
        let line_y = if index == 0 { e.bounds.top() + px(48.) } else { lane_cards[index - 1].bottom() + px(3.) };
        let target = DropTarget { task_id: dragged, lane_id: key.to_string(), index, line_y };
        // Only a new slot restarts the slide; the gap's height alone follows quietly.
        let moved = self.drop.as_ref().is_none_or(|d| d.lane_id != target.lane_id || d.index != target.index);
        if !moved {
            self.drop = Some(target);
        } else {
            // The slot moves: the cards it passes slide from where they were.
            let before = self.drop.as_ref().map(|d| (d.lane_id.clone(), d.index)).or_else(|| self.slot_from.take());
            self.slot_from = before;
            self.slot_moves += 1;
            self.drop = Some(target);
            cx.notify();
        }
    }

    /// A lane's header: state, name (double-click renames), count, add and menu.
    pub fn lane_header(&mut self, lane: &Lane, count: usize, palette: &Palette, cx: &mut Context<Self>) -> Div {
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
        let lane_menu_button = self.menu_picker(
            SharedString::from(format!("lane-menu:{}", lane.id)),
            Button::new(eid("lane-menu", &lane.id)).ghost().xsmall().child(theme::ellipsis(palette.accent)),
            lane_entries(&self.data.lanes(&lane.project_id).clone(), lane),
            palette,
            Side::Right,
            cx,
        );
        let lane_id = lane.id.clone();
        h_flex()
            .gap(px(8.))
            .h(px(30.))
            .child(theme::status_icon(lane.status, 16.))
            .child(name)
            .child(theme::count_badge(palette, count, false))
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
            .child(lane_menu_button)
    }

    pub fn card(&mut self, t: &TaskItem, is_dragged: bool, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.data.clone();
        let view = cx.entity().downgrade();
        let selected = self.selected.as_deref() == Some(t.id.as_str());
        let id = t.id.clone();
        let bounds = self.card_bounds.clone();
        let bounds_id = t.id.clone();
        let (task, preview_data, settings, preview_palette) = (t.clone(), data.clone(), self.settings.clone(), *palette);
        let hover_border = palette.accent.opacity(0.5);
        let lifted = view.clone();
        card_body(palette, &self.settings, &data, t, selected)
            .id(eid("card", &t.id))
            .relative()
            // Its size each frame: the slot a dragged card leaves is as tall as the card.
            .child(
                canvas(
                    move |b, _, _| {
                        bounds.borrow_mut().insert(bounds_id.clone(), b);
                    },
                    |_, _, _, _| {},
                )
                // Pinned to the card's edges: without insets it would sit inside the padding.
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, _| this.drag_press = e.position.y))
            .when(!selected, |d| d.hover(move |s| s.border_color(hover_border)))
            .when(is_dragged, |d| d.opacity(0.35))
            .on_click(cx.listener(move |this, _, window, cx| this.select(Some(id.clone()), window, cx)))
            .on_drag(DraggedCard { task_id: t.id.clone(), width: px(LANE_WIDTH - 20.) }, move |card, _, _, cx| {
                let (view, id) = (lifted.clone(), card.task_id.clone());
                cx.defer(move |cx| {
                    let _ = view.update(cx, |this, cx| {
                        // The slot starts where the card was.
                        this.slot_from = if this.settings.swimlanes != crate::settings::Swimlanes::None {
                            this.swim_origin(&id)
                        } else {
                            this.data.task(&id).map(|t| {
                                let lane = this.data.tasks(&t.project_id).iter().filter(|x| x.lane_id == t.lane_id);
                                (t.lane_id.clone(), lane.take_while(|x| x.id != id).count())
                            })
                        };
                        this.dragging_card = Some(id);
                        this.drop = None;
                        this.drag_dir = 0;
                        this.drag_extreme = Some(this.drag_press);
                        cx.notify();
                    });
                });
                let preview = CardPreview {
                    width: card.width,
                    task: task.clone(),
                    data: preview_data.clone(),
                    settings: settings.clone(),
                    palette: preview_palette,
                };
                cx.new(|_| preview)
            })
            .on_mouse_down(MouseButton::Right, {
                let key = format!("task-menu:{}", t.id);
                cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_context_glass(key.clone(), e.position, cx))
            })
    }
}

/// A lane's scroll, eased: the wheel sets where to go, and each frame covers part of the way.
#[derive(Default, Clone, Copy)]
pub struct LaneScroll {
    /// How far the cards are scrolled up, now and where they are heading.
    pub pos: f32,
    pub target: f32,
    /// The lane's visible height and its cards' full height, from the last frame.
    pub view: f32,
    pub content: f32,
    /// Where the lane's visible part is on screen, for scrolling it while a card is dragged.
    pub area: Bounds<Pixels>,
}

impl LaneScroll {
    fn max(&self) -> f32 {
        (self.content - self.view).max(0.)
    }

    /// One frame toward the target; true while still moving.
    fn step(&mut self) -> bool {
        let gap = self.target - self.pos;
        if gap.abs() < 0.5 {
            self.pos = self.target;
            return false;
        }
        self.pos += gap * 0.25;
        true
    }
}

impl OpenBoard {
    /// The lane's cards in a clipped box that scrolls with `LaneScroll` rather than at once.
    pub fn lane_scroller(&mut self, lane_id: &str, list: Div, cx: &mut Context<Self>) -> impl IntoElement {
        let id = lane_id.to_string();
        let state = self.lane_scroll.borrow().get(&id).copied().unwrap_or_default();
        let mut now = state;
        // A card held near the top or bottom of the lane scrolls it, faster the closer it gets.
        let mut pushing = false;
        if let Some(at) = self.drag_pointer.filter(|_| self.dragging_card.is_some() && cx.has_active_drag()) {
            let a = now.area;
            let zone = 56.;
            if a.size.height > px(0.) && at.x >= a.left() && at.x <= a.right() {
                let (from_top, from_bottom) = (f32::from(at.y - a.top()), f32::from(a.bottom() - at.y));
                let speed = |d: f32| 3. + 15. * (1. - (d / zone).clamp(0., 1.));
                if (-zone..zone).contains(&from_top) && now.target > 0. {
                    now.target = (now.target - speed(from_top.max(0.))).max(0.);
                    pushing = true;
                } else if (-zone..zone).contains(&from_bottom) && now.target < now.max() {
                    now.target = (now.target + speed(from_bottom.max(0.))).min(now.max());
                    pushing = true;
                }
            }
        }
        now.target = now.target.clamp(0., now.max());
        let moving = now.step() || pushing;
        self.lane_scroll.borrow_mut().insert(id.clone(), now);
        // Still gliding: draw again next frame (once per frame, whichever lane asks first).
        if moving && !self.lane_frame_due {
            self.lane_frame_due = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(8)).await;
                let _ = this.update(cx, |this, cx| {
                    this.lane_frame_due = false;
                    cx.notify();
                });
            })
            .detach();
        }
        let (measure, wheel) = (self.lane_scroll.clone(), self.lane_scroll.clone());
        let (measure_id, wheel_id) = (id.clone(), id.clone());
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .child(div().absolute().left_0().right_0().top(px(-now.pos)).child(list))
            // The visible height and the cards' height, for the scroll's bounds.
            .on_children_prepainted(move |bounds, _, _| {
                let Some(content) = bounds.first() else { return };
                if let Some(s) = measure.borrow_mut().get_mut(&measure_id) {
                    s.content = f32::from(content.size.height);
                }
            })
            .child(
                canvas(
                    {
                        let measure = self.lane_scroll.clone();
                        let id = id.clone();
                        move |b, _, _| {
                            if let Some(s) = measure.borrow_mut().get_mut(&id) {
                                s.view = f32::from(b.size.height);
                                s.area = b;
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .id(eid("lane-scroll", lane_id))
            .on_scroll(cx.listener(move |_, e: &ScrollEvent, _, cx| {
                let d = e.delta.pixel_delta(px(20.));
                let (x, y) = (f32::from(d.x), f32::from(d.y));
                // Sideways and Shift+wheel belong to the board.
                if e.modifiers.shift || y == 0. || x.abs() > y.abs() {
                    return;
                }
                let mut lanes = wheel.borrow_mut();
                let s = lanes.entry(wheel_id.clone()).or_default();
                if s.max() <= 0. {
                    return;
                }
                cx.stop_propagation();
                // A wheel notch moves a bit more than its line, like the system's lists.
                let push = if matches!(e.delta, ScrollDelta::Lines(_)) { y * 2.4 } else { y };
                s.target = (s.target - push).clamp(0., s.max());
                drop(lanes);
                cx.notify();
            }))
    }
}

/// Where the dragged card would land: a blue dashed card of its height.
fn drop_slot(palette: &Palette, height: f32) -> Div {
    div()
        .relative()
        .h(px(height))
        .rounded(px(10.))
        .bg(palette.accent.opacity(if palette.dark { 0.16 } else { 0.10 }))
        .child(theme::dashed_outline(palette.accent.opacity(0.85), 10.))
}

/// A card's contents, shared by the board and the card under the pointer while dragging.
/// How long the toolbar's Display and Add buttons take to grow or shrink.
const MORPH: std::time::Duration = std::time::Duration::from_millis(420);

/// A line of text's width, in pixels.
fn text_width(window: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: Font { weight, ..window.text_style().font() },
        color: black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(window.text_system().layout_line(text, px(size), &[run], None).width).ceil()
}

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
        .when(settings.card_key, |d| d.child(
            h_flex()
                .gap(px(6.))
                .child(theme::kind_icon(t.kind))
                .child(div().text_size(px(12.)).text_color(palette.muted).child(data.key(t)))
                .child(div().flex_1())
                .when(done, |d| d.child(theme::status_icon(TaskStatus::Done, 14.))),
        ))
        .child(
            div()
                .text_size(px(14.5))
                .when(done, |d| d.text_color(palette.muted))
                .when(done && settings.strike_done, |d| d.line_through())
                .child(t.title.clone()),
        )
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
        // Lifted: on a deeper shadow, with an accent edge.
        let p = self.palette;
        card_body(&p, &self.settings, &self.data, &self.task, false)
            .w(self.width)
            .border_color(p.accent.opacity(0.55))
            .shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., if p.dark { 0.55 } else { 0.22 }),
                offset: point(px(0.), px(14.)),
                blur_radius: px(30.),
                spread_radius: px(0.),
                inset: false,
            }])
            .text_color(p.text)
            .text_size(px(14.))
    }
}

// ----- Menus -----

/// Right-click on a card or a list row.
/// Right-click on a card or a list row.
pub fn task_entries(data: &Data, t: &TaskItem) -> Vec<Entry> {
    let done = t.status == TaskStatus::Done;
    let pinned = data.pins(&t.project_id).iter().any(|p| p.item_id == t.id);
    let key = data.key(t);
    let (t1, t4, t5, t6, t7) = (t.clone(), t.clone(), t.clone(), t.clone(), t.clone());
    let mut lanes = Vec::new();
    for lane in data.lanes(&t.project_id).iter() {
        let (id, lane_id) = (t.id.clone(), lane.id.clone());
        let here = lane.id == t.lane_id;
        let status = lane.status;
        lanes.push(
            Entry::new(lane.name.clone(), here, move |this, cx| this.move_task(id.clone(), lane_id.clone(), 0, cx))
                .disabled(here)
                .lead(move || theme::status_icon(status, 14.).into_any_element()),
        );
    }
    let priorities = theme::PRIORITIES
        .into_iter()
        .map(|pr| {
            let task = t.clone();
            Entry::new(theme::priority_name(pr), t.priority == pr, move |this, cx| this.update_task(TaskItem { priority: pr, ..task.clone() }, cx))
        })
        .collect();
    let status = t.status;
    let mut entries = vec![
        Entry::act("Open", move |this, window, cx| this.select(Some(t1.id.clone()), window, cx)),
        Entry::Separator,
        Entry::sub("Status", lanes).lead(move || theme::status_icon(status, 14.).into_any_element()),
        Entry::sub("Priority", priorities),
    ];
    entries.extend([
        Entry::Separator,
        Entry::new(if done { "Mark not done" } else { "Mark done" }, false, move |this, cx| {
            let id = t4.id.clone();
            this.exec(cx, |s| s.set_task_status(id, if done { TaskStatus::Todo } else { TaskStatus::Done }));
        }),
        Entry::new(if pinned { "Unpin" } else { "Pin to sidebar" }, false, move |this, cx| this.toggle_pin(PinKind::Task, &t5.id, &t5.project_id, cx)),
        Entry::new("Copy id", false, move |this, cx| this.copy_text(key.clone(), cx)),
        Entry::Separator,
        Entry::new("Archive", false, move |this, cx| {
            let id = t6.id.clone();
            this.exec(cx, |s| s.archive_task(id));
        }),
        Entry::act("Delete…", move |this, window, cx| this.confirm_delete_task(&t7.id, window, cx)).danger(),
    ]);
    entries
}

/// A lane's ⋯ menu.
fn lane_entries(lanes: &[Lane], lane: &Lane) -> Vec<Entry> {
    let (l1, l2, l4, l5) = (lane.clone(), lane.clone(), lane.clone(), lane.clone());
    let mut entries = vec![
        Entry::act("New work item…", move |this, window, cx| this.new_task_dialog(Some(l1.id.clone()), window, cx)),
        Entry::act("Rename", move |this, window, cx| {
            this.renaming_lane = Some(l2.id.clone());
            OpenBoard::edit_field(&this.inputs.rename_lane, &l2.name, window, cx);
            cx.notify();
        }),
    ];
    if lane.status != TaskStatus::Backlog {
        entries.push(Entry::Separator);
        entries.push(Entry::title("Lane type"));
        for s in theme::BOARD_STATUSES {
            let id = lane.id.clone();
            entries.push(
                Entry::new(theme::status_name(s), lane.status == s, move |this, cx| {
                    let id = id.clone();
                    this.exec(cx, |st| st.set_lane_status(id, s));
                })
                .lead(move || theme::status_icon(s, 14.).into_any_element()),
            );
        }
    }
    // move_lane counts board lanes only (the backlog is not one), so work out this lane's place among them.
    let board: Vec<&Lane> = lanes.iter().filter(|l| l.status != TaskStatus::Backlog).collect();
    let place = board.iter().position(|l| l.id == lane.id);
    let movable = place.is_some_and(|b| b > 0) || place.is_some_and(|b| b + 1 < board.len());
    if movable {
        entries.push(Entry::Separator);
    }
    if let Some(b) = place.filter(|b| *b > 0) {
        let id = lane.id.clone();
        entries.push(Entry::new("Move left", false, move |this, cx| {
            let id = id.clone();
            this.exec(cx, |s| s.move_lane(id, (b - 1) as u32));
        }));
    }
    if let Some(b) = place.filter(|b| b + 1 < board.len()) {
        let id = lane.id.clone();
        entries.push(Entry::new("Move right", false, move |this, cx| {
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
        entries.push(Entry::Separator);
        entries.push(
            Entry::act("Delete lane…", move |this, window, cx| crate::dialogs::open_delete_lane(this, l5.clone(), target.clone(), window, cx))
                .danger(),
        );
    }
    entries
}

#[derive(Clone, Copy, PartialEq)]
enum Facet {
    Kind,
    Priority,
    Labels,
    Module,
}

impl OpenBoard {
    /// Type, priority, labels and module, each a round button in one capsule. A button shows the
    /// accent while its filter is on.
    fn filter_buttons(&mut self, pid: &str, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let f = self.filters.clone();
        let facets = [
            (Facet::Kind, "filter-kind", Lucide::LayoutGrid, "Filter by type", !f.kind.is_empty()),
            (Facet::Priority, "filter-priority", Lucide::ChartNoAxesColumnIncreasing, "Filter by priority", !f.priority.is_empty()),
            (Facet::Labels, "filter-labels", Lucide::Tag, "Filter by labels", !f.labels.is_empty()),
            (Facet::Module, "filter-module", Lucide::Package, "Filter by module", f.module.is_some()),
        ];
        let rule = palette.text.opacity(if palette.dark { 0.16 } else { 0.12 });
        let mut group = toolbar_glass(h_flex().h(px(34.)).px(px(3.)).rounded_full(), palette);
        for (i, (facet, id, glyph, tip, on)) in facets.into_iter().enumerate() {
            if i > 0 {
                group = group.child(div().w(px(1.)).h(px(16.)).bg(rule));
            }
            let open = self.glass_menu.as_deref() == Some(id);
            let button = Button::new(id)
                .ghost()
                .small()
                .w(px(34.))
                .h(px(28.))
                .rounded_full()
                .selected(open)
                .when(facet != Facet::Priority, |b| b.icon(icon(glyph, 15., if on { palette.accent } else { palette.text })))
                // Priority shows all four bars.
                .when(facet == Facet::Priority, |b| b.child(theme::priority_bars(if on { palette.accent } else { palette.text })))
                .when(!open, |b| b.tooltip(tip));
            let entries = facet_entries(facet, &self.data, &f, pid, palette);
            group = group.child(self.menu_picker(id, button, entries, palette, Side::Right, cx));
        }
        group
    }

    fn display_entries(&self) -> Vec<Entry> {
        let s = &self.settings;
        let toggle = |label: &'static str, on: bool, f: fn(&mut Settings)| {
            Entry::new(label, on, move |this, cx| {
                f(&mut this.settings);
                cx.notify();
            })
            .keep_open()
        };
        let pick = |items: Vec<(&'static str, bool, fn(&mut Settings))>| -> Vec<Entry> {
            items
                .into_iter()
                .map(|(label, on, f)| {
                    Entry::new(label, on, move |this, cx| {
                        f(&mut this.settings);
                        cx.notify();
                    })
                })
                .collect()
        };
        use crate::settings::DoneWindow;
        vec![
            Entry::title("Show on cards"),
            toggle("Type and ID", s.card_key, |s| s.card_key = !s.card_key),
            toggle("Priority", s.card_priority, |s| s.card_priority = !s.card_priority),
            toggle("Labels", s.card_labels, |s| s.card_labels = !s.card_labels),
            toggle("Due date", s.card_due, |s| s.card_due = !s.card_due),
            toggle("Module", s.card_module, |s| s.card_module = !s.card_module),
            Entry::Separator,
            toggle("Backlog column", s.show_backlog, |s| s.show_backlog = !s.show_backlog),
            Entry::sub(
                "Swimlanes",
                pick(vec![
                    ("None", s.swimlanes == Swimlanes::None, |s| s.swimlanes = Swimlanes::None),
                    ("Module", s.swimlanes == Swimlanes::Module, |s| s.swimlanes = Swimlanes::Module),
                    ("Priority", s.swimlanes == Swimlanes::Priority, |s| s.swimlanes = Swimlanes::Priority),
                    ("Label", s.swimlanes == Swimlanes::Label, |s| s.swimlanes = Swimlanes::Label),
                ]),
            ),
            Entry::sub(
                "Density",
                pick(vec![
                    ("Comfortable", !s.compact, |s| s.compact = false),
                    ("Compact", s.compact, |s| s.compact = true),
                ]),
            ),
            Entry::sub(
                "Done lanes show",
                pick(vec![
                    ("Last 7 days", s.done_window == DoneWindow::Week, |s| s.done_window = DoneWindow::Week),
                    ("Last 30 days", s.done_window == DoneWindow::Month, |s| s.done_window = DoneWindow::Month),
                    ("All", s.done_window == DoneWindow::All, |s| s.done_window = DoneWindow::All),
                ]),
            ),
        ]
    }
}

/// One filter's menu: its title, its values, then a Clear that clears only this filter. Type,
/// priority and labels take several values, so their menu stays open; a module is one pick.
fn facet_entries(facet: Facet, data: &Data, f: &Filters, pid: &str, palette: &Palette) -> Vec<Entry> {
    let palette = *palette;
    let mut entries = Vec::new();
    let active;
    match facet {
        Facet::Kind => {
            active = !f.kind.is_empty();
            entries.push(Entry::title("Type"));
            for k in theme::KINDS {
                entries.push(
                    Entry::new(theme::kind_name(k), f.kind.contains(&k), move |this, _| toggle(&mut this.filters.kind, k))
                        .lead(move || theme::kind_icon(k).into_any_element())
                        .keep_open(),
                );
            }
        }
        Facet::Priority => {
            active = !f.priority.is_empty();
            entries.push(Entry::title("Priority"));
            for pr in theme::PRIORITIES {
                entries.push(
                    Entry::new(theme::priority_name(pr), f.priority.contains(&pr), move |this, _| toggle(&mut this.filters.priority, pr))
                        .lead(move || theme::priority_icon(pr, &palette).into_any_element())
                        .keep_open(),
                );
            }
        }
        Facet::Labels => {
            active = !f.labels.is_empty();
            entries.push(Entry::title("Labels"));
            if data.labels(pid).is_empty() {
                entries.push(Entry::new("No labels yet", false, |_, _| {}).disabled(true));
            }
            for l in data.labels(pid) {
                let (id, color) = (l.id.clone(), theme::named_color(&l.color));
                entries.push(
                    Entry::new(l.name.clone(), f.labels.contains(&l.id), move |this, _| toggle(&mut this.filters.labels, id.clone()))
                        .lead(move || theme::dot(color, 9.).into_any_element())
                        .keep_open(),
                );
            }
        }
        Facet::Module => {
            active = f.module.is_some();
            entries.push(Entry::title("Module"));
            entries.push(Entry::new("Any", f.module.is_none(), |this, _| this.filters.module = None));
            for m in data.modules(pid) {
                let id = m.id.clone();
                entries.push(Entry::new(m.name.clone(), f.module.as_deref() == Some(m.id.as_str()), move |this, _| {
                    this.filters.module = Some(id.clone())
                }));
            }
        }
    }
    entries.push(Entry::Separator);
    entries.push(
        Entry::new("Clear filter", false, move |this, _| match facet {
            Facet::Kind => this.filters.kind.clear(),
            Facet::Priority => this.filters.priority.clear(),
            Facet::Labels => this.filters.labels.clear(),
            Facet::Module => this.filters.module = None,
        })
        .disabled(!active),
    );
    entries
}

/// Adds `value` to the list, or takes it out when it is already there.
fn toggle<T: PartialEq>(list: &mut Vec<T>, value: T) {
    match list.iter().position(|x| *x == value) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(value),
    }
}

/// The toolbar's glass: in dark mode on the page's own color, so the buttons read as panes of
/// glass over it rather than gray blocks.
pub fn toolbar_glass<E: Styled>(element: E, palette: &Palette) -> E {
    if palette.dark {
        element
            .bg(linear_gradient(180., linear_color_stop(theme::mix(palette.page, white(), 0.05), 0.), linear_color_stop(palette.page, 1.)))
            .border_1()
            .border_color(white().opacity(0.12))
            .shadow(vec![BoxShadow {
                color: hsla(0., 0., 0., 0.35),
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            }])
    } else {
        crate::ui::glass(element, palette)
    }
}

/// A toolbar pill: fully rounded glass.
fn pill(button: Button, palette: &Palette) -> Button {
    toolbar_glass(button.small().h(px(34.)).rounded_full(), palette)
}
