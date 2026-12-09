//! The app's look in one place: the palette (design tokens), the project and label colors, and
//! small drawn parts (project badge, status ring, priority bars, type icon, chips). Restyling the
//! app starts here.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use openboard_core::{Priority, Project, TaskKind, TaskStatus};

// ----- Palette -----

/// Every color the app's own surfaces use, for light and dark.
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Under the window's theme gradient.
    pub base: Hsla,
    /// The page card and the task panel.
    pub page: Hsla,
    /// Cards on a page (Home, Overview, Modules, Labels).
    pub card: Hsla,
    pub card_border: Hsla,
    /// Board lanes and project tiles.
    pub lane: Hsla,
    /// Work item cards on the board.
    pub task_card: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub faint: Hsla,
    pub accent: Hsla,
    pub danger: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub nav_hover: Hsla,
    pub chip_border: Hsla,
    pub progress_back: Hsla,
    /// The darker capsules in the sidebar: search and the project group.
    pub search_bg: Hsla,
    pub search_text: Hsla,
    /// The project's theme color, which tints the glass of selected sidebar rows.
    pub tint: Option<Hsla>,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let c = |v: u32| -> Hsla { rgb(v).into() };
        let white = |a: f32| hsla(0., 0., 1., a);
        let black = |a: f32| hsla(0., 0., 0., a);
        if dark {
            Palette {
                dark,
                base: c(0x1C1C20),
                page: c(0x202024),
                card: c(0x2C2C32),
                card_border: c(0x3C3C44),
                lane: c(0x28282E),
                task_card: c(0x36363C),
                text: c(0xECECF0),
                muted: c(0x9A9AA4),
                faint: c(0x6A6A74),
                accent: c(0x2F8CFF),
                danger: c(0xFF5A50),
                // Hover darkens in dark mode: white text stays readable on it.
                hover: black(0.22),
                selected: white(0.14),
                nav_hover: black(0.22),
                chip_border: c(0x46464E),
                progress_back: c(0x3C3C44),
                search_bg: black(0.3),
                search_text: c(0xB4B4BE),
                tint: None,
            }
        } else {
            Palette {
                dark,
                base: c(0xF4F3F8),
                page: c(0xFAFAFC),
                card: c(0xFFFFFF),
                card_border: c(0xE2E2E8),
                lane: c(0xEEEEF3),
                task_card: c(0xFFFFFF),
                text: c(0x1D1D22),
                muted: c(0x76767F),
                faint: c(0xA6A6AE),
                accent: c(0x0067C0),
                danger: c(0xDC3C32),
                hover: black(0.04),
                selected: black(0.08),
                nav_hover: white(0.35),
                chip_border: c(0xDADAE0),
                progress_back: c(0xE1E1E6),
                search_bg: hsla(240. / 360., 0.08, 0.12, 0.12),
                search_text: c(0x3A3A42),
                tint: None,
            }
        }
    }

    pub fn of(cx: &App) -> Self {
        Palette::new(cx.theme().is_dark())
    }
}

/// The sidebar's colors for a project's theme mode: Light or Dark whatever the app's appearance,
/// Auto follows it. The window background and the theme editor use them too, as on the Mac.
pub fn sidebar_palette(project: Option<&Project>, cx: &App) -> Palette {
    let mut palette = match project.map(|p| p.theme_mode) {
        Some(openboard_core::ThemeMode::Light) => Palette::new(false),
        Some(openboard_core::ThemeMode::Dark) => Palette::new(true),
        _ => Palette::of(cx),
    };
    palette.tint = project.map(project_color);
    palette
}

/// A project color as a tile: lighter at the top, like the Mac app's icons.
pub fn project_gradient(color: Hsla) -> Background {
    linear_gradient(180., linear_color_stop(mix(color, white(), 0.28), 0.), linear_color_stop(color, 1.))
}

