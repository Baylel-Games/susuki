use anyhow::Result;
use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use susuki_foley::{
    audio, design, dsp, fft,
    recipe::{self, layer, Recipe},
    showcase,
    sources::Sources,
    RATE,
};

fn cli(dir: &Path, words: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_susuki-foley"));
    c.current_dir(dir).args(words).env("HF_HUB_OFFLINE", "1");
    c
}
fn ok(dir: &Path, words: &[&str]) -> Vec<Value> {
    let out = cli(dir, words).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}
fn recipe() -> Recipe {
    Recipe::load(
        r#"{"markers":{"pull":0,"fire":90},"fx":["peak=-3"],"layers":[
 {"name":"body","synth":{"kind":"impact","ms":40,"start_hz":900}},
 {"name":"cord","at":"fire+5","synth":{"kind":"string","ms":300,"start_hz":195,"end_hz":171}},
 {"name":"rush","at":"fire+8","synth":{"kind":"texture","ms":180,"start_hz":2100,"end_hz":600}}]}"#,
        Path::new("."),
    )
    .unwrap()
}
fn fx(x: &[f64], args: &[&str]) -> Vec<f64> {
    dsp::apply(
        x.to_vec(),
        &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
    )
    .unwrap()
}
#[test]
fn sources_deterministic_and_clean() -> Result<()> {
    for kind in [
        "impact", "string", "texture", "noise", "sine", "engine", "fm",
    ] {
        let mut s = layer(&["test", kind, "ms=360"])?.synth.unwrap();
        let x = s.render()?;
        assert_eq!(x.len(), dsp::frames(360.)?);
        assert_eq!(x, s.render()?);
        if s.physical() {
            assert_eq!((x[0], x[x.len() - 1]), (0., 0.));
            assert_eq!(audio::stats(&x)["peak_dbfs"], -1.);
            s.seed += 1;
            assert_ne!(x, s.render()?)
        }
    }
    Ok(())
}
#[test]
fn string_nodes_and_body_damping() -> Result<()> {
    let x = layer(&[
        "s",
        "string",
        "hz=200",
        "ms=480",
        "position=0.5",
        "stiffness=0",
    ])?
    .synth
    .unwrap()
    .render()?;
    let energy = |hz: f64| {
        x.iter()
            .enumerate()
            .fold(fft::C::default(), |a, (i, v)| {
                a + fft::C::polar(*v, hz * std::f64::consts::TAU * i as f64 / RATE as f64)
            })
            .abs()
    };
    assert!(energy(200.) > 40. * energy(400.));
    let mut s = layer(&[
        "bell",
        "impact",
        "hz=313",
        "ms=550",
        "modes=1,4",
        "damping=0",
        "hardness=0.95",
    ])?
    .synth
    .unwrap();
    let dry = s.render()?;
    s.damping = Some(0.8);
    assert!(dsp::norm(&s.render()?[10000..]) < 0.6 * dsp::norm(&dry[10000..]));
    let mut tick = vec![0.; 230];
    tick[100] = 1.;
    let y = fx(&tick, &["resonate=350,240,0.5"]);
    assert_eq!(y.len(), 229 + dsp::frames(240.)?);
    assert!((y[100] - 0.5).abs() < 1e-8 && dsp::norm(&y[230..]) > 0.1);
    Ok(())
}
#[test]
fn all_effects_and_bad_parameters() -> Result<()> {
    let x = layer(&["tone", "sine", "ms=200"])?
        .synth
        .unwrap()
        .render()?;
    for entry in dsp::EFFECTS {
        let effect = match entry.split('(').next().unwrap() {
            "cut" => "cut=2,22",
            "gain" => "gain=-3",
            "lowpass" => "lowpass=1000",
            "eq" => "eq=650,2",
            "tremolo" => "tremolo=20",
            "pitch" => "pitch=4",
            name => name,
        };
        assert_eq!(fx(&x, &[effect]), fx(&x, &[effect]))
    }
    assert_eq!(fx(&x, &["pitch=12"]).len(), 4410);
    assert_eq!(fx(&x, &["loop=20"]).len(), 7938);
    for f in [
        "gain=nan",
        "gain=80",
        "fade=-1",
        "delay=0",
        "eq=2500",
        "reverse=2",
        "typo",
        "grains=5,400",
        "reverb=60000",
        "cut=8,4",
    ] {
        assert!(dsp::apply(x.clone(), &[f.into()]).is_err(), "{f}")
    }
    let mut hits = vec![0.; 8820];
    hits[100] = 0.5;
    hits[8000] = 0.9;
    assert_eq!(fx(&hits, &["isolate=2,-20,100,0"]), [0.9]);
    assert!(dsp::apply(vec![0.; 3], &["trim".into()]).is_err());
    Ok(())
}
#[test]
fn codecs_pcm_and_rate() -> Result<()> {
    let x: Vec<_> = (i16::MIN..=i16::MAX).map(|s| s as f64 / 32768.).collect();
    assert_eq!(audio::decode(&audio::wave(RATE, &x, false))?, x);
    assert!(audio::pcm(&[0.]).is_err());
    assert!(audio::pcm(&[1.1]).is_err());
    let mut stereo = audio::wave(22050, &[0.2, 0.4].repeat(2205), true);
    stereo[22] = 2;
    stereo[32] = 8;
    let y = audio::decode(&stereo)?;
    assert_eq!(y.len(), 4410);
    assert!((y[100] - 0.3).abs() < 1e-5);
    for n in 0..44 {
        assert!(audio::decode(&stereo[..n]).is_err())
    }
    Ok(())
}
#[test]
fn validates_before_inference() -> Result<()> {
    for args in [
        "a noise hz=100",
        "c sine ms=nan",
        "f fm index=nan",
        "f unknown",
        "a tiny",
        "b texture grain=0",
        "a impact modes=2 hz=15000",
        "a string position=0",
        "c fm ratio=40",
        "t impact hz=500:200",
        "un wav path seed=4",
    ] {
        assert!(
            layer(&args.split(' ').collect::<Vec<_>>()).is_err(),
            "{args}"
        )
    }
    for names in [["../escape", "ok"], ["a", "A"], ["CON", "ok"], ["b", "a/b"]] {
        assert!(recipe::names(names).is_err())
    }
    let mut r = recipe();
    r.layers.insert(0, layer(&["neural", "tiny", "a gate"])?);
    r.layers[2].fx.push("noise=1".into());
    let mut src = Sources::default();
    let err = design::render(&r, &mut src, &[], &[]).err().unwrap();
    assert!(format!("{err:#}").contains("unknown effect"));
    assert_eq!(src.renders, 0);
    for marks in [
        json!({"a":1}),
        json!({"a":0,"b":0.001}),
        json!({"a":0,"b":10}),
    ] {
        assert!(recipe::sections(&serde_json::from_value(marks)?, 441).is_err())
    }
    assert!(dsp::envelope(&mut [0.], &[[3., 0.], [2., 0.]]).is_err());
    Ok(())
}
#[test]
fn solo_mute_and_local_envelope() -> Result<()> {
    let mut r = recipe();
    r.layers.push(layer(&["optional", "tiny", "wind"])?);
    r.layers[1].envelope = Some(vec![[0., -12.], [20., 0.]]);
    let mut src = Sources::default();
    let a = design::render(&r, &mut src, &["cord".into()], &[])?;
    assert_eq!(a.stems[0].start, dsp::frames(95.)?);
    let b = design::render(
        &r,
        &mut src,
        &[],
        &["body".into(), "rush".into(), "optional".into()],
    )?;
    assert_eq!(a.audio, b.audio);
    assert_eq!(src.renders, 0);
    assert!(design::render(&r, &mut src, &["bad".into()], &[]).is_err());
    Ok(())
}
#[test]
fn variations_stable_and_independent() -> Result<()> {
    let r = recipe();
    let only = ["cord".into(), "rush".into()];
    let takes = design::variations(&r, 3, 15, "hit", 25., 1., &only)?;
    assert_eq!(json!(takes[0].1), json!(r));
    assert_eq!(json!(takes[1].1.layers[0]), json!(r.layers[0]));
    let mut rev = r.clone();
    rev.layers.reverse();
    let swapped = design::variations(&rev, 3, 15, "hit", 25., 1., &[])?;
    assert_eq!(json!(takes[1].1.layers[1]), json!(swapped[1].1.layers[1]));
    assert_ne!(json!(r.layers[1]), json!(takes[1].1.layers[1]));
    assert!(design::variations(&r, 2, 1, "t", 5., 1., &["oops".into()]).is_err());
    Ok(())
}
#[test]
fn audition_levels_and_guarded_clips() -> Result<()> {
    let d = tempfile::tempdir()?;
    let folder = d.path().join("show");
    let loud = recipe();
    let mut quiet = loud.clone();
    quiet.fx = vec!["peak=-15".into()];
    let takes = [("loud".into(), loud), ("quiet".into(), quiet)];
    let mut src = Sources::default();
    let report = design::audition(&takes, &folder, Some("wav"), 100., &mut src)?;
    let x = audio::read(&folder.join("preview.wav"))?;
    let n = report["loud"]["frames"].as_u64().unwrap() as usize;
    assert_eq!(report["quiet"]["start_frame"], n + 4410);
    assert_eq!(&x[..n], &x[n + 4410..]);
    assert!(x[n..n + 4410].iter().all(|v| *v == 0.));
    let index: Value = serde_json::from_slice(&fs::read(folder.join("bank.wav.json"))?)?;
    let bank = audio::read(&folder.join("bank.wav"))?;
    for (name, _) in &takes {
        let master = audio::read(&folder.join(format!("masters/{name}.wav")))?;
        let a = index["clips"][format!("{name}-fire")][0].as_u64().unwrap() as usize;
        let clip = &master[dsp::frames(90.)?..];
        assert_eq!(clip, &bank[a..a + clip.len()])
    }
    assert!(design::audition(&takes, &folder, None, 0., &mut src).is_err());
    let cut = Recipe::load(
        r#"{"markers":{"one":0,"two":50},"layers":[{"synth":{"kind":"sine","start_hz":125,"ms":100},"fx":["fade=1,5"]}],"fx":["peak=-3"]}"#,
        d.path(),
    )?;
    let report = design::audition(
        &[("a".into(), cut)],
        &d.path().join("cuts"),
        None,
        0.,
        &mut src,
    )?;
    assert_eq!(report["a"]["edge_warnings"][0]["frame"], 2204);
    assert_eq!(report["a"]["edge_warnings"][1]["frame"], 2205);
    assert_eq!(report["a"]["edge_warnings"].as_array().unwrap().len(), 2);
    Ok(())
}
#[test]
fn inline_timing_save_and_stdin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path();
    fs::write(p.join("snap.wav"), audio::wave(RATE, &[0., 0.3, 0.], true))?;
    let result = ok(
        p,
        &[
            "mix",
            "--marker",
            "pull=0",
            "--marker",
            "release=500",
            "--layer",
            "cable",
            "noise",
            "ms=480",
            "--layer",
            "snap",
            "wav",
            "snap.wav",
            "at=release+5",
            "--layer",
            "body",
            "sine",
            "at=release",
            "ms=180",
            "--duration",
            "pull=350",
            "--save",
            "session/mix.json",
            "--bank",
            "bank.wav",
            "-o",
            "preview.wav",
        ],
    );
    assert_eq!(result[0]["clips"]["pull"][1], dsp::frames(350.)?);
    assert_eq!(
        result[1]["tracks"]["snap"]["start_frame"],
        dsp::frames(355.)?
    );
    assert_eq!(result[1]["tracks"]["cable"]["frames"], dsp::frames(336.)?);
    ok(p, &["mix", "session/mix.json", "-o", "replay.wav"]);
    assert_eq!(
        fs::read(p.join("replay.wav"))?,
        fs::read(p.join("preview.wav"))?
    );
    let mut child = cli(
        p,
        &[
            "mix",
            "-",
            "--layer",
            "gate",
            "tiny",
            "a gate",
            "--describe",
        ],
    )
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&recipe())?)?;
    let out = child.wait_with_output()?;
    assert!(out.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stdout)?["layers"]["gate"]["source"],
        "tiny"
    );
    Ok(())
}
#[test]
fn source_and_stem_protection() -> Result<()> {
    let d = tempfile::tempdir()?;
    let p = d.path();
    let data = audio::wave(RATE, &[0., 0.5, 0.], true);
    fs::write(p.join("tap.wav"), &data)?;
    for cmd in [
        &["process", "tap.wav", "-o", "tap.wav", "--force"][..],
        &[
            "mix", "--layer", "a", "noise", "--layer", "tap", "wav", "tap.wav", "--stems", ".",
            "--force", "-o", "out.wav",
        ],
        &["pack", "tap.wav", "tap.wav", "-o", "bank.wav"],
    ] {
        assert!(!cli(p, cmd).output()?.status.success())
    }
    assert_eq!(fs::read(p.join("tap.wav"))?, data);
    assert_eq!(fs::read_dir(p)?.count(), 1);
    Ok(())
}
#[test]
fn laser_stems_rebuild_master_and_markers_are_exact() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path();
    let result = ok(
        p,
        &[
            "mix",
            "laser",
            "--charge-ms",
            "800",
            "-o",
            "laser.wav",
            "--bank",
            "weapon.wav",
            "--split",
            "cuts",
            "--stems",
            "stems",
        ],
    );
    assert_eq!(result[0]["clips"]["charge"][1], 35280);
    assert!(result[0].get("recipe").is_none());
    let data = &result[1];
    assert_eq!(data["tracks"].as_object().unwrap().len(), 20);
    let x = audio::read(&p.join("laser.wav"))?;
    let mut parts = audio::read(&p.join("cuts/charge.wav"))?;
    let blast = audio::read(&p.join("cuts/blast.wav"))?;
    assert!(dsp::top(&blast[..44]) > 0.01);
    parts.extend(blast);
    assert_eq!(parts, x);
    let r: Recipe = serde_json::from_value(data["recipe"].clone())?;
    let mut y = vec![];
    for l in r.layers {
        let part = audio::read(&p.join(format!("stems/{}.wav", l.name)))?;
        y.resize(part.len(), 0.);
        for (v, s) in y.iter_mut().zip(part) {
            *v += s
        }
    }
    let rebuilt = dsp::apply(y, &r.fx)?;
    assert!(rebuilt.iter().zip(x).all(|(a, b)| (a - b).abs() < 2e-5));
    Ok(())
}
#[test]
fn showcase_and_bank() -> Result<()> {
    let items = showcase::sounds(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/rainstrike/audio"),
    )?;
    let (data, index) = audio::pack(items.iter().map(|(k, x)| (*k, x.as_slice())))?;
    assert_eq!(index["clips"].as_object().unwrap().len(), 12);
    assert_eq!(index["clips"]["swing"][0], 2048);
    assert!(data[..2048].iter().all(|v| *v == 0.));
    assert!(index["clips"].get("parry").is_some());
    Ok(())
}
#[test]
#[ignore = "set SUSUKI_TINYAUDIO and ORT_DYLIB_PATH"]
fn cache_survives_edits() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut s = Sources::new(None, dir.path().to_path_buf());
    let mut r = recipe();
    let neural = layer(&["tiny", "tiny", "A door closing", "seed=33", "ms=500"])?;
    r.layers.push(neural.clone());
    r.layers.push(neural);
    r.layers.last_mut().unwrap().name = "other".into();
    design::render(&r, &mut s, &[], &[])?;
    assert_eq!((s.hits, s.renders), (1, 1));
    r.layers.last_mut().unwrap().gain_db = -6.;
    let mut s = Sources::new(None, dir.path().to_path_buf());
    design::render(&r, &mut s, &[], &[])?;
    assert_eq!((s.hits, s.renders), (2, 0));
    Ok(())
}
#[test]
#[ignore = "set SUSUKI_FIELD_EXE to the release example, requires GPU and FFmpeg"]
fn field_timing() -> Result<()> {
    let exe = std::env::var("SUSUKI_FIELD_EXE")?;
    let tmp = tempfile::tempdir()?;
    let bank = tmp.path().join("duel.ogg");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let hit = fx(
        &audio::read(&root.join("examples/rainstrike/audio/parry.wav"))?,
        &["trim", "pitch=-3", "fade=1,20", "peak=-3"],
    );
    let (x, index) = audio::pack([("parry", hit.as_slice())])?;
    audio::save(&bank, &x, index, 4, false)?;
    let capture = |name: &str, use_bank: bool| -> Result<(usize, Vec<u8>)> {
        let path = tmp.path().join(name);
        let mut c = Command::new(&exe);
        c.current_dir(&root)
            .env_remove("SUSUKI_FOLEY")
            .args(["--bench", "--scene", "fight-test", "--wav"])
            .arg(&path);
        if use_bank {
            c.env("SUSUKI_FOLEY", &bank);
        }
        let out = c.output()?;
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let log = String::from_utf8_lossy(&out.stdout);
        let line = log
            .lines()
            .find(|l| l.contains("the guard turns the blow aside"))
            .unwrap();
        let mark = line
            .split("frame ")
            .nth(1)
            .unwrap()
            .split(':')
            .next()
            .unwrap()
            .parse()?;
        Ok((mark, fs::read(path)?))
    };
    let (a, x) = capture("a.wav", false)?;
    let (b, y) = capture("b.wav", true)?;
    assert_eq!(a, b);
    let diff: Vec<_> = x[44..]
        .as_chunks::<2>()
        .0
        .iter()
        .zip(y[44..].as_chunks::<2>().0.iter())
        .map(|(x, y)| (i16::from_le_bytes(*x) as f64 - i16::from_le_bytes(*y) as f64).abs())
        .collect();
    let threshold = dsp::top(&diff) * 0.01;
    assert_eq!(
        1 + diff.iter().position(|v| *v > threshold).unwrap() / 2 / (RATE / 60),
        a
    );
    Ok(())
}
