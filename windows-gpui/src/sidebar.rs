//! The sidebar: one project at a time (its pages, pins, modules and labels), and the projects in a
//! capsule along the bottom.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::PinKind;

use std::time::Duration;

use crate::app::{Command, Filters, LabelDrag, OpenBoard};
use crate::dialogs;
use crate::settings::Page;
use crate::theme::{self, Palette, icon, ui_icon};
use crate::ui::{View, eid, item, nav_row, window_controls};

/// How far a pressed label moves before it lifts for reordering (less is still a click).
const DRAG_THRESHOLD: f32 = 3.;
/// A label row and the gap under it.
const LABEL_SLOT: f32 = 32.;
/// The project capsule: tile size, gap and padding; the current project's tile is a little smaller.
/// The project capsule (design "B — Aérée"): a pill 40 px high; each project takes a 34 px slot; the
/// current one sits on a 26 px tile with 7 px corners, which stays 6 px or more from the pill's
/// curve even in the first and last slot. Its icon is a little smaller than the others.
const SLOT: f32 = 34.;
/// Projects shown at once in the capsule.
const VISIBLE: usize = 5;
const CAPSULE_PAD: f32 = 7.;
const SELECTED: f32 = 26.;
const SELECTED_RADIUS: f32 = 7.;
const ICON: f32 = 17.;
const ICON_PICKED: f32 = 15.;
/// The selection's slide and the picked icon's growth.
const SLIDE: Duration = Duration::from_millis(380);
/// The sidebar menus' swap when the carousel moves.
const MENU_SLIDE: Duration = Duration::from_millis(320);

fn ease_out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

impl OpenBoard {
    pub fn render_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = crate::theme::sidebar_palette(self.shown_project().as_ref(), cx);
        let data = self.data.clone();
        let view = cx.entity().downgrade();