/// An item count. `accent` for the page's total (blue), else gray (lanes).
pub fn count_badge(palette: &Palette, count: usize, accent: bool) -> Div {
    let (bg, fg) = if accent {
        (palette.accent.opacity(if palette.dark { 0.24 } else { 0.13 }), palette.accent)
    } else {
        (palette.muted.opacity(if palette.dark { 0.24 } else { 0.16 }), palette.muted)
    };
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .h(px(20.))
        .min_w(px(22.))
        .px(px(7.))
        .rounded_full()
        .bg(bg)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(count.to_string())
}

/// Three dots, set wider apart than the icon font's ellipsis.
pub fn ellipsis(color: Hsla) -> Div {
    let dot = || div().size(px(3.5)).rounded_full().bg(color);
    div().flex().items_center().gap(px(3.)).child(dot()).child(dot()).child(dot())
}

/// A large plus of two 2 px bars, as thick as the sidebar's.
pub fn thin_plus(size: f32, color: Hsla) -> Div {
    let t = 2.;
    div()
        .relative()
        .size(px(size))
        .child(div().absolute().left(px((size - t) / 2.)).top_0().w(px(t)).h(px(size)).rounded_full().bg(color))
        .child(div().absolute().top(px((size - t) / 2.)).left_0().h(px(t)).w(px(size)).rounded_full().bg(color))
}

/// A dashed rounded outline filling its parent (which must be `relative`): longer dashes and gaps
/// than GPUI's own dashed border.
pub fn dashed_outline(color: Hsla, radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let inset = px(0.75);
            let (l, t) = (bounds.left() + inset, bounds.top() + inset);
            let (r, b) = (bounds.right() - inset, bounds.bottom() - inset);
            let k = px(radius);
            let mut path = PathBuilder::stroke(px(1.3)).dash_array(&[px(7.), px(6.)]);
            path.move_to(point(l + k, t));
            path.line_to(point(r - k, t));
            path.arc_to(point(k, k), px(0.), false, true, point(r, t + k));
            path.line_to(point(r, b - k));
            path.arc_to(point(k, k), px(0.), false, true, point(r - k, b));
            path.line_to(point(l + k, b));
            path.arc_to(point(k, k), px(0.), false, true, point(l, b - k));
            path.line_to(point(l, t + k));
            path.arc_to(point(k, k), px(0.), false, true, point(l + k, t));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

// ----- Colors -----

pub const COLOR_NAMES: [&str; 13] = [
    "red", "orange", "yellow", "green", "mint", "teal", "cyan", "blue", "indigo", "purple", "pink", "brown", "gray",
];

fn rgb8(r: u8, g: u8, b: u8) -> Hsla {
    Rgba { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }.into()
}

/// The macOS system colors the original app uses for labels and projects.
pub fn named_color(name: &str) -> Hsla {
    match name.trim().to_ascii_lowercase().as_str() {
        "red" => rgb8(255, 59, 48),
        "orange" => rgb8(255, 149, 0),
        "yellow" => rgb8(242, 190, 0),
        "green" => rgb8(52, 199, 89),
        "mint" => rgb8(0, 199, 190),
        "teal" => rgb8(48, 176, 199),
        "cyan" => rgb8(50, 173, 230),
        "blue" => rgb8(0, 122, 255),
        "indigo" => rgb8(88, 86, 214),
        "purple" => rgb8(175, 82, 222),
        "pink" => rgb8(255, 45, 85),
        "brown" => rgb8(162, 132, 94),
        other => hex(other).unwrap_or_else(|| rgb8(142, 142, 147)),
    }
}

pub fn hex(value: &str) -> Option<Hsla> {
    let v = value.trim().trim_start_matches('#');
    if v.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(v, 16).ok()?;
    Some(rgb(n).into())
}

pub fn to_hex(c: Hsla) -> String {
    let c = c.to_rgb();
    let b = |x: f32| (x * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02X}{:02X}{:02X}", b(c.r), b(c.g), b(c.b))
}

/// `a` blended toward `b` by `t` (0 to 1), in RGB.
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let l = |x: f32, y: f32| x + (y - x) * t;
    Rgba { r: l(a.r, b.r), g: l(a.g, b.g), b: l(a.b, b.b), a: l(a.a, b.a) }.into()
}

