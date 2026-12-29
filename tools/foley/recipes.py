"""Resolve preset shorthand and edits before loading any audio or model code."""
import json
import math
from pathlib import Path


def charge_time(recipe, duration):
    """Retune only the laser's windup. Nothing stretches the release or its transients."""
    if not 400 <= duration <= 6000:
        raise ValueError("--charge-ms must be between 400 and 6000")
    original = recipe["markers"]["blast"]
    recipe["markers"]["blast"] = duration
    ratio = duration / original
    for layer in recipe["layers"]:
        at = layer.get("at", 0)
        if at >= original:
            layer["at"] = duration + (at-original)
            continue
        layer["at"] = at*ratio
        layer["synth"]["ms"] *= ratio
        if "envelope" in layer:
            layer["envelope"] = [[ms*ratio, db] for ms, db in layer["envelope"]]
        for i, fx in enumerate(layer.get("fx", [])):
            if fx.startswith("fade="):
                a, b = map(float, fx[5:].split(","))
                layer["fx"][i] = f"fade={a*ratio},{b*ratio}"
        # The switch has a fixed room tail. Keep it clear of the launch at short settings.
        if layer["name"] == "ignition" and duration < 650:
            layer["fx"].extend([f"cut=0,{duration*.9}", "fade=0,30"])


def load(args):
    laser = args.input == Path("laser")
    path = Path(__file__).with_name("laser.json") if laser else args.input
    recipe = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(recipe, dict) or not isinstance(recipe.get("layers"), list):
        raise ValueError("A mix needs a layers array")
    by_name = {}
    for i, layer in enumerate(recipe["layers"]):
        if not isinstance(layer, dict):
            raise ValueError(f"Expected an object for layer {i+1}")
        name = layer.get("name", f"layer-{i+1:02}")
        if name in by_name:
            raise ValueError(f"Duplicate layer {name}")
        by_name[name] = layer
    if args.charge_ms is not None:
        if not laser:
            raise ValueError("--charge-ms requires the built-in laser preset")
        charge_time(recipe, args.charge_ms)
    for spec in args.gain:
        name, sep, level = spec.partition("=")
        if not sep or name not in by_name:
            raise ValueError(f"Use --gain NAME=DB. Choose from {list(by_name)}")
        layer = by_name[name]
        value = layer.get("gain_db", 0) + float(level)
        if not math.isfinite(value) or not -150 <= value <= 60:
            raise ValueError(f"Invalid resulting gain for {name}")
        layer["gain_db"] = value
    return path, recipe, by_name


def describe(args):
    _, recipe, tracks = load(args)
    return {"markers_ms": recipe.get("markers", {}), "layers": {
        name: {"at_ms": layer.get("at", 0), "gain_db": layer.get("gain_db", 0),
               "source": layer.get("file") or layer.get("synth", {}).get("kind")}
        for name, layer in tracks.items()}}
