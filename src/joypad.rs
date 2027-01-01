use macroquad::input::{
    KeyCode::{self},
    is_key_down,
};

const BUTTON_MASK: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

pub struct Joypad {
    state_of_buttons: u8,
    strobe: bool,
    index_of_buttons: u8,
    keys: [KeyCode; 8],
}

impl Joypad {
    pub fn new() -> Self {
        Joypad {
            state_of_buttons: 0,
            strobe: false,
            index_of_buttons: 0,
            keys: [
                KeyCode::Z,
                KeyCode::X,
                KeyCode::Space,
                KeyCode::Enter,
                KeyCode::Up,
                KeyCode::Down,
                KeyCode::Left,
                KeyCode::Right,
            ],
        }
    }

    pub fn set_key(&mut self, button: usize, key: KeyCode) {
        if let Some(current_key) = self.keys.get_mut(button) {
            *current_key = key;
        }
    }

    pub fn key(&self, button: usize) -> Option<KeyCode> {
        self.keys.get(button).copied()
    }

    #[cfg(test)]
    pub fn set_button_state(&mut self, state: u8) {
        self.state_of_buttons = state;
        self.index_of_buttons = 0;
    }

    pub fn step(&mut self, value: u8) {
        self.strobe = (value & 0x01) != 0;
        if self.strobe {
            self.index_of_buttons = 0;

            let mut current_input = 0u8;
            for (index, key) in self.keys.iter().enumerate() {
                if is_key_down(*key) {
                    current_input |= BUTTON_MASK[index];
                }
            }

            self.state_of_buttons = current_input;
        }
    }

    pub fn read_state(&mut self) -> u8 {
        if self.index_of_buttons >= 8 {
            return 1;
        }

        let button_is_pressed =
            (self.state_of_buttons & BUTTON_MASK[self.index_of_buttons as usize]) != 0;
        let value = if button_is_pressed { 1 } else { 0 };

        if !self.strobe {
            self.index_of_buttons += 1;
        }
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_controller_buttons_in_serial_order() {
        let mut joypad = Joypad::new();
        joypad.set_button_state(0b1010_0101);
        for expected in [1, 0, 1, 0, 0, 1, 0, 1] {
            assert_eq!(joypad.read_state(), expected);
        }
        assert_eq!(joypad.read_state(), 1);
    }

    #[test]
    fn controller_state_and_key_mapping_can_be_updated() {
        let mut joypad = Joypad::new();
        joypad.set_key(0, KeyCode::A);
        assert_eq!(joypad.key(0), Some(KeyCode::A));
        joypad.set_button_state(0b0000_0010);
        joypad.step(0);
        assert_eq!(joypad.read_state(), 0);
        assert_eq!(joypad.read_state(), 1);
    }
}