pub fn project_color(p: &Project) -> Hsla {
    p.theme_colors.first().and_then(|c| hex(c)).unwrap_or_else(|| named_color(&p.color))
}

/// Up to three colors for the window's background: the project theme, or its color when the theme
/// has none that reads as a color. Never empty.
pub fn theme_colors(p: Option<&Project>) -> Vec<Hsla> {
    match p {
        Some(p) => {
            let colors: Vec<Hsla> = p.theme_colors.iter().filter_map(|c| hex(c)).collect();
            if colors.is_empty() { vec![named_color(&p.color)] } else { colors }
        }
        None => vec![rgb8(150, 140, 230)],
    }
}

fn theme_amount(palette: &Palette, project: Option<&Project>) -> f32 {
    let intensity = theme_intensity(project);
    if palette.dark { 0.25 + 0.4 * intensity } else { 0.25 + 0.55 * intensity }
}

fn theme_intensity(project: Option<&Project>) -> f32 {
    project.map(|p| p.theme_intensity).unwrap_or(40).clamp(0, 100) as f32 / 100.0
}

/// How solid the window background is, from the theme's transparency slider: at 0 the blurred
/// desktop shows through a light tint (glass), at 100 it is opaque. Same curve as the Mac app: an
/// opaque base at 92 % of the intensity under the color gradient.
pub fn theme_alpha(palette: &Palette, project: Option<&Project>) -> f32 {
    let intensity = theme_intensity(project);
    let tint = (0.25 + 0.55 * intensity) * if palette.dark { 0.8 } else { 1.0 };
    (1.0 - (1.0 - 0.92 * intensity) * (1.0 - tint)).clamp(0.0, 1.0)
}

/// The window background: the theme colors as a soft diagonal gradient over the base color, as
/// solid as the theme's transparency says. With three colors the first two fill the first half;
/// `third_color_layer` brings in the third.
pub fn background(palette: &Palette, project: Option<&Project>) -> Background {
    let colors = theme_colors(project);
    let amount = theme_amount(palette, project);
    let alpha = theme_alpha(palette, project);
    let first = colors[0];
    let (second, end) = match colors.len() {
        1 => (first, 1.),
        2 => (colors[1], 1.),
        _ => (colors[1], 0.5),
    };
    linear_gradient(
        135.,
        linear_color_stop(mix(palette.base, first, amount).opacity(alpha), 0.),
        linear_color_stop(mix(palette.base, second, amount).opacity(alpha), end),
    )
}

/// GPUI gradients have two stops, so a three-color theme lays its third color over the second
/// half of the background: clear at the middle, full at the far corner.
pub fn third_color_layer(palette: &Palette, project: Option<&Project>) -> Option<Background> {
    let colors = theme_colors(project);
    let third = *colors.get(2)?;
    let color = mix(palette.base, third, theme_amount(palette, project)).opacity(theme_alpha(palette, project));
    Some(linear_gradient(135., linear_color_stop(color.opacity(0.), 0.5), linear_color_stop(color, 1.)))
}

// ----- Type -----

/// San Francisco: embedded in local builds that have it in fonts/ (see build.rs), else installed on
/// the machine. `None` keeps the system UI font. Apple's license doesn't let us publish the files.
pub fn ui_font(cx: &App) -> Option<SharedString> {
    if cfg!(sf_font) {
        return Some("SF Pro Text".into());
    }
    let installed = cx.text_system().all_font_names();
    ["SF Pro Text", "SF Pro", "SF Pro Display"]
        .into_iter()
        .find(|family| installed.iter().any(|name| name == family))
        .map(SharedString::from)
}

// ----- Projects -----

