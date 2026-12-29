"""Load layers, run effect chains and export game-ready mono files."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import numpy as np
from scipy.io import wavfile

if __package__:
    from . import dsp, recipes
else:
    import dsp
    import recipes


def render(recipe, root=Path("."), *, solo=(), mute=(), stems=None, cache=None):
    tracks = recipes.tracks(recipe)
    names = list(tracks)
    unknown = (set(solo) | set(mute)) - set(names)
    if unknown:
        raise ValueError(f"Unknown layers: {sorted(unknown)}. Choose from {names}")
    active = [(name, layer) for name, layer in tracks.items()
              if (not solo or name in solo) and name not in mute]
    if not active:
        raise ValueError("No active layers")
    if any("generate" in layer for _, layer in active):
        # A typo or missing WAV in a later track should never cost a model run.
        list(dsp.chain(recipe.get("fx", [])))
        for name, layer in active:
            list(dsp.chain(layer.get("fx", [])))
            if "file" in layer and not (root/layer["file"]).is_file():
                raise ValueError(f"Layer {name}: missing WAV {root/layer['file']}")
    out = np.zeros(0)
    for name, layer in active:
        try:
            if "file" in layer:
                x = dsp.read(root / layer["file"])
            elif "generate" in layer:
                if cache is None:
                    raise ValueError("Supply a layer cache to enable generated sources")
                x = cache.get(**layer["generate"])
            else:
                x = dsp.synth(**layer["synth"])
            x = dsp.apply(x, layer.get("fx", []))
            if "envelope" in layer:
                x = dsp.envelope(x, layer["envelope"])
            if "gain_db" in layer:
                x = dsp.gain(x, layer["gain_db"])
            start = dsp.frames(layer.get("at", 0))
            end = dsp.between(start + len(x), 1, dsp.frames(dsp.MAX_MS))
        except (ValueError, TypeError, OSError) as exc:
            raise ValueError(f"Layer {name}: {exc}") from exc
        if stems is not None:
            stems[name] = (start, x)
        if end > len(out):
            out = np.pad(out, (0, end-len(out)))
        out[start:end] += x
    return dsp.apply(out, recipe.get("fx", []))


def sections(markers, length):
    """Named starts on the final timeline, with no gaps or duplicate boundary samples."""
    if not isinstance(markers, dict) or not markers:
        raise ValueError("Set markers in the recipe to split this mix")
    recipes.valid_names(markers)
    starts = sorted((dsp.frames(ms), name) for name, ms in markers.items())
    ends = [at for at, _ in starts[1:]] + [length]
    if starts[0][0] != 0 or any(at >= end for (at, _), end in zip(starts, ends)):
        raise ValueError("Markers must start at zero and use distinct frames inside the final mix")
    return {name: (at, end) for (at, name), end in zip(starts, ends)}


def export_parts(audio, stems, markers, *, stem_dir, split_dir, force, inputs):
    """Preflight every destination first, including aliases of an input or of the master."""
    parts = {}
    reserved = list(inputs)

    def reserve(target, part):
        preflight(target, force, reserved)
        reserved.append(target)
        parts[target] = part

    if stem_dir:
        for name, part in stems.items():
            reserve(stem_dir / (name+".wav"), part)
    if split_dir:
        for name, (start, end) in sections(markers, len(audio)).items():
            reserve(split_dir / (name+".wav"), (None, dsp.pcm(audio[start:end])))
    if not parts:
        return
    dsp.pcm(audio)
    # Float stems leave enough headroom to preserve the pre-master mix, including peaks over 0 dBFS.
    length = max(at + len(x) for at, x in stems.values())
    for target, (start, x) in parts.items():
        if start is not None:
            x = np.pad(x.astype(np.float32), (start, length-start-len(x)))
        target.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=target.parent) as temp:
            temp_path = Path(temp)/target.name
            wavfile.write(temp_path, dsp.RATE, x)
            os.replace(temp_path, target)


def encode(path, samples, quality):
    if path.suffix == ".wav":
        wavfile.write(path, dsp.RATE, samples)
        return
    codec = (["-c:a", "libvorbis", "-q:a", str(quality)] if path.suffix == ".ogg"
             else ["-c:a", "flac", "-compression_level", "8", "-metadata_header_padding", "0"])
    try:
        job = subprocess.run(["ffmpeg", "-v", "error", "-f", "s16le", "-ar", str(dsp.RATE),
                              "-ac", "1", "-i", "pipe:0", *codec, str(path)],
                             input=samples.astype("<i2").tobytes(), stderr=subprocess.PIPE)
    except FileNotFoundError as e:
        raise RuntimeError("Install ffmpeg for compressed output or write .wav") from e
    if job.returncode:
        raise RuntimeError(job.stderr.decode(errors="replace").strip())


def index_path(path):
    return path.with_name(path.name + ".json")


def preflight(path, force, inputs=()):
    if path.suffix not in (".wav", ".ogg", ".flac"):
        raise ValueError("Choose .wav, .ogg (Vorbis) or .flac")
    sources = {p.resolve() for p in inputs}
    for target in (path, index_path(path)):
        if target.resolve() in sources:
            raise ValueError(f"Refusing to overwrite input {target}")
        if target.exists() and not force:
            raise FileExistsError(f"{target} exists. Pick a different name or pass --force")


def save(path, audio, metadata, quality=4):
    path.parent.mkdir(parents=True, exist_ok=True)
    samples = dsp.pcm(audio)
    info = {"format": 1, **metadata, "pcm": dsp.stats(samples.astype(float)/32768)}
    if path.suffix == ".ogg":
        info["vorbis_quality"] = quality
    with tempfile.TemporaryDirectory(dir=path.parent) as temp:
        target = Path(temp)/path.name
        encode(target, samples, quality)
        info["bytes"] = target.stat().st_size
        sidecar = index_path(target)
        sidecar.write_text(json.dumps(info, indent=2, allow_nan=False)+"\n", encoding="utf-8")
        os.replace(target, path)
        os.replace(sidecar, index_path(path))
    return {"path": str(path), **info}


def pack(items):
    """Separate sounds with silent guards to contain transform codec pre-echo."""
    guard = np.zeros(2048)
    parts = [guard]
    start = len(guard)
    clips = {}
    for name, audio in items:
        if name in clips:
            raise ValueError(f"Duplicate clip name {name}")
        dsp.pcm(audio)
        clips[name] = [start, len(audio)]
        parts.extend((audio, guard))
        start += len(audio)+len(guard)
        dsp.between(start, 1, dsp.frames(dsp.MAX_MS))
    if not clips:
        raise ValueError("Can't pack an empty bank")
    return np.concatenate(parts), {"clips": clips, "rate": dsp.RATE}
