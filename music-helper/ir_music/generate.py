"""`--mode generate`: one `Generate` job, text to music only.

The job carries text, numbers and seeds — never a path or audio (see
`music-protocol/src/lib.rs::GenerateJob`). The model is loaded once, every seed
is generated one after another in this process (batch size 1), each result is
written as `v<i>.wav` (PCM 24-bit, 48 kHz, stereo) into the working directory
the app chose, and the process exits — that frees the model and every MPS
buffer for sure.

Recipe from the approved spike (`music-spike/scripts/gen.py`, path
`mps-bf16`): bfloat16 handler, PyTorch-MPS DiT and VAE (no MLX), no language
model, downloads replaced by a hard error, offline env vars.

**Legal core (pinned by the Rust test `generate_py_is_text_to_music_only`):**
`GenerationParams` is built with explicit text-to-music values and checked by
an `assert` right after; reference/source audio and audio codes stay empty;
DCW is switched off explicitly (ACE-Step turns it on for turbo models by
default and `pytorch-wavelets` is deliberately not installed).
"""

import gc
import os
import time

from . import protocol

# ACE-Step's spelling of the 24 keys (`acestep/constants.py` VALID_KEYSCALES).
# The left side is the serde name of `music_protocol::Key`; a Rust test checks
# every pair against `Key::as_acestep`.
KEYS = {
    "c_major": "C major", "c_sharp_major": "C# major", "d_major": "D major",
    "d_sharp_major": "D# major", "e_major": "E major", "f_major": "F major",
    "f_sharp_major": "F# major", "g_major": "G major", "g_sharp_major": "G# major",
    "a_major": "A major", "a_sharp_major": "A# major", "b_major": "B major",
    "c_minor": "C minor", "c_sharp_minor": "C# minor", "d_minor": "D minor",
    "d_sharp_minor": "D# minor", "e_minor": "E minor", "f_minor": "F minor",
    "f_sharp_minor": "F# minor", "g_minor": "G minor", "g_sharp_minor": "G# minor",
    "a_minor": "A minor", "a_sharp_minor": "A# minor", "b_minor": "B minor",
}

PEAK_PAIRS = 400
SAMPLE_RATE = 48000


class JobError(Exception):
    """Carries a `music.*` sentinel out of the job."""

    def __init__(self, sentinel):
        super().__init__(sentinel)
        self.sentinel = sentinel


def read_job(cmd):
    """The job fields, exactly the allowed set. Anything else is refused."""
    job = {k: v for k, v in cmd.items() if k != "cmd"}
    if set(job) != set(protocol.GENERATE_JOB_FIELDS):
        raise JobError("music.bad_job")
    if not isinstance(job["seeds"], list) or not job["seeds"]:
        raise JobError("music.bad_variants")
    key = job["key"]
    if key is not None and key not in KEYS:
        raise JobError("music.bad_job")
    return job


def peaks(data, pairs=PEAK_PAIRS):
    """`pairs` [min, max] pairs over all channels (data: frames x channels)."""
    import numpy as np

    n = data.shape[0]
    out = []
    if n == 0:
        return out
    edges = np.linspace(0, n, pairs + 1).astype(int)
    for a, b in zip(edges[:-1], edges[1:]):
        if b <= a:
            b = min(n, a + 1)
        chunk = data[a:b]
        out.append([round(float(chunk.min()), 4), round(float(chunk.max()), 4)])
    return out


def _no_download(*_a, **_k):
    raise RuntimeError("download refused: the music helper runs offline")


def load_handler():
    """The spike's `mps-bf16` handler, without the language model."""
    import torch

    import acestep.model_downloader as md
    md.MAIN_MODEL_COMPONENTS[:] = [c for c in md.MAIN_MODEL_COMPONENTS if "lm" not in c]
    md.ensure_main_model = _no_download
    import acestep.core.generation.handler.init_service_downloads as isd
    isd.ensure_main_model = _no_download
    isd.ensure_dit_model = _no_download
    from acestep.handler import AceStepHandler

    class Handler(AceStepHandler):
        def _load_main_model_from_checkpoint(self, **kw):
            self.dtype = torch.bfloat16  # the repo's MPS default (float32) does not fit 16 GB
            return super()._load_main_model_from_checkpoint(**kw)

    h = Handler()
    # ACE-Step keeps its step-time estimates in <project root>/.cache — that
    # would land in the job's library folder. The app's cache folder instead.
    cache = os.environ.get("IR_MUSIC_CACHE_DIR", "")
    if cache:
        h._progress_estimates_path = os.path.join(cache, "acestep", "progress_estimates.json")
        h._load_progress_estimates()
    _msg, ok = h.initialize_service(project_root="", config_path="acestep-v15-turbo", device="mps",
                                    use_mlx_dit=False)
    if not ok or str(h.device) != "mps":
        raise JobError("music.model_load_failed")
    h.use_mlx_vae = False  # the MLX VAE pushed the footprint to 21.6 GB in the spike
    h.mlx_vae = None
    gc.collect()
    return h


