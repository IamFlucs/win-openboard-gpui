//! The project theme editor, a popover beside the sidebar like the Mac app's (`ThemeEditor.swift`).
//! Every change shows on the window at once; closing it (click outside, Esc, Ctrl+Shift+T) saves.
//!
//! - Top: Auto, Light or Dark sidebar.
//! - Field: up to three color handles. The angle around the center picks the hue, the distance from
//!   it the saturation. The big handle turns the whole set; the small ones move alone. Plus adds a
//!   matching color, minus removes the selected one.
//! - Swatches: vivid, pastel and neutral pages. A swatch recolors every handle and keeps their
//!   spacing; the dashed ring turns the tint off.
//! - Wave slider: how solid the theme is (transparency). Dial: grain.

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use openboard_core::{Project, ThemeMode};

use crate::app::OpenBoard;
use crate::theme::{self, icon};

const WIDTH: f32 = 340.;
const PAD: f32 = 14.;
/// The color field's size: the popover's inner width by a fixed height.
const FIELD: (f32, f32) = (WIDTH - 2. * PAD, 230.);
const DIAL: f32 = 76.;
const WAVE: f32 = WIDTH - 2. * PAD - DIAL - 18.;
const THUMB: (f32, f32) = (22., 50.);
const SWEEP: f32 = 150.;

const PRESETS: [&[&str]; 3] = [
    &["#E5484D", "#F76B15", "#FFC53D", "#46A758", "#12A594", "#0090FF", "#3E63DD", "#8E4EC6", "#D6409F"],
    &["#F4C2C2", "#F8D5B5", "#F6E7A8", "#C8E6C0", "#B8E3DC", "#BBD8F2", "#C9C8F2", "#DCC6EE", "#F1C4DD"],
    &["#FFFFFF", "#E4E4E4", "#C4C4C4", "#9C9C9C", "#747474", "#4E4E4E", "#2C2C2C", "#000000"],
];
const NEUTRAL_PAGE: usize = 2;

/// A color as hue, saturation and brightness, each 0 to 1 (HSV, as on the Mac).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hsb {
    pub h: f32,
    pub s: f32,
    pub b: f32,
}

impl Hsb {
    pub fn from_hsla(c: Hsla) -> Self {
        let c = c.to_rgb();
        let max = c.r.max(c.g).max(c.b);
        let min = c.r.min(c.g).min(c.b);
        let d = max - min;
        let h = if d <= 0. {
            0.
        } else if max == c.r {
            ((c.g - c.b) / d).rem_euclid(6.) / 6.
        } else if max == c.g {
            ((c.b - c.r) / d + 2.) / 6.
        } else {
            ((c.r - c.g) / d + 4.) / 6.
        };
        Hsb { h, s: if max <= 0. { 0. } else { d / max }, b: max }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        theme::hex(hex).map(Self::from_hsla)
    }

    pub fn to_hsla(self) -> Hsla {
        let l = self.b * (1. - self.s / 2.);
        let s = if l <= 0. || l >= 1. { 0. } else { (self.b - l) / l.min(1. - l) };
        hsla(self.h.rem_euclid(1.), s.clamp(0., 1.), l.clamp(0., 1.), 1.)
    }

    pub fn hex(self) -> String {
        theme::to_hex(self.to_hsla())
    }
}

/// What the pointer holds in the editor.
#[derive(Clone, Copy, PartialEq)]
pub enum Grip {
    Handle(usize),
    Wave,
    Dial,
}

pub struct ThemeEditor {
    pub draft: Project,
    original: Project,
    handles: Vec<Hsb>,
    selected: usize,
    page: usize,
    pub grip: Option<Grip>,
    field: Rc<Cell<Bounds<Pixels>>>,
    wave: Rc<Cell<Bounds<Pixels>>>,
    dial: Rc<Cell<Bounds<Pixels>>>,
}

impl ThemeEditor {
    pub fn new(project: Project) -> Self {
        let handles: Vec<Hsb> = theme::theme_colors(Some(&project)).into_iter().take(3).map(Hsb::from_hsla).collect();
        ThemeEditor {
            draft: project.clone(),
            original: project,
            handles,
            selected: 0,
            page: 0,
            grip: None,
            field: Rc::default(),
            wave: Rc::default(),
            dial: Rc::default(),
        }
    }

