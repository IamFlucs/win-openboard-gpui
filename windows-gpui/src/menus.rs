//! Glass menus: the panel's pickers, the board's filters and Display menu, and the sidebar's
//! right-click menus. Unlike the kit's menus they can stay open for several picks.

use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::Button;
use gpui_kit::component::h_flex;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::OpenBoard;
use crate::theme::{Palette, icon, mix};
use crate::ui::hover_bg;

pub type Pick = Rc<dyn Fn(&mut OpenBoard, &mut Window, &mut Context<OpenBoard>)>;

/// One line of a glass menu.
pub enum Entry {
    Item {
        label: SharedString,
        checked: bool,
        lead: Option<Box<dyn Fn() -> AnyElement>>,
        keep_open: bool,
        disabled: bool,
        danger: bool,
        /// A Lucide icon before the label, in the menu's gray (red for a danger row).
        glyph: Option<Lucide>,
        /// The shortcut, gray on the right.
        hint: Option<SharedString>,
        pick: Pick,
    },
    /// A gray heading over the rows that follow.
    Title(SharedString),
    Separator,
    /// A row that opens more rows beside it, on hover or click.
    Sub { label: SharedString, lead: Option<Box<dyn Fn() -> AnyElement>>, entries: Vec<Entry> },
}

impl Entry {
    pub fn new(label: impl Into<SharedString>, checked: bool, pick: impl Fn(&mut OpenBoard, &mut Context<OpenBoard>) + 'static) -> Self {
        Entry::Item { label: label.into(), checked, lead: None, keep_open: false, disabled: false, danger: false, glyph: None, hint: None, pick: Rc::new(move |this, _, cx| pick(this, cx)) }
    }

    /// A row whose action needs the window (dialogs, text fields).
    pub fn act(label: impl Into<SharedString>, pick: impl Fn(&mut OpenBoard, &mut Window, &mut Context<OpenBoard>) + 'static) -> Self {
        Entry::Item { label: label.into(), checked: false, lead: None, keep_open: false, disabled: false, danger: false, glyph: None, hint: None, pick: Rc::new(pick) }
    }

    pub fn glyph(mut self, g: Lucide) -> Self {
        if let Entry::Item { glyph, .. } = &mut self {
            *glyph = Some(g);
        }
        self
    }

    pub fn hint(mut self, text: impl Into<SharedString>) -> Self {
        if let Entry::Item { hint, .. } = &mut self {
            *hint = Some(text.into());
        }
        self
    }

    /// Red, for deleting.
    pub fn danger(mut self) -> Self {
        if let Entry::Item { danger, .. } = &mut self {
            *danger = true;
        }
        self
    }

    pub fn sub(label: impl Into<SharedString>, entries: Vec<Entry>) -> Self {
        Entry::Sub { label: label.into(), lead: None, entries }
    }

    pub fn title(label: impl Into<SharedString>) -> Self {
        Entry::Title(label.into())
    }

    /// Something drawn before the label: a dot, an icon.
    pub fn lead(mut self, f: impl Fn() -> AnyElement + 'static) -> Self {
        if let Entry::Item { lead, .. } | Entry::Sub { lead, .. } = &mut self {
            *lead = Some(Box::new(f));
        }
        self
    }

    /// The menu stays open after a pick, so several values can be ticked in a row.
    pub fn keep_open(mut self) -> Self {
        if let Entry::Item { keep_open, .. } = &mut self {
            *keep_open = true;
        }
        self
    }

    pub fn disabled(mut self, off: bool) -> Self {
        if let Entry::Item { disabled, .. } = &mut self {
            *disabled = off;
        }
        self
    }
}

/// Where a glass menu hangs from its button.
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Right,
}

impl OpenBoard {
    fn close_menu(&mut self, cx: &mut Context<Self>) {
        self.glass_sub = None;
        if let Some(open) = self.glass_menu.take() {
            self.menu_closed = Some((open, std::time::Instant::now()));
            cx.notify();
        }
    }

