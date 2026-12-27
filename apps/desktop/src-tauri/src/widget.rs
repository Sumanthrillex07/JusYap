//! Floating desktop widget window controller with multi-monitor positioning
//! and strict non-activating window styles on Windows.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetPosition {
    BottomCenter,
    TopCenter,
    BottomRight,
    TopRight,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    Compact,
    Normal,
    Large,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnimationLevel {
    Subtle,
    Normal,
    Expressive,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetPreferences {
    pub position: WidgetPosition,
    pub size: WidgetSize,
    pub transparency: f64,
    pub animation_level: AnimationLevel,
    pub reduced_motion: bool,
    pub waveform_style: String,
}

impl Default for WidgetPreferences {
    fn default() -> Self {
        Self {
            position: WidgetPosition::BottomCenter,
            size: WidgetSize::Normal,
            transparency: 0.96,
            animation_level: AnimationLevel::Normal,
            reduced_motion: false,
            waveform_style: "bars".to_string(),
        }
    }
}

pub fn dimensions_for(size: WidgetSize) -> (f64, f64) {
    match size {
        WidgetSize::Compact => (280.0, 62.0),
        WidgetSize::Normal => (340.0, 76.0),
        WidgetSize::Large => (420.0, 92.0),
    }
}

#[cfg(target_os = "windows")]
fn disable_window_border_and_shadow(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
    };
    unsafe {
        let no_round: u32 = DWMWCP_DONOTROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&no_round as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let no_border: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&no_border as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(target_os = "windows")]
fn ensure_no_activate_style(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let desired = ex_style | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize);
        if desired != ex_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired);
        }
    }
}

#[cfg(target_os = "windows")]
fn active_monitor_work_area(
    preferred_hwnd: Option<isize>,
) -> Option<(i32, i32, i32, i32, f64)> {
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

    let target = preferred_hwnd
        .map(|h| h as windows_sys::Win32::Foundation::HWND)
        .filter(|h| !h.is_null() && unsafe { IsWindow(*h) } != 0)
        .unwrap_or_else(|| unsafe { GetForegroundWindow() });

    let monitor = unsafe { MonitorFromWindow(target, MONITOR_DEFAULTTONEAREST) };
    if monitor.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        rcMonitor: unsafe { std::mem::zeroed() },
        rcWork: unsafe { std::mem::zeroed() },
        dwFlags: 0,
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let left = info.rcWork.left;
    let top = info.rcWork.top;
    let width = info.rcWork.right - info.rcWork.left;
    let height = info.rcWork.bottom - info.rcWork.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((left, top, width, height, 1.0))
}

/// Position and show the floating widget on the active monitor without ever stealing focus
/// from the target application (including when clicking Stop/Cancel on the pill).
pub fn show_and_position_widget_for(
    app: &AppHandle,
    prefs: &WidgetPreferences,
    preferred_hwnd: Option<isize>,
) {
    let Some(win) = app.get_webview_window("widget") else {
        return;
    };

    let (w, h) = dimensions_for(prefs.size);
    let margin_x = 24.0;
    let margin_y = 28.0;

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Graphics::Gdi::UpdateWindow;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        };

        if let Ok(hwnd_wrap) = win.hwnd() {
            let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
            let _ = win.set_shadow(false);
            ensure_no_activate_style(hwnd);
            disable_window_border_and_shadow(hwnd);

            let scale = win.scale_factor().unwrap_or(1.0);
            let pw = (w * scale).round() as i32;
            let ph = (h * scale).round() as i32;
            let mx = (margin_x * scale).round() as i32;
            let my = (margin_y * scale).round() as i32;

            let (px, py) = if let Some((left, top, width, height, _)) =
                active_monitor_work_area(preferred_hwnd)
            {
                match prefs.position {
                    WidgetPosition::BottomCenter => (left + (width - pw) / 2, top + height - ph - my),
                    WidgetPosition::TopCenter => (left + (width - pw) / 2, top + my),
                    WidgetPosition::BottomRight => (left + width - pw - mx, top + height - ph - my),
                    WidgetPosition::TopRight => (left + width - pw - mx, top + my),
                }
            } else {
                (400, 600)
            };

            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    px,
                    py,
                    pw,
                    ph,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                UpdateWindow(hwnd);
            }
            return;
        }
    }

    let _ = preferred_hwnd;
    let _ = win.set_size(LogicalSize::new(w, h));
    if let Ok(Some(monitor)) = win.current_monitor().or_else(|_| win.primary_monitor()) {
        let scale = monitor.scale_factor();
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let mon_w = mon_size.width as f64 / scale;
        let mon_h = mon_size.height as f64 / scale;
        let (lx, ly) = match prefs.position {
            WidgetPosition::BottomCenter => ((mon_w - w) / 2.0, mon_h - h - margin_y),
            WidgetPosition::TopCenter => ((mon_w - w) / 2.0, margin_y),
            WidgetPosition::BottomRight => (mon_w - w - margin_x, mon_h - h - margin_y),
            WidgetPosition::TopRight => (mon_w - w - margin_x, margin_y),
        };
        let px = mon_pos.x + (lx * scale).round() as i32;
        let py = mon_pos.y + (ly * scale).round() as i32;
        let _ = win.set_position(PhysicalPosition::new(px, py));
    } else {
        let _ = win.set_position(LogicalPosition::new(400.0, 600.0));
    }
    let _ = win.show();
}

pub fn show_and_position_widget(app: &AppHandle, prefs: &WidgetPreferences) {
    show_and_position_widget_for(app, prefs, None);
}

pub fn hide_widget(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("widget") {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, ShowWindow, HWND_NOTOPMOST, SWP_HIDEWINDOW, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
            };
            if let Ok(hwnd_wrap) = win.hwnd() {
                let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
                unsafe {
                    SetWindowPos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_HIDEWINDOW,
                    );
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
        let _ = win.hide();
    }
}

/// Schedule a Rust-side safety hide so the native floating window can never stay stuck
/// on screen if WebView2 throttles JS timers after completion or cancellation.
pub fn schedule_hide_widget(app: AppHandle, delay_ms: u64) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        let still_active = app
            .try_state::<crate::state::AppState>()
            .and_then(|s| s.active_operation_id.lock().ok().map(|v| v.is_some()))
            .unwrap_or(false);
        if still_active {
            return;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            hide_widget(&handle);
        });
    });
}
