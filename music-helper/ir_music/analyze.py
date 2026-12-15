"""`--mode analyze`: measure one audio file — numbers only, never audio.

The template's path reaches this mode and no other (a generate process
refuses `Analyze`, see `__main__.py`). Nothing here imports torch or ACE-Step
(pinned by the Rust test `analyze_py_never_loads_the_model`), so an analysis
process is small and quick.

Measured (spec "Analyse-Ort"): duration, tempo + beats + a confidence, key
(Krumhansl-Schmuckler on the mean CQT chroma) + a confidence, loudness
(BS.1770-4 integrated LUFS — display only), energy (mean RMS in dBFS),
brightness (median spectral centroid), section boundaries (agglomerative
clustering of beat-synchronous chroma + MFCC, snapped to bars) with the energy
of each section, and the downbeat phase. With `want_features` also the
beat-synchronous features of the similarity check (chroma, melody, rhythm).

Every decision (similarity verdict, section labels, the prompt) is made in
Rust; this module only measures.
"""

import os

from . import protocol

SR = 22050
HOP = 512
BEATS_PER_BAR = 4

# Krumhansl-Kessler key profiles (C major / C minor).
MAJOR = (6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88)
MINOR = (6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17)

# Serde names of `music_protocol::Key`, majors first from C (as in generate.py).
KEY_NAMES = (
    "c_major", "c_sharp_major", "d_major", "d_sharp_major", "e_major", "f_major",
    "f_sharp_major", "g_major", "g_sharp_major", "a_major", "a_sharp_major", "b_major",
    "c_minor", "c_sharp_minor", "d_minor", "d_sharp_minor", "e_minor", "f_minor",
    "f_sharp_minor", "g_minor", "g_sharp_minor", "a_minor", "a_sharp_minor", "b_minor",
)

# Chroma from C2 (65.4 Hz) over five octaves: below C2 a kick drum's
# fundamental would add a pitch class that never transposes with the music.
CHROMA_FMIN_HZ = 65.406
CHROMA_OCTAVES = 5

# Melody: a contour tracker over the CQT from C4 upwards (four octaves). Per
# frame the power of each semitone, relative to the frame's loudest, weighted
# towards the top (MELODY_HEIGHT_BIAS: the lead usually sits above chords and
# bass), is the evidence; a Viterbi path over "which semitone, or none" with a
# preference for staying on a note follows the line through a held note's
# decay, where a per-beat "highest strong partial" rule fell to a chord tone.
# Per beat the note is the most frequent one of the path in the beat's first
# half (a note is struck on or after the beat; the second half already sees
# the next note's attack), or none when the path is silent for most of it.
# Notes are MIDI numbers (octave kept): the comparison transposes the whole
# line, it does not fold octaves per note.
MELODY_FMIN_MIDI = 60
MELODY_OCTAVES = 4
MELODY_MIN_LEVEL = 0.12    # frame level vs the loud frames' (90th pct.) for evidence
MELODY_HEIGHT_BIAS = 32.0  # top bin weighs (1 + bias) x the bottom bin
MELODY_UNVOICED = 0.02     # evidence of "no note" per frame
MELODY_STAY = 0.9          # transition: stay on the note
MELODY_SWITCH = 0.02       # transition: note <-> no note
MELODY_JUMP_TAU = 2.0      # transition: a jump of d semitones weighs exp(-d / tau)
MELODY_BEAT_SHARE = 0.5    # part of a beat (from its start) a note is read from
MELODY_VOICED = 0.5        # share of those frames that must carry a note
# Version of the melody encoding (`Features.version`): 2 = MIDI notes from
# the contour tracker. Version 1 (unversioned) was pitch classes from the
# skyline rule; the Rust check never compares two different versions.
FEATURES_VERSION = 2

# A tempo hint narrows the beat tracker to +-HINT_WIDTH around it.
HINT_WIDTH = 0.12
HINT_MIN_BPM = 20.0
HINT_MAX_BPM = 320.0


