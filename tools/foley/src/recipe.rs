//! Shared JSON and inline recipe compiler. Placement and envelopes use local milliseconds.
use crate::{audio, dsp::*, sources::Generate, synth::Synth, MAX};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub type Markers = BTreeMap<String, f64>;
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub fx: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub markers: Markers,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Position {
    Ms(f64),
    Anchor(String),
}
impl Default for Position {
    fn default() -> Self {
        Self::Ms(0.)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub at: Position,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub fx: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synth: Option<Synth>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generate: Option<Generate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Vec<[f64; 2]>>,
}
pub fn names<'a>(list: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    for name in list {
        let key = name.to_ascii_uppercase();
        let device = matches!(key.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (key.starts_with("COM") || key.starts_with("LPT"))
                && key.len() == 4
                && matches!(key.as_bytes()[3], b'1'..=b'9');
        ensure!(
            !device
                && (1..=63).contains(&name.len())
                && name.as_bytes()[0].is_ascii_alphanumeric()
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
            "invalid portable name {name}"
        );
        ensure!(seen.insert(key), "duplicate name {name}");
    }
    Ok(())
}

pub fn sections(marks: &Markers, len: usize) -> Result<Vec<(&str, usize, usize)>> {
    names(marks.keys().map(String::as_str))?;
    let mut s = marks
        .iter()
        .map(|(k, &ms)| Ok((frames(ms)?, k.as_str())))
        .collect::<Result<Vec<_>>>()?;
    s.sort_unstable();
    ensure!(
        s.first().is_some_and(|p| p.0 == 0),
        "markers must start at zero"
    );
    s.iter()
        .enumerate()
        .map(|(i, &(a, k))| {
            let b = s.get(i + 1).map_or(len, |p| p.0);
            ensure!(a < b, "markers must use distinct frames inside the mix");
            Ok((k, a, b))
        })
        .collect()
}
impl Layer {
    pub fn time(&self) -> Result<f64> {
        match self.at {
            Position::Ms(t) => Ok(t),
            _ => bail!("unresolved position"),
        }
    }
    pub fn source(&self) -> String {
        if let Some(p) = &self.file {
            p.display().to_string()
        } else if let Some(s) = &self.synth {
            s.kind.clone()
        } else {
            self.generate
                .as_ref()
                .map(|g| g.kind.clone())
                .unwrap_or_default()
        }
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.file.is_some() as u8 + self.synth.is_some() as u8 + self.generate.is_some() as u8
                == 1,
            "expected one source"
        );
        if let Some(path) = &self.file {
            ensure!(!path.as_os_str().is_empty(), "empty source path")
        }
        if let Some(s) = &self.synth {
            s.validate()?
        }
        if let Some(g) = &self.generate {
            g.validate()?
        }
        within(self.gain_db, -150., 60.)?;
        if let Some(e) = &self.envelope {
            envelope(&mut [], e)?
        }
        for fx in &self.fx {
            parse(fx)?;
        }
        Ok(())
    }
}
pub fn layer(words: &[&str]) -> Result<Layer> {
    let [name, kind, rest @ ..] = words else {
        bail!("--layer needs NAME SOURCE")
    };
    names([*name])?;
    let mut l = Layer {
        name: name.to_string(),
        ..Default::default()
    };
    let mut args = rest.iter().copied();
    let external = matches!(*kind, "wav" | "tiny" | "speech");
    let mut src = json!({"kind":kind});
    if external {
        let s = args
            .next()
            .filter(|s| !s.trim().is_empty())
            .context("expected file or prompt")?;
        if *kind == "wav" {
            l.file = Some(audio::absolute(Path::new(s))?)
        } else {
            src["text"] = json!(s)
        }
    }
    let mut seen = HashSet::new();
    let mut ms = None;
    for token in args {
        let (k, v) = token.split_once('=').unwrap_or((token, ""));
        if !matches!(
            k,
            "at" | "db"
                | "ms"
                | "hz"
                | "seed"
                | "voice"
                | "ratio"
                | "index"
                | "end_index"
                | "position"
                | "damping"
                | "hardness"
                | "stiffness"
                | "density"
                | "grain"
                | "spread"
                | "modes"
        ) {
            l.fx.push(token.into());
            continue;
        }
        ensure!(seen.insert(k) && !v.is_empty(), "expected one {k}=VALUE");
        let num = |s: &str| -> Result<f64> {
            let t = s.parse::<f64>()?;
            ensure!(t.is_finite(), "non-finite {k}");
            Ok(t)
        };
        match k {
            "at" => l.at = Position::Anchor(v.into()),
            "db" => l.gain_db = num(v)?,
            "ms" => ms = Some(within(num(v)?, 0.1, 60000.)?),
            "hz" if !external && *kind != "noise" => {
                if let Some((a, b)) = v.split_once(':') {
                    ensure!(*kind != "impact", "impact requires a fixed hz");
                    src["start_hz"] = json!(num(a)?);
                    src["end_hz"] = json!(num(b)?)
                } else {
                    src["start_hz"] = json!(num(v)?)
                }
            }
            "seed" if !matches!(*kind, "wav" | "sine" | "fm") => src[k] = json!(v.parse::<u64>()?),
            "voice" if *kind == "speech" => src[k] = json!(v),
            "modes" if *kind == "impact" => {
                src[k] = json!(v.split(',').map(num).collect::<Result<Vec<_>>>()?)
            }
            "hz" | "seed" | "modes" | "voice" => bail!("unsupported {kind} control {k}"),
            _ if !external => src[k] = json!(num(v)?),
            _ => bail!("unsupported {kind} control {k}"),
        }
    }
    if external {
        if *kind != "wav" {
            l.generate = Some(serde_json::from_value(src)?);
            if !l
                .fx
                .iter()
                .any(|s| matches!(s.split('=').next(), Some("trim" | "cut" | "isolate")))
            {
                l.fx.insert(0, "trim=-35,3".into())
            }
        }
        if let Some(t) = ms {
            l.fx.extend([
                format!("cut=0,{t}"),
                format!("fade=0,{}", (t * 0.25).min(15.)),
            ])
        }
    } else {
        let t = ms.unwrap_or(250.);
        src["ms"] = json!(t);
        if src.get("seed").is_none() {
            src["seed"] = json!(crc32fast::hash(name.as_bytes()))
        }
        let synth: Synth = serde_json::from_value(src)?;
        if !synth.physical() && !l.fx.iter().any(|s| s == "fade" || s.starts_with("fade=")) {
            l.fx.insert(0, format!("fade={},{}", (t * 0.1).min(1.), t * 0.8))
        }
        l.synth = Some(synth)
    }
    l.validate()?;
    Ok(l)
}
impl Recipe {
    pub fn load(data: &str, root: &Path) -> Result<Self> {
        let mut recipe: Self = serde_json::from_str(data.trim_start_matches('\u{feff}'))?;
        for l in &mut recipe.layers {
            if let Some(p) = &mut l.file {
                *p = audio::absolute(&root.join(&*p))?
            }
        }
        Ok(recipe)
    }
    pub fn read(path: &Path) -> Result<Self> {
        Self::load(&fs::read_to_string(path)?, audio::parent(path))
    }
    pub fn save(&self, path: &Path, force: bool) -> Result<()> {
        let mut r = self.clone();
        for l in &mut r.layers {
            if let Some(p) = &mut l.file {
                *p = audio::relative(p, audio::parent(path))?
                    .to_string_lossy()
                    .replace('\\', "/")
                    .into()
            }
        }
        audio::write(path, &serde_json::to_vec_pretty(&r)?, force)
    }
    pub fn resolve(&mut self) -> Result<()> {
        ensure!(!self.layers.is_empty(), "supply a recipe or a layer");
        if !self.markers.is_empty() {
            sections(&self.markers, MAX)?;
        }
        for fx in &self.fx {
            parse(fx)?;
        }
        for (i, l) in self.layers.iter_mut().enumerate() {
            if l.name.is_empty() {
                l.name = format!("layer-{:02}", i + 1)
            }
            l.validate().with_context(|| format!("layer {}", l.name))?;
            let ms = match &l.at {
                Position::Ms(t) => *t,
                Position::Anchor(a) => {
                    let (key, d) = a.split_once('+').unwrap_or((a, "0"));
                    if let Some(&v) = self.markers.get(key) {
                        v + d.parse::<f64>()?
                    } else {
                        a.parse().with_context(|| format!("unknown position {a}"))?
                    }
                }
            };
            l.at = Position::Ms(within(ms, 0., 60000.)?)
        }
        names(self.layers.iter().map(|l| l.name.as_str()))
    }
    pub fn retime(&mut self, section: &str, ms: f64) -> Result<()> {
        self.resolve()?;
        within(ms, 1., 60000.)?;
        let start = *self.markers.get(section).context("unknown section")?;
        let stop = self
            .markers
            .values()
            .copied()
            .filter(|&t| t > start)
            .min_by(f64::total_cmp)
            .context("duration needs a following marker")?;
        let delta = ms - (stop - start);
        let ratio = ms / (stop - start);
        for v in self.markers.values_mut() {
            if *v >= stop {
                *v += delta
            }
        }
        for l in &mut self.layers {
            let t = l.time()?;
            if t >= stop {
                l.at = Position::Ms(t + delta);
                continue;
            }
            if t < start {
                continue;
            }
            let at = start + (t - start) * ratio;
            l.at = Position::Ms(at);
            if let Some(s) = &mut l.synth {
                s.ms *= ratio;
                if let Some(e) = &mut l.envelope {
                    for p in e {
                        p[0] *= ratio
                    }
                }
                for f in &mut l.fx {
                    if let Some(args) = f.strip_prefix("fade=") {
                        let vals = args
                            .split(',')
                            .map(|s| Ok((s.parse::<f64>()? * ratio).to_string()))
                            .collect::<Result<Vec<_>>>()?;
                        *f = format!("fade={}", vals.join(","))
                    }
                }
                if ratio < 1.
                    && l.fx.iter().any(|s| {
                        matches!(s.split('=').next(), Some("delay" | "reverb" | "resonate"))
                    })
                {
                    let remaining = start + ms - at;
                    l.fx.extend([
                        format!("cut=0,{remaining}"),
                        format!("fade=0,{}", (remaining * 0.25).min(30.)),
                    ])
                }
            }
        }
        self.resolve()
    }
    pub fn describe(&self) -> Result<Value> {
        let mut result = json!({"markers_ms":self.markers,"layers":{}});
        for l in &self.layers {
            result["layers"][&l.name] =
                json!({"at_ms":l.time()?,"gain_db":l.gain_db,"source":l.source()})
        }
        Ok(result)
    }
}