    /// The menu's surface: frosted fill, light edge, the rows. A press outside closes it, unless
    /// it lands in the open submenu.
    pub fn glass_list(&mut self, key: SharedString, entries: Vec<Entry>, palette: &Palette, max_h: Pixels, cx: &mut Context<Self>) -> Stateful<Div> {
        let rows = self.glass_rows(entries, palette, false, cx);
        let owner = key.clone();
        let sub_bounds = self.glass_sub_bounds.clone();
        surface(SharedString::from(format!("glass-menu-{key}")), palette, max_h).children(rows).on_mouse_down_out(cx.listener(
            move |this, e: &MouseDownEvent, _, cx| {
                let in_sub = this.glass_sub.is_some() && sub_bounds.get().is_some_and(|b| b.contains(&e.position));
                if !in_sub && this.glass_menu.as_ref() == Some(&owner) {
                    this.close_menu(cx);
                }
            },
        ))
    }

    /// The rows of a menu; `nested` for a submenu's, which open nothing further.
    fn glass_rows(&mut self, entries: Vec<Entry>, palette: &Palette, nested: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = *palette;
        let hover = hover_bg(&p);
        let rule = p.text.opacity(if p.dark { 0.14 } else { 0.10 });
        let open_sub = self.glass_sub;
        let row = move |id: (&'static str, usize)| h_flex().id(id).h(px(28.)).px(px(8.)).gap(px(8.)).rounded(px(7.));
        let check = move |checked: bool| div().w(px(14.)).flex_shrink_0().flex().justify_center().when(checked, |d| d.child(icon(Lucide::Check, 13., p.accent)));
        let id = if nested { "menu-sub-row" } else { "menu-row" };
        let mut out = Vec::new();
        for (i, e) in entries.into_iter().enumerate() {
            out.push(match e {
                Entry::Title(text) => div()
                    .px(px(8.))
                    .pt(px(if i == 0 { 2. } else { 6. }))
                    .pb(px(2.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child(text)
                    .into_any_element(),
                Entry::Separator => div().h(px(1.)).mx(px(6.)).my(px(4.)).bg(rule).into_any_element(),
                Entry::Item { label, checked, lead, keep_open, disabled, danger, glyph, hint, pick } => row((id, i))
                    .when(disabled, |d| d.text_color(p.faint))
                    .when(danger && !disabled, |d| d.text_color(p.danger))
                    .when(!disabled, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .child(check(checked))
                    .children(lead.map(|lead| lead()))
                    .children(glyph.map(|g| icon(g, 15., if danger { p.danger } else if disabled { p.faint } else { p.muted })))
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .children(hint.map(|h| div().flex_shrink_0().pl(px(16.)).text_size(px(12.)).text_color(p.faint).child(h)))
                    // Passing over a plain row closes the open submenu.
                    .when(!nested, |d| {
                        d.on_hover(cx.listener(|this, over: &bool, _, cx| {
                            if *over && this.glass_sub.is_some() {
                                this.glass_sub = None;
                                cx.notify();
                            }
                        }))
                    })
                    .when(!disabled, |d| {
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            if !keep_open {
                                this.close_menu(cx);
                            }
                            pick(this, window, cx);
                            cx.notify();
                        }))
                    })
                    .into_any_element(),
                Entry::Sub { label, lead, entries } => {
                    let open = !nested && open_sub == Some(i);
                    let menu = open.then(|| {
                        let rows = self.glass_rows(entries, palette, true, cx);
                        let cell = self.glass_sub_bounds.clone();
                        // Its bounds, so a press inside doesn't count as outside the main menu.
                        let probe = canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {}).absolute().top_0().left_0().size_full();
                        let panel = surface("glass-submenu".into(), palette, px(520.)).relative().child(probe).children(rows);
                        div()
                            .absolute()
                            .top(px(-5.))
                            .left_full()
                            .child(deferred(anchored().anchor(Anchor::TopLeft).snap_to_window_with_margin(px(8.)).child(panel.ml(px(6.)))).with_priority(4))
                    });
                    row((id, i))
                        .relative()
                        .cursor_pointer()
                        .when(open, |d| d.bg(hover))
                        .hover(move |s| s.bg(hover))
                        .child(check(false))
                        .children(lead.map(|lead| lead()))
                        .child(div().flex_1().min_w_0().truncate().child(label))
                        .child(icon(Lucide::ChevronRight, 13., p.muted))
                        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                            if *over && this.glass_sub != Some(i) {
                                this.glass_sub = Some(i);
                                this.glass_sub_bounds.set(None);
                                cx.notify();
                            }
                        }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.glass_sub = Some(i);
                            cx.notify();
                        }))
                        .children(menu)
                        .into_any_element()
                }
            });
        }
        out
    }

    /// A button that opens a glass menu under it.
    pub fn menu_picker(&mut self, id: impl Into<SharedString>, button: Button, entries: Vec<Entry>, palette: &Palette, side: Side, cx: &mut Context<Self>) -> AnyElement {
        let key: SharedString = id.into();
        let button = button.on_click(self.menu_click(key.clone(), cx));
        self.menu_picker_any(key, button.into_any_element(), entries, palette, side, cx)
    }

    /// A menu button's click: opens its menu, or closes it when open.
    pub fn menu_click(&self, id: SharedString, cx: &mut Context<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |this, _, _, cx| {
            // A click on the button of the menu that just closed (from this same press) keeps it closed.
            let just_closed = this.menu_closed.as_ref().is_some_and(|(m, at)| *m == id && at.elapsed().as_millis() < 300);
            this.glass_menu = if this.glass_menu.as_ref() == Some(&id) || just_closed { None } else { Some(id.clone()) };
            cx.notify();
        })
    }

    /// `menu_picker` for a button already wired with `menu_click` (one that is animated, say).
    pub fn menu_picker_any(&mut self, id: impl Into<SharedString>, button: AnyElement, entries: Vec<Entry>, palette: &Palette, side: Side, cx: &mut Context<Self>) -> AnyElement {
        let key: SharedString = id.into();
        let open = self.glass_menu.as_ref() == Some(&key);
        let menu = open.then(|| {
            let list = self.glass_list(key, entries, palette, px(480.), cx).mt(px(6.));
            let anchor = if side == Side::Right { Anchor::TopRight } else { Anchor::TopLeft };
            div()
                .absolute()
                .top_full()
                .when(side == Side::Right, |d| d.right_0())
                .when(side == Side::Left, |d| d.left_0())
                .child(deferred(anchored().anchor(anchor).snap_to_window_with_margin(px(8.)).child(list)).with_priority(3))
        });
        div().relative().child(button).children(menu).into_any_element()
    }

    /// A glass menu at the pointer, for right-clicks: `key` names what was clicked.
    pub fn context_glass(&mut self, key: &str, entries: Vec<Entry>, palette: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.glass_menu.as_deref() != Some(key) {
            return None;
        }
        let at = self.glass_menu_at;
        let list = self.glass_list(key.to_string().into(), entries, palette, px(620.), cx);
        Some(deferred(anchored().position(at).snap_to_window_with_margin(px(8.)).child(list)).with_priority(3).into_any_element())
    }

    /// Opens the right-click glass menu named `key` at `at`.
    pub fn open_context_glass(&mut self, key: String, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.glass_menu = Some(key.into());
        self.glass_menu_at = at;
        cx.notify();
    }
}


/// A glass menu's frosted panel.
fn surface(id: SharedString, p: &Palette, max_h: Pixels) -> Stateful<Div> {
    let (bg, edge) = if p.dark {
        (mix(hsla(0., 0., 0.14, 1.), p.tint.unwrap_or(white()), 0.12).opacity(0.97), white().opacity(0.14))
    } else {
        (mix(white(), p.tint.unwrap_or(white()), 0.06).opacity(0.97), white())
    };
    v_flex()
        .id(id)
        .occlude()
        .min_w(px(170.))
        .max_w(px(340.))
        .max_h(max_h)
        .overflow_y_scroll()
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
}
