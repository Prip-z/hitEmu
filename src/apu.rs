use std::collections::VecDeque;

const LENGTH_TABLE: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];
const NOISE_PERIOD: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];
const DMC_PERIOD: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 85, 72, 54,
];
const DUTY_SEQUENCES: [u8; 4] = [0b0000_0001, 0b0000_0011, 0b0000_1111, 0b1111_1100];
const TRIANGLE_SEQUENCE: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

#[derive(Default)]
struct Envelope {
    period: u8,
    divider: u8,
    decay: u8,
    constant: bool,
    looped: bool,
    start: bool,
}

impl Envelope {
    fn write(&mut self, value: u8) {
        self.period = value & 0x0F;
        self.constant = value & 0x10 != 0;
        self.looped = value & 0x20 != 0;
    }

    fn restart(&mut self) {
        self.start = true;
    }

    fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.period;
        } else if self.divider == 0 {
            self.divider = self.period;
            if self.decay == 0 {
                if self.looped {
                    self.decay = 15;
                }
            } else {
                self.decay -= 1;
            }
        } else {
            self.divider -= 1;
        }
    }

    fn volume(&self) -> u8 {
        if self.constant {
            self.period
        } else {
            self.decay
        }
    }
}

#[derive(Default)]
struct Sweep {
    enabled: bool,
    period: u8,
    negate: bool,
    shift: u8,
    divider: u8,
    reload: bool,
}

struct PulseChannel {
    enabled: bool,
    duty: u8,
    sequence: u8,
    timer_period: u16,
    timer: u16,
    length: u8,
    envelope: Envelope,
    sweep: Sweep,
    first: bool,
}

impl PulseChannel {
    fn new(first: bool) -> Self {
        Self {
            enabled: false,
            duty: 0,
            sequence: 0,
            timer_period: 0,
            timer: 0,
            length: 0,
            envelope: Envelope::default(),
            sweep: Sweep::default(),
            first,
        }
    }

    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.timer_period;
            self.sequence = (self.sequence + 1) & 7;
        } else {
            self.timer -= 1;
        }
    }

    fn sweep_target(&self) -> i32 {
        let change = (self.timer_period >> self.sweep.shift) as i32;
        if self.sweep.negate {
            self.timer_period as i32 - change - i32::from(self.first)
        } else {
            self.timer_period as i32 + change
        }
    }

    fn clock_sweep(&mut self) {
        if self.sweep.divider == 0 && self.sweep.enabled && self.sweep.shift != 0 {
            let target = self.sweep_target();
            if self.timer_period >= 8 && target <= 0x7FF {
                self.timer_period = target as u16;
            }
        }
        if self.sweep.divider == 0 || self.sweep.reload {
            self.sweep.divider = self.sweep.period;
            self.sweep.reload = false;
        } else {
            self.sweep.divider -= 1;
        }
    }

    fn output(&self) -> u8 {
        let target = self.sweep_target();
        if !self.enabled
            || self.length == 0
            || self.timer_period < 8
            || target > 0x7FF
            || ((DUTY_SEQUENCES[self.duty as usize] >> self.sequence) & 1) == 0
        {
            0
        } else {
            self.envelope.volume()
        }
    }
}

struct TriangleChannel {
    enabled: bool,
    control: bool,
    linear_reload_value: u8,
    linear_counter: u8,
    reload: bool,
    timer_period: u16,
    timer: u16,
    sequence: u8,
    length: u8,
}

impl TriangleChannel {
    fn new() -> Self {
        Self {
            enabled: false,
            control: false,
            linear_reload_value: 0,
            linear_counter: 0,
            reload: false,
            timer_period: 0,
            timer: 0,
            sequence: 0,
            length: 0,
        }
    }

    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.timer_period;
            if self.enabled && self.length != 0 && self.linear_counter != 0 && self.timer_period > 1
            {
                self.sequence = (self.sequence + 1) & 31;
            }
        } else {
            self.timer -= 1;
        }
    }

    fn output(&self) -> u8 {
        if self.enabled && self.length != 0 && self.linear_counter != 0 && self.timer_period > 1 {
            TRIANGLE_SEQUENCE[self.sequence as usize]
        } else {
            0
        }
    }
}

