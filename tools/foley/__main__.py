"""Foley for Susuki. Run python tools/foley --help from the repository root."""
import argparse
import json
from pathlib import Path
import sys

import recipes


def arguments(argv):
    parser = argparse.ArgumentParser(description="Generate, edit and pack Susuki sounds.")
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("effects", help="list effects and positional parameters")
    scan = commands.add_parser("inspect", help="measure WAVs after mono conversion to 44.1 kHz")
    scan.add_argument("files", nargs="+", type=Path)
    for name, description in [
        ("generate", "TinyAudio-MF sound effects (optional CPU model)"),
        ("speak", "Pocket TTS English dialogue (optional CPU model)"),
        ("process", "edit a WAV, preserving the original"),
        ("mix", "build layers inline or render an existing recipe"),
        ("pack", "bundle named WAVs into one indexed game bank"),
        ("demo", "build the field showcase bank without models"),
    ]:
        cmd = commands.add_parser(name, help=description)
        if name in ("generate", "speak"):
            cmd.add_argument("text")
            cmd.add_argument("--seed", type=int, default=7)
            cmd.add_argument("--takes", type=int, choices=range(1, 17), default=1, metavar="1..16")
        if name == "generate":
            cmd.add_argument("--model-dir", type=Path, help="local cpu/standard folder")
        if name == "speak":
            cmd.add_argument("--voice", default="alba", help="built-in Pocket TTS voice")
        if name == "process":
            cmd.add_argument("input", type=Path)
        if name == "mix":
            cmd.add_argument("input", type=Path, nargs="?", help="optional JSON file, - for stdin or built-in name")
            cmd.add_argument("--layer", action="append", nargs="+", default=[], metavar="TOKEN",
                             help="NAME SOURCE [options] [effects], repeatable. Sources: string, impact, texture, noise, sine, fm, engine, "
                                  "wav PATH, tiny PROMPT, speech TEXT. Example: --layer hit sine hz=185:43 ms=240 db=-3")
            cmd.add_argument("--marker", action="append", default=[], metavar="NAME=MS",
                             help="mark a cue boundary and use at=NAME or at=NAME+MS on layers")
            cmd.add_argument("--duration", action="append", default=[], metavar="NAME=MS",
                             help="change the span from this marker to the next")
            cmd.add_argument("--save", type=Path, help="save a reusable JSON recipe")
            cmd.add_argument("--cache", type=Path, default=Path("out/foley-cache"),
                             help="local dry takes for tiny and speech layers")
            cmd.add_argument("--describe", action="store_true", help="list layers and markers without rendering")
            cmd.add_argument("--gain", action="append", default=[], metavar="NAME=DB",
                             help="change a layer by this many dB (repeatable)")
            cmd.add_argument("--charge-ms", type=float, help="shorthand for --duration charge=MS (400 to 6000)")
            cmd.add_argument("--bank", type=Path, help="directly pack named marker sections into this file")
            cmd.add_argument("--solo", action="append", default=[], help="include this layer (repeatable)")
            cmd.add_argument("--mute", action="append", default=[], help="skip this layer (repeatable)")
            cmd.add_argument("--stems", type=Path, help="directory for aligned float WAVs before master FX")
            cmd.add_argument("--split", type=Path, help="directory for separate cues cut at recipe markers")
        if name == "pack":
            cmd.add_argument("files", type=Path, nargs="+")
        if name not in ("pack", "demo"):
            cmd.add_argument("--fx", nargs="+", default=[], metavar="EFFECT",
                             help="ordered chain, e.g. trim highpass=70 fade=1,20 peak=-2")
        cmd.add_argument("-o", "--out", type=Path, required=name != "mix", help="output .wav, .ogg or .flac")
        cmd.add_argument("--quality", type=int, choices=range(11), default=4, metavar="0..10",
                         help="Ogg Vorbis quality (default 4)")
        cmd.add_argument("--force", action="store_true", help="replace existing outputs")
    return parser.parse_args(argv)


