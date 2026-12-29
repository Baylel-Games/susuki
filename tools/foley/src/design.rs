//! Render, vary and audition recipes in one process with shared generation sessions.
use crate::{
    audio,
    dsp::*,
    recipe::{names, sections, Recipe},
    sources::Sources,
    Audio, Noise, MAX, RATE,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{fs, path::Path};
pub struct Stem {
    pub name: String,
    pub start: usize,
    pub samples: Audio,
}
pub struct Mix {
    pub audio: Audio,
    pub stems: Vec<Stem>,
}
impl Mix {
    pub fn tracks(&self) -> Value {
        let mut tracks = json!({});
        for s in &self.stems {
            let mut entry = audio::stats(&s.samples);
            entry["start_frame"] = json!(s.start);
            tracks[&s.name] = entry
        }
        tracks
    }
    pub fn aligned(&self, stem: &Stem) -> Audio {
        let n = self
            .stems
            .iter()
            .map(|s| s.start + s.samples.len())
            .max()
            .unwrap_or_default();
        let mut x = vec![0.; n];
        x[stem.start..stem.start + stem.samples.len()].copy_from_slice(&stem.samples);
        x
    }
}
pub fn render(
    recipe: &Recipe,
    sources: &mut Sources,
    solo: &[String],
    mute: &[String],
) -> Result<Mix> {
    let mut recipe = recipe.clone();
    recipe.resolve()?;
    for name in solo.iter().chain(mute) {
        ensure!(
            recipe.layers.iter().any(|l| &l.name == name),
            "unknown layer {name}"
        )
    }
    recipe
        .layers
        .retain(|l| (solo.is_empty() || solo.contains(&l.name)) && !mute.contains(&l.name));
    ensure!(!recipe.layers.is_empty(), "no active layers");
    for l in &recipe.layers {
        if let Some(p) = &l.file {
            ensure!(p.is_file(), "{}: missing WAV {}", l.name, p.display())
        }
    }
    let mut out = vec![];
    let mut stems = vec![];
    for l in &recipe.layers {
        let samples = (|| -> Result<Audio> {
            let dry = if let Some(p) = &l.file {
                audio::read(p)?
            } else if let Some(g) = &l.generate {
                sources.get(g)?
            } else {
                l.synth.as_ref().context("missing source")?.render()?
            };
            let mut x = apply(dry, &l.fx)?;
            if let Some(e) = &l.envelope {
                envelope(&mut x, e)?
            }
            scale(&mut x, db(l.gain_db));
            check(&x)?;
            Ok(x)
        })()
        .with_context(|| format!("layer {}", l.name))?;
        let start = frames(l.time()?)?;
        let end = start + samples.len();
        ensure!(end <= MAX, "{} exceeds 60 s", l.name);
        if end > out.len() {
            out.resize(end, 0.)
        }
        for (v, s) in out[start..].iter_mut().zip(&samples) {
            *v += s
        }
        stems.push(Stem {
            name: l.name.clone(),
            start,
            samples,
        });
    }
    Ok(Mix {
        audio: apply(out, &recipe.fx)?,
        stems,
    })
}

pub fn variations(
    recipe: &Recipe,
    count: usize,
    seed: u64,
    name: &str,
    cents: f64,
    gain: f64,
    only: &[String],
) -> Result<Vec<(String, Recipe)>> {
    ensure!((1..=64).contains(&count), "choose 1..64 takes");
    within(cents, 0., 1200.)?;
    within(gain, 0., 24.)?;
    let mut base = recipe.clone();
    base.resolve()?;
    for n in only {
        ensure!(
            base.layers.iter().any(|l| &l.name == n),
            "unknown layer {n}"
        )
    }
    let mut takes = vec![];
    for i in 1..=count {
        let mut take = recipe.clone();
        if i > 1 {
            let stream = |s: &str| {
                Noise(u64::from(crc32fast::hash(
                    format!("{seed}/{i}/{s}").as_bytes(),
                )))
            };
            let tuning = 2f64.powf(stream("/tuning").range(-cents, cents) / 1200.);
            for (l, base) in take.layers.iter_mut().zip(&base.layers) {
                if !only.is_empty() && !only.contains(&base.name) {
                    continue;
                }
                let mut rng = stream(&base.name);
                if let Some(s) = &mut l.synth {
                    if s.physical() || matches!(s.kind.as_str(), "noise" | "engine") {
                        s.seed = (rng.unit() * 2147483648.) as u64
                    }
                    if s.kind != "noise" {
                        s.start_hz *= tuning;
                        if let Some(hz) = &mut s.end_hz {
                            *hz *= tuning
                        }
                    }
                }
                l.gain_db = within(l.gain_db + rng.range(-gain, gain), -150., 60.)?
            }
        }
        takes.push((format!("{name}-{i:02}"), take))
    }
    names(takes.iter().map(|(n, _)| n.as_str()))?;
    Ok(takes)
}

/// Loudest 50 ms RMS. Silence and tail length don't bias comparisons.
pub fn level(x: &[f64]) -> f64 {
    let n = RATE / 20;
    let mut sum = 0.;
    let mut max = 0f64;
    for (i, &v) in x.iter().enumerate() {
        sum += v * v;
        if i >= n {
            sum -= x[i - n] * x[i - n]
        }
        max = max.max(sum)
    }
    (max / n as f64).sqrt()
}
pub fn audition(
    takes: &[(String, Recipe)],
    folder: &Path,
    bank: Option<&str>,
    gap_ms: f64,
    sources: &mut Sources,
) -> Result<Value> {
    ensure!(
        !takes.is_empty() && !folder.exists(),
        "provide takes and a fresh audition folder"
    );
    ensure!(
        matches!(bank, None | Some("wav" | "ogg" | "flac")),
        "invalid bank type"
    );
    names(takes.iter().map(|(n, _)| n.as_str()))?;
    let gap = frames(gap_ms)?;
    let mut length = gap * (takes.len() - 1);
    let mut target = f64::INFINITY;
    let mut mixes = vec![];
    let mut cuts = vec![];
    let mut report = json!({});
    for (name, recipe) in takes {
        let mix = render(recipe, sources, &[], &[])?.audio;
        audio::pcm(&mix)?;
        length += mix.len();
        ensure!(length <= MAX, "preview exceeds 60 seconds");
        let rms = level(&mix);
        target = target.min(db(-2.) * rms / top(&mix));
        let mut markers = recipe.markers.clone();
        if markers.is_empty() {
            markers.insert(name.clone(), 0.);
        }
        let mut warnings = vec![];
        for (cue, start, end) in sections(&markers, mix.len())? {
            let label = if markers.len() == 1 {
                name.clone()
            } else {
                format!("{name}-{cue}")
            };
            for (edge, i) in [("start", start), ("end", end - 1)] {
                if mix[i].abs() > 0.01 {
                    warnings
                        .push(json!({"cue":label,"edge":edge,"frame":i,"dbfs":dbfs(mix[i].abs())}))
                }
            }
            if bank.is_some() {
                cuts.push((label, mix[start..end].to_vec()))
            }
        }
        let mut entry = audio::stats(&mix);
        entry["edge_warnings"] = json!(warnings);
        report[name] = entry;
        mixes.push((mix, rms))
    }
    let parent = audio::parent(folder);
    fs::create_dir_all(parent)?;
    let tmp = tempfile::tempdir_in(parent)?;
    let dest = tmp.path();
    let mut preview = vec![0.; length];
    let mut start = 0;
    for ((name, recipe), (mix, rms)) in takes.iter().zip(mixes) {
        let g = target / rms;
        report[name]["preview_gain_db"] = json!(dbfs(g));
        report[name]["start_frame"] = json!(start);
        for (v, s) in preview[start..].iter_mut().zip(&mix) {
            *v = s * g
        }
        start += mix.len() + gap;
        recipe.save(&dest.join("recipes").join(format!("{name}.json")), false)?;
        audio::save(
            &dest.join("masters").join(format!("{name}.wav")),
            &mix,
            json!({}),
            4,
            false,
        )?;
    }
    if let Some(ext) = bank {
        names(cuts.iter().map(|(s, _)| s.as_str()))?;
        let (x, index) = audio::pack(cuts.iter().map(|(k, x)| (k.as_str(), x.as_slice())))?;
        audio::save(&dest.join(format!("bank.{ext}")), &x, index, 6, false)?;
    }
    audio::save(
        &dest.join("preview.wav"),
        &preview,
        json!({"takes":report}),
        4,
        false,
    )?;
    fs::rename(dest, folder)?;
    Ok(report)
}
