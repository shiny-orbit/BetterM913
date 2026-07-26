use std::sync::mpsc::{self, Receiver};

#[cfg(windows)]
#[allow(non_snake_case)]
mod win32 {
    use std::sync::{mpsc::Sender, Mutex, OnceLock};

    pub const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
    pub const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
    pub static EVENT_SENDER: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

    #[repr(C)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    #[repr(C)]
    pub struct Message {
        pub hwnd: isize,
        pub message: u32,
        pub w_param: usize,
        pub l_param: isize,
        pub time: u32,
        pub point: Point,
        pub private: u32,
    }

    pub type WinEventProc = unsafe extern "system" fn(isize, u32, isize, i32, i32, u32, u32);

    #[link(name = "user32")]
    extern "system" {
        pub fn GetForegroundWindow() -> isize;
        pub fn GetWindowThreadProcessId(window: isize, process_id: *mut u32) -> u32;
        pub fn SetWinEventHook(
            event_min: u32,
            event_max: u32,
            module: isize,
            callback: Option<WinEventProc>,
            process_id: u32,
            thread_id: u32,
            flags: u32,
        ) -> isize;
        pub fn UnhookWinEvent(hook: isize) -> i32;
        pub fn GetMessageW(message: *mut Message, window: isize, minimum: u32, maximum: u32)
            -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn OpenProcess(access: u32, inherit_handle: i32, process_id: u32) -> isize;
        pub fn QueryFullProcessImageNameW(
            process: isize,
            flags: u32,
            executable_name: *mut u16,
            size: *mut u32,
        ) -> i32;
        pub fn CloseHandle(handle: isize) -> i32;
    }

    pub unsafe extern "system" fn foreground_event(
        _hook: isize,
        _event: u32,
        _window: isize,
        _object: i32,
        _child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if let Some(sender) = EVENT_SENDER.get() {
            let _ = sender.lock().map(|sender| sender.send(()));
        }
    }
}

#[cfg(windows)]
pub fn current_executable() -> Option<String> {
    use win32::*;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x0000_1000;

    unsafe {
        let window = GetForegroundWindow();
        if window == 0 {
            return None;
        }
        let mut process_id = 0u32;
        GetWindowThreadProcessId(window, &mut process_id);
        if process_id == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process == 0 || process == -1 {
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

#[cfg(not(windows))]
pub fn current_executable() -> Option<String> {
    None
}

/// Returns a receiver that fires immediately when Windows changes the
/// foreground window. The caller may still use a timeout as a fallback.
#[cfg(windows)]
pub fn subscribe() -> Receiver<()> {
    use std::{mem::zeroed, thread};
    use win32::*;

    let (sender, receiver) = mpsc::channel();
    let _ = EVENT_SENDER.set(std::sync::Mutex::new(sender.clone()));
    thread::spawn(move || unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            0,
            Some(foreground_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let _ = sender.send(());
        if hook == 0 {
            return;
        }
        let mut message: Message = zeroed();
        while GetMessageW(&mut message, 0, 0, 0) > 0 {}
        let _ = UnhookWinEvent(hook);
    });
    receiver
}

#[cfg(not(windows))]
pub fn subscribe() -> Receiver<()> {
    let (_sender, receiver) = mpsc::channel();
    receiver
}
