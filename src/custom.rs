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
    cell::RefCell,
    fs,
    rc::Rc,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering::Relaxed},
    },
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    anim::Spec,
    design::{Palette, Rgb},
    settings::Settings,
    storage,
};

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

/// The column's look, as in Zen's theme editor: a gradient of one to three
/// colours over the shell, a grain on it, light or dark text, rounder or
/// tighter rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelTheme {
    pub enabled: bool,
    /// One to three "#RRGGBB", the gradient's stops.
    pub colors: Vec<String>,
    /// The gradient's direction in degrees: 0 runs up, 90 right, 180 down.
    pub angle: u16,
    /// How much of the colours shows over the shell, in percent.
    pub opacity: u8,
    /// The grain's strength, in percent.
    pub grain: u8,
    /// The text on it: "auto" (by the colours' brightness), "light" or "dark".
    pub mode: String,
    /// What the colours cover: "panel" (the column) or "window" (the whole
    /// shell: the top bar and the frame around the page too).
    pub scope: String,
    /// The corner of a tab row, in pixels at 100 %.
    pub row_radius: u8,
    /// The space between two tab rows, in pixels at 100 %.
    pub row_gap: u8,
}

impl Default for PanelTheme {
    fn default() -> Self {
        Self {
            enabled: false,
            colors: vec!["#7C2D5B".into()],
            angle: 160,
            opacity: 70,
            grain: 25,
            mode: "auto".into(),
            scope: "panel".into(),
            row_radius: 8,
            row_gap: 2,
        }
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
    /// The tab titles' size in pixels at 100 %.
    pub text_size: u8,
    /// The site icon's size in pixels at 100 %.
    pub icon_size: u8,
    /// 0 for settings written before the sizes were raised (`Custom::migrate`).
    #[serde(default = "no_version")]
    pub sizes_version: u8,
    /// How long the column takes to slide in or out; 0 shows and hides it at once.
    pub slide_ms: u16,
    /// The curve of that slide: "move", "smooth", "gentle", "snappy" or "linear".
    pub ease: String,
    /// The frames a second the slide is drawn at: 0 follows the screen's rate,
    /// or 30, 60, 90, 120, 144, 165 or 240 (a rate above the screen's is the
    /// screen's).
    pub fps: u16,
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
    pub theme: PanelTheme,
}

fn no_version() -> u8 {
    0
}

impl Default for PanelCfg {
    fn default() -> Self {
        Self {
            width: crate::tabbar::COLUMN_W as u16,
            row_height: 40,
            text_size: 14,
            icon_size: 18,
            sizes_version: 1,
            slide_ms: 250,
            ease: "move".into(),
            fps: 0,
            hot_edge: 6,
            hide_delay_ms: 450,
            follow_page: true,
            overlay: true,
            theme: PanelTheme::default(),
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
                tile("Google", "https://www.google.com"),
                tile("Wikipedia", "https://wikipedia.org"),
                tile("GitHub", "https://github.com"),
            ],
            notes: false,
            notes_text: String::new(),
        }
    }
}

/// DNS over HTTPS, as Firefox offers it: the engine's own resolver asks a
/// provider over HTTPS, so the provider on the path (the internet provider,
/// a network's resolver) does not see which sites are looked up. The engine
/// reads this when it starts: a change applies at the next start of Nea.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsCfg {
    /// "default" (the engine's own choice), "custom" (always secure DNS, with
    /// the provider below) or "off" (the system's resolver).
    pub mode: String,
    /// A name of `DNS_PROVIDERS`, or "custom".
    pub provider: String,
    /// The address of the provider's DoH service, for "custom": https only.
    pub custom_url: String,
    /// With "custom": never fall back to the system's resolver. A site then
    /// does not open while the secure DNS is out (a network that blocks the
    /// provider stops every site), instead of opening with the lookup in the
    /// clear (Firefox's "always warn"). Off by default.
    pub strict: bool,
}

