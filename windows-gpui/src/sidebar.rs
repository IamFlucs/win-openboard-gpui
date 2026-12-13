//! The sidebar: one project at a time (its pages, pins, modules and labels), and the projects in a
//! capsule along the bottom.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
#[allow(unused_imports)]
use gpui_kit::component::{Disableable as _, Selectable as _};
use openboard_core::PinKind;

use std::time::Duration;

use crate::menus::Entry;
use crate::app::{Command, Filters, LabelDrag, OpenBoard};
use crate::dialogs;
use crate::settings::Page;
use crate::theme::{self, Palette, icon, ui_icon};
use crate::ui::{eid, nav_row, window_controls};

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
        let current_body = if self.new_project.is_some() {
            self.render_new_project(&palette, cx)
        } else {
            self.sidebar_body(self.current_project(), &palette, window, cx)
        };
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
            // A right-click on the menus, a label or an empty spot: the project's menu. Pinned
            // items and modules keep their own (Pin/Unpin) and stop it reaching here.
            .when_some(self.project.clone().filter(|_| self.new_project.is_none()), |d, pid| {
                d.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_context_glass(format!("project-menu:{pid}"), e.position, cx)),
                )
            })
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
                    .on_mouse_down(MouseButton::Right, {
                        let key = format!("project-menu:{}", p.id);
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| this.open_context_glass(key.clone(), e.position, cx))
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
        // A project's right-click menu, when one is open.
        let project_context = match self.glass_menu.clone().filter(|k| k.starts_with("project-menu:")) {
            Some(key) => {
                let entries = project_entries(&key["project-menu:".len()..]);
                self.context_glass(&key, entries, &palette, cx)
            }
            None => None,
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
            .id("sidebar")
            .size_full()
            .pt(px(4.))
            .pb(px(8.))
            .pl(px(8.))
            .pr(px(2.))
            // Shift+wheel, or a sideways swipe on a touchpad, goes to the next or previous project.
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                if !this.settings.scroll_projects {
                    return;
                }
                let delta = e.delta.pixel_delta(px(20.));
                let (x, y) = (f32::from(delta.x), f32::from(delta.y));
                let step = if e.modifiers.shift { if x.abs() > y.abs() { x } else { y } } else if x.abs() > y.abs() * 1.5 { x } else { return };
                cx.stop_propagation();
                this.project_swipe += step;
                let ready = this.project_swiped.is_none_or(|at| at.elapsed().as_millis() > 350);
                if this.project_swipe.abs() >= 60. && ready {
                    let step = if this.project_swipe < 0. { 1 } else { -1 };
                    this.project_swipe = 0.;
                    this.project_swiped = Some(std::time::Instant::now());
                    this.step_project(step, window, cx);
                }
            }))
            .child(top)
            .child(body)
            .child(bottom)
            .children(project_context)
    }

    /// The sidebar's menus for one project: its pages, pins, modules and labels.
    fn sidebar_body(&mut self, project: Option<openboard_core::Project>, palette: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = palette.clone();
        let data = self.data.clone();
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
                    .child(page_row("nav-modules", Lucide::Package, "Modules", Page::Modules, page == Page::Modules, None))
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
                                        .on_click(cx.listener(move |this, _, window, cx| this.open_task(&id, window, cx)));
                                    let row = self.pin_glass(row, PinKind::Task, &pin.item_id, &pid, true, &palette, cx);
                                    list = list.child(row);
                                }
                                PinKind::Module => {
                                    let Some(m) = data.module(&project.id, &pin.item_id) else { continue };
                                    let selected = page == Page::Items && module_filter.as_deref() == Some(m.id.as_str());
                                    let (mid, p2) = (m.id.clone(), pid.clone());
                                    let row = nav_row(eid("pinm", &m.id), &palette, icon(Lucide::Package, 15., muted), m.name.clone(), selected, None)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.run(Command::OpenModule(p2.clone(), mid.clone()), window, cx)
                                        }));
                                    let row = self.pin_glass(row, PinKind::Module, &pin.item_id, &pid, true, &palette, cx);
                                    list = list.child(row);
                                }
                                PinKind::Cycle => {}
                            }
                        }
                    }
                }

                // Modules, reordered by dragging like the labels below.
                let mut modules = data.modules(&project.id).clone();
                let module_drag = self.label_drag.as_ref().filter(|d| d.modules);
                if let Some(drag) = module_drag {
                    modules.sort_by_key(|m| drag.order.iter().position(|id| *id == m.id).unwrap_or(usize::MAX));
                }
                let lifted_module = module_drag.map(|d| d.id.clone());
                if !modules.is_empty() && self.settings.sidebar_sections {
                    let open = self.section_open("modules");
                    list = list.child(self.section_title("modules", "Modules", &palette, cx));
                    if open {
                        let top = self.module_top.clone();
                        let mut rows = v_flex().child(div().h(px(0.))).on_children_prepainted(move |bounds, _, _| {
                            if let Some(first) = bounds.first() {
                                top.set(first.top());
                            }
                        });
                        for m in &modules {
                            let selected = page == Page::Items && module_filter.as_deref() == Some(m.id.as_str());
                            let pinned = pins.iter().any(|p| p.item_id == m.id);
                            let lifted = lifted_module.as_deref() == Some(m.id.as_str());
                            let (mid, p2, pressed) = (m.id.clone(), pid.clone(), m.id.clone());
                            let row = nav_row(eid("mod", &m.id), &palette, icon(Lucide::Package, 15., muted), m.name.clone(), selected, None)
                                .mb(px(LABEL_SLOT - 30.))
                                .when(lifted, |d| d.opacity(0.))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, e: &MouseDownEvent, _, _| {
                                        this.label_click_eaten = false;
                                        this.label_press = Some((pressed.clone(), e.position.y, true));
                                    }),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if this.label_drag.is_some() || std::mem::take(&mut this.label_click_eaten) {
                                        return;
                                    }
                                    this.run(Command::OpenModule(p2.clone(), mid.clone()), window, cx)
                                }));
                            let row = self.pin_glass(row, PinKind::Module, &m.id, &pid, pinned, &palette, cx);
                            let shift = self.label_shift.0.get(&m.id).copied();
                            rows = match shift {
                                Some(from) => rows.child(row.relative().with_animation(
                                    ElementId::NamedInteger(format!("module-shift-{}", m.id).into(), self.label_shift.1 as u64),
                                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_cubic),
                                    move |row, t| row.top(px(from * (1. - t))),
                                )),
                                None => rows.child(row),
                            };
                        }
                        list = list.child(rows);
                    }
                }

                // Labels.
                // Labels. Pressing one and moving lifts it: a copy follows the pointer while the others slide out
                // of its way, and letting go saves the order (`end_label_drag`).
                let mut labels = data.labels(&project.id).clone();
                let label_drag = self.label_drag.as_ref().filter(|d| !d.modules);
                let dragging = label_drag.map(|d| d.id.clone());
                if let Some(drag) = label_drag {
                    labels.sort_by_key(|l| drag.order.iter().position(|id| *id == l.id).unwrap_or(usize::MAX));
                }
                if !labels.is_empty() && self.settings.sidebar_sections {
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
                                        this.label_press = Some((pressed.clone(), e.position.y, false));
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

                // The lifted row's copy under the pointer.
                if let Some(drag) = &self.label_drag
                    && drag.modules
                    && let Some(m) = modules.iter().find(|m| m.id == drag.id)
                {
                    let ghost = nav_row(eid("mod-ghost", &m.id), &palette, icon(Lucide::Package, 15., muted), m.name.clone(), true, None)
                        .w(px(self.settings.sidebar_width - 10.))
                        .shadow_lg()
                        .cursor_grabbing();
                    list = list.child(deferred(anchored().position(point(px(8.), drag.y - drag.grab)).child(ghost)).with_priority(1));
                }
                if let Some(drag) = &self.label_drag
                    && !drag.modules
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

    /// A right-click on a sidebar row opens a glass menu to pin or unpin it.
    fn pin_glass(&mut self, row: Stateful<Div>, kind: PinKind, item_id: &str, pid: &str, pinned: bool, palette: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let key = format!("pin-menu:{}:{item_id}", if pinned { "on" } else { "off" });
        let (item, project) = (item_id.to_string(), pid.to_string());
        let label = if pinned { "Unpin" } else { "Pin to sidebar" };
        let glyph = if pinned { Lucide::PinOff } else { Lucide::Pin };
        let muted = palette.muted;
        let entries = vec![Entry::new(label, false, move |this, cx| this.toggle_pin(kind, &item, &project, cx)).lead(move || icon(glyph, 14., muted).into_any_element())];
        let open_key = key.clone();
        let menu = self.context_glass(&key, entries, palette, cx);
        row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.open_context_glass(open_key.clone(), e.position, cx)
            }),
        )
            .children(menu)
    }

    /// A pressed label or module that moves `DRAG_THRESHOLD` lifts for reordering.
    pub fn press_label_move(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some((id, start, _)) = self.label_press.clone() else { return };
        if self.label_drag.is_none() && f32::from((y - start).abs()) >= DRAG_THRESHOLD {
            self.start_label_drag(&id, cx);
        }
    }

    fn start_label_drag(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some((pressed, y, modules)) = self.label_press.clone() else { return };
        if pressed != id || self.label_drag.is_some() {
            return;
        }
        let Some(project) = self.project.clone() else { return };
        let order: Vec<String> = if modules {
            self.data.modules(&project).iter().map(|m| m.id.clone()).collect()
        } else {
            self.data.labels(&project).iter().map(|l| l.id.clone()).collect()
        };
        let index = order.iter().position(|x| x == id).unwrap_or(0);
        let top = if modules { self.module_top.get() } else { self.label_top.get() };
        let grab = y - top - px(index as f32 * LABEL_SLOT);
        self.label_drag = Some(LabelDrag { id: id.to_string(), modules, order, y, grab });
        cx.notify();
    }

    /// The pointer moved (anywhere in the window): the lifted label follows it and takes the slot
    /// under its middle; the rows it passes slide over.
    pub fn drag_label_to(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some(drag) = &mut self.label_drag else { return };
        let top = if drag.modules { self.module_top.get() } else { self.label_top.get() };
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
        if drag.modules {
            self.exec(cx, |s| s.move_module(drag.id, index));
        } else {
            self.exec(cx, |s| s.move_label(drag.id, index));
        }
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

/// A project's menu: the page header's ⋯ and the sidebar's right-click.
pub fn project_entries(project_id: &str) -> Vec<Entry> {
    let pid = project_id.to_string();
    let id = move || pid.clone();
    let (p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11) = (id(), id(), id(), id(), id(), id(), id(), id(), id(), id(), id());
    vec![
        Entry::act("Change Icon…", move |this, window, cx| this.change_project_icon(&p1, window, cx)).glyph(Lucide::FaceSlightlySmiling).hint("Ctrl+Alt+I"),
        Entry::act("Rename", move |this, window, cx| this.rename_project(&p2, window, cx)).glyph(Lucide::TextCursorInput).hint("Ctrl+Alt+R"),
        Entry::act("Edit Theme…", move |this, window, cx| {
            this.open_project(&p3, window, cx);
            this.toggle_theme_editor(Some(p3.clone()), cx);
        })
        .glyph(Lucide::Palette)
        .hint("Ctrl+Shift+T"),
        Entry::act("Project Settings…", move |this, window, cx| {
            if let Some(p) = this.data.project(&p4).cloned() {
                dialogs::open_project(this, Some(p), window, cx);
            }
        })
        .glyph(Lucide::Settings)
        .hint("Ctrl+Alt+,"),
        Entry::Separator,
        Entry::act("New Module…", move |this, window, cx| {
            this.open_project(&p5, window, cx);
            this.new_module(window, cx);
        })
        .glyph(Lucide::Package)
        .hint("Ctrl+Alt+M"),
        Entry::Separator,
        Entry::new("Export Project…", false, move |this, cx| this.export(Some(p6.clone()), cx)).glyph(Lucide::Upload).hint("Ctrl+Alt+E"),
        Entry::act("Archived Work Items…", move |this, window, cx| {
            this.open_project(&p7, window, cx);
            this.page = Page::Archived;
            cx.notify();
        })
        .glyph(Lucide::Inbox),
        Entry::new("Move Left", false, move |this, cx| {
            let i = this.data.projects.iter().position(|x| x.id == p8).unwrap_or(0);
            if i > 0 {
                let id = p8.clone();
                this.exec(cx, |s| s.move_project(id, (i - 1) as u32));
            }
        })
        .glyph(Lucide::ChevronLeft),
        Entry::new("Move Right", false, move |this, cx| {
            let i = this.data.projects.iter().position(|x| x.id == p9).unwrap_or(0);
            if i + 1 < this.data.projects.len() {
                let id = p9.clone();
                this.exec(cx, |s| s.move_project(id, (i + 1) as u32));
            }
        })
        .glyph(Lucide::ChevronRight),
        Entry::Separator,
        Entry::new("Archive Project", false, move |this, cx| {
            let id = p10.clone();
            this.exec(cx, |s| s.set_project_archived(id, true));
        })
        .glyph(Lucide::Archive)
        .hint("Ctrl+Alt+A"),
        Entry::act("Delete Project…", move |this, window, cx| {
            if let Some(p) = this.data.project(&p11).cloned() {
                dialogs::open_delete_project(this, p.id, p.name, window, cx);
            }
        })
        .glyph(Lucide::Trash)
        .danger(),
    ]
}
