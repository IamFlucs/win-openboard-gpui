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
    /// Inside the chips on cards (labels, module, due date).
    pub chip_bg: Hsla,
    pub progress_back: Hsla,
    /// The darker capsules in the sidebar: search and the project group.
    pub search_bg: Hsla,
    pub search_text: Hsla,
    /// The project's theme color, which tints the glass of selected sidebar rows.
    pub tint: Option<Hsla>,
}

/// The style of each appearance (Settings → Appearance), read by every `Palette::new`.
static LIGHT_STANDARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DARK_STANDARD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets which style Light and Dark use: Soft (softer grays) or their extreme (Bright, Deep).
pub fn set_styles(light_standard: bool, dark_standard: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    LIGHT_STANDARD.store(light_standard, Relaxed);
    DARK_STANDARD.store(dark_standard, Relaxed);
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        use std::sync::atomic::Ordering::Relaxed;
        let mut palette = Self::darker_or_lighter(dark);
        let c = |v: u32| -> Hsla { rgb(v).into() };
        if dark && DARK_STANDARD.load(Relaxed) {
            // Dark › Soft: a mid gray page under dark cards.
            palette.base = c(0x2E2E33);
            palette.page = c(0x3A3A40);
            palette.card = c(0x45454C);
            palette.card_border = c(0x52525A);
            palette.lane = c(0x424249);
            palette.task_card = c(0x1F1F23);
            palette.chip_bg = c(0x2C2C31);
            palette.chip_border = c(0x3C3C44);
            palette.progress_back = c(0x4E4E56);
            palette.muted = c(0xA6A6B0);
            palette.faint = c(0x7C7C86);
        } else if !dark && LIGHT_STANDARD.load(Relaxed) {
            // Light › Soft: white cards on a softer gray page.
            palette.base = c(0xDCDBE1);
            palette.page = c(0xE6E5EB);
            palette.card_border = c(0xD4D3DB);
            palette.lane = c(0xDAD9E0);
            palette.chip_bg = c(0xEFEFF3);
            palette.chip_border = c(0xD0CFD7);
            palette.progress_back = c(0xD2D1D8);
            palette.muted = c(0x6C6C75);
            palette.faint = c(0x96969F);
        }
        palette
    }

    /// Dark › Deep and Light › Bright, the first looks.
    fn darker_or_lighter(dark: bool) -> Self {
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
                // Cards on the page's own color, inside the lanes' lighter gray.
                task_card: c(0x202024),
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
                // The chips keep the gray the cards had.
                chip_bg: c(0x36363C),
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
                // The lanes' gray, a little lighter.
                chip_bg: c(0xF3F3F7),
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
    // The grays were picked for a plain window. On a strong theme (a light purple behind gray
    // icons, say) they can fade into it, so they move until they read: 3:1 for icons and
    // secondary text, 2:1 for the faintest. Every theme color is checked, as transparent as the
    // theme is set: what shows through is unknown, so it counts as the window's own base and as
    // a mid gray. The gray goes lighter or darker, whichever reads sooner.
    if project.is_some() {
        let (amount, alpha) = (theme_amount(&palette, project), theme_alpha(&palette, project));
        let behind: Vec<Hsla> = theme_colors(project)
            .into_iter()
            .flat_map(|c| {
                let themed = mix(palette.base, c, amount);
                [mix(palette.base, themed, alpha), mix(hsla(0., 0., 0.5, 1.), themed, alpha)]
            })
            .collect();
        // A dark sidebar's grays only go toward white, a light one's only toward black.
        let lighten = palette.dark;
        palette.muted = readable(palette.muted, &behind, 3.0, lighten);
        palette.faint = readable(palette.faint, &behind, 2.0, lighten);
        // A light look nearly see-through: whatever is behind decides, so the grays lean to black,
        // all the way when it is at its most transparent.
        if !palette.dark {
            let min_alpha = 0.25;
            let see_through = ((1. - alpha) / (1. - min_alpha)).clamp(0., 1.).powf(1.5);
            palette.muted = mix(palette.muted, black(), see_through);
            palette.faint = mix(palette.faint, black(), see_through * 0.8);
        }
    }
    palette
}

/// `color` as it is when it stands `ratio` to 1 against every color in `behind`; else the
/// nearest shade toward white or black that does, or the one that comes closest.
fn readable(color: Hsla, behind: &[Hsla], ratio: f32, lighten: bool) -> Hsla {
    let worst = |c: Hsla| behind.iter().map(|b| contrast(c, *b)).fold(f32::MAX, f32::min);
    let mut best = (worst(color), color);
    for step in 0..=20 {
        let t = step as f32 / 20.;
        // A dark look's grays only go lighter, a light look's only darker: never to the other side.
        for c in [mix(color, if lighten { white() } else { black() }, t)] {
            let w = worst(c);
            if w >= ratio {
                return c;
            }
            if w > best.0 {
                best = (w, c);
            }
        }
    }
    best.1
}

