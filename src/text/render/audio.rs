use rand::{Rng, RngCore};
use std::f32::consts::TAU;

const SAMPLE_RATE: u32 = 16_000;

/// Pluggable audio synthesizer trait for accessible CAPTCHA audio generation.
///
/// Implement this trait to plug in pre-recorded human voice samples or a custom TTS
/// engine while keeping the exact same [`crate::TextChallenge`] token binding.
/// The built-in zero-dependency default is [`FormantVoice`].
pub trait AudioVoice: Send + Sync {
    /// Synthesizes a WAV audio payload for `spoken_text` using the provided RNG.
    fn synthesize(&self, spoken_text: &str, rng: &mut dyn RngCore) -> Vec<u8>;
}

/// Built-in pure-Rust, zero-dependency 16 kHz mono 16-bit PCM formant synthesizer.
#[derive(Debug, Clone, Copy, Default)]
pub struct FormantVoice;

impl AudioVoice for FormantVoice {
    fn synthesize(&self, spoken_text: &str, rng: &mut dyn RngCore) -> Vec<u8> {
        synthesize_wav(spoken_text, rng)
    }
}

/// Synthesizes a 16 kHz mono 16-bit PCM WAV audio CAPTCHA for `text`.
pub(crate) fn synthesize_wav(text: &str, rng: &mut dyn RngCore) -> Vec<u8> {
    let mut samples: Vec<f32> = Vec::with_capacity(SAMPLE_RATE as usize * text.len().max(1));

    push_silence(&mut samples, 0.15);
    let base_f0 = rng.random_range(125.0_f32..=175.0);

    for ch in text.chars() {
        let pitch_jitter = rng.random_range(0.90_f32..=1.12);
        let speed_jitter = rng.random_range(0.88_f32..=1.14);
        let f0 = base_f0 * pitch_jitter;

        for &(f1, f2, f3, dur_s, voiced, noise_amp) in char_to_phonemes(ch) {
            synthesize_phoneme(
                &mut samples,
                f0,
                f1,
                f2,
                f3,
                dur_s * speed_jitter,
                voiced,
                noise_amp,
                rng,
            );
        }

        push_silence(&mut samples, rng.random_range(0.14_f32..=0.26));
    }

    push_silence(&mut samples, 0.15);

    let mut pink = 0.0_f32;
    for s in &mut samples {
        let white: f32 = rng.random_range(-1.0_f32..=1.0);
        pink = 0.92 * pink + 0.08 * white;
        *s = (*s + pink * 0.06).clamp(-0.98, 0.98);
    }

    encode_pcm_wav(&samples, SAMPLE_RATE)
}

fn push_silence(out: &mut Vec<f32>, seconds: f32) {
    out.resize(out.len() + (seconds * SAMPLE_RATE as f32) as usize, 0.0);
}

type Phoneme = (f32, f32, f32, f32, bool, f32);

