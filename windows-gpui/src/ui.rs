//! Small view helpers shared by the sidebar, pages, board, panel and dialogs.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::OpenBoard;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};

use crate::theme::{Palette, icon, mix};

pub type View = WeakEntity<OpenBoard>;

/// An element id built from a domain id, so repeated elements keep their identity.
pub fn eid(prefix: &str, id: &str) -> ElementId {
    ElementId::Name(format!("{prefix}-{id}").into())
}

/// A click handler that runs `f` on the window's state, for menus and other elements that
/// aren't rendered by `OpenBoard` itself.
pub fn call(
    view: &View,
    f: impl Fn(&mut OpenBoard, &mut Window, &mut Context<OpenBoard>) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let view = view.clone();
    move |_, window, cx| {
        let _ = view.update(cx, |this, cx| f(this, window, cx));
    }
}

/// A menu item that runs `f` on the window's state.
pub fn item(
    label: impl Into<SharedString>,
    view: &View,
    f: impl Fn(&mut OpenBoard, &mut Window, &mut Context<OpenBoard>) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::new(label).on_click(call(view, f))
}

/// Text in the muted color.
pub fn muted(palette: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_color(palette.muted).child(text.into())
}

/// A one-line label that ends in "…" when it doesn't fit.
pub fn line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(text.into())
}

/// A heading on a card ("Overdue", "Projects").
pub fn card_title(icon: impl IntoElement, title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .mb(px(8.))
        .child(icon)
        .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(title.into()))
}

/// A full-width row in the sidebar: icon, text, optional trailing text; highlighted when selected.
pub fn nav_row(
    id: ElementId,
    palette: &Palette,
    icon: impl IntoElement,
    text: impl Into<SharedString>,
    selected: bool,
    trailing: Option<String>,
) -> Stateful<Div> {
    let hover = palette.nav_hover;
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(10.))
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .cursor_pointer()
        // A clear edge on every row, so the glass edge of the selected one doesn't move the text.
        .border_1()
        .border_color(transparent_black())
        .when(selected, |d| glass(d, palette))
        .when(!selected, |d| d.hover(move |s| s.bg(hover)))
        .child(div().flex_shrink_0().w(px(16.)).flex().justify_center().child(icon))
        .child(line(text).flex_1())
        .when_some(trailing, |d, t| d.child(div().flex_shrink_0().text_size(px(12.)).text_color(palette.muted).child(t)))
}

/// Frosted glass for a selected row: translucent white, lighter at the top, with a bright edge and
/// a soft shadow, so the theme shows through (GPUI has no backdrop blur, so this stands in for it).
///
/// The glass takes the project's theme color: a clear top that deepens into the tint at the bottom,
/// so the selection reads as part of the theme rather than a white patch.
/// The hover fill on a palette: a dark veil in dark mode, a light one otherwise.
pub fn hover_bg(palette: &Palette) -> Hsla {
    if palette.dark { hsla(0., 0., 0., 0.28) } else { hsla(0., 0., 0., 0.06) }
}

/// A button colored by a palette rather than the app theme: its text, and a hover that darkens in
/// dark mode instead of turning white.
pub fn tinted(button: Button, palette: &Palette, cx: &App) -> Button {
    let hover = hover_bg(palette);
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(palette.text)
            .hover(hover)
            .active(hover.opacity(hover.a * 1.6)),
    )
}

pub fn glass<E: Styled>(element: E, palette: &Palette) -> E {
    let tint = palette.tint.unwrap_or(white());
    let (top, bottom, edge) = if palette.dark {
        // Mostly neutral gray with a hint of the theme, so the zones stand out on any theme color.
        (mix(hsla(0., 0., 0.24, 1.), tint, 0.08).opacity(0.62), mix(hsla(0., 0., 0.20, 1.), tint, 0.10).opacity(0.58), white().opacity(0.14))
    } else {
        (mix(hsla(0., 0., 0.97, 1.), tint, 0.03).opacity(0.90), mix(hsla(0., 0., 0.93, 1.), tint, 0.06).opacity(0.82), white().opacity(0.95))
    };
    element
        .bg(linear_gradient(180., linear_color_stop(top, 0.), linear_color_stop(bottom, 1.)))
        .border_1()
        .border_color(edge)
        .shadow(vec![BoxShadow {
            color: mix(hsla(0., 0., 0., 1.), tint, 0.3).opacity(if palette.dark { 0.35 } else { 0.12 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
}

/// Close, minimize and maximize as three colored dots, drawn by us since the window has no system
/// title bar. Each dot is a window control area, so Windows handles it like its own buttons
/// (Snap layouts on the maximize one included). Gray while the window is inactive; the symbols show
/// when the pointer is over the group.
pub fn window_controls(window: &Window) -> impl IntoElement {
    let active = window.is_window_active();
    let dot = |id: &'static str, area: WindowControlArea, fill: u32, ring: u32, glyph: Lucide| {
        let (fill, ring): (Hsla, Hsla) = if active { (rgb(fill).into(), rgb(ring).into()) } else { (rgb(0xC8C8CC).into(), rgb(0xB4B4B8).into()) };
        div()
            .id(id)
            .size(px(12.))
            .rounded_full()
            .bg(fill)
            .border_1()
            .border_color(ring)
            .flex()
            .items_center()
            .justify_center()
            .window_control_area(area)
            .child(div().opacity(0.).group_hover("window-controls", |s| s.opacity(1.)).child(icon(glyph, 8., hsla(0., 0., 0., 0.55))))
    };
    h_flex_row()
        .group("window-controls")
        .gap(px(8.))
        .px(px(4.))
        .child(dot("close", WindowControlArea::Close, 0xFF5F57, 0xE0443E, Lucide::X))
        .child(dot("minimize", WindowControlArea::Min, 0xFEBC2E, 0xDEA123, Lucide::Minus))
        .child(dot("maximize", WindowControlArea::Max, 0x28C840, 0x1AAB29, Lucide::Plus))
}

fn h_flex_row() -> Div {
    div().flex().flex_row().items_center()
}

/// An on/off switch that looks the same in every theme: a white knob, on a blue track when on and a
/// gray one when off. The knob slides when it flips.
pub fn toggle(id: &'static str, on: bool, on_click: impl Fn(&bool, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let blue = Palette::new(false).accent;
    let (from, to) = if on { (2., 16.) } else { (16., 2.) };
    div()
        .id(id)
        .flex_shrink_0()
        .relative()
        .w(px(34.))
        .h(px(20.))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { blue } else { hsla(0., 0., 0.5, 0.35) })
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(to))
                .size(px(16.))
                .rounded_full()
                .bg(white())
                .shadow(vec![BoxShadow {
                    color: hsla(0., 0., 0., 0.25),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }])
                .with_animation(
                    ElementId::NamedInteger(id.into(), on as u64),
                    Animation::new(std::time::Duration::from_millis(180)).with_easing(|t| 1. - (1. - t).powi(3)),
                    move |d, t| d.left(px(from + (to - from) * t)),
                ),
        )
        .on_click(move |_, window, cx| on_click(&!on, window, cx))
}
