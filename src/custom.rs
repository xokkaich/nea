//! Nea+ settings: everything added on top of Nea, kept apart from the
//! author's settings in one block of settings.json, `"custom"`:
//!
//! - `color`: how strongly the accent tints the shell;
//! - `panel`: the column of side tabs (width, row height, the speed and the
//!   curve of its slide, the strip that shows it, the delay that hides it);
//! - `start`: the new tab page (widgets, sizes, font, background, sites).
//!
//! The settings page (`assets/settings.html`) is a local page that posts its
//! changes with `chrome.webview.postMessage`; they arrive as
//! `Event::WebMessage` and `from_message` turns one into the next `Settings`.
//! Only the two local pages in `newtab` are listened to, and every value is
//! brought into its range here, whatever the page sent.

use std::{
    fs,
    sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering::Relaxed},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{anim::Spec, settings::Settings, storage};

/// The browser-wide look: how much of the accent tints the shell, in percent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorCfg {
    pub tint: u8,
}

impl Default for ColorCfg {
    fn default() -> Self {
        Self { tint: 7 }
    }
}

/// The column of side tabs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelCfg {
    /// Width in pixels at 100 %.
    pub width: u16,
    /// A tab row's height in pixels at 100 %.
    pub row_height: u16,
    /// How long the column takes to slide in or out; 0 shows and hides it at once.
    pub slide_ms: u16,
    /// The curve of that slide: "move", "smooth", "gentle", "snappy" or "linear".
    pub ease: String,
    /// The strip at the window's left edge that shows a hidden column, in pixels.
    pub hot_edge: u8,
    /// How long the pointer must be away before the column hides, in ms.
    pub hide_delay_ms: u16,
    /// The page's edge follows the column as it slides (the page lays itself
    /// out at each step); off, the page moves at once.
    pub follow_page: bool,
    /// The column comes over the page and the page stays where it is, at its
    /// size (the page's window is cut where the column is). Off, the column
    /// pushes the page aside (`follow_page` says how).
    pub overlay: bool,
}

impl Default for PanelCfg {
    fn default() -> Self {
        Self {
            width: crate::tabbar::COLUMN_W as u16,
            row_height: crate::tabbar::COLUMN_ROW as u16,
            slide_ms: 250,
            ease: "move".into(),
            hot_edge: 6,
            hide_delay_ms: 450,
            follow_page: true,
            overlay: true,
        }
    }
}

/// A site on the new tab page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub n: String,
    pub u: String,
}

/// The new tab page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartCfg {
    pub clock: bool,
    pub clock_24h: bool,
    /// The clock's size in pixels.
    pub clock_size: u16,
    pub date: bool,
    pub greeting: bool,
    pub name: String,
    pub search: bool,
    pub search_width: u16,
    /// "system", "serif", "mono" or "rounded".
    pub font: String,
    /// All the page's text, in percent.
    pub font_scale: u16,
    /// "" (the theme's) or "#RRGGBB".
    pub bg: String,
    /// 0: no picture; otherwise the number of the picture in `newtab/bg.jpg`.
    pub bg_version: u32,
    /// Cards of frosted glass.
    pub glass: bool,
    /// "" (the browser's accent) or "#RRGGBB".
    pub accent: String,
    pub show_tiles: bool,
    pub tile_size: u16,
    pub tiles: Vec<Tile>,
    pub notes: bool,
    pub notes_text: String,
}

impl Default for StartCfg {
    fn default() -> Self {
        let tile = |n: &str, u: &str| Tile { n: n.into(), u: u.into() };
        Self {
            clock: true,
            clock_24h: true,
            clock_size: 64,
            date: false,
            greeting: true,
            name: String::new(),
            search: true,
            search_width: 620,
            font: "system".into(),
            font_scale: 100,
            bg: String::new(),
            bg_version: 0,
            glass: true,
            accent: String::new(),
            show_tiles: true,
            tile_size: 92,
            tiles: vec![
                tile("DuckDuckGo", "https://duckduckgo.com"),
                tile("Wikipedia", "https://wikipedia.org"),
                tile("GitHub", "https://github.com"),
            ],
            notes: false,
            notes_text: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub color: ColorCfg,
    pub panel: PanelCfg,
    pub start: StartCfg,
}

const EASES: [&str; 5] = ["move", "smooth", "gentle", "snappy", "linear"];
const FONTS: [&str; 4] = ["system", "serif", "mono", "rounded"];
const MAX_TILES: usize = 24;
const MAX_IMAGE_BASE64: usize = 9_000_000;

fn hex_or_empty(text: &str) -> String {
    match crate::design::parse_hex(text) {
        Some(c) => format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2),
        None => String::new(),
    }
}

fn web_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() > 300 || text.chars().any(|c| c.is_control() || c == ' ') {
        return None;
    }
    (text.starts_with("https://") || text.starts_with("http://")).then(|| text.to_string())
}