def mix(args):
    source, recipe, layers = recipes.load(args)
    root = source.parent if source else Path(".")
    if args.describe:
        yield recipes.describe(recipe, layers)
        return
    if not (args.out or args.bank or args.save):
        raise ValueError("Provide -o for a mixdown, --bank for a game bank or --save for a recipe")
    inputs = [root/layer["file"] for layer in layers.values() if "file" in layer]
    if source:
        inputs.append(source)
    if args.save:
        if args.save.suffix != ".json" or args.save.resolve() in {p.resolve() for p in inputs}:
            raise ValueError("--save needs a separate .json destination")
        if args.save.exists() and not args.force:
            raise FileExistsError(f"{args.save} exists. Pick a different name or pass --force")
        inputs.append(args.save)
    if args.out or args.bank:
        import assets
        import dsp
        import sources
        for path in (args.out, args.bank):
            if path:
                assets.preflight(path, args.force, inputs)
                inputs.extend([path, assets.index_path(path)])
        stems = {} if args.out or args.stems or args.split else None
        cache = sources.LayerCache(args.cache)
        audio = assets.render(recipe, root, solo=args.solo, mute=args.mute, stems=stems, cache=cache)
        markers = recipe.get("markers")
        if args.bank:
            cuts = assets.sections(markers, len(audio))
            bank, index = assets.pack((name, audio[start:end]) for name, (start, end) in cuts.items())
        if args.stems or args.split:
            assets.export_parts(audio, stems, markers, stem_dir=args.stems, split_dir=args.split,
                                force=args.force, inputs=inputs)
        usage = {"cache_hits": cache.hits, "generated": cache.renders}
        if args.bank:
            # Keep layer details and prompts out of the shipped index.
            yield {**assets.save(args.bank, bank, index, args.quality), **usage}
        if args.out:
            info = {"input": str(source) if source else None, "recipe": recipe,
                    "solo": args.solo, "mute": args.mute,
                    "tracks": {name: {"start_frame": start, **dsp.stats(x)}
                               for name, (start, x) in stems.items()}}
            yield {**assets.save(args.out, audio, info, args.quality), **usage}
    if args.save:
        recipes.save(args.save, recipe, root, args.force)
        yield {"recipe_path": str(args.save), "layers": len(layers)}


def run(args):
    if args.action == "mix":
        yield from mix(args)
        return
    try:
        import assets
        import dsp
    except ImportError as err:
        raise RuntimeError(f"{err}. Install with python -m pip install -r tools/foley/requirements.txt") from err
    if args.action == "effects":
        print(*dsp.catalog(), sep="\n")
        return
    if args.action == "inspect":
        for path in args.files:
            yield {"path": str(path), **dsp.stats(dsp.read(path))}
        return
    path = args.out
    if args.action in ("generate", "speak"):
        if not args.text.strip() or not 0 <= args.seed < 2**63:
            raise ValueError("Provide non-empty text and a nonnegative seed below 2^63")
        paths = [path if args.takes == 1 else path.with_name(f"{path.stem}-{i+1:02}{path.suffix}")
                 for i in range(args.takes)]
        for target in paths:
            assets.preflight(target, args.force)
        import sources
        model = (sources.TinyAudio(args.model_dir) if args.action == "generate"
                 else sources.Pocket(args.voice))
        for i, target in enumerate(paths):
            seed = args.seed+i
            audio = dsp.mono(*model.render(args.text, seed))
            fx = args.fx or ["peak=-1"]
            info = {**model.info, "prompt": args.text, "seed": seed, "fx": fx}
            yield assets.save(target, dsp.apply(audio, fx), info, args.quality)
        return
    if args.action == "pack":
        assets.preflight(path, args.force, args.files)
        audio, info = assets.pack((p.stem, dsp.read(p)) for p in args.files)
    elif args.action == "demo":
        import showcase
        assets.preflight(path, args.force, showcase.samples())
        audio, info = assets.pack(showcase.sounds())
    else:
        assets.preflight(path, args.force, [args.input])
        audio = dsp.apply(dsp.read(args.input), args.fx)
        info = {"input": str(args.input), "fx": args.fx}
    yield assets.save(path, audio, info, args.quality)


if __name__ == "__main__":
    args = arguments(sys.argv[1:])
    try:
        for result in run(args):
            print(json.dumps(result, allow_nan=False), flush=True)
    except (ValueError, OSError, RuntimeError, TypeError, KeyError, ImportError) as err:
        sys.exit(f"foley: {err}")
