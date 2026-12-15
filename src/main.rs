mod config;
mod gamepad;
mod server;
mod tls;

use eframe::egui;
use gamepad::{MotionConfig, MotionMode, Preset, buttons};
use qrcode::{Color, QrCode};
use server::ServerHandle;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

struct WebPadApp {
    rt: tokio::runtime::Runtime,
    server: Option<ServerHandle>,
    config: Arc<Mutex<MotionConfig>>,
    port_input: String,
    error_msg: Option<String>,
    config_warning: Option<String>,
    qr_texture: Option<egui::TextureHandle>,
    qr_url: String,
    copied_feedback: bool,
}

impl WebPadApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let (motion_config, config_warning) = match config::load_motion_config() {
            Ok(Some(config)) => (config, None),
            Ok(None) => {
                let config = MotionConfig::default();
                let warning = config::save_motion_config(&config)
                    .err()
                    .map(|error| format!("Could not create tuning config: {error}"));
                (config, warning)
            }
            Err(error) => (
                MotionConfig::default(),
                Some(format!(
                    "Could not load tuning config; using defaults: {error}"
                )),
            ),
        };
        let config = Arc::new(Mutex::new(motion_config));

        let mut app = Self {
            rt,
            server: None,
            config,
            port_input: "8765".to_string(),
            error_msg: None,
            config_warning,
            qr_texture: None,
            qr_url: String::new(),
            copied_feedback: false,
        };
        app.start_server(&cc.egui_ctx);
        app
    }

    fn start_server(&mut self, ctx: &egui::Context) {
        self.error_msg = None;
        let port: u16 = match self.port_input.trim().parse() {
            Ok(p) if p > 0 => p,
            _ => {
                self.error_msg = Some("Port must be a number between 1 and 65535.".to_string());
                return;
            }
        };

        let dry_run = !cfg!(target_os = "windows");
        match ServerHandle::start(port, dry_run, Arc::clone(&self.config), self.rt.handle()) {
            Ok(handle) => {
                self.update_qr(ctx, &handle.url);
                self.server = Some(handle);
            }
            Err(err) => {
                self.error_msg = Some(err);
            }
        }
    }

    fn stop_server(&mut self) {
        if let Some(mut handle) = self.server.take() {
            handle.stop();
        }
        self.qr_texture = None;
        self.qr_url.clear();
    }

    fn update_qr(&mut self, ctx: &egui::Context, url: &str) {
        if self.qr_url == url && self.qr_texture.is_some() {
            return;
        }
        let Ok(code) = QrCode::new(url.as_bytes()) else {
            return;
        };

        let quiet = 2usize;
        let width = code.width();
        let total = width + quiet * 2;
        let scale = 5usize;
        let img_size = total * scale;

        let mut pixels = vec![egui::Color32::WHITE; img_size * img_size];
        for y in 0..width {
            for x in 0..width {
                if code[(x, y)] == Color::Dark {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = (x + quiet) * scale + sx;
                            let py = (y + quiet) * scale + sy;
                            pixels[py * img_size + px] = egui::Color32::BLACK;
                        }
                    }
                }
            }
        }

        let image = egui::ColorImage {
            size: [img_size, img_size],
            pixels,
        };
        self.qr_texture = Some(ctx.load_texture("qr_code", image, egui::TextureOptions::NEAREST));
        self.qr_url = url.to_string();
    }
}

fn format_buttons(mask: u16) -> String {
    let names = [
        (buttons::A, "A"),
        (buttons::B, "B"),
        (buttons::X, "X"),
        (buttons::Y, "Y"),
        (buttons::LB, "LB"),
        (buttons::RB, "RB"),
        (buttons::L3, "L3"),
        (buttons::R3, "R3"),
        (buttons::START, "START"),
        (buttons::BACK, "BACK"),
        (buttons::DPAD_UP, "UP"),
        (buttons::DPAD_DOWN, "DOWN"),
        (buttons::DPAD_LEFT, "LEFT"),
        (buttons::DPAD_RIGHT, "RIGHT"),
    ];
    let active: Vec<&str> = names
        .iter()
        .filter(|(bit, _)| mask & bit != 0)
        .map(|(_, name)| *name)
        .collect();
    if active.is_empty() {
        "None".to_string()
    } else {
        active.join(" + ")
    }
}

