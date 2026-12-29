"""Load layers, run effect chains and export game-ready mono files."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

import numpy as np
from scipy.io import wavfile

import dsp


def render(recipe, root=Path(".")):
    if not isinstance(recipe, dict) or set(recipe) - {"layers", "fx"}:
        raise ValueError("A recipe contains layers and optional fx")
    layers = recipe.get("layers")
    if not isinstance(layers, list) or not layers:
        raise ValueError("Expected at least one layer")
    out = np.zeros(0)
    for layer in layers:
        if (not isinstance(layer, dict) or set(layer) - {"file", "synth", "at", "fx"}
                or ("file" in layer) == ("synth" in layer)):
            raise ValueError("Use file or synth with optional at and fx in each layer")
        if "file" in layer:
            x = dsp.read(root / layer["file"])
        else:
            x = dsp.synth(**layer["synth"])
        x = dsp.apply(x, layer.get("fx", []))
        start = dsp.frames(layer.get("at", 0))
        end = dsp.between(start + len(x), 1, dsp.frames(dsp.MAX_MS))
        if end > len(out):
            out = np.pad(out, (0, end-len(out)))
        out[start:end] += x
    return dsp.apply(out, recipe.get("fx", []))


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