/// The icons the project form offers: the Mac app's SF Symbol name (what the store keeps, so both
/// apps show the same icon) and the Lucide line icon drawn here.
pub const PROJECT_ICONS: &[(&str, Lucide)] = &[
    ("star.fill", Lucide::Star),
    ("bookmark.fill", Lucide::Bookmark),
    ("heart.fill", Lucide::Heart),
    ("flag.fill", Lucide::Flag),
    ("bolt.fill", Lucide::Zap),
    ("bell.fill", Lucide::Bell),
    ("lightbulb.fill", Lucide::Lightbulb),
    ("square.grid.2x2.fill", Lucide::LayoutGrid),
    ("square.stack.3d.up.fill", Lucide::Layers),
    ("cylinder.split.1x2.fill", Lucide::Database),
    ("tray.fill", Lucide::Inbox),
    ("folder.fill", Lucide::Folder),
    ("calendar", Lucide::Calendar),
    ("envelope.fill", Lucide::Mail),
    ("checkmark.square.fill", Lucide::SquareCheck),
    ("doc.fill", Lucide::FileText),
    ("book.fill", Lucide::Book),
    ("ellipsis.bubble.fill", Lucide::MessageCircle),
    ("person.2.fill", Lucide::Users),
    ("apple.terminal.fill", Lucide::Terminal),
    ("wrench.and.screwdriver.fill", Lucide::Wrench),
    ("hammer.fill", Lucide::Hammer),
    ("moon.fill", Lucide::Moon),
    ("sun.max.fill", Lucide::Sun),
    ("globe.americas.fill", Lucide::Earth),
    ("globe", Lucide::Globe),
    ("leaf.fill", Lucide::Leaf),
    ("cloud.fill", Lucide::Cloud),
    ("pawprint.fill", Lucide::PawPrint),
    ("basket.fill", Lucide::ShoppingBasket),
    ("gift.fill", Lucide::Gift),
    ("bed.double.fill", Lucide::Bed),
    ("fork.knife", Lucide::Utensils),
    ("dumbbell.fill", Lucide::Dumbbell),
    ("airplane", Lucide::Plane),
    ("music.note", Lucide::Music),
    ("paintpalette.fill", Lucide::Palette),
    ("video.fill", Lucide::Video),
    ("chevron.left.forwardslash.chevron.right", Lucide::Code),
    ("house.fill", Lucide::House),
    ("briefcase.fill", Lucide::Briefcase),
    ("cart.fill", Lucide::ShoppingCart),
    ("camera.fill", Lucide::Camera),
    ("gamecontroller.fill", Lucide::Gamepad2),
    ("graduationcap.fill", Lucide::GraduationCap),
    ("sparkles", Lucide::Sparkles),
    ("chart.bar.fill", Lucide::ChartColumn),
    ("paintbrush.fill", Lucide::Paintbrush),
    ("building.2.fill", Lucide::Building2),
    ("car.fill", Lucide::Car),
    ("brain.head.profile", Lucide::Brain),
    ("flame.fill", Lucide::Flame),
    ("tag.fill", Lucide::Tag),
    ("key.fill", Lucide::Key),
    ("lock.fill", Lucide::Lock),
    ("mappin", Lucide::MapPin),
    ("cup.and.saucer.fill", Lucide::Coffee),
    ("scissors", Lucide::Scissors),
    ("wand.and.stars", Lucide::WandSparkles),
    ("puzzlepiece.fill", Lucide::Puzzle),
    ("trophy.fill", Lucide::Trophy),
    ("target", Lucide::Target),
    ("laptopcomputer", Lucide::Laptop),
    ("iphone", Lucide::Smartphone),
    ("headphones", Lucide::Headphones),
    ("film.fill", Lucide::Film),
    ("photo.fill", Lucide::Image),
    ("newspaper.fill", Lucide::Newspaper),
    ("stethoscope", Lucide::Stethoscope),
    ("pills.fill", Lucide::Pill),
    ("dollarsign.circle.fill", Lucide::CircleDollarSign),
    ("creditcard.fill", Lucide::CreditCard),
    ("banknote.fill", Lucide::Banknote),
    ("chart.pie.fill", Lucide::ChartPie),
    ("link", Lucide::Link),
    ("server.rack", Lucide::Server),
    ("cpu.fill", Lucide::Cpu),
    ("antenna.radiowaves.left.and.right", Lucide::Radio),
    ("network", Lucide::Network),
    ("shield.fill", Lucide::Shield),
    ("eye.fill", Lucide::Eye),
    ("hand.raised.fill", Lucide::Hand),
    ("atom", Lucide::Atom),
    ("flask.fill", Lucide::FlaskConical),
    ("tree.fill", Lucide::TreePine),
    ("mountain.2.fill", Lucide::Mountain),
    ("snowflake", Lucide::Snowflake),
    ("drop.fill", Lucide::Droplet),
    ("bicycle", Lucide::Bike),
    ("sailboat.fill", Lucide::Sailboat),
    ("tram.fill", Lucide::TramFront),
    ("shippingbox.fill", Lucide::Package),
    ("list.bullet.clipboard.fill", Lucide::ClipboardList),
    ("pencil", Lucide::Pencil),
    ("note.text", Lucide::StickyNote),
    ("phone.fill", Lucide::Phone),
    ("circle.fill", Lucide::Circle),
    ("triangle.fill", Lucide::Triangle),
];

