use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};
use directories::ProjectDirs;

use crate::{
    models::{
        default_button_layout, default_profile, AppData, ButtonAssignment, MacroAction, Profile,
    },
    protocol,
};

const CONFIG_DIRECTORY_NAME: &str = "BetterM913";

pub fn data_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "betterm913", CONFIG_DIRECTORY_NAME)
        .context("The configuration directory could not be determined")?;
    let directory = dirs.config_dir();
    fs::create_dir_all(directory)
        .with_context(|| format!("{} could not be created", directory.display()))?;
    Ok(directory.join("config.json"))
}

fn normalize_layout(mut layout: Vec<ButtonAssignment>) -> Vec<ButtonAssignment> {
    let defaults = default_button_layout();
    if layout.len() < 12 {
        let existing = layout.len();
        layout.extend(defaults.iter().take(12).skip(existing).cloned());
    }
    layout.truncate(12);
    for (index, assignment) in layout.iter_mut().enumerate() {
        assignment.button = format!("side{}", index + 1);
        assignment.action = protocol::canonicalize_button_action(&assignment.action)
            .unwrap_or_else(|_| defaults[index].action.clone());
    }
    layout
}

fn is_f13_to_f24(value: &str) -> bool {
    value
        .strip_prefix('F')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (13..=24).contains(&number))
}

fn direct_function_hotkey(action: &str) -> Option<String> {
    let canonical = protocol::canonicalize_button_action(action).ok()?;
    let key = canonical.strip_prefix("kbd:")?;
    (!key.contains('+') && is_f13_to_f24(key)).then(|| key.to_owned())
}

fn normalize_profile_with_layout(
    mut profile: Profile,
    fallback_layout: &[ButtonAssignment],
) -> Result<Profile> {
    if profile.id.trim().is_empty() {
        bail!("The profile ID is empty");
    }
    profile.name = profile.name.trim().to_owned();
    if profile.name.is_empty() {
        profile.name = "Unnamed profile".into();
    }
    if !profile.accent.starts_with('#')
        || profile.accent.len() != 7
        || u32::from_str_radix(&profile.accent[1..], 16).is_err()
    {
        profile.accent = "#8b5cf6".into();
    }

    profile.button_layout = if profile.button_layout.is_empty() {
        normalize_layout(fallback_layout.to_vec())
    } else {
        normalize_layout(profile.button_layout)
    };
    protocol::build_button_layout(
        crate::models::DeviceRevision::Areson,
        &profile.button_layout,
    )
    .map_err(anyhow::Error::msg)?;

    let defaults = default_profile().buttons;
    if profile.buttons.len() < 12 {
        let existing = profile.buttons.len();
        profile
            .buttons
            .extend(defaults.iter().take(12).skip(existing).cloned());
    }
    profile.buttons.truncate(12);

    let mut used_hotkeys = std::collections::HashSet::new();
    for (index, binding) in profile.buttons.iter_mut().enumerate() {
        binding.button = format!("side{}", index + 1);
        if binding.label.trim().is_empty() || binding.label.starts_with("Macro ") {
            binding.label = format!("Button {}", index + 1);
        }
        if binding.actions.is_empty() {
            binding.actions.push(MacroAction::Disabled);
        }
        binding.repeat_interval_ms = binding.repeat_interval_ms.clamp(25, 60_000);
        binding.hotkey = binding.hotkey.trim().to_ascii_uppercase();

        let assigned_hotkey = direct_function_hotkey(&profile.button_layout[index].action);
        if binding.hotkey.is_empty() {
            continue;
        }
        if assigned_hotkey.as_deref() != Some(binding.hotkey.as_str())
            || !used_hotkeys.insert(binding.hotkey.clone())
        {
            binding.hotkey.clear();
        }
    }

    if profile.hardware.dpi_stages.len() != 5 {
        profile.hardware.dpi_stages = default_profile().hardware.dpi_stages;
    }
    if !profile.hardware.dpi_stages[0].enabled {
        profile.hardware.dpi_stages[0].enabled = true;
    }
    let mut disabled_seen = false;
    for stage in &mut profile.hardware.dpi_stages {
        if disabled_seen {
            stage.enabled = false;
        }
        if !stage.enabled {
            disabled_seen = true;
        }
    }
    profile.hardware.polling_rate = match profile.hardware.polling_rate {
        125 | 250 | 500 | 1000 => profile.hardware.polling_rate,
        _ => 1000,
    };
    profile.hardware.lighting.brightness = profile.hardware.lighting.brightness.min(100);
    profile.hardware.lighting.speed = profile.hardware.lighting.speed.clamp(1, 100);
    Ok(profile)
}