/// The WCAG contrast ratio of two colors, 1 to 21.
fn contrast(a: Hsla, b: Hsla) -> f32 {
    let lum = |c: Hsla| {
        let c = c.to_rgb();
        let ch = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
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
    // An even size puts both bars on whole pixels, so the upright one crosses the other's middle.
    let size = (size / 2.).round() * 2.;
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
                TaskStatus::Backlog => {
                    // Eight small dots on a ring, thinnest at three o'clock and thickening as they
                    // go round clockwise, the thickest just right of the top.
                    let ring = px(size * 0.36);
                    for i in 0..8 {
                        let a = std::f32::consts::TAU * i as f32 / 8.;
                        let d = px(size * (0.048 + 0.006 * i as f32));
                        let at = point(c.x + ring * a.cos(), c.y + ring * a.sin());
                        let mut dot = PathBuilder::fill();
                        circle_at(&mut dot, at, d);
                        if let Ok(path) = dot.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                TaskStatus::Todo | TaskStatus::Doing => {
                    let mut ring = PathBuilder::stroke(px(2.0));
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
                    // A green disc with the check cut out of it: whatever is behind shows through,
                    // light or dark.
                    let mut disc = PathBuilder::fill();
                    circle(&mut disc, r + px(0.7));
                    let s = r * 0.5;
                    thick_polyline(&mut disc, &[point(c.x - s, c.y), point(c.x - s * 0.2, c.y + s * 0.75), point(c.x + s, c.y - s * 0.7)], px(1.7));
                    if let Ok(path) = disc.build() {
                        window.paint_path(path, color);
                    }
                }
            }
        },
    )
    .flex_shrink_0()
    .size(px(size))
}

/// Faint text or icons: the text color at 20 % opacity, as in "Add notes…" and "Add commit…".
pub fn ghost(palette: &Palette) -> Hsla {
    palette.text.opacity(0.2)
}

/// A circle as its own closed shape in a path.
fn circle_at(builder: &mut PathBuilder, c: Point<Pixels>, r: Pixels) {
    builder.move_to(point(c.x, c.y - r));
    builder.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y + r));
    builder.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y - r));
    builder.close();
}

/// A line through these points, `width` thick, as a closed shape: inside a filled shape it cuts
/// a hole, since paths fill even-odd.
fn thick_polyline(builder: &mut PathBuilder, pts: &[Point<Pixels>], width: Pixels) {
    let h = f32::from(width) / 2.;
    let f = |p: Point<Pixels>| (f32::from(p.x), f32::from(p.y));
    let normal = |a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        (-dy / len, dx / len)
    };
    let p: Vec<(f32, f32)> = pts.iter().map(|x| f(*x)).collect();
    let n = p.len();
    // Each point's offset: a segment's normal at the ends, the mitre where two meet.
    let offset = |i: usize| -> (f32, f32) {
        if i == 0 {
            normal(p[0], p[1])
        } else if i == n - 1 {
            normal(p[n - 2], p[n - 1])
        } else {
            let (a, b) = (normal(p[i - 1], p[i]), normal(p[i], p[i + 1]));
            let (mx, my) = (a.0 + b.0, a.1 + b.1);
            let dot = (mx * a.0 + my * a.1).max(0.3);
            (mx / dot, my / dot)
        }
    };
    let side: Vec<Point<Pixels>> = (0..n).map(|i| { let o = offset(i); point(px(p[i].0 + o.0 * h), px(p[i].1 + o.1 * h)) }).collect();
    let other: Vec<Point<Pixels>> = (0..n).rev().map(|i| { let o = offset(i); point(px(p[i].0 - o.0 * h), px(p[i].1 - o.1 * h)) }).collect();
    builder.move_to(side[0]);
    for q in side.iter().skip(1).chain(other.iter()) {
        builder.line_to(*q);
    }
    builder.close();
}

/// A rounded rectangle as its own closed shape in a path.
fn rounded_rect(builder: &mut PathBuilder, b: Bounds<Pixels>, r: Pixels) {
    let (l, t, rt, bt) = (b.left(), b.top(), b.right(), b.bottom());
    builder.move_to(point(l + r, t));
    builder.line_to(point(rt - r, t));
    builder.arc_to(point(r, r), px(0.), false, true, point(rt, t + r));
    builder.line_to(point(rt, bt - r));
    builder.arc_to(point(r, r), px(0.), false, true, point(rt - r, bt));
    builder.line_to(point(l + r, bt));
    builder.arc_to(point(r, r), px(0.), false, true, point(l, bt - r));
    builder.line_to(point(l, t + r));
    builder.arc_to(point(r, r), px(0.), false, true, point(l + r, t));
    builder.close();
}

/// Four signal bars all lit in one color: the toolbar's priority filter.
pub fn priority_bars(color: Hsla) -> Div {
    div().flex_shrink_0().w(px(16.)).h(px(14.)).flex().items_end().justify_center().gap(px(1.2)).pb(px(1.)).children((0..4).map(move |i| {
        div().w(px(3.)).h(px(4.0 + i as f32 * 2.6)).rounded_full().bg(color)
    }))
}

