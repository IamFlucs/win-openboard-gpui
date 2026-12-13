//! A new project, made in the sidebar: name, key, icon and theme, then Create. The window takes
//! the theme as it is picked; nothing is saved until Create.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use std::rc::Rc;

use gpui_kit::*;
use openboard_core::{NewProject, Project, ThemeMode};

use crate::app::OpenBoard;
use crate::settings::Page;
use crate::theme::{self, Palette, icon};
use crate::ui::eid;

/// The project being made: a stand-in `Project` that carries its icon and theme.
pub struct NewProjectDraft {
    pub draft: Project,
    pub key_edited: bool,
    pub icons_open: bool,
}

pub const DRAFT_ID: &str = "__new-project__";

/// `p` wearing the draft's theme, for the window while the new project is being made.
pub fn themed(p: Project, draft: &Project) -> Project {
    Project {
        color: draft.color.clone(),
        theme_colors: draft.theme_colors.clone(),
        theme_mode: draft.theme_mode,
        theme_intensity: draft.theme_intensity,
        theme_grain: draft.theme_grain,
        ..p
    }
}

impl OpenBoard {
    /// Ctrl+Shift+N and the + under the sidebar: the form takes the sidebar's place.
    pub fn start_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.data.projects.len();
        let color = theme::COLOR_NAMES[(count * 3 + 8) % theme::COLOR_NAMES.len()].to_string();
        let draft = Project {
            id: DRAFT_ID.into(),
            name: String::new(),
            notes: String::new(),
            archived: false,
            sort_order: 0,
            created_at: 0,
            key: String::new(),
            icon: String::new(),
            color,
            theme_colors: Vec::new(),
            theme_mode: ThemeMode::Auto,
            theme_intensity: 50,
            theme_grain: 0,
        };
        self.new_project = Some(NewProjectDraft { draft, key_edited: false, icons_open: false });
        self.settings.show_sidebar = true;
        OpenBoard::edit_field(&self.inputs.new_project_key, "", window, cx);
        OpenBoard::edit_field(&self.inputs.new_project_name, "", window, cx);
        cx.notify();
    }

    pub fn cancel_new_project(&mut self, cx: &mut Context<Self>) {
        if self.theme_editor.as_ref().is_some_and(|e| e.draft.id == DRAFT_ID) {
            self.theme_editor = None;
        }
        self.new_project = None;
        cx.notify();
    }

    /// The name changed: the key follows it until it is typed in.
    pub fn new_project_named(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(np) = self.new_project.as_mut() else { return };
        let name = self.inputs.new_project_name.read(cx).value().to_string();
        np.draft.name = name.clone();
        if !np.key_edited {
            let suggestion = if name.trim().is_empty() { String::new() } else { self.store.suggest_project_key(name).unwrap_or_default() };
            self.inputs.new_project_key.update(cx, |s, cx| s.set_value(suggestion, window, cx));
        }
        cx.notify();
    }

    pub fn create_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.inputs.new_project_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        // An open theme editor hands its colors over first.
        if self.theme_editor.as_ref().is_some_and(|e| e.draft.id == DRAFT_ID) {
            self.close_theme_editor(cx);
        }
        let Some(np) = self.new_project.as_ref() else { return };
        let d = np.draft.clone();
        let draft = NewProject {
            name,
            key: self.inputs.new_project_key.read(cx).value().trim().to_ascii_uppercase(),
            icon: d.icon,
            color: d.color,
            theme_colors: d.theme_colors,
            theme_mode: d.theme_mode,
            theme_intensity: d.theme_intensity,
            theme_grain: d.theme_grain,
        };
        if let Some(p) = self.exec(cx, |s| s.create_project_from(draft)) {
            self.new_project = None;
            self.reload(window, cx);
            self.open_project(&p.id, window, cx);
            self.page = Page::Items;
            cx.notify();
        }
    }

    fn pick_new_icon(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(np) = self.new_project.as_mut() {
            np.draft.icon = name.to_string();
            np.icons_open = false;
            cx.notify();
        }
    }

    /// The form, in the sidebar's place under its search field.
    pub fn render_new_project(&mut self, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(np) = self.new_project.as_ref() else { return div().into_any_element() };
        let p = *palette;
        let picked = np.draft.icon.clone();
        let icons_open = np.icons_open;
        let key = self.inputs.new_project_key.read(cx).value().trim().to_ascii_uppercase();
        let shown_key = if key.is_empty() { "PRJ".to_string() } else { key };
        let can_create = !self.inputs.new_project_name.read(cx).value().trim().is_empty();
        let label = |text: &'static str| div().mt(px(6.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(text);

        let icon_glyph = theme::project_lucide_name(&picked).unwrap_or(Lucide::Folder);
        // Four panes of glass of one size, two to a row across the sidebar.
        let bw = ((self.settings.sidebar_width - 10. - 20. - 8.) / 2.).floor();
        let glass = |b: Button| sidebar_glass(b.small().h(px(34.)).w(px(bw)).rounded(px(10.)), &p);
        let icon_button = glass(Button::new("np-icon"))
            .icon(icon(icon_glyph, 15., p.text))
            .label("Icon")
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(np) = this.new_project.as_mut() {
                    np.icons_open = !np.icons_open;
                    cx.notify();
                }
            }));
        let icons = icons_open.then(|| self.icon_grid(&picked, &p, cx));
        let theme_button = glass(Button::new("np-theme"))
            .icon(icon(Lucide::Palette, 15., p.text))
            .label("Theme")
            .on_click(cx.listener(|this, _, _, cx| {
                if this.theme_editor.is_some() {
                    return this.close_theme_editor(cx);
                }
                if let Some(np) = this.new_project.as_ref() {
                    this.theme_editor = Some(crate::theme_editor::ThemeEditor::new(np.draft.clone()));
                    cx.notify();
                }
            }));

        v_flex()
            .id("new-project")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(6.))
            .pt(px(12.))
            .px(px(10.))
            .pb(px(12.))
            .child(div().text_size(px(18.)).font_weight(FontWeight::BOLD).child("New Project"))
            .child(div().text_size(px(13.)).text_color(p.muted).child("Each project gets its own page, colors, and task ids."))
            .child(label("Name"))
            .child(Input::new(&self.inputs.new_project_name))
            .child(label("Key"))
            .child(Input::new(&self.inputs.new_project_key))
            .child(div().text_size(px(12.)).text_color(p.muted).child(format!("Tasks show as {shown_key}-12")))
            .child(
                h_flex()
                    .mt(px(8.))
                    .gap(px(8.))
                    .child(div().relative().child(icon_button).children(icons))
                    .child(theme_button),
            )
            .child(
                h_flex()
                    .mt(px(8.))
                    .gap(px(8.))
                    .child(
                        glass(Button::new("np-create"))
                            .text_color(if can_create { p.accent } else { p.faint })
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Create"))
                            .disabled(!can_create)
                            .on_click(cx.listener(|this, _, window, cx| this.create_new_project(window, cx))),
                    )
                    .child(
                        glass(Button::new("np-cancel"))
                            .label("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_new_project(cx))),
                    ),
            )
            .into_any_element()
    }

    /// The icons, in a glass popover under the Icon button; the bin goes back to the name's letter.
    fn icon_grid(&mut self, picked: &str, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let accent = theme::named_color(self.new_project.as_ref().map(|n| n.draft.color.as_str()).unwrap_or("blue"));
        self.icon_picker(
            "np",
            picked,
            accent,
            p,
            Rc::new(|this, name, cx| this.pick_new_icon(name, cx)),
            Rc::new(|this, cx| {
                if let Some(np) = this.new_project.as_mut() {
                    np.icons_open = false;
                    cx.notify();
                }
            }),
            cx,
        )
    }

    /// A glass grid of the project icons under whatever it is placed in (which must be
    /// `relative`): `pick` gets an icon's name, or "" from the bin for the name's first letter.
    pub fn icon_picker(
        &mut self,
        id: &'static str,
        picked: &str,
        accent: Hsla,
        p: &Palette,
        pick: Rc<dyn Fn(&mut Self, &str, &mut Context<Self>)>,
        close: Rc<dyn Fn(&mut Self, &mut Context<Self>)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = *p;
        let hover = crate::ui::hover_bg(&p);
        let cells = theme::PROJECT_ICONS.iter().map(|(name, lucide)| {
            let selected = theme::project_lucide_name(picked) == Some(*lucide);
            let pick = pick.clone();
            div()
                .id(eid(&format!("{id}-icon"), name))
                .size(px(34.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .when(selected, |d| d.bg(accent))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                .child(icon(*lucide, 17., if selected { white() } else { p.text }))
                .on_click(cx.listener(move |this, _, _, cx| pick(this, name, cx)))
        });
        let (bg, edge) = if p.dark { (hsla(0., 0., 0.14, 0.97), white().opacity(0.14)) } else { (white().opacity(0.97), white()) };
        let clear = pick.clone();
        let panel = v_flex()
            .id(SharedString::from(format!("{id}-icons")))
            .occlude()
            .w(px(8. * 34. + 7. * 4. + 2. * 12.))
            .p(px(12.))
            .gap(px(10.))
            .rounded(px(14.))
            .bg(bg)
            .border_1()
            .border_color(edge)
            .shadow_lg()
            .text_color(p.text)
            .child(
                h_flex()
                    .child(div().flex_1().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("Icon"))
                    .child(
                        Button::new(SharedString::from(format!("{id}-icon-clear")))
                            .ghost()
                            .xsmall()
                            .icon(icon(Lucide::Trash, 14., p.muted))
                            .tooltip("No icon: the name's first letter")
                            .on_click(cx.listener(move |this, _, _, cx| clear(this, "", cx))),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{id}-icon-grid")))
                    .max_h(px(300.))
                    .overflow_y_scroll()
                    .child(div().flex().flex_wrap().gap(px(4.)).children(cells)),
            )
            .on_mouse_down_out(cx.listener(move |this, _, _, cx| close(this, cx)));
        div()
            .absolute()
            .top_full()
            .left_0()
            .child(deferred(anchored().anchor(Anchor::TopLeft).snap_to_window_with_margin(px(8.)).child(panel.mt(px(6.)))).with_priority(3))
            .into_any_element()
    }
}

/// Glass over the sidebar's theme: a thin light fill with a brighter top, a light edge and a soft
/// shadow, so the theme shows through.
fn sidebar_glass(button: Button, p: &Palette) -> Button {
    let (top, bottom, edge) = if p.dark { (0.16, 0.07, 0.20) } else { (0.75, 0.45, 0.9) };
    button
        .bg(linear_gradient(180., linear_color_stop(white().opacity(top), 0.), linear_color_stop(white().opacity(bottom), 1.)))
        .border_1()
        .border_color(white().opacity(edge))
        .shadow(vec![BoxShadow {
            color: hsla(0., 0., 0., if p.dark { 0.30 } else { 0.10 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(4.),
            spread_radius: px(0.),
            inset: false,
        }])
}
