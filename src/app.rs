use crate::audio::{self, AudioOutput};
use eframe::egui::{self, Color32, Key, TextureHandle, TextureOptions, Vec2};
use hitemu_core::Emulator;
use hitemu_core::joypad::JoypadKey;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const SCREEN_WIDTH: usize = 256;
const SCREEN_HEIGHT: usize = 240;
const RECENT_LIMIT: usize = 10;

const NES_PALETTE: [(u8, u8, u8); 64] = [
    (0x80, 0x80, 0x80),
    (0x00, 0x3D, 0xA6),
    (0x00, 0x12, 0xB0),
    (0x44, 0x00, 0x96),
    (0xA1, 0x00, 0x5E),
    (0xC7, 0x00, 0x18),
    (0xB5, 0x17, 0x00),
    (0x86, 0x30, 0x00),
    (0x50, 0x48, 0x00),
    (0x11, 0x5E, 0x00),
    (0x00, 0x62, 0x00),
    (0x00, 0x52, 0x00),
    (0x00, 0x3B, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0xC0, 0xC0, 0xC0),
    (0x00, 0xFC, 0xFC),
    (0x00, 0x82, 0xFC),
    (0x68, 0x44, 0xFC),
    (0xE4, 0x30, 0xFC),
    (0xFC, 0x22, 0x9C),
    (0xFC, 0x3C, 0x00),
    (0xCC, 0x62, 0x00),
    (0x9E, 0x80, 0x00),
    (0x0C, 0x9E, 0x00),
    (0x00, 0xA2, 0x00),
    (0x00, 0x8E, 0x00),
    (0x00, 0x7E, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0xFC, 0xFC, 0xFC),
    (0x3C, 0xBC, 0xFC),
    (0x68, 0x88, 0xFC),
    (0x98, 0x78, 0xFC),
    (0xFC, 0x74, 0xFC),
    (0xFC, 0x78, 0x9C),
    (0xFC, 0x90, 0x00),
    (0xE4, 0xA8, 0x00),
    (0xBC, 0xBC, 0x00),
    (0x32, 0xD6, 0x00),
    (0x00, 0xD4, 0x00),
    (0x38, 0xD4, 0x00),
    (0x00, 0xC0, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0xFC, 0xFC, 0xFC),
    (0xA4, 0xE4, 0xFC),
    (0xB8, 0xB8, 0xFC),
    (0xD8, 0xB8, 0xFC),
    (0xFC, 0xB8, 0xFC),
    (0xFC, 0xB8, 0xD8),
    (0xFC, 0xC0, 0xB0),
    (0xF0, 0xD0, 0xB0),
    (0xEC, 0xE0, 0xB0),
    (0xBC, 0xF0, 0xB0),
    (0xB8, 0xF8, 0xB8),
    (0xC0, 0xF0, 0xC0),
    (0x00, 0xF8, 0xFC),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
    (0x00, 0x00, 0x00),
];

#[derive(Clone, Copy, PartialEq)]
enum SettingsTab {
    Video,
    Audio,
    Input,
    General,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    scale_limit: u8,
    volume: f32,
    muted: bool,
    audio_device: Option<String>,
    keys: [JoypadKey; 8],
    recent_roms: Vec<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scale_limit: 3,
            volume: 0.7,
            muted: false,
            audio_device: None,
            keys: [
                JoypadKey::Z,
                JoypadKey::X,
                JoypadKey::Space,
                JoypadKey::Enter,
                JoypadKey::Up,
                JoypadKey::Down,
                JoypadKey::Left,
                JoypadKey::Right,
            ],
            recent_roms: Vec::new(),
        }
    }
}

pub struct EmulatorApp {
    emulator: Option<Emulator>,
    screen_texture: TextureHandle,
    frame_rgb: Vec<u8>,
    samples: Vec<f32>,
    audio: Option<AudioOutput>,
    audio_status: Option<String>,
    audio_devices: Vec<String>,
    audio_devices_error: Option<String>,
    settings: Settings,
    settings_open: bool,
    settings_tab: SettingsTab,
    binding_target: Option<usize>,
    fullscreen: bool,
    about_open: bool,
    notice: Option<String>,
}

