//! TinyAudio-MF's fixed 77-token ByteLevel BPE and one-step CPU graph.
use super::{
    onnx::{Runtime, Session},
    Audio, Noise,
};
use anyhow::{ensure, Context, Result};
use std::{
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    rc::Rc,
};

use sha2::{Digest, Sha256};

pub const REVISION: &str = "28e4c990d18044131e77e8528d5d79c3e7714891";
const FILES: [(&str, &str); 5] = [
    (
        "pipeline.json",
        "c01a8b8fbff62edcac4a3c2be02affa425a85444a4f1ebff6321cd3675cf4a39",
    ),
    (
        "tokenizer/tokenizer.json",
        "9fd55248d51d33976b324fc11592e28071da7d41e0e9401dfb7082e30574b7b1",
    ),
    (
        "text_encoder.onnx",
        "a02961c9e08e7a1091786be95ead5be443ca11dc2fccca376ee40d11c75d2323",
    ),
    (
        "meanflow_step.onnx",
        "2fff20b9ac9055da2734d2d9cb4ad1ab6b2775d6001cdc03e729c7bfacd1a847",
    ),
    (
        "vae_decode.onnx",
        "1aff9ec512d2aca3e1b3dc0632e419497a7f9b62fab68b407e87268418229b92",
    ),
];

pub fn directory(path: Option<&Path>) -> (PathBuf, bool) {
    if let Some(dir) = path
        .map(PathBuf::from)
        .or_else(|| env::var_os("SUSUKI_TINYAUDIO").map(PathBuf::from))
    {
        return (dir, false);
    }
    let root = env::var_os("HF_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/foley-models"));
    (
        root.join("hub/models--junxiliu--TinyAudio/snapshots")
            .join(REVISION)
            .join("cpu/standard"),
        env::var("HF_HUB_OFFLINE").unwrap_or_default() != "1",
    )
}
pub fn prepare(dir: &Path, download: bool) -> Result<()> {
    for (file, hash) in FILES {
        let path = dir.join(file);
        if path.is_file() {
            continue;
        }
        ensure!(
            download,
            "missing {}. Supply the cpu/standard folder with --model-dir",
            path.display()
        );
        let url = format!(
            "https://huggingface.co/junxiliu/TinyAudio/resolve/{REVISION}/cpu/standard/{file}"
        );
        eprintln!("Downloading {file}");
        let dest = path.parent().unwrap();
        fs::create_dir_all(dest)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dest)?;
        let mut response = ureq::get(&url)
            .call()?
            .into_body()
            .into_reader()
            .take(160_000_000);
        let mut hasher = Sha256::new();
        let mut buf = [0; 65536];
        loop {
            let n = response.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            tmp.write_all(&buf[..n])?
        }
        ensure!(
            hasher
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                == hash,
            "checksum mismatch for {file}"
        );
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}

struct Tokenizer(tokenizers::Tokenizer);
impl Tokenizer {
    fn load(path: &Path) -> Result<Self> {
        let mut t = tokenizers::Tokenizer::from_file(path).map_err(anyhow::Error::from_boxed)?;
        t.with_padding(None);
        t.with_truncation(None).map_err(anyhow::Error::from_boxed)?;
        Ok(Self(t))
    }
    fn encode(&self, text: &str) -> Result<([i64; 77], [i64; 77])> {
        ensure!(
            !text.trim().is_empty() && text.len() <= 4096,
            "provide a short prompt"
        );
        let encoding = self
            .0
            .encode(text, true)
            .map_err(anyhow::Error::from_boxed)?;
        let ids = encoding.get_ids();
        ensure!(
            ids.len() <= 77,
            "shorten prompt to 77 tokens including special tokens"
        );
        let mut padded = [i64::from(
            self.0
                .token_to_id("<|padding|>")
                .context("missing padding token")?,
        ); 77];
        let mut mask = [0; 77];
        for (dst, id) in padded.iter_mut().zip(ids) {
            *dst = i64::from(*id)
        }
        mask[..ids.len()].fill(1);
        Ok((padded, mask))
    }
}

pub struct TinyAudio {
    ort: Rc<Runtime>,
    tokenizer: Tokenizer,
    encoder: Session,
    step: Session,
    decoder: Session,
}
impl TinyAudio {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        let (dir, download) = directory(path);
        let ort = Runtime::load()?;
        prepare(&dir, download)?;
        let meta: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("pipeline.json"))?)?;
        ensure!(
            meta["model"] == "tinyaudio_mf"
                && meta["audio_sample_rate"] == 44100
                && meta["prompt_max_length"] == 77
                && meta["latent_seq_len"] == 431
                && meta["latent_dim"] == 64,
            "expected TinyAudio-MF 44.1 kHz cpu/standard"
        );
        let tokenizer = Tokenizer::load(&dir.join("tokenizer/tokenizer.json"))?;
        let encoder = ort.session(&dir.join("text_encoder.onnx"))?;
        let step = ort.session(&dir.join("meanflow_step.onnx"))?;
        let decoder = ort.session(&dir.join("vae_decode.onnx"))?;
        Ok(Self {
            ort,
            tokenizer,
            encoder,
            step,
            decoder,
        })
    }
    pub fn render(&self, text: &str, seed: u64) -> Result<Audio> {
        let (ids, mask) = self.tokenizer.encode(text)?;
        let input = self.ort.ids(&[1, 77], &ids)?;
        let attention = self.ort.ids(&[1, 77], &mask)?;
        let [hidden, pad] = self.encoder.run(
            &[("input_ids", &input), ("attention_mask", &attention)],
            ["text_hidden", "text_padding_mask"],
        )?;
        let mut rng = Noise(seed);
        let noise = self.ort.floats(
            &[1, 431, 64],
            &(0..431 * 64)
                .map(|_| rng.normal() as f32)
                .collect::<Vec<_>>(),
        )?;
        let scalar = |v| self.ort.floats(&[1], &[v]);
        let (zero, one, cfg) = (scalar(0.)?, scalar(1.)?, scalar(7.)?);
        let [latent] = self.step.run(
            &[
                ("x", &noise),
                ("text_hidden", &hidden),
                ("text_padding_mask", &pad),
                ("t", &one),
                ("r", &zero),
                ("cfg_strength", &cfg),
                ("cfg_interval_min", &zero),
                ("cfg_interval_max", &one),
            ],
            ["x_next"],
        )?;
        let [wave] = self.decoder.run(&[("x", &latent)], ["audio"])?;
        wave.audio()
    }
}
#[test]
#[ignore = "set SUSUKI_TINYAUDIO and ORT_DYLIB_PATH"]
fn model_test() -> Result<()> {
    let model = TinyAudio::load(None)?;
    let text = "sharp metal clang";
    assert_eq!(
        &model.tokenizer.encode(text)?.0[..7],
        &[50281, 26440, 5148, 502, 606, 50282, 1]
    );
    let x = model.render(text, 17)?;
    assert!((430000..450000).contains(&x.len()) && x.iter().any(|a| a.abs() > 0.001));
    assert_eq!(x, model.render(text, 17)?);
    assert_ne!(x, model.render(text, 18)?);
    Ok(())
}
