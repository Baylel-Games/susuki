//! Rescore the Field fight using Rainstrike effects and procedural layers.
use crate::{design, recipe::Recipe, sources::Sources, Audio};
use anyhow::Result;
use serde_json::{json, Value};
use std::path::Path;
fn sample(name: &str, at: f64, fx: &[&str]) -> Value {
    json!({"file":format!("{name}.wav"),"at":at,"fx":fx})
}
fn sweep(a: u32, b: u32, ms: u32, g: i32, at: u32) -> Value {
    json!({"synth":{"kind":"sine","start_hz":a,"end_hz":b,"ms":ms},"at":at,"fx":[format!("fade=2,{}",ms-2),format!("gain={g}")]})
}
pub fn sounds(root: &Path) -> Result<Vec<(&'static str, Audio)>> {
    let mut sources = Sources::default();
    let cue = |layers: Vec<Value>, room: u32, level: i32| {
        Recipe::load(&json!({"layers":layers,"fx":["highpass=40",format!("reverb={room},0.12"),"fade=0.4,20",format!("peak={level}")]}).to_string(),root)
    };
    let s = |name: &str, fx: &[&str]| sample(name, 0., fx);
    let list = [
        (
            "swing",
            cue(
                vec![s("swish", &["pitch=3"]), sweep(830, 215, 120, -22, 0)],
                300,
                -3,
            )?,
        ),
        (
            "swing_foe",
            cue(vec![s("swish", &["pitch=-4", "lowpass=2800"])], 300, -3)?,
        ),
        (
            "hit",
            cue(
                vec![
                    s("kick", &["cut=0,215", "fade=0,35"]),
                    sweep(145, 44, 104, -9, 0),
                    sample("block", 14., &["pitch=5", "gain=-7"]),
                ],
                300,
                -3,
            )?,
        ),
        (
            "hurt",
            cue(
                vec![
                    s("palm", &["pitch=-4", "drive=5"]),
                    sweep(230, 60, 170, -13, 0),
                ],
                300,
                -3,
            )?,
        ),
        (
            "kill",
            cue(
                vec![
                    s("slam", &["pitch=-3"]),
                    sample("disc", 88., &["gain=-6"]),
                    sweep(108, 36, 380, -9, 0),
                ],
                1000,
                -3,
            )?,
        ),
        (
            "clang",
            cue(
                vec![s("block", &[]), sweep(2030, 1960, 200, -22, 3)],
                300,
                -3,
            )?,
        ),
        (
            "guard",
            cue(
                vec![s("grab", &["cut=0,165", "fade=1,36", "pitch=5"])],
                300,
                -3,
            )?,
        ),
        (
            "parry",
            cue(
                vec![
                    s("parry", &["eq=2300,4,2"]),
                    sweep(1450, 1490, 350, -24, 0),
                    sweep(2440, 2400, 240, -27, 9),
                ],
                870,
                -3,
            )?,
        ),
        (
            "dash",
            cue(
                vec![
                    s("dash", &["pitch=4"]),
                    sample("swish", 55., &["reverse", "gain=-7"]),
                ],
                300,
                -3,
            )?,
        ),
        (
            "whirl",
            cue(
                vec![s("disc", &["tremolo=5,0.6"]), sample("swish", 210., &[])],
                300,
                -3,
            )?,
        ),
        (
            "gale",
            cue(
                vec![
                    sweep(1780, 68, 340, -10, 0),
                    s("swish", &["grains=620,60,74,7", "fade=22,300", "gain=-6"]),
                    s("disc", &["delay=75,0.36,3", "gain=-6"]),
                ],
                670,
                -3,
            )?,
        ),
        (
            "step",
            cue(
                vec![
                    s(
                        "fall",
                        &["pitch=5", "cut=0,100", "lowpass=800", "fade=1,60"],
                    ),
                    s("grab", &["highpass=1800", "grains=110,12,190,5", "gain=-8"]),
                ],
                130,
                -10,
            )?,
        ),
    ];
    list.into_iter()
        .map(|(k, r)| Ok((k, design::render(&r, &mut sources, &[], &[])?.audio)))
        .collect()
}
