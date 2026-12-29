//! Offline Kokoro-82M v1 intercom generator. The game reads only the resulting PCM.
use anyhow::{ensure, Context, Result};
use std::{collections::HashMap, fmt::Write, fs, path::PathBuf};
use susuki_foley::{audio, dsp, onnx::Runtime, Audio, Noise};
const RATE: usize = 24000;
const HAZARDS: [&str; 4] = ["Crest!", "Bumps!", "Jump!", "Finish!"];
fn lines() -> Vec<(String, String)> {
    let mut lines: Vec<(String, String)> = [
        ("Three", "θɹˈiː!"),
        ("Two", "tˈuː!"),
        ("One", "wˈʌn!"),
        ("Go!", "ɡˈQ!"),
        ("Bumps!", "bˈʌmps!"),
        ("Crest!", "kɹˈɛst!"),
        ("Jump!", "ʤˈʌmp!"),
        ("Wrong way!", "ɹˈɒŋ wˈA!"),
        ("Finish!", "fˈɪnɪʃ!"),
        ("Service ahead", "sˈɜːvɪs ɐhˈɛd!"),
        ("Repairs complete. Go!", "ɹɪpˈɛəz kəmplˈiːt!"),
        (
            "Recovered. Two second penalty.",
            "ɹɪkˈʌvəd, tˈuː sˈɛkənd pˈɛnəlti.",
        ),
    ]
    .into_iter()
    .map(|(k, s)| (k.into(), s.into()))
    .collect();
    for (side, p) in [("Left", "lˈɛft"), ("Right", "ɹˈIt")] {
        for (num, q) in [
            ("one", "wˈʌn"),
            ("two", "tˈuː"),
            ("three", "θɹˈiː"),
            ("four", "fˈɔː"),
            ("five", "fˈIv"),
            ("six", "sˈɪks"),
        ] {
            lines.push((format!("{side} {num}"), format!("{p} {q}!")));
            lines.push((format!("Into {side} {num}"), format!("ɪntə {p} {q}!")));
        }
    }
    for (i, word) in [
        "tˈɛn",
        "twˈɛnti",
        "θˈɜːti",
        "fˈɔːti",
        "fˈɪfti",
        "sˈɪksti",
        "sˈɛvənti",
        "ˈAti",
        "nˈInti",
        "wˈʌn hˈʌndɹəd",
    ]
    .iter()
    .enumerate()
    {
        for name in HAZARDS {
            let ipa = &lines.iter().find(|(k, _)| k == name).unwrap().1;
            lines.push((
                format!("{} metres, {name}", (i + 1) * 10),
                format!("{word} mˈiːtəz, {ipa}"),
            ))
        }
    }
    lines
}
fn band(x: &mut [f64], lo: f64, hi: f64) -> Result<()> {
    for (kind, hz) in [("lowpass", hi), ("highpass", lo)] {
        dsp::filter(
            x,
            RATE as f64,
            kind,
            hz,
            0.,
            std::f64::consts::FRAC_1_SQRT_2,
        )?
    }
    Ok(())
}
fn radio(raw: Audio, whole: bool, rng: &mut Noise) -> Result<Audio> {
    let threshold = dsp::top(&raw) * 0.012;
    let first = raw
        .iter()
        .position(|v| v.abs() > threshold)
        .context("silent model output")?
        .saturating_sub(650);
    let last = raw.iter().rposition(|v| v.abs() > threshold).unwrap() + 1000;
    let mut x = raw[first..last.min(raw.len())].to_vec();
    band(&mut x, 270., 4400.)?;
    let mut focus = x.clone();
    band(&mut focus, 1250., 3200.)?;
    for (v, f) in x.iter_mut().zip(focus) {
        *v += 0.62 * f
    }
    let g = 0.37 * (x.len() as f64).sqrt() / dsp::norm(&x).max(1e-8);
    for v in &mut x {
        *v = (*v * g).tanh()
    }
    band(&mut x, 245., 3950.)?;
    if !whole {
        // Find the breath before the extra prompt used for a rising intonation.
        let lo = x.len().saturating_sub(25560).max(4800);
        let hi = x.len().saturating_sub(18000);
        ensure!(hi >= lo + 720, "call too short to trim follow-up");
        let cut = x[lo..hi]
            .windows(720)
            .enumerate()
            .map(|(i, w)| (i, dsp::norm(w)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        x.truncate(lo + 360 + cut);
        for (i, v) in x.iter_mut().rev().take(240).enumerate() {
            *v *= i as f64 / 239.
        }
    }
    let mut out = vec![0.; 320 + x.len() + if whole { 3000 } else { 500 }];
    out[320..320 + x.len()].copy_from_slice(&x);
    let mut hiss: Vec<_> = (0..out.len()).map(|_| rng.normal()).collect();
    band(&mut hiss, 550., 4050.)?;
    let end = out.len() - 1;
    for (i, v) in out.iter_mut().enumerate() {
        let t = i as f64 / RATE as f64;
        let r = (end - i) as f64 / RATE as f64;
        *v += hiss[i] * (0.011 + 0.085 * (-190. * t).exp() + 0.09 * (-125. * r).exp());
        *v = (0.6 * *v * (t.min(r) * 350.).min(1.)).clamp(-0.9, 0.9)
    }
    Ok(out)
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(
        args.next()
            .context("supply the flattened Kokoro ONNX model directory")?,
    );
    let dest = PathBuf::from(args.next().context("supply output directory")?);
    let output = args.next().unwrap_or_else(|| "waveform".into());
    let ort = Runtime::load()?;
    let model = ort.session(&dir.join("model.onnx"))?;
    let vocab: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("tokenizer.json"))?)?;
    let voice = |name: &str| -> Result<Vec<f32>> {
        let b = fs::read(dir.join(format!("bm_{name}.bin")))?;
        ensure!(b.len() % 1024 == 0, "invalid voice");
        Ok(b.as_chunks::<4>()
            .0
            .iter()
            .map(|s| f32::from_le_bytes(*s))
            .collect())
    };
    let styles: Vec<_> = voice("george")?
        .into_iter()
        .zip(voice("daniel")?)
        .map(|(a, b)| a * 0.67 + b * 0.33)
        .collect();
    let mut rng = Noise(42);
    let mut clips: HashMap<String, Audio> = HashMap::new();
    let mut pcm = Vec::<u8>::new();
    let mut full = vec![];
    let mut index=String::from("// Generated by viraj-intercom. Offsets and lengths in mono i16 samples.\nconst CLIPS: &[(&str, usize, usize)] = &[\n");
    for (key, ipa) in lines() {
        let (prompt, speed, whole) = if key.contains("metres,") {
            (ipa, 1.09, true)
        } else if HAZARDS.contains(&key.as_str()) {
            (
                if key == "Crest!" {
                    format!("ˈQvə ðə {ipa}")
                } else {
                    format!("{} ɐhˈɛd!", ipa.trim_end_matches('!'))
                },
                1.1,
                true,
            )
        } else {
            (
                format!("{}, ˈænd fˈɔːti.", ipa.trim_end_matches(['!', '.'])),
                1.24,
                false,
            )
        };
        let mut ids = vec![0];
        for c in prompt.chars() {
            ids.push(
                vocab["model"]["vocab"][c.to_string()]
                    .as_i64()
                    .with_context(|| format!("unknown phoneme {c}"))?,
            )
        }
        let offset = (ids.len() - 1) * 256;
        ids.push(0);
        let inputs = ort.ids(&[1, ids.len() as i64], &ids)?;
        let style = ort.floats(
            &[1, 256],
            styles.get(offset..offset + 256).context("missing style")?,
        )?;
        let speed = ort.floats(&[1], &[speed])?;
        let [wave] = model.run(
            &[("input_ids", &inputs), ("style", &style), ("speed", &speed)],
            [output.to_str().context("output name")?],
        )?;
        let mut x = radio(wave.audio()?, whole, &mut rng)?;
        if key == "Repairs complete. Go!" {
            x.extend_from_slice(&clips["Go!"])
        }
        writeln!(index, "    ({key:?}, {}, {}),", pcm.len() / 2, x.len())?;
        for v in &x {
            pcm.extend(((v * 32767.) as i16).to_le_bytes())
        }
        full.extend_from_slice(&x);
        full.resize(full.len() + 2600, 0.);
        clips.insert(key, x);
    }
    index.push_str("];\n");
    let mut demo = vec![];
    for k in ["40 metres, Crest!", "30 metres, Bumps!", "70 metres, Jump!"] {
        demo.extend_from_slice(&clips[k]);
        demo.resize(demo.len() + 6000, 0.)
    }
    for (name, b) in [
        ("art/pace.pcm", pcm),
        ("pace_bank.rs", index.into_bytes()),
        ("preview.wav", audio::wave(RATE, &demo, false)),
        ("full.wav", audio::wave(RATE, &full, false)),
    ] {
        audio::write(&dest.join(name), &b, true)?
    }
    Ok(())
}
#[test]
fn all_calls() {
    let calls = lines();
    assert_eq!(calls.len(), 76);
    for (call, _) in &calls {
        assert!(include_str!("pace_bank.rs").contains(&format!("{call:?}")))
    }
    assert!(radio(vec![0.3; 37000], false, &mut Noise(7)).is_ok());
}
