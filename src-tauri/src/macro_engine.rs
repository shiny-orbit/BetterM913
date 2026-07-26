use std::{
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use tauri::{AppHandle, Emitter, Manager};

use crate::{
    macro_script,
    models::{MacroAction, MouseButton},
    state::AppState,
};

static MACRO_RUNTIME_READY: AtomicBool = AtomicBool::new(false);

fn normalize_key_name(raw: &str) -> String {
    raw.trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|character| !matches!(character, ' ' | '-' | '_'))
        .collect()
}

fn is_supported_key(raw: &str) -> bool {
    let key = normalize_key_name(raw);
    match key.as_str() {
        "CTRL" | "CONTROL" | "LCTRL" | "RCTRL" | "SHIFT" | "LSHIFT" | "RSHIFT" | "ALT" | "LALT"
        | "RALT" | "ALTGR" | "WIN" | "META" | "SUPER" | "LWIN" | "RWIN" | "ENTER" | "RETURN"
        | "ESC" | "ESCAPE" | "TAB" | "SPACE" | "BACKSPACE" | "DELETE" | "DEL" | "INSERT"
        | "INS" | "HOME" | "END" | "PAGEUP" | "PGUP" | "PAGEDOWN" | "PGDN" | "LEFT" | "UP"
        | "RIGHT" | "DOWN" | "VOLUMEUP" | "VOLUMEDOWN" | "VOLUMEMUTE" | "MUTE"
        | "MEDIAPLAYPAUSE" | "PLAYPAUSE" | "MEDIASTOP" | "MEDIANEXT" | "NEXTTRACK"
        | "MEDIAPREV" | "PREVTRACK" | "PRINTSCREEN" | "CAPSLOCK" | "NUMLOCK" => true,
        _ if key.len() == 1 => key.as_bytes()[0].is_ascii_alphanumeric(),
        _ if key.starts_with('F') => key[1..]
            .parse::<u8>()
            .is_ok_and(|number| (1..=24).contains(&number)),
        _ => false,
    }
}

pub fn is_ready() -> bool {
    MACRO_RUNTIME_READY.load(Ordering::Relaxed)
}

pub fn start(app: AppHandle) {
    #[cfg(windows)]
    windows_runtime::start(app);

    #[cfg(not(windows))]
    let _ = app;
}

pub fn cancel_all() {
    #[cfg(windows)]
    windows_runtime::cancel_all();
}