impl Default for DnsCfg {
    fn default() -> Self {
        Self { mode: "default".into(), provider: "cloudflare".into(), custom_url: String::new(), strict: false }
    }
}

/// The providers of the secure DNS, with the address of their DoH service.
/// A service named by its IP address needs no lookup of its own name first,
/// which a network that spoils lookups can break; "chain" gives the engine
/// several to try, the ones by address first.
const DNS_PROVIDERS: &[(&str, &str)] = &[
    ("cloudflare", "https://cloudflare-dns.com/dns-query"),
    ("cloudflare-ip", "https://1.1.1.1/dns-query"),
    ("google", "https://dns.google/dns-query"),
    ("google-ip", "https://8.8.8.8/dns-query"),
    ("quad9", "https://dns.quad9.net/dns-query"),
    ("quad9-ip", "https://9.9.9.9/dns-query"),
    ("nextdns", "https://dns.nextdns.io/dns-query"),
    ("adguard", "https://dns.adguard-dns.com/dns-query"),
    ("comss", "https://dns.comss.one/dns-query"),
    (
        "chain",
        "https://1.1.1.1/dns-query https://cloudflare-dns.com/dns-query https://8.8.8.8/dns-query https://dns.google/dns-query https://dns.comss.one/dns-query",
    ),
];

impl DnsCfg {
    /// The service's address for the provider chosen.
    fn template(&self) -> Option<String> {
        if self.provider == "custom" {
            return web_address(&self.custom_url).filter(|u| u.starts_with("https://"));
        }
        DNS_PROVIDERS.iter().find(|(name, _)| *name == self.provider).map(|(_, url)| url.to_string())
    }
}

/// "scheme://host:port" for a proxy, or `None` when the text is not one.
fn valid_proxy(text: &str) -> Option<String> {
    let text = text.trim();
    let (scheme, rest) = text.split_once("://")?;
    if !["http", "https", "socks4", "socks5"].contains(&scheme) {
        return None;
    }
    let (host, port) = rest.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']' | ':');
    if host.is_empty() || host.len() > 100 || !host.chars().all(allowed) {
        return None;
    }
    Some(format!("{scheme}://{host}:{port}"))
}

/// A full path of a folder, or `None`: relative paths and odd characters are out.
fn valid_folder(text: &str) -> Option<String> {
    let text = text.trim();
    let path = std::path::Path::new(text);
    (!text.is_empty() && text.len() <= 240 && !text.chars().any(|c| c.is_control() || c == '"') && path.is_absolute()).then(|| text.to_string())
}

