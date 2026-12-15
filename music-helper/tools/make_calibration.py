"""Calibration set for the similarity check (`core/rust-lib/src/music/similarity.rs`).

A deterministic synthesizer (numpy only, fixed seeds) renders small 4/4
tracks — bass, chords, lead melody, drums — and pairs them:

* **copies** (must be "too close"): the template itself, transposed +3 and
  -2 semitones, re-rendered at tempo x1.05 and x0.95 (re-synthesised at the
  new tempo, not resampled), and a "hook copy": a foreign track carrying 8
  bars of the template's melody.
* **foreign** (must be "clear"): hard negatives with the same drum loop,
  tempo and key but a different chord progression and melody, and unrelated
  tracks (other tempo, key, drums).

Each WAV is measured with the helper's own analysis code
(`ir_music.analyze.analyze`, `want_features=True`) — templates without a
tempo hint, every candidate with its template's tempo as the hint, exactly as
the app checks a variant — and only the features are written as JSON fixtures
(rounded to 4 decimals): `<template>.json` and `<template>__<candidate>.json`. The WAVs are temporary and
never committed.

Usage (needs an environment with the locked librosa):
    python tools/make_calibration.py --set a --out core/rust-lib/src/music/fixtures/calibration/a
    python tools/make_calibration.py --set b --out core/rust-lib/src/music/fixtures/calibration/b
    python tools/make_calibration.py --set c --out core/rust-lib/src/music/fixtures/calibration/c
    python tools/make_calibration.py --set d --out core/rust-lib/src/music/fixtures/calibration/d
    python tools/make_calibration.py --set a --out /tmp/x --keep-wavs /tmp/wavs
"""

import argparse
import json
import os
import sys
import tempfile
import wave

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

RATE = 44100
BEATS = 64

# Chord progressions as (root pitch class, minor?) per bar, relative to the
# key's tonic. None of them is a rotation or transposition of another.
PROGRESSIONS = {
    "i-VI-III-VII": [(0, True), (8, False), (3, False), (10, False)],
    "i-iv-v-i": [(0, True), (5, True), (7, True), (0, True)],
    "i-VII-VI-V": [(0, True), (10, False), (8, False), (7, False)],
    "I-vi-IV-V": [(0, False), (9, True), (5, False), (7, False)],
    "I-ii-iii-IV": [(0, False), (2, True), (4, True), (5, False)],
    "I-IV-I-V": [(0, False), (5, False), (0, False), (7, False)],
    "i-iv-VII-III": [(0, True), (5, True), (10, False), (3, False)],
    "I-V-ii-vi": [(0, False), (7, False), (2, True), (9, True)],
    "i-v-VI-iv": [(0, True), (7, True), (8, False), (5, True)],
}
# A foreign track may share at most this many of the template's four bars
# (at any bar shift and transposition). Sharing three of four chords in the
# same order is close to the same progression — the check flags that on
# purpose (spec: "bewusst konservativ"), so such a pair is no negative.
MAX_SHARED_BARS = 2

# Drum loops: 16 sixteenths per bar → (kick, snare, hat) flags.
DRUMS = {
    "four": ("x...x...x...x...", "....x.......x...", "..x...x...x...x."),
    "break": ("x.....x...x.....", "....x.......x..x", "x.x.x.x.x.x.x.x."),
    "half": ("x...........x...", "........x.......", "x...x...x...x..."),
}

MINOR_SCALE = (0, 2, 3, 5, 7, 8, 10)
MAJOR_SCALE = (0, 2, 4, 5, 7, 9, 11)


def shared_bars(a, b):
    """How many bars two progressions share at the best bar shift and
    transposition (4 = the same progression)."""
    best = 0
    for r in range(len(a)):
        rot = a[r:] + a[:r]
        for t in range(12):
            same = sum(1 for (x, m), (y, n) in zip(rot, b) if (x + t) % 12 == y and m == n)
            best = max(best, same)
    return best


def hz(midi):
    return 440.0 * 2 ** ((midi - 69) / 12.0)


