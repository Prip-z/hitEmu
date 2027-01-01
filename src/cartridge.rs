use std::fs;
use std::path::Path;

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum MirroringType {
    Horizontal,
    Vertical,
}

#[derive(Debug, PartialEq)]
pub enum CartridgeError {
    Io(String),
    InvalidHeader,
    InvalidPrgSize,
    InvalidChrSize,
    InvalidPrgRamSize,
    InvalidChrRamSize,
    TruncatedRom,
    UnsupportedMapper(u16),
    UnsupportedSubmapper(u8),
    UnsupportedMirroring,
}

impl std::fmt::Display for CartridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "Could not read ROM: {error}"),
            Self::InvalidHeader => write!(formatter, "The file is not a valid iNES or NES 2.0 ROM"),
            Self::InvalidPrgSize => write!(formatter, "The ROM has an unsupported PRG ROM size"),
            Self::InvalidChrSize => write!(formatter, "The ROM has an unsupported CHR ROM size"),
            Self::InvalidPrgRamSize => {
                write!(formatter, "The cartridge has an unsupported PRG RAM size")
            }
            Self::InvalidChrRamSize => {
                write!(formatter, "The cartridge has an unsupported CHR RAM size")
            }
            Self::TruncatedRom => write!(formatter, "The ROM file is truncated"),
            Self::UnsupportedMapper(mapper) => {
                write!(formatter, "Mapper {mapper} is not supported")
            }
            Self::UnsupportedSubmapper(submapper) => {
                write!(formatter, "Mapper 0 submapper {submapper} is not supported")
            }
            Self::UnsupportedMirroring => {
                write!(formatter, "Four-screen mirroring is not supported")
            }
        }
    }
}

impl std::error::Error for CartridgeError {}

#[derive(Debug, PartialEq, Clone)]
pub struct Cartridge {
    pub prg_rom: Vec<u8>,
    pub prg_ram: Vec<u8>,
    pub chr_rom: Vec<u8>,
    pub mapper: u16,
    pub submapper: u8,
    pub mirroring: MirroringType,
    pub chr_is_ram: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum RomFormat {
    Ines,
    Nes2,
}

impl Cartridge {
    pub fn parse_rom(file_path: impl AsRef<Path>) -> Result<Cartridge, CartridgeError> {
        let rom_data =
            fs::read(file_path).map_err(|error| CartridgeError::Io(error.to_string()))?;
        Self::from_bytes(&rom_data)
    }

