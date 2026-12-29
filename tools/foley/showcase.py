"""Re-score the Field fight with Rainstrike's dry effects, granulation and synthesis."""
from pathlib import Path

import assets

ROOT = Path(__file__).resolve().parents[2] / "examples/rainstrike/audio"


def samples():
    return ROOT.glob("*.wav")


def layer(name, *fx, at=0):
    return {"file": name + ".wav", "at": at, "fx": list(fx)}


def sweep(start, end, ms, level, at=0):
    return {"synth": dict(kind="sine", ms=ms, start_hz=start, end_hz=end),
            "fx": [f"fade=2,{ms-2}", f"gain={level}"], "at": at}


def cue(*layers, room=300, level=-3):
    return assets.render({"layers": list(layers), "fx": ["highpass=40", f"reverb={room},0.12",
                                                   "fade=0.4,20", f"peak={level}"]}, ROOT)


def sounds():
    # Keep the first strike dry. Each secondary impact has its own offset inside the cue.
    yield "swing", cue(layer("swish", "pitch=3"), sweep(830, 215, 120, -22))
    yield "swing_foe", cue(layer("swish", "pitch=-4", "lowpass=2800"))
    yield "hit", cue(layer("kick", "cut=0,215", "fade=0,35"), sweep(145, 44, 104, -9),
                     layer("block", "pitch=5", "gain=-7", at=14))
    yield "hurt", cue(layer("palm", "pitch=-4", "drive=5"), sweep(230, 60, 170, -13))
    yield "kill", cue(layer("slam", "pitch=-3"), layer("disc", "gain=-6", at=88),
                      sweep(108, 36, 380, -9), room=1000)
    yield "clang", cue(layer("block"), sweep(2030, 1960, 200, -22, at=3))
    yield "guard", cue(layer("grab", "cut=0,165", "fade=1,36", "pitch=5"))
    yield "parry", cue(layer("parry", "eq=2300,4,2"), sweep(1450, 1490, 350, -24),
                       sweep(2440, 2400, 240, -27, at=9), room=870)
    yield "dash", cue(layer("dash", "pitch=4"), layer("swish", "reverse", "gain=-7", at=55))
    yield "whirl", cue(layer("disc", "tremolo=5,0.6"), layer("swish", at=210))
    yield "gale", cue(sweep(1780, 68, 340, -10),
                      layer("swish", "grains=620,60,74,7", "fade=22,300", "gain=-6"),
                      layer("disc", "delay=75,0.36,3", "gain=-6"), room=670)
    yield "step", cue(layer("fall", "pitch=5", "cut=0,100", "lowpass=800", "fade=1,60"),
                      layer("grab", "highpass=1800", "grains=110,12,190,5", "gain=-8"),
                      level=-10, room=130)