/// The project's icon as a Lucide line icon: any SF Symbol name in `PROJECT_ICONS` (outline names
/// too), and the emoji the old picker offered. `None` falls back to the name's first letter.
pub fn project_lucide(p: &Project) -> Option<Lucide> {
    project_lucide_name(&p.icon)
}

/// `project_lucide` for an icon name on its own.
pub fn project_lucide_name(name: &str) -> Option<Lucide> {
    let name = name.trim();
    let base = name.strip_suffix(".fill").unwrap_or(name);
    if let Some((_, lucide)) = PROJECT_ICONS.iter().find(|(sf, _)| *sf == name || sf.strip_suffix(".fill") == Some(base)) {
        return Some(*lucide);
    }
    Some(match name {
        "book.closed" | "books.vertical" | "📖" => Lucide::BookOpen,
        "wrench" | "🔨" => Lucide::Hammer,
        "🌐" => Lucide::Globe,
        "🏠" => Lucide::House,
        "⭐" => Lucide::Star,
        "❤️" => Lucide::Heart,
        "📁" => Lucide::Folder,
        "cart" | "🛒" => Lucide::ShoppingCart,
        "✈️" => Lucide::Plane,
        "🎵" => Lucide::Music,
        "🍃" => Lucide::Leaf,
        "💼" => Lucide::Briefcase,
        "graduationcap" | "🎓" => Lucide::GraduationCap,
        "paintpalette" | "🎨" => Lucide::Palette,
        "📷" => Lucide::Camera,
        "gamecontroller" | "🎮" => Lucide::Gamepad2,
        "bolt" | "⚡" => Lucide::Zap,
        "🚩" => Lucide::Flag,
        "doc.text" | "doc" | "📄" => Lucide::FileText,
        "🔗" => Lucide::Link,
        _ => return None,
    })
}

/// The project's icon drawn in `color`, or its first letter.
pub fn project_icon(p: &Project, size: f32, color: Hsla) -> AnyElement {
    match project_lucide(p) {
        Some(lucide) => icon(lucide, size, color).into_any_element(),
        None => div()
            .text_size(px(size * 0.9))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(p.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "•".into()))
            .into_any_element(),
    }
}

/// The project's icon in white on its color tile.
pub fn project_badge(p: &Project, size: f32) -> Div {
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(px(size * 0.28))
        .bg(project_gradient(project_color(p)))
        .shadow_xs()
        .flex()
        .items_center()
        .justify_center()
        .child(project_icon(p, (size * 0.62).round(), white()))
}