    pub fn from_bytes(rom_data: &[u8]) -> Result<Cartridge, CartridgeError> {
        if rom_data.len() < 16 || &rom_data[..4] != b"NES\x1a" {
            return Err(CartridgeError::InvalidHeader);
        }

        let format = if rom_data[7] & 0x0C == 0x08 {
            RomFormat::Nes2
        } else {
            RomFormat::Ines
        };
        let mapper = match format {
            RomFormat::Ines => ((rom_data[6] >> 4) | (rom_data[7] & 0xF0)) as u16,
            RomFormat::Nes2 => {
                ((rom_data[6] >> 4) | (rom_data[7] & 0xF0)) as u16
                    | (((rom_data[8] & 0x0F) as u16) << 8)
            }
        };
        let submapper = if format == RomFormat::Nes2 {
            rom_data[8] >> 4
        } else {
            0
        };
        if mapper != 0 {
            return Err(CartridgeError::UnsupportedMapper(mapper));
        }
        if submapper != 0 {
            return Err(CartridgeError::UnsupportedSubmapper(submapper));
        }
        if rom_data[6] & 0x08 != 0 {
            return Err(CartridgeError::UnsupportedMirroring);
        }

        let prg_size = match format {
            RomFormat::Ines => (rom_data[4] as usize)
                .checked_mul(16 * 1024)
                .ok_or(CartridgeError::InvalidPrgSize)?,
            RomFormat::Nes2 => decode_rom_size(rom_data[4], rom_data[9] & 0x0F, 16 * 1024)
                .ok_or(CartridgeError::InvalidPrgSize)?,
        };
        if prg_size != 16 * 1024 && prg_size != 32 * 1024 {
            return Err(CartridgeError::InvalidPrgSize);
        }

        let chr_size = match format {
            RomFormat::Ines => (rom_data[5] as usize)
                .checked_mul(8 * 1024)
                .ok_or(CartridgeError::InvalidChrSize)?,
            RomFormat::Nes2 => decode_rom_size(rom_data[5], rom_data[9] >> 4, 8 * 1024)
                .ok_or(CartridgeError::InvalidChrSize)?,
        };
        if chr_size != 0 && chr_size != 8 * 1024 {
            return Err(CartridgeError::InvalidChrSize);
        }

        let prg_ram_size = match format {
            RomFormat::Ines => {
                let banks = if rom_data[8] == 0 {
                    1
                } else {
                    rom_data[8] as usize
                };
                banks
                    .checked_mul(8 * 1024)
                    .ok_or(CartridgeError::InvalidPrgRamSize)?
            }
            RomFormat::Nes2 => {
                let volatile = decode_ram_size(rom_data[10] & 0x0F)
                    .ok_or(CartridgeError::InvalidPrgRamSize)?;
                let non_volatile =
                    decode_ram_size(rom_data[10] >> 4).ok_or(CartridgeError::InvalidPrgRamSize)?;
                volatile
                    .checked_add(non_volatile)
                    .ok_or(CartridgeError::InvalidPrgRamSize)?
            }
        };
        if prg_ram_size > 8 * 1024 {
            return Err(CartridgeError::InvalidPrgRamSize);
        }

        let chr_ram_size = match format {
            RomFormat::Ines if chr_size == 0 => 8 * 1024,
            RomFormat::Ines => 0,
            RomFormat::Nes2 => {
                let volatile = decode_ram_size(rom_data[11] & 0x0F)
                    .ok_or(CartridgeError::InvalidChrRamSize)?;
                let non_volatile =
                    decode_ram_size(rom_data[11] >> 4).ok_or(CartridgeError::InvalidChrRamSize)?;
                volatile
                    .checked_add(non_volatile)
                    .ok_or(CartridgeError::InvalidChrRamSize)?
            }
        };
        if chr_size == 0 && chr_ram_size != 8 * 1024 {
            return Err(CartridgeError::InvalidChrRamSize);
        }

        let trainer_size = if rom_data[6] & 0x04 != 0 { 512 } else { 0 };
        if trainer_size != 0 && prg_ram_size < 0x1200 {
            return Err(CartridgeError::InvalidPrgRamSize);
        }
        let expected_size = 16usize
            .checked_add(trainer_size)
            .and_then(|size| size.checked_add(prg_size))
            .and_then(|size| size.checked_add(chr_size))
            .ok_or(CartridgeError::TruncatedRom)?;
        if rom_data.len() < expected_size {
            return Err(CartridgeError::TruncatedRom);
        }

        let prg_start = 16 + trainer_size;
        let chr_start = prg_start + prg_size;
        let mut prg_ram = vec![0; prg_ram_size];
        if trainer_size != 0 {
            prg_ram[0x1000..0x1200].copy_from_slice(&rom_data[16..16 + trainer_size]);
        }
        Ok(Cartridge {
            prg_rom: rom_data[prg_start..chr_start].to_vec(),
            prg_ram,
            chr_rom: if chr_size == 0 {
                vec![0; chr_ram_size]
            } else {
                rom_data[chr_start..chr_start + chr_size].to_vec()
            },
            mapper,
            submapper,
            mirroring: if rom_data[6] & 1 == 0 {
                MirroringType::Horizontal
            } else {
                MirroringType::Vertical
            },
            chr_is_ram: chr_size == 0,
        })
    }

