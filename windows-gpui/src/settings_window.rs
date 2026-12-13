//! The Settings window: its own window, so it can be moved anywhere, even off the app. A fixed list
//! of panes on the left under a search field, the open pane on the right. It reads and changes the
//! main window's settings (`OpenBoard::settings`), which saves them.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::OpenBoard;
use crate::app_icon;
use crate::dialogs::{self, segmented, settings_group, settings_row};
use crate::settings::{AppIconStyle, Appearance, DarkStyle, DoneWindow, LightStyle, FullScreenFrame, Motion, Settings, SettingsTab, Swimlanes, ThemeTint};
use crate::theme::{Palette, icon};
use crate::ui::{eid, line, toggle};
use crate::util;

/// The list of panes: a fixed width, it doesn't resize.
const SIDE: f32 = 200.;

/// A setting as search finds it: its pane, its name, the group it sits in, and other words for it.
struct Entry {
    pane: SettingsTab,
    title: &'static str,
    section: Option<&'static str>,
    keywords: &'static str,
}

const fn entry(pane: SettingsTab, title: &'static str, section: Option<&'static str>, keywords: &'static str) -> Entry {
    Entry { pane, title, section, keywords }
}

const FRAME: Option<&str> = Some("Page frame");
const CARDS: Option<&str> = Some("Show on cards");
const LANES: Option<&str> = Some("Lanes");
const BACKUPS: Option<&str> = Some("Backups");
const MOVE: Option<&str> = Some("Move your data");
const ICON: Option<&str> = Some("App icon");

