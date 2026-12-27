//! Native OS implementations of `ApplicationContextProvider`.

use super::mapping::is_browser_identity;
use super::{ApplicationContext, ApplicationContextProvider, ContextError};

pub struct NativeContextProvider;

impl NativeContextProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for NativeContextProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ApplicationContextProvider for NativeContextProvider {
    fn current_context(&self) -> Result<ApplicationContext, ContextError> {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::Foundation::CloseHandle;
            use windows_sys::Win32::System::Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
            };
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
            };

            let hwnd = unsafe { GetForegroundWindow() };
            if hwnd.is_null() {
                return Err(ContextError::PlatformFailure(
                    "No foreground window detected".to_string(),
                ));
            }

            let mut title_buf = [0u16; 512];
            let title_len = unsafe { GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32) };
            let window_title = if title_len > 0 {
                Some(String::from_utf16_lossy(&title_buf[..title_len as usize]))
            } else {
                None
            };

            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };

            let mut exe_name = "unknown".to_string();
            let mut app_name = "Unknown".to_string();
            if pid != 0 {
                let proc_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                if !proc_handle.is_null() {
                    let mut path_buf = [0u16; 1024];
                    let mut path_len = path_buf.len() as u32;
                    let ok = unsafe {
                        QueryFullProcessImageNameW(proc_handle, 0, path_buf.as_mut_ptr(), &mut path_len)
                    };
                    unsafe { CloseHandle(proc_handle) };
                    if ok != 0 && path_len > 0 {
                        let full_path = String::from_utf16_lossy(&path_buf[..path_len as usize]);
                        if let Some(file_name) = std::path::Path::new(&full_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                        {
                            exe_name = file_name.to_string();
                            app_name = file_name
                                .strip_suffix(".exe")
                                .or_else(|| file_name.strip_suffix(".EXE"))
                                .unwrap_or(file_name)
                                .to_string();
                        }
                    }
                }
            }

            let is_browser = is_browser_identity(&app_name, &exe_name);
            Ok(ApplicationContext {
                app_name,
                app_id: exe_name,
                window_title,
                is_browser,
            })
        }

        #[cfg(target_os = "macos")]
        {
            let script = r#"
tell application "System Events"
    set frontApp to first application process whose frontmost is true
    set appName to name of frontApp
    set bundleId to bundle identifier of frontApp
    set winTitle to ""
    try
        set winTitle to name of front window of frontApp
    end try
    return appName & "||" & bundleId & "||" & winTitle
end tell
"#;
            let output = std::process::Command::new("osascript")
                .args(["-e", script])
                .output()
                .map_err(|e| ContextError::PlatformFailure(e.to_string()))?;

            if !output.status.success() {
                return Err(ContextError::PlatformFailure(
                    String::from_utf8_lossy(&output.stderr).trim().to_string(),
                ));
            }
            let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let mut parts = raw.splitn(3, "||");
            let app_name = parts.next().unwrap_or("Unknown").to_string();
            let app_id = parts.next().unwrap_or("unknown").to_string();
            let title_str = parts.next().unwrap_or("").trim().to_string();
            let window_title = if title_str.is_empty() { None } else { Some(title_str) };
            let is_browser = is_browser_identity(&app_name, &app_id);
            Ok(ApplicationContext {
                app_name,
                app_id,
                window_title,
                is_browser,
            })
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Err(ContextError::Unsupported)
        }
    }
}