/// Percent-encoding for a value inside a switch's parameters.
fn encode_param(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The switches of the DNS, the connection and what they come to: whether the
/// DoH feature is listed as disabled, and the other switches.
static NET_ARGUMENTS: Mutex<(bool, String)> = Mutex::new((false, String::new()));

/// The folder downloads are saved in, if one is chosen (`DownloadsCfg`).
static DOWNLOAD_FOLDER: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// The engine's switches with the DNS and connection ones: what
/// `web::create_environment` starts the engine with. Chromium takes one
/// `--disable-features` switch (the last one wins), so "off" adds its feature
/// to the list of the base one.
pub fn engine_arguments() -> String {
    let (dns_off, extra) = NET_ARGUMENTS.lock().map(|g| g.clone()).unwrap_or_default();
    let mut arguments = if dns_off { format!("{},DnsOverHttps", crate::web::ENGINE_ARGUMENTS) } else { crate::web::ENGINE_ARGUMENTS.to_string() };
    if !extra.is_empty() {
        arguments.push(' ');
        arguments.push_str(&extra);
    }
    arguments
}

/// (the DoH feature is disabled, the other switches) for the settings.
fn net_arguments(dns: &DnsCfg, net: &NetCfg) -> (bool, String) {
    let mut switches: Vec<String> = Vec::new();
    let mut off = false;
    match dns.mode.as_str() {
        "off" => off = true,
        "custom" => {
            if let Some(url) = dns.template() {
                switches.push(format!(
                    "--enable-features=DnsOverHttps:Fallback/{}/Templates/{}",
                    if dns.strict { "false" } else { "true" },
                    encode_param(&url)
                ));
            }
        }
        _ => {}
    }
    if net.quic_off {
        switches.push("--disable-quic".into());
    }
    if net.proxy_mode == "custom" && !net.proxy_url.is_empty() {
        switches.push(format!("--proxy-server={}", net.proxy_url));
    }
    (off, switches.join(" "))
}

/// The folder chosen for downloads.
pub fn download_folder() -> Option<std::path::PathBuf> {
    DOWNLOAD_FOLDER.lock().ok().and_then(|f| f.clone())
}

/// `name` in `folder`, or `name (1)`, `name (2)`... when a file of that name is there.
pub fn unique_path(folder: &std::path::Path, name: &str) -> std::path::PathBuf {
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let path = std::path::Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.to_string());
    let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..1000).map(|n| folder.join(format!("{stem} ({n}){extension}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// The connection the engine makes: HTTP/3 and a proxy. Like the DNS, they are
/// switches the engine starts with, so a change applies at the next start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetCfg {
    /// No QUIC (HTTP/3 over UDP): every site goes over TCP. Some networks slow
    /// or cut UDP, and a site that offers both then loads slowly.
    pub quic_off: bool,
    /// "system" (the proxy of Windows) or "custom" (`proxy_url`).
    pub proxy_mode: String,
    /// "http://host:port", "https://host:port", "socks4://host:port" or
    /// "socks5://host:port": a proxy program running on this computer or
    /// another one.
    pub proxy_url: String,
}

impl Default for NetCfg {
    fn default() -> Self {
        Self { quic_off: false, proxy_mode: "system".into(), proxy_url: String::new() }
    }
}

/// Extensions' pop-ups.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExtensionsCfg {
    /// The pop-up of an extension (what its button opens) comes up in a small
    /// window of its own, near the top right, as in Chrome, not in a tab.
    pub popup_window: bool,
    /// The small window's size in pixels at 100 %.
    pub popup_width: u16,
    pub popup_height: u16,
}

impl Default for ExtensionsCfg {
    fn default() -> Self {
        Self { popup_window: true, popup_width: 380, popup_height: 600 }
    }
}

/// Where downloads go.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadsCfg {
    /// A folder (a full path) every file is saved in; empty keeps the engine's
    /// own, the Downloads folder.
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Custom {
    pub color: ColorCfg,
    pub panel: PanelCfg,
    pub start: StartCfg,
    pub dns: DnsCfg,
    pub net: NetCfg,
    pub downloads: DownloadsCfg,
    pub extensions: ExtensionsCfg,
    /// "auto" (Windows' display language), "en" or "ru": the language of
    /// Nea's text and of the pages of Nea+ (`lang`).
    pub language: String,
    /// 0 for settings written before the version was kept (`migrate_settings`).
    #[serde(default = "no_version")]
    pub version: u8,
}

impl Default for Custom {
    fn default() -> Self {
        Self {
            color: ColorCfg::default(),
            panel: PanelCfg::default(),
            start: StartCfg::default(),
            dns: DnsCfg::default(),
            net: NetCfg::default(),
            downloads: DownloadsCfg::default(),
            extensions: ExtensionsCfg::default(),
            language: "auto".into(),
            version: 4,
        }
    }
}

/// Changes to settings written by an older Nea+, made once when they are read.
/// Version 1: a new tab opens the search window (the field, over the page, with
/// the open tabs and the history), not a tab with the start page.
/// Version 2: the update check is on (it reads this fork's releases).
pub fn migrate_settings(settings: &mut Settings) {
    settings.custom.migrate();
    if settings.custom.version < 1 {
        settings.new_tab_page = false;
        settings.custom.version = 1;
    }
    // Version 2: the updates are this fork's own releases (the author's
    // updater would put the author's build over the changes), so they are on.
    if settings.custom.version < 2 {
        settings.check_updates = true;
        settings.custom.version = 2;
    }
    // Version 3: "always warn if secure DNS is unavailable" is off: with it on, a
    // network that blocks the provider stops every site (YouTube too). It can
    // be turned on again on the settings page.
    if settings.custom.version < 3 {
        settings.custom.dns.strict = false;
        settings.custom.version = 3;
    }
    // Version 4: the author's search engine, DuckDuckGo, does not open on some
    // networks (in Russia, for one), so every query from the field ended in
    // an error page. With Russian chosen it becomes Google, unless the person
    // had picked another; the start page's DuckDuckGo site follows it.
    if settings.custom.version < 4 {
        if settings.search_url == "https://duckduckgo.com/?q={q}" && crate::lang::is_russian(&settings.custom.language) {
            settings.search_url = "https://www.google.com/search?q={q}".to_string();
        }
        for tile in &mut settings.custom.start.tiles {
            if tile.u == "https://duckduckgo.com" && tile.n == "DuckDuckGo" {
                tile.n = "Google".into();
                tile.u = "https://www.google.com".into();
            }
        }
        settings.custom.version = 4;
    }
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
    /// Settings written before the panel's rows were made larger keep their
    /// row height of 34 only until this raises it, once.
    pub fn migrate(&mut self) {
        if self.panel.sizes_version == 0 {
            if self.panel.row_height == crate::tabbar::COLUMN_ROW as u16 {
                self.panel.row_height = 40;
            }
            self.panel.sizes_version = 1;
        }
    }

    /// Brings every value into the range the browser draws with; a text that
    /// is not allowed goes back to its default.
    pub fn clamp(&mut self) {
        let d = Custom::default();
        self.color.tint = self.color.tint.min(30);

        let p = &mut self.panel;
        p.width = p.width.clamp(180, 420);
        p.row_height = p.row_height.clamp(26, 64);
        p.text_size = p.text_size.clamp(10, 22);
        p.icon_size = p.icon_size.clamp(12, 32);
        p.slide_ms = p.slide_ms.min(800);
        if !EASES.contains(&p.ease.as_str()) {
            p.ease = d.panel.ease.clone();
        }
        if ![0, 30, 60, 90, 120, 144, 165, 240].contains(&p.fps) {
            p.fps = 0;
        }
        p.hot_edge = p.hot_edge.clamp(2, 24);
        p.hide_delay_ms = p.hide_delay_ms.min(3000);
        let t = &mut p.theme;
        t.colors = t.colors.iter().map(|c| hex_or_empty(c)).filter(|c| !c.is_empty()).take(3).collect();
        if t.colors.is_empty() {
            t.colors = d.panel.theme.colors.clone();
        }
        t.angle %= 360;
        t.opacity = t.opacity.min(100);
        t.grain = t.grain.min(100);
        if !["auto", "light", "dark"].contains(&t.mode.as_str()) {
            t.mode = "auto".into();
        }
        if !["panel", "window"].contains(&t.scope.as_str()) {
            t.scope = "panel".into();
        }
        t.row_radius = t.row_radius.min(20);
        t.row_gap = t.row_gap.min(12);

        if !["auto", "en", "ru"].contains(&self.language.as_str()) {
            self.language = "auto".into();
        }
        let q = &mut self.net;
        if !["system", "custom"].contains(&q.proxy_mode.as_str()) {
            q.proxy_mode = "system".into();
        }
        q.proxy_url = valid_proxy(&q.proxy_url).unwrap_or_default();
        if q.proxy_mode == "custom" && q.proxy_url.is_empty() {
            q.proxy_mode = "system".into();
        }
        self.downloads.folder = valid_folder(&self.downloads.folder).unwrap_or_default();
        self.extensions.popup_width = self.extensions.popup_width.clamp(250, 900);
        self.extensions.popup_height = self.extensions.popup_height.clamp(200, 900);
        let n = &mut self.dns;
        if !["default", "custom", "off"].contains(&n.mode.as_str()) {
            n.mode = "default".into();
        }
        if n.provider != "custom" && !DNS_PROVIDERS.iter().any(|(name, _)| *name == n.provider) {
            n.provider = "cloudflare".into();
        }
        n.custom_url = web_address(&n.custom_url).filter(|u| u.starts_with("https://")).unwrap_or_default();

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
static PANEL_ROW: AtomicI32 = AtomicI32::new(40);
static TEXT_SIZE: AtomicI32 = AtomicI32::new(14);
static ICON_SIZE: AtomicI32 = AtomicI32::new(18);
static SLIDE_MS: AtomicU32 = AtomicU32::new(250);
static EASE: AtomicU8 = AtomicU8::new(0);
static HOT_EDGE: AtomicI32 = AtomicI32::new(6);
static HIDE_DELAY: AtomicU32 = AtomicU32::new(450);
static PANEL_FPS: AtomicU32 = AtomicU32::new(0);
static FOLLOW: AtomicBool = AtomicBool::new(true);
static OVERLAY: AtomicBool = AtomicBool::new(true);
static TINT: AtomicU32 = AtomicU32::new(7);
static ROW_RADIUS: AtomicI32 = AtomicI32::new(8);
static ROW_GAP: AtomicI32 = AtomicI32::new(2);
/// Changes with every setting, so a picture made from the old ones is dropped.
static THEME_GEN: AtomicU32 = AtomicU32::new(0);

/// The column's theme as the drawing code reads it; `None` while it is off.
#[derive(Clone)]
struct ThemeRt {
    colors: Vec<Rgb>,
    angle: f32,
    opacity: f32,
    grain: f32,
    /// 0 auto, 1 light, 2 dark.
    mode: u8,
    /// The colours cover the whole shell, not only the column.
    window: bool,
}

static THEME: Mutex<Option<ThemeRt>> = Mutex::new(None);

/// Makes the drawing code use these settings. Called at start and whenever
/// the settings change.
pub fn set_runtime(custom: &Custom) {
    let p = &custom.panel;
    PANEL_WIDTH.store(p.width as i32, Relaxed);
    PANEL_ROW.store(p.row_height as i32, Relaxed);
    TEXT_SIZE.store(p.text_size as i32, Relaxed);
    ICON_SIZE.store(p.icon_size as i32, Relaxed);
    SLIDE_MS.store(p.slide_ms as u32, Relaxed);
    EASE.store(EASES.iter().position(|e| *e == p.ease).unwrap_or(0) as u8, Relaxed);
    HOT_EDGE.store(p.hot_edge as i32, Relaxed);
    HIDE_DELAY.store(p.hide_delay_ms as u32, Relaxed);
    PANEL_FPS.store(p.fps as u32, Relaxed);
    FOLLOW.store(p.follow_page, Relaxed);
    OVERLAY.store(p.overlay, Relaxed);
    TINT.store(custom.color.tint as u32, Relaxed);
    let t = &p.theme;
    ROW_RADIUS.store(t.row_radius as i32, Relaxed);
    ROW_GAP.store(t.row_gap as i32, Relaxed);
    let colors: Vec<Rgb> = t.colors.iter().filter_map(|c| crate::design::parse_hex(c)).collect();
    let rt = (t.enabled && !colors.is_empty()).then(|| ThemeRt {
        colors,
        angle: t.angle as f32,
        opacity: t.opacity as f32 / 100.0,
        grain: t.grain as f32 / 100.0,
        mode: match t.mode.as_str() {
            "light" => 1,
            "dark" => 2,
            _ => 0,
        },
        window: t.scope == "window",
    });
    if let Ok(mut slot) = THEME.lock() {
        *slot = rt;
    }
    THEME_GEN.fetch_add(1, Relaxed);
    crate::lang::set(&custom.language);
    if let Ok(mut slot) = NET_ARGUMENTS.lock() {
        *slot = net_arguments(&custom.dns, &custom.net);
    }
    if let Ok(mut slot) = DOWNLOAD_FOLDER.lock() {
        *slot = (!custom.downloads.folder.is_empty()).then(|| std::path::PathBuf::from(&custom.downloads.folder));
    }
}

/// The corner of a tab row.
pub fn row_radius() -> f32 {
    ROW_RADIUS.load(Relaxed) as f32
}

/// The space between two tab rows.
pub fn row_gap() -> i32 {
    ROW_GAP.load(Relaxed)
}

/// The palette the column's text and rows are drawn with while the theme is
/// on: light or dark ink by the setting (or by the brightness of the colours
/// over `base`'s shell), and the rows' steps taken from that ground.
pub fn panel_palette(base: &Palette) -> Option<Palette> {
    let rt = THEME.lock().ok()?.clone()?;
    let n = rt.colors.len() as f32;
    let sum = rt.colors.iter().fold((0.0f32, 0.0f32, 0.0f32), |a, c| (a.0 + c.0 as f32, a.1 + c.1 as f32, a.2 + c.2 as f32));
    let average = Rgb((sum.0 / n) as u8, (sum.1 / n) as u8, (sum.2 / n) as u8);
    let ground = base.chrome.mix(average, rt.opacity);
    let dark = match rt.mode {
        1 => false,
        2 => true,
        _ => crate::design::luminance(ground) < 0.3,
    };
    let mut pal = crate::design::palette_dark(dark);
    pal.chrome = ground;
    pal.tab_active = ground.mix(pal.ink, 0.16);
    pal.tab_hover = ground.mix(pal.ink, 0.09);
    pal.tab_tile = ground.mix(pal.ink, 0.12);
    pal.pin_live = ground.mix(pal.ink, 0.22);
    pal.row_hover = pal.tab_hover;
    pal.selection = pal.tab_active;
    pal.line = ground.mix(pal.ink, 0.14);
    Some(pal)
}

/// The palette the whole shell is drawn with when the theme covers the
/// window; `None` for a theme of the column only, or no theme.
pub fn window_palette(base: &Palette) -> Option<Palette> {
    let covers = THEME.lock().ok()?.as_ref()?.window;
    covers.then(|| panel_palette(base)).flatten()
}

/// Whether the theme covers the whole shell.
pub fn theme_covers_window() -> bool {
    THEME.lock().ok().and_then(|t| t.as_ref().map(|t| t.window)).unwrap_or(false)
}

/// A picture of pixels (premultiplied BGRA).
pub struct Pixels {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

thread_local! {
    static GROUND: RefCell<Vec<((i32, i32, u32, u32, u32, u32, u32, u32), Rc<Pixels>)>> = RefCell::new(Vec::new());
}

/// A speck of grain, -1 to 1, for the pixel at (x, y): the same every time.
fn grain_at(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 32_767.5 - 1.0
}

/// The ground of `region` (x, y, width, height) of a surface `whole` wide
/// and high: the gradient, which runs over the whole surface, over `chrome`,
/// with the grain. Kept until the sizes, the settings or the shell colour
/// change; a few regions are kept at once (the bands around a page).
pub fn theme_ground(region: (i32, i32, u32, u32), whole: (u32, u32), chrome: Rgb) -> Option<Rc<Pixels>> {
    let (x0, y0, width, height) = region;
    if width == 0 || height == 0 || width > 4096 || height > 4096 || whole.0 == 0 || whole.1 == 0 {
        return None;
    }
    let rt = THEME.lock().ok()?.clone()?;
    let shell = (chrome.0 as u32) << 16 | (chrome.1 as u32) << 8 | chrome.2 as u32;
    let key = (x0, y0, width, height, whole.0, whole.1, THEME_GEN.load(Relaxed), shell);
    let hit = GROUND.with(|cache| cache.borrow().iter().find(|(k, _)| *k == key).map(|(_, p)| p.clone()));
    if hit.is_some() {
        return hit;
    }
    let (w, h) = (width as usize, height as usize);
    let (whole_w, whole_h) = (whole.0 as f32, whole.1 as f32);
    let mut data = vec![0u8; w * h * 4];
    let (sin, cos) = rt.angle.to_radians().sin_cos();
    let (dx, dy) = (sin, -cos);
    let half = ((whole_w * dx).abs() + (whole_h * dy).abs()) / 2.0;
    let stops = &rt.colors;
    let amplitude = rt.grain * 22.0;
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = ((x0 + x as i32) as f32 + 0.5, (y0 + y as i32) as f32 + 0.5);
            let along = (sx - whole_w / 2.0) * dx + (sy - whole_h / 2.0) * dy;
            let t = if half > 0.0 { (along / half * 0.5 + 0.5).clamp(0.0, 1.0) } else { 0.5 };
            let color = if stops.len() == 1 {
                stops[0]
            } else {
                let f = t * (stops.len() - 1) as f32;
                let i = (f.floor() as usize).min(stops.len() - 2);
                stops[i].mix(stops[i + 1], f - i as f32)
            };
            let c = chrome.mix(color, rt.opacity);
            let speck = if amplitude > 0.0 { grain_at((x0 + x as i32) as u32, (y0 + y as i32) as u32) * amplitude } else { 0.0 };
            let ch = |v: u8| (v as f32 + speck).clamp(0.0, 255.0) as u8;
            let o = (y * w + x) * 4;
            data[o] = ch(c.2);
            data[o + 1] = ch(c.1);
            data[o + 2] = ch(c.0);
            data[o + 3] = 255;
        }
    }
    let pixels = Rc::new(Pixels { data, width, height });
    GROUND.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Pictures of an older setting are never used again.
        cache.retain(|(k, _)| k.6 == key.6);
        if cache.len() >= 12 {
            cache.remove(0);
        }
        cache.push((key, pixels.clone()));
    });
    Some(pixels)
}

