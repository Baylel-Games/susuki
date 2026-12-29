"""Python helpers for writing, varying and comparing ordinary Foley recipes."""
import copy
from pathlib import Path
import random
import tempfile

import numpy as np

from . import assets, dsp, recipes, sources


def layer(name, kind, source=None, *, hz=None, at=0, db=0, fx=(), envelope=None, **controls):
    """Build one JSON-compatible layer using the same defaults and units as --layer."""
    words = [name, kind]
    if kind in ("wav", "speech", "tiny"):
        if source is None:
            raise ValueError(f"{name}: provide a path or text")
        words.append(str(source))
    elif source is not None:
        raise ValueError(f"{name}: unexpected source for {kind}")
    if hz is not None:
        controls["hz"] = ":".join(map(str, hz)) if isinstance(hz, (list, tuple)) else hz
    if isinstance(controls.get("modes"), (tuple, list)):
        controls["modes"] = ",".join(map(str, controls["modes"]))
    unknown = set(controls) - recipes.CONTROLS
    if unknown:
        raise ValueError(f"{name}: unknown controls {sorted(unknown)}")
    words += [f"{k}={v}" for k, v in controls.items()]
    words += [f"at={at}", f"db={db}"]
    words.extend([fx] if isinstance(fx, str) else fx)
    result = recipes.inline(words, Path("."))
    if envelope is not None:
        result["envelope"] = [list(point) for point in envelope]
    result["at"] = at if isinstance(at, str) else recipes.number(at, 0, 60000)
    return result


def variations(recipe, count, *, seed=7, name="take", cents=25, gain_db=1, only=None):
    """Return independent recipes. Take 1 is the reference. Keep events and model takes fixed."""
    if not isinstance(count, int) or not 1 <= count <= 64:
        raise ValueError("Choose 1..64 takes")
    dsp.between(cents, 0, 1200)
    dsp.between(gain_db, 0, 24)
    tracks = recipes.tracks(recipe)
    if isinstance(only, str):
        only = [only]
    selected = set(tracks if only is None else only)
    if not selected or selected - tracks.keys():
        raise ValueError(f"Select layers from {list(tracks)}")
    takes = {}
    for i in range(1, count+1):
        take = copy.deepcopy(recipe)
        takes[f"{name}-{i:02}"] = take
        if i == 1:
            continue
        # A shared tuning change preserves intervals. Layer RNGs survive reordering.
        tuning = random.Random(f"{seed}/{i}").uniform(-cents, cents)
        for key, part in recipes.tracks(take).items():
            if key not in selected:
                continue
            rng = random.Random(f"{seed}/{i}/{key}")
            spec = part.get("synth")
            if spec is not None:
                if spec["kind"] in ("noise", "engine", *recipes.PHYSICAL):
                    spec["seed"] = rng.getrandbits(31)
                if spec["kind"] != "noise" and tuning:
                    spec.setdefault("start_hz", 440)
                    for field in ("start_hz", "end_hz"):
                        if spec.get(field) is not None:
                            spec[field] *= 2**(tuning/1200)
            if gain_db:
                part["gain_db"] = dsp.between(part.get("gain_db", 0) + rng.uniform(-gain_db, gain_db), -150, 60)
    recipes.valid_names(takes)
    return takes


def _resolve(recipe):
    resolved = copy.deepcopy(recipe)
    if "markers" in resolved:
        recipes.timeline(resolved["markers"])
    recipes.resolve_positions(recipes.tracks(resolved), resolved.get("markers", {}))
    return resolved


def render(recipe, root=Path("."), *, cache=Path("out/foley-cache"), **options):
    """Render a recipe to a mono float array, optionally with solo, mute, stems or cache."""
    if not isinstance(cache, sources.LayerCache):
        cache = sources.LayerCache(Path(cache))
    return assets.render(_resolve(recipe), Path(root), cache=cache, **options)


def _level(x):
    """Loudest 50 ms RMS. Trailing silence and reverb length shouldn't win a comparison."""
    n = dsp.frames(50)
    power = np.cumsum(np.r_[0., x*x])
    energy = power[-1] if len(x) <= n else np.max(power[n:] - power[:-n])
    return np.sqrt(energy/n)


def audition(takes, folder, *, bank=None, gap_ms=300, root=Path("."), cache=Path("out/foley-cache")):
    """Compare named recipes in order. Match preview levels only. Save editable takes and optional bank."""
    folder, root = Path(folder), Path(root)
    if folder.exists():
        raise FileExistsError(f"Choose a fresh audition folder: {folder}")
    if bank not in (None, "ogg", "wav", "flac"):
        raise ValueError("Choose ogg, wav or flac for the bank")
    if not takes:
        raise ValueError("Provide at least one named recipe")
    recipes.valid_names(takes)
    gap = dsp.frames(gap_ms)
    length = gap * (len(takes)-1)
    dsp.between(length, 0, dsp.frames(dsp.MAX_MS))
    session = sources.LayerCache(Path(cache))
    mixes = {}
    sections = {}
    warnings = {}
    for name, recipe in takes.items():
        resolved = _resolve(recipe)
        x = assets.render(resolved, root, cache=session)
        dsp.pcm(x)
        length += len(x)
        dsp.between(length, 1, dsp.frames(dsp.MAX_MS))
        mixes[name] = (x, resolved, _level(x))
        marks = resolved.get("markers", {name: 0})
        warnings[name] = []
        for cue, (start, end) in assets.sections(marks, len(x)).items():
            label = name if len(marks) == 1 else f"{name}-{cue}"
            if bank:
                if label in sections:
                    raise ValueError(f"Duplicate bank cue {label}")
                sections[label] = x[start:end]
            # A cut to or from silence can click even in an otherwise clean master.
            for edge, frame in (("start", start), ("end", end-1)):
                if abs(x[frame]) > .01:
                    warnings[name].append({"cue": label, "edge": edge, "frame": frame,
                                           "dbfs": dsp.decibels(abs(x[frame]))})
    # One target gives all the previews at least 2 dB of peak headroom.
    target = dsp.db(-2)*min(level/np.max(np.abs(x)) for x, _, level in mixes.values())
    preview = np.zeros(length)
    report = {}
    start = 0
    for name, (x, _, level) in mixes.items():
        preview[start:start+len(x)] = x*(target/level)
        report[name] = {**dsp.stats(x), "start_frame": start, "preview_gain_db": dsp.decibels(target/level),
                        "edge_warnings": warnings[name]}
        start += len(x)+gap
    folder.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent) as temp:
        dest = Path(temp)
        for name, (x, recipe, _) in mixes.items():
            recipes.save(dest/"recipes"/f"{name}.json", recipe, root, False)
            assets.save(dest/"masters"/f"{name}.wav", x, {})
        if bank:
            recipes.valid_names(sections)
            packed, index = assets.pack(sections.items())
            assets.save(dest/f"bank.{bank}", packed, index, 6)
        assets.save(dest/"preview.wav", preview, {"takes": report})
        dest.rename(folder)
    return report