/// Every setting in window order, as search lists them.
const ENTRIES: &[Entry] = &[
    entry(SettingsTab::General, "Add new tasks to the", None, "new work item task position order top bottom"),
    entry(SettingsTab::General, "Ask before deleting tasks", None, "confirm delete warning alert"),
    entry(SettingsTab::General, "Animations", None, "motion animation effects reduce"),
    entry(SettingsTab::Appearance, "Theme", None, "appearance mode dark light night system"),
    entry(SettingsTab::Appearance, "Light style", None, "theme variant lighter standard white gray grey soft"),
    entry(SettingsTab::Appearance, "Dark style", None, "theme variant darker standard black gray grey soft"),
    entry(SettingsTab::Appearance, "Card density", None, "spacing size comfortable compact"),
    entry(SettingsTab::Appearance, "Frame around the page", FRAME, "border inset window show hide"),
    entry(SettingsTab::Appearance, "Frame width", FRAME, "border margin inset size"),
    entry(SettingsTab::Appearance, "Page corners", FRAME, "corner radius rounded round"),
    entry(SettingsTab::Appearance, "In full screen", FRAME, "fullscreen maximized keep hide frame"),
    entry(SettingsTab::Appearance, "Grain", FRAME, "noise texture film paper background"),
    entry(SettingsTab::Sidebar, "Show the hidden sidebar when pointing at the left edge", None, "peek hover auto hide reveal mouse"),
    entry(SettingsTab::Sidebar, "Project theme", None, "color colour tint gradient sidebar window off"),
    entry(SettingsTab::Sidebar, "Switch projects with scrolling", None, "shift wheel swipe touchpad trackpad gesture"),
    entry(SettingsTab::Sidebar, "Show modules and labels", None, "planning hide sections"),
    entry(SettingsTab::Board, "Type and ID", CARDS, "card identifier kind key"),
    entry(SettingsTab::Board, "Priority", CARDS, "card"),
    entry(SettingsTab::Board, "Labels", CARDS, "card tags"),
    entry(SettingsTab::Board, "Due date", CARDS, "card deadline"),
    entry(SettingsTab::Board, "Module", CARDS, "card"),
    entry(SettingsTab::Board, "Show the Backlog as the first Kanban column", LANES, "lane hide"),
    entry(SettingsTab::Board, "Done lanes show", LANES, "finished completed hide old week month all"),
    entry(SettingsTab::Board, "Swimlanes", LANES, "rows group grouping module priority label"),
    entry(SettingsTab::Board, "Strike through done work items", LANES, "line done finished cross"),
    entry(SettingsTab::Data, "Data file", None, "location path folder sqlite database storage explorer"),
    entry(SettingsTab::Data, "Back up automatically every day", BACKUPS, "backup daily"),
    entry(SettingsTab::Data, "Last backup", BACKUPS, "back up now backups show restore"),
    entry(SettingsTab::Data, "Import or export", MOVE, "json move copy another computer migrate"),
    entry(SettingsTab::Data, "Archived projects", None, "restore delete archive"),
    entry(SettingsTab::Icon, "Look", ICON, "taskbar icon light dark white black tile"),
    entry(SettingsTab::Icon, "App icon", ICON, "taskbar style columns roadmap check stack cycle forward modules progress checklist focus"),
];

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The settings matching `query`: each word starts a word of the name, the group or the keywords.
/// A pane's name finds the pane. Matches in the name come first.
fn search(query: &str) -> Vec<(SettingsTab, &'static str, String)> {
    let wanted = words(query);
    if wanted.is_empty() {
        return Vec::new();
    }
    let has = |text: &str| {
        let hay = words(text);
        wanted.iter().all(|w| hay.iter().any(|h| h.starts_with(w.as_str())))
    };
    let mut panes: Vec<(SettingsTab, &'static str, String)> = SettingsTab::ALL
        .into_iter()
        .filter(|p| has(&format!("{} settings preferences", p.title())))
        .map(|p| (p, "", String::new()))
        .collect();
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for e in ENTRIES {
        let place = match e.section {
            Some(section) => format!("{} › {section}", e.pane.title()),
            None => e.pane.title().to_string(),
        };
        if has(e.title) {
            first.push((e.pane, e.title, place));
        } else if has(&format!("{} {} {}", e.title, e.section.unwrap_or(""), e.keywords)) {
            rest.push((e.pane, e.title, place));
        }
    }
    panes.extend(first);
    panes.extend(rest);
    panes
}

pub struct SettingsView {
    app: Entity<OpenBoard>,
    /// The main window: dialogs (import, delete) open there.
    main: AnyWindowHandle,
    search: Entity<InputState>,
    /// Itself, for the notched sliders' mouse handlers.
    weak: WeakEntity<SettingsView>,
    /// The notched slider being dragged.
    dragging: Option<&'static str>,
    /// The setting search just pointed at, briefly highlighted.
    revealed: Option<(&'static str, Instant)>,
    /// Holds the keyboard when no field does, so Esc reaches the window.
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl SettingsView {
    fn settings<'a>(&self, cx: &'a App) -> &'a Settings {
        &self.app.read(cx).settings
    }

    /// Changes a setting of the main window, which redraws and saves.
    fn change(&self, cx: &mut App, f: impl FnOnce(&mut Settings)) {
        self.app.update(cx, |app, cx| {
            f(&mut app.settings);
            cx.notify();
        });
    }

    /// Runs `f` on the main window, for what opens a dialog there.
    fn on_main(&self, cx: &mut App, f: impl FnOnce(&mut OpenBoard, &mut Window, &mut Context<OpenBoard>) + 'static) {
        let app = self.app.clone();
        let _ = self.main.update(cx, move |_, window, cx| {
            window.activate_window();
            app.update(cx, |app, cx| f(app, window, cx));
        });
    }

    fn open_pane(&mut self, pane: SettingsTab, cx: &mut Context<Self>) {
        self.change(cx, |s| s.settings_tab = pane);
        cx.notify();
    }

    /// From a search result: its pane, with the setting lit up for a moment.
    fn reveal(&mut self, pane: SettingsTab, title: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.open_pane(pane, cx);
        if !title.is_empty() {
            self.revealed = Some((title, Instant::now()));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(1700)).await;
                let _ = this.update(cx, |this, cx| {
                    this.revealed = None;
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// A settings row whose name search can point at.
    fn row(&self, palette: &Palette, title: &'static str, note: Option<&'static str>, control: impl IntoElement) -> AnyElement {
        let lit = self.revealed.is_some_and(|(t, at)| t == title && at.elapsed() < Duration::from_millis(1600));
        let label = v_flex()
            .child(title)
            .when_some(note, |d, note| d.child(div().text_size(px(12.)).text_color(palette.muted).child(note)));
        settings_row(label, control).rounded(px(8.)).when(lit, |d| d.bg(palette.accent.opacity(0.18))).into_any_element()
    }

    fn switch(&self, palette: &Palette, id: &'static str, title: &'static str, note: Option<&'static str>, on: bool, f: fn(&mut Settings, bool)) -> AnyElement {
        let app = self.app.clone();
        self.row(
            palette,
            title,
            note,
            toggle(id, on, move |checked, _, cx| {
                let checked = *checked;
                app.update(cx, |app, cx| {
                    f(&mut app.settings, checked);
                    cx.notify();
                })
            }),
        )
    }

    /// A choice of a few, as a segmented control: every one is as wide as the others.
    fn choice<T: Copy + PartialEq + 'static>(&self, palette: &Palette, id: &'static str, current: T, options: &[(&'static str, T)], set: fn(&mut Settings, T)) -> AnyElement {
        let items = options
            .iter()
            .map(|&(label, value)| {
                let app = self.app.clone();
                let view = self.weak.clone();
                let pick: Rc<dyn Fn(&mut App)> = Rc::new(move |cx: &mut App| {
                    app.update(cx, |app, cx| {
                        set(&mut app.settings, value);
                        cx.notify();
                    });
                    // Every window shows the pick at once, cached parts included (a style changes
                    // the colors everywhere, as a theme does).
                    let _ = view.update(cx, |_, cx| cx.notify());
                    cx.refresh_windows();
                });
                (label, current == value, pick)
            })
            .collect();
        segmented(palette, id, items).into_any_element()
    }

    fn title(palette: &Palette, text: &'static str) -> Div {
        div().px(px(4.)).mt(px(6.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(palette.text).child(text)
    }

    fn note(palette: &Palette, text: impl Into<SharedString>) -> Div {
        div().px(px(4.)).text_size(px(12.)).text_color(palette.muted).child(text.into())
    }

    fn general(&self, p: &Palette, s: &Settings) -> Div {
        v_flex()
            .gap(px(10.))
            .child(settings_group(p, vec![
                self.row(p, "Add new tasks to the", None, self.choice(p, "new-pos", s.new_task_top, &[("Top", true), ("Bottom", false)], |s, v| s.new_task_top = v)),
                self.switch(p, "confirm-deletes", "Ask before deleting tasks", None, s.confirm_deletes, |s, v| s.confirm_deletes = v),
                self.row(
                    p,
                    "Animations",
                    Some("“Like Windows” follows Accessibility → Visual effects."),
                    self.choice(p, "motion", s.motion, &[("Like Windows", Motion::System), ("Always", Motion::On), ("Never", Motion::Off)], |s, v| s.motion = v),
                ),
            ]))
            .child(Self::title(p, "Agents"))
            .child(Self::note(
                p,
                "openboard-cli.exe (next to OpenBoard.exe) lets Claude, Codex or any agent list, add, edit, move and archive work items: `openboard-cli help`, or as an MCP server `openboard-cli mcp`. The window shows their changes within a second.",
            ))
            .child(div().mt(px(6.)).child(Self::note(p, concat!("OpenBoard for Windows ", env!("CARGO_PKG_VERSION"), " · based on OpenBoard by Igor Syrbu (MIT) · built with GPUI"))))
    }

    fn appearance(&self, p: &Palette, s: &Settings) -> Div {
        let frame = s.show_frame;
        let value = |v: f32| div().w(px(40.)).text_right().text_size(px(12.)).text_color(p.muted).child(format!("{v:.0} px"));
        let view = self.weak.clone();
        let slider = |key: &'static str, v: f32, min: f32, max: f32, set: fn(&mut Settings, f32)| {
            h_flex().gap(px(10.)).w(px(270.)).child(notched(view.clone(), key, p, v, min, max, frame, self.dragging == Some(key), set)).child(value(v))
        };
        let (show_light, show_dark) = match s.appearance {
            Appearance::System => (true, true),
            Appearance::Light => (true, false),
            Appearance::Dark => (false, true),
        };
        let dim = |e: AnyElement| div().when(!frame, |d| d.opacity(0.45)).child(e).into_any_element();
        v_flex()
            .gap(px(10.))
            .child(settings_group(p, vec![
                self.row(
                    p,
                    "Theme",
                    None,
                    self.choice(p, "theme", s.appearance, &[("System", Appearance::System), ("Light", Appearance::Light), ("Dark", Appearance::Dark)], |s, v| {
                        s.appearance = v
                    }),
                ),
            ]
            .into_iter()
            .chain(show_light.then(|| {
                self.row(
                    p,
                    "Light style",
                    (s.appearance == Appearance::System).then_some("When Windows is in light mode."),
                    self.choice(p, "light-style", s.light_style, &[("Soft", LightStyle::Soft), ("Bright", LightStyle::Bright)], |s, v| s.light_style = v),
                )
            }))
            .chain(show_dark.then(|| {
                self.row(
                    p,
                    "Dark style",
                    (s.appearance == Appearance::System).then_some("When Windows is in dark mode."),
                    self.choice(p, "dark-style", s.dark_style, &[("Soft", DarkStyle::Soft), ("Deep", DarkStyle::Deep)], |s, v| s.dark_style = v),
                )
            }))
            .chain([
                self.row(p, "Card density", None, self.choice(p, "density", s.compact, &[("Comfortable", false), ("Compact", true)], |s, v| s.compact = v)),
            ])
            .collect()))
            .child(Self::title(p, "Page frame"))
            .child(settings_group(p, vec![
                self.switch(p, "show-frame", "Frame around the page", None, s.show_frame, |s, v| s.show_frame = v),
                dim(self.row(p, "Frame width", None, slider("frame-width", s.frame_width, 2., 16., |s, v| s.frame_width = v))),
                dim(self.row(p, "Page corners", None, slider("page-corners", s.page_corners, 0., 20., |s, v| s.page_corners = v))),
                dim(self.row(
                    p,
                    "In full screen",
                    Some("When the window is maximized or full screen (F11)."),
                    self.choice(p, "full-screen", s.frame_full_screen, &[("Keep frame", FullScreenFrame::Keep), ("Hide frame", FullScreenFrame::Hide)], |s, v| {
                        s.frame_full_screen = v
                    }),
                )),
                self.switch(p, "page-grain", "Grain", Some("On the frame background"), s.page_grain, |s, v| s.page_grain = v),
            ]))
            .child(Self::note(p, "The page sits on a rounded card with the project’s theme around it."))
    }

    fn sidebar(&self, p: &Palette, s: &Settings) -> Div {
        v_flex()
            .gap(px(10.))
            .child(settings_group(p, vec![
                self.switch(p, "sidebar-peek", "Show the hidden sidebar when pointing at the left edge", None, s.sidebar_peek, |s, v| s.sidebar_peek = v),
                self.row(
                    p,
                    "Project theme",
                    Some("Where a project’s colors show."),
                    self.choice(p, "theme-tint", s.theme_tint, &[("Window", ThemeTint::Window), ("Sidebar", ThemeTint::Sidebar), ("Off", ThemeTint::Off)], |s, v| {
                        s.theme_tint = v
                    }),
                ),
                self.switch(
                    p,
                    "scroll-projects",
                    "Switch projects with scrolling",
                    Some("Shift + wheel, or a sideways swipe on a touchpad, over the sidebar."),
                    s.scroll_projects,
                    |s, v| s.scroll_projects = v,
                ),
                self.switch(p, "sidebar-sections", "Show modules and labels", None, s.sidebar_sections, |s, v| s.sidebar_sections = v),
            ]))
            .child(Self::note(
                p,
                "Each project has its own colors, intensity and sidebar look in Project settings. Pin work items and modules from their menus, and click a section title to fold it. Ctrl+Alt+← / → or Alt+1…9 switch projects.",
            ))
    }

    fn board(&self, p: &Palette, s: &Settings) -> Div {
        v_flex()
            .gap(px(10.))
            .child(Self::title(p, "Show on cards"))
            .child(settings_group(p, vec![
                self.switch(p, "card-key", "Type and ID", None, s.card_key, |s, v| s.card_key = v),
                self.switch(p, "card-priority", "Priority", None, s.card_priority, |s, v| s.card_priority = v),
                self.switch(p, "card-labels", "Labels", None, s.card_labels, |s, v| s.card_labels = v),
                self.switch(p, "card-due", "Due date", None, s.card_due, |s, v| s.card_due = v),
                self.switch(p, "card-module", "Module", None, s.card_module, |s, v| s.card_module = v),
            ]))
            .child(Self::title(p, "Lanes"))
            .child(settings_group(p, vec![
                self.switch(p, "show-backlog", "Show the Backlog as the first Kanban column", None, s.show_backlog, |s, v| s.show_backlog = v),
                self.row(
                    p,
                    "Done lanes show",
                    Some("Older finished work items stay in your data and exports; they are only hidden from the board."),
                    self.choice(p, "done-window", s.done_window, &[("7 days", DoneWindow::Week), ("30 days", DoneWindow::Month), ("All", DoneWindow::All)], |s, v| {
                        s.done_window = v
                    }),
                ),
                self.row(
                    p,
                    "Swimlanes",
                    Some("Rows across the Kanban lanes, one per module, priority or label."),
                    self.choice(
                        p,
                        "swimlanes",
                        s.swimlanes,
                        &[("None", Swimlanes::None), ("Module", Swimlanes::Module), ("Priority", Swimlanes::Priority), ("Label", Swimlanes::Label)],
                        |s, v| s.swimlanes = v,
                    ),
                ),
                self.switch(
                    p,
                    "strike-done",
                    "Strike through done work items",
                    Some("Off, their titles are only grayed."),
                    s.strike_done,
                    |s, v| s.strike_done = v,
                ),
            ]))
    }

    fn data(&self, p: &Palette, s: &Settings, cx: &mut Context<Self>) -> Div {
        let app = self.app.read(cx);
        let store_path = app.store_path.clone();
        let archived = app.data.archived_projects.clone();
        let backups = store_path.parent().map(|d| d.join("Backups")).unwrap_or_default();
        let last = util::last_backup(&backups);
        let button = |id: &'static str, label: &'static str| Button::new(id).small().rounded(px(999.)).px(px(12.)).label(label);
        let reveal = store_path.clone();
        let shown = backups.clone();
        let file = v_flex()
            .child("Data file")
            .child(div().text_size(px(12.)).text_color(p.muted).child(store_path.display().to_string()));
        v_flex()
            .gap(px(10.))
            .child(settings_group(p, vec![
                settings_row(
                    file,
                    button("show-file", "Show in File Explorer").outline().on_click(move |_, _, _| {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", reveal.display())).spawn();
                    }),
                )
                .into_any_element(),
            ]))
            .child(Self::title(p, "Backups"))
            .child(settings_group(p, vec![
                self.switch(
                    p,
                    "auto-backup",
                    "Back up automatically every day",
                    Some("Backups are JSON exports kept next to your data. The newest 14 are kept."),
                    s.auto_backup,
                    |s, v| s.auto_backup = v,
                ),
                self.row(
                    p,
                    "Last backup",
                    None,
                    h_flex()
                        .gap(px(8.))
                        .child(div().text_size(px(12.)).text_color(p.muted).child(last.unwrap_or_else(|| "Never".into())))
                        .child(button("show-backups", "Show Backups").outline().on_click(move |_, _, _| {
                            let _ = std::fs::create_dir_all(&shown);
                            let _ = std::process::Command::new("explorer").arg(&shown).spawn();
                        }))
                        .child(button("backup-now", "Back Up Now").primary().on_click(cx.listener(|this, _, _, cx| {
                            let ok = this.app.update(cx, |app, cx| {
                                let done = util::backup_now(&app.store, &app.store_path);
                                match &done {
                                    Ok(path) => app.info(format!("Backed up to {}", path.display()), cx),
                                    Err(e) => app.error(e.clone(), cx),
                                }
                                done.is_ok()
                            });
                            if ok {
                                cx.notify();
                            }
                        }))),
                ),
            ]))
            .child(Self::title(p, "Move your data"))
            .child(settings_group(p, vec![self.row(
                p,
                "Import or export",
                Some("Move your data to another computer or keep a copy anywhere. The file is the same JSON the Mac app reads."),
                h_flex()
                    .gap(px(8.))
                    .child(button("import", "Import…").outline().on_click(cx.listener(|this, _, _, cx| this.on_main(cx, |app, window, cx| app.import(window, cx)))))
                    .child(button("export-all", "Export…").outline().on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, |app, cx| app.export(None, cx));
                    }))),
            )]))
            .when(!archived.is_empty(), |d| {
                d.child(Self::title(p, "Archived projects")).child(settings_group(
                    p,
                    archived
                        .into_iter()
                        .map(|project| {
                            let (restore, delete) = (project.clone(), project.clone());
                            settings_row(
                                line(project.name.clone()),
                                h_flex()
                                    .gap(px(8.))
                                    .child(Button::new(eid("restore-project", &project.id)).xsmall().outline().rounded(px(999.)).label("Restore").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            let id = restore.id.clone();
                                            this.app.update(cx, |app, cx| app.exec(cx, |s| s.set_project_archived(id, false)));
                                        }),
                                    ))
                                    .child(Button::new(eid("delete-archived", &project.id)).xsmall().danger().rounded(px(999.)).label("Delete…").on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            let (id, name) = (delete.id.clone(), delete.name.clone());
                                            this.on_main(cx, move |app, window, cx| dialogs::open_delete_project(app, id, name, window, cx));
                                        }),
                                    )),
                            )
                            .into_any_element()
                        })
                        .collect(),
                ))
            })
    }

    fn icon_pane(&self, p: &Palette, s: &Settings, cx: &mut Context<Self>) -> Div {
        let dark = s.app_icon_dark;
        let current = s.app_icon;
        let tiles = AppIconStyle::ALL.into_iter().map(|style| {
            let on = style == current;
            v_flex()
                .id(eid("app-icon", style.title()))
                .w(px(84.))
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(
                    div()
                        .p(px(4.))
                        .rounded(px(14.))
                        .border_2()
                        .border_color(if on { p.accent } else { transparent_black() })
                        .child(img(app_icon::image(style, dark, 112)).size(px(52.))),
                )
                .child(div().text_size(px(12.)).text_color(if on { p.text } else { p.muted }).child(style.title()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |s| s.app_icon = style);
                    this.apply_icon(cx);
                }))
        });
        let look = {
            let items: Vec<(&'static str, bool, Rc<dyn Fn(&mut App)>)> = [("Light", false), ("Dark", true)]
                .into_iter()
                .map(|(label, value)| {
                    let view = cx.entity().downgrade();
                    let pick: Rc<dyn Fn(&mut App)> = Rc::new(move |cx: &mut App| {
                        let _ = view.update(cx, |this, cx| {
                            this.change(cx, |s| s.app_icon_dark = value);
                            this.apply_icon(cx);
                            cx.notify();
                        });
                    });
                    (label, dark == value, pick)
                })
                .collect();
            segmented(p, "icon-look", items)
        };
        v_flex()
            .gap(px(10.))
            .child(settings_group(p, vec![self.row(p, "Look", Some("A white or a black tile, the same in light and dark mode."), look)]))
            .child(Self::title(p, "App icon"))
            .child(settings_group(p, vec![div().id("app-icon-grid").p(px(14.)).flex().flex_wrap().gap(px(10.)).children(tiles).into_any_element()]))
            .child(Self::note(p, "The title bar and taskbar icon change right away."))
    }

    /// The chosen icon on every window, once this click is handled (a window can't be updated
    /// from inside its own event).
    fn apply_icon(&self, cx: &mut App) {
        let s = self.settings(cx);
        let (style, dark) = (s.app_icon, s.app_icon_dark);
        cx.defer(move |cx| {
            for handle in cx.windows() {
                let _ = handle.update(cx, |_, window, _| app_icon::apply(window, style, dark));
            }
        });
    }

    fn results(&self, p: &Palette, query: &str, cx: &mut Context<Self>) -> Div {
        let found = search(query);
        let rows: Vec<AnyElement> = found
            .into_iter()
            .enumerate()
            .map(|(i, (pane, title, place))| {
                let shown: SharedString = if title.is_empty() { format!("{} Settings", pane.title()).into() } else { title.into() };
                h_flex()
                    .id(("setting-hit", i))
                    .px(px(16.))
                    .py(px(10.))
                    .gap(px(12.))
                    .cursor_pointer()
                    .hover(|d| d.bg(p.text.opacity(0.05)))
                    .child(icon(pane_icon(pane), 15., p.muted))
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().font_weight(FontWeight::MEDIUM).child(shown))
                            .when(!place.is_empty(), |d| d.child(div().text_size(px(12.)).text_color(p.muted).child(place))),
                    )
                    .child(icon(Lucide::ChevronRight, 14., p.muted))
                    .on_click(cx.listener(move |this, _, window, cx| this.reveal(pane, title, window, cx)))
                    .into_any_element()
            })
            .collect();
        if rows.is_empty() {
            return v_flex().child(Self::note(p, "No settings match."));
        }
        v_flex().child(settings_group(p, rows))
    }
}