impl EmulatorApp {
    pub fn new(creation_context: &eframe::CreationContext<'_>) -> Self {
        creation_context.egui_ctx.set_visuals(egui::Visuals::dark());
        creation_context
            .egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(900.0, 680.0)));
        creation_context
            .egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(80.0, 40.0)));
        let mut settings: Settings = creation_context
            .storage
            .and_then(|storage| eframe::get_value(storage, "settings"))
            .unwrap_or_default();
        settings.scale_limit = settings.scale_limit.clamp(1, 6);
        settings.volume = if settings.volume.is_finite() {
            settings.volume.clamp(0.0, 1.0)
        } else {
            0.7
        };
        settings.recent_roms.truncate(RECENT_LIMIT);
        let initial_image = egui::ColorImage::from_rgb(
            [SCREEN_WIDTH, SCREEN_HEIGHT],
            &vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 3],
        );
        let screen_texture = creation_context.egui_ctx.load_texture(
            "game-frame",
            initial_image,
            TextureOptions::NEAREST,
        );
        let mut app = Self {
            emulator: None,
            screen_texture,
            frame_rgb: vec![0; SCREEN_WIDTH * SCREEN_HEIGHT * 3],
            samples: Vec::with_capacity(1024),
            audio: None,
            audio_status: None,
            audio_devices: Vec::new(),
            audio_devices_error: None,
            settings,
            settings_open: false,
            settings_tab: SettingsTab::Video,
            binding_target: None,
            fullscreen: false,
            about_open: false,
            notice: None,
        };
        app.refresh_audio_devices();
        app.start_audio();
        if let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) {
            app.open_rom(path);
        }
        app
    }

    fn open_rom(&mut self, path: PathBuf) {
        let sample_rate = self.audio.as_ref().map_or(44_100, AudioOutput::sample_rate);
        match Emulator::load(path.clone(), sample_rate) {
            Ok(emulator) => {
                self.emulator = Some(emulator);
                self.settings.recent_roms.retain(|recent| recent != &path);
                self.settings.recent_roms.insert(0, path);
                self.settings.recent_roms.truncate(RECENT_LIMIT);
                self.notice = None;
            }
            Err(error) => {
                self.notice = Some(error);
            }
        }
    }

    fn open_rom_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("NES ROM", &["nes"])
            .pick_file()
        {
            self.open_rom(path);
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped_files = ctx.input(|input| input.raw.dropped_files.clone());
        if dropped_files.is_empty() {
            return;
        }
        if dropped_files.len() != 1 {
            self.notice = Some("Drop one ROM file at a time.".to_string());
            return;
        }
        let path = dropped_files[0].path().to_path_buf();
        if !path.as_os_str().is_empty() {
            self.open_rom(path);
        } else {
            self.notice = Some("The dropped item has no readable file path.".to_string());
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (open, pause, reset, toggle_fullscreen, escape) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::CTRL, Key::O),
                input.consume_key(egui::Modifiers::NONE, Key::F5),
                input.consume_key(egui::Modifiers::CTRL, Key::R),
                input.consume_key(egui::Modifiers::ALT, Key::Enter),
                input.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        if open {
            self.open_rom_dialog();
        }
        if pause {
            if let Some(emulator) = self.emulator.as_mut() {
                emulator.paused = !emulator.paused;
            }
        }
        if reset {
            if let Some(emulator) = self.emulator.as_mut() {
                emulator.reset();
            }
        }
        if toggle_fullscreen {
            self.set_fullscreen(ctx, !self.fullscreen);
        }
        if escape && self.settings_open {
            self.settings_open = false;
        } else if escape && self.fullscreen {
            self.set_fullscreen(ctx, false);
        }
    }

    fn set_fullscreen(&mut self, ctx: &egui::Context, fullscreen: bool) {
        self.fullscreen = fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
    }

    fn handle_binding_input(&mut self, ctx: &egui::Context) {
        let Some(target) = self.binding_target else {
            return;
        };
        let key = ctx.input(|input| {
            if input.key_pressed(Key::Escape) {
                return Some(None);
            }
            KEY_OPTIONS
                .iter()
                .find(|(_, key)| input.key_pressed(*key))
                .map(|(binding, _)| Some(*binding))
        });
        if let Some(key) = key {
            if let Some(binding) = key {
                self.settings.keys[target] = binding;
                if let Some(emulator) = self.emulator.as_mut() {
                    emulator.console.joypad1.set_key(target, binding);
                }
            }
            self.binding_target = None;
        }
    }

    fn update_controller(&mut self, ctx: &egui::Context) {
        let input_allowed = gameplay_input_allowed(
            self.settings_open,
            self.binding_target,
            ctx.text_edit_focused(),
        );
        let state = if input_allowed {
            controller_button_state(ctx, &self.settings.keys)
        } else {
            0
        };
        if let Some(emulator) = self.emulator.as_mut() {
            emulator.console.joypad1.set_button_state(state);
        }
    }

    fn run_emulator_frame(&mut self, ctx: &egui::Context) {
        self.update_controller(ctx);
        if let Some(emulator) = self.emulator.as_mut() {
            emulator.run_frame(&mut self.samples);
            if !self.samples.is_empty()
                && let Some(audio) = self.audio.as_ref()
            {
                audio.push_samples(&self.samples);
            }
            for (index, color_index) in emulator.console.ppu.screen_buffer.iter().enumerate() {
                let (red, green, blue) = NES_PALETTE[*color_index as usize & 0x3F];
                let offset = index * 3;
                self.frame_rgb[offset] = red;
                self.frame_rgb[offset + 1] = green;
                self.frame_rgb[offset + 2] = blue;
            }
            self.screen_texture.set(
                egui::ColorImage::from_rgb([SCREEN_WIDTH, SCREEN_HEIGHT], &self.frame_rgb),
                TextureOptions::NEAREST,
            );
        }
    }

    fn start_audio(&mut self) {
        self.audio = None;
        match AudioOutput::new(
            self.settings.audio_device.as_deref(),
            self.effective_volume(),
        ) {
            Ok(output) => {
                let sample_rate = output.sample_rate();
                if let Some(emulator) = self.emulator.as_mut() {
                    emulator.set_sample_rate(sample_rate);
                }
                self.audio = Some(output);
                self.audio_status = None;
            }
            Err(error) => {
                if let Some(emulator) = self.emulator.as_mut() {
                    emulator.set_sample_rate(44_100);
                }
                self.audio_status = Some(error);
            }
        }
    }

    fn effective_volume(&self) -> f32 {
        if self.settings.muted {
            0.0
        } else {
            self.settings.volume
        }
    }

    fn refresh_audio_devices(&mut self) {
        match audio::output_devices() {
            Ok(devices) => {
                self.audio_devices = devices;
                self.audio_devices_error = None;
            }
            Err(error) => {
                self.audio_devices.clear();
                self.audio_devices_error = Some(error);
            }
        }
    }

    fn render_menu(&mut self, root: &mut egui::Ui) {
        egui::Panel::top("menu-bar").show(root, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open ROM…").on_hover_text("Ctrl+O").clicked() {
                        ui.close();
                        self.open_rom_dialog();
                    }
                    ui.menu_button("Recent ROMs", |ui| {
                        if self.settings.recent_roms.is_empty() {
                            ui.label("No recent ROMs");
                        } else {
                            let recent = self.settings.recent_roms.clone();
                            for path in recent {
                                let title = path.file_name().map_or_else(
                                    || path.display().to_string(),
                                    |name| name.to_string_lossy().into_owned(),
                                );
                                if ui
                                    .button(title)
                                    .on_hover_text(path.display().to_string())
                                    .clicked()
                                {
                                    ui.close();
                                    self.open_rom(path);
                                }
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Exit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Emulation", |ui| {
                    let loaded = self.emulator.is_some();
                    let paused = self
                        .emulator
                        .as_ref()
                        .is_some_and(|emulator| emulator.paused);
                    if ui
                        .add_enabled(
                            loaded,
                            egui::Button::new(if paused {
                                "Resume      F5"
                            } else {
                                "Pause      F5"
                            }),
                        )
                        .clicked()
                    {
                        if let Some(emulator) = self.emulator.as_mut() {
                            emulator.paused = !emulator.paused;
                        }
                        ui.close();
                    }
                    if ui
                        .add_enabled(loaded, egui::Button::new("Reset      Ctrl+R"))
                        .clicked()
                    {
                        if let Some(emulator) = self.emulator.as_mut() {
                            emulator.reset();
                        }
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    let mut fullscreen = self.fullscreen;
                    if ui
                        .checkbox(&mut fullscreen, "Fullscreen      Alt+Enter")
                        .changed()
                    {
                        self.set_fullscreen(ui.ctx(), fullscreen);
                    }
                    ui.separator();
                    ui.menu_button("Integer scale", |ui| {
                        for scale in [1, 2, 3, 4, 5, 6] {
                            if ui
                                .radio_value(
                                    &mut self.settings.scale_limit,
                                    scale,
                                    format!("{scale}×"),
                                )
                                .clicked()
                            {
                                ui.close();
                            }
                        }
                    });
                });
                ui.menu_button("Settings", |ui| {
                    if ui.button("Preferences…").clicked() {
                        self.settings_open = true;
                        self.refresh_audio_devices();
                        ui.close();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("About hitEmu").clicked() {
                        self.about_open = true;
                        ui.close();
                    }
                });
                let state = self.emulator.as_ref().map_or("No ROM", |emulator| {
                    if emulator.paused { "Paused" } else { "Running" }
                });
                let audio = if self.audio.is_some() {
                    "Audio on"
                } else if self.audio_status.is_some() {
                    "Audio off"
                } else {
                    "Audio"
                };
                let label = format!("{state} · {audio}");
                let path = self
                    .emulator
                    .as_ref()
                    .map(|emulator| emulator.path.display().to_string());
                let details = [
                    path.as_deref(),
                    self.audio_status.as_deref(),
                    self.notice.as_deref(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n");
                ui.separator();
                if self.audio_status.is_some() || self.notice.is_some() {
                    ui.colored_label(Color32::from_rgb(220, 180, 125), label)
                        .on_hover_text(details);
                } else {
                    ui.weak(label).on_hover_text(details);
                }
            });
        });
    }

    fn render_game_area(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let has_dropped_file = ctx.input(|input| !input.raw.hovered_files.is_empty());
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(25, 27, 30)))
            .show(root, |ui| {
                let area = ui.available_rect_before_wrap().intersect(ui.clip_rect());
                if self.emulator.is_some() {
                    let pixels_per_point = ctx.pixels_per_point();
                    let viewport_size =
                        ctx.input(|input| input.viewport().inner_rect.map(|rect| rect.size()));
                    let available_width = viewport_size.map_or(area.width(), |size| size.x);
                    let available_height = viewport_size.map_or(area.height(), |size| size.y);
                    let fit_scale = (available_width * pixels_per_point / SCREEN_WIDTH as f32)
                        .min(
                            (available_height - 32.0).max(0.0) * pixels_per_point
                                / SCREEN_HEIGHT as f32,
                        )
                        .floor()
                        .max(1.0);
                    let scale = fit_scale.min(self.settings.scale_limit as f32);
                    let image_size = Vec2::new(
                        SCREEN_WIDTH as f32 * scale / pixels_per_point,
                        SCREEN_HEIGHT as f32 * scale / pixels_per_point,
                    );
                    let image_rect = egui::Rect::from_center_size(area.center(), image_size);
                    ui.put(
                        image_rect,
                        egui::Image::new((self.screen_texture.id(), image_size))
                            .texture_options(TextureOptions::NEAREST),
                    );
                } else {
                    let mut empty_state = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(area)
                            .layout(egui::Layout::top_down(egui::Align::Center)),
                    );
                    empty_state.add_space(area.height() * 0.37);
                    empty_state.vertical_centered(|ui| {
                        ui.label(
                            egui::RichText::new("No ROM loaded")
                                .size(18.0)
                                .color(Color32::from_gray(220)),
                        );
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Drop a .nes file here or open one from File.")
                                .color(Color32::from_gray(155)),
                        );
                        ui.add_space(12.0);
                        if ui.button("Open ROM…").clicked() {
                            self.open_rom_dialog();
                        }
                    });
                }
                if has_dropped_file {
                    let banner = egui::Rect::from_min_size(
                        egui::pos2(area.left(), area.top()),
                        Vec2::new(area.width(), 34.0),
                    );
                    ui.painter()
                        .rect_filled(banner, 0.0, Color32::from_rgb(49, 55, 62));
                    ui.painter().text(
                        banner.center(),
                        egui::Align2::CENTER_CENTER,
                        "Release one ROM file to open it",
                        egui::FontId::proportional(14.0),
                        Color32::from_gray(230),
                    );
                }
            });
    }

    fn render_settings(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        egui::Window::new("Settings")
            .open(&mut open)
            .default_width(430.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (tab, title) in [
                        (SettingsTab::Video, "Video"),
                        (SettingsTab::Audio, "Audio"),
                        (SettingsTab::Input, "Input"),
                        (SettingsTab::General, "General"),
                    ] {
                        ui.selectable_value(&mut self.settings_tab, tab, title);
                    }
                });
                ui.separator();
                match self.settings_tab {
                    SettingsTab::Video => self.render_video_settings(ui),
                    SettingsTab::Audio => self.render_audio_settings(ui),
                    SettingsTab::Input => self.render_input_settings(ui),
                    SettingsTab::General => self.render_general_settings(ui),
                }
            });
        self.settings_open = open;
    }

    fn render_video_settings(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("scale-limit")
            .selected_text(format!("{}× maximum", self.settings.scale_limit))
            .show_ui(ui, |ui| {
                for scale in [1, 2, 3, 4, 5, 6] {
                    ui.selectable_value(&mut self.settings.scale_limit, scale, format!("{scale}×"));
                }
            });
        ui.label("Integer scaling, nearest-neighbor filtering, source aspect ratio.");
        let mut fullscreen = self.fullscreen;
        if ui.checkbox(&mut fullscreen, "Fullscreen").changed() {
            self.set_fullscreen(ui.ctx(), fullscreen);
        }
    }

    fn render_audio_settings(&mut self, ui: &mut egui::Ui) {
        ui.add(egui::Slider::new(&mut self.settings.volume, 0.0..=1.0).text("Volume"));
        ui.checkbox(&mut self.settings.muted, "Mute");
        if let Some(audio) = self.audio.as_ref() {
            audio.set_volume(self.effective_volume());
        }

        let current_device = self
            .settings
            .audio_device
            .clone()
            .unwrap_or_else(|| "System default".to_string());
        let mut selected_device = None;
        egui::ComboBox::from_id_salt("audio-device")
            .selected_text(current_device)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(self.settings.audio_device.is_none(), "System default")
                    .clicked()
                {
                    selected_device = Some(None);
                }
                for device in &self.audio_devices {
                    if ui
                        .selectable_label(
                            self.settings.audio_device.as_ref() == Some(device),
                            device,
                        )
                        .clicked()
                    {
                        selected_device = Some(Some(device.clone()));
                    }
                }
            });
        if let Some(device) = selected_device {
            self.settings.audio_device = device;
            self.start_audio();
        }
        ui.horizontal(|ui| {
            if ui.button("Refresh devices").clicked() {
                self.refresh_audio_devices();
            }
            if ui.button("Retry audio").clicked() {
                self.start_audio();
            }
        });
        if let Some(error) = self.audio_devices_error.as_ref() {
            ui.colored_label(Color32::from_rgb(220, 180, 125), error);
        }
        if let Some(error) = self.audio_status.as_ref() {
            ui.colored_label(Color32::from_rgb(220, 180, 125), error);
        } else if let Some(audio) = self.audio.as_ref() {
            ui.weak(format!("Output active · {} Hz", audio.sample_rate()));
        }
    }

    fn render_input_settings(&mut self, ui: &mut egui::Ui) {
        let labels = ["A", "B", "Select", "Start", "Up", "Down", "Left", "Right"];
        for (index, label) in labels.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(*label);
                if self.binding_target == Some(index) {
                    ui.weak("Press a key…");
                } else if ui
                    .button(format!("{:?}", self.settings.keys[index]))
                    .clicked()
                {
                    self.binding_target = Some(index);
                }
            });
        }
    }

    fn render_general_settings(&mut self, ui: &mut egui::Ui) {
        ui.label("Settings and the recent ROM list are saved when hitEmu closes.");
        ui.label("Command-line ROM paths are opened at startup.");
        if ui.button("Clear recent ROMs").clicked() {
            self.settings.recent_roms.clear();
        }
    }

    fn render_about(&mut self, ctx: &egui::Context) {
        let mut open = self.about_open;
        egui::Window::new("About hitEmu")
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("hitEmu · NES emulator");
                ui.label("iNES 1.0 and supported NES 2.0 NROM cartridges.");
                ui.label("Mapper 0 · horizontal and vertical mirroring.");
            });
        self.about_open = open;
    }

    fn handle_audio_error(&mut self) {
        let error = self.audio.as_ref().and_then(AudioOutput::take_stream_error);
        if let Some(error) = error {
            self.audio = None;
            self.audio_status = Some(format!("Audio output stopped: {error}"));
        }
    }
}

