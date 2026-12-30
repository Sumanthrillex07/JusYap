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
        WidgetSize::Compact => (300.0, 62.0),
        WidgetSize::Normal => (368.0, 72.0),
        WidgetSize::Large => (432.0, 84.0),
    }
}

pub fn dimensions_for_expanded(size: WidgetSize, expanded: bool) -> (f64, f64) {
    let (w, h) = dimensions_for(size);
    if expanded {
        (w, h + 28.0)
    } else {
        (w, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// Pure physical-pixel placement and clamping for the floating widget.
/// Always uses the *target* monitor's DPI scale factor and clamps inside `work_area`
/// so mixed-DPI laptops, high-scaling displays (125%–200%), and tiny screens never
/// clip the pill or push it behind the taskbar.
pub fn compute_widget_rect(
    work_area: WorkArea,
    raw_scale: f64,
    size: WidgetSize,
    position: WidgetPosition,
) -> (i32, i32, i32, i32) {
    compute_widget_rect_expanded(work_area, raw_scale, size, position, false)
}

pub fn compute_widget_rect_expanded(
    work_area: WorkArea,
    raw_scale: f64,
    size: WidgetSize,
    position: WidgetPosition,
    expanded: bool,
) -> (i32, i32, i32, i32) {
    let scale = if raw_scale.is_finite() && raw_scale > 0.0 {
        raw_scale.clamp(0.75, 4.0)
    } else {
        1.0
    };
    let (w, h) = dimensions_for_expanded(size, expanded);
    let margin_x = (24.0 * scale).round() as i32;
    let margin_y = (28.0 * scale).round() as i32;

    let safe_w = work_area.width.max(1);
    let safe_h = work_area.height.max(1);
    let pw = ((w * scale).round() as i32).clamp(1, safe_w);
    let ph = ((h * scale).round() as i32).clamp(1, safe_h);

    let raw_x = match position {
        WidgetPosition::BottomCenter | WidgetPosition::TopCenter => {
            work_area.left + (safe_w - pw) / 2
        }
        WidgetPosition::BottomRight | WidgetPosition::TopRight => {
            work_area.left + safe_w - pw - margin_x
        }
    };
    let raw_y = match position {
        WidgetPosition::BottomCenter | WidgetPosition::BottomRight => {
            work_area.top + safe_h - ph - margin_y
        }
        WidgetPosition::TopCenter | WidgetPosition::TopRight => work_area.top + margin_y,
    };

    let min_x = work_area.left;
    let max_x = work_area.left + (safe_w - pw);
    let min_y = work_area.top;
    let max_y = work_area.top + (safe_h - ph);

    (raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y), pw, ph)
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
fn active_monitor_work_area(preferred_hwnd: Option<isize>) -> Option<WorkArea> {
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
    Some(WorkArea {
        left,
        top,
        width,
        height,
    })
}

/// Resolve the actual DPI scale factor for the monitor containing `area` rather than
/// relying on the hidden widget window's stale monitor scale factor.
fn scale_factor_for_work_area(app: &AppHandle, area: WorkArea, fallback: f64) -> f64 {
    let cx = area.left + area.width / 2;
    let cy = area.top + area.height / 2;
    if let Ok(monitors) = app.available_monitors() {
        for m in monitors {
            let pos = m.position();
            let sz = m.size();
            let right = pos.x.saturating_add(sz.width as i32);
            let bottom = pos.y.saturating_add(sz.height as i32);
            if cx >= pos.x && cx < right && cy >= pos.y && cy < bottom {
                return m.scale_factor();
            }
        }
    }
    fallback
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

    // Invalidate any pending safety-hide timer from an earlier operation.
    if let Some(state) = app.try_state::<crate::state::AppState>() {
        state.bump_widget_seq();
    }

    let (w, h) = dimensions_for(prefs.size);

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

            let fallback_scale = win.scale_factor().unwrap_or(1.0);
            let (px, py, pw, ph) = if let Some(area) = active_monitor_work_area(preferred_hwnd) {
                let target_scale = scale_factor_for_work_area(app, area, fallback_scale);
                compute_widget_rect(area, target_scale, prefs.size, prefs.position)
            } else {
                let pw = (w * fallback_scale).round() as i32;
                let ph = (h * fallback_scale).round() as i32;
                (400, 600, pw, ph)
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
        let wa = monitor.work_area();
        let area = WorkArea {
            left: wa.position.x,
            top: wa.position.y,
            width: wa.size.width as i32,
            height: wa.size.height as i32,
        };
        let (px, py, _, _) = compute_widget_rect(area, scale, prefs.size, prefs.position);
        let _ = win.set_position(PhysicalPosition::new(px, py));
    } else {
        let _ = win.set_position(LogicalPosition::new(400.0, 600.0));
    }
    let _ = win.show();
}

pub fn show_and_position_widget(app: &AppHandle, prefs: &WidgetPreferences) {
    show_and_position_widget_for(app, prefs, None);
}

/// Resize the floating widget cleanly (anchored to its top or bottom edge) when
/// live streaming transcript text appears or clears, without stealing focus.
pub fn set_widget_expanded(
    app: &AppHandle,
    prefs: &WidgetPreferences,
    preferred_hwnd: Option<isize>,
    expanded: bool,
) {
    let Some(win) = app.get_webview_window("widget") else {
        return;
    };
    let (w, h) = dimensions_for_expanded(prefs.size, expanded);

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Graphics::Gdi::UpdateWindow;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE,
        };
        if let Ok(hwnd_wrap) = win.hwnd() {
            let hwnd = hwnd_wrap.0 as windows_sys::Win32::Foundation::HWND;
            let fallback_scale = win.scale_factor().unwrap_or(1.0);
            if let Some(area) = active_monitor_work_area(preferred_hwnd) {
                let target_scale = scale_factor_for_work_area(app, area, fallback_scale);
                let (px, py, pw, ph) =
                    compute_widget_rect_expanded(area, target_scale, prefs.size, prefs.position, expanded);
                unsafe {
                    SetWindowPos(hwnd, HWND_TOPMOST, px, py, pw, ph, SWP_NOACTIVATE);
                    UpdateWindow(hwnd);
                }
                return;
            }
        }
    }

    let _ = win.set_size(LogicalSize::new(w, h));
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
/// on screen if WebView2 throttles JS timers after completion, error, preview, or cancel.
/// Guarded by `widget_seq` so an older timer can never dismiss a newer recording.
pub fn schedule_hide_widget(app: AppHandle, delay_ms: u64) {
    let expected_seq = app
        .try_state::<crate::state::AppState>()
        .map(|s| s.current_widget_seq())
        .unwrap_or(0);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        if let Some(state) = app.try_state::<crate::state::AppState>() {
            if state.current_widget_seq() != expected_seq {
                return;
            }
            let still_active = state
                .active_operation_id
                .lock()
                .ok()
                .map(|v| v.is_some())
                .unwrap_or(false);
            if still_active {
                return;
            }
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(state) = handle.try_state::<crate::state::AppState>() {
                if state.current_widget_seq() != expected_seq {
                    return;
                }
            }
            hide_widget(&handle);
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_rect_centers_and_scales_across_laptop_dpis() {
        let fhd = WorkArea {
            left: 0,
            top: 0,
            width: 1920,
            height: 1032,
        };
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let (x, y, pw, ph) =
                compute_widget_rect(fhd, scale, WidgetSize::Normal, WidgetPosition::BottomCenter);
            assert_eq!(pw, (368.0 * scale).round() as i32);
            assert_eq!(ph, (72.0 * scale).round() as i32);
            assert!(x >= fhd.left && x + pw <= fhd.left + fhd.width);
            assert!(y >= fhd.top && y + ph <= fhd.top + fhd.height);
            // Must remain centered within 1px rounding tolerance.
            assert!(((x + pw / 2) - (fhd.left + fhd.width / 2)).abs() <= 1);
        }
        // Expanded live-transcript height keeps bottom edge anchored cleanly.
        let (_, y1, _, ph1) =
            compute_widget_rect_expanded(fhd, 1.5, WidgetSize::Normal, WidgetPosition::BottomCenter, false);
        let (_, y2, _, ph2) =
            compute_widget_rect_expanded(fhd, 1.5, WidgetSize::Normal, WidgetPosition::BottomCenter, true);
        assert_eq!(y1 + ph1, y2 + ph2);
        assert_eq!(ph2 - ph1, (28.0 * 1.5_f64).round() as i32);
    }

    #[test]
    fn compute_rect_clamps_on_tiny_screens_and_invalid_scale() {
        let tiny = WorkArea {
            left: 0,
            top: 0,
            width: 640,
            height: 480,
        };
        let (x, y, pw, ph) =
            compute_widget_rect(tiny, 3.0, WidgetSize::Large, WidgetPosition::BottomRight);
        assert!(pw <= tiny.width);
        assert!(ph <= tiny.height);
        assert!(x >= 0 && x + pw <= tiny.width);
        assert!(y >= 0 && y + ph <= tiny.height);

        let (nx, ny, npw, nph) =
            compute_widget_rect(tiny, f64::NAN, WidgetSize::Compact, WidgetPosition::TopCenter);
        assert_eq!(npw, 300);
        assert_eq!(nph, 62);
        assert!(nx >= 0 && ny >= 0);
    }

    #[test]
    fn compute_rect_handles_negative_coordinate_secondary_monitors() {
        let left_monitor = WorkArea {
            left: -1920,
            top: -120,
            width: 1920,
            height: 1040,
        };
        for pos in [
            WidgetPosition::BottomCenter,
            WidgetPosition::TopCenter,
            WidgetPosition::BottomRight,
            WidgetPosition::TopRight,
        ] {
            let (x, y, pw, ph) = compute_widget_rect(left_monitor, 1.5, WidgetSize::Normal, pos);
            assert!(x >= left_monitor.left && x + pw <= left_monitor.left + left_monitor.width);
            assert!(y >= left_monitor.top && y + ph <= left_monitor.top + left_monitor.height);
        }
    }
}
