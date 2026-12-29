use std::f32::consts::PI;

pub const FFT_SIZE: usize = 2048;
pub const NUM_BANDS: usize = 48;
pub const MIN_FREQ_HZ: f32 = 40.0;
pub const MAX_FREQ_HZ: f32 = 16_000.0;

/// Pure-Rust real-time audio spectrum analyzer using a radix-2 Cooley-Tukey FFT
/// (2048 samples, Hann window) mapped to 48 logarithmic frequency bands (`40 Hz .. 16 kHz`).
pub struct AudioSpectrum {
    ring: [f32; FFT_SIZE],
    write_pos: usize,
    hann: [f32; FFT_SIZE],
    re: [f32; FFT_SIZE],
    im: [f32; FFT_SIZE],
    bands: [f32; NUM_BANDS],
    gain_peak: f32,
    has_signal: bool,
    last_sample_rate: u32,
}

impl Default for AudioSpectrum {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioSpectrum {
    pub fn new() -> Self {
        let mut hann = [0.0f32; FFT_SIZE];
        let denom = (FFT_SIZE - 1) as f32;
        for (i, w) in hann.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * i as f32 / denom).cos());
        }
        Self {
            ring: [0.0; FFT_SIZE],
            write_pos: 0,
            hann,
            re: [0.0; FFT_SIZE],
            im: [0.0; FFT_SIZE],
            bands: [0.0; NUM_BANDS],
            gain_peak: 0.05,
            has_signal: false,
            last_sample_rate: 48_000,
        }
    }

    /// Push mono PCM samples (`-1.0..=1.0`) and recompute the 48-band spectrum.
    pub fn push_samples(&mut self, samples: &[f32], sample_rate: u32) {
        if samples.is_empty() || sample_rate == 0 {
            return;
        }
        self.last_sample_rate = sample_rate;
        for &s in samples {
            self.ring[self.write_pos] = s;
            self.write_pos = (self.write_pos + 1) & (FFT_SIZE - 1);
        }
        self.compute_fft(sample_rate);
    }

    /// Normalized frequency band magnitudes in `0.0..=1.0`.
    pub fn bands(&self) -> &[f32; NUM_BANDS] {
        &self.bands
    }

    /// Returns `true` if recent audio energy exceeds the silence threshold.
    pub fn has_signal(&self) -> bool {
        self.has_signal
    }

    pub fn sample_rate(&self) -> u32 {
        self.last_sample_rate
    }

    pub fn reset(&mut self) {
        self.ring = [0.0; FFT_SIZE];
        self.write_pos = 0;
        self.bands = [0.0; NUM_BANDS];
        self.gain_peak = 0.05;
        self.has_signal = false;
    }

    fn compute_fft(&mut self, sample_rate: u32) {
        // Copy ring buffer in chronological order and apply Hann window.
        let mut energy = 0.0f32;
        for i in 0..FFT_SIZE {
            let idx = (self.write_pos + i) & (FFT_SIZE - 1);
            let s = self.ring[idx];
            energy += s * s;
            self.re[i] = s * self.hann[i];
            self.im[i] = 0.0;
        }
        let rms = (energy / FFT_SIZE as f32).sqrt();
        self.has_signal = rms > 1e-4;

        fft_radix2(&mut self.re, &mut self.im);

        let nyquist = sample_rate as f32 * 0.5;
        let max_freq = MAX_FREQ_HZ.min(nyquist).max(MIN_FREQ_HZ + 1.0);
        let half_bins = FFT_SIZE / 2;
        let freq_per_bin = sample_rate as f32 / FFT_SIZE as f32;
        let log_ratio = (max_freq / MIN_FREQ_HZ).ln();

        let mut raw = [0.0f32; NUM_BANDS];
        let mut frame_peak = 0.0f32;

        for (b, slot) in raw.iter_mut().enumerate() {
            let t0 = b as f32 / NUM_BANDS as f32;
            let t1 = (b + 1) as f32 / NUM_BANDS as f32;
            let f0 = MIN_FREQ_HZ * (log_ratio * t0).exp();
            let f1 = MIN_FREQ_HZ * (log_ratio * t1).exp();

            let mut k0 = (f0 / freq_per_bin).floor() as usize;
            let mut k1 = (f1 / freq_per_bin).ceil() as usize;
            k0 = k0.clamp(1, half_bins - 1);
            k1 = k1.clamp(k0 + 1, half_bins);

            let mut max_mag = 0.0f32;
            for k in k0..k1 {
                let mag = (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt();
                if mag > max_mag {
                    max_mag = mag;
                }
            }
            // Slight high-frequency tilt compensation so highs stay readable.
            let tilt = 1.0 + 0.65 * t0;
            let val = max_mag * tilt / (FFT_SIZE as f32 * 0.25);
            *slot = val;
            if val > frame_peak {
                frame_peak = val;
            }
        }

        // Auto-gain normalization with slow decay.
        if frame_peak > self.gain_peak {
            self.gain_peak = self.gain_peak * 0.35 + frame_peak * 0.65;
        } else {
            self.gain_peak = (self.gain_peak * 0.96).max(0.05);
        }

        // Exponential smoothing (faster attack, smoother release).
        for i in 0..NUM_BANDS {
            let norm = (raw[i] / self.gain_peak).clamp(0.0, 1.0);
            let alpha = if norm > self.bands[i] { 0.55 } else { 0.22 };
            self.bands[i] = self.bands[i] * (1.0 - alpha) + norm * alpha;
        }
    }
}

