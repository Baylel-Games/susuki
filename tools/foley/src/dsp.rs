use super::{fft, synth, Audio, Noise, MAX, RATE};
use anyhow::{bail, ensure, Context, Result};
use std::f64::consts::{PI, TAU};
pub fn within(n: f64, lo: f64, hi: f64) -> Result<f64> {
    ensure!((lo..=hi).contains(&n), "{n} outside {lo}..{hi}");
    Ok(n)
}
pub fn frames(ms: f64) -> Result<usize> {
    Ok((within(ms, 0., 60000.)? * RATE as f64 / 1000.).round_ties_even() as usize)
}
pub fn check(x: &[f64]) -> Result<()> {
    ensure!(
        (1..=MAX).contains(&x.len()) && x.iter().all(|v| v.is_finite()),
        "expected 0 < duration <= 60 s of finite samples"
    );
    Ok(())
}
pub fn db(n: f64) -> f64 {
    10f64.powf(n / 20.)
}
pub fn dbfs(a: f64) -> f64 {
    (20000. * a.max(1e-9).log10()).round() / 1000.
}
pub fn top(x: &[f64]) -> f64 {
    x.iter().fold(0f64, |m, v| m.max(v.abs()))
}
pub fn norm(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>().sqrt()
}
pub fn scale(x: &mut [f64], g: f64) {
    for v in x {
        *v *= g
    }
}
pub fn peak(x: &mut [f64], target: f64) {
    scale(x, db(target) / top(x).max(1e-12))
}
pub fn ramp(i: usize, n: usize) -> f64 {
    0.5 - 0.5 * (PI * i as f64 / n.saturating_sub(1).max(1) as f64).cos()
}
pub fn fade(x: &mut [f64], a: f64, r: f64) -> Result<()> {
    for (ms, rev) in [(a, false), (r, true)] {
        let n = frames(ms)?.min(x.len());
        for i in 0..n {
            let j = if rev { x.len() - 1 - i } else { i };
            x[j] *= ramp(i, n)
        }
    }
    Ok(())
}
pub fn envelope(x: &mut [f64], points: &[[f64; 2]]) -> Result<()> {
    let mut prev = None;
    for &[ms, level] in points {
        let end = frames(ms)?;
        within(level, -150., 60.)?;
        let (start, a) = prev.unwrap_or((0, level));
        ensure!(
            prev.is_none() || end > start,
            "envelope times must increase"
        );
        for i in start..end.min(x.len()) {
            x[i] *= db(a + (level - a) * (i - start) as f64 / (end - start) as f64)
        }
        prev = Some((end, level))
    }
    let (start, g) = prev.context("empty envelope")?;
    if start < x.len() {
        scale(&mut x[start..], db(g))
    }
    Ok(())
}
/// Direct form II transposed biquad. q=1/sqrt(2) for Butterworth filters.
pub fn filter(x: &mut [f64], rate: f64, kind: &str, hz: f64, gain: f64, q: f64) -> Result<()> {
    let w = TAU * within(hz, 1., rate / 2. - 1.)? / rate;
    let a = w.sin() / (2. * within(q, 0.05, 100.)?);
    let b = -2. * w.cos();
    let g = db(within(gain, -48., 48.)? * 0.5);
    let (b0, b1, b2) = match kind {
        "eq" => (1. + a * g, b, 1. - a * g),
        "highpass" => {
            let v = (1. + w.cos()) * 0.5;
            (v, -2. * v, v)
        }
        "lowpass" => {
            let v = (1. - w.cos()) * 0.5;
            (v, 2. * v, v)
        }
        _ => bail!("unknown filter"),
    };
    let (mut d1, mut d2) = (0., 0.);
    for s in x {
        let y = (b0 * *s + d1) / (1. + a / g);
        d1 = b1 * *s - b * y + d2;
        d2 = b2 * *s - (1. - a / g) * y;
        *s = y
    }
    Ok(())
}
/// Band-limited interpolation with a symmetric window, including on downsampling.
pub fn resample(x: &[f64], ratio: f64) -> Result<Audio> {
    let n = (x.len() as f64 * ratio).ceil() as usize;
    ensure!((1..=MAX).contains(&n), "invalid resampled duration");
    if ratio == 1. {
        return Ok(x.to_vec());
    }
    let bw = ratio.min(1.);
    let radius = (16. / bw).ceil() as isize;
    Ok((0..n)
        .map(|i| {
            let p = i as f64 / ratio;
            let k = p as isize;
            let mut sum = 0.;
            for j in (k - radius + 1).max(0)..=(k + radius).min(x.len() as isize - 1) {
                let a = (p - j as f64) * PI * bw;
                let sinc = if a.abs() < 1e-12 { 1. } else { a.sin() / a };
                let window = 0.42 + 0.5 * (a / 16.).cos() + 0.08 * (a / 8.).cos();
                sum += x[j as usize] * sinc * window
            }
            sum * bw
        })
        .collect())
}
pub const EFFECTS: &[&str] = &[
    "cut(start,end=60000)",
    "trim(threshold_db=-45,pad=2)",
    "isolate(number=1,threshold_db=-24,gap=100,pad=5)",
    "fade(attack=2,release=12)",
    "gain(level_db)",
    "peak(target_db=-1)",
    "limit(ceiling_db=-1)",
    "compress(threshold_db=-18,ratio=4,attack=5,release=80)",
    "lowpass(hz)",
    "highpass(hz=30)",
    "eq(hz,level_db,q=1)",
    "reverse()",
    "pitch(semitones)",
    "drive(boost_db=9)",
    "crush(bits=8,hold=3)",
    "tremolo(hz,depth=0.5,end_hz=hz,power=1)",
    "loop(crossfade=25)",
    "delay(ms=120,feedback=0.42,repeats=4)",
    "reverb(decay=700,mix=0.18,predelay=12,damping=6000,seed=7)",
    "grains(length=1000,grain=70,per_second=35,spread=3,seed=7)",
    "resonate(hz=320,decay=180,mix=0.35,damping=0.45,hardness=0.65)",
];
pub fn parse(spec: &str) -> Result<(&str, Vec<f64>)> {
    let (name, args) = match spec.split_once('=') {
        Some((n, a)) => (
            n,
            a.split(',')
                .map(str::parse::<f64>)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        None => (spec, vec![]),
    };
    let template = EFFECTS
        .iter()
        .find_map(|s| {
            s.split_once('(')
                .filter(|(k, _)| *k == name)
                .map(|(_, a)| a.trim_end_matches(')'))
        })
        .with_context(|| format!("unknown effect {name}"))?;
    let mut values = args;
    let mut count = 0;
    for arg in template.split(',').filter(|v| !v.is_empty()) {
        if count == values.len() {
            let (_, default) = arg
                .split_once('=')
                .with_context(|| format!("missing {arg} for {name}"))?;
            values.push(if default == "hz" {
                values[0]
            } else {
                default.parse()?
            })
        }
        count += 1;
    }
    ensure!(
        values.len() == count && values.iter().all(|v| v.is_finite()),
        "invalid effect arguments: {spec}"
    );
    Ok((name, values))
}
pub fn apply(mut x: Audio, fx: &[String]) -> Result<Audio> {
    check(&x)?;
    for spec in fx {
        let (name, p) = parse(spec)?;
        x = effect(x, name, &p).with_context(|| spec.clone())?;
        check(&x).with_context(|| spec.clone())?
    }
    Ok(x)
}
fn effect(mut x: Audio, name: &str, p: &[f64]) -> Result<Audio> {
    let n = x.len();
    let integer = |v: f64, lo: f64, hi: f64| -> Result<usize> {
        ensure!(v.fract() == 0., "expected integer");
        Ok(within(v, lo, hi)? as usize)
    };
    match name {
        "cut" => {
            let l = frames(p[0])?;
            let r = frames(p[1])?.min(n);
            ensure!(l < r, "empty cut");
            x = x[l..r].to_vec()
        }
        "trim" | "isolate" => {
            let (hit, threshold, gap, pad) = if name == "trim" {
                (1, p[0], n, p[1])
            } else {
                (
                    integer(p[0], 1., MAX as f64)?,
                    p[1],
                    frames(p[2])?.max(1),
                    p[3],
                )
            };
            let threshold = top(&x) * db(within(threshold, -120., -0.01)?);
            let pad = frames(pad)?;
            let (mut first, mut last, mut k) = (0, 0, 0);
            for (i, s) in x.iter().enumerate() {
                if s.abs() > threshold {
                    if k == 0 || i > last + gap {
                        if k == hit {
                            break;
                        }
                        k += 1;
                        first = i
                    }
                    last = i;
                }
            }
            ensure!(k == hit, "no hit {hit} above threshold");
            x = x[first.saturating_sub(pad)..(last + 1 + pad).min(n)].to_vec()
        }
        "fade" => fade(&mut x, p[0], p[1])?,
        "peak" => peak(&mut x, within(p[0], -120., 0.)?),
        "gain" | "drive" => {
            scale(&mut x, db(within(p[0], -150., 60.)?));
            if name == "drive" {
                for s in &mut x {
                    *s = s.tanh()
                }
            }
        }
        "limit" => {
            let c = db(within(p[0], -120., 0.)?);
            for s in &mut x {
                *s = s.clamp(-c, c)
            }
        }
        "compress" => {
            let t = db(within(p[0], -120., 0.)?);
            let e = 1. - 1. / within(p[1], 1., 100.)?;
            let a = (-1. / frames(p[2])?.max(1) as f64).exp();
            let r = (-1. / frames(p[3])?.max(1) as f64).exp();
            let mut g = 1.;
            for v in &mut x {
                let target = (t / v.abs().max(1e-12)).powf(e).min(1.);
                g = target + (if target < g { a } else { r }) * (g - target);
                *v *= g
            }
        }
        "lowpass" | "highpass" => filter(
            &mut x,
            RATE as f64,
            name,
            p[0],
            0.,
            std::f64::consts::FRAC_1_SQRT_2,
        )?,
        "eq" => filter(&mut x, RATE as f64, name, p[0], p[1], p[2])?,
        "reverse" => x.reverse(),
        "pitch" => x = resample(&x, 2f64.powf(-within(p[0], -36., 36.)? / 12.))?,
        "crush" => {
            let scale = 2f64.powf(within(p[0], 2., 16.)? - 1.);
            for part in x.chunks_mut(integer(p[1], 1., 256.)?) {
                part.fill((part[0] * scale).round_ties_even() / scale)
            }
        }
        "tremolo" => {
            let f = within(p[0], 0., 2000.)?;
            let depth = within(p[1], 0., 1.)?;
            let df = within(p[2], 0., 2000.)? - f;
            let power = within(p[3], 0.1, 32.)?;
            for (i, v) in x.iter_mut().enumerate() {
                let t = i as f64 / RATE as f64;
                let phase = TAU * t * (f + df * 0.5 * i as f64 / n as f64);
                *v *= 1. - depth * (1. - (0.5 + 0.5 * phase.cos()).powf(power))
            }
        }
        "loop" => {
            let k = frames(p[0])?;
            ensure!(k >= 2 && 2 * k <= n, "crossfade must fit twice");
            for i in 0..k {
                let b = ramp(i, k);
                x[i] = x[n - k + i] * (1. - b) + x[i] * b
            }
            x.truncate(n - k)
        }
        "delay" => {
            let d = frames(p[0])?;
            let f = within(p[1], -1., 1.)?;
            let c = integer(p[2], 1., 32.)?;
            ensure!(d > 0 && n + c * d <= MAX, "invalid delay length");
            let dry = x.clone();
            x.resize(n + c * d, 0.);
            for k in 1..=c {
                let g = f.powi(k as i32);
                for (v, s) in x[k * d..].iter_mut().zip(&dry) {
                    *v += s * g
                }
            }
        }
        "reverb" | "resonate" => {
            let room = name == "reverb";
            let size = frames(p[if room { 0 } else { 1 }])?;
            let start = if room { frames(p[2])? } else { 0 };
            ensure!(
                size >= 2 && n + start + size - 1 <= MAX,
                "invalid impulse duration"
            );
            let mix = within(p[if room { 1 } else { 2 }], 0., 1.)?;
            let mut ir = if room {
                let mut rng = Noise(p[4] as u64);
                let noise: Vec<_> = (0..size).map(|_| rng.normal()).collect();
                let mut ir = noise.clone();
                filter(
                    &mut ir,
                    RATE as f64,
                    "lowpass",
                    p[3],
                    0.,
                    std::f64::consts::FRAC_1_SQRT_2,
                )?;
                for (i, v) in ir.iter_mut().enumerate() {
                    let t = i as f64 / (size - 1) as f64;
                    *v = (*v + noise[i] * (-14. * t).exp()) * (-6.908 * t).exp()
                }
                ir
            } else {
                synth::body(size, p[0], p[3], p[4], synth::MODES)?
            };
            let gain = mix / norm(&ir).max(1e-12);
            scale(&mut ir, gain);
            let wet = fft::convolve(&x, &ir);
            scale(&mut x, 1. - mix);
            x.resize(start + wet.len(), 0.);
            for (v, w) in x[start..].iter_mut().zip(wet) {
                *v += w
            }
        }
        "grains" => {
            let len = frames(p[0])?;
            let size = frames(p[1])?;
            ensure!(
                size >= 4 && size <= n.min(RATE) && len > 0,
                "invalid grain size"
            );
            let count = (p[0] * within(p[2], 0.1, 200.)? / 1000.).round().max(1.) as usize;
            let spread = within(p[3], 0., 12.)?;
            let mut rng = Noise(p[4] as u64);
            let mut out = vec![0.; len];
            for i in 0..count {
                let dst = ((i as f64 + rng.unit() * 0.75) * len as f64 / count as f64) as usize;
                let speed = 2f64
                    .powf(rng.range(-spread, spread) / 12.)
                    .min((n - 1) as f64 / (size - 1) as f64);
                let offset = rng.unit() * ((n - 1) as f64 - speed * (size - 1) as f64).max(0.);
                let amp = rng.range(0.4, 1.);
                for j in 0..size.min(len - dst) {
                    let pos = offset + j as f64 * speed;
                    let lo = (pos as usize).min(n - 1);
                    out[dst + j] += (x[lo] + (x[(lo + 1).min(n - 1)] - x[lo]) * pos.fract())
                        * amp
                        * ramp(2 * j, size)
                }
            }
            x = out
        }
        _ => bail!("unknown effect {name}"),
    }
    Ok(x)
}