fn pane_icon(pane: SettingsTab) -> Lucide {
    match pane {
        SettingsTab::General => Lucide::Settings,
        SettingsTab::Appearance => Lucide::Palette,
        SettingsTab::Sidebar => Lucide::PanelLeft,
        SettingsTab::Board => Lucide::Columns3,
        SettingsTab::Data => Lucide::HardDrive,
        SettingsTab::Icon => Lucide::Image,
    }
}

/// Close as the Mac's red dot; minimize and maximize stay gray, as in a Mac Settings window.
fn traffic_lights(window: &Window) -> impl IntoElement {
    let active = window.is_window_active();
    let gray = |id: &'static str| div().id(id).size(px(12.)).rounded_full().bg(rgb(0xC8C8CC)).border_1().border_color(rgb(0xB4B4B8)).opacity(0.7);
    h_flex()
        .group("settings-lights")
        .gap(px(8.))
        .child(
            div()
                .id("settings-close")
                .size(px(12.))
                .rounded_full()
                .bg(if active { rgb(0xFF5F57) } else { rgb(0xC8C8CC) })
                .border_1()
                .border_color(if active { rgb(0xE0443E) } else { rgb(0xB4B4B8) })
                .flex()
                .items_center()
                .justify_center()
                .window_control_area(WindowControlArea::Close)
                .child(div().opacity(0.).group_hover("settings-lights", |s| s.opacity(1.)).child(icon(Lucide::X, 8., hsla(0., 0., 0., 0.55)))),
        )
        .child(gray("settings-min"))
        .child(gray("settings-max"))
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.settings(cx).clone();
        // The main window sets the styles when it draws, which can come after this window: a new
        // pick shows here at once.
        crate::theme::set_styles(s.light_style == LightStyle::Soft, s.dark_style == DarkStyle::Soft);
        let p = Palette::of(cx);
        let query = self.search.read(cx).value().trim().to_string();
        let current = s.settings_tab;

        let side = v_flex()
            .w(px(SIDE))
            .flex_shrink_0()
            .h_full()
            .bg(p.text.opacity(if p.dark { 0.05 } else { 0.035 }))
            .border_r_1()
            .border_color(p.card_border)
            .child(
                h_flex()
                    .h(px(40.))
                    .flex_shrink_0()
                    .px(px(14.))
                    .child(traffic_lights(window))
                    .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag)),
            )
            .child(
                div().px(px(10.)).pb(px(8.)).child(
                    Input::new(&self.search).small().prefix(icon(Lucide::Search, 13., p.muted)).cleanable(true),
                ),
            )
            .child(v_flex().px(px(10.)).gap(px(2.)).children(SettingsTab::ALL.into_iter().enumerate().map(|(i, pane)| {
                let on = pane == current && query.is_empty();
                h_flex()
                    .id(("settings-tab", i))
                    .h(px(30.))
                    .px(px(8.))
                    .gap(px(8.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .when(on, |d| d.bg(p.accent).text_color(white()))
                    .when(!on, |d| d.text_color(p.text).hover(|d| d.bg(p.text.opacity(0.06))))
                    .child(icon(pane_icon(pane), 15., if on { white() } else { p.accent }))
                    .child(pane.title())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.search.update(cx, |s, cx| s.set_value("", window, cx));
                        this.open_pane(pane, cx);
                    }))
            })));

        let (heading, body) = if query.is_empty() {
            let body = match current {
                SettingsTab::General => self.general(&p, &s),
                SettingsTab::Appearance => self.appearance(&p, &s),
                SettingsTab::Sidebar => self.sidebar(&p, &s),
                SettingsTab::Board => self.board(&p, &s),
                SettingsTab::Data => self.data(&p, &s, cx),
                SettingsTab::Icon => self.icon_pane(&p, &s, cx),
            };
            (current.title(), body)
        } else {
            ("Search results", self.results(&p, &query, cx))
        };
        // The title sits on the page itself: no bar, no rule. Its strip moves the window.
        let page = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                h_flex()
                    .h(px(40.))
                    .flex_shrink_0()
                    .px(px(22.))
                    .justify_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(heading)),
            )
            .child(div().id("settings-page").flex_1().min_h_0().overflow_y_scroll().px(px(22.)).pb(px(20.)).child(body));

        h_flex()
            .size_full()
            .bg(p.page)
            .text_color(p.text)
            .text_size(px(13.))
            // Ctrl+F: the search field.
            .track_focus(&self.focus)
            // Ctrl+F: the search field. Esc: closes the window.
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.modifiers.control && e.keystroke.key == "f" {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                    cx.stop_propagation();
                } else if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.remove_window();
                }
            }))
            .child(side)
            .child(page)
    }
}

