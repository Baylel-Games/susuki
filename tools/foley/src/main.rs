use anyhow::{bail, ensure, Context, Result};
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use susuki_foley::{
    audio::{self, Outputs},
    design, dsp,
    recipe::{self, Recipe},
    showcase,
    sources::{Generate, Sources},
    tiny, RATE,
};

#[derive(Parser)]
#[command(
    version,
    about = "Susuki offline sound design. Times in ms, gains in dB. Emits JSON lines."
)]
struct Cli {
    #[command(subcommand)]
    action: Action,
    /// Local TinyAudio-MF cpu/standard folder
    #[arg(long, global = true)]
    model_dir: Option<PathBuf>,
    /// Raw takes shared across edits
    #[arg(long, global = true, default_value = "out/foley-cache")]
    cache: PathBuf,
}
#[derive(Subcommand)]
enum Action {
    /// List ordered effects and defaults
    Effects,
    /// Analyze mono level, onset, DC and duration of WAVs
    Inspect {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Run TinyAudio-MF locally
    Generate(Gen),
    /// Render dialogue with a local system voice
    Speak {
        #[command(flatten)]
        gen: Gen,
        #[arg(long)]
        voice: Option<String>,
    },
    /// Apply effects left to right
    Process {
        input: PathBuf,
        #[arg(long,num_args=1..)]
        fx: Vec<String>,
        #[command(flatten)]
        output: Output,
    },
    /// Assemble layers or edit a JSON recipe
    Mix(Box<Mix>),
    /// Compare named recipes with level-matched previews, optionally varying one recipe
    Audition {
        #[arg(required = true)]
        recipes: Vec<String>,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        bank: Option<String>,
        #[arg(long, default_value_t = 300.)]
        gap_ms: f64,
        #[arg(long, default_value_t = 1)]
        takes: usize,
        #[arg(long, default_value_t = 7)]
        seed: u64,
        #[arg(long, default_value_t = 25.)]
        cents: f64,
        #[arg(long, default_value_t = 1.)]
        gain_db: f64,
        #[arg(long)]
        only: Vec<String>,
    },
    /// Pack WAVs into an indexed game bank
    Pack {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        #[command(flatten)]
        output: Output,
    },
    /// Build the 12-cue Field showcase
    Demo {
        #[command(flatten)]
        output: Output,
    },
}
#[derive(Args)]
struct Output {
    #[arg(short, long)]
    out: PathBuf,
    #[arg(long,default_value_t=4,value_parser=clap::value_parser!(u8).range(0..=10))]
    quality: u8,
    #[arg(long)]
    force: bool,
}
#[derive(Args)]
struct Gen {
    text: String,
    #[arg(long, default_value_t = 7)]
    seed: u64,
    #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u8).range(1..=16))]
    takes: u8,
    #[arg(long,num_args=1..,default_value="peak=-1")]
    fx: Vec<String>,
    #[command(flatten)]
    output: Output,
}
#[derive(Args)]
struct Mix {
    /// JSON path, - for stdin or laser
    input: Option<PathBuf>,
    /// NAME SOURCE [argument] [controls] [effects]. Repeat for each layer.
    #[arg(long,num_args=2..,action=clap::ArgAction::Append)]
    layer: Vec<String>,
    #[arg(long)]
    marker: Vec<String>,
    #[arg(long)]
    duration: Vec<String>,
    #[arg(long)]
    gain: Vec<String>,
    #[arg(long)]
    charge_ms: Option<f64>,
    #[arg(long)]
    solo: Vec<String>,
    #[arg(long)]
    mute: Vec<String>,
    #[arg(long,num_args=1..)]
    fx: Vec<String>,
    #[arg(long)]
    describe: bool,
    #[arg(long)]
    save: Option<PathBuf>,
    #[arg(long)]
    bank: Option<PathBuf>,
    #[arg(long)]
    stems: Option<PathBuf>,
    #[arg(long)]
    split: Option<PathBuf>,
    #[arg(short, long)]
    out: Option<PathBuf>,
    #[arg(long)]
    force: bool,
    #[arg(long,default_value_t=4,value_parser=clap::value_parser!(u8).range(0..=10))]
    quality: u8,
}
fn stem(p: &Path) -> Result<&str> {
    p.file_stem()
        .and_then(|n| n.to_str())
        .context("expected a file name")
}
fn pair(s: &str) -> Result<(&str, f64)> {
    let (name, v) = s.split_once('=').context("expected NAME=VALUE")?;
    Ok((name, v.parse()?))
}
fn load(path: &Path) -> Result<Recipe> {
    if path == Path::new("-") {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        Recipe::load(&s, Path::new("."))
    } else if path == Path::new("laser") && !path.exists() {
        Recipe::load(include_str!("../laser.json"), Path::new("."))
    } else {
        Recipe::read(path)
    }
}
fn run_mix(args: Mix, groups: Vec<Vec<String>>, src: &mut Sources) -> Result<()> {
    let mut outputs = Outputs::default();
    outputs.force = args.force;
    let mut r = if let Some(path) = &args.input {
        outputs.protect(path)?;
        load(path)?
    } else {
        Recipe {
            fx: vec!["peak=-2".into()],
            ..Default::default()
        }
    };
    for words in groups {
        r.layers.push(recipe::layer(
            &words.iter().map(String::as_str).collect::<Vec<_>>(),
        )?)
    }
    for mark in args.marker {
        let (k, v) = pair(&mark)?;
        ensure!(
            r.markers.insert(k.into(), v).is_none(),
            "duplicate marker {k}"
        )
    }
    if let Some(bank) = &args.bank {
        if r.markers.is_empty() {
            r.markers.insert(stem(bank)?.into(), 0.);
        }
    }
    r.fx.extend(args.fx);
    r.resolve()?;
    if let Some(ms) = args.charge_ms {
        r.retime("charge", dsp::within(ms, 400., 6000.)?)?
    }
    for d in args.duration {
        let (k, v) = pair(&d)?;
        r.retime(k, v)?
    }
    for gain in args.gain {
        let (k, v) = pair(&gain)?;
        let l = r
            .layers
            .iter_mut()
            .find(|l| l.name == k)
            .with_context(|| format!("unknown layer {k}"))?;
        l.gain_db = dsp::within(l.gain_db + v, -150., 60.)?
    }
    if args.describe {
        println!("{}", r.describe()?);
        return Ok(());
    }
    let render =
        args.out.is_some() || args.bank.is_some() || args.stems.is_some() || args.split.is_some();
    ensure!(
        render || args.save.is_some(),
        "provide -o, --bank, --save, --stems or --split"
    );
    for l in &r.layers {
        if let Some(p) = &l.file {
            outputs.protect(p)?
        }
    }
    if let Some(path) = &args.save {
        ensure!(
            path.extension().is_some_and(|s| s == "json"),
            "--save expects .json"
        );
        outputs.reserve(path)?
    }
    for p in args.out.iter().chain(&args.bank) {
        outputs.audio(p)?
    }
    if render {
        if let Some(dir) = &args.stems {
            for l in &r.layers {
                if (args.solo.is_empty() || args.solo.contains(&l.name))
                    && !args.mute.contains(&l.name)
                {
                    outputs.reserve(&dir.join(format!("{}.wav", l.name)))?
                }
            }
        }
        if let Some(dir) = &args.split {
            for k in r.markers.keys() {
                outputs.reserve(&dir.join(format!("{k}.wav")))?
            }
        }
        let mix = design::render(&r, src, &args.solo, &args.mute)?;
        let x = &mix.audio;
        audio::pcm(x)?;
        let mut cuts = vec![];
        if args.bank.is_some() || args.split.is_some() {
            for (k, a, b) in recipe::sections(&r.markers, x.len())? {
                audio::pcm(&x[a..b])?;
                cuts.push((k, &x[a..b]))
            }
        }
        let emit = |mut v: Value| {
            v["generated"] = json!(src.renders);
            v["cache_hits"] = json!(src.hits);
            println!("{v}")
        };
        if let Some(path) = args.bank {
            let (data, index) = audio::pack(cuts.iter().copied())?;
            emit(audio::save(&path, &data, index, args.quality, args.force)?)
        }
        if let Some(path) = args.out {
            let info = json!({"input":args.input,"recipe":r,"solo":args.solo,"mute":args.mute,"tracks":mix.tracks()});
            emit(audio::save(&path, x, info, args.quality, args.force)?)
        }
        if let Some(dir) = args.stems {
            for s in &mix.stems {
                audio::write(
                    &dir.join(format!("{}.wav", s.name)),
                    &audio::wave(RATE, &mix.aligned(s), true),
                    args.force,
                )?;
            }
        }
        if let Some(dir) = args.split {
            for (k, samples) in cuts {
                audio::write(
                    &dir.join(format!("{k}.wav")),
                    &audio::wave(RATE, samples, false),
                    args.force,
                )?
            }
        }
    }
    if let Some(p) = args.save {
        r.save(&p, args.force)?;
        println!("{}", json!({"recipe_path":p,"layers":r.layers.len()}))
    }
    Ok(())
}
fn generate(args: Gen, speech: bool, voice: Option<String>, src: &mut Sources) -> Result<()> {
    let o = args.output;
    let mut guard = Outputs::default();
    guard.force = o.force;
    let mut paths = Vec::new();
    for fx in &args.fx {
        dsp::parse(fx)?;
    }
    ensure!(
        args.seed <= (i64::MAX as u64) - (args.takes - 1) as u64,
        "seed out of range"
    );
    for i in 1..=args.takes {
        let mut p = o.out.clone();
        if args.takes > 1 {
            let mut name = format!("{}-{i:02}.", stem(&o.out)?);
            if let Some(e) = o.out.extension() {
                name.push_str(e.to_str().context("extension")?);
            }
            p.set_file_name(name);
        }
        guard.audio(&p)?;
        paths.push(p);
    }
    for (i, p) in paths.iter().enumerate() {
        let seed = args.seed + i as u64;
        let g = Generate {
            kind: if speech { "speech" } else { "tiny" }.into(),
            text: args.text.clone(),
            seed,
            voice: voice.clone(),
        };
        let x = dsp::apply(src.render(&g)?, &args.fx)?;
        let mut info = json!({"prompt":args.text,"seed":seed,"fx":args.fx});
        if speech {
            info["model"] = json!("system");
            info["voice"] = json!(voice)
        } else {
            info["model"] = json!("junxiliu/TinyAudio");
            info["model_dir"] = json!(tiny::directory(src.model_dir.as_deref()).0)
        }
        println!("{}", audio::save(p, &x, info, o.quality, o.force)?)
    }
    Ok(())
}
fn run() -> Result<()> {
    let matches = Cli::command().get_matches();
    // clap flattens repeated Vec arguments. Retain the original token groups.
    let groups = matches
        .subcommand_matches("mix")
        .and_then(|m| m.get_occurrences::<String>("layer"))
        .into_iter()
        .flatten()
        .map(|g| g.cloned().collect())
        .collect();
    let cli = Cli::from_arg_matches(&matches)?;
    let mut src = Sources::new(cli.model_dir, cli.cache);
    match cli.action {
        Action::Effects => println!("{}", dsp::EFFECTS.join("\n")),
        Action::Inspect { files } => {
            for p in files {
                let mut v = audio::stats(&audio::read(&p)?);
                v["path"] = json!(p);
                println!("{v}")
            }
        }
        Action::Mix(m) => run_mix(*m, groups, &mut src)?,
        Action::Speak { gen, voice } => generate(gen, true, voice, &mut src)?,
        Action::Generate(g) => generate(g, false, None, &mut src)?,
        Action::Process {
            input,
            fx,
            output: o,
        } => {
            let mut guard = Outputs::default();
            guard.force = o.force;
            guard.protect(&input)?;
            guard.audio(&o.out)?;
            let x = dsp::apply(audio::read(&input)?, &fx)?;
            println!(
                "{}",
                audio::save(
                    &o.out,
                    &x,
                    json!({"input":input,"fx":fx}),
                    o.quality,
                    o.force
                )?
            )
        }
        Action::Pack { files, output: o } => {
            let mut guard = Outputs::default();
            guard.force = o.force;
            for p in &files {
                guard.protect(p)?
            }
            guard.audio(&o.out)?;
            let items = files
                .iter()
                .map(|p| Ok((stem(p)?, audio::read(p)?)))
                .collect::<Result<Vec<_>>>()?;
            let (x, index) = audio::pack(items.iter().map(|(k, x)| (*k, x.as_slice())))?;
            println!("{}", audio::save(&o.out, &x, index, o.quality, o.force)?)
        }
        Action::Demo { output: o } => {
            let root = Path::new("examples/rainstrike/audio");
            let mut guard = Outputs::default();
            guard.force = o.force;
            for p in fs::read_dir(root)? {
                guard.protect(&p?.path())?
            }
            guard.audio(&o.out)?;
            let items = showcase::sounds(root)?;
            let (x, index) = audio::pack(items.iter().map(|(k, x)| (*k, x.as_slice())))?;
            println!("{}", audio::save(&o.out, &x, index, o.quality, o.force)?)
        }
        Action::Audition {
            recipes,
            out,
            bank,
            gap_ms,
            takes,
            seed,
            cents,
            gain_db,
            only,
        } => {
            let mut list = vec![];
            if takes != 1 && recipes.len() != 1 {
                bail!("--takes requires one recipe")
            }
            for file in recipes {
                let (key, path) = if let Some((key, p)) = file.split_once('=') {
                    (key, Path::new(p))
                } else {
                    (stem(Path::new(&file))?, Path::new(&file))
                };
                let r = load(path)?;
                if takes == 1 {
                    list.push((key.to_owned(), r))
                } else {
                    list = design::variations(&r, takes, seed, key, cents, gain_db, &only)?
                }
            }
            println!(
                "{}",
                design::audition(&list, &out, bank.as_deref(), gap_ms, &mut src)?
            )
        }
    }
    Ok(())
}
fn main() {
    if let Err(err) = run() {
        eprintln!("foley: {err:#}");
        std::process::exit(1)
    }
}
