//! Clipboard-based text insertion implementation (Phase 2 vertical slice).
//!
//! Strategy:
//! - `ClipboardOnly`: copies final text directly to the system clipboard.
//! - `AutoInsert` / `PreviewBeforeInsert`: preserves previous clipboard text when
//!   feasible, writes the final text, synthesizes OS paste (`Ctrl+V` / `Cmd+V`),
//!   and restores the previous clipboard after a brief delay.
//! - On paste failure, leaves the final text in the clipboard so it is never lost.

use super::{InsertionBehavior, InsertionError, InsertionStrategy, TextInserter};
use arboard::Clipboard;
use std::thread;
use std::time::Duration;

pub struct ClipboardTextInserter;

impl ClipboardTextInserter {
    pub fn new() -> Self {
        Self
    }

    fn trigger_paste_shortcut() -> Result<(), InsertionError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_CONTROL,
                VK_V,
            };

            fn key_input(vk: u16, flags: u32) -> INPUT {
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: vk,
                            wScan: 0,
                            dwFlags: flags,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                }
            }

            let inputs = [
                key_input(VK_CONTROL, 0),
                key_input(VK_V, 0),
                key_input(VK_V, KEYEVENTF_KEYUP),
                key_input(VK_CONTROL, KEYEVENTF_KEYUP),
            ];

            let sent = unsafe {
                SendInput(
                    inputs.len() as u32,
                    inputs.as_ptr(),
                    std::mem::size_of::<INPUT>() as i32,
                )
            };
            if sent as usize != inputs.len() {
                return Err(InsertionError::Failed(
                    "SendInput failed (target window may be elevated or blocked by UIPI)."
                        .to_string(),
                ));
            }
            Ok(())
        }

        #[cfg(target_os = "macos")]
        {
            let status = std::process::Command::new("osascript")
                .args([
                    "-e",
                    "tell application \"System Events\" to keystroke \"v\" using command down",
                ])
                .status()
                .map_err(|e| InsertionError::Failed(e.to_string()))?;
            if !status.success() {
                return Err(InsertionError::PermissionDenied);
            }
            Ok(())
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Err(InsertionError::Failed(
                "Clipboard paste simulation is not implemented for this OS.".to_string(),
            ))
        }
    }
}

impl Default for ClipboardTextInserter {
    fn default() -> Self {
        Self::new()
    }
}

impl TextInserter for ClipboardTextInserter {
    fn insert(
        &self,
        text: &str,
        behavior: InsertionBehavior,
    ) -> Result<InsertionStrategy, InsertionError> {
        let mut clipboard =
            Clipboard::new().map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;

        if behavior == InsertionBehavior::ClipboardOnly {
            clipboard
                .set_text(text.to_string())
                .map_err(|e| InsertionError::Failed(format!("clipboard write: {e}")))?;
            return Ok(InsertionStrategy::ClipboardOnly);
        }

        let previous_text = clipboard.get_text().ok();
        clipboard
            .set_text(text.to_string())
            .map_err(|e| InsertionError::Failed(format!("clipboard write: {e}")))?;

        // Give the OS clipboard and target window a brief moment to settle.
        thread::sleep(Duration::from_millis(40));

        if let Err(err) = Self::trigger_paste_shortcut() {
            // Preserve the final text in the clipboard on paste failure.
            return Err(err);
        }

        // Scale clipboard restore delay slightly for large text/multiline pastes.
        if let Some(prev) = previous_text {
            let restore_delay_ms = if text.len() > 4000 { 450 } else { 220 };
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(restore_delay_ms));
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
            });
        }

        Ok(InsertionStrategy::ClipboardPaste)
    }
}
