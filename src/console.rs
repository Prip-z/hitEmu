use crate::apu;
use crate::cartridge;
use crate::cpu::Bus;
use crate::joypad;
use crate::ppu;

pub struct Console {
    pub ram: Vec<u8>,
    pub ppu: ppu::Ppu,
    pub cartridge: cartridge::Cartridge,
    pub joypad1: joypad::Joypad,
    pub joypad2: joypad::Joypad,
    pub apu: apu::Apu,
    pub dma_pending: bool,
}

impl Console {
    pub fn new(cartridge: cartridge::Cartridge) -> Self {
        let ppu = ppu::Ppu::new(&cartridge);
        Self {
            ram: vec![0; 0x0800],
            ppu,
            cartridge,
            joypad1: joypad::Joypad::new(),
            joypad2: joypad::Joypad::new(),
            apu: apu::Apu::new(),
            dma_pending: false,
        }
    }

    pub fn reset(&mut self) {
        self.ram.fill(0);
        self.ppu = ppu::Ppu::new(&self.cartridge);
        self.apu = apu::Apu::new();
        self.joypad1.reset();
        self.joypad2.reset();
        self.dma_pending = false;
    }
}

impl Bus for Console {
    fn read(&mut self, address: u16) -> u8 {
        match address {
            0x0000..=0x1FFF => self.ram[(address % 0x0800) as usize],
            0x2000..=0x3FFF => self.ppu.read_register(address % 8),
            0x4015 => self.apu.read_register(address),
            0x4016 => self.joypad1.read_state(),
            0x4017 => self.joypad2.read_state(),
            0x4020..=0x5FFF => 0,
            0x6000..=0x7FFF => {
                if self.cartridge.prg_ram.is_empty() {
                    0
                } else {
                    self.cartridge.prg_ram
                        [(address - 0x6000) as usize % self.cartridge.prg_ram.len()]
                }
            }
            0x8000..=0xFFFF => self.cartridge.read_prg(address),
            _ => 0,
        }
    }
    fn write(&mut self, address: u16, data: u8) {
        match address {
            0x0000..=0x1FFF => {
                self.ram[(address % 0x0800) as usize] = data;
            }
            0x2000..=0x3FFF => {
                self.ppu.write_register(address % 8, data);
            }
            0x4000..=0x4013 => {
                self.apu.write_register(address, data);
            }
            0x4015 => {
                self.apu.write_register(address, data);
            }
            0x4017 => {
                self.apu.write_register(address, data);
            }
            0x4014 => {
                let page_address = (data as u16) << 8;
                for i in 0..=255u16 {
                    let byte = self.read(page_address.wrapping_add(i));
                    self.ppu.write_oam_dma(byte);
                }
                self.dma_pending = true;
            }
            0x4016 => {
                self.joypad1.step(data);
                self.joypad2.step(data);
            }
            0x6000..=0x7FFF => {
                if !self.cartridge.prg_ram.is_empty() {
                    let index = (address - 0x6000) as usize % self.cartridge.prg_ram.len();
                    self.cartridge.prg_ram[index] = data;
                }
            }
            0x4020..=0x5FFF => {}
            0x8000..=0xFFFF => {}

            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console() -> Console {
        let mut data = vec![0; 16 + 0x4000];
        data[..4].copy_from_slice(b"NES\x1a");
        data[4] = 1;
        Console::new(cartridge::Cartridge::from_bytes(&data).unwrap())
    }

    #[test]
    fn ram_prg_ram_and_ppu_registers_are_mapped() {
        let mut console = console();
        console.write(0x0003, 0x36);
        assert_eq!(console.read(0x0803), 0x36);
        console.write(0x6000, 0xA7);
        assert_eq!(console.read(0x6000), 0xA7);

        console.write(0x2006, 0x20);
        console.write(0x2006, 0x00);
        console.write(0x2007, 0x5C);
        console.write(0x2006, 0x20);
        console.write(0x2006, 0x00);
        let _ = console.read(0x2007);
        assert_eq!(console.read(0x2007), 0x5C);
    }

    #[test]
    fn oam_dma_copies_the_cpu_page_with_ram_mirroring() {
        let mut console = console();
        for (index, value) in console.ram.iter_mut().take(256).enumerate() {
            *value = index as u8 ^ 0xA5;
        }
        console.write(0x4014, 0);
        for (index, value) in console.ppu.oam.iter().enumerate() {
            assert_eq!(*value, index as u8 ^ 0xA5);
        }
        assert!(console.dma_pending);
    }

    #[test]
    fn controller_and_apu_status_registers_are_accessible() {
        let mut console = console();
        console.joypad1.set_button_state(0b0000_0101);
        console.write(0x4016, 0);
        assert_eq!(console.read(0x4016), 1);
        assert_eq!(console.read(0x4016), 0);
        assert_eq!(console.read(0x4016), 1);

        console.write(0x4015, 1);
        console.write(0x4003, 0xF8);
        assert_eq!(console.read(0x4015) & 1, 1);
    }

    #[test]
    fn controller_strobe_resets_both_serial_readers() {
        let mut console = console();
        console.joypad1.set_button_state(0);
        console.joypad2.set_button_state(0);

        for _ in 0..2 {
            console.write(0x4016, 1);
            console.write(0x4016, 0);
            for _ in 0..8 {
                assert_eq!(console.read(0x4017), 0);
            }
            assert_eq!(console.read(0x4017), 1);
        }
    }
}
