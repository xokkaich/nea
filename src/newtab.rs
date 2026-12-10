//! The new tab page: a local page that a new tab can open instead of the
//! field (Settings: `new_tab_page`). The page is `assets/newtab.html`. It is
//! written to the data folder with the values it needs from the browser (the
//! accent, light or dark, the search address) in front of it, and a tab opens
//! its `file://` address. Its own choices (background, tiles, clock) stay in
//! the page's local storage, so the browser keeps no state for them.

use std::{fs, path::PathBuf};

use crate::{design::Palette, storage};

/// The page, with `/*NEA_CONFIG*/` where the browser's values go.
const PAGE: &str = include_str!("../assets/newtab.html");
const MARKER: &str = "/*NEA_CONFIG*/";
const DIR: &str = "newtab";
const FILE: &str = "index.html";

/// The page with the browser's values in it.
pub fn render(palette: &Palette, search_url: &str) -> String {
    let accent = palette.accent;
    let config = serde_json::json!({
        "dark": palette.dark,
        "accent": format!("#{:02X}{:02X}{:02X}", accent.0, accent.1, accent.2),
        "search": search_url,
    });
    // `</` inside a script would end it early.
    let config = config.to_string().replace("</", "<\\/");
    PAGE.replacen(MARKER, &format!("window.NEA={config};"), 1)
}

/// Where the page is kept.
fn path() -> PathBuf {
    storage::data_dir().join(DIR).join(FILE)
}

/// Writes the page when it differs from the one on disk, and returns its
/// address. `None` when the file cannot be written: the caller falls back to
/// the field.
pub fn address(palette: &Palette, search_url: &str) -> Option<String> {
    let file = path();
    let page = render(palette, search_url);
    if fs::read_to_string(&file).ok().as_deref() != Some(page.as_str()) {
        fs::create_dir_all(file.parent()?).ok()?;
        fs::write(&file, page).ok()?;
    }
    Some(file_url(&file.to_string_lossy()))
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

/// Whether `url` is the new tab page (a tab that shows it is not "a site").
#[allow(dead_code)] // for the hover card and the history, which skip it
pub fn is_page(url: &str) -> bool {
    url.starts_with("file:///") && url.ends_with("/newtab/index.html")
}