pub fn normalize_profile(profile: Profile) -> Result<Profile> {
    normalize_profile_with_layout(profile, &default_button_layout())
}

pub fn normalize(mut data: AppData) -> Result<AppData> {
    if data.profiles.is_empty() {
        data.profiles.push(default_profile());
    }

    let legacy_layout = if data.legacy_button_layout.is_empty() {
        default_button_layout()
    } else {
        normalize_layout(std::mem::take(&mut data.legacy_button_layout))
    };

    data.profiles = data
        .profiles
        .into_iter()
        .map(|profile| normalize_profile_with_layout(profile, &legacy_layout))
        .collect::<Result<Vec<_>>>()?;

    let mut seen = std::collections::HashSet::new();
    data.profiles
        .retain(|profile| seen.insert(profile.id.clone()));
    if data.profiles.is_empty() {
        data.profiles.push(default_profile());
    }

    if !data
        .profiles
        .iter()
        .any(|profile| profile.id == data.active_profile_id)
    {
        data.active_profile_id = data.profiles[0].id.clone();
    }
    if data.default_profile_id.is_empty()
        || !data
            .profiles
            .iter()
            .any(|profile| profile.id == data.default_profile_id)
    {
        data.default_profile_id = data.profiles[0].id.clone();
    }
    if data
        .applied_profile_id
        .as_ref()
        .is_some_and(|id| !data.profiles.iter().any(|profile| &profile.id == id))
    {
        data.applied_profile_id = None;
    }
    if data.applied_profile_id.is_none() && data.legacy_button_layout_applied {
        data.applied_profile_id = Some(data.active_profile_id.clone());
    }
    data.legacy_button_layout.clear();
    data.legacy_button_layout_applied = false;

    let valid_profile_ids: std::collections::HashSet<_> = data
        .profiles
        .iter()
        .map(|profile| profile.id.clone())
        .collect();
    let fallback = data.default_profile_id.clone();
    for profile in &mut data.profiles {
        for binding in &mut profile.buttons {
            for action in &mut binding.actions {
                if let MacroAction::Profile { profile_id } = action {
                    if !valid_profile_ids.contains(profile_id.as_str()) {
                        *profile_id = fallback.clone();
                    }
                }
            }
        }
    }
    data.rules.retain(|rule| {
        !rule.executable.trim().is_empty() && valid_profile_ids.contains(&rule.profile_id)
    });
    let mut macro_ids = std::collections::HashSet::new();
    data.macros.retain(|preset| {
        !preset.id.trim().is_empty()
            && macro_ids.insert(preset.id.clone())
            && !preset.name.trim().is_empty()
    });
    for preset in &mut data.macros {
        if preset.actions.is_empty() {
            preset.actions.push(MacroAction::Disabled);
        }
    }
    data.settings.language = if data.settings.language.trim().is_empty() {
        "en".into()
    } else {
        data.settings.language.to_ascii_lowercase()
    };
    if data.settings.language != "en" {
        data.settings.language = "en".into();
    }
    data.schema_version = 8;
    Ok(data)
}

pub fn logs_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "betterm913", CONFIG_DIRECTORY_NAME)
        .context("The application data directory could not be determined")?;
    let directory = dirs.data_local_dir().join("logs");
    fs::create_dir_all(&directory)
        .with_context(|| format!("{} could not be created", directory.display()))?;

    let retention = std::time::Duration::from_secs(14 * 24 * 60 * 60);
    if let Ok(entries) = fs::read_dir(&directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_log = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("BetterM913.log"));
            let expired = entry
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                .is_some_and(|age| age > retention);
            if is_log && expired {
                let _ = fs::remove_file(path);
            }
        }
    }
    Ok(directory)
}

fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("config.backup.json")
}

fn parse_config(path: &Path) -> Result<AppData> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("{} could not be read", path.display()))?;
    let data: AppData = serde_json::from_str(&content).with_context(|| {
        format!(
            "{} does not contain a valid BetterM913 configuration",
            path.display()
        )
    })?;
    normalize(data)
}

