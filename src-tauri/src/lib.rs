mod device;
mod foreground;
mod macro_engine;
mod macro_script;
mod models;
mod profile_engine;
mod protocol;
mod state;
mod storage;
mod windows_integration;

use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

use models::{
    AppData, AppSettings, ApplicationRule, BatteryState, BatteryStatus, DevicePreference,
    MacroAction, MacroPreset, Profile, RunningApplication, Snapshot,
};
use state::AppState;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, State, WindowEvent,
};

fn validate_all_macros(data: &AppData) -> Result<(), String> {
    for profile in &data.profiles {
        for binding in &profile.buttons {
            macro_engine::validate(&binding.actions)
                .map_err(|error| format!("{} / {}: {error}", profile.name, binding.label))?;
        }
    }
    for preset in &data.macros {
        macro_engine::validate(&preset.actions)
            .map_err(|error| format!("Saved macro {}: {error}", preset.name))?;
    }
    Ok(())
}

fn disable_invalid_macros(data: &mut AppData) -> bool {
    let mut changed = false;
    for profile in &mut data.profiles {
        for binding in &mut profile.buttons {
            if let Err(error) = macro_engine::validate(&binding.actions) {
                tracing::warn!(profile = %profile.name, button = %binding.label, %error, "Disabled invalid macro during configuration recovery");
                binding.actions = vec![MacroAction::Disabled];
                binding.hotkey.clear();
                binding.consume_hotkey = false;
                changed = true;
            }
        }
    }
    for preset in &mut data.macros {
        if let Err(error) = macro_engine::validate(&preset.actions) {
            tracing::warn!(macro_name = %preset.name, %error, "Reset invalid saved macro during configuration recovery");
            preset.actions = vec![MacroAction::Disabled];
            changed = true;
        }
    }
    changed
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    state.snapshot()
}

