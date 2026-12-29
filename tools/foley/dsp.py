"""Short mono effects for Susuki. Times are milliseconds unless a name says otherwise."""
from fractions import Fraction
from inspect import signature
from math import isfinite

import numpy as np
from scipy import signal
from scipy.io import wavfile

RATE = 44100
MAX_MS = 60_000
EFFECTS = {}


def effect(fn):
    EFFECTS[fn.__name__] = fn
    return fn


def catalog():
    for name, fn in EFFECTS.items():
        args = list(signature(fn).parameters.values())[1:]
        yield f"{name}({', '.join(str(a) for a in args)})  {fn.__doc__}"


def check(x):
    if not 0 < len(x) <= frames(MAX_MS) or x.ndim != 1:
        raise ValueError("Expected 0 < clip duration <= 60 seconds")
    if not np.isfinite(x).all():
        raise ValueError("Audio contains a non-finite value")
    return x


def between(n, low, high):
    if not low <= n <= high:
        raise ValueError(f"{n} outside {low}..{high}")
    return n


def frames(ms):
    return round(between(ms, 0, MAX_MS) * RATE / 1000)


def db(level):
    return 10 ** (between(level, -150, 60) / 20)


def decibels(amplitude):
    return round(float(20 * np.log10(max(amplitude, 1e-9))), 3)


def mono(rate, samples):
    between(rate, 1000, 384000)
    if samples.ndim not in (1, 2) or not 0 < len(samples) <= rate * MAX_MS / 1000:
        raise ValueError("Expected a non-empty sound of at most 60 seconds")
    x = samples.astype(np.float64)
    if samples.dtype == np.uint8:
        x = (x - 128) / 128
    elif samples.dtype.kind == "i":
        x /= 2 ** (8 * samples.itemsize - 1)
    elif samples.dtype.kind != "f":
        raise ValueError(f"Unsupported WAV format: {samples.dtype}")
    if x.ndim == 2:
        x = x.mean(axis=1)
    if rate != RATE:
        x = signal.resample_poly(x, RATE, rate)
    return check(x)


def read(path):
    return mono(*wavfile.read(path))


def stats(x):
    magnitude = np.abs(check(x))
    top = magnitude.max()
    hits = np.flatnonzero(magnitude > top * .01)
    onset = int(hits[0]) if hits.size else None
    return dict(rate=RATE, frames=len(x), duration_ms=round(len(x)*1000/RATE, 3),
                peak_dbfs=decibels(top), rms_dbfs=decibels(np.sqrt(np.mean(x*x))),
                dc=round(float(x.mean()), 7), full_scale=int(np.sum(magnitude >= 1)),
                onset_frame=onset, onset_ms=None if onset is None else round(onset*1000/RATE, 3))


def pcm(x):
    top = np.max(np.abs(check(x)))
    if top < 1 / 32767:
        raise ValueError("Silent result. Check the source, cut range and gain")
    if top > 1.0:
        raise ValueError(f"Peak {decibels(top)} dBFS would clip. End with peak=-1 or limit=-1")
    # Preserve all 65,536 values when repacking mono PCM16 without edits.
    return np.minimum(32767, np.rint(x * 32768)).astype(np.int16)


@effect
def cut(x, start, end=MAX_MS):
    """Keep [start, end) in ms."""
    return x[frames(start):frames(end)]


@effect
def trim(x, threshold_db=-45, pad=2):
    """Drop quiet edges relative to the peak, keeping pad ms."""
    a = np.abs(x)
    active = np.flatnonzero(a > a.max()*db(between(threshold_db, -120, -.01)))
    if not active.size:
        raise ValueError("Nothing above threshold")
    return x[max(0, active[0]-frames(pad)):active[-1]+1+frames(pad)]


