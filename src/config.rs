use crate::gamepad::MotionConfig;
use std::fs;
use std::path::{Path, PathBuf};

pub fn config_file_path() -> PathBuf {
    PathBuf::from("config").join("tuning.json")
}

pub fn load_motion_config() -> Result<Option<MotionConfig>, String> {
    load_motion_config_from(&config_file_path())
}

pub fn save_motion_config(config: &MotionConfig) -> Result<(), String> {
    save_motion_config_to(&config_file_path(), config)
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

    fn test_path() -> PathBuf {
        let id = NEXT_TEST_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("webpad-config-test-{}-{id}", std::process::id()))
            .join("config")
            .join("tuning.json")
    }

    #[test]
    fn saves_and_loads_tuning_settings() {
        let path = test_path();
        let mut original = MotionConfig::from_preset(Preset::GtaFlight);
        original.steer_max_deg = 72.0;
        original.gyro_sensitivity = 2.7;

        save_motion_config_to(&path, &original).unwrap();
        let loaded = load_motion_config_from(&path).unwrap().unwrap();

        assert_eq!(
            serde_json::to_value(original).unwrap(),
            serde_json::to_value(loaded).unwrap()
        );
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn missing_config_returns_none() {
        let path = test_path();
        assert!(load_motion_config_from(&path).unwrap().is_none());
    }

    #[test]
    fn malformed_config_returns_an_error() {
        let path = test_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ invalid json").unwrap();

        let error = load_motion_config_from(&path).unwrap_err();
        assert!(error.contains("Failed parsing"));
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }
}
