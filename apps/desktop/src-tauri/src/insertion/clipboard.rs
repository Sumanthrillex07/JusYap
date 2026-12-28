//! Clipboard-based text insertion implementation.
//!
//! Strategy:
//! - `ClipboardOnly`: copies final text directly to the system clipboard.
//! - `AutoInsert` / `PreviewBeforeInsert`:
//!   1. Ensures an external target window has focus on Windows (restoring the saved
//!      foreground `HWND` if JusYap/widget accidentally stole focus).
//!   2. Detects elevated (UIPI-protected) target windows on Windows and falls back
//!      cleanly to clipboard-only instead of claiming success after a blocked paste.
//!   3. Writes the final text with retry backoff (handles temporary clipboard contention).
//!   4. Waits for held shortcut modifiers (`Shift`/`Alt`/`Win`/`Ctrl`) to release and
//!      synthesizes `Ctrl+V` with hardware scan codes and small inter-key delays.
//!   5. Restores the previous clipboard text after a generous delay **only if** the
//!      clipboard sequence number is unchanged and paste actually targeted an external app.
//! - Whenever paste is skipped or fails, leaves the final text in the clipboard.

use super::{InsertionBehavior, InsertionError, InsertionStrategy, TextInserter};
use arboard::Clipboard;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct InsertionOutcome {
    pub strategy: InsertionStrategy,
    pub message: Option<String>,
}

pub struct ClipboardTextInserter;

impl ClipboardTextInserter {
    pub fn new() -> Self {
        Self
    }

    fn write_clipboard_with_retry(clipboard: &mut Clipboard, text: &str) -> Result<(), InsertionError> {
        let mut last_err = String::new();
        for attempt in 0..10 {
            match clipboard.set_text(text.to_string()) {
                Ok(()) => return Ok(()),
                Err(err) => {
                    last_err = err.to_string();
                    if attempt < 9 {
                        thread::sleep(Duration::from_millis(40));
                    }
                }
            }
        }
        Err(InsertionError::Failed(format!("clipboard write: {last_err}")))
    }

    #[cfg(target_os = "windows")]
    fn clipboard_sequence_number() -> u32 {
        use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;
        unsafe { GetClipboardSequenceNumber() }
    }

    #[cfg(target_os = "windows")]
    fn window_pid(hwnd: windows_sys::Win32::Foundation::HWND) -> u32 {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
        let mut pid: u32 = 0;
        if !hwnd.is_null() {
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        }
        pid
    }

