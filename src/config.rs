use crate::gamepad::MotionConfig;
use std::fs;
use std::path::{Path, PathBuf};

pub fn config_file_path() -> Result<PathBuf, String> {
    let exe_path = std::env::current_exe()
        .map_err(|error| format!("Failed locating WebPad executable: {error}"))?;
    config_file_path_from_executable(&exe_path)
}

fn config_file_path_from_executable(exe_path: &Path) -> Result<PathBuf, String> {
    let exe_dir = exe_path
        .parent()
        .ok_or_else(|| "WebPad executable has no parent directory".to_string())?;
    let app_dir = exe_dir
        .ancestors()
        .find(|path| path.join("Cargo.toml").is_file())
        .unwrap_or(exe_dir);
    Ok(app_dir.join("config").join("tuning.json"))
}

pub fn load_motion_config() -> Result<Option<MotionConfig>, String> {
    load_motion_config_from(&config_file_path()?)
}

pub fn save_motion_config(config: &MotionConfig) -> Result<(), String> {
    save_motion_config_to(&config_file_path()?, config)
}

fn load_motion_config_from(path: &Path) -> Result<Option<MotionConfig>, String> {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!("Failed reading {}: {error}", path.display()));
        }
    };

    serde_json::from_str(&contents)
        .map(Some)
        .map_err(|error| format!("Failed parsing {}: {error}", path.display()))
}

fn save_motion_config_to(path: &Path, config: &MotionConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Failed creating {}: {error}", parent.display()))?;
    }

    let contents = serde_json::to_vec_pretty(config)
        .map_err(|error| format!("Failed serializing tuning settings: {error}"))?;
    fs::write(path, contents).map_err(|error| format!("Failed writing {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad::{MotionConfig, Preset};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn test_root() -> PathBuf {
        let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("webpad-config-test-{}-{id}", std::process::id()))
    }

    #[test]
    fn config_file_is_under_repository_config_directory() {
        let expected_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(
            config_file_path().unwrap(),
            expected_root.join("config").join("tuning.json")
        );
    }

    #[test]
    fn preset_selection_preserves_custom_json_tuning_values() {
        let app_root = test_root();
        let exe_path = app_root.join("target").join("release").join("webpad.exe");
        fs::create_dir_all(exe_path.parent().unwrap()).unwrap();
        fs::write(app_root.join("Cargo.toml"), "").unwrap();

        let path = config_file_path_from_executable(&exe_path).unwrap();
        assert_eq!(path, app_root.join("config").join("tuning.json"));

        let mut original = MotionConfig::from_preset(Preset::GtaDrive);
        original.steer_max_deg = 72.0;
        original.steer_deadzone_deg = 4.5;
        original.steer_curve = 1.8;
        original.pitch_enabled = false;
        original.pitch_max_deg = 29.0;
        original.invert_pitch = false;
        original.gyro_sensitivity = 2.7;
        original.gyro_deadzone_dps = 5.5;
        original.gyro_invert_y = true;
        original.rumble_enabled = false;

        save_motion_config_to(&path, &original).unwrap();
        let mut loaded = load_motion_config_from(&path).unwrap().unwrap();
        loaded.select_preset(Preset::GtaFlight);
        save_motion_config_to(&path, &loaded).unwrap();
        let restored = load_motion_config_from(&path).unwrap().unwrap();

        assert_eq!(restored.preset, Preset::GtaFlight);
        assert_eq!(
            restored.motion_mode,
            crate::gamepad::MotionMode::FlightStick
        );
        assert_eq!(restored.steer_max_deg, 72.0);
        assert_eq!(restored.steer_deadzone_deg, 4.5);
        assert_eq!(restored.steer_curve, 1.8);
        assert!(!restored.pitch_enabled);
        assert_eq!(restored.pitch_max_deg, 29.0);
        assert!(!restored.invert_pitch);
        assert_eq!(restored.gyro_sensitivity, 2.7);
        assert_eq!(restored.gyro_deadzone_dps, 5.5);
        assert!(restored.gyro_invert_y);
        assert!(!restored.rumble_enabled);
        fs::remove_dir_all(app_root).unwrap();
    }

    #[test]
    fn missing_config_returns_none() {
        let path = test_root().join("config").join("tuning.json");
        assert!(load_motion_config_from(&path).unwrap().is_none());
    }

    #[test]
    fn malformed_config_returns_an_error() {
        let path = test_root().join("config").join("tuning.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ invalid json").unwrap();

        let error = load_motion_config_from(&path).unwrap_err();
        assert!(error.contains("Failed parsing"));
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }
}
