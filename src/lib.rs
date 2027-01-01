pub mod apu;
pub mod cartridge;
pub mod console;
pub mod cpu;
pub mod joypad;
pub mod ppu;

use console::Console;
use cpu::Bus;
use std::path::PathBuf;

pub struct Emulator {
    pub console: Console,
    pub cpu: cpu::Cpu,
    pub path: PathBuf,
    pub paused: bool,
    sample_rate: u32,
}

impl Emulator {
    pub fn load(path: PathBuf, sample_rate: u32) -> Result<Self, String> {
        let cartridge =
            cartridge::Cartridge::parse_rom(&path).map_err(|error| error.to_string())?;
        let mut console = Console::new(cartridge);
        console.apu.set_sample_rate(sample_rate);
        let mut cpu = cpu::Cpu::new();
        cpu.internal_reset(&mut console);
        Ok(Self {
            console,
            cpu,
            path,
            paused: false,
            sample_rate,
        })
    }

    pub fn reset(&mut self) {
        self.console.reset();
        self.console.apu.set_sample_rate(self.sample_rate);
        self.cpu.internal_reset(&mut self.console);
        self.paused = false;
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(8_000);
        self.console.apu.set_sample_rate(self.sample_rate);
    }

    pub fn run_frame(&mut self, samples: &mut Vec<f32>) {
        samples.clear();
        if self.paused {
            return;
        }

        let mut ppu_cycles = 0u32;
        while ppu_cycles < 89_342 {
            if self.console.ppu.nmi_interrupt {
                self.console.ppu.nmi_interrupt = false;
                self.cpu.nmi(&mut self.console);
                for _ in 0..7 {
                    ppu_cycles += clock_cpu_cycle(self);
                }
            }
            if self.console.apu.irq_pending() && !self.cpu.p.interrupt {
                self.cpu.irq(&mut self.console);
                for _ in 0..7 {
                    ppu_cycles += clock_cpu_cycle(self);
                }
            }
            let cpu_cycles = self.cpu.make_step_and_return_cycles(&mut self.console);
            for _ in 0..cpu_cycles {
                ppu_cycles += clock_cpu_cycle(self);
            }
            if self.console.dma_pending {
                self.console.dma_pending = false;
                let dma_cycles = if self.cpu.cycles & 1 == 0 { 513 } else { 514 };
                self.cpu.cycles = self.cpu.cycles.wrapping_add(dma_cycles);
                for _ in 0..dma_cycles {
                    ppu_cycles += clock_cpu_cycle(self);
                }
            }
        }
        self.console.apu.take_samples(samples);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cartridge_without_prg_ram_reads_open_bus_and_ignores_writes() {
        let mut data = vec![0; 16 + 0x4000];
        data[..4].copy_from_slice(b"NES\x1a");
        data[4] = 1;
        data[7] = 0x08;
        data[11] = 0x07;
        let cartridge = cartridge::Cartridge::from_bytes(&data).unwrap();
        let mut console = Console::new(cartridge);
        assert_eq!(console.read(0x6000), 0);
        console.write(0x6000, 0xA5);
        assert_eq!(console.read(0x6000), 0);
    }

    #[test]
    fn reset_reinitializes_cpu_and_console_without_replacing_the_rom() {
        let path = std::env::temp_dir().join(format!(
            "hitEmu-reset-{}-{}.nes",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_nanos())
        ));
        let mut data = vec![0; 16 + 0x4000];
        data[..4].copy_from_slice(b"NES\x1a");
        data[4] = 1;
        data[16 + 0x3FFC] = 0x00;
        data[16 + 0x3FFD] = 0x80;
        std::fs::write(&path, data).unwrap();
        let mut emulator = Emulator::load(path.clone(), 44_100).unwrap();
        emulator.console.ram[0] = 0xA5;
        emulator.cpu.a = 0x5A;
        emulator.paused = true;
        emulator.reset();
        assert_eq!(emulator.cpu.pc, 0x8000);
        assert_eq!(emulator.cpu.a, 0);
        assert_eq!(emulator.console.ram[0], 0);
        assert!(!emulator.paused);
        assert_eq!(emulator.path, path);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn runs_frames_for_local_mario_and_donkey_kong_when_available() {
        for path in [
            "Super Mario Bros. (World).nes",
            "Donkey Kong (World) (Rev 1).nes",
        ] {
            if std::path::Path::new(path).exists() {
                let mut emulator = Emulator::load(PathBuf::from(path), 44_100).unwrap();
                let initial_pc = emulator.cpu.pc;
                let mut samples = Vec::new();
                for _ in 0..120 {
                    emulator.run_frame(&mut samples);
                }
                assert_ne!(emulator.cpu.pc, initial_pc);
                let mut visible_colors = [false; 64];
                for pixel in &emulator.console.ppu.screen_buffer {
                    visible_colors[*pixel as usize & 0x3F] = true;
                }
                assert!(visible_colors.iter().filter(|visible| **visible).count() > 1);
                emulator.reset();
                assert_eq!(emulator.cpu.pc, initial_pc);
            }
        }
    }

    #[test]
    fn mario_start_button_reaches_the_game_over_the_controller_bus() {
        let path = PathBuf::from("Super Mario Bros. (World).nes");
        if !path.exists() {
            return;
        }

        let mut pressed = Emulator::load(path.clone(), 44_100).unwrap();
        let mut released = Emulator::load(path, 44_100).unwrap();
        let mut pressed_samples = Vec::new();
        let mut released_samples = Vec::new();
        for _ in 0..180 {
            pressed.run_frame(&mut pressed_samples);
            released.run_frame(&mut released_samples);
        }
        pressed.console.joypad1.set_button_state(1 << 3);
        for _ in 0..5 {
            pressed.run_frame(&mut pressed_samples);
            released.run_frame(&mut released_samples);
        }
        pressed.console.joypad1.set_button_state(0);
        for _ in 0..115 {
            pressed.run_frame(&mut pressed_samples);
            released.run_frame(&mut released_samples);
        }
        let changed_pixels = pressed
            .console
            .ppu
            .screen_buffer
            .iter()
            .zip(&released.console.ppu.screen_buffer)
            .filter(|(left, right)| left != right)
            .count();
        assert!(
            changed_pixels > 5_000,
            "Start did not move the game off the title screen ({changed_pixels} pixels differ)"
        );
    }
}