    #[cfg(target_os = "windows")]
    fn is_process_elevated(pid: u32) -> Result<bool, u32> {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
        use windows_sys::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows_sys::Win32::System::Threading::{
            OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        };

        let proc_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if proc_handle.is_null() {
            return Err(unsafe { GetLastError() });
        }
        let mut token: HANDLE = std::ptr::null_mut();
        let opened = unsafe { OpenProcessToken(proc_handle, TOKEN_QUERY, &mut token) };
        let open_err = if opened == 0 {
            unsafe { GetLastError() }
        } else {
            0
        };
        unsafe { CloseHandle(proc_handle) };
        if opened == 0 || token.is_null() {
            return Err(open_err);
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret_len: u32 = 0;
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            )
        };
        let info_err = if ok == 0 {
            unsafe { GetLastError() }
        } else {
            0
        };
        unsafe { CloseHandle(token) };
        if ok != 0 {
            Ok(elevation.TokenIsElevated != 0)
        } else {
            Err(info_err)
        }
    }

    /// Returns true if the target process is elevated above the current process (or denies
    /// process-token inspection with `ERROR_ACCESS_DENIED`), because UIPI will silently drop
    /// `SendInput` keystrokes in that case.
    #[cfg(target_os = "windows")]
    fn is_target_blocked_by_uipi(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
        use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;

        let target_pid = Self::window_pid(hwnd);
        if target_pid == 0 {
            return false;
        }
        let self_elevated = Self::is_process_elevated(std::process::id()).unwrap_or(false);
        if self_elevated {
            return false;
        }
        match Self::is_process_elevated(target_pid) {
            Ok(elevated) => elevated,
            Err(err) => err == ERROR_ACCESS_DENIED,
        }
    }

    #[cfg(target_os = "windows")]
    fn focus_window(target: windows_sys::Win32::Foundation::HWND) -> bool {
        use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow,
            SetForegroundWindow, ShowWindow, SW_RESTORE,
        };

        if target.is_null() || unsafe { IsWindow(target) } == 0 {
            return false;
        }
        if unsafe { IsIconic(target) } != 0 {
            unsafe { ShowWindow(target, SW_RESTORE) };
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg == target {
            return true;
        }

        let fg_thread = if !fg.is_null() {
            unsafe { GetWindowThreadProcessId(fg, std::ptr::null_mut()) }
        } else {
            0
        };
        let target_thread = unsafe { GetWindowThreadProcessId(target, std::ptr::null_mut()) };
        let my_thread = unsafe { GetCurrentThreadId() };

        let attached_fg =
            fg_thread != 0 && fg_thread != my_thread && unsafe { AttachThreadInput(my_thread, fg_thread, 1) } != 0;
        let attached_target = target_thread != 0
            && target_thread != my_thread
            && target_thread != fg_thread
            && unsafe { AttachThreadInput(my_thread, target_thread, 1) } != 0;

        let _ = unsafe { BringWindowToTop(target) };
        let _ = unsafe { SetForegroundWindow(target) };

        if attached_target {
            unsafe { AttachThreadInput(my_thread, target_thread, 0) };
        }
        if attached_fg {
            unsafe { AttachThreadInput(my_thread, fg_thread, 0) };
        }

        // Give the target app time to activate and restore its text caret.
        thread::sleep(Duration::from_millis(80));
        unsafe { GetForegroundWindow() == target }
    }

    /// Ensure the intended external window holds focus before pasting on Windows.
    /// Always attempts to refocus `saved_target_hwnd` if it is still open — even when
    /// another process (notification toast, hotkey OSD, PowerToys, Game Bar) grabbed focus.
    /// Returns `Ok(hwnd)` if ready for `SendInput`, or `Err(notice)` if we should keep the
    /// transcript on the clipboard without faking `"Inserted"`.
    #[cfg(target_os = "windows")]
    fn prepare_windows_target(
        saved_target_hwnd: Option<isize>,
    ) -> Result<windows_sys::Win32::Foundation::HWND, String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

        let self_pid = std::process::id();
        let mut fg = unsafe { GetForegroundWindow() };

        if let Some(raw) = saved_target_hwnd {
            let target = raw as windows_sys::Win32::Foundation::HWND;
            let target_valid = !target.is_null() && unsafe { IsWindow(target) } != 0;
            if target_valid && Self::window_pid(target) != self_pid {
                if fg != target {
                    if Self::focus_window(target) {
                        fg = unsafe { GetForegroundWindow() };
                    } else {
                        return Err("Copied · press Ctrl+V".to_string());
                    }
                }
            }
        }

        let fg_pid = Self::window_pid(fg);
        if fg.is_null() || fg_pid == self_pid {
            return Err("Copied · press Ctrl+V".to_string());
        }
        if Self::is_target_blocked_by_uipi(fg) {
            return Err("Copied (Admin app) · Ctrl+V".to_string());
        }
        Ok(fg)
    }

    #[cfg(target_os = "windows")]
    fn send_key(vk: u16, key_up: bool, extended: bool) -> Result<(), InsertionError> {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC,
        };

        let mut flags = 0u32;
        if extended {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        if key_up {
            flags |= KEYEVENTF_KEYUP;
        }
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: scan,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        if sent != 1 {
            return Err(InsertionError::Failed(
                "SendInput failed — copied to clipboard, press Ctrl+V.".to_string(),
            ));
        }
        Ok(())
    }

    #[cfg(target_os = "windows")]
    fn release_held_modifiers() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU,
            VK_RSHIFT, VK_RWIN, VK_SPACE,
        };

        let modifiers: &[(u16, bool)] = &[
            (VK_LSHIFT, false),
            (VK_RSHIFT, false),
            (VK_LMENU, false),
            (VK_RMENU, true),
            (VK_LWIN, true),
            (VK_RWIN, true),
            (VK_LCONTROL, false),
            (VK_RCONTROL, true),
        ];

        // First give the user a short window to physically release shortcut keys (including Space
        // from Ctrl+Shift+Space so it never turns Ctrl+V into Ctrl+Space).
        let mut waited_ms = 0u64;
        while waited_ms < 500 {
            let any_mod = modifiers
                .iter()
                .any(|(vk, _)| unsafe { GetAsyncKeyState(*vk as i32) } < 0);
            let space_down = unsafe { GetAsyncKeyState(VK_SPACE as i32) } < 0;
            if !any_mod && !space_down {
                break;
            }
            thread::sleep(Duration::from_millis(15));
            waited_ms += 15;
        }

        // Force-release any modifier still logically held so Ctrl+V isn't turned into
        // Ctrl+Shift+V or Ctrl+Alt+V. When releasing Alt/Win, mask with unassigned VK 0xE8
        // so classic Windows apps do not jump focus into the menu bar / Start menu.
        let mut released_any = false;
        let mut released_menu_or_win = false;
        for (vk, extended) in modifiers {
            if unsafe { GetAsyncKeyState(*vk as i32) } < 0 {
                if matches!(*vk, VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN) {
                    released_menu_or_win = true;
                }
                let _ = Self::send_key(*vk, true, *extended);
                released_any = true;
            }
        }
        if released_menu_or_win {
            // Unassigned virtual key mask prevents solo Alt/Win key-up side effects.
            let _ = Self::send_key(0xE8, false, false);
            let _ = Self::send_key(0xE8, true, false);
        }
        if released_any {
            thread::sleep(Duration::from_millis(25));
        }
    }

    #[cfg(target_os = "windows")]
    fn trigger_shortcut_vk(modifier_vk: u16, key_vk: u16) -> Result<(), InsertionError> {
        Self::release_held_modifiers();
        Self::send_key(modifier_vk, false, false)?;
        thread::sleep(Duration::from_millis(25));
        Self::send_key(key_vk, false, false)?;
        thread::sleep(Duration::from_millis(30));
        let up_k = Self::send_key(key_vk, true, false);
        thread::sleep(Duration::from_millis(15));
        let up_m = Self::send_key(modifier_vk, true, false);
        up_k?;
        up_m?;
        Ok(())
    }

    fn trigger_paste_shortcut() -> Result<(), InsertionError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_LCONTROL, VK_V};
            Self::trigger_shortcut_vk(VK_LCONTROL, VK_V)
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

    /// Capture ONLY the currently selected text from an external app window without
    /// permanently altering or reading unrelated clipboard content.
    ///
    /// Returns:
    /// - `Ok(Some(text))` when a new selection was copied cleanly.
    /// - `Ok(None)` when the selection is empty or the app blocked copying.
    /// - `Err(reason)` when the target window is elevated (UIPI) or unavailable.
    pub fn capture_selection(target_hwnd: Option<isize>) -> Result<Option<String>, InsertionError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_C, VK_LCONTROL};

            let _fg = Self::prepare_windows_target(target_hwnd)
                .map_err(|notice| InsertionError::Failed(notice))?;

            let mut clipboard = Clipboard::new()
                .map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;
            let previous_text = clipboard.get_text().ok();
            let seq_before = Self::clipboard_sequence_number();

            Self::trigger_shortcut_vk(VK_LCONTROL, VK_C)?;

            // Poll clipboard sequence number instead of blindly reading stale clipboard data.
            let mut changed = false;
            let mut waited_ms = 0u64;
            while waited_ms < 380 {
                if Self::clipboard_sequence_number() != seq_before {
                    changed = true;
                    break;
                }
                thread::sleep(Duration::from_millis(20));
                waited_ms += 20;
            }

            if !changed {
                return Ok(None);
            }

            let copied = clipboard.get_text().ok().filter(|s| !s.is_empty());

            // Immediately restore previous text clipboard content (never leave user's
            // selection clobbering what they previously copied).
            if let Some(prev) = previous_text {
                let _ = Self::write_clipboard_with_retry(&mut clipboard, &prev);
            }

            Ok(copied)
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = target_hwnd;
            Err(InsertionError::Failed(
                "Selection capture is not implemented for this OS yet.".to_string(),
            ))
        }
    }

    /// Replace the selection in the exact saved target window only.
    /// Refuses to paste into an unrelated or closed window.
    pub fn replace_selection_in(
        target_hwnd: isize,
        text: &str,
    ) -> Result<InsertionOutcome, InsertionError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

            let target = target_hwnd as windows_sys::Win32::Foundation::HWND;
            if target.is_null() || unsafe { IsWindow(target) } == 0 {
                let mut cb = Clipboard::new()
                    .map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;
                Self::write_clipboard_with_retry(&mut cb, text)?;
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some("Target window closed — copied result, press Ctrl+V".to_string()),
                });
            }

            let focused = Self::focus_window(target);
            if !focused || unsafe { GetForegroundWindow() } != target {
                let mut cb = Clipboard::new()
                    .map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;
                Self::write_clipboard_with_retry(&mut cb, text)?;
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some("Could not refocus original app — copied, press Ctrl+V".to_string()),
                });
            }

            if Self::is_target_blocked_by_uipi(target) {
                let mut cb = Clipboard::new()
                    .map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;
                Self::write_clipboard_with_retry(&mut cb, text)?;
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some("App runs as Admin — copied, press Ctrl+V".to_string()),
                });
            }

            Self::new().insert_into(text, InsertionBehavior::AutoInsert, Some(target_hwnd))
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = target_hwnd;
            let _ = text;
            Err(InsertionError::Failed(
                "Selection replacement is not implemented for this OS yet.".to_string(),
            ))
        }
    }

    /// Delete the active selection in `target_hwnd` by refocusing it and sending Backspace.
    /// Does not touch the user's clipboard.
    pub fn delete_selection_in(target_hwnd: isize) -> Result<InsertionOutcome, InsertionError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_BACK;
            use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};

            let target = target_hwnd as windows_sys::Win32::Foundation::HWND;
            if target.is_null() || unsafe { IsWindow(target) } == 0 {
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some(
                        "Target window closed — nothing was deleted.".to_string(),
                    ),
                });
            }

            let focused = Self::focus_window(target);
            if !focused || unsafe { GetForegroundWindow() } != target {
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some(
                        "Could not refocus original app — select and press Backspace.".to_string(),
                    ),
                });
            }

            if Self::is_target_blocked_by_uipi(target) {
                return Ok(InsertionOutcome {
                    strategy: InsertionStrategy::ClipboardOnly,
                    message: Some(
                        "App runs as Admin — press Backspace manually to delete.".to_string(),
                    ),
                });
            }

            Self::release_held_modifiers();
            Self::send_key(VK_BACK, false, false)?;
            thread::sleep(Duration::from_millis(12));
            Self::send_key(VK_BACK, true, false)?;

            Ok(InsertionOutcome {
                strategy: InsertionStrategy::ClipboardPaste,
                message: Some("Deleted selection.".to_string()),
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = target_hwnd;
            Err(InsertionError::Failed(
                "Selection deletion is not implemented for this OS yet.".to_string(),
            ))
        }
    }

    pub fn insert_into(
        &self,
        text: &str,
        behavior: InsertionBehavior,
        target_hwnd: Option<isize>,
    ) -> Result<InsertionOutcome, InsertionError> {
        let mut clipboard =
            Clipboard::new().map_err(|e| InsertionError::Failed(format!("clipboard open: {e}")))?;

        if behavior == InsertionBehavior::ClipboardOnly {
            Self::write_clipboard_with_retry(&mut clipboard, text)?;
            return Ok(InsertionOutcome {
                strategy: InsertionStrategy::ClipboardOnly,
                message: Some("Copied · press Ctrl+V".to_string()),
            });
        }

        #[cfg(target_os = "windows")]
        let target_check = Self::prepare_windows_target(target_hwnd);

        #[cfg(target_os = "windows")]
        if let Err(notice) = target_check {
            // Keep final text safely on the clipboard (never overwrite with previous clipboard).
            Self::write_clipboard_with_retry(&mut clipboard, text)?;
            return Ok(InsertionOutcome {
                strategy: InsertionStrategy::ClipboardOnly,
                message: Some(notice),
            });
        }

        let _ = target_hwnd; // Silence unused warning on non-Windows targets.

        let previous_text = clipboard.get_text().ok();
        Self::write_clipboard_with_retry(&mut clipboard, text)?;

        #[cfg(target_os = "windows")]
        let seq_after_write = Self::clipboard_sequence_number();

        // Explicitly release the clipboard handle before simulating Ctrl+V so target apps
        // and Windows Clipboard History never contend on an open handle.
        drop(clipboard);

        // Give Windows clipboard listeners, Chromium/Electron apps, and target window time to settle.
        thread::sleep(Duration::from_millis(120));

        if let Err(err) = Self::trigger_paste_shortcut() {
            // Preserve the final text in the clipboard on paste failure.
            return Err(err);
        }

        // Restore previous clipboard text after a generous delay so slow web/Electron apps
        // finish reading CF_UNICODETEXT before the clipboard changes back.
        if let Some(prev) = previous_text {
            let restore_delay_ms = if text.len() > 4000 { 3200 } else { 2500 };
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(restore_delay_ms));
                #[cfg(target_os = "windows")]
                {
                    // Do not clobber anything the user copied in the meantime.
                    if Self::clipboard_sequence_number() != seq_after_write {
                        return;
                    }
                }
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
            });
        }

        Ok(InsertionOutcome {
            strategy: InsertionStrategy::ClipboardPaste,
            message: None,
        })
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
        self.insert_into(text, behavior, None)
            .map(|outcome| outcome.strategy)
    }
}