@effect
def isolate(x, number=1, threshold_db=-24, gap=100, pad=5):
    """Pick a one-based hit separated from others by gap ms of quiet."""
    if int(number) != number or number < 1:
        raise ValueError("Hit numbers start at 1")
    threshold = np.max(np.abs(x))*db(between(threshold_db, -120, -.01))
    active = np.flatnonzero(np.abs(x) > threshold)
    splits = np.flatnonzero(np.diff(active) > max(1, frames(gap))) + 1
    if not active.size or number > len(splits)+1:
        raise ValueError(f"No hit {number:g} at {threshold_db:g} dB")
    group = int(number)-1
    first = active[splits[group-1]] if group else active[0]
    last = active[splits[group]-1] if group < len(splits) else active[-1]
    return x[max(0, first-frames(pad)):last+1+frames(pad)]


@effect
def fade(x, attack=2, release=12):
    """Apply raised cosine fades."""
    out = x.copy()
    for part, ms in [(out, attack), (out[::-1], release)]:
        n = min(len(x), frames(ms))
        part[:n] *= .5 - .5*np.cos(np.linspace(0, np.pi, n))
    return out


@effect
def gain(x, level_db):
    """Change level without normalization."""
    return x * db(level_db)


@effect
def peak(x, target_db=-1):
    """Peak normalize."""
    return x * (db(between(target_db, -120, 0)) / max(np.abs(x).max(), 1e-12))


@effect
def limit(x, ceiling_db=-1):
    """Hard ceiling. Use peak to preserve dynamics."""
    ceiling = db(between(ceiling_db, -120, 0))
    return np.clip(x, -ceiling, ceiling)


@effect
def compress(x, threshold_db=-18, ratio=4, attack=5, release=80):
    """Peak compressor with attack and release, no makeup gain."""
    threshold = db(between(threshold_db, -120, 0))
    reduction = np.minimum(1, (threshold / np.maximum(np.abs(x), 1e-12)) **
                           (1 - 1/between(ratio, 1, 100)))
    a, r = (np.exp(-1 / max(1, frames(t))) for t in (attack, release))
    value = 1.
    for i, wanted in enumerate(reduction):
        value = wanted + (a if wanted < value else r)*(value - wanted)
        reduction[i] = value
    return x * reduction


@effect
def lowpass(x, hz):
    """Soften high frequencies."""
    return signal.sosfilt(signal.butter(2, between(hz, 1, 22049), fs=RATE, output="sos"), x)


@effect
def highpass(x, hz=30):
    """Remove rumble and DC."""
    return signal.sosfilt(signal.butter(2, between(hz, 1, 22049), "highpass",
                                       fs=RATE, output="sos"), x)


@effect
def eq(x, hz, level_db, q=1):
    """Peaking EQ. High Q isolates narrow resonances."""
    w = 2*np.pi*between(hz, 1, 22049)/RATE
    a = np.sqrt(db(between(level_db, -48, 48)))
    alpha, b = np.sin(w)/(2*between(q, .05, 100)), -2*np.cos(w)
    return signal.lfilter([1+alpha*a, b, 1-alpha*a], [1+alpha/a, b, 1-alpha/a], x)


@effect
def reverse(x):
    """Play backwards."""
    return x[::-1]


@effect
def pitch(x, semitones):
    """Change tape speed by semitones. Duration changes too."""
    ratio = Fraction(2. ** (-between(semitones, -36, 36)/12)).limit_denominator(1000)
    between(len(x)*float(ratio), 1, frames(MAX_MS))
    return signal.resample_poly(x, ratio.numerator, ratio.denominator)


@effect
def drive(x, boost_db=9):
    """Soft saturation."""
    return np.tanh(gain(x, boost_db))


@effect
def crush(x, bits=8, hold=3):
    """Quantize amplitude and hold each sample for N frames."""
    scale = 2**(between(bits, 2, 16)-1)
    n = int(between(hold, 1, 256))
    return np.repeat(np.round(x[::n]*scale)/scale, n)[:len(x)]