#[tauri::command]
fn save_profile(state: State<'_, AppState>, profile: Profile) -> Result<Snapshot, String> {
    let mut profile = storage::normalize_profile(profile).map_err(|error| error.to_string())?;
    for binding in &profile.buttons {
        macro_engine::validate(&binding.actions)?;
    }
    {
        let mut data = state.data.write();
        let fallback = data.default_profile_id.clone();
        let valid_ids: std::collections::HashSet<_> = data
            .profiles
            .iter()
            .map(|item| item.id.clone())
            .chain(std::iter::once(profile.id.clone()))
            .collect();
        for binding in &mut profile.buttons {
            for action in &mut binding.actions {
                if let MacroAction::Profile { profile_id } = action {
                    if !valid_ids.contains(profile_id.as_str()) {
                        *profile_id = fallback.clone();
                    }
                }
            }
        }

        let hardware_changed = data
            .profiles
            .iter()
            .find(|item| item.id == profile.id)
            .map(|existing| {
                serde_json::to_string(&(&existing.hardware, &existing.button_layout)).ok()
                    != serde_json::to_string(&(&profile.hardware, &profile.button_layout)).ok()
            })
            .unwrap_or(true);

        if let Some(existing) = data.profiles.iter_mut().find(|item| item.id == profile.id) {
            *existing = profile.clone();
        } else {
            data.profiles.push(profile.clone());
        }
        if hardware_changed && data.applied_profile_id.as_deref() == Some(profile.id.as_str()) {
            data.applied_profile_id = None;
        }
    }
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn delete_profile(state: State<'_, AppState>, profile_id: String) -> Result<Snapshot, String> {
    {
        let mut data = state.data.write();
        if data.profiles.len() <= 1 {
            return Err("The last profile cannot be deleted.".into());
        }
        if !data.profiles.iter().any(|profile| profile.id == profile_id) {
            return Err("Profile not found.".into());
        }
        data.profiles.retain(|profile| profile.id != profile_id);
        let fallback = data.profiles[0].id.clone();
        if data.active_profile_id == profile_id {
            data.active_profile_id = fallback.clone();
        }
        if data.default_profile_id == profile_id {
            data.default_profile_id = fallback.clone();
        }
        if data.applied_profile_id.as_deref() == Some(profile_id.as_str()) {
            data.applied_profile_id = None;
        }
        data.rules.retain(|rule| rule.profile_id != profile_id);
        for profile in &mut data.profiles {
            for binding in &mut profile.buttons {
                for action in &mut binding.actions {
                    if let MacroAction::Profile { profile_id: target } = action {
                        if target.as_str() == profile_id {
                            *target = fallback.clone();
                        }
                    }
                }
            }
        }
    }
    macro_engine::cancel_all();
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn save_macro(state: State<'_, AppState>, macro_preset: MacroPreset) -> Result<Snapshot, String> {
    if macro_preset.id.trim().is_empty() {
        return Err("Saved macros need an id.".into());
    }
    if macro_preset.name.trim().is_empty() || macro_preset.name.chars().count() > 80 {
        return Err("Macro names must contain between 1 and 80 characters.".into());
    }
    macro_engine::validate(&macro_preset.actions)?;
    let mut data = state.data.write();
    if let Some(existing) = data
        .macros
        .iter_mut()
        .find(|item| item.id == macro_preset.id)
    {
        *existing = macro_preset;
    } else {
        data.macros.push(macro_preset);
    }
    drop(data);
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn delete_macro(state: State<'_, AppState>, macro_id: String) -> Result<Snapshot, String> {
    let mut data = state.data.write();
    let before = data.macros.len();
    data.macros.retain(|item| item.id != macro_id);
    if data.macros.len() == before {
        return Err("Saved macro not found.".into());
    }
    drop(data);
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn set_active_profile(state: State<'_, AppState>, profile_id: String) -> Result<Snapshot, String> {
    if state
        .activate_profile(&profile_id)
        .map_err(|error| error.to_string())?
    {
        macro_engine::cancel_all();
    }
    Ok(state.snapshot())
}

#[tauri::command]
fn set_default_profile(state: State<'_, AppState>, profile_id: String) -> Result<Snapshot, String> {
    {
        let mut data = state.data.write();
        if !data.profiles.iter().any(|profile| profile.id == profile_id) {
            return Err("Unknown default profile.".into());
        }
        data.default_profile_id = profile_id;
    }
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn save_rules(state: State<'_, AppState>, rules: Vec<ApplicationRule>) -> Result<Snapshot, String> {
    let data = state.data.read();
    if rules.iter().any(|rule| {
        rule.executable.trim().is_empty()
            || !data
                .profiles
                .iter()
                .any(|profile| profile.id == rule.profile_id)
    }) {
        return Err("At least one application assignment is invalid.".into());
    }
    drop(data);
    state.data.write().rules = rules;
    state.persist().map_err(|error| error.to_string())?;
    Ok(state.snapshot())
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<Snapshot, String> {
    windows_integration::sync_autostart(settings.launch_at_startup)?;
    let preference_changed =
        state.data.read().settings.preferred_device != settings.preferred_device;
    let automatic_connection = settings.preferred_device == DevicePreference::Auto;
    state.data.write().settings = settings;
    if preference_changed {
        state.applied_hardware.write().clear();
        state.reset_battery_stability();
        *state.reconnect_required.write() = !automatic_connection;
        state.refresh_battery();
    }
    state.persist().map_err(|error| error.to_string())?;

    if preference_changed && automatic_connection {
        let profile_id = state.data.read().active_profile_id.clone();
        if let Err(error) = profile_engine::apply_profile_by_id(&app, &profile_id, false) {
            *state.reconnect_required.write() = true;
            let _ = app.emit("hardware-auto-error", error);
        } else {
            state.mark_reconnected();
        }
    }

    Ok(state.snapshot())
}

#[tauri::command]
fn refresh_devices(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let _hardware_guard = state.hardware_io.lock();
    *state.devices.write() = device::enumerate().map_err(|error| error.to_string())?;
    state.applied_hardware.write().clear();
    state.reset_battery_stability();
    state.refresh_battery_locked();
    state.mark_reconnected();
    Ok(state.snapshot())
}

fn tray_battery_label(battery: &BatteryStatus) -> String {
    let level = battery
        .percentage
        .map(|value| format!("{value}%"))
        .unwrap_or_else(|| "—".into());
    let state = match (battery.state, battery.charging) {
        (BatteryState::Disconnected, _) => "Disconnected",
        (BatteryState::Wired, _) => "USB power",
        (_, Some(true)) => "Charging",
        (_, Some(false)) => "Not charging",
        (BatteryState::Unavailable, _) => "Unavailable",
        _ => "Status unknown",
    };
    format!("BetterM913 · Battery {level} · {state}")
}

fn selected_configuration_device(snapshot: &Snapshot) -> Result<&models::DeviceInfo, String> {
    device::select_configuration_device(&snapshot.devices, snapshot.settings.preferred_device)
        .ok_or_else(|| {
            if snapshot.devices.is_empty() {
                "No compatible Areson M913 was detected.".to_owned()
            } else {
                "No writable Areson M913 matches the selected connection preference.".to_owned()
            }
        })
}

#[tauri::command]
fn apply_profile(
    state: State<'_, AppState>,
    profile: Profile,
    force: Option<bool>,
) -> Result<String, String> {
    let profile = storage::normalize_profile(profile).map_err(|error| error.to_string())?;
    let _hardware_guard = state.hardware_io.lock();
    let snapshot = state.snapshot();
    let config_device = selected_configuration_device(&snapshot)?;
    let sections = state.apply_sections_for(config_device, &profile, force.unwrap_or(false));
    match device::apply_profile_sections(
        config_device,
        &profile,
        snapshot.settings.hardware_access_enabled,
        sections,
    ) {
        Ok(report) => {
            state.record_applied_sections(config_device, &profile, sections);
            let applied_id_changed = {
                let mut data = state.data.write();
                if data.applied_profile_id.as_deref() == Some(profile.id.as_str()) {
                    false
                } else {
                    data.applied_profile_id = Some(profile.id.clone());
                    true
                }
            };
            if applied_id_changed {
                state.persist().map_err(|error| error.to_string())?;
            }
            tracing::info!(
                profile = %profile.name,
                packets = report.packet_count,
                sections = ?report.completed_sections,
                "Profile applied to mouse"
            );
            Ok(report.message)
        }
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn open_logs_folder() -> Result<(), String> {
    windows_integration::open_folder(&storage::logs_dir().map_err(|error| error.to_string())?)
}

#[tauri::command]
fn open_windows_mouse_settings() -> Result<(), String> {
    windows_integration::open_windows_mouse_settings()
}

#[tauri::command]
fn test_macro(app: AppHandle, actions: Vec<MacroAction>) -> Result<String, String> {
    macro_engine::execute(&app, &actions)?;
    Ok("Macro executed.".into())
}

#[tauri::command]
fn list_running_apps() -> Result<Vec<RunningApplication>, String> {
    windows_integration::list_running_applications()
}

#[tauri::command]
fn export_config(state: State<'_, AppState>, path: String) -> Result<String, String> {
    storage::export(&PathBuf::from(&path), &state.data.read())
        .map_err(|error| error.to_string())?;
    Ok("Backup created.".into())
}

#[tauri::command]
fn import_config(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<Snapshot, String> {
    let mut data =
        storage::load_external(&PathBuf::from(&path)).map_err(|error| error.to_string())?;
    validate_all_macros(&data)?;
    data.applied_profile_id = None;
    windows_integration::sync_autostart(data.settings.launch_at_startup)?;
    state
        .replace_data(data)
        .map_err(|error| error.to_string())?;
    macro_engine::cancel_all();
    let snapshot = state.snapshot();
    let _ = app.emit("configuration-imported", snapshot.active_profile_id.clone());
    Ok(snapshot)
}

#[tauri::command]
fn get_areson_dpi_values() -> Vec<u16> {
    protocol::areson_dpi_values()
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_directory =
        storage::logs_dir().unwrap_or_else(|_| std::env::temp_dir().join("BetterM913-logs"));
    let _ = std::fs::create_dir_all(&log_directory);
    let appender = tracing_appender::rolling::daily(&log_directory, "BetterM913.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let _log_guard = Box::leak(Box::new(guard));
    tracing_subscriber::fmt()
        .with_target(false)
        .with_ansi(false)
        .with_writer(writer)
        .compact()
        .init();

    let path = storage::data_path().unwrap_or_else(|error| {
        eprintln!("Could not determine the configuration path: {error}");
        std::env::temp_dir().join("BetterM913-config.json")
    });
    let mut data = storage::load(&path).unwrap_or_else(|error| {
        tracing::error!(%error, "Could not load or recover configuration; using defaults");
        let defaults = models::AppData::default();
        let _ = storage::save(&path, &defaults);
        defaults
    });
    if disable_invalid_macros(&mut data) {
        let _ = storage::save(&path, &data);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new(path, data))
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            save_profile,
            save_macro,
            delete_macro,
            delete_profile,
            set_active_profile,
            set_default_profile,
            save_rules,
            save_settings,
            refresh_devices,
            apply_profile,
            open_logs_folder,
            open_windows_mouse_settings,
            test_macro,
            list_running_apps,
            export_config,
            import_config,
            get_areson_dpi_values
        ])
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Open BetterM913", true, None::<&str>)?;
            let battery_item =
                MenuItem::with_id(app, "battery", "Battery: —", false, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&battery_item, &show_item, &quit_item])?;
            let tray_icon = app.default_window_icon().cloned().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "Application icon is missing")
            })?;
            let tray_icon = TrayIconBuilder::new()
                .icon(tray_icon)
                .tooltip("BetterM913")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            let state = app.state::<AppState>();
            if let Err(error) =
                windows_integration::sync_autostart(state.data.read().settings.launch_at_startup)
            {
                tracing::warn!(%error, "Could not synchronize autostart");
            }
            if let Ok(devices) = device::enumerate() {
                *state.devices.write() = devices;
                state.refresh_battery();
            }
            let initial_battery = state.snapshot().battery;
            let initial_tray_text = tray_battery_label(&initial_battery);
            let _ = battery_item.set_text(&initial_tray_text);
            let _ = tray_icon.set_tooltip(Some(&initial_tray_text));
            let background_argument = std::env::args().any(|argument| argument == "--background");
            if background_argument || state.data.read().settings.start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            profile_engine::start(app.handle().clone());
            macro_engine::start(app.handle().clone());

            let battery_app = app.handle().clone();
            let tray_icon = tray_icon.clone();
            let battery_item = battery_item.clone();
            let mut last_battery_refresh = Instant::now();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_secs(1));
                let state = battery_app.state::<AppState>();
                let mut auto_apply_profile = None;
                let mut connection_changed = false;
                let battery_due = last_battery_refresh.elapsed() >= Duration::from_secs(10);
                let _hardware_guard = state.hardware_io.lock();
                if let Ok(devices) = device::enumerate() {
                    let previous_devices = state.devices.read().clone();
                    let previous_paths: std::collections::HashSet<_> = previous_devices
                        .iter()
                        .map(|item| item.path.clone())
                        .collect();
                    let next_paths: std::collections::HashSet<_> =
                        devices.iter().map(|item| item.path.clone()).collect();
                    let paths_changed = previous_paths != next_paths;
                    let previous_auto_device = device::select_configuration_device(
                        &previous_devices,
                        DevicePreference::Auto,
                    )
                    .map(device::device_key);
                    let next_auto_device =
                        device::select_configuration_device(&devices, DevicePreference::Auto)
                            .map(device::device_key);
                    connection_changed = paths_changed || previous_auto_device != next_auto_device;

                    if connection_changed {
                        state.applied_hardware.write().clear();
                        state.reset_battery_stability();
                        let automatic_connection =
                            state.data.read().settings.preferred_device == DevicePreference::Auto;
                        if automatic_connection && next_auto_device.is_some() {
                            *state.reconnect_required.write() = false;
                            auto_apply_profile = Some(state.data.read().active_profile_id.clone());
                        } else {
                            *state.reconnect_required.write() = true;
                        }
                    }
                    *state.devices.write() = devices;
                }
                if connection_changed || battery_due {
                    state.refresh_battery_locked();
                    last_battery_refresh = Instant::now();
                }
                drop(_hardware_guard);

                if let Some(profile_id) = auto_apply_profile {
                    if let Err(error) =
                        profile_engine::apply_profile_by_id(&battery_app, &profile_id, false)
                    {
                        *state.reconnect_required.write() = true;
                        let _ = battery_app.emit("hardware-auto-error", error);
                    } else {
                        state.mark_reconnected();
                    }
                }

                let snapshot = state.snapshot();
                if connection_changed || battery_due {
                    let tray_text = tray_battery_label(&snapshot.battery);
                    let _ = battery_item.set_text(&tray_text);
                    let _ = tray_icon.set_tooltip(Some(&tray_text));
                    let _ = battery_app.emit("battery-changed", snapshot.battery.clone());
                }
                if connection_changed {
                    let _ = battery_app.emit("device-connection-changed", snapshot);
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window
                    .app_handle()
                    .state::<AppState>()
                    .data
                    .read()
                    .settings
                    .minimize_to_tray
                {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| {
            tracing::error!(%error, "BetterM913 stopped with an application error");
            eprintln!("BetterM913 could not start: {error}");
        });
}