impl Custom {
    /// Brings every value into the range the browser draws with; a text that
    /// is not allowed goes back to its default.
    pub fn clamp(&mut self) {
        let d = Custom::default();
        self.color.tint = self.color.tint.min(30);

        let p = &mut self.panel;
        p.width = p.width.clamp(180, 420);
        p.row_height = p.row_height.clamp(26, 52);
        p.slide_ms = p.slide_ms.min(800);
        if !EASES.contains(&p.ease.as_str()) {
            p.ease = d.panel.ease.clone();
        }
        p.hot_edge = p.hot_edge.clamp(2, 24);
        p.hide_delay_ms = p.hide_delay_ms.min(3000);

        let s = &mut self.start;
        s.clock_size = s.clock_size.clamp(24, 160);
        s.search_width = s.search_width.clamp(320, 900);
        s.font_scale = s.font_scale.clamp(80, 140);
        s.tile_size = s.tile_size.clamp(64, 140);
        if !FONTS.contains(&s.font.as_str()) {
            s.font = d.start.font.clone();
        }
        s.bg = hex_or_empty(&s.bg);
        s.accent = hex_or_empty(&s.accent);
        s.name = s.name.chars().take(30).collect();
        s.notes_text = s.notes_text.chars().take(4000).collect();
        s.tiles.truncate(MAX_TILES);
        for tile in &mut s.tiles {
            tile.n = tile.n.chars().take(20).collect();
        }
        s.tiles.retain_mut(|tile| match web_address(&tile.u) {
            Some(url) => {
                tile.u = url;
                true
            }
            None => false,
        });
    }
}

// ---------- the values the drawing code reads ----------

static PANEL_WIDTH: AtomicI32 = AtomicI32::new(crate::tabbar::COLUMN_W);
static PANEL_ROW: AtomicI32 = AtomicI32::new(crate::tabbar::COLUMN_ROW);
static SLIDE_MS: AtomicU32 = AtomicU32::new(250);
static EASE: AtomicU8 = AtomicU8::new(0);
static HOT_EDGE: AtomicI32 = AtomicI32::new(6);
static HIDE_DELAY: AtomicU32 = AtomicU32::new(450);
static FOLLOW: AtomicBool = AtomicBool::new(true);
static OVERLAY: AtomicBool = AtomicBool::new(true);
static TINT: AtomicU32 = AtomicU32::new(7);

/// Makes the drawing code use these settings. Called at start and whenever
/// the settings change.
pub fn set_runtime(custom: &Custom) {
    let p = &custom.panel;
    PANEL_WIDTH.store(p.width as i32, Relaxed);
    PANEL_ROW.store(p.row_height as i32, Relaxed);
    SLIDE_MS.store(p.slide_ms as u32, Relaxed);
    EASE.store(EASES.iter().position(|e| *e == p.ease).unwrap_or(0) as u8, Relaxed);
    HOT_EDGE.store(p.hot_edge as i32, Relaxed);
    HIDE_DELAY.store(p.hide_delay_ms as u32, Relaxed);
    FOLLOW.store(p.follow_page, Relaxed);
    OVERLAY.store(p.overlay, Relaxed);
    TINT.store(custom.color.tint as u32, Relaxed);
}

pub fn panel_width() -> i32 {
    PANEL_WIDTH.load(Relaxed)
}

pub fn panel_row() -> i32 {
    PANEL_ROW.load(Relaxed)
}

pub fn hot_edge() -> i32 {
    HOT_EDGE.load(Relaxed)
}

pub fn hide_delay_ms() -> u32 {
    HIDE_DELAY.load(Relaxed)
}

pub fn follow_page() -> bool {
    FOLLOW.load(Relaxed)
}

pub fn overlay() -> bool {
    OVERLAY.load(Relaxed)
}

