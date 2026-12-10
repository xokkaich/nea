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
    Foundation::POINT,
    Graphics::Gdi::ScreenToClient,
    UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer},
};

use std::time::Instant;

use super::{App, TIMER_PEEK, TIMER_PEEK_END};

/// The strip at the left edge that shows the column, in pixels at 100 %.
const HOT_EDGE: i32 = 6;
/// How far beside the column the pointer may go before it is "away".
const KEEP_BESIDE: i32 = 24;
/// How often the pointer is looked at while the column is shown.
const WATCH_EVERY_MS: u32 = 150;
/// Ticks away from the column before it hides (3 x 150 ms).
const AWAY_TICKS: u8 = 3;
/// The window is laid out again this long after the column starts to slide
/// out: a little before the slide (300 ms) ends.
const SLIDE_OUT_SWAP_MS: u32 = 240;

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
        crate::frame::px(HOT_EDGE, self.scale)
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
        self.relayout();
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_PEEK, WATCH_EVERY_MS, None);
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
        self.peek_closing = true;
        self.motion.rail_out(Instant::now());
        self.invalidate();
        unsafe {
            SetTimer(Some(self.hwnd), TIMER_PEEK_END, SLIDE_OUT_SWAP_MS, None);
        }
    }

    /// The slide out is nearly over: the layout loses the column.
    pub(super) fn peek_finish(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK_END);
        }
        if !self.peek_closing {
            return;
        }
        self.peek = false;
        self.peek_closing = false;
        self.peek_away = 0;
        self.relayout();
    }

    /// The column is hidden at once, with no slide (the setting changed).
    pub(super) fn peek_reset(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK);
            let _ = KillTimer(Some(self.hwnd), TIMER_PEEK_END);
        }
        self.peek = false;
        self.peek_closing = false;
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
        let beside = KEEP_BESIDE * self.hot_edge() / HOT_EDGE.max(1);
        let near = inside && point.x >= 0 && point.x < self.layout.content.left + beside;
        if near {
            self.peek_away = 0;
        } else {
            self.peek_away += 1;
            if self.peek_away >= AWAY_TICKS {
                self.peek_stop();
            }
        }
    }
}
