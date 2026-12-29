//! Regenerate the 13 mono Rainstrike effects with a local, seeded RNG.
use anyhow::Result;
use std::{
    f64::consts::{PI, TAU},
    path::PathBuf,
};
use susuki_foley::{audio, dsp, Audio, Noise};
const RATE: usize = 48000;
const SR: f64 = RATE as f64;
fn signal(f: impl Fn(f64) -> f64) -> Audio {
    (0..RATE).map(|i| f(i as f64 / SR)).collect()
}
fn mix(layers: &[(&[f64], f64, f64)]) -> Audio {
    let mut x = vec![0.; RATE];
    for &(samples, g, delay) in layers {
        for (v, s) in x[(delay * SR) as usize..].iter_mut().zip(samples) {
            *v += g * s
        }
    }
    x
}
fn decay(t: f64, tau: f64, attack: f64) -> f64 {
    (1. - (-t / attack).exp()) * (-t / tau).exp()
}
struct Kit(Noise);
impl Kit {
    fn noise(&mut self, lo: f64, hi: f64) -> Audio {
        let mut x: Vec<_> = (0..RATE).map(|_| self.0.normal()).collect();
        for (name, f) in [("highpass", lo), ("lowpass", hi)] {
            dsp::filter(&mut x, SR, name, f, 0., std::f64::consts::FRAC_1_SQRT_2).unwrap()
        }
        let g = SR.sqrt() / dsp::norm(&x);
        dsp::scale(&mut x, g);
        x
    }
    fn burst(&mut self, lo: f64, hi: f64, tau: f64, attack: f64) -> Audio {
        let mut x = self.noise(lo, hi);
        for (i, v) in x.iter_mut().enumerate() {
            *v *= decay(i as f64 / SR, tau, attack)
        }
        x
    }
    fn air(&mut self, length: f64, pitch: f64) -> Audio {
        let mut x = vec![0.; RATE];
        for (lo, hi, g, k, c) in [
            (140., 600., 1., 22., 0.42),
            (440., 1180., 0.63, 42., 0.52),
            (1500., 4800., 0.27, 31., 0.58),
        ] {
            let noise = self.noise(lo * pitch, hi * pitch);
            for (i, v) in x.iter_mut().enumerate() {
                let u = i as f64 / SR / length;
                if u >= 1. {
                    break;
                }
                *v += g * noise[i] * (-k * (u - c).powi(2)).exp() * (PI * u).sin().powf(1.4)
            }
        }
        x
    }
    fn cloth(&mut self) -> Audio {
        let mut x = self.burst(700., 4000., 0.05, 0.006);
        for _ in 0..9 {
            x = mix(&[
                (&x, 1., 0.),
                (
                    &self.burst(1200., 7800., 0.004, 0.0006),
                    1.,
                    self.0.range(0.003, 0.079),
                ),
            ])
        }
        x
    }
    fn strike(&mut self, s: f64, w: f64) -> Audio {
        let body = signal(|t| {
            (TAU * s * (71. * t + 171. * 0.018 * (1. - (-t / 0.018).exp()))).sin()
                * decay(t, 0.045 * w, 0.0006)
        });
        mix(&[
            (&body, 1.65, 0.),
            (&self.burst(92. * s, 340. * s, 0.043 * w, 0.002), 0.81, 0.),
            (&self.burst(390. * s, 1150. * s, 0.023, 0.0006), 0.75, 0.),
            (&self.burst(1400., 7600., 0.009, 0.0006), 0.65, 0.),
            (&self.burst(960., 4500., 0.014, 0.0006), 0.63, 0.008),
            (&self.cloth(), 0.19, 0.013),
        ])
    }
}
fn main() -> Result<()> {
    let out = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/rainstrike-foley"));
    let save = |name: &str, x: Audio, peak: f64, duration: f64| -> Result<()> {
        let dry: Vec<_> = x.iter().map(|s| s.tanh()).collect();
        let mut sig = mix(&[
            (&dry, 1., 0.),
            (&x, 0.11, 0.031),
            (&x, -0.064, 0.049),
            (&x, 0.046, 0.073),
        ]);
        dsp::filter(
            &mut sig,
            SR,
            "highpass",
            46.,
            0.,
            std::f64::consts::FRAC_1_SQRT_2,
        )?;
        sig.truncate((duration * SR).round() as usize);
        let mut lp = 0.;
        let a = 1. - (-TAU * 2100. / SR).exp();
        for v in &mut sig {
            lp += a * (*v - lp);
            *v = 0.46 * *v + 0.54 * lp
        }
        for (i, s) in sig.iter_mut().rev().take(720).enumerate() {
            *s *= i as f64 / 719.
        }
        let gain = peak / dsp::top(&sig);
        dsp::scale(&mut sig, gain);
        audio::write(
            &out.join(format!("{name}.wav")),
            &audio::wave(RATE, &sig, false),
            true,
        )
    };
    let mut k = Kit(Noise(815));
    for (name, pitch, weight, level) in [
        ("jab", 1.45, 0.78, 0.45),
        ("cross", 1.14, 1., 0.49 * 0.9),
        ("palm", 0.98, 1.3, 0.52),
        ("kick", 0.85, 1.55, 0.59 * 0.85),
    ] {
        save(name, k.strike(pitch, weight), level, 0.46)?
    }
    save(
        "block",
        mix(&[
            (&k.strike(1.7, 0.7), 0.7, 0.),
            (&k.burst(350., 620., 0.05, 0.0006), 0.4, 0.),
        ]),
        0.37,
        0.31,
    )?;
    let chime = signal(|t| {
        [
            (1060., 0.125, 0.32),
            (1610., 0.089, 0.2),
            (2844., 0.102, 0.15),
            (4270., 0.064, 0.11),
            (6100., 0.031, 0.06),
        ]
        .iter()
        .map(|&(f, d, v)| (TAU * f * t).sin() * decay(t, d, 0.0003) * v)
        .sum()
    });
    save(
        "parry",
        mix(&[
            (&k.strike(1.23, 0.7), 0.48, 0.),
            (&chime, 1., 0.),
            (&k.burst(2200., 8000., 0.013, 0.0006), 0.8, 0.),
        ]),
        0.51 * 0.75,
        0.59,
    )?;
    save("swish", mix(&[(&k.air(0.16, 1.3), 0.75, 0.)]), 0.16, 0.23)?;
    save(
        "sweep",
        mix(&[(&k.air(0.3, 0.84), 0.71, 0.), (&k.cloth(), 0.21, 0.095)]),
        0.23,
        0.41,
    )?;
    save(
        "dash",
        mix(&[
            (&k.air(0.32, 0.68), 0.52, 0.),
            (&k.cloth(), 0.17, 0.),
            (&k.burst(1900., 6800., 0.054, 0.0006), 0.22, 0.18),
        ]),
        0.22,
        0.44,
    )?;
    save(
        "grab",
        mix(&[
            (&k.strike(1.6, 0.59), 0.56, 0.),
            (&k.cloth(), 0.55, 0.),
            (&k.air(0.46, 0.78), 0.68, 0.2),
        ]),
        0.32,
        0.76,
    )?;
    let mut water = k.burst(1700., 6900., 0.086, 0.015);
    for _ in 0..27 {
        water = mix(&[
            (&water, 1., 0.),
            (
                &k.burst(2300., 7600., 0.005, 0.0006),
                1.,
                k.0.range(0.02, 0.23),
            ),
        ])
    }
    save(
        "slam",
        mix(&[
            (&k.strike(0.82, 1.64), 1., 0.),
            (&k.strike(1.2, 0.7), 0.76, 0.043),
            (&water, 0.21, 0.),
        ]),
        0.62 * 0.72,
        0.56,
    )?;
    save(
        "fall",
        mix(&[(&k.strike(0.82, 1.4), 0.66, 0.), (&water, 0.15, 0.)]),
        0.32,
        0.49,
    )?;
    let spin = signal(|t| {
        (TAU * (920. * t - 610. * t * t)).sin()
            * (TAU * 12. * t).sin().powi(2)
            * decay(t, 0.23, 0.044)
    });
    save(
        "disc",
        mix(&[
            (&k.air(0.38, 1.6), 0.35, 0.),
            (&spin, 0.52, 0.),
            (&k.air(0.28, 1.2), 0.36, 0.39),
        ]),
        0.28,
        0.78,
    )
}