def build_params(job, seed):
    from acestep.inference import GenerationParams

    key = KEYS[job["key"]] if job["key"] is not None else ""
    p = GenerationParams(
        task_type="text2music",
        reference_audio=None,
        src_audio=None,
        audio_codes="",
        caption=job["caption"],
        lyrics="[Instrumental]",
        instrumental=True,
        bpm=job["bpm"],
        keyscale=key,
        timesignature=str(job["time_signature"]),
        duration=float(job["duration_s"]),
        seed=int(seed),
        inference_steps=int(job["steps"]),
        thinking=False,
        use_cot_metas=False,
        use_cot_caption=False,
        use_cot_language=False,
        dcw_enabled=False,
    )
    assert p.task_type == "text2music" and p.reference_audio is None and p.src_audio is None and not p.audio_codes
    assert p.dcw_enabled is False and p.instrumental is True and p.thinking is False
    return p


def to_frames(tensor):
    """Tensor (channels, samples) → float32 frames x 2 (stereo)."""
    import numpy as np

    a = tensor.detach().float().cpu().numpy()
    if a.ndim == 1:
        a = a[None, :]
    a = a.T
    if a.shape[1] == 1:
        a = np.repeat(a, 2, axis=1)
    elif a.shape[1] > 2:
        a = a[:, :2]
    if not np.isfinite(a).all():
        raise JobError("music.bad_output")
    return np.clip(a, -1.0, 1.0).astype(np.float32)


def write_wav(name, frames):
    import soundfile as sf

    tmp = "." + name + ".part"
    sf.write(tmp, frames, SAMPLE_RATE, subtype="PCM_24", format="WAV")
    os.replace(tmp, name)


def run(send, cmd):
    job = read_job(cmd)
    seeds = [int(s) for s in job["seeds"]]
    n = len(seeds)

    if os.environ.get("HF_HUB_OFFLINE") != "1":
        raise JobError("music.not_offline")

    import torch

    if not torch.backends.mps.is_available():
        raise JobError("music.mps_unavailable")
    ckpt = os.environ.get("ACESTEP_CHECKPOINTS_DIR", "")
    if not ckpt or not os.path.isdir(os.path.join(ckpt, "acestep-v15-turbo")):
        raise JobError("music.weights_missing")

    send(protocol.progress("load", 0, n, 0, 1))
    h = load_handler()
    send(protocol.progress("load", 0, n, 1, 1))

    from acestep.inference import GenerationConfig, generate_music

    for i, seed in enumerate(seeds):
        state = {"phase": "generate"}

        def on_progress(value, desc=None, _i=i):
            try:
                v = max(0.0, min(1.0, float(value)))
            except (TypeError, ValueError):
                return
            phase = "decode" if v >= 0.8 else "generate"
            state["phase"] = phase
            send(protocol.progress(phase, _i, n, int(v * 1000), 1000))

        send(protocol.progress("generate", i, n, 0, 1000))
        t0 = time.time()
        p = build_params(job, seed)
        c = GenerationConfig(batch_size=1, use_random_seed=False, seeds=[seed], audio_format="wav")
        r = generate_music(h, None, p, c, save_dir=None, progress=on_progress)
        torch.mps.synchronize()
        gen_ms = int((time.time() - t0) * 1000)
        if not r.success or not r.audios or r.audios[0].get("tensor") is None:
            raise JobError("music.generation_failed")
        if int(r.audios[0].get("sample_rate", SAMPLE_RATE)) != SAMPLE_RATE:
            raise JobError("music.bad_output")
        send(protocol.progress("write", i, n, 0, 1))
        frames = to_frames(r.audios[0]["tensor"])
        name = "v%d.wav" % i
        write_wav(name, frames)
        send(protocol.variant(i, seed, name, frames.shape[0] / SAMPLE_RATE, gen_ms, peaks(frames)))
        del r, frames
        torch.mps.empty_cache()
        gc.collect()

    send(protocol.done())
    return 0
