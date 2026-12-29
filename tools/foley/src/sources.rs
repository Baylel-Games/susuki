//! Deferred CPU generation. A dry cache hit never loads a runtime.
use super::{
    audio, dsp,
    tiny::{TinyAudio, REVISION},
    Audio,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Generate {
    pub kind: String,
    pub text: String,
    #[serde(default = "seed")]
    pub seed: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
}
fn seed() -> u64 {
    7
}
impl Generate {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.kind.as_str(), "tiny" | "speech")
                && !self.text.trim().is_empty()
                && self.seed < 1 << 63,
            "expected tiny or speech, nonempty prompt, seed below 2^63"
        );
        if let Some(v) = &self.voice {
            ensure!(
                self.kind == "speech" && !v.is_empty() && !v.starts_with('-'),
                "invalid speech voice"
            )
        }
        Ok(())
    }
}
pub struct Sources {
    pub model_dir: Option<PathBuf>,
    pub cache: PathBuf,
    pub hits: usize,
    pub renders: usize,
    model: Option<TinyAudio>,
}
impl Default for Sources {
    fn default() -> Self {
        Self::new(None, "out/foley-cache".into())
    }
}
impl Sources {
    pub fn new(model_dir: Option<PathBuf>, cache: PathBuf) -> Self {
        Self {
            model_dir,
            cache,
            hits: 0,
            renders: 0,
            model: None,
        }
    }
    pub fn render(&mut self, source: &Generate) -> Result<Audio> {
        source.validate()?;
        if source.kind == "speech" {
            return speech(&source.text, source.voice.as_deref());
        }
        if self.model.is_none() {
            self.model = Some(TinyAudio::load(self.model_dir.as_deref())?)
        }
        self.model
            .as_ref()
            .unwrap()
            .render(&source.text, source.seed)
    }
    pub fn get(&mut self, source: &Generate) -> Result<Audio> {
        source.validate()?;
        let (dir, _) = super::tiny::directory(self.model_dir.as_deref());
        let key = serde_json::to_vec(&("rust-v1", REVISION, std::env::consts::OS, &dir, source))?;
        let hash = Sha256::digest(key)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = self.cache.join(format!("{hash}.wav"));
        if path.is_file() {
            self.hits += 1;
            return audio::read(&path);
        }
        let x = self.render(source)?;
        dsp::check(&x)?;
        let bytes = audio::wave(super::RATE, &x, true);
        audio::write(&path, &bytes, true)?;
        self.renders += 1;
        audio::decode(&bytes)
    }
}

#[cfg(windows)]
fn speech(text: &str, voice: Option<&str>) -> Result<Audio> {
    use windows::{
        core::HSTRING, Media::SpeechSynthesis::SpeechSynthesizer, Storage::Streams::DataReader,
    };
    let synth = SpeechSynthesizer::new()?;
    if let Some(name) = voice {
        let all = SpeechSynthesizer::AllVoices()?;
        let found = all.into_iter().find(|v| {
            v.DisplayName()
                .is_ok_and(|s| s.to_string().to_lowercase().contains(&name.to_lowercase()))
        });
        synth.SetVoice(
            &found.with_context(|| format!("no installed speech voice matching {name}"))?,
        )?;
    }
    let stream = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))?
        .join()?;
    let size = u32::try_from(stream.Size()?)?;
    ensure!(size <= 64 * 1024 * 1024, "speech too long");
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    ensure!(
        reader.LoadAsync(size)?.join()? == size,
        "incomplete speech stream"
    );
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    audio::decode(&bytes)
}

#[cfg(not(windows))]
fn speech(text: &str, voice: Option<&str>) -> Result<Audio> {
    use std::process::Command;
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("speech.wav");
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("say");
        c.args(["--file-format=WAVE", "--data-format=LEI16@44100", "-o"]);
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut cmd = {
        let mut c = Command::new("espeak-ng");
        c.arg("-w");
        c
    };
    cmd.arg(&path);
    if let Some(voice) = voice {
        cmd.arg("-v").arg(voice);
    }
    let result = cmd
        .arg("--")
        .arg(text)
        .output()
        .context("install espeak-ng on Linux or enable say on macOS")?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    audio::read(&path)
}