    fn publish(&mut self) {
        self.draft.theme_colors = self.handles.iter().map(|h| h.hex()).collect();
    }

    fn radius() -> f32 {
        FIELD.0.min(FIELD.1) / 2. - 18.
    }

    /// Where a handle sits in the field, from its top-left corner.
    fn spot(h: Hsb) -> (f32, f32) {
        let (cx, cy) = (FIELD.0 / 2., FIELD.1 / 2.);
        let a = h.h * 2. * PI;
        let d = h.s * Self::radius();
        (cx + a.cos() * d, cy - a.sin() * d)
    }

    /// Hue and saturation under a point of the field (from its top-left corner).
    fn hue_sat(x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - FIELD.0 / 2., FIELD.1 / 2. - y);
        let hue = (dy.atan2(dx) / (2. * PI)).rem_euclid(1.);
        (hue, (dx.hypot(dy) / Self::radius()).min(1.))
    }

    fn move_handle(&mut self, index: usize, x: f32, y: f32) {
        let (hue, sat) = Self::hue_sat(x, y);
        if index == 0 {
            // The big handle turns the whole set, so the colors stay in harmony.
            let old = self.handles[0];
            let (turn, reach) = (hue - old.h, sat - old.s);
            for (i, h) in self.handles.iter_mut().enumerate() {
                if i == 0 {
                    *h = Hsb { h: hue, s: sat, b: h.b };
                } else {
                    *h = Hsb { h: (h.h + turn).rem_euclid(1.), s: (h.s + reach).clamp(0., 1.), b: h.b };
                }
            }
        } else if let Some(h) = self.handles.get_mut(index) {
            h.h = hue;
            h.s = sat;
        }
        self.publish();
    }

    /// Moves the first handle to `swatch` and the others with it. A neutral swatch grays them all.
    fn recolor(&mut self, swatch: Hsb) {
        let Some(first) = self.handles.first().copied() else { return };
        if self.draft.theme_intensity == 0 {
            self.draft.theme_intensity = 50;
        }
        for h in self.handles.iter_mut() {
            *h = if swatch.s < 0.05 {
                Hsb { h: h.h, s: 0., b: swatch.b }
            } else {
                Hsb {
                    h: (swatch.h + h.h - first.h).rem_euclid(1.),
                    s: (swatch.s + h.s - first.s).clamp(0.15, 1.),
                    b: swatch.b,
                }
            };
        }
        self.handles[0] = swatch;
        self.publish();
    }

    fn add(&mut self) {
        let Some(last) = self.handles.last().copied() else { return };
        if self.handles.len() < 3 {
            self.handles.push(Hsb { h: (last.h + 0.18).rem_euclid(1.), s: last.s.max(0.35), b: last.b });
            self.selected = self.handles.len() - 1;
            self.publish();
        }
    }

    fn remove(&mut self) {
        if self.handles.len() > 1 {
            let i = if self.selected < self.handles.len() { self.selected } else { self.handles.len() - 1 };
            self.handles.remove(i);
            self.selected = self.selected.min(self.handles.len() - 1);
            self.publish();
        }
    }

    fn drag_to(&mut self, grip: Grip, pos: Point<Pixels>) {
        match grip {
            Grip::Handle(i) => {
                let b = self.field.get();
                self.move_handle(i, f32::from(pos.x - b.origin.x), f32::from(pos.y - b.origin.y));
            }
            Grip::Wave => {
                let b = self.wave.get();
                let x = f32::from(pos.x - b.origin.x) - THUMB.0 / 2.;
                self.draft.theme_intensity = ((x / (WAVE - THUMB.0)).clamp(0., 1.) * 100.).round() as i64;
            }
            Grip::Dial => {
                let b = self.dial.get();
                let c = b.center();
                let (dx, dy) = (f32::from(pos.x - c.x), f32::from(c.y - pos.y));
                let degrees = dx.atan2(dy).to_degrees().clamp(-SWEEP, SWEEP);
                self.draft.theme_grain = (((degrees / SWEEP) + 1.) / 2. * 100.).round() as i64;
            }
        }
    }
}

