//! The column of side tabs that hides until the pointer is at the window's
//! left edge (Settings: `sidebar_autohide`), as in Zen's compact mode.
//!
//! Hidden, the page takes the window with a thin strip of the shell left at
//! its left side: the page is a window of its own and takes the pointer, so
//! the strip is where the window still sees it. The pointer on the strip
//! shows the column (`peek`), and a timer hides it again once the pointer has
//! been away from it for a moment. The column pushes the page aside while it
//! is shown: it is not drawn over the page, which a window of its own hides.

use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{CreateRectRgn, ScreenToClient, SetWindowRgn},
    UI::WindowsAndMessaging::{
        GW_CHILD, GW_HWNDNEXT, GetClassNameW, GetCursorPos, GetWindow, GetWindowRect, KillTimer, SetTimer,
    },
};

use std::time::Instant;

use super::{App, TIMER_PEEK, TIMER_PEEK_END};
use crate::anim::Tween;

/// How far beside the column the pointer may go before it is "away".
const KEEP_BESIDE: i32 = 24;
/// How often the pointer is looked at while the column is shown.
const WATCH_EVERY_MS: u32 = 150;

impl App {
    /// The column hides by itself: the setting is on and the tabs are at the
    /// side.
    pub(super) fn autohides(&self) -> bool {
        self.settings.sidebar_autohide && self.vertical
    }

    /// The layout is the one without a column: it was collapsed by the person,
    /// or it hides by itself, and the pointer is not at the edge now.
    pub(super) fn column_hidden(&self) -> bool {
        (self.collapsed || self.autohides()) && !self.peek
    }

    /// The strip that stays at the page's left while the column hides by
    /// itself.
    pub(super) fn hot_edge(&self) -> i32 {
        crate::frame::px(crate::custom::hot_edge(), self.scale)
    }

    /// The column is shown over the page, which keeps its place and size.
    pub(super) fn overlay_peek(&self) -> bool {
        self.autohides() && self.peek && crate::custom::overlay()
    }

    /// Cuts the page's windows where the column is, so that the column drawn
    /// in this window shows through them (the page is a window of its own and
    /// would hide it); with no column over the page, the cut is removed.
    pub(super) fn apply_peek_clip(&mut self) {
        let cut = if self.overlay_peek() {
            (self.layout.strip.right as f32 * self.peek_progress()).round() as i32
        } else {
            0
        };
        if cut == 0 && self.peek_clip == 0 {
            return;
        }
        self.peek_clip = cut;
        unsafe {
            let mut at = GetWindow(self.hwnd, GW_CHILD).ok();
            while let Some(child) = at {
                if is_page_host(child) {
                    clip_left(self.hwnd, child, cut);
                }
                at = GetWindow(child, GW_HWNDNEXT).ok();
            }
        }
    }

    /// How far the column has come in, 0 (hidden) to 1 (in place).
    fn peek_progress(&self) -> f32 {
        if !self.peek {
            return 0.0;
        }
        self.peek_tween.as_ref().map_or(1.0, |t| t.value(Instant::now()).clamp(0.0, 1.0))
    }

    /// Where the page's left edge is: `shown` is where it is with the column
    /// in place, and the strip of the edge is where it is with no column.
    pub(super) fn page_left(&self, shown: i32) -> i32 {
        let edge = self.hot_edge();
        let shown = shown.max(edge);
        if self.overlay_peek() {
            // The column is over the page: the page stays where it is.
            return edge;
        }
        if !crate::custom::follow_page() && self.peek {
            return shown;
        }
        edge + ((shown - edge) as f32 * self.peek_progress()).round() as i32
    }

    /// One frame of the page's edge following the column.
    pub(super) fn peek_anim_tick(&mut self) -> bool {
        let moving = self.peek_tween.as_ref().is_some_and(|t| t.moving(Instant::now()));
        if !moving && !self.peek_closing {
            self.peek_tween = None;
            crate::anim::set_frame_cap(0);
        }
        if crate::custom::overlay() {
            // The column is over the page: the layout, the page's size and the
            // top bar do not change with the slide, so a frame is only the cut
            // of the page's windows (which repaints the part it uncovers). The
            // column's own motion is painted by the frame loop of `Motion`.
            self.apply_peek_clip();
            return moving;
        }
        self.lay_out();
        self.show_active();
        self.place_omnibar();
        self.invalidate();
        moving
    }

    /// Whether the pointer at `(x, y)` is on the strip that shows the column.
    pub(super) fn on_hot_edge(&self, x: i32, y: i32) -> bool {
        self.autohides()
            && !self.peek
            && !self.fullscreen.on()
            && x >= 0
            && x < self.hot_edge()
            && y >= self.layout.content.top
    }