// ----- Status, priority, type -----

pub const BOARD_STATUSES: [TaskStatus; 3] = [TaskStatus::Todo, TaskStatus::Doing, TaskStatus::Done];
pub const PRIORITIES: [Priority; 5] =
    [Priority::NoPriority, Priority::Low, Priority::Medium, Priority::High, Priority::Urgent];
pub const KINDS: [TaskKind; 4] = [TaskKind::Task, TaskKind::Bug, TaskKind::Feature, TaskKind::Improvement];

pub fn status_color(status: TaskStatus) -> Hsla {
    match status {
        TaskStatus::Backlog => rgb8(150, 150, 150),
        TaskStatus::Todo => rgb8(120, 120, 120),
        TaskStatus::Doing => rgb8(255, 149, 0),
        TaskStatus::Done => rgb8(52, 199, 89),
    }
}

pub fn status_name(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Backlog => "Backlog",
        TaskStatus::Todo => "To Do",
        TaskStatus::Doing => "In Progress",
        TaskStatus::Done => "Done",
    }
}

/// The lane state ring: dashed for Backlog, empty for To Do, left half solid for In Progress, a green disc with a check for Done.
pub fn status_icon(status: TaskStatus, size: f32) -> impl IntoElement {
    let color = status_color(status);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let c = bounds.center();
            let r = px(size * 0.40);
            let circle = |builder: &mut PathBuilder, r: Pixels| {
                builder.move_to(point(c.x, c.y - r));
                builder.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y + r));
                builder.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y - r));
                builder.close();
            };
            match status {
                TaskStatus::Backlog | TaskStatus::Todo | TaskStatus::Doing => {
                    let mut ring = PathBuilder::stroke(px(2.0));
                    if status == TaskStatus::Backlog {
                        ring = ring.dash_array(&[px(2.4), px(2.2)]);
                    }
                    circle(&mut ring, r);
                    if let Ok(path) = ring.build() {
                        window.paint_path(path, color);
                    }
                    if status == TaskStatus::Doing {
                        // The left half, solid up to the ring.
                        let mut pie = PathBuilder::fill();
                        pie.move_to(point(c.x, c.y - r));
                        pie.arc_to(point(r, r), px(0.), false, false, point(c.x, c.y + r));
                        pie.close();
                        if let Ok(path) = pie.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                TaskStatus::Done => {
                    let mut disc = PathBuilder::fill();
                    circle(&mut disc, r + px(0.7));
                    if let Ok(path) = disc.build() {
                        window.paint_path(path, color);
                    }
                    let s = r * 0.5;
                    let mut check = PathBuilder::stroke(px(1.6));
                    check.move_to(point(c.x - s, c.y));
                    check.line_to(point(c.x - s * 0.2, c.y + s * 0.75));
                    check.line_to(point(c.x + s, c.y - s * 0.7));
                    if let Ok(path) = check.build() {
                        window.paint_path(path, white());
                    }
                }
            }
        },
    )
    .flex_shrink_0()
    .size(px(size))
}

pub fn priority_color(p: Priority) -> Hsla {
    match p {
        Priority::NoPriority => rgb8(150, 150, 150),
        Priority::Low => rgb8(0, 122, 255),
        Priority::Medium => rgb8(242, 190, 0),
        Priority::High => rgb8(255, 149, 0),
        Priority::Urgent => rgb8(255, 59, 48),
    }
}

pub fn priority_name(p: Priority) -> &'static str {
    match p {
        Priority::NoPriority => "No priority",
        Priority::Low => "Low",
        Priority::Medium => "Medium",
        Priority::High => "High",
        Priority::Urgent => "Urgent",
    }
}

