use serde::{Deserialize, Serialize};

const BUTTON_MASK: [u8; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

#[derive(Debug, PartialEq, Copy, Clone, Serialize, Deserialize)]
pub enum JoypadKey {
    Z,
    X,
    Space,
    Enter,
    Up,
    Down,
    Left,
    Right,
    A,
    S,
    D,
    F,
    Q,
    W,
}

pub struct Joypad {
    state_of_buttons: u8,
    strobe: bool,
    index_of_buttons: u8,
    keys: [JoypadKey; 8],
}

impl Joypad {
    pub fn new() -> Self {
        Self {
            state_of_buttons: 0,
            strobe: false,
            index_of_buttons: 0,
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
        }
    }

    pub fn set_key(&mut self, button: usize, key: JoypadKey) {
        if let Some(current_key) = self.keys.get_mut(button) {
            *current_key = key;
        }
    }

    pub fn key(&self, button: usize) -> Option<JoypadKey> {
        self.keys.get(button).copied()
    }

    pub fn set_button_state(&mut self, state: u8) {
        self.state_of_buttons = state;
        self.index_of_buttons = 0;
    }

    pub fn reset(&mut self) {
        self.state_of_buttons = 0;
        self.strobe = false;
        self.index_of_buttons = 0;
    }

    pub fn step(&mut self, value: u8) {
        self.strobe = value & 0x01 != 0;
        if self.strobe {
            self.index_of_buttons = 0;
        }
    }

    pub fn read_state(&mut self) -> u8 {
        if self.strobe {
            return self.state_of_buttons & BUTTON_MASK[0];
        }
        if self.index_of_buttons >= 8 {
            return 1;
        }

        let button_is_pressed =
            self.state_of_buttons & BUTTON_MASK[self.index_of_buttons as usize] != 0;
        self.index_of_buttons += 1;
        u8::from(button_is_pressed)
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
        joypad.set_key(0, JoypadKey::A);
        assert_eq!(joypad.key(0), Some(JoypadKey::A));
        joypad.set_button_state(0b0000_0010);
        joypad.step(0);
        assert_eq!(joypad.read_state(), 0);
        assert_eq!(joypad.read_state(), 1);
    }

    #[test]
    fn strobe_keeps_the_first_button_live_until_released() {
        let mut joypad = Joypad::new();
        joypad.step(1);
        joypad.set_button_state(1);
        assert_eq!(joypad.read_state(), 1);
        joypad.set_button_state(0);
        assert_eq!(joypad.read_state(), 0);
        joypad.step(0);
        assert_eq!(joypad.read_state(), 0);
    }
}
