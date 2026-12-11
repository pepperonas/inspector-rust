"""Plain dict builders mirroring `music-protocol/src/lib.rs`.

Names here must match the Rust side exactly (a Rust test reads this file).
Commands (app -> helper, tag "cmd"): probe, generate, analyze, shutdown.
GenerateJob fields: job_id, caption, bpm, key, time_signature, duration_s,
seeds, steps.
"""

import json

# Event variants (tag "event").
READY = "ready"
PROGRESS = "progress"
VARIANT = "variant"
ANALYSIS = "analysis"
DONE = "done"
ERROR = "error"

# Command variants (tag "cmd").
CMD_PROBE = "probe"
CMD_GENERATE = "generate"
CMD_ANALYZE = "analyze"
CMD_SHUTDOWN = "shutdown"

# The only fields a generate job may carry. generate.py reads nothing else.
GENERATE_JOB_FIELDS = (
    "job_id",
    "caption",
    "bpm",
    "key",
    "time_signature",
    "duration_s",
    "seeds",
    "steps",
)

# Fields of the analyze command (path = the file to measure; only an
# analyze process ever receives one).
ANALYZE_FIELDS = ("path", "want_features", "tempo_hint")

# Phases.
PHASES = ("load", "generate", "decode", "write", "analyze")


def ready(helper_version, torch, mps, cuda, python):
    return {"event": READY, "helper_version": helper_version, "torch": torch,
            "mps": bool(mps), "cuda": bool(cuda), "python": python}


def progress(phase, variant, of, done, total):
    assert phase in PHASES
    return {"event": PROGRESS, "phase": phase, "variant": int(variant), "of": int(of),
            "done": int(done), "total": int(total)}


def variant(index, seed, file_name, duration_s, gen_ms, peaks):
    return {"event": VARIANT, "index": int(index), "seed": int(seed), "file_name": file_name,
            "duration_s": float(duration_s), "gen_ms": int(gen_ms), "peaks": peaks}


def analysis(fields):
    out = {"event": ANALYSIS}
    out.update(fields)
    return out


def done():
    return {"event": DONE}


def error(sentinel):
    return {"event": ERROR, "error": str(sentinel)}


def encode(msg):
    """One message as one line (json.dumps escapes newlines in strings)."""
    return json.dumps(msg, ensure_ascii=False, separators=(",", ":")) + "\n"
