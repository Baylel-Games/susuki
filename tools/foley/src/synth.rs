use super::{dsp::*, Audio, Noise, RATE};
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
pub const MODES: &[f64] = &[1., 2.71, 5.32, 8.86, 13.34, 18.65];
const SR: f64 = RATE as f64;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Synth {
    pub kind: String,
    pub ms: f64,
    #[serde(default = "hz")]
    pub start_hz: f64,
    #[serde(default = "seed")]
    pub seed: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_hz: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ratio: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_index: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stiffness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hardness: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub damping: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub density: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grain: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<f64>>,
}
fn hz() -> f64 {
    440.
}
fn seed() -> u64 {
    7
}
pub fn body(n: usize, hz: f64, damping: f64, hardness: f64, modes: &[f64]) -> Result<Audio> {
    within(hz, 20., 18000.)?;
    within(damping, 0., 1.)?;
    within(hardness, 0., 1.)?;
    ensure!((1..=32).contains(&modes.len()), "expected 1..32 modes");
    let mut out = vec![0.; n];
    for &ratio in modes {
        let freq = hz * within(ratio, 0.05, 100.)?;
        if freq > 21000. {
            continue;
        }
        let weight = ratio.powf(-1.6 + 1.32 * hardness);
        let loss = 6.908 * (1. + damping * ratio * 0.55) / n as f64;
        for (i, v) in out.iter_mut().enumerate() {
            *v += weight * (-loss * i as f64).exp() * (TAU * freq * i as f64 / SR).sin()
        }
    }
    ensure!(top(&out) > 0., "no audible modes");
    Ok(out)
}
impl Synth {
    pub fn physical(&self) -> bool {
        matches!(self.kind.as_str(), "string" | "impact" | "texture")
    }
    pub fn validate(&self) -> Result<()> {
        let k = self.kind.as_str();
        ensure!(
            self.physical() || matches!(k, "sine" | "fm" | "engine" | "noise"),
            "unknown synth {k}"
        );
        within(self.ms, if self.physical() { 1. } else { 0.1 }, 60000.)?;
        let (a, b) = if self.physical() {
            (20., 18000.)
        } else {
            (1., 21000.)
        };
        let f = within(self.start_hz, a, b)?;
        let end = within(self.end_hz.unwrap_or(f), a, b)?;
        ensure!(self.seed < 1 << 63, "seed out of range");
        for (opt, valid, lo, hi) in [
            (self.ratio, k == "fm", 0.01, 20.),
            (self.index, k == "fm", 0., 24.),
            (self.end_index, k == "fm", 0., 24.),
            (self.position, k == "string", 0.01, 0.99),
            (self.stiffness, k == "string", 0., 0.02),
            (self.hardness, k == "string" || k == "impact", 0., 1.),
            (self.damping, k == "string" || k == "impact", 0., 1.),
            (self.density, k == "texture", 1., 2000.),
            (self.grain, k == "texture", 0.5, 120.),
            (self.spread, k == "texture", 0., 36.),
        ] {
            if let Some(v) = opt {
                ensure!(valid, "unsupported {k} control");
                within(v, lo, hi)?;
            }
        }
        if k == "impact" {
            ensure!(f == end, "impact needs one fixed hz")
        }
        if let Some(m) = &self.modes {
            ensure!(
                k == "impact"
                    && (1..=32).contains(&m.len())
                    && m.iter().all(|v| (0.05..=100.).contains(v))
                    && m.iter().any(|r| r * f <= 21000.),
                "invalid modes"
            )
        }
        if k == "fm" {
            let max = self.index.unwrap_or(2.).max(self.end_index.unwrap_or(0.));
            ensure!(
                f.max(end) * (1. + self.ratio.unwrap_or(2.) * (1. + max)) <= 2. * SR,
                "FM sidebands too high"
            )
        }
        Ok(())
    }
    pub fn render(&self) -> Result<Audio> {
        self.validate()?;
        let n = frames(self.ms)?;
        let mut rng = Noise(self.seed);
        let f = self.start_hz;
        let end = self.end_hz.unwrap_or(f);
        let hardness = self.hardness.unwrap_or(0.65);
        let mut x = vec![0.; n];
        match self.kind.as_str() {
            "impact" => {
                let ir = body(
                    n,
                    f,
                    self.damping.unwrap_or(0.45),
                    hardness,
                    self.modes.as_deref().unwrap_or(MODES),
                )?;
                let w = frames(0.24 + 3.8 * (1. - hardness).powi(2))?.min(n);
                let mut pulse: Vec<_> = (0..w)
                    .map(|i| ramp(2 * (i + 1), w + 2) * (1. + 0.6 * rng.normal()))
                    .collect();
                let g = 1. / norm(&pulse);
                scale(&mut pulse, g);
                for (i, &p) in pulse.iter().enumerate() {
                    for (v, s) in x[i..].iter_mut().zip(&ir) {
                        *v += s * p
                    }
                    x[i] += p * hardness * 1.5
                }
            }
            "string" => {
                let position = self.position.unwrap_or(0.18);
                let stiffness = self.stiffness.unwrap_or(0.0003);
                let tau = 0.045f64.min(0.1 * n as f64 / SR);
                let cycles: Vec<_> = (0..n)
                    .map(|i| {
                        let t = i as f64 / SR;
                        end * t - (f - end) * tau * (-t / tau).exp_m1()
                    })
                    .collect();
                for k in 1..=64 {
                    let k = k as f64;
                    let ratio = k * ((1. + stiffness * k * k) / (1. + stiffness)).sqrt();
                    if ratio * f.max(end) > 21000. {
                        break;
                    }
                    let weight = (PI * k * position).sin() / k.powf(1.9 - 1.28 * hardness);
                    let phase = rng.range(-0.45, 0.45);
                    let loss = 6.908
                        * (1. + self.damping.unwrap_or(0.35) * (k - 1.).powf(1.18) * 0.38)
                        / n as f64;
                    for (i, v) in x.iter_mut().take((14. / loss) as usize + 1).enumerate() {
                        *v += weight
                            * (TAU * ratio * cycles[i] + phase).sin()
                            * (-loss * i as f64).exp();
                    }
                }
            }
            "texture" => {
                let w = frames(self.grain.unwrap_or(14.))?;
                let spread = self.spread.unwrap_or(6.);
                let count = (self.density.unwrap_or(260.) * (n + w) as f64 / SR)
                    .round()
                    .max(1.) as usize;
                let window: Vec<_> = (0..w).map(|i| ramp(2 * i, w)).collect();
                for i in 0..count {
                    let start = if i == 0 {
                        0
                    } else {
                        (rng.unit() * (n + w - 1) as f64) as isize + 1 - w as isize
                    };
                    let hz = (f
                        * (end / f).powf(start.max(0) as f64 / n as f64)
                        * 2f64.powf(rng.range(-spread, spread) / 12.))
                    .min(19000.);
                    let phase = rng.unit() * TAU;
                    let gain = rng.range(0.15, 1.);
                    for j in (-start).max(0) as usize..w.min((n as isize - start) as usize) {
                        x[(start + j as isize) as usize] +=
                            (TAU * hz / SR * j as f64 + phase).sin() * window[j] * gain
                    }
                }
            }
            "noise" => return Ok((0..n).map(|_| rng.range(-1., 1.)).collect()),
            "sine" | "engine" | "fm" => {
                let factor = if self.kind == "fm" { 4 } else { 1 };
                let m = n * factor;
                let index = self.index.unwrap_or(2.);
                let mut phase = 0.;
                if self.kind == "engine" {
                    for v in &mut x {
                        *v = rng.normal()
                    }
                    filter(
                        &mut x,
                        SR,
                        "lowpass",
                        1500.,
                        0.,
                        std::f64::consts::FRAC_1_SQRT_2,
                    )?
                }
                x.resize(m, 0.);
                for (i, s) in x.iter_mut().enumerate() {
                    let t = i as f64 / (m - 1) as f64;
                    phase += f * (end / f).powf(t) * TAU / (SR * factor as f64);
                    *s = match self.kind.as_str() {
                        "sine" => phase.sin(),
                        "fm" => {
                            let depth = index + (self.end_index.unwrap_or(index) - index) * t;
                            (phase + depth * (phase * self.ratio.unwrap_or(2.)).sin()).sin()
                        }
                        _ => {
                            let pulse = (1..=12)
                                .map(|h| {
                                    let h = h as f64;
                                    (h * phase + 0.3 * h).sin() / h.powf(0.8)
                                })
                                .sum::<f64>();
                            0.4 * pulse
                                + 0.15 * (phase * 0.5).sin()
                                + 0.25 * *s * (1. + phase.cos())
                        }
                    }
                }
                return if factor == 4 {
                    resample(&x, 0.25)
                } else {
                    Ok(x)
                };
            }
            k => bail!("unknown synth {k}"),
        }
        fade(&mut x, 0.12f64.min(self.ms / 8.), 8f64.min(self.ms / 4.))?;
        peak(&mut x, -1.);
        Ok(x)
    }
}