pub fn validate(actions: &[MacroAction]) -> Result<(), String> {
    for action in actions {
        match action {
            MacroAction::KeyCombo { keys } => {
                if keys.is_empty()
                    || keys.len() > 12
                    || keys.iter().any(|key| !is_supported_key(key))
                {
                    return Err(
                        "Keyboard shortcuts must contain between 1 and 12 supported keys.".into(),
                    );
                }
            }
            MacroAction::Text { text } if text.len() > 100_000 => {
                return Err("Macro text is too long.".into());
            }
            MacroAction::Delay { milliseconds } if *milliseconds > 86_400_000 => {
                return Err("Macro delays cannot exceed 24 hours.".into());
            }
            MacroAction::Launch {
                executable,
                arguments,
            } => {
                if executable.trim().is_empty() {
                    return Err("The program path is empty.".into());
                }
                if executable.contains('\0')
                    || arguments.iter().any(|argument| argument.contains('\0'))
                {
                    return Err("Program paths and arguments cannot contain NUL characters.".into());
                }
            }
            MacroAction::MouseClick { clicks, .. } if !(1..=10).contains(clicks) => {
                return Err("Mouse click actions must use between 1 and 10 clicks.".into());
            }
            MacroAction::Script { source } => {
                let compiled = macro_script::compile(source)?;
                validate(&compiled)?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn execute(app: &AppHandle, actions: &[MacroAction]) -> Result<(), String> {
    let token = Arc::new(AtomicBool::new(true));
    execute_with_cancel(app, actions, &token)
}

fn execute_with_cancel(
    app: &AppHandle,
    actions: &[MacroAction],
    token: &Arc<AtomicBool>,
) -> Result<(), String> {
    for action in actions {
        if !token.load(Ordering::Relaxed) {
            return Ok(());
        }
        match action {
            MacroAction::Delay { milliseconds } => cancellable_sleep(*milliseconds, token),
            MacroAction::Launch {
                executable,
                arguments,
            } => {
                if executable.trim().is_empty() {
                    return Err("The program path is empty.".into());
                }
                Command::new(executable)
                    .args(arguments)
                    .spawn()
                    .map_err(|error| format!("{executable} could not be started: {error}"))?;
            }
            MacroAction::Profile { profile_id } => {
                let state = app.state::<AppState>();
                let changed = state
                    .activate_profile(profile_id)
                    .map_err(|error| error.to_string())?;
                if changed {
                    cancel_all();
                    let _ = app.emit("active-profile-changed", profile_id.clone());
                    crate::profile_engine::schedule_apply(
                        app.clone(),
                        profile_id.clone(),
                        Duration::from_millis(0),
                    );
                }
            }
            MacroAction::Disabled => {}
            MacroAction::KeyCombo { keys } => send_key_combo(keys)?,
            MacroAction::Text { text } => send_text(text)?,
            MacroAction::MouseClick { button, clicks } => {
                send_mouse_click(*button, (*clicks).clamp(1, 10))?
            }
            MacroAction::MouseWheel { delta, horizontal } => send_mouse_wheel(*delta, *horizontal)?,
            MacroAction::Script { source } => {
                let compiled = macro_script::compile(source)?;
                execute_with_cancel(app, &compiled, token)?;
            }
        }
    }
    Ok(())
}

fn cancellable_sleep(milliseconds: u64, token: &Arc<AtomicBool>) {
    let mut remaining = milliseconds;
    while remaining > 0 && token.load(Ordering::Relaxed) {
        let slice = remaining.min(20);
        thread::sleep(Duration::from_millis(slice));
        remaining -= slice;
    }
}

#[cfg(windows)]
fn send_key_combo(keys: &[String]) -> Result<(), String> {
    windows_runtime::send_key_combo(keys)
}

#[cfg(not(windows))]
fn send_key_combo(_keys: &[String]) -> Result<(), String> {
    Err("Keyboard input is only available on Windows.".into())
}

#[cfg(windows)]
fn send_text(text: &str) -> Result<(), String> {
    windows_runtime::send_text(text)
}

#[cfg(not(windows))]
fn send_text(_text: &str) -> Result<(), String> {
    Err("Text input is only available on Windows.".into())
}

#[cfg(windows)]
fn send_mouse_click(button: MouseButton, clicks: u8) -> Result<(), String> {
    windows_runtime::send_mouse_click(button, clicks)
}

#[cfg(not(windows))]
fn send_mouse_click(_button: MouseButton, _clicks: u8) -> Result<(), String> {
    Err("Mouse input is only available on Windows.".into())
}

#[cfg(windows)]
fn send_mouse_wheel(delta: i32, horizontal: bool) -> Result<(), String> {
    windows_runtime::send_mouse_wheel(delta, horizontal)
}

#[cfg(not(windows))]
fn send_mouse_wheel(_delta: i32, _horizontal: bool) -> Result<(), String> {
    Err("Mouse input is only available on Windows.".into())
}

#[cfg(windows)]
#[allow(non_snake_case, dead_code)]
mod windows_runtime {
    use std::{
        array,
        mem::{size_of, zeroed},
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc, Mutex, MutexGuard, OnceLock,
        },
        thread,
    };

    use tauri::{AppHandle, Emitter, Manager};

    use crate::{
        macro_engine,
        models::{ButtonBinding, MacroTrigger, MouseButton},
        state::AppState,
    };

    const HOOK_COUNT: usize = 12;
    const WH_KEYBOARD_LL: i32 = 13;
    const HC_ACTION: i32 = 0;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_KEYUP: u32 = 0x0101;
    const WM_SYSKEYDOWN: u32 = 0x0104;
    const WM_SYSKEYUP: u32 = 0x0105;
    const VK_F13: u32 = 0x7c;
    const LLKHF_INJECTED: u32 = 0x10;

    const INPUT_MOUSE: u32 = 0;
    const INPUT_KEYBOARD: u32 = 1;
    const KEYEVENTF_SCANCODE: u32 = 0x0008;
    const KEYEVENTF_KEYUP: u32 = 0x0002;
    const KEYEVENTF_UNICODE: u32 = 0x0004;
    const MOUSEEVENTF_LEFTDOWN: u32 = 0x0002;
    const MOUSEEVENTF_LEFTUP: u32 = 0x0004;
    const MOUSEEVENTF_RIGHTDOWN: u32 = 0x0008;
    const MOUSEEVENTF_RIGHTUP: u32 = 0x0010;
    const MOUSEEVENTF_MIDDLEDOWN: u32 = 0x0020;
    const MOUSEEVENTF_MIDDLEUP: u32 = 0x0040;
    const MOUSEEVENTF_XDOWN: u32 = 0x0080;
    const MOUSEEVENTF_XUP: u32 = 0x0100;
    const MOUSEEVENTF_WHEEL: u32 = 0x0800;
    const MOUSEEVENTF_HWHEEL: u32 = 0x1000;

    static APP: OnceLock<AppHandle> = OnceLock::new();
    static RUNTIME: OnceLock<Mutex<RuntimeState>> = OnceLock::new();

    fn lock_runtime() -> Option<MutexGuard<'static, RuntimeState>> {
        RUNTIME.get().map(|runtime| {
            runtime.lock().unwrap_or_else(|poisoned| {
                let guard = poisoned.into_inner();
                if let Some(app) = APP.get() {
                    let _ = app.emit(
                        "macro-error",
                        "The macro runtime recovered from an internal lock error.",
                    );
                }
                guard
            })
        })
    }

    struct RuntimeState {
        pressed: [bool; HOOK_COUNT],
        toggled: [bool; HOOK_COUNT],
        active_trigger: [MacroTrigger; HOOK_COUNT],
        tokens: [Option<Arc<AtomicBool>>; HOOK_COUNT],
    }

    impl RuntimeState {
        fn new() -> Self {
            Self {
                pressed: [false; HOOK_COUNT],
                toggled: [false; HOOK_COUNT],
                active_trigger: [MacroTrigger::Press; HOOK_COUNT],
                tokens: array::from_fn(|_| None),
            }
        }
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Message {
        hwnd: isize,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        point: Point,
        private: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyboardHookData {
        virtual_key: u32,
        scan_code: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct KeyboardInput {
        virtual_key: u16,
        scan_code: u16,
        flags: u32,
        time: u32,
        extra_info: usize,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct HardwareInput {
        message: u32,
        parameter_low: u16,
        parameter_high: u16,
    }

    #[repr(C)]
    union InputData {
        mouse: MouseInput,
        keyboard: KeyboardInput,
        hardware: HardwareInput,
    }

    #[repr(C)]
    struct Input {
        kind: u32,
        data: InputData,
    }

    type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(module_name: *const u16) -> isize;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowsHookExW(
            id_hook: i32,
            callback: Option<HookProc>,
            module: isize,
            thread_id: u32,
        ) -> isize;
        fn CallNextHookEx(hook: isize, code: i32, w_param: usize, l_param: isize) -> isize;
        fn UnhookWindowsHookEx(hook: isize) -> i32;
        fn GetMessageW(message: *mut Message, window: isize, minimum: u32, maximum: u32) -> i32;
        fn SendInput(count: u32, inputs: *const Input, size: i32) -> u32;
        fn MapVirtualKeyW(code: u32, map_type: u32) -> u32;
    }

    pub(super) fn start(app: AppHandle) {
        let _ = APP.set(app.clone());
        RUNTIME.get_or_init(|| Mutex::new(RuntimeState::new()));

        thread::spawn(move || loop {
            unsafe {
                let module = GetModuleHandleW(std::ptr::null());
                let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_hook), module, 0);
                if hook == 0 {
                    super::MACRO_RUNTIME_READY.store(false, Ordering::Relaxed);
                    let _ = app.emit(
                        "macro-error",
                        "The global F13–F24 macro hook could not be started. Retrying…",
                    );
                    thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }

                super::MACRO_RUNTIME_READY.store(true, Ordering::Relaxed);
                let _ = app.emit("macro-runtime-ready", HOOK_COUNT as i32);
                let mut message: Message = zeroed();
                while GetMessageW(&mut message, 0, 0, 0) > 0 {}
                let _ = UnhookWindowsHookEx(hook);
                super::MACRO_RUNTIME_READY.store(false, Ordering::Relaxed);
                let _ = app.emit(
                    "macro-error",
                    "The macro hook stopped unexpectedly. Restarting…",
                );
            }
            thread::sleep(std::time::Duration::from_secs(1));
        });
    }

    unsafe extern "system" fn keyboard_hook(code: i32, w_param: usize, l_param: isize) -> isize {
        if code == HC_ACTION && l_param != 0 {
            let data = &*(l_param as *const KeyboardHookData);
            if (VK_F13..VK_F13 + HOOK_COUNT as u32).contains(&data.virtual_key)
                && data.flags & LLKHF_INJECTED == 0
            {
                if let Some((index, binding)) = active_binding_for_key(data.virtual_key) {
                    let consume = binding.consume_hotkey;
                    let key_label = format!("F{}", data.virtual_key - VK_F13 + 13);
                    match w_param as u32 {
                        WM_KEYDOWN | WM_SYSKEYDOWN => dispatch_key_down(index, binding, key_label),
                        WM_KEYUP | WM_SYSKEYUP => dispatch_key_up(index),
                        _ => {}
                    }
                    if consume {
                        return 1;
                    }
                }
            }
        }
        CallNextHookEx(0, code, w_param, l_param)
    }

    fn active_binding_for_key(virtual_key: u32) -> Option<(usize, ButtonBinding)> {
        let app = APP.get()?;
        let state = app.state::<AppState>();
        let data = state.data.read();
        let hotkey = format!("F{}", virtual_key - VK_F13 + 13);
        data.profiles
            .iter()
            .find(|profile| profile.id == data.active_profile_id)
            .and_then(|profile| {
                profile
                    .buttons
                    .iter()
                    .enumerate()
                    .find_map(|(index, binding)| {
                        binding
                            .hotkey
                            .eq_ignore_ascii_case(&hotkey)
                            .then(|| (index, binding.clone()))
                    })
            })
    }

    fn dispatch_key_down(index: usize, binding: ButtonBinding, key_label: String) {
        let app = match APP.get() {
            Some(app) => app.clone(),
            None => return,
        };
        let Some(mut state) = lock_runtime() else {
            return;
        };
        if state.pressed[index] {
            return;
        }
        state.pressed[index] = true;
        state.active_trigger[index] = binding.trigger;

        if binding.cancel_previous {
            if let Some(previous) = state.tokens[index].take() {
                previous.store(false, Ordering::Relaxed);
            }
        }

        if matches!(binding.trigger, MacroTrigger::Toggle) {
            state.toggled[index] = !state.toggled[index];
            if !state.toggled[index] {
                if let Some(token) = state.tokens[index].take() {
                    token.store(false, Ordering::Relaxed);
                }
                let _ = app.emit(
                    "macro-hotkey-event",
                    format!("{} · {} off", binding.label, key_label),
                );
                return;
            }
        }

        let token = Arc::new(AtomicBool::new(true));
        state.tokens[index] = Some(token.clone());
        drop(state);
        let _ = app.emit(
            "macro-hotkey-event",
            format!("{} · {} active", binding.label, key_label),
        );

        thread::spawn(move || {
            run_binding(&app, index, binding, token.clone());
            clear_token(index, &token);
        });
    }

    fn dispatch_key_up(index: usize) {
        let Some(mut state) = lock_runtime() else {
            return;
        };
        state.pressed[index] = false;
        if matches!(state.active_trigger[index], MacroTrigger::WhileHeld) {
            if let Some(token) = &state.tokens[index] {
                token.store(false, Ordering::Relaxed);
            }
        }
    }

    fn run_binding(app: &AppHandle, index: usize, binding: ButtonBinding, token: Arc<AtomicBool>) {
        loop {
            if !token.load(Ordering::Relaxed) {
                break;
            }
            if let Err(error) = macro_engine::execute_with_cancel(app, &binding.actions, &token) {
                let _ = app.emit("macro-error", format!("{}: {error}", binding.label));
                break;
            }

            match binding.trigger {
                MacroTrigger::Press => break,
                MacroTrigger::WhileHeld if !is_pressed(index) => break,
                MacroTrigger::Toggle if !is_toggled(index) => break,
                _ => {}
            }
            macro_engine::cancellable_sleep(binding.repeat_interval_ms.clamp(25, 60_000), &token);
        }

        if matches!(binding.trigger, MacroTrigger::Toggle) && !token.load(Ordering::Relaxed) {
            if let Some(mut state) = lock_runtime() {
                state.toggled[index] = false;
            }
        }
    }

    fn clear_token(index: usize, token: &Arc<AtomicBool>) {
        let Some(mut state) = lock_runtime() else {
            return;
        };
        if state.tokens[index]
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, token))
        {
            state.tokens[index] = None;
        }
    }

    fn is_pressed(index: usize) -> bool {
        lock_runtime().is_some_and(|state| state.pressed[index])
    }

    fn is_toggled(index: usize) -> bool {
        lock_runtime().is_some_and(|state| state.toggled[index])
    }

    fn key_input(virtual_key: u16, scan_code: u16, flags: u32) -> Input {
        Input {
            kind: INPUT_KEYBOARD,
            data: InputData {
                keyboard: KeyboardInput {
                    virtual_key,
                    scan_code,
                    flags,
                    time: 0,
                    extra_info: 0,
                },
            },
        }
    }

    fn mouse_input(mouse_data: u32, flags: u32) -> Input {
        Input {
            kind: INPUT_MOUSE,
            data: InputData {
                mouse: MouseInput {
                    dx: 0,
                    dy: 0,
                    mouse_data,
                    flags,
                    time: 0,
                    extra_info: 0,
                },
            },
        }
    }

    fn submit(inputs: &[Input]) -> Result<(), String> {
        let inserted = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<Input>() as i32,
            )
        };
        if inserted != inputs.len() as u32 {
            return Err(format!(
                "Windows accepted only {inserted} of {} inputs. The target application may be running with higher privileges.",
                inputs.len()
            ));
        }
        Ok(())
    }

    pub(super) fn cancel_all() {
        let Some(mut state) = lock_runtime() else {
            return;
        };
        for token in &mut state.tokens {
            if let Some(token) = token.take() {
                token.store(false, Ordering::Relaxed);
            }
        }
        state.toggled.fill(false);
        state.pressed.fill(false);
        state.active_trigger.fill(MacroTrigger::Press);
    }

    pub(super) fn send_key_combo(keys: &[String]) -> Result<(), String> {
        if keys.is_empty() {
            return Ok(());
        }
        let virtual_keys: Vec<u16> = keys
            .iter()
            .map(|key| virtual_key(key))
            .collect::<Result<_, _>>()?;
        let mut inputs = Vec::with_capacity(virtual_keys.len() * 2);
        for key in &virtual_keys {
            inputs.push(key_input_with_scan_code(*key, false));
        }
        for key in virtual_keys.iter().rev() {
            inputs.push(key_input_with_scan_code(*key, true));
        }
        submit(&inputs)
    }

    fn key_input_with_scan_code(virtual_key: u16, keyup: bool) -> Input {
        // VK_SHIFT is ambiguous to some applications when SendInput is used
        // without a scan code. MapVirtualKeyW preserves VK_LSHIFT/VK_RSHIFT
        // (and the corresponding left/right Ctrl and Alt variants).
        let scan_code = unsafe { MapVirtualKeyW(virtual_key as u32, 0) as u16 };
        let flags = KEYEVENTF_SCANCODE | if keyup { KEYEVENTF_KEYUP } else { 0 };
        key_input(0, scan_code, flags)
    }

    pub(super) fn send_text(text: &str) -> Result<(), String> {
        let mut inputs = Vec::with_capacity(text.encode_utf16().count() * 2);
        for unit in text.encode_utf16() {
            inputs.push(key_input(0, unit, KEYEVENTF_UNICODE));
            inputs.push(key_input(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
        submit(&inputs)
    }

    pub(super) fn send_mouse_click(button: MouseButton, clicks: u8) -> Result<(), String> {
        let (data, down, up) = match button {
            MouseButton::Left => (0, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            MouseButton::Right => (0, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
            MouseButton::Middle => (0, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
            MouseButton::X1 => (1, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP),
            MouseButton::X2 => (2, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP),
        };
        let mut inputs = Vec::with_capacity(clicks as usize * 2);
        for _ in 0..clicks {
            inputs.push(mouse_input(data, down));
            inputs.push(mouse_input(data, up));
        }
        submit(&inputs)
    }

    pub(super) fn send_mouse_wheel(delta: i32, horizontal: bool) -> Result<(), String> {
        let flags = if horizontal {
            MOUSEEVENTF_HWHEEL
        } else {
            MOUSEEVENTF_WHEEL
        };
        submit(&[mouse_input(delta as u32, flags)])
    }

    fn virtual_key(raw: &str) -> Result<u16, String> {
        let key = super::normalize_key_name(raw);
        let value = match key.as_str() {
            "CTRL" | "CONTROL" | "LCTRL" => 0xa2,
            "RCTRL" => 0xa3,
            "SHIFT" | "LSHIFT" => 0xa0,
            "RSHIFT" => 0xa1,
            "ALT" | "LALT" => 0xa4,
            "RALT" | "ALTGR" => 0xa5,
            "WIN" | "META" | "SUPER" | "LWIN" => 0x5b,
            "RWIN" => 0x5c,
            "ENTER" | "RETURN" => 0x0d,
            "ESC" | "ESCAPE" => 0x1b,
            "TAB" => 0x09,
            "SPACE" => 0x20,
            "BACKSPACE" => 0x08,
            "DELETE" | "DEL" => 0x2e,
            "INSERT" | "INS" => 0x2d,
            "HOME" => 0x24,
            "END" => 0x23,
            "PAGEUP" | "PGUP" => 0x21,
            "PAGEDOWN" | "PGDN" => 0x22,
            "LEFT" => 0x25,
            "UP" => 0x26,
            "RIGHT" => 0x27,
            "DOWN" => 0x28,
            "VOLUMEUP" => 0xaf,
            "VOLUMEDOWN" => 0xae,
            "VOLUMEMUTE" | "MUTE" => 0xad,
            "MEDIAPLAYPAUSE" | "PLAYPAUSE" => 0xb3,
            "MEDIASTOP" => 0xb2,
            "MEDIANEXT" | "NEXTTRACK" => 0xb0,
            "MEDIAPREV" | "PREVTRACK" => 0xb1,
            "PRINTSCREEN" => 0x2c,
            "CAPSLOCK" => 0x14,
            "NUMLOCK" => 0x90,
            _ if key.len() == 1 => {
                let byte = key.as_bytes()[0];
                if byte.is_ascii_alphanumeric() {
                    byte as u16
                } else {
                    return Err(format!("Unsupported key: {raw}"));
                }
            }
            _ if key.starts_with('F') => {
                let number: u16 = key[1..]
                    .parse()
                    .map_err(|_| format!("Unsupported key: {raw}"))?;
                if !(1..=24).contains(&number) {
                    return Err(format!("Unsupported key: {raw}"));
                }
                if number <= 12 {
                    0x70 + number - 1
                } else {
                    0x7c + number - 13
                }
            }
            _ => return Err(format!("Unsupported key: {raw}")),
        };
        Ok(value)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn maps_common_keys() {
            assert_eq!(virtual_key("ctrl").unwrap(), 0xa2);
            assert_eq!(virtual_key("C").unwrap(), 0x43);
            assert_eq!(virtual_key("F12").unwrap(), 0x7b);
        }

        #[test]
        fn extended_function_keys_can_be_emitted_without_recursion() {
            assert_eq!(virtual_key("F13").unwrap(), 0x7c);
            assert_eq!(virtual_key("F24").unwrap(), 0x87);
        }
    }
}
