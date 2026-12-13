#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! OpenBoard for Windows: the original Rust core (models, rules, SQLite, export and import)
//! with a native GPUI window instead of the macOS SwiftUI app.

mod app;
mod app_icon;
mod new_project;
mod swimlanes;
mod board;
mod data;
mod dialogs;
mod menus;
mod notes;
mod pages;
mod panel;
mod seed;
mod settings;
mod settings_window;
mod sidebar;
mod theme;
mod theme_editor;
mod ui;
mod util;

use std::borrow::Cow;
use std::sync::Arc;

use gpui_kit::*;
use openboard_core::ProjectStore;

// Lucide icons used here beyond the ones gpui-kit's components bundle by default.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        Archive, Boxes, Bug, CalendarDays, CircleArrowUp, Columns3, Command, Download, Funnel, House, List, MoveRight,
        Package, Pin, PinOff, RotateCcw, SlidersHorizontal, Sparkles, SquareCheckBig, SquareKanban, SquarePen, Tag,
        Trash, Upload, Globe, BookOpen, Hammer, Heart, Folder, ShoppingCart, Plane, Music, Leaf, Briefcase,
        GraduationCap, Camera, Gamepad2, Zap, Flag, FileText, Link, Star, Palette, Minus, X, Bookmark, Bell, Lightbulb,
        LayoutGrid, Layers, Database, Inbox, Calendar, Mail, SquareCheck, Book, MessageCircle, Users, Terminal, Wrench,
        Moon, Sun, Earth, Cloud, PawPrint, ShoppingBasket, Gift, Bed, Utensils, Dumbbell, Video, Code,
        ChartColumn, Paintbrush, Building2, Car, Brain, Flame, Key, Lock, MapPin, Coffee, Scissors, WandSparkles,
        Puzzle, Trophy, Target, Laptop, Smartphone, Headphones, Film, Image, Newspaper, Stethoscope, Pill,
        CircleDollarSign, CreditCard, Banknote, ChartPie, Server, Cpu, Radio, Network, Shield, Eye, Hand, Atom,
        FlaskConical, TreePine, Mountain, Snowflake, Droplet, Bike, Sailboat, TramFront, ClipboardList, Pencil,
        StickyNote, Phone, Circle, Triangle, Box, ListFilter, Maximize2, MoonStar, ChevronLeft, Plus, ChevronsUpDown, CircleDashed,
        ChartNoAxesColumnIncreasing, Clock, CircleCheck, GitCommitHorizontal, GitCommitVertical, Ellipsis, FaceSlightlySmiling, Settings, TextCursorInput, ChevronDown,
        CirclePlus, ArchiveRestore, RefreshCw, CornerDownRight, Unlink, Copy, CalendarClock
    ]
);

/// The default component icons plus `ExtraIcons`.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut all = gpui_kit::assets::Assets.list(path)?;
        all.extend(ExtraIcons.list(path)?);
        Ok(all)
    }
}

fn main() {
    let path = util::store_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let store: Arc<ProjectStore> = match ProjectStore::open(path.to_string_lossy().into_owned()) {
        Ok(store) => store,
        Err(error) => {
            util::fatal(&format!("OpenBoard can't open its data file:\n{}\n\n{error}", path.display()));
            std::process::exit(1);
        }
    };
    // Test runs only: `OPENBOARD_SEED=1` fills an empty store with the sample data, `demo` with
    // the projects of the Mac app's screenshots.
    match std::env::var("OPENBOARD_SEED").as_deref() {
        Ok("1") if store.projects(true).is_ok_and(|p| p.is_empty()) => {
            let _ = store.import_json(include_str!("../samples/sample-data.json").to_string(), openboard_core::ImportMode::Merge);
        }
        Ok("demo") => {
            if let Err(error) = seed::fill_demo(&store) {
                eprintln!("Demo data: {error}");
            }
        }
        _ => {}
    }
    if settings::Settings::load(&path).auto_backup {
        util::daily_backup(&store, &path);
    }

    gpui_kit::application().with_assets(AppAssets).run(move |cx: &mut App| {
        gpui_kit::init(cx);
        #[cfg(sf_font)]
        if let Err(error) = cx.text_system().add_fonts(vec![
            Cow::Borrowed(include_bytes!("../fonts/SF-Pro-Text-Regular.otf")),
            Cow::Borrowed(include_bytes!("../fonts/SF-Pro-Text-Medium.otf")),
            Cow::Borrowed(include_bytes!("../fonts/SF-Pro-Text-Semibold.otf")),
            Cow::Borrowed(include_bytes!("../fonts/SF-Pro-Text-Bold.otf")),
        ]) {
            eprintln!("SF Pro didn't load: {error}");
        }
        cx.bind_keys(app::key_bindings());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1320.), px(820.)), cx))),
            // No system title bar: the sidebar draws the window buttons (`ui::window_controls`).
            titlebar: Some(TitlebarOptions { title: Some("OpenBoard".into()), appears_transparent: true, ..Default::default() }),
            window_min_size: Some(size(px(780.), px(500.))),
            app_id: Some("OpenBoard".into()),
            ..Default::default()
        };
        let window = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| app::OpenBoard::new(store.clone(), path.clone(), window, cx))
        });
        let main = match window {
            Ok((handle, _)) => handle.window_id(),
            Err(error) => {
                util::fatal(&format!("OpenBoard can't open its window:\n{error}"));
                cx.quit();
                return;
            }
        };
        // Closing the main window ends the app, the Settings window with it.
        cx.on_window_closed(move |cx, _| {
            if !cx.windows().iter().any(|w| w.window_id() == main) {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
