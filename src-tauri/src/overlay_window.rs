//! Native always-on-top "mini overlay" window (desktop only).
//!
//! Not to be confused with `integrations::overlay`, which serves an HTML page
//! for OBS browser sources. This is a small frameless, transparent, resizable
//! window rendered by the same frontend (`index.html#overlay`) in either a
//! compact or an expanded layout. Preferences persist to `overlay.json` in the
//! config directory, separately from `config.toml`, so saving the settings page
//! can never clobber the window position.

use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

pub const LABEL: &str = "overlay";
const PREFS_EVENT: &str = "heartkick://overlay-prefs";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Compact,
    Expanded,
}

impl Mode {
    fn default_size(self) -> (u32, u32) {
        match self {
            Mode::Compact => (170, 72),
            Mode::Expanded => (320, 170),
        }
    }
    fn min_size(self) -> (u32, u32) {
        match self {
            Mode::Compact => (90, 44),
            Mode::Expanded => (200, 110),
        }
    }
}

/// Window geometry in physical pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Whether the overlay was open; it is reopened on next launch.
    pub open: bool,
    pub mode: Mode,
    pub always_on_top: bool,
    pub click_through: bool,
    pub compact: Option<Rect>,
    pub expanded: Option<Rect>,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            open: false,
            mode: Mode::Compact,
            always_on_top: true,
            click_through: false,
            compact: None,
            expanded: None,
        }
    }
}

impl Prefs {
    fn rect(&self, mode: Mode) -> Option<Rect> {
        match mode {
            Mode::Compact => self.compact,
            Mode::Expanded => self.expanded,
        }
    }
    fn rect_mut(&mut self, mode: Mode) -> &mut Option<Rect> {
        match mode {
            Mode::Compact => &mut self.compact,
            Mode::Expanded => &mut self.expanded,
        }
    }
}

#[derive(Clone)]
pub struct OverlayState {
    prefs: Arc<Mutex<Prefs>>,
    path: PathBuf,
}

impl OverlayState {
    pub fn load(config_dir: &std::path::Path) -> Self {
        let path = config_dir.join("overlay.json");
        let prefs = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        Self {
            prefs: Arc::new(Mutex::new(prefs)),
            path,
        }
    }

    pub fn save(&self) {
        let prefs = self.prefs.lock().clone();
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_string_pretty(&prefs) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&self.path, json) {
                    tracing::warn!("saving overlay prefs: {e}");
                }
            }
            Err(e) => tracing::warn!("serialising overlay prefs: {e}"),
        }
    }

    pub fn should_reopen(&self) -> bool {
        self.prefs.lock().open
    }
}

// ---------------------------------------------------------------------------
// Desktop implementation
// ---------------------------------------------------------------------------