        // Where the system title bar was: the window buttons, the button that folds the sidebar,
        // and the rest of the row moves the window.
        let titlebar = h_flex()
            .flex_shrink_0()
            .h(px(40.))
            .gap(px(12.))
            .pl(px(4.))
            .child(window_controls(window))
            .child(
                crate::ui::tinted(Button::new("hide-sidebar").small(), &palette, cx)
                    .icon(icon(Lucide::PanelLeft, 16., palette.muted))
                    .tooltip("Hide sidebar (Ctrl+S)")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.show_sidebar = false;
                        cx.notify();
                    })),
            )
            .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag));

        let search = h_flex()
            .id("sidebar-search")
            .flex_shrink_0()
            .h(px(34.))
            .gap(px(8.))
            .px(px(10.))
            .rounded(px(9.))
            .bg(palette.search_bg)
            .cursor_pointer()
            .text_color(palette.search_text)
            .child(ui_icon(IconName::Search, 15., palette.search_text))
            .child(div().flex_1().child("Search"))
            .child(div().text_size(px(12.)).opacity(0.7).child("Ctrl K"))
            .on_click(cx.listener(|this, _, window, cx| dialogs::open_search(this, window, cx)));

        let top = v_flex().gap(px(4.)).child(titlebar).child(search);

        // Moving through the carousel, the old project's menus slide out on one side while the new
        // ones come in from the other.
        let width = self.settings.sidebar_width;
        let (slide_from, slide_to, slide_count) = self.slide;
        let dir = if slide_to >= slide_from { 1. } else { -1. };
        let leaving = self
            .slide_prev
            .clone()
            .filter(|(_, at)| at.elapsed() < MENU_SLIDE && self.settings.motion != crate::settings::Motion::Off)
            .and_then(|(id, _)| data.project(&id).cloned());
        let old_body = leaving.map(|old| {
            // The old menus as that project was left: its page and filters.
            let (page, filters) = (self.page, self.filters.clone());
            if let Some(v) = self.settings.project_views.get(&old.id).cloned() {
                self.page = v.page;
                self.filters = Filters { labels: v.labels, module: v.module, ..Default::default() };
            }
            let body = self.sidebar_body(Some(old), &palette, window, cx);
            (self.page, self.filters) = (page, filters);
            div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(width - 10.))
                .h_full()
                .flex()
                .flex_col()
                .child(body)
                .with_animation(
                    ElementId::NamedInteger("menus-out".into(), slide_count as u64),
                    Animation::new(MENU_SLIDE).with_easing(ease_out_cubic),
                    move |d, t| d.left(px(-dir * width * t)).opacity(1. - t),
                )
        });
        let current_body = self.sidebar_body(self.current_project(), &palette, window, cx);
        let animate_in = old_body.is_some();
        let new_body = div().relative().size_full().flex().flex_col().child(current_body);
        let body = div()
            .flex_1()
            .min_h_0()
            .relative()
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(old_body)
            .map(|d| {
                if animate_in {
                    d.child(new_body.with_animation(
                        ElementId::NamedInteger("menus-in".into(), slide_count as u64),
                        Animation::new(MENU_SLIDE).with_easing(ease_out_cubic),
                        move |d, t| d.left(px(dir * width * (1. - t))).opacity(t),
                    ))
                    .into_any_element()
                } else {
                    d.child(new_body).into_any_element()
                }
            });

        // Bottom bar: Settings on the left and New project on the right, in the accent color with no
        // background; between them every project in one capsule. The current project sits on a tile
        // of its color that slides from the previous one (`slide`).
        let accent = palette.accent;
        let current = self.project.clone();
        let current_index = current.as_ref().and_then(|id| data.projects.iter().position(|p| p.id == *id));
        // A carousel of at most `VISIBLE` projects: the first ones stay put until the current project
        // passes the middle slot, then the row slides to keep it centered. The selection and the row
        // move together (`slide`).
        let count = data.projects.len();
        let visible = count.min(VISIBLE);
        let first_shown = |i: usize| i.saturating_sub(VISIBLE / 2).min(count.saturating_sub(VISIBLE)) as f32;
        let (slide_from, slide_to, slide_count) = self.slide;
        let (from, to) = match current_index {
            Some(index) if slide_to == index && slide_from < count => (slide_from, index),
            Some(index) => (index, index),
            None => (0, 0),
        };
        let left = |i: f32| px((SLOT - SELECTED) / 2. + i * SLOT);
        // The selection tile keeps the project's color; its icon turns black in a Light sidebar and
        // white otherwise.
        let mode = self.shown_project().map(|p| p.theme_mode);
        let picked_fg = match mode {
            Some(openboard_core::ThemeMode::Light) => hsla(0., 0., 0.1, 1.),
            _ => white(),
        };
        let highlight = current_index.and_then(|index| data.projects.get(index)).map(|p| {
            let tile = theme::project_gradient(theme::project_color(p));
            let (from, to) = (from as f32, to as f32);
            div()
                .absolute()
                .top_0()
                .left(left(to))
                .size(px(SELECTED))
                .rounded(px(SELECTED_RADIUS))
                .bg(tile)
                .shadow_xs()
                .with_animation(
                    ElementId::NamedInteger("project-slide".into(), slide_count as u64),
                    Animation::new(SLIDE).with_easing(ease_out_cubic),
                    move |tile, t| tile.left(left(from + (to - from) * t)),
                )
        });
        let idle = palette.search_text;
        let (row_from, row_to) = (first_shown(from), first_shown(to));
        let row = div()
            .absolute()
            .top_0()
            .left(px(-row_to * SLOT))
            .h(px(SELECTED))
            .flex()
            .children(highlight)
                    .children(data.projects.iter().enumerate().map(|(i, p)| {
                let is_current = current_index == Some(i);
                let tip = if i < 9 { format!("{}  (Alt+{})", p.name, i + 1) } else { p.name.clone() };
                let id = p.id.clone();
                // The picked project's icon settles to its smaller size and turns white as the
                // selection arrives.
                let glyph = match theme::project_lucide(p) {
                    Some(lucide) if is_current => icon(lucide, ICON_PICKED, picked_fg)
                        .with_animation(
                            ElementId::NamedInteger("project-pick".into(), slide_count as u64),
                            Animation::new(SLIDE).with_easing(ease_out_cubic),
                            move |icon, t| icon.size(px(ICON + (ICON_PICKED - ICON) * t)).text_color(theme::mix(idle, picked_fg, t)),
                        )
                        .into_any_element(),
                    _ => theme::project_icon(p, if is_current { ICON_PICKED } else { ICON }, if is_current { picked_fg } else { idle }),
                };
                div()
                    .id(eid("project", &p.id))
                    .flex_shrink_0()
                    .w(px(SLOT))
                    .h(px(SELECTED))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(SELECTED))
                            .rounded(px(SELECTED_RADIUS))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!is_current, |d| d.hover(|s| s.bg(palette.nav_hover)))
                            .child(glyph),
                    )
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| this.open_project(&id, window, cx)))
                    .context_menu({
                        let (view, pid) = (view.clone(), p.id.clone());
                        move |menu, _, _| project_menu(menu, &view, &pid)
                    })
            }))
            .with_animation(
                ElementId::NamedInteger("project-row".into(), slide_count as u64),
                Animation::new(SLIDE).with_easing(ease_out_cubic),
                move |row, t| row.left(px(-(row_from + (row_to - row_from) * t) * SLOT)),
            );
        // The window onto the row sits inside the pill's padding, so nothing slides under its ends.
        let group = div()
            .id("projects")
            .flex_shrink_0()
            .h(px(SELECTED + 2. * CAPSULE_PAD))
            .p(px(CAPSULE_PAD))
            .rounded_full()
            .bg(palette.search_bg)
            .child(div().relative().w(px(visible as f32 * SLOT)).h(px(SELECTED)).overflow_hidden().child(row));
        // Settings and New project: the accent-colored icon alone, a soft tile on hover.
        let plain = |id: &'static str, glyph: IconName, tip: &'static str| {
            div()
                .id(id)
                .flex_shrink_0()
                .size(px(26.))
                .rounded(px(7.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(palette.nav_hover))
                .child(ui_icon(glyph, 18., accent))
                .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        };
        let bottom = h_flex()
            .flex_shrink_0()
            .gap(px(2.))
            .pt(px(6.))
            .child(
                plain("settings", IconName::Settings, "Settings (Ctrl+,)")
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::Settings, window, cx))),
            )
            .child(div().flex_1().min_w_0().flex().justify_center().child(group))
            .child(
                plain("new-project", IconName::Plus, "New project (Ctrl+Shift+N)")
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::NewProject, window, cx))),
            );

        v_flex()
            .size_full()
            .pt(px(4.))
            .pb(px(8.))
            .pl(px(8.))
            .pr(px(2.))
            .child(top)
            .child(body)
            .child(bottom)
    }

    /// The sidebar's menus for one project: its pages, pins, modules and labels.
    fn sidebar_body(&mut self, project: Option<openboard_core::Project>, palette: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = palette.clone();
        let data = self.data.clone();
        let view = cx.entity().downgrade();
        let muted = palette.muted;
        let _ = &window;
        match project {
            None => v_flex()
                .gap(px(8.))
                .pt(px(14.))
                .px(px(8.))
                .child(div().text_color(muted).child("No projects yet."))
                .child(
                    Button::new("create-project")
                        .small()
                        .label("Create a project")
                        .on_click(cx.listener(|this, _, window, cx| this.run(Command::NewProject, window, cx))),
                )
                .into_any_element(),
            Some(project) => {
                let pid = project.id.clone();
                let archived = data.archived(&project.id).len();
                let page = self.page;
                let module_filter = self.filters.module.clone();
                let label_filter = self.filters.labels.clone();

                let page_row = |id: &'static str, lucide: Lucide, text: &str, target: Page, selected: bool, trailing: Option<String>| {
                    nav_row(id.into(), &palette, icon(lucide, 15., muted), text.to_string(), selected, trailing).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.page = target;
                            // Board shows every work item: no module or label filter left over.
                            if target == Page::Items {
                                this.filters.module = None;
                                this.filters.labels.clear();
                            }
                            cx.notify();
                        }),
                    )
                };

                let mut list = v_flex()
                    .gap(px(2.))
                    .child(div().h(px(14.)))
                    .child(page_row("nav-overview", Lucide::LayoutGrid, "Overview", Page::Overview, page == Page::Overview, None))
                    .child(page_row(
                        "nav-items",
                        Lucide::Layers,
                        "Board",
                        Page::Items,
                        page == Page::Items && module_filter.is_none() && label_filter.is_empty(),
                        None,
                    ))
                    .child(page_row("nav-modules", Lucide::Box, "Modules", Page::Modules, page == Page::Modules, None))
                    .child(page_row("nav-labels", Lucide::Tag, "Labels", Page::Labels, page == Page::Labels, None))
                    .when(archived > 0, |d| {
                        d.child(page_row(
                            "nav-archived",
                            Lucide::Archive,
                            "Archived",
                            Page::Archived,
                            page == Page::Archived,
                            Some(archived.to_string()),
                        ))
                    });

                // Pinned work items and modules.
                let pins = data.pins(&project.id).clone();
                if !pins.is_empty() {
                    let open = self.section_open("pins");
                    list = list.child(self.section_title("pins", "Pinned", &palette, cx));
                    if open {
                        for pin in &pins {
                            match pin.kind {
                                PinKind::Task => {
                                    let Some(t) = data.task(&pin.item_id) else { continue };
                                    let selected = self.selected.as_deref() == Some(t.id.as_str());
                                    let id = t.id.clone();
                                    let row = nav_row(eid("pin", &t.id), &palette, theme::kind_icon(t.kind), t.title.clone(), selected, Some(data.key(t)))
                                        .on_click(cx.listener(move |this, _, window, cx| this.open_task(&id, window, cx)))
                                        .context_menu({
                                            let (view, item_id, pid) = (view.clone(), pin.item_id.clone(), pid.clone());
                                            move |menu, _, _| {
                                                let (item_id, pid) = (item_id.clone(), pid.clone());
                                                menu.item(item("Unpin", &view, move |this, _, cx| this.toggle_pin(PinKind::Task, &item_id, &pid, cx)))
                                            }
                                        });
                                    list = list.child(row);
                                }
                                PinKind::Module => {
                                    let Some(m) = data.module(&project.id, &pin.item_id) else { continue };
                                    let selected = page == Page::Items && module_filter.as_deref() == Some(m.id.as_str());
                                    let (mid, p2) = (m.id.clone(), pid.clone());
                                    let row = nav_row(eid("pinm", &m.id), &palette, icon(Lucide::Box, 15., muted), m.name.clone(), selected, None)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.run(Command::OpenModule(p2.clone(), mid.clone()), window, cx)
                                        }))
                                        .context_menu({
                                            let (view, item_id, pid) = (view.clone(), pin.item_id.clone(), pid.clone());
                                            move |menu, _, _| {
                                                let (item_id, pid) = (item_id.clone(), pid.clone());
                                                menu.item(item("Unpin", &view, move |this, _, cx| this.toggle_pin(PinKind::Module, &item_id, &pid, cx)))
                                            }
                                        });
                                    list = list.child(row);
                                }
                                PinKind::Cycle => {}
                            }
                        }
                    }
                }

                // Modules.
                let modules = data.modules(&project.id).clone();
                if !modules.is_empty() {
                    let open = self.section_open("modules");
                    list = list.child(self.section_title("modules", "Modules", &palette, cx));
                    if open {
                        for m in &modules {
                            let selected = page == Page::Items && module_filter.as_deref() == Some(m.id.as_str());
                            let pinned = pins.iter().any(|p| p.item_id == m.id);
                            let (mid, p2) = (m.id.clone(), pid.clone());
                            let row = nav_row(eid("mod", &m.id), &palette, icon(Lucide::Box, 15., muted), m.name.clone(), selected, None)
                                .on_click(cx.listener(move |this, _, window, cx| this.run(Command::OpenModule(p2.clone(), mid.clone()), window, cx)))
                                .context_menu({
                                    let (view, mid, pid) = (view.clone(), m.id.clone(), pid.clone());
                                    move |menu, _, _| {
                                        let (mid, pid) = (mid.clone(), pid.clone());
                                        let label = if pinned { "Unpin" } else { "Pin to sidebar" };
                                        menu.item(item(label, &view, move |this, _, cx| this.toggle_pin(PinKind::Module, &mid, &pid, cx)))
                                    }
                                });
                            list = list.child(row);
                        }
                    }
                }

                // Labels.
                // Labels. Pressing one and moving lifts it: a copy follows the pointer while the others slide out
                // of its way, and letting go saves the order (`end_label_drag`).
                let mut labels = data.labels(&project.id).clone();
                let dragging = self.label_drag.as_ref().map(|d| d.id.clone());
                if let Some(drag) = &self.label_drag {
                    labels.sort_by_key(|l| drag.order.iter().position(|id| *id == l.id).unwrap_or(usize::MAX));
                }
                if !labels.is_empty() {
                    let open = self.section_open("labels");
                    list = list.child(self.section_title("labels", "Labels", &palette, cx));
                    if open {
                        let top = self.label_top.clone();
                        // A zero-height first child marks where the rows start (`label_top`).
                        let mut rows = v_flex().child(div().h(px(0.))).on_children_prepainted(move |bounds, _, _| {
                            if let Some(first) = bounds.first() {
                                top.set(first.top());
                            }
                        });
                        for l in &labels {
                            let selected = page == Page::Items && label_filter == vec![l.id.clone()];
                            let lifted = dragging.as_deref() == Some(l.id.as_str());
                            let (lid, pressed) = (l.id.clone(), l.id.clone());
                            let row = nav_row(eid("lab", &l.id), &palette, theme::dot(theme::named_color(&l.color), 9.), l.name.clone(), selected, None)
                                .mb(px(LABEL_SLOT - 30.))
                                .when(lifted, |d| d.opacity(0.))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, e: &MouseDownEvent, _, _| {
                                        this.label_click_eaten = false;
                                        this.label_press = Some((pressed.clone(), e.position.y));
                                    }),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    // The release that ends a drag isn't a click, whichever handler runs first.
                                    if this.label_drag.is_some() || std::mem::take(&mut this.label_click_eaten) {
                                        return;
                                    }
                                    this.page = Page::Items;
                                    this.filters = Filters { labels: vec![lid.clone()], ..Default::default() };
                                    cx.notify();
                                }));
                            // A row the lifted one just passed slides from its old slot to its new one.
                            let shift = self.label_shift.0.get(&l.id).copied();
                            rows = match shift {
                                Some(from) => rows.child(row.relative().with_animation(
                                    ElementId::NamedInteger(format!("label-shift-{}", l.id).into(), self.label_shift.1 as u64),
                                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_cubic),
                                    move |row, t| row.top(px(from * (1. - t))),
                                )),
                                None => rows.child(row),
                            };
                        }
                        list = list.child(rows);
                    }
                }

                // The lifted label's copy under the pointer.
                if let Some(drag) = &self.label_drag
                    && let Some(l) = labels.iter().find(|l| l.id == drag.id)
                {
                    let ghost = nav_row(eid("lab-ghost", &l.id), &palette, theme::dot(theme::named_color(&l.color), 9.), l.name.clone(), true, None)
                        .w(px(self.settings.sidebar_width - 10.))
                        .shadow_lg()
                        .cursor_grabbing();
                    list = list.child(deferred(anchored().position(point(px(8.), drag.y - drag.grab)).child(ghost)).with_priority(1));
                }

                div().id("sidebar-scroll").flex_1().min_h_0().overflow_y_scroll().child(list.pb(px(8.))).into_any_element()
            }
        }
    }

    /// A pressed label that moves `DRAG_THRESHOLD` lifts for reordering.
    pub fn press_label_move(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some((id, start)) = self.label_press.clone() else { return };
        if self.label_drag.is_none() && f32::from((y - start).abs()) >= DRAG_THRESHOLD {
            self.start_label_drag(&id, cx);
        }
    }

    fn start_label_drag(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((pressed, y)) = self.label_press.clone() else { return };
        if pressed != id || self.label_drag.is_some() {
            return;
        }
        let Some(project) = self.project.clone() else { return };
        let order: Vec<String> = self.data.labels(&project).iter().map(|l| l.id.clone()).collect();
        let index = order.iter().position(|x| x == id).unwrap_or(0);
        let grab = y - self.label_top.get() - px(index as f32 * LABEL_SLOT);
        self.label_drag = Some(LabelDrag { id: id.to_string(), order, y, grab });
        cx.notify();
    }

    /// The pointer moved (anywhere in the window): the lifted label follows it and takes the slot
    /// under its middle; the rows it passes slide over.
    pub fn drag_label_to(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let top = self.label_top.get();
        let Some(drag) = &mut self.label_drag else { return };
        drag.y = y;
        let middle = y - drag.grab + px(15.) - top;
        let slots = drag.order.len();
        let target = ((f32::from(middle) / LABEL_SLOT).floor().max(0.) as usize).min(slots - 1);
        let from = drag.order.iter().position(|x| *x == drag.id).unwrap_or(0);
        if target != from {
            let before = drag.order.clone();
            let moved = drag.order.remove(from);
            drag.order.insert(target, moved);
            let mut shifted = std::collections::HashMap::new();
            for (new, id) in drag.order.iter().enumerate() {
                let old = before.iter().position(|x| x == id).unwrap_or(new);
                if old != new && *id != drag.id {
                    shifted.insert(id.clone(), (old as f32 - new as f32) * LABEL_SLOT);
                }
            }
            self.label_shift = (shifted, self.label_shift.1 + 1);
        }
        cx.notify();
    }

    /// Letting go: a lifted label takes its new place, and the click that ends the press is eaten.
    pub fn end_label_drag(&mut self, cx: &mut Context<Self>) {
        self.label_press = None;
        let Some(drag) = self.label_drag.take() else { return };
        self.label_click_eaten = true;
        self.label_shift.0.clear();
        let index = drag.order.iter().position(|x| *x == drag.id).unwrap_or(0) as u32;
        self.exec(cx, |s| s.move_label(drag.id, index));
    }

    fn section_open(&self, key: &str) -> bool {
        !self.settings.collapsed.iter().any(|k| k == key)
    }

    /// A folding section title ("Pinned ⌄").
    fn section_title(&self, key: &'static str, title: &'static str, palette: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.section_open(key);
        h_flex()
            .id(eid("section", key))
            .mt(px(10.))
            .mb(px(2.))
            .px(px(10.))
            .gap(px(4.))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(palette.muted)
            .child(title)
            .child(icon(if open { Lucide::ChevronDown } else { Lucide::ChevronRight }, 12., palette.muted))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.section_open(key) {
                    this.settings.collapsed.push(key.to_string());
                } else {
                    this.settings.collapsed.retain(|k| k != key);
                }
                cx.notify();
            }))
    }
}

