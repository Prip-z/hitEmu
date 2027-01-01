use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

pub struct AudioOutput {
    samples: Arc<Mutex<VecDeque<f32>>>,
    volume: Arc<AtomicU32>,
    stream_error: Arc<Mutex<Option<String>>>,
    _stream: Stream,
    sample_rate: u32,
}

impl AudioOutput {
    pub fn new(device_name: Option<&str>, volume: f32) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = if let Some(name) = device_name {
            host.output_devices()
                .map_err(|error| format!("Could not enumerate audio devices: {error}"))?
                .find(|device| device.name().is_ok_and(|device_name| device_name == name))
                .ok_or_else(|| format!("Audio device \"{name}\" is no longer available"))?
        } else if let Some(device) = host.default_output_device() {
            device
        } else {
            host.output_devices()
                .map_err(|error| format!("Could not enumerate audio devices: {error}"))?
                .next()
                .ok_or_else(|| "No audio output device is available".to_string())?
        };
        let supported = device
            .default_output_config()
            .map_err(|error| format!("Could not configure audio output: {error}"))?;
        let sample_format = supported.sample_format();
        let config: StreamConfig = supported.into();
        if config.channels == 0 {
            return Err("The selected audio device reports no output channels".to_string());
        }

        let samples = Arc::new(Mutex::new(VecDeque::with_capacity(8192)));
        let volume = Arc::new(AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()));
        let stream_error = Arc::new(Mutex::new(None));
        let stream = match sample_format {
            SampleFormat::F32 => {
                Self::build_stream::<f32>(&device, &config, &samples, &volume, &stream_error)
            }
            SampleFormat::I16 => {
                Self::build_stream::<i16>(&device, &config, &samples, &volume, &stream_error)
            }
            SampleFormat::U16 => {
                Self::build_stream::<u16>(&device, &config, &samples, &volume, &stream_error)
            }
            format => return Err(format!("Unsupported audio sample format: {format:?}")),
        }
        .map_err(|error| format!("Could not start audio output: {error}"))?;
        stream
            .play()
            .map_err(|error| format!("Could not start audio output: {error}"))?;
        Ok(Self {
            samples,
            volume,
            stream_error,
            _stream: stream,
            sample_rate: config.sample_rate.0,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn build_stream<T>(
        device: &cpal::Device,
        config: &StreamConfig,
        samples: &Arc<Mutex<VecDeque<f32>>>,
        volume: &Arc<AtomicU32>,
        stream_error: &Arc<Mutex<Option<String>>>,
    ) -> Result<Stream, cpal::BuildStreamError>
    where
        T: SizedSample + FromSample<f32>,
    {
        let samples = Arc::clone(samples);
        let volume = Arc::clone(volume);
        let stream_error = Arc::clone(stream_error);
        let channels = config.channels as usize;
        device.build_output_stream(
            config,
            move |output: &mut [T], _| {
                let volume = f32::from_bits(volume.load(Ordering::Relaxed));
                let Ok(mut queue) = samples.lock() else {
                    output.fill(T::from_sample(0.0));
                    return;
                };
                for frame in output.chunks_mut(channels) {
                    let value = queue.pop_front().unwrap_or(0.0) * volume;
                    let sample = T::from_sample(value.clamp(-1.0, 1.0));
                    frame.fill(sample);
                }
            },
            move |error| {
                if let Ok(mut stream_error) = stream_error.lock() {
                    *stream_error = Some(error.to_string());
                }
            },
            None,
        )
    }

    pub fn push_samples(&self, samples: &[f32]) {
        let Ok(mut queue) = self.samples.lock() else {
            return;
        };
        if queue.len() + samples.len() > 8192 {
            let excess = queue.len() + samples.len() - 8192;
            let remove = excess.min(queue.len());
            queue.drain(..remove);
        }
        queue.extend(samples.iter().copied());
    }

    pub fn set_volume(&self, volume: f32) {
        self.volume
            .store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn take_stream_error(&self) -> Option<String> {
        self.stream_error.lock().ok()?.take()
    }
}

pub fn output_devices() -> Result<Vec<String>, String> {
    cpal::default_host()
        .output_devices()
        .map_err(|error| format!("Could not enumerate audio devices: {error}"))?
        .map(|device| {
            device
                .name()
                .map_err(|error| format!("Could not read audio device name: {error}"))
        })
        .collect()
}