class AnalyzeError(Exception):
    """Carries a `music.*` sentinel out of the analysis."""

    def __init__(self, sentinel):
        super().__init__(sentinel)
        self.sentinel = sentinel


def _round(x, n=4):
    return round(float(x), n)


def load(path):
    """Mono 22 050 Hz for the analysis, plus the native signal for LUFS."""
    import numpy as np
    import soundfile as sf

    try:
        data, rate = sf.read(path, dtype="float32", always_2d=True)
    except Exception as e:  # noqa: BLE001 - any decoder failure is "unreadable"
        raise AnalyzeError("music.template_unreadable") from e
    if data.size == 0 or not np.isfinite(data).all():
        raise AnalyzeError("music.template_unreadable")
    import librosa

    mono = data.mean(axis=1)
    y = librosa.resample(mono, orig_sr=rate, target_sr=SR) if rate != SR else mono
    return y.astype(np.float32), data, rate


# --- loudness (BS.1770-4, display only) -----------------------------------

def _k_filter(rate):
    """K-weighting biquads for any rate (bilinear transform of the analog
    prototypes, the pyloudnorm construction)."""
    import numpy as np

    def shelf(G, Q, fc):
        A = 10 ** (G / 40.0)
        w0 = 2.0 * np.pi * (fc / rate)
        alpha = np.sin(w0) / (2.0 * Q)
        b0 = A * ((A + 1) + (A - 1) * np.cos(w0) + 2 * np.sqrt(A) * alpha)
        b1 = -2 * A * ((A - 1) + (A + 1) * np.cos(w0))
        b2 = A * ((A + 1) + (A - 1) * np.cos(w0) - 2 * np.sqrt(A) * alpha)
        a0 = (A + 1) - (A - 1) * np.cos(w0) + 2 * np.sqrt(A) * alpha
        a1 = 2 * ((A - 1) - (A + 1) * np.cos(w0))
        a2 = (A + 1) - (A - 1) * np.cos(w0) - 2 * np.sqrt(A) * alpha
        return np.array([b0, b1, b2]) / a0, np.array([a0, a1, a2]) / a0

    def highpass(Q, fc):
        w0 = 2.0 * np.pi * (fc / rate)
        alpha = np.sin(w0) / (2.0 * Q)
        b = np.array([(1 + np.cos(w0)) / 2, -(1 + np.cos(w0)), (1 + np.cos(w0)) / 2])
        a = np.array([1 + alpha, -2 * np.cos(w0), 1 - alpha])
        return b / a[0], a / a[0]

    return [shelf(4.0, 1 / np.sqrt(2), 1500.0), highpass(0.5, 38.0)]


def lufs(data, rate):
    """Integrated loudness: K-weighting, 400 ms blocks with 75 % overlap,
    gates at -70 LUFS and -10 LU. `None` for silence."""
    import numpy as np
    from scipy.signal import lfilter

    x = data.astype(np.float64)
    for b, a in _k_filter(rate):
        x = lfilter(b, a, x, axis=0)
    block = int(round(0.4 * rate))
    hop = int(round(0.1 * rate))
    if x.shape[0] < block:
        return None
    starts = range(0, x.shape[0] - block + 1, hop)
    z = np.array([np.mean(x[s:s + block] ** 2, axis=0).sum() for s in starts])
    with np.errstate(divide="ignore"):
        l_blocks = -0.691 + 10 * np.log10(z)
    keep = z[l_blocks > -70.0]
    if keep.size == 0:
        return None
    rel = -0.691 + 10 * np.log10(keep.mean()) - 10.0
    keep = z[(l_blocks > -70.0) & (l_blocks > rel)]
    if keep.size == 0:
        return None
    return float(-0.691 + 10 * np.log10(keep.mean()))


# --- key ------------------------------------------------------------------

