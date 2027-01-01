use crate::{apu, audio, cartridge, console, cpu, ppu};

use console::Console;
use cpu::Bus;
use macroquad::{miniquad::conf::Platform, prelude::*};
use std::path::PathBuf;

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

pub fn window_conf() -> Conf {
    Conf {
        window_title: "hitEmu".to_string(),
        window_width: 900,
        window_height: 720,
        sample_count: 1,
        fullscreen: false,
        high_dpi: false,
        icon: None,
        platform: Platform::default(),
        window_resizable: true,
    }
}

struct Emulator {
    console: Console,
    cpu: cpu::Cpu,
    path: PathBuf,
    paused: bool,
    sample_rate: u32,
}

fn load_rom(path: PathBuf, sample_rate: u32) -> Result<Emulator, String> {
    let cartidge_data =
        cartridge::Cartridge::parse_rom(&path).map_err(|error| error.to_string())?;
    let mut console = Console::new(cartidge_data);
    console.apu.set_sample_rate(sample_rate);
    let mut cpu = cpu::Cpu::new();
    cpu.internal_reset(&mut console);
    Ok(Emulator {
        console,
        cpu,
        path,
        paused: false,
        sample_rate,
    })
}

fn clock_cpu_cycle(emulator: &mut Emulator) -> u32 {
    let request = emulator.console.apu.step();
    let mut dots = 3;
    if let Some(address) = request {
        let value = emulator.console.read(address);
        emulator.console.apu.supply_dmc_byte(value);
        emulator.cpu.cycles = emulator.cpu.cycles.wrapping_add(4);
        for _ in 0..4 {
            let _ = emulator.console.apu.step();
            for _ in 0..3 {
                emulator.console.ppu.step();
            }
        }
        dots += 12;
    }
    for _ in 0..3 {
        emulator.console.ppu.step();
    }
    dots
}