/// Opens the Settings window, or brings it forward when it is already open.
pub fn open(app: &mut OpenBoard, pane: Option<SettingsTab>, window: &mut Window, cx: &mut Context<OpenBoard>) {
    if let Some(pane) = pane {
        app.settings.settings_tab = pane;
    }
    if let Some(handle) = app.settings_window
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return;
    }
    let entity = cx.entity();
    let main = window.window_handle();
    let (icon_style, icon_dark) = (app.settings.app_icon, app.settings.app_icon_dark);
    let bounds = Bounds::centered(None, size(px(820.), px(600.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("OpenBoard Settings".into()), appears_transparent: true, ..Default::default() }),
        window_min_size: Some(size(px(640.), px(420.))),
        app_id: Some("OpenBoard".into()),
        ..Default::default()
    };
    // Opened once this update is over: the new window's first render reads the main window's state.
    cx.defer(move |cx| {
    let owner = entity.clone();
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        app_icon::apply(window, icon_style, icon_dark);
        cx.new(|cx| {
            let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
            let subscriptions = vec![
                cx.observe(&entity, |_, _, cx| cx.notify()),
                cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        cx.notify();
                    }
                }),
            ];
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            SettingsView { app: entity.clone(), main, search, weak: cx.entity().downgrade(), dragging: None, revealed: None, focus, _subscriptions: subscriptions }
        })
    });
    owner.update(cx, |app, cx| match opened {
        Ok((handle, _)) => app.settings_window = Some(handle),
        Err(e) => app.error(e.to_string(), cx),
    });
    });
}