impl OpenBoard {
    /// Ctrl+Shift+T and the project menu: opens the editor on the shown project, or closes it.
    pub fn toggle_theme_editor(&mut self, project_id: Option<String>, cx: &mut Context<Self>) {
        if self.theme_editor.is_some() {
            return self.close_theme_editor(cx);
        }
        let Some(id) = project_id.or_else(|| self.project.clone()) else { return };
        if let Some(p) = self.data.project(&id).cloned() {
            self.theme_editor = Some(ThemeEditor::new(p));
            cx.notify();
        }
    }

    /// Closes the editor and saves the theme if it changed.
    pub fn close_theme_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.theme_editor.take() else { return };
        // A project still being made keeps its theme in the draft until Create.
        if editor.draft.id == crate::new_project::DRAFT_ID {
            if let Some(np) = self.new_project.as_mut() {
                np.draft = Project { name: np.draft.name.clone(), icon: np.draft.icon.clone(), ..editor.draft };
            }
            cx.notify();
            return;
        }
        if editor.draft != editor.original {
            self.exec(cx, |s| s.update_project(editor.draft));
        }
        cx.notify();
    }

    /// The project as the window should show it: the editor's draft while it edits that project.
    pub fn theme_preview(&self, project: Option<Project>) -> Option<Project> {
        match (&self.theme_editor, project) {
            (Some(e), Some(p)) if e.draft.id == p.id => Some(e.draft.clone()),
            // A project being made: the window wears its theme.
            (Some(e), Some(p)) if e.draft.id == crate::new_project::DRAFT_ID => Some(crate::new_project::themed(p, &e.draft)),
            (_, Some(p)) if self.new_project.is_some() => self.new_project.as_ref().map(|n| crate::new_project::themed(p, &n.draft)),
            (_, p) => p,
        }
    }

    pub fn theme_drag(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(editor) = self.theme_editor.as_mut()
            && let Some(grip) = editor.grip
        {
            editor.drag_to(grip, pos);
            cx.notify();
        }
    }

    pub fn theme_release(&mut self) {
        if let Some(editor) = self.theme_editor.as_mut() {
            editor.grip = None;
        }
    }

    fn theme_press(&mut self, grip: Grip, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(editor) = self.theme_editor.as_mut() else { return };
        let grip = match grip {
            Grip::Handle(_) => {
                // The handle under the pointer, else the selected one jumps there.
                let b = editor.field.get();
                let (x, y) = (f32::from(pos.x - b.origin.x), f32::from(pos.y - b.origin.y));
                let near = editor
                    .handles
                    .iter()
                    .enumerate()
                    .map(|(i, h)| {
                        let (hx, hy) = ThemeEditor::spot(*h);
                        (i, (hx - x).hypot(hy - y))
                    })
                    .filter(|(_, d)| *d < 28.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
                let i = near.unwrap_or(editor.selected);
                editor.selected = i;
                Grip::Handle(i)
            }
            other => other,
        };
        editor.grip = Some(grip);
        editor.drag_to(grip, pos);
        cx.notify();
    }

    fn with_editor(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut ThemeEditor)) {
        if let Some(editor) = self.theme_editor.as_mut() {
            f(editor);
            cx.notify();
        }
    }

    /// The popover, beside the sidebar.
    pub fn render_theme_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.theme_editor.as_ref()?;
        // The editor turns light or dark with the mode it sets, like the Mac's.
        let palette = theme::Palette::of(cx);
        let dark = palette.dark;
        let draft = editor.draft.clone();
        let handles = editor.handles.clone();
        let selected = editor.selected;
        let page = editor.page;
        let (field_cell, wave_cell, dial_cell) = (editor.field.clone(), editor.wave.clone(), editor.dial.clone());
        let soft = if dark { hsla(0., 0., 1., 0.06) } else { hsla(0., 0., 0., 0.04) };

        // ----- Mode -----
        let mode_button = |id: &'static str, glyph: Lucide, mode: ThemeMode, cx: &mut Context<Self>| {
            let on = draft.theme_mode == mode;
            div()
                .id(id)
                .size(px(34.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .border_2()
                .border_color(if on { palette.accent } else { transparent_black() })
                .cursor_pointer()
                .child(icon(glyph, 15., if on { palette.text } else { palette.muted }))
                .on_click(cx.listener(move |this, _, _, cx| this.with_editor(cx, |e| e.draft.theme_mode = mode)))
        };
        let modes = h_flex()
            .justify_center()
            .gap(px(14.))
            .pt(px(12.))
            .child(mode_button("te-auto", Lucide::Sparkles, ThemeMode::Auto, cx))
            .child(mode_button("te-light", Lucide::Sun, ThemeMode::Light, cx))
            .child(mode_button("te-dark", Lucide::MoonStar, ThemeMode::Dark, cx));

        // ----- Field -----
        let dots = canvas(
            move |bounds, _, _| {
                field_cell.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                let step = 11.;
                let mut y = step / 2.;
                while y < FIELD.1 {
                    let mut x = step / 2.;
                    while x < FIELD.0 {
                        let (h, s) = ThemeEditor::hue_sat(x, y);
                        let mut c = Hsb { h, s, b: 0.9 }.to_hsla();
                        c.a = 0.55;
                        let at = point(bounds.origin.x + px(x - 1.), bounds.origin.y + px(y - 1.));
                        window.paint_quad(fill(Bounds::new(at, size(px(2.), px(2.))), c).corner_radii(px(1.)));
                        x += step;
                    }
                    y += step;
                }
            },
        )
        .absolute()
        .size_full();
        let knobs = handles.iter().enumerate().map(|(i, h)| {
            let d = if i == 0 { 42. } else { 30. };
            let (x, y) = ThemeEditor::spot(*h);
            div()
                .absolute()
                .left(px(x - d / 2.))
                .top(px(y - d / 2.))
                .size(px(d))
                .rounded_full()
                .bg(h.to_hsla())
                .border(px(if i == selected { 5. } else { 3. }))
                .border_color(white())
                .when(i == selected, |d| d.shadow_md())
                .when(i != selected, |d| d.shadow_sm())
        });
        let field = div()
            .id("te-field")
            .relative()
            .w(px(FIELD.0))
            .h(px(FIELD.1))
            .cursor_pointer()
            .child(dots)
            .children(knobs)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.theme_press(Grip::Handle(0), e.position, cx)));
        let count = handles.len();
        let small = |id: &'static str, glyph: Lucide, enabled: bool| {
            div()
                .id(id)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .when(enabled, |d| d.cursor_pointer().hover(|d| d.bg(soft)))
                .opacity(if enabled { 1. } else { 0.35 })
                .child(icon(glyph, 14., palette.muted))
        };
        let plus_minus = h_flex()
            .justify_center()
            .gap(px(36.))
            .pb(px(10.))
            .child(small("te-minus", Lucide::Minus, count > 1).on_click(cx.listener(|this, _, _, cx| this.with_editor(cx, |e| e.remove()))))
            .child(small("te-plus", Lucide::Plus, count < 3).on_click(cx.listener(|this, _, _, cx| this.with_editor(cx, |e| e.add()))));

        let top = v_flex().rounded(px(14.)).bg(soft).child(modes).child(field).child(plus_minus);

        // ----- Swatches -----
        let no_color = draft.theme_intensity == 0;
        let current = if no_color { None } else { handles.first().map(|h| h.hex()) };
        let ring = |selected: bool| {
            // Offsets count from inside the swatch's 1 px border: -4 centers the ring on the swatch.
            div().absolute().top(px(-4.)).left(px(-4.)).size(px(30.)).rounded_full().when(selected, |d| {
                d.border_2().border_color(palette.text.opacity(0.8))
            })
        };
        let swatches = PRESETS[page].iter().map(|hex| {
            let swatch = Hsb::from_hex(hex).unwrap_or(Hsb { h: 0., s: 0., b: 0.5 });
            let on = current.as_deref() == Some(swatch.hex().as_str());
            div()
                .id(SharedString::from(format!("te-swatch-{hex}")))
                .relative()
                .size(px(24.))
                .rounded_full()
                .bg(swatch.to_hsla())
                .border_1()
                .border_color(palette.text.opacity(0.15))
                .cursor_pointer()
                .child(ring(on))
                .on_click(cx.listener(move |this, _, _, cx| this.with_editor(cx, |e| e.recolor(swatch))))
        }).collect::<Vec<_>>();
        let chevron = |id: &'static str, glyph: Lucide, enabled: bool, step: i32, cx: &mut Context<Self>| {
            div()
                .id(id)
                .w(px(16.))
                .h(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .opacity(if enabled { 1. } else { 0.3 })
                .when(enabled, |d| d.cursor_pointer())
                .child(icon(glyph, 14., palette.muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.with_editor(cx, |e| e.page = (e.page as i32 + step).clamp(0, PRESETS.len() as i32 - 1) as usize)
                }))
        };
        let row = h_flex()
            .justify_center()
            .gap(px(6.))
            .child(chevron("te-prev", Lucide::ChevronLeft, page > 0, -1, cx))
            .when(page == NEUTRAL_PAGE, |d| {
                d.child(
                    div()
                        .id("te-none")
                        .relative()
                        .size(px(24.))
                        .rounded_full()
                        .border_2()
                        .border_dashed()
                        .border_color(palette.muted)
                        .cursor_pointer()
                        .child(ring(no_color))
                        .on_click(cx.listener(|this, _, _, cx| this.with_editor(cx, |e| e.draft.theme_intensity = 0))),
                )
            })
            .children(swatches)
            .child(chevron("te-next", Lucide::ChevronRight, page + 1 < PRESETS.len(), 1, cx));
        let pages = h_flex().justify_center().gap(px(5.)).children((0..PRESETS.len()).map(|i| {
            div().size(px(5.)).rounded_full().bg(if i == page { palette.text.opacity(0.6) } else { palette.muted.opacity(0.3) })
        }));

        // ----- Wave slider (transparency) -----
        let value = (draft.theme_intensity.clamp(0, 100) as f32) / 100.;
        let thumb_x = (WAVE - THUMB.0) * value + THUMB.0 / 2.;
        let (bright, faint) = (palette.text.opacity(0.65), palette.muted.opacity(0.35));
        let wave_art = canvas(
            move |bounds, _, _| {
                wave_cell.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                let mid = f32::from(bounds.size.height) / 2.;
                let amplitude = 11. * value;
                let (start, end) = (12., WAVE - 12.);
                let mut stroke = |from: f32, to: f32, color: Hsla| {
                    if to - from < 1. {
                        return;
                    }
                    let mut path = PathBuilder::stroke(px(3.5));
                    let at = |x: f32| {
                        point(bounds.origin.x + px(x), bounds.origin.y + px(mid + ((x - start) / 26. * 2. * PI).sin() * amplitude))
                    };
                    path.move_to(at(from));
                    let mut x = from;
                    while x < to {
                        x = (x + 1.).min(to);
                        path.line_to(at(x));
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                };
                stroke(start, thumb_x.clamp(start, end), bright);
                stroke(thumb_x.clamp(start, end), end, faint);
            },
        )
        .absolute()
        .size_full();
        let wave = div()
            .id("te-wave")
            .relative()
            .w(px(WAVE))
            .h(px(56.))
            .cursor_pointer()
            .child(div().absolute().left_0().top(px(13.)).w_full().h(px(30.)).rounded_full().bg(soft))
            .child(wave_art)
            .child(
                div()
                    .absolute()
                    .left(px(thumb_x - THUMB.0 / 2.))
                    .top(px((56. - THUMB.1) / 2.))
                    .w(px(THUMB.0))
                    .h(px(THUMB.1))
                    .rounded_full()
                    .bg(white())
                    .shadow_md(),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.theme_press(Grip::Wave, e.position, cx)));

        // ----- Grain dial -----
        let grain = (draft.theme_grain.clamp(0, 100) as f32) / 100.;
        let angle = (grain * 2. - 1.) * SWEEP;
        let r = DIAL / 2. - 3.;
        let dial_dots = (0..24).map(|i| {
            let a = i as f32 / 24. * 360. - 180.;
            let lit = a >= -SWEEP && a <= angle;
            let (x, y) = (DIAL / 2. + a.to_radians().sin() * r, DIAL / 2. - a.to_radians().cos() * r);
            div()
                .absolute()
                .left(px(x - 2.))
                .top(px(y - 2.))
                .size(px(4.))
                .rounded_full()
                .bg(if lit { palette.text.opacity(0.7) } else { palette.muted.opacity(0.3) })
        });
        let needle = canvas(
            move |bounds, _, _| {
                dial_cell.set(bounds);
                bounds
            },
            move |_, bounds, window, _| {
                let c = bounds.center();
                let a = angle.to_radians();
                let at = |d: f32| point(c.x + px(a.sin() * d), c.y - px(a.cos() * d));
                let (inner, outer) = (DIAL / 2. - 19., DIAL / 2. - 8.);
                let shadow = hsla(0., 0., 0., 0.25);
                for (color, w, dy) in [(shadow, 8., 1.), (white(), 7., 0.)] {
                    let mut path = PathBuilder::stroke(px(w));
                    path.move_to(at(inner) + point(px(0.), px(dy)));
                    path.line_to(at(outer) + point(px(0.), px(dy)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                    for d in [inner, outer] {
                        let p = at(d) + point(px(-w / 2.), px(dy - w / 2.));
                        window.paint_quad(fill(Bounds::new(p, size(px(w), px(w))), color).corner_radii(px(w / 2.)));
                    }
                }
            },
        )
        .absolute()
        .size_full();
        let ring_size = DIAL * 0.56;
        let dial = div()
            .id("te-dial")
            .relative()
            .size(px(DIAL))
            .flex_shrink_0()
            .cursor_pointer()
            .children(dial_dots)
            .child(
                div()
                    .absolute()
                    .left(px((DIAL - ring_size) / 2.))
                    .top(px((DIAL - ring_size) / 2.))
                    .size(px(ring_size))
                    .rounded_full()
                    .border_1()
                    .border_color(palette.muted.opacity(0.5)),
            )
            .child(needle)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _, cx| this.theme_press(Grip::Dial, e.position, cx)));

        // A drag keeps going wherever the pointer goes, even off the popover: listen to the window.
        let view = cx.entity().downgrade();
        let tracker = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let v = view.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && e.pressed_button == Some(MouseButton::Left) {
                        let _ = v.update(cx, |this, cx| this.theme_drag(e.position, cx));
                    }
                });
                let v = view.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = v.update(cx, |this, _| this.theme_release());
                    }
                });
            },
        )
        .absolute()
        .size_0();

        let panel = v_flex()
            .id("theme-editor")
            .relative()
            .child(tracker)
            .occlude()
            .w(px(WIDTH))
            .p(px(PAD))
            .gap(px(14.))
            .rounded(px(16.))
            .bg(palette.page)
            .border_1()
            .border_color(palette.card_border)
            .shadow_lg()
            .child(top)
            .child(v_flex().gap(px(6.)).child(row).child(pages))
            .child(h_flex().gap(px(18.)).items_center().child(wave).child(dial))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.theme_editor.as_ref().is_some_and(|e| e.grip.is_none()) {
                    this.close_theme_editor(cx);
                }
            }));

        let x = if self.settings.show_sidebar { self.settings.sidebar_width + 8. } else { 16. };
        let top_y = (f32::from(window.viewport_size().height) - 520.).clamp(10., 48.);
        Some(deferred(anchored().position(point(px(x), px(top_y))).child(panel)).with_priority(2).into_any_element())
    }
}

