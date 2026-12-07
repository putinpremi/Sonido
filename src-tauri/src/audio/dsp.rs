use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

pub const DEFAULT_BAND_FREQS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const CURVE_FREQS_HZ: [f32; 49] = [
    20.0, 23.0, 27.0, 31.0, 36.0, 42.0, 48.0, 55.0, 63.0, 73.0, 84.0, 97.0, 112.0, 129.0, 149.0,
    172.0, 198.0, 229.0, 264.0, 305.0, 352.0, 406.0, 468.0, 540.0, 623.0, 719.0, 830.0, 958.0,
    1105.0, 1275.0, 1471.0, 1698.0, 1959.0, 2261.0, 2609.0, 3011.0, 3474.0, 4009.0, 4627.0,
    5340.0, 6162.0, 7111.0, 8206.0, 9470.0, 10929.0, 12612.0, 14555.0, 16797.0, 19384.0,
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqBandConfig {
    pub enabled: bool,
    pub filter_type: String, // "peaking" | "lowShelf" | "highShelf" | "lowPass" | "highPass"
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EqConfig {
    pub enabled: bool,
    pub preset: String, // "flat" | "harman" | "warm" | "vocal" | "vshape" | "autoeq" | "custom"
    pub preamp_db: f32,
    pub auto_preamp: bool,
    pub bass_shelf_db: f32,
    pub tilt_db: f32,
    pub profile_name: Option<String>,
    pub bands: Vec<EqBandConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EqStateResponse {
    pub config: EqConfig,
    pub effective_preamp_db: f32,
    pub curve_freqs_hz: Vec<f32>,
    pub curve_gains_db: Vec<f32>,
}

impl Default for EqConfig {
    fn default() -> Self {
        Self::from_preset("flat")
    }
}

impl EqConfig {
    pub fn default_10_bands() -> Vec<EqBandConfig> {
        DEFAULT_BAND_FREQS
            .iter()
            .map(|&freq_hz| EqBandConfig {
                enabled: true,
                filter_type: String::from("peaking"),
                freq_hz,
                gain_db: 0.0,
                q: 1.41,
            })
            .collect()
    }

    pub fn from_preset(preset: &str) -> Self {
        let mut bands = Self::default_10_bands();
        let (norm_preset, gains, bass_shelf_db, tilt_db, profile_name) = match preset {
            "harman" => (
                "harman",
                [3.2, 2.6, 1.2, -0.4, -0.3, 0.0, 0.8, 1.6, 1.1, 0.6],
                0.0,
                0.0,
                Some(String::from("Harman Neutral Target")),
            ),
            "warm" => (
                "warm",
                [2.8, 2.4, 1.6, 0.8, 0.2, 0.0, -0.5, -1.0, -1.5, -1.8],
                0.0,
                0.0,
                Some(String::from("Warm Acoustic")),
            ),
            "vocal" => (
                "vocal",
                [-0.8, -0.6, -0.5, -1.2, 0.2, 1.4, 2.5, 2.0, 1.2, 0.4],
                0.0,
                0.0,
                Some(String::from("Vocal Clarity")),
            ),
            "vshape" => (
                "vshape",
                [4.2, 3.4, 1.5, -0.8, -1.6, -1.2, 0.6, 2.2, 3.0, 2.5],
                0.0,
                0.0,
                Some(String::from("V-Shape Punch")),
            ),
            _ => (
                "flat",
                [0.0; 10],
                0.0,
                0.0,
                Some(String::from("Flat Reference (Apple Pure)")),
            ),
        };

        for (band, gain) in bands.iter_mut().zip(gains.iter()) {
            band.gain_db = *gain;
        }

        Self {
            enabled: true,
            preset: String::from(norm_preset),
            preamp_db: 0.0,
            auto_preamp: true,
            bass_shelf_db,
            tilt_db,
            profile_name,
            bands,
        }
    }

    pub fn normalized(mut self) -> Self {
        self.preamp_db = clamp_finite(self.preamp_db, -18.0, 12.0, 0.0);
        self.bass_shelf_db = clamp_finite(self.bass_shelf_db, -6.0, 12.0, 0.0);
        self.tilt_db = clamp_finite(self.tilt_db, -6.0, 6.0, 0.0);
        if self.bands.is_empty() {
            self.bands = Self::default_10_bands();
        }
        for band in &mut self.bands {
            band.freq_hz = clamp_finite(band.freq_hz, 16.0, 20000.0, 1000.0);
            band.gain_db = clamp_finite(band.gain_db, -24.0, 24.0, 0.0);
            band.q = clamp_finite(band.q, 0.1, 20.0, 1.41);
            band.filter_type = normalize_filter_type(&band.filter_type);
        }
        self
    }
}

fn clamp_finite(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

fn normalize_filter_type(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "lowshelf" | "low_shelf" | "ls" | "lsc" => String::from("lowShelf"),
        "highshelf" | "high_shelf" | "hs" | "hsc" => String::from("highShelf"),
        "lowpass" | "low_pass" | "lp" | "lpq" => String::from("lowPass"),
        "highpass" | "high_pass" | "hp" | "hpq" => String::from("highPass"),
        _ => String::from("peaking"),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn from_band(filter_type: &str, freq_hz: f32, gain_db: f32, q: f32, sample_rate: u32) -> Self {
        let sr = (sample_rate.max(8000)) as f64;
        let max_freq = sr * 0.45;
        let f0 = (freq_hz as f64).clamp(10.0, max_freq);
        let gain = (gain_db as f64).clamp(-24.0, 24.0);
        let q_val = (q as f64).clamp(0.05, 24.0);

        let kind = normalize_filter_type(filter_type);
        if matches!(kind.as_str(), "peaking" | "lowShelf" | "highShelf") && gain.abs() < 0.01 {
            return Self::identity();
        }

        let w0 = 2.0 * PI * f0 / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q_val);
        let a = 10.0_f64.powf(gain / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match kind.as_str() {
            "lowShelf" => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                    a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                    (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            "highShelf" => {
                let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                    a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
                    (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                    (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
                )
            }
            "lowPass" => (
                (1.0 - cos_w0) * 0.5,
                1.0 - cos_w0,
                (1.0 - cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            "highPass" => (
                (1.0 + cos_w0) * 0.5,
                -(1.0 + cos_w0),
                (1.0 + cos_w0) * 0.5,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            _ => (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            ),
        };

        if a0.abs() < 1e-12 || !a0.is_finite() {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate: u32) -> f64 {
        let sr = (sample_rate.max(8000)) as f64;
        let w = 2.0 * PI * freq_hz.clamp(1.0, sr * 0.49) / sr;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = 2.0 * cos_w * cos_w - 1.0;
        let sin_2w = 2.0 * sin_w * cos_w;

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        let mag = (num_mag_sq / den_mag_sq).sqrt().max(1e-12);
        20.0 * mag.log10()
    }
}

#[derive(Debug, Clone)]
pub struct EqRuntimeParams {
    pub enabled: bool,
    pub preamp_linear: f64,
    pub effective_preamp_db: f32,
    pub filters: Vec<BiquadCoeffs>,
}

impl EqRuntimeParams {
    pub fn from_config(config: &EqConfig, sample_rate: u32) -> Self {
        let cfg = config.clone().normalized();
        if !cfg.enabled {
            return Self {
                enabled: false,
                preamp_linear: 1.0,
                effective_preamp_db: 0.0,
                filters: Vec::new(),
            };
        }

        let mut filters = Vec::with_capacity(cfg.bands.len() + 3);

        if cfg.bass_shelf_db.abs() >= 0.01 {
            filters.push(BiquadCoeffs::from_band(
                "lowShelf",
                105.0,
                cfg.bass_shelf_db,
                0.707,
                sample_rate,
            ));
        }

        if cfg.tilt_db.abs() >= 0.01 {
            // Balanced 1 kHz pivot spectral tilt
            filters.push(BiquadCoeffs::from_band(
                "lowShelf",
                260.0,
                -cfg.tilt_db * 0.75,
                0.55,
                sample_rate,
            ));
            filters.push(BiquadCoeffs::from_band(
                "highShelf",
                3600.0,
                cfg.tilt_db * 0.75,
                0.55,
                sample_rate,
            ));
        }

        for band in &cfg.bands {
            if band.enabled {
                let coeffs = BiquadCoeffs::from_band(
                    &band.filter_type,
                    band.freq_hz,
                    band.gain_db,
                    band.q,
                    sample_rate,
                );
                // Keep non-trivial filters
                if (coeffs.b0 - 1.0).abs() > 1e-7
                    || coeffs.b1.abs() > 1e-7
                    || coeffs.b2.abs() > 1e-7
                    || coeffs.a1.abs() > 1e-7
                    || coeffs.a2.abs() > 1e-7
                {
                    filters.push(coeffs);
                }
            }
        }

        // Compute peak positive boost across the audible range so auto-preamp prevents digital clipping.
        let mut peak_boost_db = 0.0_f64;
        if !filters.is_empty() {
            for &f in &CURVE_FREQS_HZ {
                let mut total_db = 0.0_f64;
                for flt in &filters {
                    total_db += flt.magnitude_db_at(f as f64, sample_rate);
                }
                if total_db > peak_boost_db {
                    peak_boost_db = total_db;
                }
            }
        }

        let effective_preamp_db = if cfg.auto_preamp {
            (cfg.preamp_db - peak_boost_db as f32).clamp(-24.0, 12.0)
        } else {
            cfg.preamp_db.clamp(-18.0, 12.0)
        };
        let preamp_linear = 10.0_f64.powf(effective_preamp_db as f64 / 20.0);

        Self {
            enabled: true,
            preamp_linear,
            effective_preamp_db,
            filters,
        }
    }

    pub fn curve_gains_db(&self, sample_rate: u32, include_preamp: bool) -> Vec<f32> {
        let base = if include_preamp && self.enabled {
            self.effective_preamp_db as f64
        } else {
            0.0
        };
        CURVE_FREQS_HZ
            .iter()
            .map(|&f| {
                if !self.enabled {
                    return 0.0;
                }
                let mut total = base;
                for flt in &self.filters {
                    total += flt.magnitude_db_at(f as f64, sample_rate);
                }
                total as f32
            })
            .collect()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl BiquadState {
    #[inline]
    fn process_stereo(&mut self, c: &BiquadCoeffs, l: f64, r: f64) -> (f64, f64) {
        let out_l = c.b0 * l + self.z1_l;
        let next_z1_l = c.b1 * l - c.a1 * out_l + self.z2_l;
        self.z2_l = c.b2 * l - c.a2 * out_l;
        self.z1_l = flush_denormal(next_z1_l);
        self.z2_l = flush_denormal(self.z2_l);

        let out_r = c.b0 * r + self.z1_r;
        let next_z1_r = c.b1 * r - c.a1 * out_r + self.z2_r;
        self.z2_r = c.b2 * r - c.a2 * out_r;
        self.z1_r = flush_denormal(next_z1_r);
        self.z2_r = flush_denormal(self.z2_r);

        (out_l, out_r)
    }
}

#[inline]
fn flush_denormal(v: f64) -> f64 {
    if v.abs() < 1e-24 || !v.is_finite() {
        0.0
    } else {
        v
    }
}

/// Real-time lock-free stereo parametric EQ processor executed inside the audio callback.
pub struct EqProcessor {
    params: EqRuntimeParams,
    states: Vec<BiquadState>,
}

impl EqProcessor {
    pub fn new(params: EqRuntimeParams) -> Self {
        let len = params.filters.len();
        Self {
            params,
            states: vec![BiquadState::default(); len],
        }
    }

    pub fn apply_params(&mut self, params: EqRuntimeParams) {
        if self.states.len() != params.filters.len() {
            self.states.resize(params.filters.len(), BiquadState::default());
        }
        self.params = params;
    }

    pub fn reset_states(&mut self) {
        for s in &mut self.states {
            *s = BiquadState::default();
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        if !self.params.enabled || (self.params.filters.is_empty() && (self.params.preamp_linear - 1.0).abs() < 1e-6) {
            return (left, right);
        }

        let mut l = (left as f64) * self.params.preamp_linear;
        let mut r = (right as f64) * self.params.preamp_linear;

        for (coeffs, state) in self.params.filters.iter().zip(self.states.iter_mut()) {
            let (nl, nr) = state.process_stereo(coeffs, l, r);
            l = nl;
            r = nr;
        }

        (l as f32, r as f32)
    }
}

pub fn build_eq_state_response(config: &EqConfig, sample_rate: u32) -> EqStateResponse {
    let norm = config.clone().normalized();
    let runtime = EqRuntimeParams::from_config(&norm, sample_rate);
    // Plot the EQ shape curve (excluding overall preamp offset so the visual stays centered around 0 dB,
    // while returning effective_preamp_db separately).
    let curve_gains_db = runtime.curve_gains_db(sample_rate, false);
    EqStateResponse {
        config: norm,
        effective_preamp_db: runtime.effective_preamp_db,
        curve_freqs_hz: CURVE_FREQS_HZ.to_vec(),
        curve_gains_db,
    }
}

/// Parses an EqualizerAPO / AutoEQ parametric EQ `.txt` profile into an `EqConfig`.
pub fn parse_autoeq_text(profile_name: Option<String>, text: &str) -> Result<EqConfig, String> {
    let mut preamp_db = 0.0_f32;
    let mut has_explicit_preamp = false;
    let mut bands = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if lower.starts_with("preamp:") {
            let rest = line[7..].trim();
            if let Some(val) = parse_leading_f32(rest) {
                preamp_db = val.clamp(-18.0, 12.0);
                has_explicit_preamp = true;
            }
            continue;
        }

        if !lower.starts_with("filter") {
            continue;
        }

        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 5 {
            continue;
        }

        // Determine ON/OFF state and where the filter type appears
        let mut enabled = true;
        let mut idx = 1usize;
        // Skip filter index/colon token like "1:" or "Filter 1:"
        if idx < tokens.len() && tokens[idx].trim_end_matches(':').chars().all(|c| c.is_ascii_digit()) {
            idx += 1;
        } else if tokens[0].contains(':') {
            // e.g. "Filter1:"
        }
        if idx < tokens.len() {
            let state_tok = tokens[idx].to_ascii_uppercase();
            if state_tok == "OFF" {
                enabled = false;
                idx += 1;
            } else if state_tok == "ON" {
                enabled = true;
                idx += 1;
            }
        }

        if idx >= tokens.len() {
            continue;
        }

        let ftype_tok = tokens[idx];
        let filter_type = normalize_filter_type(ftype_tok);
        idx += 1;

        let mut freq_hz: Option<f32> = None;
        let mut gain_db: f32 = 0.0;
        let mut q: f32 = 0.707;

        while idx < tokens.len() {
            let key = tokens[idx].to_ascii_lowercase();
            if key == "fc" && idx + 1 < tokens.len() {
                freq_hz = parse_leading_f32(tokens[idx + 1]);
                idx += 2;
            } else if key == "gain" && idx + 1 < tokens.len() {
                if let Some(g) = parse_leading_f32(tokens[idx + 1]) {
                    gain_db = g;
                }
                idx += 2;
            } else if key == "q" && idx + 1 < tokens.len() {
                if let Some(qv) = parse_leading_f32(tokens[idx + 1]) {
                    q = qv;
                }
                idx += 2;
            } else {
                idx += 1;
            }
        }

        if let Some(fc) = freq_hz {
            bands.push(EqBandConfig {
                enabled,
                filter_type,
                freq_hz: clamp_finite(fc, 16.0, 20000.0, 1000.0),
                gain_db: clamp_finite(gain_db, -24.0, 24.0, 0.0),
                q: clamp_finite(q, 0.1, 20.0, 1.41),
            });
        }
    }

    if bands.is_empty() {
        return Err(String::from(
            "No valid EqualizerAPO / AutoEQ filter lines found (expected lines like 'Filter 1: ON PK Fc 100 Hz Gain 3.0 dB Q 1.41')",
        ));
    }

    Ok(EqConfig {
        enabled: true,
        preset: String::from("autoeq"),
        preamp_db,
        auto_preamp: !has_explicit_preamp,
        bass_shelf_db: 0.0,
        tilt_db: 0.0,
        profile_name: profile_name
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| Some(String::from("Imported AutoEQ Profile"))),
        bands,
    }
    .normalized())
}

fn parse_leading_f32(raw: &str) -> Option<f32> {
    let first_tok = raw.split_whitespace().next()?;
    let cleaned = first_tok.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == ',');
    cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_gain_db(proc: &mut EqProcessor, freq_hz: f64, sample_rate: u32) -> f64 {
        let total = (sample_rate as usize).max(48000);
        let settle = total / 2;
        let mut in_sq = 0.0_f64;
        let mut out_sq = 0.0_f64;
        for i in 0..total {
            let x = (2.0 * PI * freq_hz * (i as f64) / (sample_rate as f64)).sin() as f32 * 0.25;
            let (y, _) = proc.process_stereo(x, x);
            if i >= settle {
                in_sq += (x as f64) * (x as f64);
                out_sq += (y as f64) * (y as f64);
            }
        }
        10.0 * (out_sq / in_sq.max(1e-24)).log10()
    }

    #[test]
    fn flat_preset_is_transparent() {
        let cfg = EqConfig::default();
        let params = EqRuntimeParams::from_config(&cfg, 48000);
        let mut proc = EqProcessor::new(params);
        let (l, r) = proc.process_stereo(0.42, -0.17);
        assert!((l - 0.42).abs() < 1e-6);
        assert!((r + 0.17).abs() < 1e-6);
    }

    #[test]
    fn peaking_filter_matches_requested_gain() {
        let mut cfg = EqConfig::default();
        cfg.auto_preamp = false;
        cfg.bands = vec![EqBandConfig {
            enabled: true,
            filter_type: String::from("peaking"),
            freq_hz: 1000.0,
            gain_db: 6.0,
            q: 1.41,
        }];
        let params = EqRuntimeParams::from_config(&cfg, 48000);
        let mut proc = EqProcessor::new(params);
        let measured = measure_gain_db(&mut proc, 1000.0, 48000);
        assert!(
            (measured - 6.0).abs() < 0.25,
            "Expected ~6.0 dB at 1 kHz, got {measured:.2} dB"
        );
    }

    #[test]
    fn auto_preamp_attenuates_peak_boost() {
        let mut cfg = EqConfig::default();
        cfg.auto_preamp = true;
        cfg.bass_shelf_db = 6.0;
        let params = EqRuntimeParams::from_config(&cfg, 48000);
        assert!(
            params.effective_preamp_db <= -5.5,
            "Expected auto preamp <= -5.5 dB, got {}",
            params.effective_preamp_db
        );
    }

    #[test]
    fn parses_autoeq_equalizer_apo_text() {
        let sample = "\
Preamp: -6.4 dB
Filter 1: ON LSC Fc 105 Hz Gain 5.8 dB Q 0.70
Filter 2: ON PK Fc 214 Hz Gain -2.3 dB Q 1.15
Filter 3: OFF PK Fc 500 Hz Gain 3.0 dB Q 1.00
Filter 4: ON HSC Fc 10000 Hz Gain -1.8 dB Q 0.70
";
        let cfg = parse_autoeq_text(Some(String::from("HD 600")), sample).unwrap();
        assert_eq!(cfg.preset, "autoeq");
        assert_eq!(cfg.profile_name.as_deref(), Some("HD 600"));
        assert!((cfg.preamp_db + 6.4).abs() < 1e-4);
        assert!(!cfg.auto_preamp);
        let runtime = EqRuntimeParams::from_config(&cfg, 48000);
        assert!((runtime.effective_preamp_db + 6.4).abs() < 1e-4);
        assert_eq!(cfg.bands.len(), 4);
        assert_eq!(cfg.bands[0].filter_type, "lowShelf");
        assert!(cfg.bands[0].enabled);
        assert!(!cfg.bands[2].enabled);
        assert_eq!(cfg.bands[3].filter_type, "highShelf");
    }

    #[test]
    fn rejects_invalid_autoeq_text() {
        let err = parse_autoeq_text(None, "hello world\nPreamp: -2 dB").unwrap_err();
        assert!(err.contains("No valid"));
    }
}