def estimate_key(chroma_mean):
    """(serde key name, confidence 0..1): best Pearson correlation with the
    24 rotated Krumhansl-Kessler profiles; confidence = its margin over the
    runner-up, scaled."""
    import numpy as np

    c = np.asarray(chroma_mean, dtype=float)
    if not np.isfinite(c).all() or c.std() < 1e-9:
        return None, 0.0
    scores = []
    for minor, prof in ((False, MAJOR), (True, MINOR)):
        p = np.asarray(prof)
        for tonic in range(12):
            r = np.corrcoef(c, np.roll(p, tonic))[0, 1]
            scores.append((r, tonic + (12 if minor else 0)))
    scores.sort(reverse=True)
    best, second = scores[0], scores[1]
    conf = max(0.0, min(1.0, (best[0] - second[0]) * 5.0)) if best[0] > 0 else 0.0
    return KEY_NAMES[best[1]], conf


# --- structure ------------------------------------------------------------

def downbeat_phase(onset, beats):
    """Which of the four beat phases carries the most onset energy."""
    import numpy as np

    if len(beats) < BEATS_PER_BAR:
        return 0
    sums = [float(np.sum(onset[beats[p::BEATS_PER_BAR]])) for p in range(BEATS_PER_BAR)]
    return int(np.argmax(sums))


def boundaries(y, beats, beat_times, duration, phase, rms):
    """Section start times (first = 0.0) and the mean RMS of each section."""
    import librosa
    import numpy as np

    starts = [0.0]
    if len(beats) >= 16:
        chroma = librosa.feature.chroma_cqt(y=y, sr=SR, hop_length=HOP)
        mfcc = librosa.feature.mfcc(y=y, sr=SR, hop_length=HOP, n_mfcc=13)
        feat = np.vstack([librosa.util.normalize(chroma, axis=0),
                          librosa.util.normalize(mfcc, axis=1)])
        sync = librosa.util.sync(feat, list(beats), aggregate=np.median)
        k = int(max(3, min(8, round(duration / 30.0))))
        k = min(k, sync.shape[1])
        if k >= 2:
            bounds = librosa.segment.agglomerative(sync, k)
            # `sync` column i covers beats[i-1]..beats[i] (column 0 = before
            # the first beat). Snap each boundary to the nearest bar line.
            bars = [i for i in range(len(beat_times)) if (i - phase) % BEATS_PER_BAR == 0]
            for b in bounds:
                bi = max(0, int(b) - 1)
                if not bars:
                    continue
                bar = min(bars, key=lambda i: abs(i - bi))
                t = float(beat_times[bar])
                if t > 1.0 and t < duration - 1.0 and all(abs(t - s) > 2.0 for s in starts):
                    starts.append(t)
    starts.sort()
    t_rms = librosa.frames_to_time(np.arange(len(rms)), sr=SR, hop_length=HOP)
    energy = []
    for i, s in enumerate(starts):
        e = starts[i + 1] if i + 1 < len(starts) else duration
        m = (t_rms >= s) & (t_rms < e)
        energy.append(_round(float(np.mean(rms[m])) if m.any() else 0.0))
    return [_round(s, 3) for s in starts], energy


# --- similarity features --------------------------------------------------