    pub fn read_prg(&self, address: u16) -> u8 {
        let Some(index) = address.checked_sub(0x8000) else {
            return 0;
        };
        self.prg_rom[index as usize % self.prg_rom.len()]
    }
}

fn decode_rom_size(lsb: u8, msb: u8, bank_size: u64) -> Option<usize> {
    let size = if msb == 0x0F {
        let exponent = lsb >> 2;
        let multiplier = ((lsb & 0x03) as u64) * 2 + 1;
        1u64.checked_shl(exponent as u32)?.checked_mul(multiplier)?
    } else {
        (((msb as u64) << 8) | lsb as u64).checked_mul(bank_size)?
    };
    usize::try_from(size).ok()
}

fn decode_ram_size(shift: u8) -> Option<usize> {
    if shift == 0 {
        Some(0)
    } else {
        64usize.checked_shl(shift as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ines_rom(prg_banks: u8, chr_banks: u8) -> Vec<u8> {
        let mut data = vec![0; 16 + prg_banks as usize * 0x4000 + chr_banks as usize * 0x2000];
        data[..4].copy_from_slice(b"NES\x1a");
        data[4] = prg_banks;
        data[5] = chr_banks;
        data
    }

    fn nes2_rom(prg_size: u8, chr_size: u8) -> Vec<u8> {
        let mut data = ines_rom(prg_size, chr_size);
        data[7] = 0x08;
        data
    }

    #[test]
    fn parses_ines_nrom_and_chr_ram() {
        let cart = Cartridge::from_bytes(&ines_rom(1, 0)).unwrap();
        assert_eq!(cart.prg_rom.len(), 0x4000);
        assert_eq!(cart.prg_ram.len(), 0x2000);
        assert_eq!(cart.chr_rom.len(), 0x2000);
        assert!(cart.chr_is_ram);
        assert_eq!(cart.read_prg(0x8000), cart.read_prg(0xC000));
        assert_eq!(cart.read_prg(0), 0);
    }

    #[test]
    fn parses_nes2_nrom_sizes_and_ram_declarations() {
        let mut data = nes2_rom(2, 1);
        data[10] = 0x70;
        data[11] = 0x70;
        let cart = Cartridge::from_bytes(&data).unwrap();
        assert_eq!(cart.prg_rom.len(), 0x8000);
        assert_eq!(cart.chr_rom.len(), 0x2000);
        assert_eq!(cart.prg_ram.len(), 0x2000);
        assert!(!cart.chr_is_ram);
    }

    #[test]
    fn decodes_nes2_exponent_sizes() {
        assert_eq!(decode_rom_size(0x34, 0x0F, 16 * 1024), Some(0x2000));
        assert_eq!(decode_rom_size(0x38, 0x0F, 16 * 1024), Some(0x4000));
        let mut data = nes2_rom(2, 1);
        data[4] = 0x38;
        data[9] = 0x0F;
        assert_eq!(Cartridge::from_bytes(&data).unwrap().prg_rom.len(), 0x4000);
    }

    #[test]
    fn extracts_extended_mapper_and_submapper() {
        let mut data = nes2_rom(1, 0);
        data[8] = 0x10;
        assert_eq!(
            Cartridge::from_bytes(&data),
            Err(CartridgeError::UnsupportedSubmapper(1))
        );
        data[8] = 0x01;
        assert_eq!(
            Cartridge::from_bytes(&data),
            Err(CartridgeError::UnsupportedMapper(0x100))
        );
    }

    #[test]
    fn rejects_invalid_and_unsupported_roms() {
        assert_eq!(
            Cartridge::from_bytes(&[]),
            Err(CartridgeError::InvalidHeader)
        );
        assert_eq!(
            Cartridge::from_bytes(&ines_rom(0, 0)),
            Err(CartridgeError::InvalidPrgSize)
        );
        let mut mapper = ines_rom(1, 0);
        mapper[6] = 0x10;
        assert_eq!(
            Cartridge::from_bytes(&mapper),
            Err(CartridgeError::UnsupportedMapper(1))
        );
        let mut four_screen = nes2_rom(1, 0);
        four_screen[6] = 0x08;
        assert_eq!(
            Cartridge::from_bytes(&four_screen),
            Err(CartridgeError::UnsupportedMirroring)
        );
    }

    #[test]
    fn rejects_truncated_rom_and_supports_trainer() {
        let mut truncated = ines_rom(1, 1);
        truncated.pop();
        assert_eq!(
            Cartridge::from_bytes(&truncated),
            Err(CartridgeError::TruncatedRom)
        );
        let mut trained = ines_rom(1, 0);
        trained[6] = 4;
        trained.splice(16..16, vec![0; 512]);
        trained[16] = 0xA5;
        let cart = Cartridge::from_bytes(&trained).unwrap();
        assert_eq!(cart.prg_rom.len(), 0x4000);
        assert_eq!(cart.prg_ram[0x1000], 0xA5);
    }

    #[test]
    fn file_loader_returns_io_errors_without_panicking() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let path =
            std::env::temp_dir().join(format!("hitEmu-missing-{}-{nonce}.nes", std::process::id()));
        assert!(matches!(
            Cartridge::parse_rom(&path),
            Err(CartridgeError::Io(_))
        ));
    }

    #[test]
    fn loads_local_mario_and_donkey_kong_when_available() {
        for path in [
            "Super Mario Bros. (World).nes",
            "Donkey Kong (World) (Rev 1).nes",
        ] {
            if Path::new(path).exists() {
                let cart = Cartridge::parse_rom(path).unwrap();
                assert_eq!(cart.mapper, 0);
                assert!((0x4000..=0x8000).contains(&cart.prg_rom.len()));
                assert_eq!(cart.chr_rom.len(), 0x2000);
            }
        }
    }
}
