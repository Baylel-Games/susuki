//! WAV I/O, protected destinations and the Susuki bank format.
use super::{dsp::*, Audio, MAX, RATE};
use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

pub fn read(path: &Path) -> Result<Audio> {
    ensure!(path.metadata()?.len() < 512 * 1024 * 1024, "oversized WAV");
    decode(&fs::read(path)?).with_context(|| path.display().to_string())
}
pub fn decode(bytes: &[u8]) -> Result<Audio> {
    let (rate, x) = decode_raw(bytes)?;
    ensure!(x.len() <= 60 * rate, "clip exceeds 60 s");
    resample(&x, RATE as f64 / rate as f64)
}
pub fn decode_raw(bytes: &[u8]) -> Result<(usize, Audio)> {
    ensure!(
        bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE"),
        "expected RIFF WAV"
    );
    let mut pos = 12;
    let mut fmt = None;
    let mut data = None;
    while let Some(h) = bytes.get(pos..pos + 8) {
        let size = u32::from_le_bytes(h[4..8].try_into()?) as usize;
        pos += 8;
        let b = bytes.get(pos..pos + size).context("truncated WAV chunk")?;
        match &h[..4] {
            b"fmt " => fmt = Some(b),
            b"data" => data = Some(b),
            _ => {}
        }
        pos += size + size % 2;
    }
    let f = fmt.context("missing WAV format")?;
    let data = data.context("missing WAV samples")?;
    ensure!(f.len() >= 16, "truncated WAV format");
    let word = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]) as usize;
    let format = if word(0) == 65534 && f.len() >= 40 {
        word(24)
    } else {
        word(0)
    };
    let rate = u32::from_le_bytes(f[4..8].try_into()?) as usize;
    let (ch, bits) = (word(2), word(14));
    ensure!(
        (1000..=384000).contains(&rate)
            && (1..=64).contains(&ch)
            && matches!((format, bits), (1, 8 | 16 | 24 | 32) | (3, 32 | 64)),
        "unsupported WAV format"
    );
    let width = bits / 8;
    ensure!(
        word(12) == ch * width && !data.is_empty() && data.len() % (width * ch) == 0,
        "invalid WAV length"
    );
    let mut x = Vec::with_capacity(data.len() / (width * ch));
    for frame in data.chunks_exact(width * ch) {
        let mut v = 0.;
        for s in frame.chunks_exact(width) {
            v += match (format, bits) {
                (1, 8) => (s[0] as f64 - 128.) / 128.,
                (1, 16) => i16::from_le_bytes(s.try_into()?) as f64 / 32768.,
                (1, 24) => i32::from_le_bytes([0, s[0], s[1], s[2]]) as f64 / 2147483648.,
                (1, 32) => i32::from_le_bytes(s.try_into()?) as f64 / 2147483648.,
                (3, 32) => f32::from_le_bytes(s.try_into()?) as f64,
                _ => f64::from_le_bytes(s.try_into()?),
            }
        }
        ensure!(v.is_finite(), "non-finite sample");
        x.push(v / ch as f64)
    }
    Ok((rate, x))
}
pub fn pcm(x: &[f64]) -> Result<Vec<i16>> {
    check(x)?;
    let t = top(x);
    ensure!(
        t >= 1. / 32767.,
        "silent result, check the source, cut range and gain"
    );
    ensure!(
        t <= 1.,
        "peak {} dBFS would clip. End with peak=-1 or limit=-1",
        dbfs(t)
    );
    Ok(x.iter()
        .map(|s| (s * 32768.).round_ties_even() as i16)
        .collect())
}
pub fn wave(rate: usize, x: &[f64], float: bool) -> Vec<u8> {
    let width = if float { 4u16 } else { 2 };
    let size = x.len() as u32 * width as u32;
    let mut b = Vec::with_capacity(size as usize + 44);
    b.extend(b"RIFF");
    b.extend((size + 36).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(if float { 3u16 } else { 1 }.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend((rate as u32).to_le_bytes());
    b.extend((rate as u32 * width as u32).to_le_bytes());
    b.extend(width.to_le_bytes());
    b.extend((8 * width).to_le_bytes());
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    for &v in x {
        if float {
            b.extend((v as f32).to_le_bytes())
        } else {
            b.extend(((v * 32768.).round_ties_even() as i16).to_le_bytes())
        }
    }
    b
}
pub fn stats(x: &[f64]) -> Value {
    let t = top(x);
    let onset = x.iter().position(|v| v.abs() > t * 0.01);
    let time = |n: usize| (n as f64 * 1e6 / RATE as f64).round() / 1000.;
    json!({"rate":RATE,"frames":x.len(),"duration_ms":time(x.len()),"peak_dbfs":dbfs(t),
 "rms_dbfs":dbfs(norm(x)/(x.len() as f64).sqrt()),"dc":x.iter().sum::<f64>()/x.len() as f64,
 "full_scale":x.iter().filter(|v|v.abs()>=1.).count(),"onset_frame":onset,"onset_ms":onset.map(time)})
}
pub fn index(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".json");
    p.into()
}
pub fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}
pub fn absolute(path: &Path) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for c in std::path::absolute(path)?.components() {
        if c == std::path::Component::ParentDir {
            out.pop();
        } else {
            out.push(c)
        }
        if out.is_symlink() {
            out = out.canonicalize()?
        }
    }
    Ok(out)
}
pub fn relative(path: &Path, from: &Path) -> Result<PathBuf> {
    let path = absolute(path)?;
    let base = absolute(from)?;
    let n = path
        .components()
        .zip(base.components())
        .take_while(|(a, b)| a == b)
        .count();
    if n == 0 {
        return Ok(path);
    }
    let mut rel = PathBuf::new();
    for _ in base.components().skip(n) {
        rel.push("..")
    }
    rel.extend(path.components().skip(n));
    Ok(rel)
}
fn key(p: &Path) -> Result<PathBuf> {
    let p = absolute(p)?;
    #[cfg(windows)]
    let p = PathBuf::from(
        p.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase(),
    );
    Ok(p)
}
/// Check all inputs, outputs, sidecars and stems before touching any destination.
#[derive(Default)]
pub struct Outputs {
    reserved: HashSet<PathBuf>,
    pub force: bool,
}
impl Outputs {
    pub fn protect(&mut self, path: &Path) -> Result<()> {
        self.reserved.insert(key(path)?);
        Ok(())
    }
    pub fn reserve(&mut self, path: &Path) -> Result<()> {
        ensure!(
            self.reserved.insert(key(path)?),
            "would overwrite input or another output: {}",
            path.display()
        );
        ensure!(
            !path.is_symlink() && (!path.exists() || self.force && path.is_file()),
            "{} exists, choose another name or --force",
            path.display()
        );
        Ok(())
    }
    pub fn audio(&mut self, path: &Path) -> Result<()> {
        ensure!(
            matches!(
                path.extension().and_then(|x| x.to_str()),
                Some("wav" | "flac" | "ogg")
            ),
            "choose .wav, .ogg or .flac"
        );
        self.reserve(path)?;
        self.reserve(&index(path))
    }
}
pub fn write(path: &Path, bytes: &[u8], force: bool) -> Result<()> {
    let dir = parent(path);
    fs::create_dir_all(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(bytes)?;
    if force {
        f.persist(path)?;
    } else {
        f.persist_noclobber(path)?;
    }
    Ok(())
}
pub fn save(path: &Path, x: &[f64], mut info: Value, quality: u8, force: bool) -> Result<Value> {
    let samples = pcm(x)?;
    let quantized: Vec<_> = samples.iter().map(|&s| s as f64 / 32768.).collect();
    info["format"] = json!(1);
    info["pcm"] = stats(&quantized);
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default();
    let bytes = match ext {
        "wav" => wave(RATE, x, false),
        "ogg" | "flac" => {
            let tmp = tempfile::tempdir()?;
            let wav = tmp.path().join("input.wav");
            let output = tmp.path().join(format!("out.{ext}"));
            fs::write(&wav, wave(RATE, x, false))?;
            let mut cmd = Command::new("ffmpeg");
            cmd.args(["-nostdin", "-v", "error", "-i"]).arg(wav);
            if ext == "ogg" {
                info["vorbis_quality"] = json!(quality);
                cmd.args(["-c:a", "libvorbis", "-q:a", &quality.to_string()]);
            } else {
                cmd.args([
                    "-c:a",
                    "flac",
                    "-compression_level",
                    "8",
                    "-metadata_header_padding",
                    "0",
                ]);
            }
            let result = cmd
                .arg(&output)
                .output()
                .context("compressed export requires FFmpeg on PATH, or use .wav")?;
            ensure!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            fs::read(output)?
        }
        _ => bail!("unsupported export format"),
    };
    info["bytes"] = json!(bytes.len());
    write(path, &bytes, force)?;
    write(&index(path), &serde_json::to_vec_pretty(&info)?, force)?;
    info["path"] = json!(path);
    Ok(info)
}
pub fn pack<'a>(items: impl IntoIterator<Item = (&'a str, &'a [f64])>) -> Result<(Audio, Value)> {
    let mut data = vec![0.; 2048];
    let mut clips = json!({});
    let mut names = HashSet::new();
    for (name, x) in items {
        ensure!(
            !name.is_empty() && names.insert(name.to_ascii_lowercase()),
            "empty or duplicate clip {name}"
        );
        ensure!(
            data.len() + x.len() + 2048 <= MAX,
            "bank exceeds 60 seconds"
        );
        pcm(x)?;
        clips[name] = json!([data.len(), x.len()]);
        data.extend_from_slice(x);
        data.resize(data.len() + 2048, 0.)
    }
    ensure!(!names.is_empty(), "no clips");
    Ok((data, json!({"rate":RATE,"clips":clips})))
}
