//! Microphone audio (any rate, interleaved channels) to the 16 kHz mono the recognizer takes.

use std::f64::consts::PI;

const OUT_RATE: f64 = 16_000.0;
/// Zero crossings of the windowed sinc on each side.
const LOBES: f64 = 16.0;

pub struct Resampler {
    channels: usize,
    /// Input samples per output sample.
    step: f64,
    cutoff: f64,
    half: f64,
    frame: Vec<f32>,
    input: Vec<f32>,
    /// Position of the next output sample in `input`.
    pos: f64,
}

impl Resampler {
    pub fn new(rate: u32, channels: u16) -> Resampler {
        let step = rate as f64 / OUT_RATE;
        let cutoff = if step > 1.0 { 0.95 / step } else { 1.0 };
        let half = LOBES / cutoff;
        // silence before the start, so that the first output sample has a full window
        let lead = half.ceil() as usize;
        Resampler { channels: channels.max(1) as usize, step, cutoff, half, frame: Vec::new(), input: vec![0.0; lead], pos: lead as f64 }
    }

    pub fn push(&mut self, interleaved: &[f32]) -> Vec<f32> {
        for &x in interleaved {
            self.frame.push(x);
            if self.frame.len() == self.channels {
                self.input.push(self.frame.iter().sum::<f32>() / self.channels as f32);
                self.frame.clear();
            }
        }
        if self.step == 1.0 {
            let start = self.pos as usize;
            let out = self.input.split_off(start.min(self.input.len()));
            return out;
        }
        let mut out = Vec::new();
        while self.pos + self.half < self.input.len() as f64 {
            let first = (self.pos - self.half).ceil().max(0.0) as usize;
            let last = (self.pos + self.half).floor() as usize;
            let mut sum = 0.0;
            for (i, x) in self.input[first..=last.min(self.input.len() - 1)].iter().enumerate() {
                sum += *x as f64 * self.kernel((first + i) as f64 - self.pos);
            }
            out.push(sum as f32);
            self.pos += self.step;
        }
        let used = ((self.pos - self.half).floor().max(0.0) as usize).min(self.input.len());
        self.input.drain(..used);
        self.pos -= used as f64;
        out
    }

    fn kernel(&self, x: f64) -> f64 {
        let t = PI * x * self.cutoff;
        let sinc = if t.abs() < 1e-9 { 1.0 } else { t.sin() / t };
        self.cutoff * sinc * (0.5 + 0.5 * (PI * x / self.half).cos())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_tone(rate: u32, hz: f64) -> Vec<f32> {
        (0..rate).flat_map(|i| [(2.0 * PI * hz * i as f64 / rate as f64).sin() as f32; 2]).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn keeps_speech_and_drops_what_would_alias() {
        for rate in [44_100, 48_000] {
            let out = Resampler::new(rate, 2).push(&stereo_tone(rate, 1000.0));
            assert!((15_950..=16_000).contains(&out.len()), "{rate}: {}", out.len());
            assert!((rms(&out[200..]) - 0.7071).abs() < 0.01, "{rate}: {}", rms(&out[200..]));
            for (i, x) in out.iter().enumerate().skip(200) {
                let want = (2.0 * PI * 1000.0 * i as f64 / 16_000.0).sin() as f32;
                assert!((x - want).abs() < 0.01, "{rate} at {i}: {x} vs {want}");
            }
            let high = Resampler::new(rate, 2).push(&stereo_tone(rate, 12_000.0));
            assert!(rms(&high[200..]) < 0.01, "{rate}: {}", rms(&high[200..]));
        }
    }

    #[test]
    fn same_result_however_the_audio_is_split() {
        for rate in [16_000, 44_100, 48_000] {
            let audio = stereo_tone(rate, 440.0);
            let whole = Resampler::new(rate, 2).push(&audio);
            let mut r = Resampler::new(rate, 2);
            let parts: Vec<f32> = audio.chunks(333).flat_map(|c| r.push(c)).collect();
            assert_eq!(whole.len(), parts.len());
            assert!(whole.iter().zip(&parts).all(|(a, b)| (a - b).abs() < 1e-5));
        }
    }

    #[test]
    fn sixteen_khz_mono_is_untouched() {
        let x = [0.1, -0.2, 0.3];
        let mut r = Resampler::new(16_000, 1);
        assert_eq!(r.push(&x), x);
        assert_eq!(r.push(&x), x);
    }
}
