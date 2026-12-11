"""Entry point: `python -I -m ir_music --mode probe|generate|analyze`.

Protocol: exactly one JSON line on stdin, JSON lines on the *real* stdout.
`sys.stdout` is rebound to stderr before any library import so a stray print
from torch/transformers can never corrupt a protocol line. Errors leave as
`music.*` sentinels only — never a message or path that could carry user data.
"""

import os
import sys

# Offline before anything else is imported: nothing may download silently.
os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["TRANSFORMERS_OFFLINE"] = "1"
os.environ["HF_DATASETS_OFFLINE"] = "1"
os.environ["TOKENIZERS_PARALLELISM"] = "false"

_PROTO = os.fdopen(os.dup(sys.stdout.fileno()), "w", buffering=1, encoding="utf-8")
sys.stdout = sys.stderr

import argparse  # noqa: E402
import json  # noqa: E402

from . import protocol  # noqa: E402

MODES = ("probe", "generate", "analyze")
# Which command each mode accepts. A generate process never sees a path.
ACCEPTS = {"probe": protocol.CMD_PROBE, "generate": protocol.CMD_GENERATE,
           "analyze": protocol.CMD_ANALYZE}


def send(msg):
    _PROTO.write(protocol.encode(msg))
    _PROTO.flush()


def main(argv=None):
    ap = argparse.ArgumentParser(prog="ir_music")
    ap.add_argument("--mode", required=True, choices=MODES)
    a = ap.parse_args(argv)
    try:
        line = sys.stdin.readline()
        cmd = json.loads(line) if line.strip() else {}
        name = cmd.get("cmd") if isinstance(cmd, dict) else None
        if name != ACCEPTS[a.mode]:
            send(protocol.error("music.wrong_command"))
            return 2
        if a.mode == "probe":
            from . import probe
            return probe.run(send)
        if a.mode == "generate":
            from . import generate
            try:
                return generate.run(send, cmd)
            except generate.JobError as e:
                send(protocol.error(e.sentinel))
                return 1
        from . import analyze
        try:
            return analyze.run(send, cmd)
        except analyze.AnalyzeError as e:
            send(protocol.error(e.sentinel))
            return 1
    except Exception as e:  # noqa: BLE001 - every failure becomes a sentinel
        send(protocol.error("music.internal:" + type(e).__name__))
        return 1


if __name__ == "__main__":
    sys.exit(main())
