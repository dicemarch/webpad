use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    GtaDrive,
    GtaGyroAim,
    GtaFlight,
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionMode {
    Off,
    TiltSteering,
    GyroAim,
    FlightStick,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSettings {
    pub motion_mode: MotionMode,
    pub steer_max_deg: f32,
    pub steer_deadzone_deg: f32,
    pub steer_curve: f32,
    pub pitch_enabled: bool,
    pub pitch_max_deg: f32,
    pub invert_pitch: bool,
    pub gyro_sensitivity: f32,
    pub gyro_deadzone_dps: f32,
    pub gyro_invert_y: bool,
}

impl ProfileSettings {
    fn from_preset(preset: Preset) -> Self {
        match preset {
            Preset::GtaDrive => Self {
                motion_mode: MotionMode::TiltSteering,
                steer_max_deg: 45.0,
                steer_deadzone_deg: 3.0,
                steer_curve: 1.35,
                pitch_enabled: false,
                pitch_max_deg: 40.0,
                invert_pitch: false,
                gyro_sensitivity: 1.5,
                gyro_deadzone_dps: 3.0,
                gyro_invert_y: false,
            },
            Preset::GtaGyroAim => Self {
                motion_mode: MotionMode::GyroAim,
                steer_max_deg: 45.0,
                steer_deadzone_deg: 3.0,
                steer_curve: 1.2,
                pitch_enabled: false,
                pitch_max_deg: 40.0,
                invert_pitch: false,
                gyro_sensitivity: 1.8,
                gyro_deadzone_dps: 2.5,
                gyro_invert_y: false,
            },
            Preset::GtaFlight => Self {
                motion_mode: MotionMode::FlightStick,
                steer_max_deg: 40.0,
                steer_deadzone_deg: 2.5,
                steer_curve: 1.2,
                pitch_enabled: true,
                pitch_max_deg: 35.0,
                invert_pitch: true,
                gyro_sensitivity: 1.5,
                gyro_deadzone_dps: 3.0,
                gyro_invert_y: false,
            },
            Preset::Standard => Self {
                motion_mode: MotionMode::Off,
                steer_max_deg: 45.0,
                steer_deadzone_deg: 3.0,
                steer_curve: 1.2,
                pitch_enabled: false,
                pitch_max_deg: 40.0,
                invert_pitch: false,
                gyro_sensitivity: 1.5,
                gyro_deadzone_dps: 3.0,
                gyro_invert_y: false,
            },
        }
    }

    fn apply_to(&self, config: &mut MotionConfig) {
        config.motion_mode = self.motion_mode;
        config.steer_max_deg = self.steer_max_deg;
        config.steer_deadzone_deg = self.steer_deadzone_deg;
        config.steer_curve = self.steer_curve;
        config.pitch_enabled = self.pitch_enabled;
        config.pitch_max_deg = self.pitch_max_deg;
        config.invert_pitch = self.invert_pitch;
        config.gyro_sensitivity = self.gyro_sensitivity;
        config.gyro_deadzone_dps = self.gyro_deadzone_dps;
        config.gyro_invert_y = self.gyro_invert_y;
    }

    fn from_config(config: &MotionConfig) -> Self {
        Self {
            motion_mode: config.motion_mode,
            steer_max_deg: config.steer_max_deg,
            steer_deadzone_deg: config.steer_deadzone_deg,
            steer_curve: config.steer_curve,
            pitch_enabled: config.pitch_enabled,
            pitch_max_deg: config.pitch_max_deg,
            invert_pitch: config.invert_pitch,
            gyro_sensitivity: config.gyro_sensitivity,
            gyro_deadzone_dps: config.gyro_deadzone_dps,
            gyro_invert_y: config.gyro_invert_y,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotionConfig {
    pub preset: Preset,
    pub motion_mode: MotionMode,
    pub steer_max_deg: f32,
    pub steer_deadzone_deg: f32,
    pub steer_curve: f32,
    pub pitch_enabled: bool,
    pub pitch_max_deg: f32,
    pub invert_pitch: bool,
    pub gyro_sensitivity: f32,
    pub gyro_deadzone_dps: f32,
    pub gyro_invert_y: bool,
    pub rumble_enabled: bool,
    #[serde(skip)]
    pub(crate) profiles: BTreeMap<Preset, ProfileSettings>,
}

impl MotionConfig {
    pub fn from_preset(preset: Preset) -> Self {
        let profiles = [
            Preset::GtaDrive,
            Preset::GtaGyroAim,
            Preset::GtaFlight,
            Preset::Standard,
        ]
        .into_iter()
        .map(|preset| (preset, ProfileSettings::from_preset(preset)))
        .collect();
        let settings = ProfileSettings::from_preset(preset);
        Self {
            preset,
            motion_mode: settings.motion_mode,
            steer_max_deg: settings.steer_max_deg,
            steer_deadzone_deg: settings.steer_deadzone_deg,
            steer_curve: settings.steer_curve,
            pitch_enabled: settings.pitch_enabled,
            pitch_max_deg: settings.pitch_max_deg,
            invert_pitch: settings.invert_pitch,
            gyro_sensitivity: settings.gyro_sensitivity,
            gyro_deadzone_dps: settings.gyro_deadzone_dps,
            gyro_invert_y: settings.gyro_invert_y,
            rumble_enabled: true,
            profiles,
        }
    }

    pub fn select_preset(&mut self, preset: Preset) {
        self.store_active_profile();
        self.preset = preset;
        let settings = self
            .profiles
            .entry(preset)
            .or_insert_with(|| ProfileSettings::from_preset(preset))
            .clone();
        settings.apply_to(self);
    }

    pub(crate) fn store_active_profile(&mut self) {
        self.profiles
            .insert(self.preset, ProfileSettings::from_config(self));
    }

    pub(crate) fn set_profiles(&mut self, profiles: BTreeMap<Preset, ProfileSettings>) {
        self.profiles = Self::from_preset(self.preset).profiles;
        self.profiles.extend(profiles);
        self.store_active_profile();
    }

    pub(crate) fn restore_profiles(&mut self, profiles: BTreeMap<Preset, ProfileSettings>) {
        self.profiles = Self::from_preset(self.preset).profiles;
        self.profiles.extend(profiles);
        if let Some(settings) = self.profiles.get(&self.preset).cloned() {
            settings.apply_to(self);
        }
    }
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self::from_preset(Preset::GtaDrive)
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "t")]
pub enum ClientMsg {
    #[serde(rename = "btn")]
    Button { b: String, p: bool },
    #[serde(rename = "trig")]
    Trigger {
        #[serde(default)]
        lt: Option<f32>,
        #[serde(default)]
        rt: Option<f32>,
    },
    #[serde(rename = "stick")]
    Stick {
        s: String,
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
    },
    #[serde(rename = "motion")]
    Motion {
        #[serde(default)]
        roll: f32,
        #[serde(default)]
        pitch: f32,
        #[serde(default)]
        yaw_rate: f32,
        #[serde(default)]
        pitch_rate: f32,
        #[serde(default)]
        active: bool,
    },
    #[serde(rename = "preset")]
    SetPreset { preset: Preset },
    #[serde(rename = "reset")]
    Reset,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "t")]
pub enum ServerMsg {
    #[serde(rename = "config")]
    Config { config: MotionConfig },
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    #[serde(rename = "rumble")]
    Rumble { large: u8, small: u8 },
}

#[derive(Debug, Clone, Default)]
pub struct ControllerSnapshot {
    pub buttons: u16,
    pub lt: f32,
    pub rt: f32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub raw_roll: f32,
    pub raw_pitch: f32,
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub vigem_active: bool,
}

pub mod buttons {
    pub const DPAD_UP: u16 = 0x0001;
    pub const DPAD_DOWN: u16 = 0x0002;
    pub const DPAD_LEFT: u16 = 0x0004;
    pub const DPAD_RIGHT: u16 = 0x0008;
    pub const START: u16 = 0x0010;
    pub const BACK: u16 = 0x0020;
    pub const L3: u16 = 0x0040;
    pub const R3: u16 = 0x0080;
    pub const LB: u16 = 0x0100;
    pub const RB: u16 = 0x0200;
    pub const GUIDE: u16 = 0x0400;
    pub const A: u16 = 0x1000;
    pub const B: u16 = 0x2000;
    pub const X: u16 = 0x4000;
    pub const Y: u16 = 0x8000;

    pub fn from_name(name: &str) -> Option<u16> {
        match name.to_ascii_uppercase().as_str() {
            "A" => Some(A),
            "B" => Some(B),
            "X" => Some(X),
            "Y" => Some(Y),
            "LB" => Some(LB),
            "RB" => Some(RB),
            "START" | "MENU" => Some(START),
            "BACK" | "VIEW" | "SELECT" => Some(BACK),
            "GUIDE" | "HOME" => Some(GUIDE),
            "L3" | "LTHUMB" => Some(L3),
            "R3" | "RTHUMB" => Some(R3),
            "DPAD_UP" | "UP" => Some(DPAD_UP),
            "DPAD_DOWN" | "DOWN" => Some(DPAD_DOWN),
            "DPAD_LEFT" | "LEFT" => Some(DPAD_LEFT),
            "DPAD_RIGHT" | "RIGHT" => Some(DPAD_RIGHT),
            _ => None,
        }
    }
}

pub fn map_tilt_axis(angle_deg: f32, deadzone_deg: f32, max_deg: f32, curve: f32) -> f32 {
    let abs = angle_deg.abs();
    if abs <= deadzone_deg {
        return 0.0;
    }
    let span = (max_deg - deadzone_deg).max(1.0);
    let norm = ((abs - deadzone_deg) / span).clamp(0.0, 1.0);
    let curved = norm.powf(curve.clamp(0.3, 4.0));
    curved * angle_deg.signum()
}

pub fn map_gyro_axis(rate_dps: f32, deadzone_dps: f32, sensitivity: f32) -> f32 {
    let abs = rate_dps.abs();
    if abs <= deadzone_dps {
        return 0.0;
    }
    let effective = (abs - deadzone_dps) * sensitivity;
    // 180 deg/s at sensitivity 1.0 saturates stick deflection
    let norm = (effective / 180.0).clamp(0.0, 1.0);
    norm * rate_dps.signum()
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn float_to_i16(v: f32) -> i16 {
    let clamped = v.clamp(-1.0, 1.0);
    if clamped >= 0.0 {
        (clamped * 32767.0).round() as i16
    } else {
        (clamped * 32768.0).round() as i16
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn float_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(target_os = "windows")]
mod backend {
    use super::*;
    use vigem_client::{Client, TargetId, XButtons, XGamepad, Xbox360Wired};

    pub struct VigemTarget {
        target: Xbox360Wired<Client>,
    }

    impl VigemTarget {
        pub fn connect(
            rumble_tx: broadcast::Sender<ServerMsg>,
            config: Arc<Mutex<MotionConfig>>,
        ) -> Result<Self, String> {
            let client = Client::connect().map_err(|e| {
                format!(
                    "Failed to connect to ViGEmBus driver ({e:?}). \
                     Install ViGEmBus from https://github.com/nefarius/ViGEmBus/releases"
                )
            })?;
            let mut target = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
            target
                .plugin()
                .map_err(|e| format!("Failed to plug in virtual Xbox 360 controller: {e:?}"))?;
            target
                .wait_ready()
                .map_err(|e| format!("Virtual controller failed to become ready: {e:?}"))?;

            if let Ok(req) = target.request_notification() {
                req.spawn_thread(move |_req, notif| {
                    let enabled = config.lock().map(|c| c.rumble_enabled).unwrap_or(true);
                    if enabled {
                        let _ = rumble_tx.send(ServerMsg::Rumble {
                            large: notif.large_motor,
                            small: notif.small_motor,
                        });
                    }
                });
            }

            Ok(Self { target })
        }

        pub fn submit(&mut self, snap: &ControllerSnapshot) {
            let report = XGamepad {
                buttons: XButtons(snap.buttons),
                left_trigger: float_to_u8(snap.lt),
                right_trigger: float_to_u8(snap.rt),
                thumb_lx: float_to_i16(snap.lx),
                thumb_ly: float_to_i16(snap.ly),
                thumb_rx: float_to_i16(snap.rx),
                thumb_ry: float_to_i16(snap.ry),
            };
            let _ = self.target.update(&report);
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod backend {
    use super::*;

    pub struct VigemTarget;

    impl VigemTarget {
        pub fn connect(
            _rumble_tx: broadcast::Sender<ServerMsg>,
            _config: Arc<Mutex<MotionConfig>>,
        ) -> Result<Self, String> {
            Ok(Self)
        }

        pub fn submit(&mut self, _snap: &ControllerSnapshot) {}
    }
}

pub struct VirtualGamepad {
    target: Option<backend::VigemTarget>,
    config: Arc<Mutex<MotionConfig>>,
    broadcast_tx: broadcast::Sender<ServerMsg>,
    buttons: u16,
    lt: f32,
    rt: f32,
    touch_lx: f32,
    touch_ly: f32,
    touch_rx: f32,
    touch_ry: f32,
    special_ability: bool,
    motion_lx: f32,
    motion_ly: f32,
    motion_rx: f32,
    motion_ry: f32,
    raw_roll: f32,
    raw_pitch: f32,
}

impl VirtualGamepad {
    pub fn new(
        dry_run: bool,
        config: Arc<Mutex<MotionConfig>>,
        broadcast_tx: broadcast::Sender<ServerMsg>,
    ) -> Result<Self, String> {
        let target = if dry_run {
            None
        } else {
            Some(backend::VigemTarget::connect(
                broadcast_tx.clone(),
                Arc::clone(&config),
            )?)
        };

        Ok(Self {
            target,
            config,
            broadcast_tx,
            buttons: 0,
            lt: 0.0,
            rt: 0.0,
            touch_lx: 0.0,
            touch_ly: 0.0,
            touch_rx: 0.0,
            touch_ry: 0.0,
            special_ability: false,
            motion_lx: 0.0,
            motion_ly: 0.0,
            motion_rx: 0.0,
            motion_ry: 0.0,
            raw_roll: 0.0,
            raw_pitch: 0.0,
        })
    }

    pub fn snapshot(&self) -> ControllerSnapshot {
        ControllerSnapshot {
            buttons: self.buttons
                | if self.special_ability {
                    buttons::L3 | buttons::R3
                } else {
                    0
                },
            lt: self.lt,
            rt: self.rt,
            lx: (self.touch_lx + self.motion_lx).clamp(-1.0, 1.0),
            ly: (self.touch_ly + self.motion_ly).clamp(-1.0, 1.0),
            rx: (self.touch_rx + self.motion_rx).clamp(-1.0, 1.0),
            ry: (self.touch_ry + self.motion_ry).clamp(-1.0, 1.0),
            raw_roll: self.raw_roll,
            raw_pitch: self.raw_pitch,
            vigem_active: self.target.is_some() && cfg!(target_os = "windows"),
        }
    }

    pub fn reset_all(&mut self) {
        self.buttons = 0;
        self.lt = 0.0;
        self.rt = 0.0;
        self.touch_lx = 0.0;
        self.touch_ly = 0.0;
        self.touch_rx = 0.0;
        self.touch_ry = 0.0;
        self.special_ability = false;
        self.motion_lx = 0.0;
        self.motion_ly = 0.0;
        self.motion_rx = 0.0;
        self.motion_ry = 0.0;
        self.flush();
    }

    pub fn handle(&mut self, msg: ClientMsg) {
        match msg {
            ClientMsg::Button { b, p } => {
                if matches!(b.to_ascii_uppercase().as_str(), "SPECIAL" | "CAPS_LOCK") {
                    self.special_ability = p;
                } else if let Some(mask) = buttons::from_name(&b) {
                    if p {
                        self.buttons |= mask;
                    } else {
                        self.buttons &= !mask;
                    }
                }
            }
            ClientMsg::Trigger { lt, rt } => {
                if let Some(v) = lt {
                    self.lt = v.clamp(0.0, 1.0);
                }
                if let Some(v) = rt {
                    self.rt = v.clamp(0.0, 1.0);
                }
            }
            ClientMsg::Stick { s, x, y } => {
                let cx = x.clamp(-1.0, 1.0);
                let cy = y.clamp(-1.0, 1.0);
                if s == "right" {
                    self.touch_rx = cx;
                    self.touch_ry = cy;
                } else {
                    self.touch_lx = cx;
                    self.touch_ly = cy;
                }
            }
            ClientMsg::Motion {
                roll,
                pitch,
                yaw_rate,
                pitch_rate,
                active,
            } => {
                self.raw_roll = roll;
                self.raw_pitch = pitch;
                let cfg = self.config.lock().map(|c| c.clone()).unwrap_or_default();
                match cfg.motion_mode {
                    MotionMode::Off => {
                        self.motion_lx = 0.0;
                        self.motion_ly = 0.0;
                        self.motion_rx = 0.0;
                        self.motion_ry = 0.0;
                    }
                    MotionMode::TiltSteering | MotionMode::FlightStick => {
                        self.motion_rx = 0.0;
                        self.motion_ry = 0.0;
                        self.motion_lx = map_tilt_axis(
                            roll,
                            cfg.steer_deadzone_deg,
                            cfg.steer_max_deg,
                            cfg.steer_curve,
                        );
                        if cfg.pitch_enabled || cfg.motion_mode == MotionMode::FlightStick {
                            let raw_p = if cfg.invert_pitch { -pitch } else { pitch };
                            self.motion_ly = map_tilt_axis(
                                raw_p,
                                cfg.steer_deadzone_deg,
                                cfg.pitch_max_deg,
                                cfg.steer_curve,
                            );
                        } else {
                            self.motion_ly = 0.0;
                        }
                    }
                    MotionMode::GyroAim => {
                        self.motion_lx = 0.0;
                        self.motion_ly = 0.0;
                        if active {
                            self.motion_rx = map_gyro_axis(
                                yaw_rate,
                                cfg.gyro_deadzone_dps,
                                cfg.gyro_sensitivity,
                            );
                            let raw_pr = if cfg.gyro_invert_y {
                                -pitch_rate
                            } else {
                                pitch_rate
                            };
                            self.motion_ry =
                                map_gyro_axis(raw_pr, cfg.gyro_deadzone_dps, cfg.gyro_sensitivity);
                        } else {
                            self.motion_rx = 0.0;
                            self.motion_ry = 0.0;
                        }
                    }
                }
            }
            ClientMsg::SetPreset { preset } => {
                let new_cfg = match self.config.lock() {
                    Ok(mut cfg) => {
                        cfg.select_preset(preset);
                        cfg.clone()
                    }
                    Err(_) => MotionConfig::from_preset(preset),
                };
                self.motion_lx = 0.0;
                self.motion_ly = 0.0;
                self.motion_rx = 0.0;
                self.motion_ry = 0.0;
                let _ = self
                    .broadcast_tx
                    .send(ServerMsg::Config { config: new_cfg });
            }
            ClientMsg::Reset => {
                self.reset_all();
                return;
            }
        }
        self.flush();
    }

    fn flush(&mut self) {
        let snap = self.snapshot();
        if let Some(target) = &mut self.target {
            target.submit(&snap);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_deadzone_and_saturation() {
        assert_eq!(map_tilt_axis(2.0, 3.0, 45.0, 1.3), 0.0);
        assert_eq!(map_tilt_axis(-2.5, 3.0, 45.0, 1.3), 0.0);
        assert_eq!(map_tilt_axis(45.0, 3.0, 45.0, 1.3), 1.0);
        assert_eq!(map_tilt_axis(-60.0, 3.0, 45.0, 1.3), -1.0);
        let mid = map_tilt_axis(24.0, 3.0, 45.0, 1.0);
        assert!((mid - 0.5).abs() < 0.01);
    }

    #[test]
    fn gyro_deadzone_and_sign() {
        assert_eq!(map_gyro_axis(1.5, 2.5, 1.8), 0.0);
        assert!(map_gyro_axis(90.0, 2.5, 1.8) > 0.0);
        assert!(map_gyro_axis(-90.0, 2.5, 1.8) < 0.0);
        assert_eq!(map_gyro_axis(400.0, 2.5, 2.0), 1.0);
    }

    #[test]
    fn runtime_config_keeps_its_flat_phone_payload() {
        let config = MotionConfig::from_preset(Preset::GtaDrive);
        let json = serde_json::to_value(config).unwrap();
        assert!(json.get("profiles").is_none());
    }

    #[test]
    fn gamepad_handles_buttons_and_motion() {
        let cfg = Arc::new(Mutex::new(MotionConfig::from_preset(Preset::GtaDrive)));
        let (tx, _rx) = broadcast::channel(8);
        let mut gp = VirtualGamepad::new(true, cfg, tx).unwrap();

        gp.handle(ClientMsg::Button {
            b: "A".into(),
            p: true,
        });
        gp.handle(ClientMsg::Trigger {
            lt: None,
            rt: Some(0.8),
        });
        gp.handle(ClientMsg::Motion {
            roll: 45.0,
            pitch: 0.0,
            yaw_rate: 0.0,
            pitch_rate: 0.0,
            active: true,
        });

        let snap = gp.snapshot();
        assert_eq!(snap.buttons & buttons::A, buttons::A);
        assert!((snap.rt - 0.8).abs() < 0.001);
        assert!((snap.lx - 1.0).abs() < 0.001);

        gp.reset_all();
        let snap2 = gp.snapshot();
        assert_eq!(snap2.buttons, 0);
        assert_eq!(snap2.rt, 0.0);
        assert_eq!(snap2.lx, 0.0);
    }

    #[test]
    fn special_ability_holds_both_stick_buttons_without_clearing_manual_l3() {
        let cfg = Arc::new(Mutex::new(MotionConfig::from_preset(Preset::GtaDrive)));
        let (tx, _rx) = broadcast::channel(8);
        let mut gp = VirtualGamepad::new(true, cfg, tx).unwrap();

        gp.handle(ClientMsg::Button {
            b: "L3".into(),
            p: true,
        });
        gp.handle(ClientMsg::Button {
            b: "SPECIAL".into(),
            p: true,
        });

        let pressed = gp.snapshot();
        assert_eq!(
            pressed.buttons & (buttons::L3 | buttons::R3),
            buttons::L3 | buttons::R3
        );

        gp.handle(ClientMsg::Button {
            b: "CAPS_LOCK".into(),
            p: false,
        });

        let released = gp.snapshot();
        assert_eq!(released.buttons & buttons::L3, buttons::L3);
        assert_eq!(released.buttons & buttons::R3, 0);
    }

    #[test]
    fn selecting_preset_restores_its_own_tuning_values() {
        let config = Arc::new(Mutex::new(MotionConfig::from_preset(Preset::GtaDrive)));
        {
            let mut cfg = config.lock().unwrap();
            cfg.steer_max_deg = 72.0;
            cfg.steer_deadzone_deg = 4.5;
            cfg.steer_curve = 1.8;
            cfg.pitch_enabled = false;
            cfg.pitch_max_deg = 29.0;
            cfg.invert_pitch = false;
            cfg.rumble_enabled = false;
        }

        let (tx, _rx) = broadcast::channel(8);
        let mut gamepad = VirtualGamepad::new(true, Arc::clone(&config), tx).unwrap();
        gamepad.handle(ClientMsg::SetPreset {
            preset: Preset::GtaFlight,
        });

        {
            let mut cfg = config.lock().unwrap();
            assert_eq!(cfg.preset, Preset::GtaFlight);
            assert_eq!(cfg.motion_mode, MotionMode::FlightStick);
            assert_eq!(cfg.steer_max_deg, 40.0);
            assert_eq!(cfg.pitch_max_deg, 35.0);
            assert!(cfg.pitch_enabled);
            assert!(!cfg.rumble_enabled);
            cfg.steer_max_deg = 67.0;
            cfg.pitch_max_deg = 31.0;
        }

        gamepad.handle(ClientMsg::SetPreset {
            preset: Preset::GtaGyroAim,
        });
        {
            let mut cfg = config.lock().unwrap();
            assert_eq!(cfg.motion_mode, MotionMode::GyroAim);
            assert_eq!(cfg.gyro_sensitivity, 1.8);
            assert_eq!(cfg.gyro_deadzone_dps, 2.5);
            cfg.gyro_sensitivity = 2.7;
            cfg.gyro_deadzone_dps = 5.5;
            cfg.gyro_invert_y = true;
        }

        gamepad.handle(ClientMsg::SetPreset {
            preset: Preset::GtaDrive,
        });
        let cfg = config.lock().unwrap();
        assert_eq!(cfg.preset, Preset::GtaDrive);
        assert_eq!(cfg.steer_max_deg, 72.0);
        assert_eq!(cfg.steer_deadzone_deg, 4.5);
        assert_eq!(cfg.steer_curve, 1.8);
        assert!(!cfg.pitch_enabled);
        assert_eq!(cfg.pitch_max_deg, 29.0);
        assert!(!cfg.invert_pitch);
        assert!(!cfg.rumble_enabled);
        drop(cfg);

        gamepad.handle(ClientMsg::SetPreset {
            preset: Preset::GtaFlight,
        });
        let cfg = config.lock().unwrap();
        assert_eq!(cfg.steer_max_deg, 67.0);
        assert_eq!(cfg.pitch_max_deg, 31.0);
        drop(cfg);

        gamepad.handle(ClientMsg::SetPreset {
            preset: Preset::GtaGyroAim,
        });
        let cfg = config.lock().unwrap();
        assert_eq!(cfg.gyro_sensitivity, 2.7);
        assert_eq!(cfg.gyro_deadzone_dps, 5.5);
        assert!(cfg.gyro_invert_y);
    }
}