/// Signal bars, or a red "!" tile for Urgent.
pub fn priority_icon(p: Priority, palette: &Palette) -> Div {
    if p == Priority::Urgent {
        // A red tile with the mark cut out of it: a stem and a round dot well apart, in white on a
        // light theme and black on a dark one.
        let hole = if palette.dark { black() } else { white() };
        let size = 15.;
        return div()
            .flex_shrink_0()
            .relative()
            .size(px(size))
            .rounded(px(3.5))
            .bg(priority_color(p))
            // Stem and dot share one 3 px column on whole pixels, so they round to the same pixels
            // and line up exactly: stem rows 2–8, a 2 px gap, dot rows 10–13.
            .child(div().absolute().left(px(6.)).top(px(2.)).w(px(3.)).h(px(6.)).rounded(px(1.5)).bg(hole))
            .child(div().absolute().left(px(6.)).top(px(10.)).size(px(3.)).rounded_full().bg(hole));
    }
    let level = match p {
        Priority::Low => 1,
        Priority::Medium => 2,
        Priority::High => 3,
        _ => 0,
    };
    let dim = palette.faint.opacity(0.6);
    // Four bars, wide enough for their color to read at a glance.
    div().flex_shrink_0().w(px(16.)).h(px(14.)).flex().items_end().justify_center().gap(px(1.2)).pb(px(1.)).children((0..4).map(|i| {
        div()
            .w(px(3.))
            .h(px(4.0 + i as f32 * 2.6))
            .rounded(px(1.))
            .bg(if i < level { priority_color(p) } else { dim })
    }))
}

pub fn kind_name(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Task => "Task",
        TaskKind::Bug => "Bug",
        TaskKind::Feature => "Feature",
        TaskKind::Improvement => "Improvement",
    }
}

pub fn kind_color(kind: TaskKind) -> Hsla {
    match kind {
        TaskKind::Task => rgb8(0, 122, 255),
        TaskKind::Bug => rgb8(255, 59, 48),
        TaskKind::Feature => rgb8(175, 82, 222),
        TaskKind::Improvement => rgb8(52, 199, 89),
    }
}

pub fn kind_lucide(kind: TaskKind) -> Lucide {
    match kind {
        TaskKind::Task => Lucide::SquareCheckBig,
        TaskKind::Bug => Lucide::Bug,
        TaskKind::Feature => Lucide::Sparkles,
        TaskKind::Improvement => Lucide::CircleArrowUp,
    }
}

pub fn kind_icon(kind: TaskKind) -> Icon {
    Icon::new(kind_lucide(kind)).size(px(14.)).text_color(kind_color(kind))
}

// ----- Small parts -----

/// A Lucide icon at a given size and color.
pub fn icon(name: impl Into<Icon>, size: f32, color: Hsla) -> Icon {
    let icon: Icon = name.into();
    icon.size(px(size)).text_color(color)
}

pub fn ui_icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

/// A small bordered capsule: label chips, module, due date, counts.
pub fn chip(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(4.))
        .h(px(20.))
        .px(px(6.))
        .rounded(px(6.))
        .border_1()
        .border_color(palette.chip_border)
        .text_size(px(12.))
        .text_color(palette.muted)
}

/// A colored dot (labels, project dots).
pub fn dot(color: Hsla, size: f32) -> Div {
    div().flex_shrink_0().size(px(size)).rounded_full().bg(color)
}

/// A card surface on a page.
pub fn card(palette: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(16.))
        .rounded(px(12.))
        .bg(palette.card)
        .border_1()
        .border_color(palette.card_border)
}

pub fn progress_bar(palette: &Palette, done: usize, total: usize, color: Hsla) -> Div {
    let fraction = if total == 0 { 0.0 } else { done as f32 / total as f32 };
    div().w_full().h(px(6.)).rounded(px(3.)).bg(palette.progress_back).child(
        div().h_full().rounded(px(3.)).bg(color).w(relative(fraction)).when(fraction > 0.0, |d| d.min_w(px(6.))),
    )
}

pub fn percent(done: usize, total: usize) -> String {
    if total == 0 { "0%".into() } else { format!("{}%", done * 100 / total) }
}
