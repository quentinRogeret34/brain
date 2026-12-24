//! The microphone, and where each utterance starts and ends in what it picks up.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use std::collections::VecDeque;
use std::sync::mpsc;

/// The rate that Whisper and Voxtral expect.
pub(super) const SPEECH_RATE: usize = 16_000;
const FRAMES_PER_SECOND: usize = 50;
const PRE_ROLL_FRAMES: usize = 15;
const ONSET_FRAMES: usize = 3;
const MIN_VOICED_FRAMES: usize = 10;
const END_SILENCE_FRAMES: usize = 55;
/// Whisper reads windows of 30 seconds.
const MAX_FRAMES: usize = 28 * FRAMES_PER_SECOND;
const MIN_THRESHOLD: f32 = 0.006;

pub(super) type Chunk = Result<Vec<f32>, String>;

pub(super) fn open_microphone(samples: mpsc::Sender<Chunk>) -> Result<(cpal::Stream, usize), String> {
    let unavailable = |e: cpal::Error| format!("Micro indisponible : {e}");
    let device = cpal::default_host().default_input_device().ok_or("Aucun micro disponible.")?;
    let config = device.default_input_config().map_err(unavailable)?;
    let rate = config.sample_rate() as usize;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => input_stream::<f32>(&device, config, samples),
        SampleFormat::I16 => input_stream::<i16>(&device, config, samples),
        SampleFormat::I32 => input_stream::<i32>(&device, config, samples),
        SampleFormat::U8 => input_stream::<u8>(&device, config, samples),
        other => return Err(format!("Format du micro non pris en charge : {other}")),
    }
    .map_err(unavailable)?;
    stream.play().map_err(unavailable)?;
    Ok((stream, rate))
}

fn input_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    samples: mpsc::Sender<Chunk>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let failures = samples.clone();
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mono = data
                .chunks(channels)
                .map(|frame| frame.iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / channels as f32)
                .collect();
            let _ = samples.send(Ok(mono));
        },
        move |error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                let _ = failures.send(Err(format!("Le micro s'est arrêté : {error}")));
            }
        },
        None,
    )
}

pub(super) fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// Loudness between 0 and 1, for the interface.
pub(super) fn loudness(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-6).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
}

/// Averages the source samples behind each target one, enough of a low-pass filter for speech.
pub(super) fn resample(samples: &[f32], rate: usize) -> Vec<f32> {
    let step = rate as f64 / SPEECH_RATE as f64;
    (0..(samples.len() as f64 / step) as usize)
        .map(|i| {
            let from = (i as f64 * step) as usize;
            let to = (((i + 1) as f64 * step) as usize).clamp(from + 1, samples.len().max(from + 1));
            let window = &samples[from..to.min(samples.len())];
            window.iter().sum::<f32>() / window.len().max(1) as f32
        })
        .collect()
}

/// Cuts a stream of sound into utterances, from its loudness compared to the background noise.
pub(super) struct Segmenter {
    frame_len: usize,
    pending: Vec<f32>,
    noise: f32,
    pre_roll: VecDeque<Vec<f32>>,
    onset: usize,
    utterance: Option<Utterance>,
}

#[derive(Default)]
struct Utterance {
    samples: Vec<f32>,
    frames: usize,
    voiced: usize,
    silence: usize,
}

impl Segmenter {
    pub(super) fn new(rate: usize) -> Self {
        Self {
            frame_len: rate / FRAMES_PER_SECOND,
            pending: Vec::new(),
            noise: MIN_THRESHOLD / 3.0,
            pre_roll: VecDeque::new(),
            onset: 0,
            utterance: None,
        }
    }

    pub(super) fn is_speaking(&self) -> bool {
        self.utterance.is_some()
    }

    pub(super) fn reset(&mut self) {
        self.pending.clear();
        self.pre_roll.clear();
        self.onset = 0;
        self.utterance = None;
    }

    pub(super) fn push(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / self.frame_len * self.frame_len;
        let ready: Vec<f32> = self.pending.drain(..whole).collect();
        ready.chunks(self.frame_len).filter_map(|frame| self.push_frame(frame)).collect()
    }

    fn push_frame(&mut self, frame: &[f32]) -> Option<Vec<f32>> {
        let level = rms(frame);
        let threshold = (self.noise * 3.0).max(MIN_THRESHOLD);
        // Rises slowly so that speech is not taken for noise, but a fan that starts ends up ignored.
        self.noise = if level < self.noise { self.noise * 0.9 + level * 0.1 } else { self.noise * 1.001 + 1e-7 };

        if let Some(utterance) = &mut self.utterance {
            utterance.samples.extend_from_slice(frame);
            utterance.frames += 1;
            if level > threshold * 0.7 {
                utterance.voiced += 1;
                utterance.silence = 0;
            } else {
                utterance.silence += 1;
            }
            if utterance.silence < END_SILENCE_FRAMES && utterance.frames < MAX_FRAMES {
                return None;
            }
            return self.utterance.take().filter(|u| u.voiced >= MIN_VOICED_FRAMES).map(|u| u.samples);
        }

        self.pre_roll.push_back(frame.to_vec());
        if self.pre_roll.len() > PRE_ROLL_FRAMES {
            self.pre_roll.pop_front();
        }
        self.onset = if level > threshold { self.onset + 1 } else { 0 };
        if self.onset >= ONSET_FRAMES {
            self.utterance = Some(Utterance {
                samples: self.pre_roll.drain(..).flatten().collect(),
                voiced: self.onset,
                ..Default::default()
            });
            self.onset = 0;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 48_000;

    fn tone(seconds: f32, amplitude: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize).map(|i| amplitude * (i as f32 * 0.05).sin()).collect()
    }

    fn cut(parts: &[Vec<f32>]) -> Vec<f32> {
        let mut segmenter = Segmenter::new(RATE);
        parts
            .concat()
            .chunks(512)
            .flat_map(|chunk| segmenter.push(chunk))
            .map(|utterance| utterance.len() as f32 / RATE as f32)
            .collect()
    }

    #[test]
    fn cuts_utterances_at_pauses() {
        let (hush, speech) = (tone(2.0, 0.001), tone(1.5, 0.1));
        let breath = tone(0.5, 0.001);
        let found = cut(&[hush.clone(), speech.clone(), breath, speech.clone(), hush.clone(), speech, hush]);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!((4.0..5.2).contains(&found[0]) && (2.0..3.2).contains(&found[1]), "{found:?}");
    }

    #[test]
    fn ignores_clicks_and_steady_noise() {
        assert!(cut(&[tone(1.0, 0.001), tone(0.08, 0.5), tone(2.0, 0.001)]).is_empty());
        let fan = cut(&[tone(1.0, 0.001), tone(120.0, 0.012)]);
        assert!(fan.len() <= 3, "{fan:?}");
    }

    #[test]
    fn resamples_to_the_rate_of_speech() {
        assert_eq!(resample(&vec![0.5; 48_000], 48_000).len(), 16_000);
        let upsampled = resample(&vec![0.5; 8_000], 8_000);
        assert!(upsampled.len() == 16_000 && upsampled.iter().all(|s| (*s - 0.5).abs() < 1e-3));
    }
}
