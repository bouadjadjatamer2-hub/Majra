//! Windows integration the Tauri shell used to get from plugins: single instance, start at
//! login, `majra://` links, file/folder opening and the clipboard.

use std::path::{Path, PathBuf};
use std::process::Command;

use tokio::sync::broadcast;

use crate::AppEvent;

/// The window opens hidden when the login entry asked for it (`--minimized`) or when the
/// user chose to start in the background. A manual launch follows the setting only, so a
/// shortcut still opens the window unless the user wants otherwise.
pub fn should_start_hidden(setting: bool, args: impl IntoIterator<Item = String>) -> bool {
    setting || args.into_iter().any(|arg| arg == "--minimized")
}

/// A cold start from `majra://open` arrives as a command-line argument.
pub fn launched_from_link(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter()
        .any(|arg| arg.to_ascii_lowercase().starts_with("majra://"))
}

fn open_path(path: &Path, reveal: bool) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("path does not exist: {}", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("explorer");
        if reveal {
            // `explorer` parses its own command line, not the C runtime rules, so the
            // `/select,"<path>"` switch has to reach it unescaped.
            command.raw_arg(format!("/select,\"{}\"", path.display()));
        } else {
            command.arg(path);
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = Command::new("open");
        if reveal {
            command.arg("-R").arg(path);
        } else {
            command.arg(path);
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = reveal;
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

pub fn open_folder(path: String) -> Result<(), String> {
    open_path(&PathBuf::from(path), false)
}

pub fn reveal_path(path: String) -> Result<(), String> {
    open_path(&PathBuf::from(path), true)
}

/// Open a finished download with the program Windows associates with it. A folder (an
/// extracted archive) opens in Explorer instead of being handed to a file handler.
pub fn open_file(path: String) -> Result<(), String> {
    let path = PathBuf::from(path);
    if !path.exists() {
        return Err(format!("path does not exist: {}", path.display()));
    }
    if path.is_dir() {
        return open_path(&path, false);
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let file: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // ShellExecuteW returns a value greater than 32 on success.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if result as isize > 32 {
            Ok(())
        } else {
            Err(format!("no program is registered for {}", path.display()))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        open_path(&path, false)
    }
}

/// Only web links leave the app through the shell; a `file:` or custom-scheme URL is refused
/// so a crafted page cannot turn a "more info" button into a local program launch.
pub fn open_url(url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|error| error.to_string())?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("only http and https links can be opened".into());
    }
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");
    command
        .arg(parsed.as_str())
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Read the clipboard for the optional "watch for copied links" feature. Only polled while
/// the user has the setting switched on.
pub fn read_clipboard() -> Result<String, String> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "windows")]
fn run_reg(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

    let output = Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

const AUTOSTART_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const AUTOSTART_VALUE: &str = "Majra";

/// Keep `HKCU\...\Run` in step with the "start at login" preference. The login entry is a
/// background start (`--minimized`): no window, just the tray and the browser bridge.
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

        if enabled {
            let exe = std::env::current_exe().map_err(|error| error.to_string())?;
            let value = format!("\"{}\" --minimized", exe.display());
            run_reg(&[
                "add",
                AUTOSTART_KEY,
                "/v",
                AUTOSTART_VALUE,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ])
        } else {
            // Nothing to remove is already the wanted state, and `reg delete` would say so
            // with a non-zero exit code.
            let query = Command::new("reg")
                .args(["query", AUTOSTART_KEY, "/v", AUTOSTART_VALUE])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|error| error.to_string())?;
            if !query.status.success() {
                return Ok(());
            }
            run_reg(&["delete", AUTOSTART_KEY, "/v", AUTOSTART_VALUE, "/f"])
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = enabled;
        Err("start at login is only wired on Windows".into())
    }
}

/// A portable build has no installer to write the scheme, so register it on first run. A
/// failure (a locked registry, a managed machine) only means the extension's wake button
/// cannot start Majra; everything else still works.
pub fn register_deep_link() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let icon = format!("\"{}\",0", exe.display());
        let command = format!("\"{}\" \"%1\"", exe.display());
        let base = r"HKCU\Software\Classes\majra";
        run_reg(&["add", base, "/ve", "/d", "URL:Majra Download Manager", "/f"])?;
        run_reg(&[
            "add",
            base,
            "/v",
            "URL Protocol",
            "/t",
            "REG_SZ",
            "/d",
            "",
            "/f",
        ])?;
        run_reg(&[
            "add",
            &format!("{base}\\DefaultIcon"),
            "/ve",
            "/d",
            &icon,
            "/f",
        ])?;
        run_reg(&[
            "add",
            &format!("{base}\\shell\\open\\command"),
            "/ve",
            "/d",
            &command,
            "/f",
        ])?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// What `acquire_single_instance` found.
