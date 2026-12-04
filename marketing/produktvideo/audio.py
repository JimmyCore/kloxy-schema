"""Tonspur für das SchemaGPT-Produktvideo: Musik (120 BPM, A-Moll) + Sounddesign.

Die SFX-Zeitpunkte kommen aus build/cues.json (schreibt render.mjs aus video.html).
Aufruf:  python audio.py            -> build/audio.wav (48 kHz, Stereo, 16 bit)
"""
import json
import os
import wave

import numpy as np
from scipy.signal import butter, fftconvolve, sosfilt

HERE = os.path.dirname(os.path.abspath(__file__))
SR = 48000
DUR = 50.0
N = int(SR * DUR)
BEAT = 0.5  # 120 BPM
rng = np.random.default_rng(7)


def T(d):
    return np.arange(int(d * SR)) / SR


def sos(kind, f, order=2):
    if kind == "band":
        return butter(order, [f[0] / (SR / 2), f[1] / (SR / 2)], "band", output="sos")
    return butter(order, f / (SR / 2), kind, output="sos")


def lp(x, f, o=2):
    return sosfilt(sos("low", f, o), x)


def hp(x, f, o=2):
    return sosfilt(sos("high", f, o), x)


def bp(x, lo, hi, o=2):
    return sosfilt(sos("band", (lo, hi), o), x)


def noise(d):
    return rng.standard_normal(int(d * SR))


def mtof(n):
    return 440.0 * 2 ** ((n - 69) / 12)


def saw(f, t):
    return 2 * ((f * t) % 1.0) - 1


def add(buf, x, t0, g=1.0, pan=0.0):
    i = int(round(t0 * SR))
    if i >= len(buf) or i + len(x) <= 0:
        return
    if i < 0:
        x, i = x[-i:], 0
    x = x[: len(buf) - i]
    a = (pan + 1) * np.pi / 4
    buf[i:i + len(x), 0] += x * g * np.cos(a) * 1.4142
    buf[i:i + len(x), 1] += x * g * np.sin(a) * 1.4142


def adsr(n, a, r, sr=SR):
    e = np.ones(n)
    na, nr = max(1, int(a * sr)), max(1, int(r * sr))
    e[:na] = np.linspace(0, 1, na)
    if nr < n:
        e[-nr:] *= np.linspace(1, 0, nr)
    return e


# ---------------------------------------------------------------- instruments
def kick(big=False):
    t = T(0.5)
    f = 42 + (130 if big else 105) * np.exp(-t / 0.032)
    x = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / (0.22 if big else 0.16))
    x += hp(noise(0.5), 2500) * np.exp(-t / 0.003) * 0.25
    return np.tanh(1.6 * x)


def hat(open_=False):
    d = 0.32 if open_ else 0.07
    t = T(d)
    return hp(noise(d), 7500, 4) * np.exp(-t / (0.09 if open_ else 0.018))


def clap():
    t = T(0.3)
    e = np.zeros_like(t)
    for k in (0, 0.011, 0.022):
        e += (t >= k) * np.exp(-np.clip(t - k, 0, None) / (0.008 if k < 0.02 else 0.09))
    return bp(noise(0.3), 900, 2600) * e


def shaker():
    t = T(0.08)
    return bp(noise(0.08), 5000, 11000) * np.exp(-t / 0.02) * (1 - np.exp(-t / 0.004))


def bass(n, d=0.22):
    t = T(d)
    f = mtof(n)
    x = 0.6 * saw(f, t) + 0.8 * np.sin(2 * np.pi * f * t)
    x = lp(x, 520)
    return x * adsr(len(t), 0.004, 0.06) * np.exp(-t / 0.3)


def pad(notes, d, cutoff=1600):
    t = T(d)
    x = np.zeros_like(t)
    for n in notes:
        for c in (-8, 0, 7):
            f = mtof(n) * 2 ** (c / 1200)
            x += saw(f, t + rng.random())
    x = lp(x / (3 * len(notes)), cutoff, 2)
    return x * adsr(len(t), min(0.5, d / 3), min(0.8, d / 3))


