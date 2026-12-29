"""Compile agent commands and JSON into the same editable mix. No model or DSP imports."""
import copy
import json
import os
from pathlib import Path
import re
import sys
import zlib


def valid_names(names):
    """Layer names double as portable filenames, including on case-insensitive systems."""
    seen = set()
    for name in names:
        if (not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,62}", name)
                or re.fullmatch(r"CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9]", name, re.I)):
            raise ValueError(f"Invalid track name {name!r}. Use letters, numbers, - or _")
        if name.lower() in seen:
            raise ValueError(f"Duplicate track name {name}")
        seen.add(name.lower())


def tracks(recipe):
    if not isinstance(recipe, dict) or set(recipe) - {"layers", "fx", "markers"}:
        raise ValueError("A recipe contains layers, optional fx and optional markers")
    layers = recipe.get("layers")
    if not isinstance(layers, list) or not layers:
        raise ValueError("Supply a recipe or at least one --layer NAME SOURCE")
    result = []
    for i, layer in enumerate(layers):
        keys = {"name", "file", "synth", "generate", "at", "fx", "gain_db", "envelope"}
        if (not isinstance(layer, dict) or set(layer) - keys
                or len({"file", "synth", "generate"} & set(layer)) != 1):
            raise ValueError(f"Layer {i+1} needs exactly one source: file, synth or generate")
        if not isinstance(layer.get("fx", []), list) or not all(isinstance(s, str) for s in layer.get("fx", [])):
            raise ValueError(f"Layer {i+1} fx must be a list")
        if "file" in layer:
            if not isinstance(layer["file"], str) or not layer["file"]:
                raise ValueError(f"Layer {i+1} needs a WAV path")
        else:
            spec = layer.get("synth", layer.get("generate"))
            if not isinstance(spec, dict) or "kind" not in spec:
                raise ValueError(f"Layer {i+1} needs a source kind")
            seed = spec.get("seed", 7)
            if not isinstance(seed, int) or not 0 <= seed < 2**63:
                raise ValueError(f"Layer {i+1} needs a nonnegative integer seed below 2^63")
            if "generate" in layer:
                text = spec.get("text")
                if spec["kind"] not in ("tiny", "speech") or not isinstance(text, str) or not text.strip():
                    raise ValueError(f"Layer {i+1} needs a tiny or speech source and non-empty text")
        result.append((layer.get("name", f"layer-{i+1:02}"), layer))
    valid_names(name for name, _ in result)
    return dict(result)


def number(value, low, high):
    n = float(value)
    if not low <= n <= high:
        raise ValueError(f"Expected {low}..{high}, got {value!r}")
    return n


def pairs(specs):
    for spec in specs:
        name, sep, value = spec.partition("=")
        if not (name and sep and value):
            raise ValueError(f"Expected NAME=VALUE, got {spec!r}")
        yield name, value


PHYSICAL = {
    "string": {"position": (.01, .99), "stiffness": (0, .02), "hardness": (0, 1), "damping": (0, 1)},
    "impact": {"hardness": (0, 1), "damping": (0, 1)},
    "texture": {"density": (1, 2000), "grain": (.5, 120), "spread": (0, 36)},
}
CONTROLS = {"db", "ms", "at", "hz", "ratio", "index", "end_index", "seed", "voice", "modes"}
CONTROLS.update(key for controls in PHYSICAL.values() for key in controls)