def melody_contour(cqt):
    """Per frame the MIDI note of the melody line, or -1 (no note).

    Viterbi over K semitone states plus one "no note" state. Evidence of a
    semitone = its power relative to the frame's loudest, times the height
    weight, times how loud the frame is (quiet frames carry no evidence);
    "no note" has a constant evidence. Pure numpy, a few ms per minute."""
    import numpy as np

    power = np.asarray(cqt, dtype=np.float64) ** 2
    k, t = power.shape
    if t == 0:
        return np.zeros(0, dtype=int)
    peak = power.max(axis=0, keepdims=True)
    peak[peak <= 0] = 1.0
    level = power.sum(axis=0)
    ref = float(np.percentile(level, 90))
    loud = np.clip(level / (MELODY_MIN_LEVEL * ref + 1e-12), 0.0, 1.0) if ref > 0 else np.zeros(t)
    height = (1.0 + MELODY_HEIGHT_BIAS * np.arange(k) / max(k - 1, 1)) / (1.0 + MELODY_HEIGHT_BIAS)
    evidence = np.vstack([(power / peak) * height[:, None] * loud, np.full((1, t), MELODY_UNVOICED)])
    log_e = np.log(evidence + 1e-6)

    dist = np.abs(np.arange(k)[:, None] - np.arange(k)[None, :])
    jump = np.exp(-dist / MELODY_JUMP_TAU)
    np.fill_diagonal(jump, 0.0)
    jump *= (1.0 - MELODY_STAY - MELODY_SWITCH) / jump.sum(axis=1, keepdims=True)
    np.fill_diagonal(jump, MELODY_STAY)
    trans = np.zeros((k + 1, k + 1))
    trans[:k, :k] = jump
    trans[:k, k] = MELODY_SWITCH
    trans[k, :k] = MELODY_SWITCH / k
    trans[k, k] = 1.0 - MELODY_SWITCH
    log_t = np.log(trans + 1e-12)

    score = log_e[:, 0].copy()
    back = np.zeros((k + 1, t), dtype=np.int32)
    cols = np.arange(k + 1)
    for i in range(1, t):
        cand = score[:, None] + log_t
        back[:, i] = np.argmax(cand, axis=0)
        score = cand[back[:, i], cols] + log_e[:, i]
    path = np.zeros(t, dtype=np.int32)
    path[-1] = int(np.argmax(score))
    for i in range(t - 1, 0, -1):
        path[i - 1] = back[path[i], i]
    return np.where(path < k, path + MELODY_FMIN_MIDI, -1)


def melody_per_beat(contour, beats):
    """The most frequent note of the contour in the first part of each beat
    (`MELODY_BEAT_SHARE`), or None when most of it has no note."""
    import numpy as np

    out = []
    n = len(contour)
    edges = [int(b) for b in beats] + [n]
    for i in range(len(beats)):
        a = edges[i]
        b = max(a + 1, edges[i + 1])
        end = max(a + 1, a + int((b - a) * MELODY_BEAT_SHARE))
        seg = np.asarray(contour[a:min(end, n)])
        notes = seg[seg >= 0]
        if seg.size == 0 or notes.size < MELODY_VOICED * seg.size:
            out.append(None)
            continue
        vals, counts = np.unique(notes, return_counts=True)
        out.append(int(vals[int(np.argmax(counts))]))
    return out


def features(y, beats, onset):
    """Beat-synchronous chroma (harmonic part), melody note (MIDI) and
    rhythm (onset strength at four sub-beat positions)."""
    import librosa
    import numpy as np

    n = len(beats)
    if n < 2:
        return {"chroma": [], "melody": [], "rhythm": [], "version": FEATURES_VERSION}
    harm = librosa.effects.hpss(y)[0]
    chroma = librosa.feature.chroma_cqt(y=harm, sr=SR, hop_length=HOP, norm=None,
                                        fmin=CHROMA_FMIN_HZ, n_octaves=CHROMA_OCTAVES)
    edges = list(beats) + [chroma.shape[1]]
    ch_out = []
    for i in range(n):
        a, b = int(edges[i]), max(int(edges[i]) + 1, int(edges[i + 1]))
        v = np.median(chroma[:, a:b], axis=1)
        norm = float(np.linalg.norm(v))
        ch_out.append([_round(x) for x in (v / norm if norm > 1e-9 else np.zeros(12))])

    fmin = librosa.midi_to_hz(MELODY_FMIN_MIDI)
    cqt = np.abs(librosa.cqt(harm, sr=SR, hop_length=HOP, fmin=fmin,
                             n_bins=12 * MELODY_OCTAVES, bins_per_octave=12))
    melody = melody_per_beat(melody_contour(cqt), edges[:-1])

    rhythm = []
    for i in range(n):
        a = int(edges[i])
        b = int(edges[i + 1]) if i + 1 < n else a + (a - int(edges[i - 1]) if i > 0 else 1)
        span = max(1, b - a)
        v = []
        for k in range(4):
            c = a + int(round(k * span / 4.0))
            lo, hi = max(0, c - 1), min(len(onset), c + 2)
            v.append(float(onset[lo:hi].max()) if hi > lo else 0.0)
        v = np.asarray(v)
        norm = float(np.linalg.norm(v))
        rhythm.append([_round(x) for x in (v / norm if norm > 1e-9 else np.zeros(4))])
    return {"chroma": ch_out, "melody": melody, "rhythm": rhythm, "version": FEATURES_VERSION}


