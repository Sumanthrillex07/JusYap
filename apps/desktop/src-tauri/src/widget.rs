//! Floating desktop widget window controller with multi-monitor positioning.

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

/// Position and show the floating widget without stealing focus from the target app.
pub fn show_and_position_widget(app: &AppHandle, prefs: &WidgetPreferences) {
    let Some(win) = app.get_webview_window("widget") else {
        return;
    };

    let (w, h) = dimensions_for(prefs.size);
    let _ = win.set_size(LogicalSize::new(w, h));

    if let Ok(Some(monitor)) = win.current_monitor().or_else(|_| win.primary_monitor()) {
        let scale = monitor.scale_factor();
        let mon_pos = monitor.position();
        let mon_size = monitor.size();
        let mon_w = mon_size.width as f64 / scale;
        let mon_h = mon_size.height as f64 / scale;
        let margin_x = 24.0;
        let margin_y = 48.0;

        let (lx, ly) = match prefs.position {
            WidgetPosition::BottomCenter => ((mon_w - w) / 2.0, mon_h - h - margin_y),
            WidgetPosition::TopCenter => ((mon_w - w) / 2.0, margin_y),
            WidgetPosition::BottomRight => (mon_w - w - margin_x, mon_h - h - margin_y),
            WidgetPosition::TopRight => (mon_w - w - margin_x, margin_y),
        };

        let px = mon_pos.x + (lx * scale).round() as i32;
        let py = mon_pos.y + (ly * scale).round() as i32;
        let pw = (w * scale).round() as i32;
        let ph = (h * scale).round() as i32;

        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
            };
            if let Ok(hwnd) = win.hwnd() {
                unsafe {
                    SetWindowPos(
                        hwnd.0 as _,
                        HWND_TOPMOST,
                        px,
                        py,
                        pw,
                        ph,
                        SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
                return;
            }
        }

        let _ = win.set_position(PhysicalPosition::new(px, py));
    } else {
        let _ = win.set_position(LogicalPosition::new(400.0, 600.0));
    }

    let _ = win.show();
}

pub fn hide_widget(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("widget") {
        let _ = win.hide();
    }
}