struct NoiseChannel {
    enabled: bool,
    mode: bool,
    period: u16,
    timer: u16,
    shift: u16,
    length: u8,
    envelope: Envelope,
}

impl NoiseChannel {
    fn new() -> Self {
        Self {
            enabled: false,
            mode: false,
            period: NOISE_PERIOD[0],
            timer: 0,
            shift: 1,
            length: 0,
            envelope: Envelope::default(),
        }
    }

    fn clock_timer(&mut self) {
        if self.timer == 0 {
            self.timer = self.period.saturating_sub(1);
            let tap = if self.mode { 6 } else { 1 };
            let feedback = (self.shift & 1) ^ ((self.shift >> tap) & 1);
            self.shift = (self.shift >> 1) | (feedback << 14);
        } else {
            self.timer -= 1;
        }
    }

    fn output(&self) -> u8 {
        if self.enabled && self.length != 0 && self.shift & 1 == 0 {
            self.envelope.volume()
        } else {
            0
        }
    }
}

struct Dmc {
    enabled: bool,
    irq_enabled: bool,
    looped: bool,
    irq: bool,
    rate: u16,
    timer: u16,
    output: u8,
    sample_address: u16,
    sample_length: u16,
    current_address: u16,
    bytes_remaining: u16,
    sample_buffer: Option<u8>,
    shift: u8,
    bits_remaining: u8,
    silence: bool,
}

impl Dmc {
    fn new() -> Self {
        Self {
            enabled: false,
            irq_enabled: false,
            looped: false,
            irq: false,
            rate: DMC_PERIOD[0],
            timer: DMC_PERIOD[0],
            output: 0,
            sample_address: 0xC000,
            sample_length: 1,
            current_address: 0xC000,
            bytes_remaining: 0,
            sample_buffer: None,
            shift: 0,
            bits_remaining: 8,
            silence: true,
        }
    }
}