fn char_to_phonemes(ch: char) -> &'static [Phoneme] {
    match ch.to_ascii_uppercase() {
        '0' => &[
            (250.0, 1700.0, 2600.0, 0.07, true, 0.35),
            (300.0, 2300.0, 3000.0, 0.11, true, 0.02),
            (480.0, 1300.0, 1650.0, 0.07, true, 0.05),
            (450.0, 900.0, 2400.0, 0.13, true, 0.02),
        ],
        '1' => &[
            (320.0, 750.0, 2300.0, 0.08, true, 0.02),
            (620.0, 1200.0, 2450.0, 0.12, true, 0.02),
            (280.0, 1600.0, 2500.0, 0.10, true, 0.04),
        ],
        '2' => &[
            (300.0, 1800.0, 2700.0, 0.05, false, 0.55),
            (310.0, 870.0, 2250.0, 0.18, true, 0.02),
        ],
        '3' => &[
            (350.0, 1600.0, 2600.0, 0.06, false, 0.40),
            (480.0, 1300.0, 1650.0, 0.07, true, 0.05),
            (280.0, 2300.0, 3000.0, 0.16, true, 0.02),
        ],
        '4' => &[
            (400.0, 1400.0, 2500.0, 0.07, false, 0.45),
            (550.0, 900.0, 2400.0, 0.14, true, 0.02),
            (480.0, 1300.0, 1650.0, 0.09, true, 0.04),
        ],
        '5' => &[
            (400.0, 1400.0, 2500.0, 0.07, false, 0.45),
            (720.0, 1200.0, 2500.0, 0.10, true, 0.02),
            (380.0, 2100.0, 2800.0, 0.09, true, 0.02),
            (300.0, 1400.0, 2400.0, 0.07, true, 0.25),
        ],
        '6' => &[
            (350.0, 2400.0, 3200.0, 0.08, false, 0.50),
            (400.0, 1950.0, 2550.0, 0.10, true, 0.02),
            (300.0, 1900.0, 2700.0, 0.05, false, 0.45),
            (350.0, 2400.0, 3200.0, 0.07, false, 0.45),
        ],
        '7' => &[
            (350.0, 2400.0, 3200.0, 0.07, false, 0.48),
            (550.0, 1800.0, 2500.0, 0.10, true, 0.02),
            (300.0, 1400.0, 2400.0, 0.06, true, 0.22),
            (500.0, 1400.0, 2400.0, 0.08, true, 0.02),
            (280.0, 1600.0, 2500.0, 0.07, true, 0.03),
        ],
        '8' => &[
            (460.0, 2000.0, 2650.0, 0.11, true, 0.02),
            (320.0, 2250.0, 2900.0, 0.08, true, 0.02),
            (300.0, 1800.0, 2700.0, 0.05, false, 0.55),
        ],
        '9' => &[
            (280.0, 1600.0, 2500.0, 0.07, true, 0.03),
            (720.0, 1200.0, 2500.0, 0.10, true, 0.02),
            (380.0, 2100.0, 2800.0, 0.08, true, 0.02),
            (280.0, 1600.0, 2500.0, 0.08, true, 0.03),
        ],
        'A' => &[
            (460.0, 2000.0, 2650.0, 0.12, true, 0.02),
            (310.0, 2250.0, 2950.0, 0.12, true, 0.02),
        ],
        'B' => &[
            (240.0, 1100.0, 2200.0, 0.05, true, 0.18),
            (280.0, 2300.0, 3000.0, 0.18, true, 0.02),
        ],
        'C' => &[
            (350.0, 2400.0, 3200.0, 0.08, false, 0.50),
            (280.0, 2300.0, 3000.0, 0.17, true, 0.02),
        ],
        'D' => &[
            (260.0, 1700.0, 2600.0, 0.05, true, 0.20),
            (280.0, 2300.0, 3000.0, 0.18, true, 0.02),
        ],
        'E' => &[(280.0, 2300.0, 3000.0, 0.22, true, 0.02)],
        'F' => &[
            (550.0, 1800.0, 2500.0, 0.11, true, 0.02),
            (400.0, 1400.0, 2500.0, 0.11, false, 0.45),
        ],
        'G' => &[
            (280.0, 1900.0, 2700.0, 0.06, true, 0.30),
            (280.0, 2300.0, 3000.0, 0.17, true, 0.02),
        ],
        'H' => &[
            (460.0, 2000.0, 2650.0, 0.10, true, 0.02),
            (320.0, 2250.0, 2950.0, 0.08, true, 0.02),
            (350.0, 2100.0, 2800.0, 0.07, false, 0.50),
        ],
        'I' => &[
            (720.0, 1200.0, 2500.0, 0.11, true, 0.02),
            (360.0, 2150.0, 2850.0, 0.12, true, 0.02),
        ],
        'J' => &[
            (280.0, 1900.0, 2700.0, 0.06, true, 0.30),
            (460.0, 2000.0, 2650.0, 0.10, true, 0.02),
            (310.0, 2250.0, 2950.0, 0.10, true, 0.02),
        ],
        'K' => &[
            (300.0, 1900.0, 2700.0, 0.05, false, 0.50),
            (460.0, 2000.0, 2650.0, 0.10, true, 0.02),
            (310.0, 2250.0, 2950.0, 0.10, true, 0.02),
        ],
        'L' => &[
            (550.0, 1800.0, 2500.0, 0.11, true, 0.02),
            (350.0, 1100.0, 2650.0, 0.13, true, 0.03),
        ],
        'M' => &[
            (550.0, 1800.0, 2500.0, 0.11, true, 0.02),
            (260.0, 1100.0, 2200.0, 0.13, true, 0.03),
        ],
        'N' => &[
            (550.0, 1800.0, 2500.0, 0.11, true, 0.02),
            (280.0, 1600.0, 2500.0, 0.13, true, 0.03),
        ],
        'O' => &[
            (480.0, 950.0, 2400.0, 0.12, true, 0.02),
            (340.0, 820.0, 2300.0, 0.12, true, 0.02),
        ],
        'P' => &[
            (250.0, 1100.0, 2200.0, 0.05, false, 0.48),
            (280.0, 2300.0, 3000.0, 0.18, true, 0.02),
        ],
        'Q' => &[
            (300.0, 1900.0, 2700.0, 0.05, false, 0.48),
            (290.0, 2200.0, 2900.0, 0.07, true, 0.02),
            (310.0, 870.0, 2250.0, 0.15, true, 0.02),
        ],
        'R' => &[
            (730.0, 1100.0, 2450.0, 0.14, true, 0.02),
            (480.0, 1300.0, 1650.0, 0.11, true, 0.04),
        ],
        'S' => &[
            (550.0, 1800.0, 2500.0, 0.11, true, 0.02),
            (350.0, 2400.0, 3200.0, 0.12, false, 0.50),
        ],
        'T' => &[
            (300.0, 1800.0, 2700.0, 0.05, false, 0.52),
            (280.0, 2300.0, 3000.0, 0.18, true, 0.02),
        ],
        'U' => &[
            (290.0, 2200.0, 2900.0, 0.07, true, 0.02),
            (310.0, 870.0, 2250.0, 0.17, true, 0.02),
        ],
        'V' => &[
            (300.0, 1400.0, 2400.0, 0.07, true, 0.25),
            (280.0, 2300.0, 3000.0, 0.17, true, 0.02),
        ],
        'W' => &[
            (260.0, 1700.0, 2600.0, 0.05, true, 0.18),
            (620.0, 1200.0, 2450.0, 0.08, true, 0.02),
            (310.0, 870.0, 2250.0, 0.12, true, 0.02),
        ],
        'X' => &[
            (550.0, 1800.0, 2500.0, 0.10, true, 0.02),
            (300.0, 1900.0, 2700.0, 0.05, false, 0.48),
            (350.0, 2400.0, 3200.0, 0.09, false, 0.48),
        ],
        'Y' => &[
            (320.0, 750.0, 2300.0, 0.07, true, 0.02),
            (720.0, 1200.0, 2500.0, 0.09, true, 0.02),
            (380.0, 2100.0, 2800.0, 0.09, true, 0.02),
        ],
        'Z' => &[
            (250.0, 1700.0, 2600.0, 0.08, true, 0.35),
            (280.0, 2300.0, 3000.0, 0.17, true, 0.02),
        ],
        '+' => &[
            (250.0, 1100.0, 2200.0, 0.04, false, 0.45),
            (620.0, 1200.0, 2450.0, 0.11, true, 0.02),
            (350.0, 2400.0, 3200.0, 0.09, false, 0.48),
        ],
        '-' => &[
            (260.0, 1100.0, 2200.0, 0.06, true, 0.03),
            (720.0, 1200.0, 2500.0, 0.09, true, 0.02),
            (350.0, 2400.0, 3200.0, 0.08, false, 0.48),
        ],
        '×' | '*' => &[
            // "times": /t/ /aɪ/ /m/ /z/
            (300.0, 1800.0, 2700.0, 0.05, false, 0.50),
            (720.0, 1200.0, 2500.0, 0.09, true, 0.02),
            (360.0, 2150.0, 2850.0, 0.08, true, 0.02),
            (260.0, 1100.0, 2200.0, 0.07, true, 0.03),
            (250.0, 1700.0, 2600.0, 0.07, true, 0.35),
        ],
        _ => &[(500.0, 1500.0, 2500.0, 0.12, true, 0.05)],
    }
}

