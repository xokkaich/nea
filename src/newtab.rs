//! The new tab page and the settings page of Nea+: two local pages
//! (`assets/newtab.html`, `assets/settings.html`) kept in the data folder's
//! `newtab` folder. Each is written with the browser's values in front of it
//! (the accent, light or dark, the search address, the `custom` settings),
//! and a tab opens its `file://` address. The pages keep no state of their
//! own: a choice made on the settings page goes to the browser as a message
//! (`custom::from_message`) and comes back in the next write.

use std::{fs, path::PathBuf};

use crate::{custom::Custom, design::Palette, settings::Settings, storage};

const START: &str = include_str!("../assets/newtab.html");
const SETTINGS: &str = include_str!("../assets/settings.html");
const MARKER: &str = "/*NEA_CONFIG*/";
const DIR: &str = "newtab";
const START_FILE: &str = "index.html";
const SETTINGS_FILE: &str = "settings.html";

/// A page with the browser's values in it.
fn render(page: &str, palette: &Palette, settings: &Settings) -> String {
    let accent = palette.accent;
    let config = serde_json::json!({
        "dark": palette.dark,
        "lang": crate::lang::code(),
        "hz": crate::custom::display_hz(),
        "accent": format!("#{:02X}{:02X}{:02X}", accent.0, accent.1, accent.2),
        "search": settings.search_url,
        "custom": serde_json::to_value(&settings.custom).unwrap_or_default(),
        "browser": {
            "accent_color": settings.accent_color,
            "sidebar_autohide": settings.sidebar_autohide,
            "new_tab_page": settings.new_tab_page,
        },
        "defaults": serde_json::to_value(Custom::default()).unwrap_or_default(),
    });
    // `</` inside a script would end it early.
    let config = config.to_string().replace("</", "<\\/");
    page.replacen(MARKER, &format!("window.NEA={config};"), 1)
}

fn path(file: &str) -> PathBuf {
    storage::data_dir().join(DIR).join(file)
}

/// Writes a page when it differs from the one on disk.
fn write(file: &str, page: String) -> Option<PathBuf> {
    let path = path(file);
    if fs::read_to_string(&path).ok().as_deref() != Some(page.as_str()) {
        fs::create_dir_all(path.parent()?).ok()?;
        fs::write(&path, page).ok()?;
    }
    Some(path)
}

/// Writes both pages and returns the address of the page asked for: the new
/// tab page, or the settings page. `None` when a file cannot be written: the
/// caller falls back to the field.
pub fn address(palette: &Palette, settings: &Settings, settings_page: bool) -> Option<String> {
    let start = write(START_FILE, render(START, palette, settings))?;
    let options = write(SETTINGS_FILE, render(SETTINGS, palette, settings))?;
    let file = if settings_page { options } else { start };
    Some(file_url(&file.to_string_lossy()))
}

/// Writes both pages again after a setting changed, so a page that is open
/// and reloaded, or opened by its address, shows the new values. Nothing is
/// written before the first page was opened.
pub fn refresh(palette: &Palette, settings: &Settings) {
    if path(START_FILE).exists() {
        let _ = write(START_FILE, render(START, palette, settings));
        let _ = write(SETTINGS_FILE, render(SETTINGS, palette, settings));
    }
}

/// `C:\Users\Ana Pérez\x.html` as `file:///C:/Users/Ana%20P%C3%A9rez/x.html`.
pub fn file_url(path: &str) -> String {
    let mut url = String::from("file:///");
    for byte in path.replace('\\', "/").trim_start_matches('/').bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => url.push(byte as char),
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}