def inline(words, root):
    """--layer NAME SOURCE [source argument] [key=value ...] [effects ...]."""
    if len(words) < 2:
        raise ValueError("--layer needs a name and a source")
    name, kind, *tokens = words
    layer = {"name": name}
    synth = kind in ("noise", "sine", "fm", "engine") or kind in PHYSICAL
    if not synth and kind not in ("wav", "tiny", "speech"):
        raise ValueError(f"{name}: choose noise, sine, fm, engine, string, impact, texture, wav, tiny or speech")
    if not synth:
        if not tokens or not tokens[0].strip():
            raise ValueError(f"{name}: supply a WAV path or quoted prompt")
        source = tokens.pop(0)
    opts, fx = {}, []
    for token in tokens:
        key, sep, value = token.partition("=")
        if key in CONTROLS:
            if key in opts or not sep or not value:
                raise ValueError(f"{name}: expected one {key}=VALUE")
            opts[key] = value
        else:
            fx.append(token)
    if "at" in opts:
        layer["at"] = opts.pop("at")
    if "db" in opts:
        layer["gain_db"] = number(opts.pop("db"), -150, 60)
    if synth:
        ms = number(opts.pop("ms", 250), 1 if kind in PHYSICAL else .1, 60000)
        data = {"kind": kind, "ms": ms}
        if kind != "noise" and "hz" in opts:
            start, _, end = opts.pop("hz").partition(":")
            bounds = (20, 18000) if kind in PHYSICAL else (1, 21000)
            data["start_hz"] = number(start, *bounds)
            if end:
                if kind == "impact":
                    raise ValueError(f"{name}: impact needs one fixed hz")
                data["end_hz"] = number(end, *bounds)
        if kind == "fm":
            for key in ("ratio", "index", "end_index"):
                if key in opts:
                    data[key] = number(opts.pop(key), .01, 20) if key == "ratio" else number(opts.pop(key), 0, 24)
        for key, bounds in PHYSICAL.get(kind, {}).items():
            if key in opts:
                data[key] = number(opts.pop(key), *bounds)
        if kind == "impact" and "modes" in opts:
            data["modes"] = [number(v, .05, 100) for v in opts.pop("modes").split(",")]
            if len(data["modes"]) > 32:
                raise ValueError(f"{name}: use at most 32 modes")
        if kind in ("noise", "engine") or kind in PHYSICAL:
            data["seed"] = int(opts.pop("seed", zlib.crc32(name.encode())))
        layer["synth"] = data
        if kind not in PHYSICAL and not any(f == "fade" or f.startswith("fade=") for f in fx):
            fx.insert(0, f"fade={min(1, ms*.1):g},{ms*.8:g}")
    else:
        if kind == "wav":
            layer["file"] = os.path.relpath(Path(source).resolve(), root)
        else:
            data = {"kind": kind, "text": source, "seed": int(opts.pop("seed", 7))}
            if kind == "speech":
                data["voice"] = opts.pop("voice", "alba")
            layer["generate"] = data
            if not any(f.split("=")[0] in ("cut", "trim", "isolate") for f in fx):
                fx.insert(0, "trim=-35,3")
        if "ms" in opts:
            ms = number(opts.pop("ms"), .1, 60000)
            fx.extend([f"cut=0,{ms}", f"fade=0,{min(15, ms*.25)}"])
    if opts:
        raise ValueError(f"{name}: unsupported {kind} controls {list(opts)}")
    layer["fx"] = fx
    return layer


def retime(recipe, section, duration):
    """Scale a bounded section. Subsequent cues move intact, preserving their offsets."""
    markers = recipe.get("markers", {})
    ordered = sorted(markers, key=markers.get)
    if section not in ordered[:-1]:
        raise ValueError(f"Duration needs a section with a following marker. Choose from {ordered[:-1]}")
    start = markers[section]
    stop = markers[ordered[ordered.index(section)+1]]
    delta = duration - (stop-start)
    ratio = duration / (stop-start)
    for name in ordered:
        if markers[name] >= stop:
            markers[name] += delta
    for layer in recipe["layers"]:
        at = layer.get("at", 0)
        if at >= stop:
            layer["at"] = at+delta
        elif at >= start:
            layer["at"] = start + (at-start)*ratio
            if "synth" not in layer:
                continue
            layer["synth"]["ms"] *= ratio
            if "envelope" in layer:
                layer["envelope"] = [[ms*ratio, db] for ms, db in layer["envelope"]]
            for i, fx in enumerate(layer.get("fx", [])):
                if fx.startswith("fade="):
                    values = (float(v)*ratio for v in fx[5:].split(","))
                    layer["fx"][i] = "fade="+",".join(map(str, values))
            # Effect tails use real time. Leave a clean edge for the next event.
            if ratio < 1 and any(f.split("=")[0] in ("delay", "reverb", "resonate") for f in layer.get("fx", [])):
                remaining = start+duration-layer["at"]
                layer["fx"].extend([f"cut=0,{remaining}", f"fade=0,{min(30,remaining/4)}"])


