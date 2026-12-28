//! The default microphone, as 16 kHz mono pieces.

use crate::resample::Resampler;
use cpal::{
    FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

pub enum Heard {
    Audio(Vec<f32>),
    /// The microphone stopped working (for example, it was unplugged).
    Lost(String),
}

/// Listens until the returned stream is dropped.
pub fn listen(send: impl Fn(Heard) + Clone + Send + 'static) -> Result<Stream, String> {
    let device = cpal::default_host().default_input_device().ok_or("Микрофон не найден. Подключите его и попробуйте снова")?;
    let blocked = |e: cpal::Error| format!("Микрофон недоступен. Проверьте, разрешён ли к нему доступ в настройках системы ({e})");
    let config = device.default_input_config().map_err(blocked)?;
    let format = config.sample_format();
    let config: StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => open::<f32>(&device, config, send),
        SampleFormat::I16 => open::<i16>(&device, config, send),
        SampleFormat::I32 => open::<i32>(&device, config, send),
        SampleFormat::U16 => open::<u16>(&device, config, send),
        SampleFormat::U8 => open::<u8>(&device, config, send),
        other => return Err(format!("Формат микрофона не поддерживается ({other})")),
    }
    .map_err(blocked)?;
    stream.play().map_err(blocked)?;
    Ok(stream)
}

fn open<T: SizedSample>(device: &cpal::Device, config: StreamConfig, send: impl Fn(Heard) + Clone + Send + 'static) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let mut resampler = Resampler::new(config.sample_rate, config.channels);
    let lost = send.clone();
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let audio: Vec<f32> = data.iter().map(|s| f32::from_sample(*s)).collect();
            send(Heard::Audio(resampler.push(&audio)));
        },
        move |e| {
            // a short gap in the audio is not the end of it
            if e.kind() != cpal::ErrorKind::Xrun {
                lost(Heard::Lost(e.to_string()));
            }
        },
        None,
    )
}
