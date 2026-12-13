//! Paths, dates and the daily backup.

use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::{ToSpan, ZonedDateTime as Zoned};
use openboard_core::ProjectStore;

/// `%APPDATA%\OpenBoard\OpenBoard.sqlite`, or `OPENBOARD_STORE` when set (the same variable the
/// `openboard` agent command reads, so both always share one file).
pub fn store_path() -> PathBuf {
    if let Ok(path) = std::env::var("OPENBOARD_STORE") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    data_dir().join("OpenBoard.sqlite")
}

pub fn data_dir() -> PathBuf {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("OpenBoard")
}

/// One JSON export a day in `Backups\`, the last 14 kept.
pub fn daily_backup(store: &ProjectStore, store_path: &Path) {
    let Some(dir) = store_path.parent().map(|p| p.join("Backups")) else { return };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let file = dir.join(format!("OpenBoard-{}.json", today()));
    if file.exists() {
        return;
    }
    if let Ok(json) = store.export_json() {
        let _ = std::fs::write(&file, json);
    }
    if let Ok(entries) = std::fs::read_dir(&dir) {
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        while files.len() > 14 {
            let _ = std::fs::remove_file(files.remove(0));
        }
    }
}

/// A backup now, today's file replaced if there is one; where it went.
pub fn backup_now(store: &ProjectStore, store_path: &Path) -> Result<PathBuf, String> {
    let dir = store_path.parent().map(|p| p.join("Backups")).ok_or("No data folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("OpenBoard-{}.json", today()));
    let json = store.export_json().map_err(|e| e.to_string())?;
    std::fs::write(&file, json).map_err(|e| e.to_string())?;
    Ok(file)
}

/// When the newest backup in `dir` was written, as "12/12/2026 20:27".
pub fn last_backup(dir: &Path) -> Option<String> {
    let newest = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()?;
    let ms = newest.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    let ts = jiff::Timestamp::from_millisecond(ms).ok()?;
    Some(ts.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%d/%m/%Y %H:%M").to_string())
}

pub fn today() -> Date {
    Zoned::now().date()
}

pub fn parse_date(value: &str) -> Option<Date> {
    value.parse::<Date>().ok()
}

pub fn date_string(date: Date) -> String {
    date.strftime("%Y-%m-%d").to_string()
}

/// "Today", "Tomorrow", "Yesterday", "Nov 27", or "Nov 27, 2027" outside this year.
pub fn due_label(value: &str) -> String {
    let Some(date) = parse_date(value) else { return value.to_string() };
    let today = today();
    if date == today {
        "Today".into()
    } else if date == today.saturating_add(1.day()) {
        "Tomorrow".into()
    } else if date == today.saturating_sub(1.day()) {
        "Yesterday".into()
    } else if date.year() == today.year() {
        date.strftime("%b %-d").to_string()
    } else {
        date.strftime("%b %-d, %Y").to_string()
    }
}

pub fn is_overdue(value: &str) -> bool {
    parse_date(value).is_some_and(|d| d < today())
}

pub fn due_this_week(value: &str) -> bool {
    parse_date(value).is_some_and(|d| d >= today() && d <= today().saturating_add(7.days()))
}

pub fn format_millis(ms: i64) -> String {
    match jiff::Timestamp::from_millisecond(ms) {
        Ok(ts) => ts.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%-d %b %Y at %H:%M").to_string(),
        Err(_) => String::new(),
    }
}

/// A Git commit time (ISO 8601 with its offset) in this computer's time zone: "06 Dec 2026 12:34".
pub fn format_commit_date(iso: &str) -> String {
    match iso.parse::<jiff::Timestamp>() {
        Ok(ts) => ts.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%d %b %Y %H:%M").to_string(),
        Err(_) => iso.to_string(),
    }
}

pub fn greeting() -> &'static str {
    match Zoned::now().hour() {
        5..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    }
}

pub fn long_today() -> String {
    Zoned::now().strftime("%A, %B %-d, %Y").to_string()
}

/// Shows an error before any window exists (a plain Windows message box; stderr elsewhere).
pub fn fatal(message: &str) {
    eprintln!("{message}");
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(hwnd: *mut core::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (text, caption) = (wide(message), wide("OpenBoard"));
        // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call; 0x10 = MB_ICONERROR.
        unsafe { MessageBoxW(core::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10) };
    }
}