impl eframe::App for WebPadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("WebPad — Universal Motion Gamepad");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(srv) = &self.server {
                        let count = srv.connected_clients.load(Ordering::Relaxed);
                        let (color, label) = if count > 0 {
                            (
                                egui::Color32::from_rgb(63, 185, 80),
                                format!("{count} phone(s) connected"),
                            )
                        } else {
                            (
                                egui::Color32::from_rgb(88, 166, 255),
                                "Listening".to_string(),
                            )
                        };
                        ui.colored_label(color, label);
                    } else {
                        ui.colored_label(egui::Color32::from_rgb(248, 81, 73), "Stopped");
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("Port:");
                let running = self.server.is_some();
                ui.add_enabled(
                    !running,
                    egui::TextEdit::singleline(&mut self.port_input).desired_width(60.0),
                );
                if running {
                    if ui.button("Stop Server").clicked() {
                        self.stop_server();
                    }
                } else if ui.button("Start Server").clicked() {
                    self.start_server(ctx);
                }

                if cfg!(not(target_os = "windows")) {
                    ui.weak("(Dry-run mode on non-Windows host)");
                } else if self.server.is_some() {
                    ui.colored_label(
                        egui::Color32::from_rgb(63, 185, 80),
                        "ViGEmBus Xbox 360 active",
                    );
                }
            });

            if let Some(err) = &self.error_msg {
                ui.add_space(4.0);
                ui.colored_label(egui::Color32::from_rgb(248, 81, 73), err);
            }
            if let Some(warning) = &self.config_warning {
                ui.add_space(4.0);
                ui.colored_label(egui::Color32::from_rgb(210, 153, 34), warning);
            }

            ui.separator();

            ui.columns(2, |cols| {
                // Left column: QR & Connection
                cols[0].vertical_centered(|ui| {
                    if let Some(srv) = &self.server {
                        if let Some(tex) = &self.qr_texture {
                            ui.image((tex.id(), egui::vec2(180.0, 180.0)));
                        }
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(&srv.url).strong().size(15.0));
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui
                                .button(if self.copied_feedback {
                                    "Copied!"
                                } else {
                                    "Copy URL"
                                })
                                .clicked()
                            {
                                ctx.copy_text(srv.url.clone());
                                self.copied_feedback = true;
                            }
                            if ui.button("Copy CA URL").clicked() {
                                ctx.copy_text(format!("{}/ca.crt", srv.url));
                            }
                        });
                        ui.add_space(6.0);
                        ui.weak("iOS/Android require HTTPS for motion sensors.");
                        ui.weak(format!("CA: {}", srv.ca_cert_path.display()));
                        ui.add_space(4.0);
                        if let Ok(last) = srv.last_event.lock() {
                            ui.weak(last.as_str());
                        }
                    } else {
                        ui.add_space(50.0);
                        ui.weak("Server is stopped.");
                    }
                });

                // Right column: Motion Profile & Live Monitor
                cols[1].vertical(|ui| {
                    let mut config_changed = false;
                    if let Ok(mut cfg) = self.config.lock() {
                        ui.label(egui::RichText::new("Profile Preset").strong());
                        ui.horizontal_wrapped(|ui| {
                            for (preset, label) in [
                                (Preset::GtaDrive, "GTA V: Drive"),
                                (Preset::GtaGyroAim, "GTA V: Gyro Aim"),
                                (Preset::GtaFlight, "GTA V: Flight"),
                                (Preset::Standard, "Standard"),
                            ] {
                                if ui
                                    .selectable_label(cfg.preset == preset, label)
                                    .clicked()
                                {
                                    *cfg = MotionConfig::from_preset(preset);
                                    config_changed = true;
                                }
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("Motion Mode:");
                            egui::ComboBox::from_id_salt("motion_mode")
                                .selected_text(match cfg.motion_mode {
                                    MotionMode::Off => "Off",
                                    MotionMode::TiltSteering => "Tilt Steering",
                                    MotionMode::GyroAim => "Gyro Aim",
                                    MotionMode::FlightStick => "Flight Stick",
                                })
                                .show_ui(ui, |ui| {
                                    config_changed |= ui
                                        .selectable_value(
                                            &mut cfg.motion_mode,
                                            MotionMode::TiltSteering,
                                            "Tilt Steering",
                                        )
                                        .changed();
                                    config_changed |= ui
                                        .selectable_value(
                                            &mut cfg.motion_mode,
                                            MotionMode::GyroAim,
                                            "Gyro Aim",
                                        )
                                        .changed();
                                    config_changed |= ui
                                        .selectable_value(
                                            &mut cfg.motion_mode,
                                            MotionMode::FlightStick,
                                            "Flight Stick",
                                        )
                                        .changed();
                                    config_changed |= ui
                                        .selectable_value(
                                            &mut cfg.motion_mode,
                                            MotionMode::Off,
                                            "Off",
                                        )
                                        .changed();
                                });
                        });

                        match cfg.motion_mode {
                            MotionMode::TiltSteering | MotionMode::FlightStick => {
                                config_changed |= ui
                                    .add(
                                        egui::Slider::new(&mut cfg.steer_max_deg, 15.0..=90.0)
                                            .text("Max Steer (°)"),
                                    )
                                    .changed();
                                config_changed |= ui
                                    .add(
                                        egui::Slider::new(
                                            &mut cfg.steer_deadzone_deg,
                                            0.0..=15.0,
                                        )
                                        .text("Deadzone (°)"),
                                    )
                                    .changed();
                                config_changed |= ui
                                    .add(
                                        egui::Slider::new(&mut cfg.steer_curve, 0.5..=2.5)
                                            .text("Curve"),
                                    )
                                    .changed();
                                config_changed |= ui
                                    .checkbox(&mut cfg.pitch_enabled, "Tilt Pitch -> Left Stick Y")
                                    .changed();
                                if cfg.pitch_enabled || cfg.motion_mode == MotionMode::FlightStick {
                                    config_changed |= ui
                                        .checkbox(&mut cfg.invert_pitch, "Invert Pitch")
                                        .changed();
                                }
                            }
                            MotionMode::GyroAim => {
                                config_changed |= ui
                                    .add(
                                        egui::Slider::new(&mut cfg.gyro_sensitivity, 0.2..=5.0)
                                            .text("Gyro Sensitivity"),
                                    )
                                    .changed();
                                config_changed |= ui
                                    .add(
                                        egui::Slider::new(&mut cfg.gyro_deadzone_dps, 0.0..=15.0)
                                            .text("Deadzone (°/s)"),
                                    )
                                    .changed();
                                config_changed |= ui
                                    .checkbox(&mut cfg.gyro_invert_y, "Invert Gyro Y")
                                    .changed();
                            }
                            MotionMode::Off => {}
                        }

                        config_changed |= ui
                            .checkbox(&mut cfg.rumble_enabled, "Forward Rumble to Phone")
                            .changed();
                    }

                    if config_changed {
                        self.config_warning = match self.config.lock() {
                            Ok(config) => config::save_motion_config(&config)
                                .err()
                                .map(|error| {
                                    format!("Could not save tuning config: {error}")
                                }),
                            Err(_) => {
                                Some("Could not save tuning config: config lock poisoned".to_string())
                            }
                        };
                        if let Some(srv) = &self.server {
                            srv.push_config();
                        }
                    }

                    ui.separator();
                    ui.label(egui::RichText::new("Live Xbox 360 State").strong());
                    if let Some(srv) = &self.server {
                        let snap = srv.snapshot();
                        ui.monospace(format!(
                            "L Stick: {:+.2}, {:+.2}\nR Stick: {:+.2}, {:+.2}\nLT: {:.2}   RT: {:.2}\nTilt: {:+.1}° / {:+.1}°\nButtons: {}",
                            snap.lx,
                            snap.ly,
                            snap.rx,
                            snap.ry,
                            snap.lt,
                            snap.rt,
                            snap.raw_roll,
                            snap.raw_pitch,
                            format_buttons(snap.buttons)
                        ));
                    }
                });
            });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 440.0])
            .with_min_inner_size([640.0, 400.0])
            .with_resizable(true),
        ..Default::default()
    };

    eframe::run_native(
        "WebPad — Universal Motion Gamepad",
        options,
        Box::new(|cc| Ok(Box::new(WebPadApp::new(cc)))),
    )
}