pub struct Apu {
    pulse1: PulseChannel,
    pulse2: PulseChannel,
    triangle: TriangleChannel,
    noise: NoiseChannel,
    dmc: Dmc,
    frame_counter_mode: bool,
    frame_irq_inhibit: bool,
    frame_irq: bool,
    frame_counter: u32,
    cpu_cycles: u64,
    sample_rate: u32,
    sample_phase: u64,
    previous_input: f32,
    previous_output: f32,
    pub sample_buffer: VecDeque<f32>,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            pulse1: PulseChannel::new(true),
            pulse2: PulseChannel::new(false),
            triangle: TriangleChannel::new(),
            noise: NoiseChannel::new(),
            dmc: Dmc::new(),
            frame_counter_mode: false,
            frame_irq_inhibit: false,
            frame_irq: false,
            frame_counter: 0,
            cpu_cycles: 0,
            sample_rate: 44_100,
            sample_phase: 0,
            previous_input: 0.0,
            previous_output: 0.0,
            sample_buffer: VecDeque::with_capacity(4096),
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.max(8_000);
    }

    pub fn write_register(&mut self, address: u16, value: u8) {
        match address {
            0x4000 => {
                self.pulse1.duty = value >> 6;
                self.pulse1.envelope.write(value);
            }
            0x4001 => Self::write_sweep(&mut self.pulse1.sweep, value),
            0x4002 => self.pulse1.timer_period = (self.pulse1.timer_period & 0x700) | value as u16,
            0x4003 => {
                self.pulse1.timer_period =
                    (self.pulse1.timer_period & 0xFF) | (((value & 7) as u16) << 8);
                self.pulse1.length = if self.pulse1.enabled {
                    LENGTH_TABLE[(value >> 3) as usize]
                } else {
                    0
                };
                self.pulse1.sequence = 0;
                self.pulse1.envelope.restart();
            }
            0x4004 => {
                self.pulse2.duty = value >> 6;
                self.pulse2.envelope.write(value);
            }
            0x4005 => Self::write_sweep(&mut self.pulse2.sweep, value),
            0x4006 => self.pulse2.timer_period = (self.pulse2.timer_period & 0x700) | value as u16,
            0x4007 => {
                self.pulse2.timer_period =
                    (self.pulse2.timer_period & 0xFF) | (((value & 7) as u16) << 8);
                self.pulse2.length = if self.pulse2.enabled {
                    LENGTH_TABLE[(value >> 3) as usize]
                } else {
                    0
                };
                self.pulse2.sequence = 0;
                self.pulse2.envelope.restart();
            }
            0x4008 => {
                self.triangle.control = value & 0x80 != 0;
                self.triangle.linear_reload_value = value & 0x7F;
            }
            0x400A => {
                self.triangle.timer_period = (self.triangle.timer_period & 0x700) | value as u16;
            }
            0x400B => {
                self.triangle.timer_period =
                    (self.triangle.timer_period & 0xFF) | (((value & 7) as u16) << 8);
                self.triangle.length = if self.triangle.enabled {
                    LENGTH_TABLE[(value >> 3) as usize]
                } else {
                    0
                };
                self.triangle.reload = true;
            }
            0x400C => self.noise.envelope.write(value),
            0x400E => {
                self.noise.mode = value & 0x80 != 0;
                self.noise.period = NOISE_PERIOD[(value & 0x0F) as usize];
            }
            0x400F => {
                self.noise.length = if self.noise.enabled {
                    LENGTH_TABLE[(value >> 3) as usize]
                } else {
                    0
                };
                self.noise.envelope.restart();
            }
            0x4010 => {
                self.dmc.irq_enabled = value & 0x80 != 0;
                self.dmc.looped = value & 0x40 != 0;
                self.dmc.rate = DMC_PERIOD[(value & 0x0F) as usize];
                if !self.dmc.irq_enabled {
                    self.dmc.irq = false;
                }
            }
            0x4011 => self.dmc.output = value & 0x7F,
            0x4012 => self.dmc.sample_address = 0xC000 | ((value as u16) << 6),
            0x4013 => self.dmc.sample_length = ((value as u16) << 4) | 1,
            0x4015 => self.write_status(value),
            0x4017 => {
                self.frame_counter_mode = value & 0x80 != 0;
                self.frame_irq_inhibit = value & 0x40 != 0;
                if self.frame_irq_inhibit {
                    self.frame_irq = false;
                }
                self.frame_counter = 0;
                if self.frame_counter_mode {
                    self.clock_quarter_frame();
                    self.clock_half_frame();
                }
            }
            _ => {}
        }
    }

    fn write_sweep(sweep: &mut Sweep, value: u8) {
        sweep.enabled = value & 0x80 != 0;
        sweep.period = (value >> 4) & 7;
        sweep.negate = value & 8 != 0;
        sweep.shift = value & 7;
        sweep.reload = true;
    }

    fn write_status(&mut self, value: u8) {
        self.pulse1.enabled = value & 1 != 0;
        self.pulse2.enabled = value & 2 != 0;
        self.triangle.enabled = value & 4 != 0;
        self.noise.enabled = value & 8 != 0;
        self.dmc.enabled = value & 0x10 != 0;
        if !self.pulse1.enabled {
            self.pulse1.length = 0;
        }
        if !self.pulse2.enabled {
            self.pulse2.length = 0;
        }
        if !self.triangle.enabled {
            self.triangle.length = 0;
        }
        if !self.noise.enabled {
            self.noise.length = 0;
        }
        if !self.dmc.enabled {
            self.dmc.bytes_remaining = 0;
        } else if self.dmc.bytes_remaining == 0 {
            self.restart_dmc();
        }
        self.dmc.irq = false;
    }

    fn restart_dmc(&mut self) {
        self.dmc.current_address = self.dmc.sample_address;
        self.dmc.bytes_remaining = self.dmc.sample_length;
    }

    pub fn read_register(&mut self, address: u16) -> u8 {
        if address != 0x4015 {
            return 0;
        }
        let value = u8::from(self.pulse1.length != 0)
            | (u8::from(self.pulse2.length != 0) << 1)
            | (u8::from(self.triangle.length != 0) << 2)
            | (u8::from(self.noise.length != 0) << 3)
            | (u8::from(self.dmc.bytes_remaining != 0) << 4)
            | (u8::from(self.frame_irq) << 6)
            | (u8::from(self.dmc.irq) << 7);
        self.frame_irq = false;
        value
    }

    pub fn irq_pending(&self) -> bool {
        self.frame_irq || self.dmc.irq
    }

    pub fn step(&mut self) -> Option<u16> {
        self.cpu_cycles = self.cpu_cycles.wrapping_add(1);
        self.frame_counter += 1;

        if self.cpu_cycles & 1 == 0 {
            self.pulse1.clock_timer();
            self.pulse2.clock_timer();
        }
        self.triangle.clock_timer();
        self.noise.clock_timer();
        self.clock_dmc();

        if !self.frame_counter_mode {
            match self.frame_counter {
                7_457 | 22_371 => self.clock_quarter_frame(),
                14_913 => {
                    self.clock_quarter_frame();
                    self.clock_half_frame();
                }
                29_829 => {
                    self.clock_quarter_frame();
                    self.clock_half_frame();
                    if !self.frame_irq_inhibit {
                        self.frame_irq = true;
                    }
                    self.frame_counter = 0;
                }
                _ => {}
            }
        } else {
            match self.frame_counter {
                7_457 | 22_371 => self.clock_quarter_frame(),
                14_913 | 37_281 => {
                    self.clock_quarter_frame();
                    self.clock_half_frame();
                    if self.frame_counter == 37_281 {
                        self.frame_counter = 0;
                    }
                }
                _ => {}
            }
        }

        self.sample_phase += self.sample_rate as u64;
        while self.sample_phase >= 1_789_773 {
            self.sample_phase -= 1_789_773;
            if self.sample_buffer.len() == 4096 {
                self.sample_buffer.pop_front();
            }
            let sample = self.output();
            self.sample_buffer.push_back(sample);
        }

        if self.dmc.enabled && self.dmc.bytes_remaining != 0 && self.dmc.sample_buffer.is_none() {
            Some(self.dmc.current_address)
        } else {
            None
        }
    }

    pub fn supply_dmc_byte(&mut self, value: u8) {
        if self.dmc.bytes_remaining == 0 || self.dmc.sample_buffer.is_some() {
            return;
        }
        self.dmc.sample_buffer = Some(value);
        self.dmc.current_address = if self.dmc.current_address == 0xFFFF {
            0x8000
        } else {
            self.dmc.current_address + 1
        };
        self.dmc.bytes_remaining -= 1;
        if self.dmc.bytes_remaining == 0 {
            if self.dmc.looped {
                self.restart_dmc();
            } else if self.dmc.irq_enabled {
                self.dmc.irq = true;
            }
        }
    }

    pub fn take_samples(&mut self, samples: &mut Vec<f32>) {
        samples.clear();
        samples.extend(self.sample_buffer.drain(..));
    }

    fn clock_dmc(&mut self) {
        if self.dmc.timer == 0 {
            self.dmc.timer = self.dmc.rate.saturating_sub(1);
            if !self.dmc.silence {
                if self.dmc.shift & 1 != 0 {
                    if self.dmc.output <= 125 {
                        self.dmc.output += 2;
                    }
                } else if self.dmc.output >= 2 {
                    self.dmc.output -= 2;
                }
            }
            self.dmc.shift >>= 1;
            self.dmc.bits_remaining -= 1;
            if self.dmc.bits_remaining == 0 {
                self.dmc.bits_remaining = 8;
                if let Some(value) = self.dmc.sample_buffer.take() {
                    self.dmc.shift = value;
                    self.dmc.silence = false;
                } else {
                    self.dmc.silence = true;
                }
            }
        } else {
            self.dmc.timer -= 1;
        }
    }

    fn clock_quarter_frame(&mut self) {
        self.pulse1.envelope.clock();
        self.pulse2.envelope.clock();
        self.noise.envelope.clock();
        if self.triangle.reload {
            self.triangle.linear_counter = self.triangle.linear_reload_value;
        } else if self.triangle.linear_counter != 0 {
            self.triangle.linear_counter -= 1;
        }
        if !self.triangle.control {
            self.triangle.reload = false;
        }
    }

    fn clock_half_frame(&mut self) {
        if !self.pulse1.envelope.looped && self.pulse1.length != 0 {
            self.pulse1.length -= 1;
        }
        if !self.pulse2.envelope.looped && self.pulse2.length != 0 {
            self.pulse2.length -= 1;
        }
        if !self.triangle.control && self.triangle.length != 0 {
            self.triangle.length -= 1;
        }
        if !self.noise.envelope.looped && self.noise.length != 0 {
            self.noise.length -= 1;
        }
        self.pulse1.clock_sweep();
        self.pulse2.clock_sweep();
    }

    fn output(&mut self) -> f32 {
        let pulse = self.pulse1.output() as f32 + self.pulse2.output() as f32;
        let pulse_out = if pulse == 0.0 {
            0.0
        } else {
            95.88 / (8128.0 / pulse + 100.0)
        };
        let tnd = self.triangle.output() as f32 / 8227.0
            + self.noise.output() as f32 / 12241.0
            + self.dmc.output as f32 / 22638.0;
        let tnd_out = if tnd == 0.0 {
            0.0
        } else {
            159.79 / (1.0 / tnd + 100.0)
        };
        let input = (pulse_out + tnd_out) * 2.0;
        let output = input - self.previous_input + 0.996 * self.previous_output;
        self.previous_input = input;
        self.previous_output = output;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pulse_registers_enable_length_and_generate_samples() {
        let mut apu = Apu::new();
        apu.write_register(0x4015, 1);
        apu.write_register(0x4000, 0xBF);
        apu.write_register(0x4002, 0x40);
        apu.write_register(0x4003, 0xF8);
        assert_eq!(apu.read_register(0x4015) & 1, 1);

        for _ in 0..20_000 {
            apu.step();
        }
        assert!(!apu.sample_buffer.is_empty());
        assert!(apu.sample_buffer.iter().any(|sample| *sample > -0.5));
    }

    #[test]
    fn status_read_clears_frame_irq_and_disabled_channels() {
        let mut apu = Apu::new();
        apu.write_register(0x4015, 1);
        apu.write_register(0x4003, 0xF8);
        apu.write_register(0x4015, 0);
        assert_eq!(apu.read_register(0x4015) & 1, 0);

        for _ in 0..29_829 {
            apu.step();
        }
        assert_eq!(apu.read_register(0x4015) & 0x40, 0x40);
        assert_eq!(apu.read_register(0x4015) & 0x40, 0);
    }

    #[test]
    fn dmc_fetches_and_reports_sample_completion() {
        let mut apu = Apu::new();
        apu.write_register(0x4010, 0x80);
        apu.write_register(0x4012, 0);
        apu.write_register(0x4013, 0);
        apu.write_register(0x4015, 0x10);
        assert_eq!(apu.step(), Some(0xC000));
        apu.supply_dmc_byte(0xAA);
        assert_eq!(apu.read_register(0x4015) & 0x10, 0);
        for _ in 0..500 {
            apu.step();
        }
        assert!(apu.irq_pending());
    }

    #[test]
    fn triangle_noise_and_sweep_advance_with_the_frame_counter() {
        let mut apu = Apu::new();
        apu.write_register(0x4015, 0x0D);
        apu.write_register(0x4000, 0xBF);
        apu.write_register(0x4001, 0x81);
        apu.write_register(0x4002, 0x40);
        apu.write_register(0x4003, 0x08);
        apu.write_register(0x4008, 0xFF);
        apu.write_register(0x400A, 0x04);
        apu.write_register(0x400B, 0x08);
        apu.write_register(0x400C, 0x1F);
        apu.write_register(0x400E, 0x00);
        apu.write_register(0x400F, 0x08);

        for _ in 0..30_000 {
            apu.step();
        }

        assert_ne!(apu.triangle.sequence, 0);
        assert_ne!(apu.noise.shift, 1);
        assert_eq!(apu.pulse1.timer_period, 144);
        assert!(apu.sample_buffer.iter().any(|sample| *sample > 0.0));
    }
}