pub async fn run() {
    let mut emulator = None;
    let mut status = "Open a ROM to begin".to_string();
    let mut notice = String::new();
    let mut audio_status = String::new();
    let mut audio = match audio::AudioOutput::new() {
        Ok(output) => Some(output),
        Err(error) => {
            audio_status = error;
            None
        }
    };
    let sample_rate = audio
        .as_ref()
        .map_or(44_100, audio::AudioOutput::sample_rate);
    if let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) {
        match load_rom(path, sample_rate) {
            Ok(loaded) => {
                status = format!("Loaded {}", loaded.path.display());
                emulator = Some(loaded);
            }
            Err(error) => notice = error,
        }
    }
    let mut screen_image = Image::gen_image_color(256, 240, BLACK);
    let texture = Texture2D::from_image(&screen_image);
    texture.set_filter(FilterMode::Nearest);
    let mut samples = Vec::with_capacity(1024);
    let mut volume = 0.7f32;
    let mut muted = false;
    let mut scale = 3u8;
    let mut fullscreen = false;
    let mut key_binding: Option<usize> = None;
    let button_names = ["A", "B", "Select", "Start", "Up", "Down", "Left", "Right"];
    let key_codes = [
        KeyCode::Z,
        KeyCode::X,
        KeyCode::Space,
        KeyCode::Enter,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::A,
        KeyCode::S,
        KeyCode::D,
        KeyCode::F,
        KeyCode::Q,
        KeyCode::W,
    ];

    loop {
        clear_background(BLACK);
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            64.0,
            Color::from_rgba(27, 30, 34, 255),
        );

        if button("Open", 10.0, 10.0, 62.0)
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("NES ROM", &["nes"])
                .pick_file()
        {
            match load_rom(path, sample_rate) {
                Ok(loaded) => {
                    status = format!("Loaded {}", loaded.path.display());
                    notice.clear();
                    emulator = Some(loaded);
                }
                Err(error) => notice = error,
            }
        }

        if let Some(emulator) = emulator.as_mut() {
            let label = if emulator.paused { "Resume" } else { "Pause" };
            if button(label, 78.0, 10.0, 66.0) {
                emulator.paused = !emulator.paused;
            }
            if button("Reset", 150.0, 10.0, 56.0) {
                emulator.console.ram.fill(0);
                emulator.console.ppu = ppu::Ppu::new(&emulator.console.cartridge);
                emulator.console.apu = apu::Apu::new();
                emulator.console.apu.set_sample_rate(emulator.sample_rate);
                emulator.cpu.internal_reset(&mut emulator.console);
                emulator.paused = false;
            }
        } else {
            let _ = button("Pause", 78.0, 10.0, 66.0);
            let _ = button("Reset", 150.0, 10.0, 56.0);
        }

        if button(if muted { "Unmute" } else { "Mute" }, 212.0, 10.0, 78.0) {
            muted = !muted;
        }
        draw_rectangle(298.0, 17.0, 82.0, 8.0, Color::from_rgba(70, 75, 82, 255));
        draw_rectangle(
            298.0,
            17.0,
            82.0 * volume,
            8.0,
            Color::from_rgba(110, 180, 230, 255),
        );
        if is_mouse_button_down(MouseButton::Left) {
            let (mouse_x, mouse_y) = mouse_position();
            if (290.0..=388.0).contains(&mouse_x) && (9.0..=34.0).contains(&mouse_y) {
                volume = ((mouse_x - 298.0) / 82.0).clamp(0.0, 1.0);
            }
        }
        if let Some(output) = audio.as_mut() {
            output.set_volume(if muted { 0.0 } else { volume });
        }

        if button("-", 392.0, 10.0, 30.0) {
            scale = scale.saturating_sub(1).max(1);
        }
        draw_text(format!("{scale}x"), 429.0, 29.0, 18.0, WHITE);
        if button("+", 453.0, 10.0, 30.0) {
            scale = (scale + 1).min(5);
        }
        if button(
            if fullscreen { "Window" } else { "Full" },
            488.0,
            10.0,
            58.0,
        ) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        if button("Keys", 551.0, 10.0, 52.0) {
            key_binding = key_binding.map_or(Some(0), |_| None);
        }

        if let Some(binding) = key_binding {
            let mut selected = None;
            for key in key_codes {
                if is_key_pressed(key) {
                    selected = Some(key);
                    break;
                }
            }
            if let Some(key) = selected {
                if let Some(emulator) = emulator.as_mut() {
                    emulator.console.joypad1.set_key(binding, key);
                }
                key_binding = Some((binding + 1) % 8);
            }
            let key_name = emulator
                .as_ref()
                .and_then(|loaded| loaded.console.joypad1.key(binding))
                .map(|key| format!("{key:?}"))
                .unwrap_or_else(|| "—".to_string());
            draw_text(
                format!(
                    "Press a key for {} (currently {})",
                    button_names[binding], key_name
                ),
                615.0,
                28.0,
                16.0,
                WHITE,
            );
        }

        if let Some(emulator) = emulator.as_mut() {
            if !emulator.paused {
                let mut ppu_cycles = 0u32;
                while ppu_cycles < 89_342 {
                    if emulator.console.ppu.nmi_interrupt {
                        emulator.console.ppu.nmi_interrupt = false;
                        emulator.cpu.nmi(&mut emulator.console);
                        for _ in 0..7 {
                            ppu_cycles += clock_cpu_cycle(emulator);
                        }
                    }
                    if emulator.console.apu.irq_pending() && !emulator.cpu.p.interrupt {
                        emulator.cpu.irq(&mut emulator.console);
                        for _ in 0..7 {
                            ppu_cycles += clock_cpu_cycle(emulator);
                        }
                    }
                    let cpu_cycles = emulator
                        .cpu
                        .make_step_and_return_cycles(&mut emulator.console);
                    for _ in 0..cpu_cycles {
                        ppu_cycles += clock_cpu_cycle(emulator);
                    }
                    if emulator.console.dma_pending {
                        emulator.console.dma_pending = false;
                        let dma_cycles = if emulator.cpu.cycles & 1 == 0 {
                            513
                        } else {
                            514
                        };
                        emulator.cpu.cycles = emulator.cpu.cycles.wrapping_add(dma_cycles);
                        for _ in 0..dma_cycles {
                            ppu_cycles += clock_cpu_cycle(emulator);
                        }
                    }
                }
                emulator.console.apu.take_samples(&mut samples);
                if let Some(output) = audio.as_ref() {
                    output.push_samples(&samples);
                }
            }
            for (index, color_index) in emulator.console.ppu.screen_buffer.iter().enumerate() {
                let (r, g, b) = NES_PALETTE[*color_index as usize & 0x3F];
                screen_image.set_pixel(
                    (index % 256) as u32,
                    (index / 256) as u32,
                    Color::from_rgba(r, g, b, 255),
                );
            }
            status = format!(
                "{}{}",
                emulator
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy(),
                if emulator.paused { "  (paused)" } else { "" }
            );
        }

        if emulator.is_some() {
            texture.update(&screen_image);
            let available_width = screen_width();
            let available_height = (screen_height() - 70.0).max(0.0);
            let fitted_scale = (available_width / 256.0)
                .min(available_height / 240.0)
                .min(scale as f32)
                .max(0.0);
            let width = 256.0 * fitted_scale;
            let height = 240.0 * fitted_scale;
            draw_texture_ex(
                &texture,
                (screen_width() - width) / 2.0,
                68.0 + (available_height - height) / 2.0,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(width, height)),
                    ..Default::default()
                },
            );
        }
        draw_text(
            &status,
            12.0,
            57.0,
            17.0,
            Color::from_rgba(220, 220, 220, 255),
        );
        if !notice.is_empty() {
            draw_text(
                &notice,
                12.0,
                screen_height() - 12.0,
                16.0,
                Color::from_rgba(255, 150, 130, 255),
            );
        }
        if !audio_status.is_empty() && key_binding.is_none() {
            draw_text(
                &audio_status,
                690.0,
                28.0,
                16.0,
                Color::from_rgba(240, 170, 120, 255),
            );
        }
        next_frame().await;
    }
}

fn button(label: &str, x: f32, y: f32, width: f32) -> bool {
    let (mouse_x, mouse_y) = mouse_position();
    let hovered = (x..=x + width).contains(&mouse_x) && (y..=y + 34.0).contains(&mouse_y);
    draw_rectangle(
        x,
        y,
        width,
        34.0,
        if hovered {
            Color::from_rgba(75, 85, 96, 255)
        } else {
            Color::from_rgba(48, 53, 60, 255)
        },
    );
    let text_width = measure_text(label, None, 17, 1.0).width;
    draw_text(label, x + (width - text_width) / 2.0, y + 23.0, 17.0, WHITE);
    hovered && is_mouse_button_pressed(MouseButton::Left)
}
