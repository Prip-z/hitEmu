# hitEmu

hitEmu is a small NES emulator written in Rust. It runs iNES ROMs with a Macroquad window and uses CPAL for audio output.

## Features

- Open a ROM from the application or pass its path on the command line.
- Pause, resume, and reset a game without restarting the application.
- Scale the game view, switch to fullscreen, and adjust or mute audio.
- Rebind player one's controls from the window.
- Emulate the 6502 CPU, the PPU, two controller ports, and the NES APU.
- Load NROM cartridges (mapper 0), including 16 KB and 32 KB PRG ROM, CHR ROM, and CHR RAM.

## Screenshots

<img width="1113" height="843" alt="{E94F6A86-2A71-4941-B83F-8E96F25FCC29}" src="https://github.com/user-attachments/assets/e60449e1-a6d4-43c9-b6b5-f167d24c5761" />
<img width="1113" height="837" alt="{AC178DD9-1EAD-4921-A628-62D29A96EAFB}" src="https://github.com/user-attachments/assets/6d5a94f6-00ee-48c2-8748-1c49b6f7d568" />


## Requirements

- Rust stable with Rust 2024 edition support (Rust 1.85 or newer).
- An audio output device for sound.
- A graphical desktop session for the window and ROM file dialog.

## Build and run

```sh
cargo build --release
cargo run --release
```

Open a game with **Open**, or provide a ROM path:

```sh
cargo run --release -- path/to/game.nes
```

The emulator does not include game ROMs. Use ROM files you are legally permitted to use.

## Controls

| NES button | Default key |
| --- | --- |
| A | Z |
| B | X |
| Select | Space |
| Start | Enter |
| Up / Down / Left / Right | Arrow keys |

Use **Keys** to cycle through the buttons and press a replacement key. The current key is shown in the toolbar.

The toolbar also provides **Open**, **Pause/Resume**, **Reset**, sound mute and volume, image scale, and fullscreen controls. `F11` is not currently bound.

## Supported hardware

| Component | Current support |
| --- | --- |
| CPU | 6502 instruction core with common official instructions, stack operations, NMI, IRQ, and instruction cycle accounting |
| PPU | Background and sprite rendering, nametable and palette mirroring, vblank/NMI, and OAM DMA |
| APU | Pulse 1/2, triangle, noise, DMC, frame counter, envelopes, length counters, sweep, and mixed PCM output |
| Controllers | Two serial controller ports; configurable player-one keys |
| Mapper | NROM (mapper 0), horizontal and vertical mirroring |
| ROM format | iNES 1.0; NES 2.0 and four-screen mirroring are rejected |

## Project layout

- `src/cpu.rs` contains CPU instructions, status flags, and the CPU bus contract.
- `src/console.rs` maps CPU addresses to RAM, PPU/APU registers, controllers, and cartridge memory.
- `src/ppu.rs` implements graphics memory, register behavior, rendering, and timing.
- `src/apu.rs` advances audio channels alongside CPU cycles and produces mono samples.
- `src/audio.rs` sends the bounded sample queue to the host audio device.
- `src/cartridge.rs` validates iNES headers and loads mapper 0 ROM data.
- `src/joypad.rs` implements serial controller reads and key mappings.
- `src/main.rs` provides the window, game controls, and main emulation loop.

## Tests

Run the automated tests with:

```sh
cargo test
```

The tests cover CPU operations and timing, cartridge validation, PPU memory behavior, APU registers and sample generation, controller serialization, and console memory mapping.

## Limitations

- Mapper support is currently limited to mapper 0. Battery-backed save files are not implemented.
- NES 2.0 headers, four-screen mirroring, mapper IRQs, and expansion audio are unsupported.
- CPU instruction coverage and PPU timing are incomplete; unsupported CPU opcodes are treated as short no-ops.
- DMC fetching and rendering timing are approximations and may differ from hardware on timing-sensitive software.
- Key mappings and display/audio preferences are not saved between launches.
- Compatibility with the full commercial NES library has not been established.

No license is included in this repository. Add one only after choosing the terms under which you want to publish the project.