impl eframe::App for EmulatorApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);
        self.handle_binding_input(&ctx);
        self.handle_audio_error();
        self.run_emulator_frame(&ctx);
        self.render_menu(ui);
        self.render_game_area(ui);
        if self.settings_open {
            self.render_settings(&ctx);
        }
        if self.about_open {
            self.render_about(&ctx);
        }
        if self
            .emulator
            .as_ref()
            .is_some_and(|emulator| !emulator.paused)
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if self.audio.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, "settings", &self.settings);
    }
}

fn gameplay_input_allowed(
    settings_open: bool,
    binding_target: Option<usize>,
    text_edit_focused: bool,
) -> bool {
    !settings_open && binding_target.is_none() && !text_edit_focused
}

fn controller_button_state(ctx: &egui::Context, keys: &[JoypadKey; 8]) -> u8 {
    let mut state = 0u8;
    ctx.input(|input| {
        for (index, binding) in keys.iter().enumerate() {
            if input.key_down(to_egui_key(*binding)) {
                state |= 1 << index;
            }
        }
    });
    state
}

fn to_egui_key(key: JoypadKey) -> Key {
    match key {
        JoypadKey::Z => Key::Z,
        JoypadKey::X => Key::X,
        JoypadKey::Space => Key::Space,
        JoypadKey::Enter => Key::Enter,
        JoypadKey::Up => Key::ArrowUp,
        JoypadKey::Down => Key::ArrowDown,
        JoypadKey::Left => Key::ArrowLeft,
        JoypadKey::Right => Key::ArrowRight,
        JoypadKey::A => Key::A,
        JoypadKey::S => Key::S,
        JoypadKey::D => Key::D,
        JoypadKey::F => Key::F,
        JoypadKey::Q => Key::Q,
        JoypadKey::W => Key::W,
    }
}