/// A slider with a notch per value, like the Mac's: ticks (every other one taller) and a light
/// upright thumb. A click or a drag along it sets the value.
#[allow(clippy::too_many_arguments)]
fn notched(view: WeakEntity<SettingsView>, key: &'static str, p: &Palette, value: f32, min: f32, max: f32, enabled: bool, dragging: bool, set: fn(&mut Settings, f32)) -> impl IntoElement {
    let tick = p.text.opacity(if p.dark { 0.32 } else { 0.28 });
    let (thumb, edge) = if p.dark { (hsla(0., 0., 0.68, 1.), black().opacity(0.35)) } else { (white(), black().opacity(0.2)) };
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let pad = px(6.);
            let (x0, w) = (b.left() + pad, b.size.width - pad * 2.);
            let mid = b.center().y;
            let x_of = |v: f32| x0 + w * ((v - min) / (max - min));
            let steps = (max - min).round() as usize;
            for i in 0..=steps {
                let h = if i % 2 == 0 { px(10.) } else { px(6.) };
                let x = x_of(min + i as f32).round();
                window.paint_quad(fill(Bounds::new(point(x, (mid - h / 2.).round()), size(px(1.), h)), tick));
            }
            let tx = x_of(value).round();
            window.paint_quad(quad(Bounds::new(point(tx - px(4.), mid - px(10.)), size(px(8.), px(20.))), px(4.), thumb, px(0.5), edge, BorderStyle::Solid));
            if !enabled {
                return;
            }
            let pick = move |x: Pixels| (min + ((x - x0) / w).clamp(0., 1.) * (max - min)).round();
            let v = view.clone();
            window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && b.contains(&e.position) {
                    let n = pick(e.position.x);
                    let _ = v.update(cx, |this, cx| {
                        this.dragging = Some(key);
                        this.change(cx, |s| set(s, n));
                        cx.notify();
                    });
                }
            });
            if dragging {
                let v = view.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && e.pressed_button == Some(MouseButton::Left) {
                        let n = pick(e.position.x);
                        let _ = v.update(cx, |this, cx| this.change(cx, |s| set(s, n)));
                    }
                });
                let v = view.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        let _ = v.update(cx, |this, cx| {
                            this.dragging = None;
                            cx.notify();
                        });
                    }
                });
            }
        },
    )
    .flex_1()
    .h(px(24.))
}
