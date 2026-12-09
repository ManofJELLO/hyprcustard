#!/usr/bin/env python3
# Makes the bar's notification sound, a short metallic click, from nothing
# but arithmetic, so the sound is the project's own to ship.
#
#   python3 scripts/notify-click.py crates/custard-core/bar
#
# No dominant ~1 kHz mode and no tonal body partial, which read as a wood
# block or a plastic tube. Three layers:
#  - thud: low, dead, nearly untuned (noise through a falling low resonance),
#    the solid weight without a hollow pitch;
#  - contact: a hard, very short broadband snap;
#  - ring: quiet, dense, inharmonic steel partials above ~2 kHz in beating
#    pairs, ringing longer than wood ever does.
import math, random, struct, sys, wave

SR = 48000

def strike(buf, at, gain, ring_f0, ring_gain, ring_tau, thud_hz, thud, thud_tau,
           snap=1.0, seed=1):
    rnd = random.Random(seed)
    start = int(at * SR)
    n = len(buf) - start
    # Steel ring: inharmonic, dense, beating pairs.
    ratios = [1.0, 1.37, 1.81, 2.29, 2.96, 3.63, 4.41]
    modes = []
    for k, r in enumerate(ratios):
        f = ring_f0 * r
        if f > 14000:
            continue
        a = 1.0 / (1 + 0.3 * k)
        tau = ring_tau / (1 + 0.25 * k)   # highs fade only a little faster
        split = 1 + rnd.uniform(0.003, 0.009)
        for ff, aa in ((f, a), (f * split, a * 0.85)):
            modes.append((2 * math.pi * ff, aa, tau, rnd.uniform(0, 2 * math.pi)))
    # Thud state: a band-pass on noise, its center falling as the part lands.
    y1 = y2 = 0.0
    prev = 0.0
    for i in range(n):
        t = i / SR
        ring = 0.0
        for w, a, tau, ph in modes:
            ring += a * math.exp(-t / tau) * math.sin(w * t + ph)
        ring *= ring_gain * 0.4 * (1 - math.exp(-t / 0.0003))
        # Hard contact: differentiated noise, ~0.25 ms.
        c = 0.0
        if t < 0.002:
            x = rnd.uniform(-1, 1) * math.exp(-t / 0.00025)
            c = snap * (x - prev)
            prev = x
        # Dead thud: low-Q band-pass on a noise burst plus a pure low sine
        # that falls in pitch, both gone in tens of ms.
        f = thud_hz * (1 + 0.6 * math.exp(-t / 0.006))
        r = math.exp(-math.pi * f / (SR * 1.2))   # low Q: no pitch to hear
        th = 2 * math.cos(2 * math.pi * f / SR)
        e = rnd.uniform(-1, 1) * math.exp(-t / 0.003)
        y = e + r * th * y1 - r * r * y2
        y2, y1 = y1, y
        ph = 2 * math.pi * thud_hz * (t + 0.6 * 0.006 * (1 - math.exp(-t / 0.006)))
        body = (0.08 * y + math.sin(ph)) * math.exp(-t / thud_tau) * (1 - math.exp(-t / 0.0005))
        buf[start + i] += gain * (ring + c + thud * body)

def write(path, buf, peak_db=-6.0):
    # Level by the body of the sound, not the snap's single-sample spike:
    # the snap is then rounded off by the tanh, as a hard contact is.
    mags = sorted(abs(x) for x in buf)
    p0 = mags[int(len(mags) * 0.995)] or 1.0
    buf = [math.tanh(x / p0) for x in buf]
    fade = int(0.015 * SR)
    for i in range(fade):
        buf[-1 - i] *= i / fade
    peak = max(abs(x) for x in buf) or 1.0
    k = 10 ** (peak_db / 20) / peak
    with wave.open(path, "wb") as w:
        w.setnchannels(1); w.setsampwidth(2); w.setframerate(SR)
        w.writeframes(b"".join(struct.pack("<h", int(max(-1, min(1, x * k)) * 32767)) for x in buf))

out = sys.argv[1]

# The click the bar ships (crates/custard-core/bar/notify-click.wav): a hard
# contact, a quiet steel ring from 3.9 kHz, and a dead thud near 95 Hz.
b = [0.0] * int(0.16 * SR)
strike(b, 0.000, 1.00, 3900, 1.75, 0.045, 95, 1.6, 0.022, snap=1.0, seed=5)
write(f"{out}/notify-click.wav", b)
