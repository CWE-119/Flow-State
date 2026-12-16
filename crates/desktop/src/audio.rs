//! Optional, user-started input visualization. Samples stay in a bounded in-memory buffer.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::{Arc, Mutex};
#[derive(Default)]
pub struct Audio {
    stream: Option<cpal::Stream>,
    pub devices: Vec<String>,
    pub selected: usize,
    pub error: String,
    samples: Arc<Mutex<Vec<f32>>>,
    pub fire: bool,
    fft: Option<Arc<dyn rustfft::Fft<f32>>>,
}
impl Audio {
    pub fn running(&self) -> bool {
        self.stream.is_some()
    }
    pub fn refresh(&mut self) {
        match cpal::default_host().input_devices() {
            Ok(devices) => self.devices = devices.filter_map(|d| d.name().ok()).collect(),
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn stop(&mut self) {
        self.stream = None;
        if let Ok(mut samples) = self.samples.lock() {
            samples.clear();
        }
    }
    pub fn start(&mut self) -> anyhow::Result<()> {
        let host = cpal::default_host();
        let device = if self.devices.is_empty() {
            host.default_input_device()
        } else {
            host.input_devices()?.find(|d| {
                d.name().ok().as_deref() == self.devices.get(self.selected).map(String::as_str)
            })
        }
        .ok_or_else(|| {
            anyhow::anyhow!(
                "No input device available; choose a microphone or monitor input in Settings"
            )
        })?;
        let config = device.default_input_config()?;
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config.into(), self.samples.clone())?,
            cpal::SampleFormat::I16 => build::<i16>(&device, &config.into(), self.samples.clone())?,
            cpal::SampleFormat::U16 => build::<u16>(&device, &config.into(), self.samples.clone())?,
            _ => anyhow::bail!("Unsupported audio input sample format"),
        };
        stream.play()?;
        self.stream = Some(stream);
        self.error.clear();
        Ok(())
    }
    pub fn spectrum(&mut self) -> Vec<f32> {
        let samples = self.samples.lock().map(|s| s.clone()).unwrap_or_default();
        if samples.len() < 1024 {
            return vec![0.; 32];
        }
        let mut data: Vec<_> = samples[samples.len() - 1024..]
            .iter()
            .enumerate()
            .map(|(i, s)| {
                Complex::new(
                    *s * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 1023.).cos()),
                    0.,
                )
            })
            .collect();
        self.fft
            .get_or_insert_with(|| FftPlanner::<f32>::new().plan_fft_forward(1024))
            .process(&mut data);
        (0..32)
            .map(|i| {
                let bin = 1 + i * 8;
                let level = data[bin..bin + 8]
                    .iter()
                    .map(|c| c.norm() / 512.)
                    .sum::<f32>();
                (level * 15.).clamp(0., 1.)
            })
            .collect()
    }
}
fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    let channels = config.channels as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Ok(mut buffer) = samples.try_lock() {
                for frame in data.chunks(channels) {
                    buffer.push(frame[0].to_sample::<f32>());
                }
                if buffer.len() > 2048 {
                    let excess = buffer.len() - 2048;
                    buffer.drain(..excess);
                }
            }
        },
        |_| {},
        None,
    )
}