pub enum Instance {
    /// This process owns the app mutex. Keep the guard alive for the whole run.
    Primary(InstanceGuard),
    /// Another copy is already running and has been asked to come forward.
    Secondary,
}

#[cfg(target_os = "windows")]
mod instance {
    use super::*;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE, SYNCHRONIZATION_SYNCHRONIZE,
    };

    const MUTEX_NAME: &str = "Local\\app.majra.desktop.instance";
    const WAKE_NAME: &str = "Local\\app.majra.desktop.wake";

    /// Owns the single-instance mutex and the auto-reset event a second launch signals.
    /// The OS closes both handles when the process exits, so there is no `Drop` (closing
    /// the event under the waiter thread would be a use-after-close).
    pub struct InstanceGuard {
        _mutex: HANDLE,
        wake: HANDLE,
    }

    fn wide(name: &str) -> Vec<u16> {
        name.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn acquire() -> Instance {
        let mutex_name = wide(MUTEX_NAME);
        let wake_name = wide(WAKE_NAME);
        unsafe {
            SetLastError(0);
            let mutex = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
            if mutex.is_null() {
                // Could not create the mutex at all: run normally rather than refusing to start.
                return Instance::Primary(InstanceGuard {
                    _mutex: mutex,
                    wake: std::ptr::null_mut(),
                });
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(mutex);
                // A second launch (or a `majra://open` link from the extension) belongs to the
                // running copy: signal it and leave. The login entry's `--minimized` second
                // copy is ignored by the first copy's UI, see `should_start_hidden`.
                let event = OpenEventW(
                    EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                    0,
                    wake_name.as_ptr(),
                );
                if !event.is_null() {
                    SetEvent(event);
                    CloseHandle(event);
                }
                return Instance::Secondary;
            }
            let wake = CreateEventW(std::ptr::null(), 0, 0, wake_name.as_ptr());
            Instance::Primary(InstanceGuard {
                _mutex: mutex,
                wake,
            })
        }
    }

    impl InstanceGuard {
        /// Wake the primary window when another copy asks for it. Runs on a tiny dedicated
        /// thread because `WaitForSingleObject` blocks.
        pub fn spawn_wake_listener(&self, tx: broadcast::Sender<AppEvent>) {
            if self.wake.is_null() {
                return;
            }
            // Raw HANDLEs are not `Send`; the integer round-trip is valid because the guard
            // keeps the event open for the process lifetime.
            let wake = self.wake as usize;
            let _ = std::thread::Builder::new()
                .name("majra-wake".into())
                .spawn(move || loop {
                    let result = unsafe { WaitForSingleObject(wake as HANDLE, INFINITE) };
                    if result != WAIT_OBJECT_0 {
                        break;
                    }
                    let _ = tx.send(AppEvent::Wake);
                });
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod instance {
    use super::*;

    pub struct InstanceGuard;

    impl InstanceGuard {
        pub fn spawn_wake_listener(&self, _tx: broadcast::Sender<AppEvent>) {}
    }

    pub fn acquire() -> Instance {
        Instance::Primary(InstanceGuard)
    }
}

pub use instance::{acquire as acquire_single_instance, InstanceGuard};

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn the_login_entry_starts_in_the_background() {
        assert!(should_start_hidden(
            false,
            args(&["majra-desktop.exe", "--minimized"])
        ));
    }

    #[test]
    fn a_manual_launch_follows_the_setting() {
        assert!(!should_start_hidden(false, args(&["majra-desktop.exe"])));
        assert!(should_start_hidden(true, args(&["majra-desktop.exe"])));
    }

    #[test]
    fn a_link_start_is_recognised_case_insensitively() {
        assert!(launched_from_link(args(&[
            "majra-desktop.exe",
            "majra://open"
        ])));
        assert!(launched_from_link(args(&["MAJRA://open"])));
        assert!(!launched_from_link(args(&[
            "majra-desktop.exe",
            "--minimized"
        ])));
    }

    #[test]
    fn only_web_links_can_be_opened() {
        assert!(open_url("file:///C:/Windows/System32/cmd.exe".into()).is_err());
        assert!(open_url("javascript:alert(1)".into()).is_err());
        assert!(open_url("not a url".into()).is_err());
    }
}