/// The one project menu (sidebar header, bottom bar dots, page header).
pub fn project_menu(menu: PopupMenu, view: &View, project_id: &str) -> PopupMenu {
    let pid = project_id.to_string();
    let p1 = pid.clone();
    let p2 = pid.clone();
    let p3 = pid.clone();
    let p4 = pid.clone();
    let p5 = pid.clone();
    let p6 = pid.clone();
    let p7 = pid.clone();
    menu.item(item("Open", view, move |this, window, cx| this.run(Command::OpenProject(p1.clone()), window, cx)))
        .item(item("Project settings…", view, move |this, window, cx| {
            if let Some(p) = this.data.project(&p2).cloned() {
                dialogs::open_project(this, Some(p), window, cx);
            }
        }))
        .item(item("Edit theme…", view, {
            let id = pid.clone();
            move |this, window, cx| {
                this.open_project(&id, window, cx);
                this.toggle_theme_editor(Some(id.clone()), cx);
            }
        }))
        .item(item("New work item…", view, move |this, window, cx| {
            this.open_project(&p3, window, cx);
            this.new_task_dialog(None, window, cx);
        }))
        .separator()
        .item(item("Move left", view, move |this, _, cx| {
            let i = this.data.projects.iter().position(|x| x.id == p4).unwrap_or(0);
            if i > 0 {
                let id = p4.clone();
                this.exec(cx, |s| s.move_project(id, (i - 1) as u32));
            }
        }))
        .item(item("Move right", view, move |this, _, cx| {
            let i = this.data.projects.iter().position(|x| x.id == p5).unwrap_or(0);
            if i + 1 < this.data.projects.len() {
                let id = p5.clone();
                this.exec(cx, |s| s.move_project(id, (i + 1) as u32));
            }
        }))
        .item(item("Export project…", view, move |this, _, cx| this.export(Some(p6.clone()), cx)))
        .separator()
        .item(item("Archive project", view, move |this, _, cx| {
            let id = p7.clone();
            this.exec(cx, |s| s.set_project_archived(id, true));
        }))
        .item(
            PopupMenuItem::new("Delete project…").danger().on_click(crate::ui::call(view, move |this, window, cx| {
                if let Some(p) = this.data.project(&pid).cloned() {
                    dialogs::open_delete_project(this, p.id, p.name, window, cx);
                }
            })),
        )
}
