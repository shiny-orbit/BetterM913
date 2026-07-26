use std::{path::Path, sync::mpsc::RecvTimeoutError, thread, time::Duration};

use tauri::{AppHandle, Emitter, Manager};

use crate::{
    device, foreground, macro_engine,
    models::{ApplicationRule, MatchKind, Profile},
    state::AppState,
};

fn matches(rule: &ApplicationRule, executable: &str) -> bool {
    if !rule.enabled {
        return false;
    }
    match rule.match_kind {
        MatchKind::ExactPath => executable.eq_ignore_ascii_case(&rule.executable),
        MatchKind::FileName => Path::new(executable)
            .file_name()
            .and_then(|value| value.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(&rule.executable)),
        MatchKind::Contains => executable
            .to_ascii_lowercase()
            .contains(&rule.executable.to_ascii_lowercase()),
    }
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let changes = foreground::subscribe();
        let mut previous: Option<String> = None;
        loop {
            if matches!(
                changes.recv_timeout(Duration::from_millis(100)),
                Err(RecvTimeoutError::Disconnected)
            ) {
                thread::sleep(Duration::from_millis(100));
            }
            let current = foreground::current_executable();
            if current == previous {
                continue;
            }
            previous = current.clone();
            let _ = app.emit("foreground-app-changed", current.clone());
            let state = app.state::<AppState>();
            state.set_foreground(current.clone());

            let target = {
                let data = state.data.read();
                if !data.settings.auto_switch_profiles {
                    None
                } else {
                    let matched = current.as_ref().and_then(|path| {
                        data.rules
                            .iter()
                            .find(|rule| matches(rule, path))
                            .map(|rule| rule.profile_id.clone())
                    });
                    Some(matched.unwrap_or_else(|| data.default_profile_id.clone()))
                }
            };

            if let Some(profile_id) = target {
                match state.activate_profile(&profile_id) {
                    Ok(changed) => {
                        if changed {
                            macro_engine::cancel_all();
                            let _ = app.emit("active-profile-changed", profile_id.clone());
                        }
                        schedule_apply(app.clone(), profile_id, Duration::from_millis(90));
                    }
                    Err(error) => {
                        let _ = app.emit("profile-switch-error", error.to_string());
                    }
                }
            }
        }
    });
}

pub fn schedule_apply(app: AppHandle, profile_id: String, delay: Duration) {
    thread::spawn(move || {
        thread::sleep(delay);
        if let Err(error) = apply_profile_by_id(&app, &profile_id, false) {
            let _ = app.emit("hardware-auto-error", error);
        }
    });
}

pub fn apply_profile_by_id(
    app: &AppHandle,
    profile_id: &str,
    force: bool,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let _hardware_guard = state.hardware_io.lock();
    let (profile, writes_enabled, preference) = {
        let data = state.data.read();
        if data.active_profile_id != profile_id {
            return Err("The requested profile is no longer active.".into());
        }
        let profile: Option<Profile> = data
            .profiles
            .iter()
            .find(|profile| profile.id == profile_id)
            .cloned();
        (
            profile.ok_or_else(|| "Profile not found.".to_owned())?,
            data.settings.hardware_access_enabled,
            data.settings.preferred_device,
        )
    };

    if !writes_enabled {
        return Ok("Profile selected; mouse access is disabled.".into());
    }

    let devices = device::enumerate().map_err(|error| error.to_string())?;
    *state.devices.write() = devices.clone();
    state.refresh_battery_locked();
    let config = device::select_configuration_device(&devices, preference).ok_or_else(|| {
        "No writable Areson M913 was found for the selected connection preference.".to_owned()
    })?;
    let sections = state.apply_sections_for(config, &profile, force);
    let report = device::apply_profile_sections(config, &profile, true, sections)
        .map_err(|error| error.to_string())?;

    state.record_applied_sections(config, &profile, sections);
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
    if report.packet_count > 0 {
        let _ = app.emit("hardware-auto-applied", report.message.clone());
    }
    Ok(report.message)
}