@effect
def tremolo(x, hz, depth=.5, end_hz=None, power=1):
    """Amplitude pulses. Sweep to end_hz and raise power for narrower pulses."""
    t = np.arange(len(x))/RATE
    phase = 2*np.pi*between(hz, 0, 2000)*t
    if end_hz is not None:
        phase += np.pi*(between(end_hz, 0, 2000)-hz)*t*t*RATE/len(x)
    pulse = np.clip(.5 + .5*np.cos(phase), 0, 1)**between(power, .1, 32)
    return x * (1 - between(depth, 0, 1)*(1-pulse))


@effect
def loop(x, crossfade=25):
    """Overlap tail and head for seamless repetition. Shortens by crossfade ms."""
    n = between(frames(crossfade), 2, len(x)//2)
    blend = .5 - .5*np.cos(np.linspace(0, np.pi, n))
    return np.concatenate([x[-n:]*(1-blend) + x[:n]*blend, x[n:-n]])


@effect
def delay(x, ms=120, feedback=.42, repeats=4):
    """Add decaying echoes and keep the tail."""
    n = between(frames(ms), 1, frames(MAX_MS))
    count = int(between(repeats, 1, 32))
    between(feedback, -1, 1)
    between(len(x)+count*n, 1, frames(MAX_MS))
    out = np.pad(x, (0, count*n))
    for k in range(1, count+1):
        out[k*n:k*n+len(x)] += x * feedback**k
    return out


@effect
def reverb(x, decay=700, mix=.18, predelay=12, damping=6000, seed=7):
    """Convolve with a seeded, darkening room impulse. Decay is RT60 in ms."""
    n = between(frames(decay), 2, frames(MAX_MS))
    start = frames(predelay)
    between(len(x)+start+n-1, 1, frames(MAX_MS))
    t = np.linspace(0, 1, n)
    noise = np.random.default_rng(int(seed)).standard_normal(n)
    ir = lowpass(noise, damping) + noise * np.exp(-14*t)
    ir *= np.exp(-6.908*t)
    ir /= max(np.linalg.norm(ir), 1e-12)
    wet = signal.fftconvolve(x, ir)
    out = np.pad(wet, (start, 0))*between(mix, 0, 1)
    out[:len(x)] += x*(1-mix)
    return out


@effect
def grains(x, length=1000, grain=70, per_second=35, spread=3, seed=7):
    """Scatter random Hann-windowed slices, varying pitch by +/- spread semitones."""
    rng = np.random.default_rng(int(seed))
    size = between(frames(grain), 4, min(len(x), RATE))
    out = np.zeros(between(frames(length), 1, frames(MAX_MS)))
    between(spread, 0, 12)
    count = max(1, round(length*between(per_second, .1, 200)/1000))
    window = np.hanning(size)
    for i in range(count):
        dest = int((i + rng.random()*.75)*len(out)/count)
        rate = 2 ** (rng.uniform(-spread, spread)/12)
        rate = min(rate, (len(x)-1)/(size-1))
        pos = rng.uniform(0, max(0, len(x)-1-rate*(size-1))) + np.arange(size)*rate
        lo = pos.astype(int)
        part = x[lo] + (x[np.minimum(lo+1, len(x)-1)]-x[lo])*(pos-lo)
        take = min(size, len(out)-dest)
        out[dest:dest+take] += part[:take]*window[:take]*rng.uniform(.4, 1)
    return out


def chain(effects):
    """Check effect names, numbers and argument counts before expensive source generation."""
    if not isinstance(effects, list):
        raise ValueError("fx must be a list of effect strings")
    for spec in effects:
        if not isinstance(spec, str):
            raise ValueError("Use name=value,value for each effect")
        name, sep, values = spec.partition("=")
        if name not in EFFECTS:
            raise ValueError(f"Unknown effect {name!r}. Run 'effects' to list names")
        try:
            args = [float(v) for v in values.split(",")] if sep else []
            if not all(map(isfinite, args)):
                raise ValueError("Use finite numbers")
            signature(EFFECTS[name]).bind(None, *args)
            yield spec, EFFECTS[name], args
        except (ValueError, TypeError, OverflowError) as err:
            raise ValueError(f"{spec}: {err}") from err


def apply(x, effects):
    for spec, fn, args in chain(effects):
        try:
            x = check(fn(x, *args))
        except (ValueError, TypeError, OverflowError) as err:
            raise ValueError(f"{spec}: {err}") from err
    return x


def envelope(x, points):
    """Interpolate dB between [local ms, level] points, holding the first and last values."""
    if not isinstance(points, list) or not points:
        raise ValueError("An envelope needs [ms, dB] points")
    times, levels = [], []
    for ms, level in points:
        at = frames(ms)
        if times and at <= times[-1]:
            raise ValueError("Envelope times must increase by at least one sample")
        times.append(at)
        levels.append(between(level, -150, 60))
    return x * np.power(10., np.interp(np.arange(len(x)), times, levels)/20)


def _body(t, hz, decay, damping, hardness, modes):
    """Impulse response of independently damped, usually inharmonic modes."""
    between(damping, 0, 1)
    between(hardness, 0, 1)
    if not isinstance(modes, (list, tuple)) or not 1 <= len(modes) <= 32:
        raise ValueError("modes needs 1..32 frequency ratios")
    out = np.zeros_like(t)
    for ratio in modes:
        freq = hz * between(ratio, .05, 100)
        if freq > 21000:
            continue
        # Hard contacts excite shorter wavelengths. Higher modes lose energy faster.
        weight = ratio ** (-1.6 + 1.32*hardness)
        loss = 6.908*(1 + damping*ratio*.55) / decay
        out += weight * np.exp(-loss*t) * np.sin(2*np.pi*freq*t)
    if not np.any(out):
        raise ValueError("No audible modes. Lower hz or the mode ratios")
    return out


_MODES = (1, 2.71, 5.32, 8.86, 13.34, 18.65)


@effect
def resonate(x, hz=320, decay=180, mix=.35, damping=.45, hardness=.65):
    """Excite a resonant body with any audio. Keep the dry attack and the ringing tail."""
    n = between(frames(decay), 2, frames(MAX_MS))
    between(len(x)+n-1, 1, frames(MAX_MS))
    between(mix, 0, 1)
    ir = _body(np.arange(n)/RATE, between(hz, 20, 18000), decay/1000, damping, hardness, _MODES)
    wet = signal.fftconvolve(x, ir / np.linalg.norm(ir))
    wet *= mix
    wet[:len(x)] += (1-mix)*x
    return wet


def _impact(t, hz, rng, *, hardness=.65, damping=.45, modes=_MODES):
    """Strike a modal body with a short, seeded contact impulse."""
    response = _body(t, hz, len(t)/RATE, damping, hardness, modes)
    width = min(len(t), frames(.24 + 3.8*(1-hardness)**2))
    pulse = np.hanning(width+2)[1:-1] * (1 + .6*rng.standard_normal(width))
    pulse /= np.linalg.norm(pulse)
    body = signal.fftconvolve(response, pulse)[:len(t)]
    body[:width] += pulse * hardness * 1.5
    return body


def _string(t, hz, end, rng, *, position=.18, stiffness=.0003, damping=.35, hardness=.65):
    """Dispersive string. Tension settles exponentially after release."""
    between(position, .01, .99)
    between(stiffness, 0, .02)
    between(damping, 0, 1)
    between(hardness, 0, 1)
    length = len(t)/RATE
    tau = min(.045, length*.1)
    cycles = end*t - (hz-end)*tau*np.expm1(-t/tau)
    out = np.zeros_like(t)
    for k in range(1, 65):
        ratio = k*np.sqrt((1 + stiffness*k*k)/(1 + stiffness))
        if ratio*max(hz, end) > 21000:
            break
        # A pluck at a vibration node cannot excite that partial.
        weight = np.sin(np.pi*k*position) / k**(1.9-1.28*hardness)
        phase = rng.uniform(-.45, .45)
        loss = 6.908*(1 + damping*(k-1)**1.18*.38) / length
        # Truncate inaudible partials early on long strings.
        n = min(len(t), int(14*RATE/loss)+1)
        out[:n] += weight*np.sin(2*np.pi*ratio*cycles[:n]+phase)*np.exp(-loss*t[:n])
    return out


def _texture(t, hz, end, rng, *, density=260, grain=14, spread=6):
    """Irregular overlapping contact bursts, from sparse grit to flowing air."""
    between(density, 1, 2000)
    between(spread, 0, 36)
    width = frames(between(grain, .5, 120))
    window = np.hanning(width)
    out = np.zeros_like(t)
    # Start before zero to avoid an artificial build-up in dense textures.
    count = max(1, round(density*(len(t)+width)/RATE))
    starts = rng.integers(1-width, len(t), count)
    starts[0] = 0
    for start in starts:
        f = hz*(end/hz)**(max(0, start)/len(t))
        f = min(19000, f*2**(rng.uniform(-spread, spread)/12))
        first, last = max(0, -start), min(width, len(t)-start)
        phase = rng.uniform(0, 2*np.pi)
        burst = np.sin(2*np.pi*f/RATE*np.arange(first, last)+phase)
        out[start+first:start+last] += burst*window[first:last]*rng.uniform(.15, 1)
    return out


def synth(kind, ms, start_hz=440, end_hz=None, seed=7, ratio=2, index=2, end_index=None, **controls):
    """Generate an exact-length mono source. Physical sources include their own envelopes."""
    t = np.arange(between(frames(ms), 2, frames(MAX_MS)))/RATE
    rng = np.random.default_rng(seed)
    if kind in ("impact", "string", "texture"):
        between(ms, 1, MAX_MS)
        start = between(start_hz, 20, 18000)
        end = start if end_hz is None else between(end_hz, 20, 18000)
        if kind == "impact":
            if end != start:
                raise ValueError("A resonant impact needs one fixed hz")
            x = _impact(t, start, rng, **controls)
        elif kind == "string":
            x = _string(t, start, end, rng, **controls)
        else:
            x = _texture(t, start, end, rng, **controls)
        return peak(fade(x, min(.12, ms/8), min(ms/4, 8)), -1)
    if controls:
        raise ValueError(f"Unknown {kind} controls: {list(controls)}")
    if kind == "noise":
        return rng.uniform(-1, 1, len(t))
    end_hz = start_hz if end_hz is None else end_hz
    hz = np.geomspace(between(start_hz, 1, 21000), between(end_hz, 1, 21000), len(t))
    phase = np.cumsum(hz)*(2*np.pi/RATE)
    if kind == "sine":
        return np.sin(phase)
    if kind == "fm":
        # Sweep the modulation depth independently of pitch. Oversample the bright sidebands.
        ratio = between(ratio, .01, 20)
        index = between(index, 0, 24)
        end_index = index if end_index is None else between(end_index, 0, 24)
        if max(start_hz, end_hz)*(1 + ratio*(1 + max(index, end_index))) > 2*RATE:
            raise ValueError("FM sidebands too high. Reduce frequency, ratio or index")
        n = len(t)*4
        phase = np.cumsum(np.geomspace(start_hz, end_hz, n))*(2*np.pi/(RATE*4))
        depth = np.linspace(index, end_index, n)
        return signal.resample_poly(np.sin(phase + depth*np.sin(ratio*phase)), 1, 4)
    if kind == "engine":
        # hz tracks cylinder firings. Two firings per revolution.
        pulse = sum(np.sin(h*phase + .3*h)/h**.8 for h in range(1, 13))
        rasp = lowpass(rng.standard_normal(len(t)), 1500)
        return .4*pulse + .15*np.sin(phase*.5) + .25*rasp*(1+np.cos(phase))
    raise ValueError(f"Unknown synth {kind!r}")