/// The grain texture over the window background, tiled from the Mac app's grain images.
pub fn grain_layer(project: Option<&Project>, dark: bool, viewport: Size<Pixels>) -> Option<AnyElement> {
    grain_tiles(project_grain(project), dark, viewport)
}

/// The project theme's grain, 0 to 1.
pub fn project_grain(project: Option<&Project>) -> f32 {
    project.map(|p| p.theme_grain).unwrap_or(0).clamp(0, 100) as f32 / 100.
}

/// Grain tiles over `viewport`, `grain` (0 to 1) strong.
pub fn grain_tiles(grain: f32, dark: bool, viewport: Size<Pixels>) -> Option<AnyElement> {
    static LIGHT: OnceLock<Arc<Image>> = OnceLock::new();
    static DARK: OnceLock<Arc<Image>> = OnceLock::new();
    if grain <= 0. {
        return None;
    }
    let (image, tile, strength) = if dark {
        let image = DARK.get_or_init(|| {
            Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../assets/grain/grain-dark.svg").to_vec()))
        });
        (image.clone(), 160., 0.32)
    } else {
        let image = LIGHT.get_or_init(|| {
            Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../assets/grain/grain-light.svg").to_vec()))
        });
        (image.clone(), 220., 0.38)
    };
    let columns = (f32::from(viewport.width) / tile).ceil() as usize;
    let rows = (f32::from(viewport.height) / tile).ceil() as usize;
    let tiles = (0..columns * rows).map(move |_| img(image.clone()).size(px(tile)).flex_shrink_0());
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .w(px(columns as f32 * tile))
            .flex()
            .flex_wrap()
            .opacity(grain * strength)
            .children(tiles)
            .into_any_element(),
    )
}