/// The shell's tint, 0 to 0.30.
pub fn tint() -> f32 {
    TINT.load(Relaxed) as f32 / 100.0
}

/// 0: the slide is off.
pub fn slide_ms() -> u32 {
    SLIDE_MS.load(Relaxed)
}

/// The column's slide: its time and its curve.
pub fn slide_spec() -> Spec {
    use crate::anim::{Curve, curves};
    let curve = match EASE.load(Relaxed) {
        1 => curves::STANDARD,
        2 => curves::OUT_STRONG,
        3 => curves::EASE_OUT,
        4 => Curve::Linear,
        _ => curves::MOVE,
    };
    Spec { ms: SLIDE_MS.load(Relaxed).max(1), curve }
}

// ---------- the page's messages ----------

/// The two local pages are the only senders that count.
fn from_our_page(source: &str) -> bool {
    source.starts_with("file:///") && (source.ends_with("/newtab/index.html") || source.ends_with("/newtab/settings.html"))
}

fn merge(into: &mut Value, patch: Value) {
    match (into, patch) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, value) in b {
                match a.get_mut(&key) {
                    Some(slot) => merge(slot, value),
                    None => {
                        a.insert(key, value);
                    }
                }
            }
        }
        (slot, value) => *slot = value,
    }
}

/// Standard base64 to bytes; `None` on a character that is not part of it.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn image_path() -> std::path::PathBuf {
    storage::data_dir().join("newtab").join("bg.jpg")
}

/// What a message from one of the two pages asks, as the next settings; `None`
/// for a message that is not theirs, from another page, or not valid.
///
/// - `{"nea":"custom","patch":{"custom":{...},"accent_color":"#..",
///   "sidebar_autohide":true,"new_tab_page":true}}` changes the named values.
/// - `{"nea":"custom","reset":"panel"|"color"|"start"|"all"}` restores defaults.
/// - `{"nea":"custom-image","data":"<base64 jpeg>"}` sets the start page's
///   picture, `{"nea":"custom-image","data":null}` removes it.
pub fn from_message(source: &str, json: &str, now: &Settings) -> Option<Settings> {
    if !from_our_page(source) {
        return None;
    }
    let message: Value = serde_json::from_str(json).ok()?;
    let kind = message.get("nea")?.as_str()?;
    let mut next = now.clone();
    match kind {
        "custom" => {
            if let Some(what) = message.get("reset").and_then(Value::as_str) {
                match what {
                    "color" => next.custom.color = ColorCfg::default(),
                    "panel" => next.custom.panel = PanelCfg::default(),
                    "start" => {
                        let version = next.custom.start.bg_version;
                        next.custom.start = StartCfg { bg_version: version, ..StartCfg::default() };
                    }
                    "all" => {
                        let version = next.custom.start.bg_version;
                        next.custom = Custom::default();
                        next.custom.start.bg_version = version;
                        next.accent_color = String::new();
                        next.sidebar_autohide = false;
                    }
                    _ => return None,
                }
            }
            if let Some(patch) = message.get("patch") {
                if let Some(custom) = patch.get("custom") {
                    let mut value = serde_json::to_value(&next.custom).ok()?;
                    merge(&mut value, custom.clone());
                    next.custom = serde_json::from_value(value).ok()?;
                }
                if let Some(text) = patch.get("accent_color").and_then(Value::as_str) {
                    next.accent_color = hex_or_empty(text);
                }
                if let Some(on) = patch.get("sidebar_autohide").and_then(Value::as_bool) {
                    next.sidebar_autohide = on;
                }
                if let Some(on) = patch.get("new_tab_page").and_then(Value::as_bool) {
                    next.new_tab_page = on;
                }
            }
        }
        "custom-image" => match message.get("data") {
            Some(Value::String(data)) if data.len() <= MAX_IMAGE_BASE64 => {
                let bytes = unbase64(data)?;
                if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
                    return None;
                }
                let file = image_path();
                fs::create_dir_all(file.parent()?).ok()?;
                fs::write(&file, bytes).ok()?;
                next.custom.start.bg_version = next.custom.start.bg_version.wrapping_add(1).max(1);
            }
            Some(Value::Null) => {
                let _ = fs::remove_file(image_path());
                next.custom.start.bg_version = 0;
            }
            _ => return None,
        },
        _ => return None,
    }
    next.custom.clamp();
    Some(next)
}