def pluck(n, d=0.28, bright=1.0):
    t = T(d)
    f = mtof(n)
    x = 0.55 * saw(f, t) + 0.45 * np.sign(np.sin(2 * np.pi * f * t))
    x = 0.5 * lp(x, 1200 + 2600 * bright) + 0.5 * lp(x, 700)
    return x * np.exp(-t / 0.09) * adsr(len(t), 0.002, 0.03)


def bell(freqs, d=1.6):
    t = T(d)
    x = np.zeros_like(t)
    for i, f in enumerate(freqs):
        x += np.sin(2 * np.pi * f * t) * np.exp(-t / (0.5 - 0.1 * i)) + 0.25 * np.sin(2 * np.pi * 2.76 * f * t) * np.exp(-t / 0.12)
    return x / len(freqs) * adsr(len(t), 0.002, 0.2)


# ---------------------------------------------------------------- sfx
def whoosh(d=0.55, rev=False, gain=1.0):
    t = T(d)
    x = noise(d)
    out = np.zeros_like(x)
    seg = 256
    for i in range(0, len(x), seg):
        p = i / len(x)
        c = 600 + 5200 * (p if not rev else 1 - p)
        out[i:i + seg] = bp(x[max(0, i - 2048):i + seg], c * 0.6, min(c * 1.6, 20000))[-len(x[i:i + seg]):]
    e = np.sin(np.pi * np.clip(t / d, 0, 1)) ** (1.5 if not rev else 0.8)
    return out * e * gain


def riser(d):
    t = T(d)
    x = noise(d)
    out = np.zeros_like(x)
    seg = 512
    for i in range(0, len(x), seg):
        p = i / len(x)
        c = 300 + 7000 * p ** 2
        out[i:i + seg] = bp(x[max(0, i - 4096):i + seg], c * 0.7, min(c * 1.5, 20000))[-len(x[i:i + seg]):]
    tone = np.sin(2 * np.pi * np.cumsum(200 + 900 * (t / d) ** 2) / SR) * 0.15
    return (out + tone) * (t / d) ** 2


def click():
    t = T(0.04)
    return (hp(noise(0.04), 3000) * np.exp(-t / 0.0025) * 0.7 + np.sin(2 * np.pi * 2300 * t) * np.exp(-t / 0.006) * 0.4)


def keytap():
    t = T(0.08)
    return (bp(noise(0.08), 1200, 5000) * np.exp(-t / 0.006) * 0.8 + np.sin(2 * np.pi * 420 * t) * np.exp(-t / 0.02) * 0.6)


def pop():
    t = T(0.09)
    f = 420 + 700 * (t / 0.09)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / 0.03) * adsr(len(t), 0.002, 0.02)


def zipfx():
    t = T(0.35)
    f = 260 + 1600 * (t / 0.35) ** 1.5
    return (np.sin(2 * np.pi * np.cumsum(f) / SR) * 0.4 + bp(noise(0.35), 2000, 6000) * 0.3) * np.sin(np.pi * t / 0.35) * 0.6


def slide():
    t = T(0.6)
    f = 700 - 350 * (t / 0.6)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.sin(np.pi * t / 0.6) * 0.35


def typetick():
    t = T(0.03)
    return bp(noise(0.03), 2500, 7000) * np.exp(-t / 0.003) * (0.6 + 0.4 * rng.random())


def tick():
    return bell([1318.5], 0.4) * 0.6


def chime():
    return bell([1318.5, 1975.5, 2637.0], 1.8)


def zap(d=1.55):
    t = T(d)
    hum = sum(np.sin(2 * np.pi * 50 * k * t) / k for k in (1, 2, 3, 5, 7)) * 0.5
    crack = hp(noise(d), 3000) * (rng.random(len(t)) > 0.9985) * 3
    crack = lp(crack, 9000)
    e = adsr(len(t), 0.05, 0.35)
    surge = bp(noise(0.25), 200, 4000) * np.exp(-T(0.25) / 0.06)
    x = (hum * 0.6 + crack * 0.5) * e
    x[: len(surge)] += surge
    return x


def blip():
    t = T(0.22)
    f = np.where(t < 0.09, 880, 1320)
    return np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-((t % 0.09) / 0.05)) * 0.5