def timeline(markers):
    if not isinstance(markers, dict) or not markers:
        raise ValueError("Provide at least one marker")
    valid_names(markers)
    positions = sorted(round(number(t, 0, 60000)*44.1) for t in markers.values())
    if positions[0] != 0 or len(set(positions)) != len(positions):
        raise ValueError("Markers must have unique frame positions starting at zero")


def load(args):
    source = args.input
    if source is None:
        recipe = {"layers": [], "fx": ["peak=-2"]}
    elif str(source) == "-":
        source = None
        recipe = json.load(sys.stdin)
    else:
        if source.parent == Path(".") and not source.suffix and not source.exists():
            source = Path(__file__).with_name(source.name+".json")
        recipe = json.loads(source.read_text(encoding="utf-8-sig"))
    root = source.parent if source else Path(".")
    if not isinstance(recipe, dict) or not isinstance(recipe.get("layers"), list):
        raise ValueError("A mix needs a layers array")
    if not isinstance(recipe.get("fx", []), list):
        raise ValueError("Master fx must be a list")
    recipe["layers"].extend(inline(words, root) for words in args.layer)
    by_name = tracks(recipe)
    if "markers" in recipe and not isinstance(recipe["markers"], dict):
        raise ValueError("Markers must be an object with named start times in ms")
    for name, value in pairs(args.marker):
        marks = recipe.setdefault("markers", {})
        if name in marks:
            raise ValueError(f"Duplicate marker {name}")
        marks[name] = number(value, 0, 60000)
    if args.bank and "markers" not in recipe:
        recipe["markers"] = {args.bank.stem: 0}
    marks = recipe.get("markers", {})
    if "markers" in recipe:
        timeline(marks)
    resolve_positions(by_name, marks)
    if args.charge_ms is not None:
        retime(recipe, "charge", number(args.charge_ms, 400, 6000))
    for name, value in pairs(args.duration):
        retime(recipe, name, number(value, 1, 60000))
    if args.duration or args.charge_ms is not None:
        timeline(marks)
    for name, value in pairs(args.gain):
        if name not in by_name:
            raise ValueError(f"Unknown layer {name}. Choose from {list(by_name)}")
        layer = by_name[name]
        layer["gain_db"] = number(layer.get("gain_db", 0) + float(value), -150, 60)
    if args.fx:
        recipe.setdefault("fx", []).extend(args.fx)
    return source, recipe, by_name


def resolve_positions(by_name, marks):
    for layer in by_name.values():
        at = layer.get("at", 0)
        if isinstance(at, str):
            anchor, _, offset = at.partition("+")
            if anchor in marks:
                at = marks[anchor] + float(offset or 0)
            else:
                try:
                    at = float(at)
                except ValueError:
                    raise ValueError(f"Unknown position {at!r}. Choose a time or marker {list(marks)}") from None
        if "at" in layer:
            layer["at"] = number(at, 0, 60000)


def describe(recipe, layers):
    return {"markers_ms": recipe.get("markers", {}), "layers": {
        name: {"at_ms": layer.get("at", 0), "gain_db": layer.get("gain_db", 0),
               "source": layer.get("file") or layer.get("synth", layer.get("generate", {})).get("kind")}
        for name, layer in layers.items()}}


def save(path, recipe, root, force):
    """Keep local WAV references valid when a mix is saved into another folder."""
    saved = copy.deepcopy(recipe)
    for layer in saved["layers"]:
        if "file" in layer:
            layer["file"] = Path(os.path.relpath((root/layer["file"]).resolve(), path.parent)).as_posix()
    data = json.dumps(saved, indent=2, allow_nan=False)+"\n"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w" if force else "x", encoding="utf-8") as file:
        file.write(data)