const KEY_OPTIONS: [(JoypadKey, Key); 14] = [
    (JoypadKey::Z, Key::Z),
    (JoypadKey::X, Key::X),
    (JoypadKey::Space, Key::Space),
    (JoypadKey::Enter, Key::Enter),
    (JoypadKey::Up, Key::ArrowUp),
    (JoypadKey::Down, Key::ArrowDown),
    (JoypadKey::Left, Key::ArrowLeft),
    (JoypadKey::Right, Key::ArrowRight),
    (JoypadKey::A, Key::A),
    (JoypadKey::S, Key::S),
    (JoypadKey::D, Key::D),
    (JoypadKey::F, Key::F),
    (JoypadKey::Q, Key::Q),
    (JoypadKey::W, Key::W),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_egui_focus_does_not_disable_controller_input() {
        let context = egui::Context::default();
        context.memory_mut(|memory| memory.request_focus(egui::Id::unique("menu-widget")));

        let keys = Settings::default().keys;
        let mut state = 0;
        let mut output = context.run_ui(
            egui::RawInput {
                events: vec![egui::Event::Key {
                    key: Key::ArrowRight,
                    physical_key: Some(Key::ArrowRight),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            |ui| {
                let context = ui.ctx();
                assert!(context.egui_wants_keyboard_input());
                assert!(!context.text_edit_focused());
                assert!(gameplay_input_allowed(
                    false,
                    None,
                    context.text_edit_focused()
                ));
                state = controller_button_state(context, &keys);
            },
        );
        output.textures_delta.clear();
        assert_eq!(state, 1 << 7);
    }

    #[test]
    fn settings_binding_and_text_edit_focus_disable_controller_input() {
        assert!(!gameplay_input_allowed(true, None, false));
        assert!(!gameplay_input_allowed(false, Some(0), false));
        assert!(!gameplay_input_allowed(false, None, true));
    }
}
