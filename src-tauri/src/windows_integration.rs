use std::path::Path;

use crate::models::RunningApplication;

#[cfg(windows)]
#[allow(non_snake_case, dead_code)]
mod win32 {
    use std::mem::size_of;

    pub const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;
    pub const INVALID_HANDLE_VALUE: isize = -1;
    pub const MAX_PATH: usize = 260;

    #[repr(C)]
    pub struct ProcessEntry32W {
        pub size: u32,
        pub usage: u32,
        pub process_id: u32,
        pub default_heap_id: usize,
        pub module_id: u32,
        pub thread_count: u32,
        pub parent_process_id: u32,
        pub base_priority: i32,
        pub flags: u32,
        pub executable_file: [u16; MAX_PATH],
    }

    impl ProcessEntry32W {
        pub fn new() -> Self {
            Self {
                size: size_of::<Self>() as u32,
                usage: 0,
                process_id: 0,
                default_heap_id: 0,
                module_id: 0,
                thread_count: 0,
                parent_process_id: 0,
                base_priority: 0,
                flags: 0,
                executable_file: [0; MAX_PATH],
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> isize;
        pub fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        pub fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        pub fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> isize;
        pub fn QueryFullProcessImageNameW(
            process: isize,
            flags: u32,
            executable_name: *mut u16,
            size: *mut u32,
        ) -> i32;
        pub fn CloseHandle(handle: isize) -> i32;
    }
}

#[cfg(windows)]
pub fn sync_autostart(enabled: bool) -> Result<(), String> {
    use std::env;
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    const STARTUP_VALUE: &str = "BetterM913";

    let run = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            winreg::enums::KEY_SET_VALUE | winreg::enums::KEY_QUERY_VALUE,
        )
        .map_err(|error| {
            format!("The Windows startup registry key could not be opened: {error}")
        })?;

    if enabled {
        let executable = env::current_exe()
            .map_err(|error| format!("The application path could not be determined: {error}"))?;
        let command = format!("\"{}\" --background", executable.display());
        run.set_value(STARTUP_VALUE, &command)
            .map_err(|error| format!("Windows startup could not be enabled: {error}"))?;
    } else {
        match run.delete_value(STARTUP_VALUE) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Windows startup could not be disabled: {error}")),
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn sync_autostart(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn process_path(process_id: u32) -> Option<String> {
    use win32::*;

    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process == 0 || process == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buffer = vec![0u16; 32_768];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        let _ = CloseHandle(process);
        if result == 0 || length == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buffer[..length as usize]))
    }
}

#[cfg(windows)]
pub fn list_running_applications() -> Result<Vec<RunningApplication>, String> {
    use std::collections::BTreeMap;
    use win32::*;

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(format!(
                "The process list could not be read: {}",
                std::io::Error::last_os_error()
            ));
        }

        let mut entry = ProcessEntry32W::new();
        let mut apps = BTreeMap::<String, RunningApplication>::new();
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        while has_entry {
            let process_id = entry.process_id;
            if process_id > 4 {
                if let Some(path) = process_path(process_id) {
                    let executable = std::path::Path::new(&path)
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or(&path)
                        .to_owned();
                    apps.entry(path.to_ascii_lowercase())
                        .or_insert(RunningApplication {
                            executable,
                            path,
                            process_id,
                        });
                }
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        }
        let _ = CloseHandle(snapshot);

        let mut values: Vec<_> = apps.into_values().collect();
        values.sort_by(|left, right| {
            left.executable
                .to_ascii_lowercase()
                .cmp(&right.executable.to_ascii_lowercase())
        });
        Ok(values)
    }
}

#[cfg(not(windows))]
pub fn list_running_applications() -> Result<Vec<RunningApplication>, String> {
    Ok(Vec::new())
}

#[cfg(windows)]
pub fn open_folder(path: &Path) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("The folder could not be opened: {error}"))
}

#[cfg(not(windows))]
pub fn open_folder(_path: &Path) -> Result<(), String> {
    Err("Opening folders is only available on Windows.".into())
}

#[cfg(windows)]
pub fn open_windows_mouse_settings() -> Result<(), String> {
    std::process::Command::new("cmd.exe")
        .args(["/C", "start", "", "ms-settings:mouse"])
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Windows mouse settings could not be opened: {error}"))
}

#[cfg(not(windows))]
pub fn open_windows_mouse_settings() -> Result<(), String> {
    Err("Windows mouse settings are only available on Windows.".into())
}