#[allow(clippy::too_many_arguments)]
fn synthesize_phoneme(
    out: &mut Vec<f32>,
    f0: f32,
    f1: f32,
    f2: f32,
    f3: f32,
    dur_s: f32,
    voiced: bool,
    noise_amp: f32,
    rng: &mut dyn RngCore,
) {
    let n = (dur_s * SAMPLE_RATE as f32).max(1.0) as usize;
    let sr = SAMPLE_RATE as f32;

    let mut r1 = Resonator::new(f1, 70.0, sr);
    let mut r2 = Resonator::new(f2, 110.0, sr);
    let mut r3 = Resonator::new(f3, 170.0, sr);

    let mut phase = 0.0_f32;
    let fade = (n / 6).max(1) as f32;

    for i in 0..n {
        let t = i as f32 / n as f32;
        let inst_f0 = f0 * (1.03 - 0.08 * t);
        let mut src = 0.0_f32;

        if voiced {
            phase += inst_f0 / sr;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            src += (2.0 * phase - 1.0) * 0.65;
        }
        if noise_amp > 0.0 {
            src += rng.random_range(-1.0_f32..=1.0) * noise_amp;
        }

        let y = r1.step(src) * 0.55 + r2.step(src) * 0.30 + r3.step(src) * 0.15;
        let env = if (i as f32) < fade {
            i as f32 / fade
        } else if (n - 1 - i) as f32 <= fade {
            (n - 1 - i) as f32 / fade
        } else {
            1.0
        };

        out.push((y * env * 0.65).clamp(-0.95, 0.95));
    }
}

struct Resonator {
    a1: f32,
    a2: f32,
    gain: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn new(freq: f32, bandwidth: f32, sample_rate: f32) -> Self {
        let r = (-std::f32::consts::PI * bandwidth / sample_rate).exp();
        Self {
            a1: -2.0 * r * (TAU * freq / sample_rate).cos(),
            a2: r * r,
            gain: 1.0 - r,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f32) -> f32 {
        let y = self.gain * x - self.a1 * self.y1 - self.a2 * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

fn encode_pcm_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let riff_size = 36 + data_bytes;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let pcm = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }
    wav
}
