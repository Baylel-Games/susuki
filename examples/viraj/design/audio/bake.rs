//! Offline Viraj engine bank baker. Takes a destination WAV and optional seven-family donor WAV.
use anyhow::{ensure, Context, Result};
use std::{
    f64::consts::{PI, TAU},
    fs,
    path::PathBuf,
    process::Command,
};
use susuki_foley::{
    audio, dsp,
    fft::{transform, C},
    Audio, Noise,
};
const SR: f64 = 24000.;
const N: usize = 19200;
const RPM: [f64; 6] = [1200., 2400., 4200., 6600., 3000., 5400.];
// Recording, center in seconds, dominant spectral line and firing frequency.
type Anchor = (&'static str, f64, f64, f64);
const GROUPS: [(u8, [Anchor; 6]); 7] = [
    (
        4,
        [
            ("idle", 0.43, 42., 42.),
            ("hf", 0.82, 128., 128.),
            ("hf", 2.4, 151., 151.),
            ("hf", 4.76, 221., 221.),
            ("hf", 0.97, 130., 130.),
            ("hf", 8.26, 149., 149.),
        ],
    ),
    (
        4,
        [
            ("idle", 0.43, 42., 42.),
            ("s3", 1.64, 81., 81.),
            ("evo", 80., 318., 159.),
            ("evo", 36.15, 231., 231.),
            ("evo", 58.2, 246., 123.),
            ("evo", 73.6, 172., 172.),
        ],
    ),
    (
        4,
        [
            ("wrx", 1.03, 54., 54.),
            ("sti", 231., 93., 93.),
            ("sti", 283.7, 152., 152.),
            ("sti", 345.4, 206., 206.),
            ("sti", 27., 162., 108.),
            ("sti", 355.7, 179., 179.),
        ],
    ),
    (
        6,
        [
            ("idle", 0.43, 42., 42.),
            ("v6", 154., 108., 108.),
            ("v6", 76.25, 214., 214.),
            ("v6", 74.1, 266., 266.),
            ("v6", 124., 159., 159.),
            ("v6", 93., 221., 221.),
        ],
    ),
    (
        6,
        [
            ("idle", 0.43, 42., 42.),
            ("gt", 121., 168., 168.),
            ("gt", 127., 209., 209.),
            ("gt", 35.3, 338., 338.),
            ("gt", 122.9, 173., 173.),
            ("gt", 31.6, 313., 313.),
        ],
    ),
    (
        5,
        [
            ("rs", 337.75, 39., 39.),
            ("rs", 81., 117., 117.),
            ("rs", 51., 166., 166.),
            ("rs", 230.6, 264., 264.),
            ("rs", 412., 134., 134.),
            ("rs", 324.5, 212., 212.),
        ],
    ),
    (
        4,
        [
            ("idle", 0.43, 42., 42.),
            ("s3", 1.64, 81., 81.),
            ("s3", 32., 142., 142.),
            ("s3", 6., 166., 166.),
            ("s3", 16., 244., 122.),
            ("s3", 51., 149., 149.),
        ],
    ),
];
// Primary, secondary, share, pipe, intake, tilt, coast and reflection delay.
type Profile = (usize, usize, f64, f64, f64, f64, f64, f64);
const CARS: [Profile; 26] = [
    (3, 3, 0., 191., 1040., 3.2, -4., 4.7),   // Dart
    (1, 0, 0.24, 134., 690., -1., -6., 6.1),  // Ember
    (2, 2, 0., 97., 470., -2., -3., 8.9),     // Gale
    (1, 6, 0.45, 168., 840., 0.6, -5., 5.3),  // Arc
    (4, 3, 0.18, 228., 1240., 2.8, -3., 4.2), // Dune
    (0, 1, 0.25, 149., 512., -1.5, -4., 7.3), // Summit
    (0, 6, 0.19, 220., 1450., 4., -3., 4.1),  // North
    (5, 5, 0., 155., 830., 1.4, -2., 6.6),    // Storm
    (1, 0, 0.47, 188., 960., 1.8, -5., 4.6),  // Spark
    (0, 1, 0.51, 210., 1640., 3.4, -2., 5.5), // Cyclone
    (1, 6, 0.32, 118., 565., 1.6, -4., 7.8),  // Frost
    (3, 3, 0., 130., 620., -1.5, -2., 7.9),   // Stone
    (6, 1, 0.14, 207., 1180., 2.4, -6., 4.9), // Blaze
    (1, 6, 0.6, 157., 1070., 0., -4., 5.9),   // Wave
    (6, 0, 0.34, 146., 735., 1.6, -3., 6.7),  // Night
    (6, 1, 0.43, 126., 590., -1.7, -6., 8.1), // Sprig
    (1, 0, 0.35, 204., 820., 0.6, -5., 5.4),  // Ruby
    (6, 0, 0.21, 162., 900., -0.8, -7., 4.3), // Azure
    (1, 6, 0.22, 181., 1250., 2.1, -3., 6.9), // Ember IX
    (2, 2, 0., 140., 805., 2.6, -5., 5.1),    // Gale 06
    (6, 1, 0.33, 173., 655., 1.3, -4., 7.1),  // Flow
    (0, 6, 0.46, 132., 1110., 1.9, -4., 5.6), // Arrow
    (6, 0, 0.48, 196., 765., -1.6, -6., 4.6), // Surge
    (1, 6, 0.48, 111., 950., -0.4, -3., 7.4), // Pine
    (0, 0, 0., 244., 1730., 4.3, -2., 3.8),   // Memo, high-revving induction
    (4, 3, 0.36, 126., 688., -2.8, -5., 8.6), // Sahara, muted turbo flat six
];
fn smooth(v: &[f64], sigma: f64, wrap: bool) -> Audio {
    let r = (sigma * 4.).round() as isize;
    let weights: Vec<_> = (-r..=r)
        .map(|i| (-0.5 * (i as f64 / sigma).powi(2)).exp())
        .collect();
    let total = weights.iter().sum::<f64>();
    let n = v.len() as isize;
    (0..n)
        .map(|i| {
            (-r..=r)
                .zip(&weights)
                .map(|(k, w)| {
                    let j = if wrap {
                        (i + k).rem_euclid(n)
                    } else {
                        (i + k).clamp(0, n - 1)
                    };
                    v[j as usize] * w
                })
                .sum::<f64>()
                / total
        })
        .collect()
}
fn lerp(v: &[f64], t: f64) -> f64 {
    let t = t.clamp(0., (v.len() - 1) as f64);
    let i = t as usize;
    v[i] + (v[(i + 1).min(v.len() - 1)] - v[i]) * t.fract()
}
fn spectrum(x: &[f64]) -> Vec<C> {
    let mut y = transform(&x.iter().map(|&s| C(s, 0.)).collect::<Vec<_>>(), false);
    y.truncate(x.len() / 2 + 1);
    y
}
fn inverse(mut bins: Vec<C>) -> Audio {
    for i in (1..bins.len() - 1).rev() {
        bins.push(bins[i].conj())
    }
    transform(&bins, true).into_iter().map(|s| s.0).collect()
}
fn limit(spec: &mut [C], fraction: impl Fn(f64) -> f64) {
    let norm = spec.iter().map(|s| s.abs().powi(2)).sum::<f64>().sqrt();
    for (i, s) in spec.iter_mut().enumerate() {
        *s = *s * (fraction(i as f64 * SR / N as f64) * norm / s.abs().max(1e-12)).min(1.)
    }
}
// The tracked order is below 400 Hz. Average into 2 kHz blocks, then
// measure only nearby 0.25 Hz bins with the Goertzel recurrence.
fn track(x: &[f64], line: f64, base: f64) -> Result<Audio> {
    let width = (SR * (8. / line).max(0.093)).round() as usize;
    ensure!(x.len() > 2 * width, "recording too short");
    let mut peaks = vec![];
    for frame in (width..x.len() - width).step_by(240) {
        let segment = &x[frame - width..frame + width];
        let y: Vec<_> = segment
            .chunks(12)
            .enumerate()
            .map(|(i, b)| b.iter().sum::<f64>() * dsp::ramp(24 * i, segment.len()))
            .collect();
        let mut best = (0., line);
        for bin in (line * 0.83 * 4.).round() as usize..(line * 1.17 * 4.).round() as usize {
            let hz = bin as f64 * 0.25;
            let c = 2. * (TAU * hz / 2000.).cos();
            let (mut a, mut b) = (0., 0.);
            for s in &y {
                let t = s + c * a - b;
                b = a;
                a = t
            }
            let energy = (a * a + b * b - c * a * b) * (-30. * (hz / line - 1.).powi(2)).exp();
            if energy > best.0 {
                best = (energy, hz)
            }
        }
        peaks.push(best.1)
    }
    let f = smooth(&peaks, 2.4, false);
    Ok((0..x.len())
        .map(|i| lerp(&f, (i as f64 - width as f64) / 240.) * base / line)
        .collect())
}
fn donor((name, mid, line, base): Anchor, rpm: f64, cyl: u8) -> Result<Audio> {
    let start = (mid - 1.6).max(0.);
    let path = format!("{name}.{}", if name == "idle" { "wav" } else { "ogg" });
    let result = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &start.to_string(),
            "-i",
            &path,
            "-t",
            "3.2",
            "-ar",
            "24000",
            "-ac",
            "1",
            "-f",
            "f32le",
            "-",
        ])
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut x: Vec<_> = result
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|s| f32::from_le_bytes(*s) as f64)
        .collect();
    for _ in 0..2 {
        dsp::filter(&mut x, SR, "highpass", (base * 0.42).max(29.), 0., 0.707)?;
        dsp::filter(&mut x, SR, "lowpass", 9100., 0., 0.707)?;
        x.reverse()
    }
    let hz = rpm * cyl as f64 / 120.;
    let freq = track(&x, line, base)?;
    let mut sum = 0.;
    let phase: Vec<_> = freq
        .iter()
        .map(|f| {
            sum += f / hz;
            sum
        })
        .collect();
    let center = *phase
        .get(((mid - start) * SR) as usize)
        .context("missing anchor")?;
    let extra = 2600;
    let mut y = Vec::new();
    for i in 0..N + extra {
        let pos = (i as f64 - (N + extra) as f64 / 2. + center).rem_euclid(sum);
        let j = phase.partition_point(|&v| v < pos).min(x.len() - 1);
        let prev = if j == 0 { 0. } else { phase[j - 1] };
        y.push(lerp(&x, j as f64 - 1. + (pos - prev) / (phase[j] - prev)))
    }
    for i in 0..extra {
        let b = dsp::ramp(i, extra);
        y[i] = b * y[i] + (1. - b) * y[N + i]
    }
    y.truncate(N);
    let mut spec = spectrum(&y);
    for (i, s) in spec.iter_mut().enumerate() {
        let f = i as f64 * SR / N as f64;
        *s = *s * ((0.54 + (f / 850.).min(1.05)) * (f / 58.).min(1.).powi(2))
    }
    limit(&mut spec, |_| 0.31);
    y = inverse(spec);
    let env = smooth(&energy(&y, 240), 5., true);
    for (i, v) in y.iter_mut().enumerate() {
        *v /= (1e-8 + env[i / 240]).sqrt()
    }
    let angle = spectrum(&y)[(0.8 * hz).round() as usize].arg();
    let shift = (angle * SR / (TAU * hz)).round() as isize;
    y.rotate_right(shift.rem_euclid(N as isize) as usize);
    for v in &mut y {
        *v = (*v * 0.215).tanh()
    }
    Ok(y)
}
fn energy(x: &[f64], w: usize) -> Audio {
    x.chunks_exact(w)
        .map(|b| b.iter().map(|v| v * v).sum::<f64>() / w as f64)
        .collect()
}
// Lock half firing orders to the measured phase. Extend only the stochastic
// bed so a held accelerator doesn't repeat the same 800 ms envelope.
fn extend(spec: &[C], order: f64, rng: &mut Noise) -> Audio {
    let locked = |i: usize| {
        let f = i as f64 * SR / N as f64;
        i > 0 && (f - order * 0.5 * (f * 2. / order).round()).abs() < 0.1
    };
    let power = smooth(
        &spec
            .iter()
            .enumerate()
            .map(|(i, z)| if locked(i) { 0. } else { z.abs().powi(2) })
            .collect::<Vec<_>>(),
        2.4,
        false,
    );
    let mut out: Vec<_> = (0..=3 * N / 2)
        .map(|i| {
            let j = i / 3;
            if i % 3 == 0 && locked(j) {
                spec[j] * 3.
            } else {
                let phase = if i % 3 == 0 {
                    spec[j].arg()
                } else {
                    rng.range(-PI, PI)
                };
                C::polar((3. * lerp(&power, i as f64 / 3.)).sqrt(), phase)
            }
        })
        .collect();
    out[0] = C::default();
    let mut x = inverse(out);
    let env = smooth(&energy(&x, 120), 10., true);
    let avg = (env.iter().sum::<f64>() / env.len() as f64).sqrt();
    for (i, v) in x.iter_mut().enumerate() {
        let t = (i as f64 / 120. - 0.5).rem_euclid(env.len() as f64);
        let j = t as usize;
        let g = env[j] * (1. - t.fract()) + env[(j + 1) % env.len()] * t.fract();
        *v /= 0.37 * avg + 0.63 * (g + 1e-12).sqrt()
    }
    x
}
fn car(donors: &[Audio], (a, b, mix, pipe, intake, tilt, coast, delay): Profile) -> Audio {
    assert_eq!(GROUPS[a].0, GROUPS[b].0);
    let mut rng = Noise(719 + pipe as u64);
    let mut out = vec![];
    for (layer, rpm) in RPM.into_iter().enumerate() {
        let driven = (1..=3).contains(&layer);
        let ratio = mix * if driven { 0.68 } else { 1.12 };
        let x: Vec<_> = donors[6 * a + layer]
            .iter()
            .zip(&donors[6 * b + layer])
            .map(|(u, v)| u * (1. - ratio) + v * ratio)
            .collect();
        let mut spec = spectrum(&x);
        for (i, s) in spec.iter_mut().enumerate() {
            let f = i as f64 * SR / N as f64;
            let band = |c: f64, w: f64| (-0.5 * ((f.max(1.) / c).log2() / w).powi(2)).exp();
            let eq = 3. * band(pipe, 0.65)
                + (if driven { 2.1 } else { 0.6 }) * band(intake, 0.63)
                + tilt * 0.46 * (f.max(1.) / 740.).log2().tanh()
                - 4.2 * band(840., 0.62)
                - 5.7 * band(2400., 0.85)
                - 10. * (1. + (f / if driven { 2750. } else { 1830. }).powi(4)).log10()
                - 10. * (1. + (42. / f.max(1.)).powi(4)).log10();
            *s = *s * (C(1., 0.) + C::polar(0.105, -TAU * f * delay / 1000.)) * dsp::db(eq)
        }
        limit(&mut spec, |f| {
            let mut prev = (0., 0.48);
            for (hz, level) in [(220., 0.42), (500., 0.26), (950., 0.13), (3400., 0.06)] {
                if f <= hz {
                    return prev.1 + (level - prev.1) * (f - prev.0) / (hz - prev.0);
                }
                prev = (hz, level)
            }
            0.06
        });
        let gain = [0.148, 0.172, 0.177, 0.164, 0.152, 0.155][layer]
            * if layer >= 4 { dsp::db(coast * 0.7) } else { 1. };
        let y = extend(&spec, rpm * GROUPS[a].0 as f64 / 120., &mut rng);
        out.extend(y.iter().map(|v| (v * gain).tanh()))
    }
    out
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dst = PathBuf::from(args.next().context("output WAV required")?);
    let mut donors = vec![];
    if let Some(input) = args.next() {
        let (rate, x) = audio::decode_raw(&fs::read(input)?)?;
        ensure!(
            rate == 24000 && x.len() == 42 * N,
            "expected seven-family mono 24 kHz donor bank"
        );
        donors = x.as_chunks::<N>().0.iter().map(|v| v.to_vec()).collect();
    } else {
        for (cyl, clips) in GROUPS {
            for (clip, rpm) in clips.into_iter().zip(RPM) {
                donors.push(donor(clip, rpm, cyl)?)
            }
        }
    }
    let out: Audio = CARS
        .into_iter()
        .flat_map(|profile| car(&donors, profile))
        .collect();
    ensure!(
        out.len() == 26 * 6 * 3 * N && out.iter().all(|s| s.is_finite()),
        "invalid engine bank"
    );
    audio::write(&dst, &audio::wave(24000, &out, false), false)
}
#[test]
fn phase_locked() {
    let x: Vec<_> = (0..N).map(|i| (TAU * 80. * i as f64 / SR).sin()).collect();
    let y = inverse(spectrum(&x));
    assert!(x.iter().zip(y).all(|(a, b)| (a - b).abs() < 1e-7));
    assert!((track(&x, 80., 80.).unwrap()[N / 2] - 80.).abs() < 1.);
    let bank = car(&vec![x; 42], CARS[0]);
    assert_eq!(bank.len(), 6 * 3 * N);
    assert!(dsp::top(&bank) > 0.05)
}
