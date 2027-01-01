mod app;
mod apu;
mod audio;
mod cartridge;
mod console;
mod cpu;
mod joypad;
mod ppu;

fn window_conf() -> macroquad::prelude::Conf {
    app::window_conf()
}

#[macroquad::main(window_conf)]
async fn main() {
    app::run().await;
}