/// Center frequency in Hz for band index `0..NUM_BANDS`.
pub fn band_center_freq(band: usize) -> f32 {
    let log_ratio = (MAX_FREQ_HZ / MIN_FREQ_HZ).ln();
    let t = (band as f32 + 0.5) / NUM_BANDS as f32;
    MIN_FREQ_HZ * (log_ratio * t).exp()
}

/// In-place iterative radix-2 Cooley-Tukey FFT. Length must be a power of 2.
pub fn fft_radix2(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert_eq!(n, im.len());
    debug_assert!(n.is_power_of_two());

    // Bit-reversal permutation.
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Butterfly stages.
    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let angle = -2.0 * PI / len as f32;
        let wlen_r = angle.cos();
        let wlen_i = angle.sin();

        let mut start = 0;
        while start < n {
            let mut wr = 1.0f32;
            let mut wi = 0.0f32;
            for k in 0..half {
                let u = start + k;
                let v = u + half;
                let vr = re[v] * wr - im[v] * wi;
                let vi = re[v] * wi + im[v] * wr;
                re[v] = re[u] - vr;
                im[v] = im[u] - vi;
                re[u] += vr;
                im[u] += vi;

                let next_wr = wr * wlen_r - wi * wlen_i;
                wi = wr * wlen_i + wi * wlen_r;
                wr = next_wr;
            }
            start += len;
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_440hz_peaks_in_expected_band() {
        let sample_rate = 48_000u32;
        let freq = 440.0f32;
        let mut samples = vec![0.0f32; FFT_SIZE * 2];
        for (i, s) in samples.iter_mut().enumerate() {
            *s = (2.0 * PI * freq * i as f32 / sample_rate as f32).sin() * 0.8;
        }

        let mut spec = AudioSpectrum::new();
        spec.push_samples(&samples, sample_rate);
        assert!(spec.has_signal());

        let (peak_idx, peak_val) = spec
            .bands()
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();

        let center = band_center_freq(peak_idx);
        assert!(
            *peak_val > 0.5,
            "expected strong peak at 440 Hz, got {peak_val}"
        );
        assert!(
            (center - 440.0).abs() < 80.0,
            "expected peak near 440 Hz, got band {peak_idx} (center {center:.1} Hz)"
        );
    }

    #[test]
    fn silence_reports_no_signal() {
        let mut spec = AudioSpectrum::new();
        let silence = vec![0.0f32; FFT_SIZE];
        spec.push_samples(&silence, 48_000);
        assert!(!spec.has_signal());
    }
}
