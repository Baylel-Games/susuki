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
        ("mix", "render a JSON recipe or the built-in laser preset"),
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
        if name in ("process", "mix"):
            cmd.add_argument("input", type=Path)
        if name == "mix":
            cmd.add_argument("--describe", action="store_true", help="list layers and markers without rendering")
            cmd.add_argument("--gain", action="append", default=[], metavar="NAME=DB",
                             help="change a layer by this many dB (repeatable)")
            cmd.add_argument("--charge-ms", type=float, help="laser windup in ms (400 to 6000)")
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


def run(args):
    if args.action == "mix":
        if args.describe:
            yield recipes.describe(args)
            return
        if not (args.out or args.bank):
            raise ValueError("Provide -o for a mixdown, --bank for a game bank, or both")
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
        if args.action == "mix":
            source, recipe, _ = recipes.load(args)
        else:
            source = args.input
            recipe = {"layers": [{"file": source.name}]}
        root = source.parent
        inputs = [root/layer["file"] for layer in recipe["layers"]
                  if isinstance(layer, dict) and "file" in layer]
        inputs.append(source)
        if path:
            assets.preflight(path, args.force, inputs)
            inputs.extend([path, assets.index_path(path)])
        info = {"input": str(args.input), "recipe": recipe, "fx": args.fx}
        if args.action == "mix":
            if args.bank:
                assets.preflight(args.bank, args.force, inputs)
                inputs.extend([args.bank, assets.index_path(args.bank)])
            stems = {}
            mix = assets.render(recipe, root, solo=args.solo, mute=args.mute, stems=stems)
            audio = dsp.apply(mix, args.fx)
            info.update(solo=args.solo, mute=args.mute)
            info["tracks"] = {name: {"start_frame": start, **dsp.stats(x)}
                              for name, (start, x) in stems.items()}
            markers = recipe.get("markers")
            if args.bank:
                cuts = assets.sections(markers, len(audio))
                bank, index = assets.pack((name, audio[start:end]) for name, (start, end) in cuts.items())
            assets.export_parts(audio, stems, markers,
                                stem_dir=args.stems, split_dir=args.split,
                                force=args.force, inputs=inputs)
            if args.bank:
                yield assets.save(args.bank, bank, index, args.quality)
                if not path:
                    return
        else:
            audio = dsp.apply(assets.render(recipe, root), args.fx)
    yield assets.save(path, audio, info, args.quality)


if __name__ == "__main__":
    args = arguments(sys.argv[1:])
    try:
        for result in run(args):
            print(json.dumps(result, allow_nan=False), flush=True)
    except (ValueError, OSError, RuntimeError, TypeError, KeyError, ImportError) as err:
        sys.exit(f"foley: {err}")
