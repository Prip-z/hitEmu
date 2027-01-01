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
    Nes2Unsupported,
    InvalidPrgSize,
    InvalidChrSize,
    TruncatedRom,
    UnsupportedMapper(u8),
    UnsupportedMirroring,
}

impl std::fmt::Display for CartridgeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "Could not read ROM: {error}"),
            Self::InvalidHeader => write!(formatter, "The file is not a valid iNES ROM"),
            Self::Nes2Unsupported => write!(formatter, "NES 2.0 ROMs are not supported"),
            Self::InvalidPrgSize => write!(formatter, "The ROM has an invalid PRG ROM size"),
            Self::InvalidChrSize => write!(formatter, "The ROM has an invalid CHR ROM size"),
            Self::TruncatedRom => write!(formatter, "The ROM file is truncated"),
            Self::UnsupportedMapper(mapper) => {
                write!(formatter, "Mapper {mapper} is not supported")
            }
            Self::UnsupportedMirroring => {
                write!(formatter, "Four-screen mirroring is not supported")
            }
        }
    }
}

impl std::error::Error for CartridgeError {}

#[derive(Debug, PartialEq)]
pub struct Cartridge {
    pub prg_rom: Vec<u8>,
    pub prg_ram: Vec<u8>,
    pub chr_rom: Vec<u8>,
    pub mapper: u8,
    pub mirroring: MirroringType,
    pub chr_is_ram: bool,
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
        if rom_data[7] & 0x0C == 0x08 {
            return Err(CartridgeError::Nes2Unsupported);
        }
        if rom_data[7] & 0x0C != 0 {
            return Err(CartridgeError::InvalidHeader);
        }

        let prg_size = rom_data[4] as usize * 16 * 1024;
        let chr_size = rom_data[5] as usize * 8 * 1024;
        if prg_size != 16 * 1024 && prg_size != 32 * 1024 {
            return Err(CartridgeError::InvalidPrgSize);
        }
        if chr_size != 0 && chr_size != 8 * 1024 {
            return Err(CartridgeError::InvalidChrSize);
        }
        let trainer_size = if rom_data[6] & 0x04 != 0 { 512 } else { 0 };
        let chr_is_ram = chr_size == 0;
        let expected_size = 16 + trainer_size + prg_size + chr_size;
        if rom_data.len() < expected_size {
            return Err(CartridgeError::TruncatedRom);
        }

        let mapper = (rom_data[6] >> 4) | (rom_data[7] & 0xF0);
        if mapper != 0 {
            return Err(CartridgeError::UnsupportedMapper(mapper));
        }
        if rom_data[6] & 0x08 != 0 {
            return Err(CartridgeError::UnsupportedMirroring);
        }

        let prg_start = 16 + trainer_size;
        let chr_start = prg_start + prg_size;
        let mut prg_ram = vec![0; 8 * 1024];
        if trainer_size != 0 {
            prg_ram[0x1000..0x1200].copy_from_slice(&rom_data[16..16 + trainer_size]);
        }
        Ok(Cartridge {
            prg_rom: rom_data[prg_start..chr_start].to_vec(),
            prg_ram,
            chr_rom: if chr_is_ram {
                vec![0; 8 * 1024]
            } else {
                rom_data[chr_start..chr_start + chr_size].to_vec()
            },
            mapper,
            mirroring: if rom_data[6] & 1 == 0 {
                MirroringType::Horizontal
            } else {
                MirroringType::Vertical
            },
            chr_is_ram,
        })
    }

    pub fn read_prg(&self, address: u16) -> u8 {
        let Some(index) = address.checked_sub(0x8000) else {
            return 0;
        };
        let index = index as usize % self.prg_rom.len();
        self.prg_rom[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rom(prg_banks: u8, chr_banks: u8) -> Vec<u8> {
        let mut data = vec![0; 16 + prg_banks as usize * 0x4000 + chr_banks as usize * 0x2000];
        data[..4].copy_from_slice(b"NES\x1a");
        data[4] = prg_banks;
        data[5] = chr_banks;
        data
    }

    #[test]
    fn parses_nrom_and_chr_ram() {
        let cart = Cartridge::from_bytes(&rom(1, 0)).unwrap();
        assert_eq!(cart.prg_rom.len(), 0x4000);
        assert_eq!(cart.chr_rom.len(), 0x2000);
        assert!(cart.chr_is_ram);
        assert_eq!(cart.read_prg(0x8000), cart.read_prg(0xC000));
        assert_eq!(cart.read_prg(0), 0);
    }

    #[test]
    fn rejects_invalid_and_unsupported_roms() {
        assert_eq!(
            Cartridge::from_bytes(&[]),
            Err(CartridgeError::InvalidHeader)
        );
        assert_eq!(
            Cartridge::from_bytes(&rom(0, 0)),
            Err(CartridgeError::InvalidPrgSize)
        );
        let mut nes2 = rom(1, 0);
        nes2[7] = 0x08;
        assert_eq!(
            Cartridge::from_bytes(&nes2),
            Err(CartridgeError::Nes2Unsupported)
        );
        let mut mapper = rom(1, 0);
        mapper[6] = 0x10;
        assert_eq!(
            Cartridge::from_bytes(&mapper),
            Err(CartridgeError::UnsupportedMapper(1))
        );
    }

    #[test]
    fn rejects_truncated_rom_and_supports_trainer() {
        let mut truncated = rom(1, 1);
        truncated.pop();
        assert_eq!(
            Cartridge::from_bytes(&truncated),
            Err(CartridgeError::TruncatedRom)
        );
        let mut trained = rom(1, 0);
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
}