pub fn panel_width() -> i32 {
    PANEL_WIDTH.load(Relaxed)
}

pub fn panel_row() -> i32 {
    PANEL_ROW.load(Relaxed)
}

/// A tab title's size in the column, in pixels at 100 %.
pub fn text_size() -> f32 {
    TEXT_SIZE.load(Relaxed) as f32
}

/// A site icon's size in the column, in pixels at 100 %.
pub fn icon_size() -> f32 {
    ICON_SIZE.load(Relaxed) as f32
}

/// The frame rate chosen for the panel's slide; 0 is the screen's own.
pub fn panel_fps() -> u32 {
    PANEL_FPS.load(Relaxed)
}

/// The refresh rate of the main screen, in hertz (60 when Windows does not say).
pub fn display_hz() -> u32 {
    use windows::{
        Win32::Graphics::Gdi::{DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW},
        core::PCWSTR,
    };
    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let ok = unsafe { EnumDisplaySettingsW(PCWSTR::null(), ENUM_CURRENT_SETTINGS, &mut mode) }.as_bool();
    if ok && mode.dmDisplayFrequency > 1 { mode.dmDisplayFrequency } else { 60 }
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

/// Whether a message from the settings page asks for the folder picker of
/// the downloads (`{"nea":"custom-pick","what":"downloads"}`).
pub fn is_download_folder_request(source: &str, json: &str) -> bool {
    if !from_our_page(source) {
        return false;
    }
    let Ok(message) = serde_json::from_str::<Value>(json) else { return false };
    message.get("nea").and_then(Value::as_str) == Some("custom-pick") && message.get("what").and_then(Value::as_str) == Some("downloads")
}

/// Whether the text typed in the field asks for the settings page of Nea+.
pub fn is_settings_command(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    ["nea+", "nea:settings", "nea settings", "nea+ settings", "nea:настройки", "nea+ настройки", "настройки nea+"].contains(&text.as_str())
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
                if let Some(text) = patch.get("search_url").and_then(Value::as_str) {
                    if text.len() <= 300 && crate::settings::valid_search_url(text) {
                        next.search_url = text.trim().to_string();
                    } else {
                        return None;
                    }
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