#[cfg(desktop)]
mod imp {
    use super::*;
    use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder};
    use tauri::{PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

    fn notify(app: &AppHandle, state: &OverlayState) {
        let prefs = state.prefs.lock().clone();
        let _ = app.emit(PREFS_EVENT, prefs);
    }

    /// True if the point lies on any connected monitor, so a saved position
    /// from a since-unplugged display can't strand the window off-screen.
    fn on_screen(win: &WebviewWindow, r: &Rect) -> bool {
        let Ok(monitors) = win.available_monitors() else {
            return true;
        };
        monitors.iter().any(|m| {
            let p = m.position();
            let s = m.size();
            r.x + 20 > p.x
                && r.y + 20 > p.y
                && r.x < p.x + s.width as i32 - 20
                && r.y < p.y + s.height as i32 - 20
        })
    }

    fn apply_geometry(win: &WebviewWindow, prefs: &Prefs, restore_position: bool) {
        let mode = prefs.mode;
        let (mw, mh) = mode.min_size();
        let scale = win.scale_factor().unwrap_or(1.0);
        let _ = win.set_min_size(Some(PhysicalSize::new(
            (mw as f64 * scale) as u32,
            (mh as f64 * scale) as u32,
        )));
        match prefs.rect(mode) {
            Some(r) => {
                let _ = win.set_size(PhysicalSize::new(r.w, r.h));
                if restore_position && on_screen(win, &r) {
                    let _ = win.set_position(PhysicalPosition::new(r.x, r.y));
                }
            }
            None => {
                let (w, h) = mode.default_size();
                let _ = win.set_size(PhysicalSize::new(
                    (w as f64 * scale) as u32,
                    (h as f64 * scale) as u32,
                ));
            }
        }
    }

    /// Record geometry from window-event payloads. Deliberately touches no
    /// window or window-manager state: it runs on the main thread inside the
    /// event loop (including while the window is still being created), where
    /// any lookup could deadlock.
    pub fn track(app: &AppHandle, event: &tauri::WindowEvent) {
        let Some(state) = app.try_state::<OverlayState>() else {
            return;
        };
        let mut prefs = state.prefs.lock();
        let mode = prefs.mode;
        let (dw, dh) = mode.default_size();
        let slot = prefs.rect_mut(mode);
        match event {
            tauri::WindowEvent::Moved(p) => {
                // Minimised windows report huge negative coordinates.
                if p.x > -10_000 && p.y > -10_000 {
                    let r = slot.get_or_insert(Rect { x: p.x, y: p.y, w: dw, h: dh });
                    r.x = p.x;
                    r.y = p.y;
                }
            }
            tauri::WindowEvent::Resized(sz) if sz.width > 0 && sz.height > 0 => {
                let r = slot.get_or_insert(Rect { x: 0, y: 0, w: sz.width, h: sz.height });
                r.w = sz.width;
                r.h = sz.height;
            }
            _ => {}
        }
    }

    pub fn open(app: &AppHandle, state: &OverlayState) -> Result<(), String> {
        if let Some(win) = app.get_webview_window(LABEL) {
            win.show().map_err(|e| e.to_string())?;
            let pinned = state.prefs.lock().always_on_top;
            let _ = win.set_always_on_top(pinned);
        } else {
            let prefs = state.prefs.lock().clone();
            let (w, h) = prefs
                .rect(prefs.mode)
                .map(|r| (r.w, r.h))
                .unwrap_or_else(|| prefs.mode.default_size());
            let win = WebviewWindowBuilder::new(
                app,
                LABEL,
                WebviewUrl::App("index.html".into()),
            )
            .title("heartkick overlay")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(true)
            .skip_taskbar(true)
            .always_on_top(prefs.always_on_top)
            .inner_size(w as f64, h as f64)
            .build()
            .map_err(|e| e.to_string())?;
            // inner_size above is logical for the default; stored rects are
            // physical, so (re)apply precisely.
            apply_geometry(&win, &prefs, true);
            let _ = win.set_ignore_cursor_events(prefs.click_through);
        }
        state.prefs.lock().open = true;
        state.save();
        notify(app, state);
        Ok(())
    }

    pub fn close(app: &AppHandle, state: &OverlayState) -> Result<(), String> {
        state.prefs.lock().open = false;
        state.save();
        if let Some(win) = app.get_webview_window(LABEL) {
            win.destroy().map_err(|e| e.to_string())?;
        }
        notify(app, state);
        Ok(())
    }

    pub fn set_mode(app: &AppHandle, state: &OverlayState, mode: Mode) -> Result<(), String> {
        {
            let mut prefs = state.prefs.lock();
            if prefs.mode == mode {
                drop(prefs);
                notify(app, state);
                return Ok(());
            }
            // Carry the position over so the overlay doesn't jump when
            // switching layouts; only the size is per-mode.
            let pos = prefs.rect(prefs.mode).map(|r| (r.x, r.y));
            prefs.mode = mode;
            if let Some((x, y)) = pos {
                let (w, h) = prefs.rect(mode).map_or_else(
                    || {
                        let d = mode.default_size();
                        (d.0, d.1)
                    },
                    |r| (r.w, r.h),
                );
                *prefs.rect_mut(mode) = Some(Rect { x, y, w, h });
            }
        }
        if let Some(win) = app.get_webview_window(LABEL) {
            let prefs = state.prefs.lock().clone();
            apply_geometry(&win, &prefs, true);
        }
        state.save();
        notify(app, state);
        Ok(())
    }

    pub fn set_pinned(app: &AppHandle, state: &OverlayState, pinned: bool) -> Result<(), String> {
        state.prefs.lock().always_on_top = pinned;
        if let Some(win) = app.get_webview_window(LABEL) {
            win.set_always_on_top(pinned).map_err(|e| e.to_string())?;
        }
        state.save();
        notify(app, state);
        Ok(())
    }

    pub fn set_click_through(
        app: &AppHandle,
        state: &OverlayState,
        on: bool,
    ) -> Result<(), String> {
        state.prefs.lock().click_through = on;
        if let Some(win) = app.get_webview_window(LABEL) {
            win.set_ignore_cursor_events(on).map_err(|e| e.to_string())?;
        }
        state.save();
        notify(app, state);
        Ok(())
    }

    pub fn start_drag(app: &AppHandle) -> Result<(), String> {
        match app.get_webview_window(LABEL) {
            Some(win) => win.start_dragging().map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    pub fn popup_menu(app: &AppHandle, state: &OverlayState) -> Result<(), String> {
        let Some(win) = app.get_webview_window(LABEL) else {
            return Ok(());
        };
        let prefs = state.prefs.lock().clone();
        let e = |e: tauri::Error| e.to_string();
        let compact = CheckMenuItemBuilder::with_id("overlay:compact", "Compact")
            .checked(prefs.mode == Mode::Compact)
            .build(app)
            .map_err(e)?;
        let expanded = CheckMenuItemBuilder::with_id("overlay:expanded", "Expanded")
            .checked(prefs.mode == Mode::Expanded)
            .build(app)
            .map_err(e)?;
        let pin = CheckMenuItemBuilder::with_id("overlay:pin", "Always on top")
            .checked(prefs.always_on_top)
            .build(app)
            .map_err(e)?;
        let through = CheckMenuItemBuilder::with_id("overlay:through", "Click-through")
            .checked(prefs.click_through)
            .build(app)
            .map_err(e)?;
        let close = MenuItemBuilder::with_id("overlay:close", "Close overlay")
            .build(app)
            .map_err(e)?;
        let menu = MenuBuilder::new(app)
            .items(&[&compact, &expanded])
            .separator()
            .items(&[&pin, &through])
            .separator()
            .item(&close)
            .build()
            .map_err(e)?;
        win.popup_menu(&menu).map_err(e)
    }

    /// Handle a click on the native context menu.
    pub fn on_menu_event(app: &AppHandle, id: &str) {
        let Some(state) = app.try_state::<OverlayState>() else {
            return;
        };
        let state = state.inner().clone();
        let prefs = state.prefs.lock().clone();
        let res = match id {
            "overlay:compact" => set_mode(app, &state, Mode::Compact),
            "overlay:expanded" => set_mode(app, &state, Mode::Expanded),
            "overlay:pin" => set_pinned(app, &state, !prefs.always_on_top),
            "overlay:through" => set_click_through(app, &state, !prefs.click_through),
            "overlay:close" => close(app, &state),
            _ => return,
        };
        if let Err(e) = res {
            tracing::warn!("overlay menu action {id}: {e}");
        }
    }
}

#[cfg(desktop)]
pub use imp::{on_menu_event, track};

// ---------------------------------------------------------------------------
// Commands (present on every platform; mobile just reports unsupported)
// ---------------------------------------------------------------------------

#[cfg(mobile)]
const UNSUPPORTED: &str = "the overlay window is only available on desktop";

#[tauri::command]
pub fn overlay_get_prefs(state: State<'_, OverlayState>) -> Prefs {
    state.prefs.lock().clone()
}

#[tauri::command]
pub async fn overlay_open(app: AppHandle, state: State<'_, OverlayState>) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::open(&app, &state);
    #[cfg(mobile)]
    {
        let _ = (app, state);
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_close(app: AppHandle, state: State<'_, OverlayState>) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::close(&app, &state);
    #[cfg(mobile)]
    {
        let _ = (app, state);
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_set_mode(
    mode: Mode,
    app: AppHandle,
    state: State<'_, OverlayState>,
) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::set_mode(&app, &state, mode);
    #[cfg(mobile)]
    {
        let _ = (mode, app, state);
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_set_pinned(
    pinned: bool,
    app: AppHandle,
    state: State<'_, OverlayState>,
) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::set_pinned(&app, &state, pinned);
    #[cfg(mobile)]
    {
        let _ = (pinned, app, state);
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_set_click_through(
    enabled: bool,
    app: AppHandle,
    state: State<'_, OverlayState>,
) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::set_click_through(&app, &state, enabled);
    #[cfg(mobile)]
    {
        let _ = (enabled, app, state);
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_start_drag(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::start_drag(&app);
    #[cfg(mobile)]
    {
        let _ = app;
        Err(UNSUPPORTED.into())
    }
}

#[tauri::command]
pub async fn overlay_context_menu(app: AppHandle, state: State<'_, OverlayState>) -> Result<(), String> {
    #[cfg(desktop)]
    return imp::popup_menu(&app, &state);
    #[cfg(mobile)]
    {
        let _ = (app, state);
        Err(UNSUPPORTED.into())
    }
}

/// Reopen the overlay at startup if it was open when the app last exited.
#[cfg(desktop)]
pub fn restore(app: &AppHandle) {
    if let Some(state) = app.try_state::<OverlayState>() {
        let state = state.inner().clone();
        if state.should_reopen() {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(e) = imp::open(&app, &state) {
                    tracing::warn!("restoring overlay: {e}");
                }
            });
        }
    }
}

/// Persist the in-memory geometry (called on window events and at exit).
pub fn persist(app: &AppHandle) {
    #[cfg(desktop)]
    if let Some(state) = app.try_state::<OverlayState>() {
        state.save();
    }
}