fn preserve_corrupt_config(path: &Path) {
    if !path.exists() {
        return;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let destination = path.with_file_name(format!("config.corrupt-{stamp}.json"));
    let _ = fs::copy(path, destination);
}

pub fn load(path: &Path) -> Result<AppData> {
    if !path.exists() {
        let backup = backup_path(path);
        if backup.exists() {
            let data = parse_config(&backup)?;
            save(path, &data)?;
            return Ok(data);
        }
        let data = AppData::default();
        save(path, &data)?;
        return Ok(data);
    }

    match parse_config(path) {
        Ok(data) => {
            save(path, &data)?;
            Ok(data)
        }
        Err(primary_error) => {
            tracing::error!(error = %primary_error, "Primary configuration is invalid");
            preserve_corrupt_config(path);
            let backup = backup_path(path);
            match parse_config(&backup) {
                Ok(data) => {
                    tracing::warn!(backup = %backup.display(), "Recovered configuration from backup");
                    let _ = fs::remove_file(path);
                    save(path, &data)?;
                    Ok(data)
                }
                Err(backup_error) => Err(primary_error.context(format!(
                    "The backup configuration could not be recovered either: {backup_error}"
                ))),
            }
        }
    }
}

pub fn load_external(path: &Path) -> Result<AppData> {
    parse_config(path)
}

pub fn save(path: &Path, data: &AppData) -> Result<()> {
    let parent = path.parent().context("The configuration path is invalid")?;
    fs::create_dir_all(parent)?;
    let temporary = path.with_extension("json.tmp");
    let backup = backup_path(path);
    fs::write(&temporary, serde_json::to_string_pretty(data)?)?;

    if path.exists() {
        fs::copy(path, &backup)
            .with_context(|| format!("{} could not be updated", backup.display()))?;
    }

    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(path);
        if let Err(second_error) = fs::rename(&temporary, path) {
            if backup.exists() {
                let _ = fs::copy(&backup, path);
            }
            return Err(anyhow::Error::new(second_error).context(format!(
                "Atomic configuration replacement failed after: {error}"
            )));
        }
    }
    Ok(())
}

pub fn export(path: &Path, data: &AppData) -> Result<()> {
    if path.as_os_str().is_empty() {
        bail!("The destination path is empty");
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(data)?)
        .with_context(|| format!("{} could not be written", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_profile_contains_its_own_layout() {
        let data = normalize(AppData::default()).unwrap();
        assert_eq!(data.schema_version, 8);
        assert_eq!(data.profiles[0].button_layout[0].action, "kbd:1");
        assert_eq!(data.profiles[0].button_layout[11].action, "kbd:EQUAL");
    }

    #[test]
    fn global_legacy_layout_is_moved_into_profiles() {
        let mut data = AppData::default();
        data.profiles[0].button_layout.clear();
        data.legacy_button_layout = (0..12)
            .map(|index| ButtonAssignment {
                button: format!("side{}", index + 1),
                action: format!("kbd:F{}", index + 13),
            })
            .collect();
        let data = normalize(data).unwrap();
        assert_eq!(data.profiles[0].button_layout[0].action, "kbd:F13");
        assert_eq!(data.profiles[0].button_layout[11].action, "kbd:F24");
        assert!(data.legacy_button_layout.is_empty());
    }

    #[test]
    fn invalid_primary_configuration_recovers_from_persistent_backup() {
        let base = std::env::temp_dir().join(format!(
            "m913-storage-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&base).unwrap();
        let path = base.join("config.json");
        let backup = backup_path(&path);
        fs::write(&path, "{broken").unwrap();
        fs::write(
            &backup,
            serde_json::to_string_pretty(&AppData::default()).unwrap(),
        )
        .unwrap();
        let recovered = load(&path).unwrap();
        assert_eq!(recovered.active_profile_id, "default");
        assert_eq!(parse_config(&backup).unwrap().active_profile_id, "default");
        assert!(base.read_dir().unwrap().any(|entry| {
            entry.ok().is_some_and(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("config.corrupt-")
            })
        }));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn macro_must_match_the_physical_function_key() {
        let mut profile = default_profile();
        profile.button_layout[10].action = "kbd:F23".into();
        profile.buttons[10].hotkey = "F23".into();
        profile.buttons[11].hotkey = "F24".into();
        let profile = normalize_profile(profile).unwrap();
        assert_eq!(profile.buttons[10].hotkey, "F23");
        assert!(profile.buttons[11].hotkey.is_empty());
    }
}