def thud(big=False):
    t = T(0.9)
    f = 38 + 70 * np.exp(-t / 0.05)
    x = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-t / (0.35 if big else 0.22))
    x += lp(noise(0.9), 1200) * np.exp(-t / 0.03) * 0.5
    return np.tanh(1.8 * x)


def hit(big=False):
    t = T(2.5)
    x = thud(True)
    out = np.zeros(len(t))
    out[: len(x)] += x
    out += lp(noise(2.5), 6000) * np.exp(-t / (0.5 if big else 0.3)) * 0.35
    out += bell([220, 330, 440], 2.5) * 0.4
    return out


# ---------------------------------------------------------------- score
music = np.zeros((N, 2))
send = np.zeros((N, 2))  # reverb send
sfx = np.zeros((N, 2))

PROG = [[57, 60, 64], [53, 57, 60], [55, 60, 64], [55, 59, 62]]  # Am F C G
ROOT = [33, 29, 36, 31]


def chord_at(t):
    if t < 6:
        return 0
    return int((t - 6) // 4) % 4


def in_groove(t):
    return (6.0 <= t < 23.0) or (25.0 <= t < 41.5)


# pads: one chord block per 2 bars, intro drone, breakdown, trust, end
for k in range(0, 13):
    t0 = 6 + 4 * k
    if t0 >= 45.5:
        break
    c = chord_at(t0 + 0.01)
    g = 0.22 if not (23 <= t0 < 25) else 0.3
    add(music, pad(PROG[c], 4.3, 1500 if t0 < 25 else 2000), t0, g)
    add(send, pad(PROG[c], 4.3, 1500), t0, 0.12)
add(music, pad([45, 57, 64], 6.2, 900), 0.0, 0.18)
add(send, pad([45, 57, 64], 6.2, 900), 0.0, 0.15)
add(music, pad([57, 60, 64, 69], 4.6, 2200), 45.4, 0.26)
add(send, pad([57, 60, 64, 69], 4.6, 2200), 45.4, 0.3)

# drums + bass + arp on the grid
b = 0.0
while b < DUR:
    beat_i = int(round(b / BEAT))
    c = chord_at(b)
    if in_groove(b):
        add(music, kick(), b, 0.9)
        if beat_i % 2 == 1:
            add(music, clap(), b, 0.28, 0.1)
        add(music, hat(True), b + 0.25, 0.10, 0.25)
        for s in (0.125, 0.375):
            add(music, hat(False), b + s, 0.05, -0.2)
        add(music, bass(ROOT[c] + (12 if beat_i % 4 == 3 else 0)), b + 0.25, 0.42)
        add(music, bass(ROOT[c]), b + 0.0, 0.18)
        if b >= 25.0:
            for s in (0.0, 0.125, 0.25, 0.375):
                add(music, shaker(), b + s, 0.05, 0.4)
    if 41.5 <= b < 45.3 and beat_i % 2 == 0:
        add(music, kick(), b, 0.6)
    if 2.5 <= b < 5.5:  # intro ticking 16ths, growing
        for s in (0, 0.125, 0.25, 0.375):
            add(music, hat(False), b + s, 0.02 + 0.05 * (b - 2.5) / 3, 0.2)
    # arp
    arp_on = (14.0 <= b < 23.0) or (23.0 <= b < 25.0) or (25.0 <= b < 41.5) or (45.6 <= b < 49.0)
    if arp_on:
        notes = PROG[c] + [PROG[c][0] + 12]
        pat = [0, 1, 2, 3, 2, 1, 2, 3]
        for j, s in enumerate((0, 0.125, 0.25, 0.375)):
            idx = pat[(beat_i * 4 + j) % 8]
            n = notes[idx] + 12
            g = 0.10 if b < 23 else (0.06 if b < 25 else 0.12)
            if b >= 45.6:
                g = 0.07 * max(0, 1 - (b - 45.6) / 3.4)
            bright = 0.3 if 23 <= b < 25 else 1.0
            add(music, pluck(n, bright=bright), b + s, g, 0.3 if j % 2 else -0.3)
            add(send, pluck(n, bright=bright), b + s, g * 0.6)
    b += BEAT

# sidechain (pump) on music during grooves
sc = np.ones(N)
b = 6.0
while b < 41.5:
    if in_groove(b):
        i = int(b * SR)
        n = int(0.42 * SR)
        tt = np.arange(n) / SR
        sc[i:i + n] = np.minimum(sc[i:i + n], 1 - 0.45 * np.exp(-tt / 0.09))
    b += BEAT

# risers / transitions in the music bed
add(music, riser(1.75), 4.0, 0.22)
add(music, riser(1.0), 24.0, 0.22)
add(music, riser(0.9), 40.5, 0.12)

# ---------------------------------------------------------------- sfx from cues
cues = json.load(open(os.path.join(HERE, "build", "cues.json"), encoding="utf-8"))
for c in cues:
    t0, ty = c["t"], c["type"]
    if ty == "thud":
        add(sfx, thud(bool(c.get("big"))), t0, 0.9 if c.get("big") else 0.7)
    elif ty == "hit":
        add(sfx, hit(bool(c.get("big"))), t0, 0.8)
        add(send, hit(bool(c.get("big"))), t0, 0.3)
    elif ty == "whoosh":
        add(sfx, whoosh(0.6, rev=bool(c.get("rev"))), t0 - 0.15, 0.55)
    elif ty == "swish":
        add(sfx, whoosh(0.32), t0 - 0.05, 0.22, 0.2)
    elif ty == "click":
        add(sfx, click(), t0, 0.5, 0.15)
    elif ty == "key":
        add(sfx, keytap(), t0, 0.7, 0.1)
    elif ty == "pop":
        add(sfx, pop(), t0, 0.28, -0.1)
    elif ty == "zip":
        add(sfx, zipfx(), t0, 0.35)
    elif ty == "slide":
        add(sfx, slide(), t0, 0.5)
    elif ty == "type":
        add(sfx, typetick(), t0, 0.22, 0.25)
    elif ty == "tick":
        add(sfx, tick(), t0, 0.35)
        add(send, tick(), t0, 0.2)
    elif ty == "chime":
        add(sfx, chime(), t0, 0.32)
        add(send, chime(), t0, 0.25)
    elif ty == "zap":
        add(sfx, zap(), t0, 0.35)
    elif ty == "blip":
        add(sfx, blip(), t0, 0.4)

# ---------------------------------------------------------------- reverb + mix
ir_t = T(2.2)
ir = np.stack([lp(noise(2.2), 5000) * np.exp(-ir_t / 0.55), lp(noise(2.2), 5000) * np.exp(-ir_t / 0.55)], 1)
ir /= np.sqrt((ir ** 2).sum(0))
wet = np.stack([fftconvolve(send[:, k], ir[:, k])[:N] for k in (0, 1)], 1)

mix = music * sc[:, None] * 0.75 + wet * 0.35 + sfx * 0.85
# gentle dip of the bed while the voice assistant "speaks"
duck = np.ones(N)
for a, z in ((35.9, 37.0), (37.4, 38.5)):
    i, j = int(a * SR), int(z * SR)
    ramp = int(0.15 * SR)
    duck[i:j] = 0.75
    duck[i - ramp:i] = np.linspace(1, 0.75, ramp)
    duck[j:j + ramp] = np.linspace(0.75, 1, ramp)
mix *= duck[:, None]
# master fade
fade_in = int(0.03 * SR)
mix[:fade_in] *= np.linspace(0, 1, fade_in)[:, None]
fs, fe = int(48.9 * SR), N
mix[fs:fe] *= np.linspace(1, 0, fe - fs)[:, None] ** 1.5
# soft limit + normalize
mix = np.tanh(mix * 1.1)
mix /= np.abs(mix).max() / 0.89
out = (mix * 32767).astype("<i2")
os.makedirs(os.path.join(HERE, "build"), exist_ok=True)
with wave.open(os.path.join(HERE, "build", "audio.wav"), "wb") as w:
    w.setnchannels(2)
    w.setsampwidth(2)
    w.setframerate(SR)
    w.writeframes(out.tobytes())
print("audio.wav geschrieben", round(N / SR, 2), "s")