def tone(freq, dur, harmonics, decay, rate=RATE):
    n = max(1, int(dur * rate))
    t = np.arange(n) / rate
    x = np.zeros(n)
    for k, amp in harmonics:
        if freq * k < rate / 2:
            x += amp * np.sin(2 * np.pi * freq * k * t)
    env = np.minimum(1.0, t / 0.01) * np.exp(-t * decay)
    tail = np.minimum(1.0, (dur - t) / 0.02).clip(0, 1)
    return x * env * tail


def add(buf, start, sig):
    i = int(start * RATE)
    if i >= len(buf):
        return
    j = min(len(buf), i + len(sig))
    buf[i:j] += sig[: j - i]


def melody_for(rng, key_minor, bars=16):
    """One note per beat (some held for two beats, a few rests), a random walk
    on the scale an octave above the chords. Returns per-beat scale-relative
    midi offsets from the tonic (None = rest) and hold flags."""
    scale = MINOR_SCALE if key_minor else MAJOR_SCALE
    degree = 7
    notes = []
    beat = 0
    while beat < bars * 4:
        r = rng.random()
        if r < 0.08 and notes:
            notes.append(None)
            beat += 1
            continue
        step = rng.choice([-2, -1, -1, 1, 1, 2, 3, -3])
        degree = int(np.clip(degree + step, 3, 13))
        midi = 12 * (degree // 7) + scale[degree % 7]
        hold = 2 if rng.random() < 0.2 and beat % 2 == 0 else 1
        for h in range(hold):
            if beat < bars * 4:
                notes.append(midi)
                beat += 1
    return notes[: bars * 4]


def render(spec):
    """One track from a spec dict (see `tracks()`)."""
    bpm = spec["bpm"]
    beat_s = 60.0 / bpm
    total = BEATS * beat_s + 1.0
    buf = np.zeros(int(total * RATE))
    tonic = spec["tonic"]  # midi of the key's tonic in octave 3 (48..59)
    shift = spec.get("transpose", 0)
    prog = PROGRESSIONS[spec["prog"]]
    rng = np.random.default_rng(spec["noise_seed"])

    for bar in range(BEATS // 4):
        root_pc, minor = prog[bar % len(prog)]
        root = tonic + root_pc + shift
        third = 3 if minor else 4
        t0 = bar * 4 * beat_s
        # chords: a pad held for the bar, octave 3-4
        for iv in (0, third, 7):
            add(buf, t0, 0.10 * tone(hz(root + iv), 4 * beat_s, [(1, 1.0), (2, 0.15)], 0.4))
        # bass: root an octave down, eighth notes
        for e in range(8):
            add(buf, t0 + e * beat_s / 2, 0.16 * tone(hz(root - 12), beat_s / 2 * 0.9,
                                                       [(1, 1.0), (2, 0.5), (3, 0.3)], 6.0))
    # melody (absolute midi = tonic + 12 + offset)
    notes = spec["melody"]
    i = 0
    while i < len(notes):
        m = notes[i]
        hold = 1
        while i + hold < len(notes) and notes[i + hold] == m and m is not None and hold < 2:
            hold += 1
        if m is not None:
            add(buf, i * beat_s, 0.30 * tone(hz(tonic + 12 + m + shift), hold * beat_s * 0.95,
                                             [(1, 1.0), (3, 0.11), (5, 0.04)], 2.5))
        i += hold
    # drums
    kick, snare, hat = DRUMS[spec["drums"]]
    for bar in range(BEATS // 4):
        for s in range(16):
            t = (bar * 16 + s) * beat_s / 4
            if kick[s] == "x":
                n = int(0.25 * RATE)
                tt = np.arange(n) / RATE
                f = 50 + 70 * np.exp(-tt * 30)
                body = 0.8 * np.sin(2 * np.pi * np.cumsum(f) / RATE) * np.exp(-tt * 9)
                click = 0.35 * rng.standard_normal(n) * np.exp(-tt * 250)  # broadband attack
                add(buf, t, body + click)
            if snare[s] == "x":
                n = int(0.18 * RATE)
                tt = np.arange(n) / RATE
                add(buf, t, (0.25 * rng.standard_normal(n) + 0.2 * np.sin(2 * np.pi * 185 * tt)) * np.exp(-tt * 18))
            if hat[s] == "x":
                n = int(0.05 * RATE)
                tt = np.arange(n) / RATE
                add(buf, t, 0.08 * np.diff(rng.standard_normal(n + 1)) * np.exp(-tt * 60))
    peak = np.max(np.abs(buf)) or 1.0
    return (buf / peak * 0.8).astype(np.float32)


def write_wav(path, x):
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(pcm.tobytes())


# Four sets with the same structure: "a" sets the thresholds, "b", "c" and
# "d" (other seeds, keys, tempos, drum loops and hook positions) only check
# them. "d" is the one no decision was made with.
SETS = {
    "a": dict(templates=[("t1", 120, 57, "i-VI-III-VII", True, "four", 11),
                         ("t2", 120, 50, "I-vi-IV-V", False, "break", 22),
                         ("t3", 100, 52, "i-iv-v-i", True, "half", 33)],
              unrelated=[("u1", 90, 53, "I-V-ii-vi", False, "half", 71),
                         ("u2", 140, 55, "i-v-VI-iv", True, "four", 72),
                         ("u3", 110, 49, "i-VII-VI-V", True, "break", 73)],
              hook_at=20),
    "b": dict(templates=[("t1", 124, 55, "i-VI-III-VII", True, "break", 511),
                         ("t2", 116, 53, "I-vi-IV-V", False, "half", 522),
                         ("t3", 96, 48, "i-iv-v-i", True, "four", 533)],
              unrelated=[("u1", 100, 50, "I-V-ii-vi", False, "four", 571),
                         ("u2", 132, 56, "i-v-VI-iv", True, "break", 572),
                         ("u3", 86, 52, "i-VII-VI-V", True, "half", 573)],
              hook_at=12),
    # Set "c" was added in stage 3b as a fresh held-out set: "b" was looked at
    # while the melody tracker was developed, so it no longer counts as unseen.
    "c": dict(templates=[("t1", 112, 54, "i-VI-III-VII", True, "half", 811),
                         ("t2", 128, 51, "I-vi-IV-V", False, "four", 822),
                         ("t3", 104, 49, "i-iv-v-i", True, "break", 833)],
              unrelated=[("u1", 94, 56, "I-V-ii-vi", False, "break", 871),
                         ("u2", 136, 50, "i-v-VI-iv", True, "half", 872),
                         ("u3", 118, 53, "i-VII-VI-V", True, "four", 873)],
              hook_at=28),
    # Set "d" was added after the repeated-note rule (stage 3b, after "c" and
    # the spike renders had been looked at): the fresh held-out set again.
    "d": dict(templates=[("t1", 108, 50, "i-VI-III-VII", True, "four", 911),
                         ("t2", 122, 56, "I-vi-IV-V", False, "half", 922),
                         ("t3", 98, 53, "i-iv-v-i", True, "break", 933)],
              unrelated=[("u1", 104, 51, "I-V-ii-vi", False, "half", 971),
                         ("u2", 126, 57, "i-v-VI-iv", True, "four", 972),
                         ("u3", 90, 48, "i-VII-VI-V", True, "break", 973)],
              hook_at=4),
}


def tracks(set_name="a"):
    """(name, spec) for every rendered track and the list of pairs."""
    conf = SETS[set_name]
    hook_at = conf["hook_at"]
    specs = {}
    pairs = []
    templates = conf["templates"]
    hard_progs = {
        "t1": ["i-iv-v-i", "i-VII-VI-V", "i-iv-VII-III"],
        "t2": ["I-ii-iii-IV", "I-IV-I-V", "I-V-ii-vi"],
        "t3": ["i-VI-III-VII", "i-VII-VI-V", "i-iv-VII-III"],
    }
    for name, bpm, tonic, prog, minor, drums, seed in templates:
        mel = melody_for(np.random.default_rng(seed), minor)
        base = dict(bpm=bpm, tonic=tonic, prog=prog, minor=minor, drums=drums, melody=mel, noise_seed=seed)
        specs[name] = base
        specs[name + "-same"] = dict(base, noise_seed=seed + 1)
        specs[name + "-up3"] = dict(base, transpose=3, noise_seed=seed + 2)
        specs[name + "-down2"] = dict(base, transpose=-2, noise_seed=seed + 3)
        specs[name + "-fast"] = dict(base, bpm=round(bpm * 1.05, 2), noise_seed=seed + 4)
        specs[name + "-slow"] = dict(base, bpm=round(bpm * 0.95, 2), noise_seed=seed + 5)
        # hook copy: a foreign track (other progression, drums, melody) with
        # the template's first 8 bars of melody from beat `hook_at` on (not
        # on a window boundary of the check).
        fmel = melody_for(np.random.default_rng(seed + 100), minor)
        fmel = fmel[:hook_at] + mel[:32] + fmel[hook_at + 32:]
        other = {"four": "break", "break": "half", "half": "four"}[drums]
        specs[name + "-hook"] = dict(base, prog=hard_progs[name][0], drums=other,
                                     melody=fmel, noise_seed=seed + 6)
        for kind in ("same", "up3", "down2", "fast", "slow", "hook"):
            pairs.append({"template": name, "candidate": f"{name}-{kind}", "expect": "copy", "kind": kind})
        # hard negatives: same tempo, key, drums; other progression and melody
        for j, hp in enumerate(hard_progs[name]):
            n = f"{name}-hard{j + 1}"
            specs[n] = dict(base, prog=hp, melody=melody_for(np.random.default_rng(seed + 200 + j), minor),
                            noise_seed=seed + 7 + j)
            pairs.append({"template": name, "candidate": n, "expect": "foreign", "kind": "hard"})
    # unrelated tracks, each against every template
    unrelated = conf["unrelated"]
    for name, bpm, tonic, prog, minor, drums, seed in unrelated:
        specs[name] = dict(bpm=bpm, tonic=tonic, prog=prog, minor=minor, drums=drums,
                           melody=melody_for(np.random.default_rng(seed), minor), noise_seed=seed)
        for t in ("t1", "t2", "t3"):
            pairs.append({"template": t, "candidate": name, "expect": "foreign", "kind": "unrelated"})
    # the templates against each other
    for a in ("t1", "t2", "t3"):
        for b in ("t1", "t2", "t3"):
            if a != b:
                pairs.append({"template": a, "candidate": b, "expect": "foreign", "kind": "other-template"})
    # A foreign track must never share the template's progression.
    for p in pairs:
        if p["expect"] == "foreign":
            a, b = specs[p["template"]]["prog"], specs[p["candidate"]]["prog"]
            assert shared_bars(PROGRESSIONS[a], PROGRESSIONS[b]) <= MAX_SHARED_BARS, (a, b)
    return specs, pairs


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--keep-wavs", default="")
    ap.add_argument("--set", default="a", choices=sorted(SETS))
    a = ap.parse_args(argv)
    from ir_music import analyze

    specs, pairs = tracks(a.set)
    os.makedirs(a.out, exist_ok=True)
    wav_dir = a.keep_wavs or tempfile.mkdtemp(prefix="ir-music-calib-")
    os.makedirs(wav_dir, exist_ok=True)
    for name in sorted(specs):
        write_wav(os.path.join(wav_dir, name + ".wav"), render(specs[name]))

    def measure(name, hint, out_name):
        r = analyze.analyze(os.path.join(wav_dir, name + ".wav"), True, hint)
        f = r["features"]
        fixture = {"name": out_name, "bpm": r["bpm"], "beats": len(r["beats_s"]),
                   "chroma": f["chroma"], "melody": f["melody"], "rhythm": f["rhythm"],
                   "version": f["version"]}
        with open(os.path.join(a.out, out_name + ".json"), "w") as fh:
            json.dump(fixture, fh, separators=(",", ":"))
        print(f"{out_name}: bpm {r['bpm']:.1f}, {len(r['beats_s'])} beats, key {r['key']}", file=sys.stderr)
        return r["bpm"]

    # Templates without a hint (as the app analyses them), every candidate
    # with its template's tempo as the hint (as the app checks a variant).
    tempo = {t: measure(t, None, t) for t in sorted({p["template"] for p in pairs})}
    for p in pairs:
        p["fixture"] = p["template"] + "__" + p["candidate"]
        measure(p["candidate"], tempo[p["template"]], p["fixture"])
    if not a.keep_wavs:
        for name in specs:
            os.remove(os.path.join(wav_dir, name + ".wav"))
        os.rmdir(wav_dir)
    with open(os.path.join(a.out, "pairs.json"), "w") as fh:
        json.dump(pairs, fh, indent=1)


if __name__ == "__main__":
    main()