    /// Shows the column and starts to watch the pointer.
    pub(super) fn peek_start(&mut self) {
        if self.peek {
            return;
        }
        self.peek = true;
        self.peek_away = 0;
        // Slide off (0 ms): the column and the page are there at once.
        let slides = crate::custom::slide_ms() > 0;
        self.peek_tween = slides.then(|| Tween::new(0.0, 1.0, Instant::now(), crate::custom::slide_spec()));
        self.relayout();
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_PEEK, WATCH_EVERY_MS, None);
        }
        if slides {
            // The page's edge and the cut of the page's windows come with the
            // frames of the clock that paints the column: one frame of the
            // screen at a time, at the rate the setting gives.
            crate::anim::set_frame_cap(crate::custom::panel_fps());
            crate::anim::drive(step);
        }
    }

    /// Hides the column again: it slides out to the edge, and then the page
    /// takes its room (`peek_finish`).
    pub(super) fn peek_stop(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
        }
        if !self.peek || self.peek_closing {
            return;
        }
        if crate::custom::slide_ms() == 0 {
            self.peek = false;
            self.peek_tween = None;
            self.peek_away = 0;
            self.relayout();
            return;
        }
        let now = Instant::now();
        let from = self.peek_progress();
        // The slide out lasts a quarter longer than the wait for the layout
        // change, which comes a little before it ends (`Motion::rail_out`).
        let spec = crate::custom::slide_spec();
        self.peek_closing = true;
        self.peek_tween = Some(Tween::new(from, 0.0, now, crate::anim::Spec { ms: spec.ms * 5 / 4, ..spec }));
        self.motion.rail_out(now);
        self.invalidate();
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_PEEK_END, spec.ms, None);
        }
        crate::anim::set_frame_cap(crate::custom::panel_fps());
        crate::anim::drive(step);
    }

    /// The slide out is nearly over: the layout loses the column.
    pub(super) fn peek_finish(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK_END);
        }
        if !self.peek_closing {
            return;
        }
        crate::anim::set_frame_cap(0);
        self.peek = false;
        self.peek_closing = false;
        self.peek_tween = None;
        self.peek_away = 0;
        self.relayout();
    }

    /// The column is hidden at once, with no slide (the setting changed).
    pub(super) fn peek_reset(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK_END);
        }
        crate::anim::set_frame_cap(0);
        self.peek = false;
        self.peek_closing = false;
        self.peek_tween = None;
        self.peek_away = 0;
    }

    /// One look at the pointer while the column is shown.
    pub(super) fn peek_tick(&mut self) {
        if !self.peek {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
            }
            return;
        }
        // A tab being dragged, the field, a menu: the column stays.
        if self.drag.is_some() || self.mode.is_some() || !self.autohides() {
            self.peek_away = 0;
            if !self.autohides() {
                self.peek_stop();
            }
            return;
        }
        let mut point = POINT::default();
        let inside = unsafe {
            GetCursorPos(&mut point).is_ok() && ScreenToClient(self.hwnd, &mut point).as_bool()
        };
        let beside = crate::frame::px(KEEP_BESIDE, self.scale);
        // The column's right edge: the page's left edge when it pushes the
        // page, the edge of the part that is over the page when it does not.
        let near = inside && point.x >= 0 && point.x < self.layout.strip.right.max(self.layout.content.left) + beside;
        if near {
            self.peek_away = 0;
        } else {
            self.peek_away = self.peek_away.saturating_add(1);
            // The wait, in looks of the timer, at least one.
            let wait = crate::custom::hide_delay_ms().div_ceil(WATCH_EVERY_MS).clamp(1, 255) as u8;
            if self.peek_away >= wait {
                self.peek_stop();
            }
        }
    }
}

/// A window of the engine that holds a page (its class starts with this).
fn is_page_host(window: HWND) -> bool {
    let mut name = [0u16; 64];
    let len = unsafe { GetClassNameW(window, &mut name) };
    len > 0 && String::from_utf16_lossy(&name[..len as usize]).starts_with("Chrome_WidgetWin")
}

/// Takes the part of `window` that is left of `cut` (the parent's client x)
/// out of its shape; 0 gives the whole window back.
unsafe fn clip_left(parent: HWND, window: HWND, cut: i32) {
    unsafe {
        let mut rect = RECT::default();
        if GetWindowRect(window, &mut rect).is_err() {
            return;
        }
        let mut origin = POINT { x: rect.left, y: rect.top };
        let _ = ScreenToClient(parent, &mut origin);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        if width <= 0 || height <= 0 {
            return;
        }
        let local = cut - origin.x;
        if local <= 0 {
            SetWindowRgn(window, None, true);
        } else if local < width {
            // The system owns the region after this call.
            SetWindowRgn(window, Some(CreateRectRgn(local, 0, width, height)), true);
        } else {
            SetWindowRgn(window, Some(CreateRectRgn(0, 0, 0, 0)), true);
        }
    }
}

/// One frame of the panel's slide, given by the frame clock (`anim::drive`)
/// for as long as it returns true. An app that is busy (a menu is open, a
/// message is being handled) is asked again at the next frame.
fn step() -> bool {
    match super::with_app(|app| app.peek_anim_tick()) {
        Some(more) => more,
        None => super::app_busy(),
    }
}