/// Committed: a path from one dot, over an arch and through a dip, rising dashed to another dot.
pub fn committed_icon(color: Hsla, size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let u = size / 16.;
            let at = |x: f32, y: f32| point(b.left() + px(x * u), b.top() + px(y * u));
            let mut line = PathBuilder::stroke(px(1.3 * u));
            line.move_to(at(3., 12.));
            line.line_to(at(3., 6.));
            line.arc_to(point(px(2.5 * u), px(2.5 * u)), px(0.), false, true, at(8., 6.));
            line.line_to(at(8., 10.));
            line.arc_to(point(px(2.5 * u), px(2.5 * u)), px(0.), false, false, at(13., 10.));
            line.line_to(at(13., 9.));
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
            let mut dash = PathBuilder::stroke(px(1.3 * u)).dash_array(&[px(1.2 * u), px(1.2 * u)]);
            dash.move_to(at(13., 9.));
            dash.line_to(at(13., 6.));
            if let Ok(path) = dash.build() {
                window.paint_path(path, color);
            }
            let mut dots = PathBuilder::fill();
            circle_at(&mut dots, at(3., 12.5), px(1.9 * u));
            circle_at(&mut dots, at(13., 4.), px(1.9 * u));
            if let Ok(path) = dots.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_shrink_0()
    .size(px(size))
}

/// Commit ID: a line through a solid dot.
pub fn commit_id_icon(color: Hsla, size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let c = b.center();
            let u = size / 16.;
            let mut line = PathBuilder::stroke(px(1.4 * u));
            line.move_to(point(b.left() + px(0.5 * u), c.y));
            line.line_to(point(b.right() - px(0.5 * u), c.y));
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
            let mut dot = PathBuilder::fill();
            circle_at(&mut dot, c, px(3.4 * u));
            if let Ok(path) = dot.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_shrink_0()
    .size(px(size))
}

pub fn priority_color(p: Priority) -> Hsla {
    match p {
        Priority::NoPriority => rgb8(150, 150, 150),
        Priority::Low => rgb8(0x00, 0x91, 0xff),
        Priority::Medium => rgb8(0xff, 0xd6, 0x00),
        Priority::High => rgb8(0xff, 0x92, 0x30),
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
        // A red tile with the mark cut out of it, so the background shows through on any theme:
        // a 2 px stem narrowing a little toward the bottom, a short gap, then the dot, on whole
        // pixels of an even-sized tile so they sit centered.
        let color = rgb8(255, 66, 69);
        return div().flex_shrink_0().size(px(16.)).child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let (x, y) = (b.left().round(), b.top().round());
                    let at = |px_: f32, py_: f32| point(x + px(px_), y + px(py_));
                    let mut tile = PathBuilder::fill();
                    rounded_rect(&mut tile, Bounds::new(at(0., 0.), size(px(16.), px(16.))), px(3.8));
                    tile.move_to(at(6.9, 3.6));
                    tile.line_to(at(9.1, 3.6));
                    tile.line_to(at(8.85, 8.9));
                    tile.line_to(at(7.15, 8.9));
                    tile.close();
                    rounded_rect(&mut tile, Bounds::new(at(7., 10.2), size(px(2.), px(1.9))), px(0.5));
                    if let Ok(path) = tile.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        );
    }
    let level = match p {
        Priority::Low => 2,
        Priority::Medium => 3,
        Priority::High => 4,
        _ => 0,
    };
    // The unlit bars carry a shade of the priority's color.
    let dim = match (p, palette.dark) {
        (Priority::Low, true) => rgb8(0x1c, 0x48, 0x69),
        (Priority::Medium, true) => rgb8(0x69, 0x5c, 0x1c),
        (Priority::Low | Priority::Medium, false) => priority_color(p).opacity(0.28),
        _ => palette.faint.opacity(0.6),
    };
    // Four bars, wide enough for their color to read at a glance.
    div().flex_shrink_0().w(px(16.)).h(px(14.)).flex().items_end().justify_center().gap(px(1.2)).pb(px(1.)).children((0..4).map(|i| {
        div()
            .w(px(3.))
            .h(px(4.0 + i as f32 * 2.6))
            .rounded_full()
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
pub fn icon<N: Into<Icon> + 'static>(name: N, size: f32, color: Hsla) -> Icon {
    // The label tag faces right, its point to the left, as on the Mac.
    let flip = (&name as &dyn std::any::Any).downcast_ref::<Lucide>().is_some_and(|n| *n == Lucide::Tag);
    let icon: Icon = name.into();
    icon.size(px(size)).text_color(color).when(flip, |i| i.transform(Transformation::scale(gpui_kit::size(-1., 1.))))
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
        .bg(palette.chip_bg)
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