def analyze(path, want_features, tempo_hint=None):
    """Every measured number of one file as the protocol's `Analysis` dict.

    `tempo_hint` (the template's tempo, when a variant is checked against it)
    narrows the beat tracker to +-12 % of that tempo. Beat trackers often lock
    onto 1/2, 2/3 or 2x of the real tempo; without the hint a copy and its
    template could land on different grids and their beat-synchronous
    features would not line up."""
    import librosa
    import numpy as np

    y, native, rate = load(path)
    duration = len(y) / SR
    if duration < 2.0:
        raise AnalyzeError("music.template_too_short")
    onset = librosa.onset.onset_strength(y=y, sr=SR, hop_length=HOP)
    kw = {}
    if tempo_hint is not None and HINT_MIN_BPM <= tempo_hint <= HINT_MAX_BPM:
        import scipy.stats

        kw["prior"] = scipy.stats.uniform(tempo_hint * (1 - HINT_WIDTH), tempo_hint * 2 * HINT_WIDTH)
    tempo, beats = librosa.beat.beat_track(onset_envelope=onset, sr=SR, hop_length=HOP, **kw)
    bpm = float(np.atleast_1d(tempo)[0]) if np.size(tempo) else 0.0
    beats = np.asarray(beats, dtype=int)
    beat_times = librosa.frames_to_time(beats, sr=SR, hop_length=HOP)
    mean_all = float(onset.mean()) if onset.size else 0.0
    at_beats = float(onset[beats].mean()) if beats.size else 0.0
    bpm_conf = max(0.0, min(1.0, (at_beats / mean_all - 1.0) / 2.0)) if mean_all > 0 else 0.0

    chroma_full = librosa.feature.chroma_cqt(y=y, sr=SR, hop_length=HOP, fmin=CHROMA_FMIN_HZ,
                                             n_octaves=CHROMA_OCTAVES)
    key, key_conf = estimate_key(chroma_full.mean(axis=1))
    rms = librosa.feature.rms(y=y, hop_length=HOP)[0]
    energy_db = float(20 * np.log10(max(float(rms.mean()), 1e-9)))
    centroid = librosa.feature.spectral_centroid(y=y, sr=SR, hop_length=HOP)[0]
    loud = lufs(native, rate)
    phase = downbeat_phase(onset, beats)
    starts, sec_energy = boundaries(y, beats, beat_times, duration, phase, rms)

    out = {
        "duration_s": _round(duration, 3),
        "bpm": _round(bpm, 2),
        "bpm_confidence": _round(bpm_conf, 3),
        "key": key,
        "key_confidence": _round(key_conf, 3),
        "lufs": _round(loud if loud is not None else -70.0, 2),
        "energy": _round(energy_db, 2),
        "brightness_hz": _round(float(np.median(centroid)) if centroid.size else 0.0, 1),
        "beats_s": [_round(t, 3) for t in beat_times],
        "downbeat_phase": phase,
        "boundaries_s": starts,
        "section_energy": sec_energy,
        "features": features(y, beats, onset) if want_features else None,
    }
    return out


def run(send, cmd):
    path = cmd.get("path")
    want = bool(cmd.get("want_features"))
    hint = cmd.get("tempo_hint")
    hint = float(hint) if isinstance(hint, (int, float)) and not isinstance(hint, bool) else None
    if not isinstance(path, str) or not path or not os.path.isfile(path):
        raise AnalyzeError("music.template_unreadable")
    send(protocol.progress("analyze", 0, 1, 0, 1))
    result = analyze(path, want, hint)
    send(protocol.progress("analyze", 0, 1, 1, 1))
    send(protocol.analysis(result))
    send(protocol.done())
    return 0
