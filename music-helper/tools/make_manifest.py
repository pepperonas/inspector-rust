"""Write weights.manifest.json for the pinned ACE-Step 1.5 weights.

    python3 tools/make_manifest.py weights.manifest.json [<local checkpoints dir> [<acestep/models/turbo dir>]]

Lists the HF repo tree at the pinned revision, keeps only what the turbo
text-to-music path needs (DiT `acestep-v15-turbo/**`, `vae/**`, the
`Qwen3-Embedding-0.6B/**` text encoder, top-level `config.json`) — every LM
folder is excluded — and records path, size and sha256 (the LFS oid; for small
non-LFS files the sha256 of the downloaded bytes). ACE-Step's
`initialize_service` overwrites the two model-code files of the DiT folder with
its own copies from the pinned code, so with the pinned tarball's
`acestep/models/turbo` folder those files get an `alt` entry (also accepted). With a local checkpoints
folder it hashes each file there and reports mismatches; it never modifies it.
"""

import hashlib
import json
import os
import sys
import urllib.request

REPO = "ACE-Step/Ace-Step1.5"
REVISION = "19671f406d603126926c1b7e2adc169acbcade22"
KEEP_PREFIX = ("acestep-v15-turbo/", "vae/", "Qwen3-Embedding-0.6B/")
KEEP_FILES = ("config.json",)


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "ir-music-manifest"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return r.read()


def keep(path):
    return path in KEEP_FILES or path.startswith(KEEP_PREFIX)


def sha256_file(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main(out, local=None, code_dir=None):
    tree = json.loads(get(f"https://huggingface.co/api/models/{REPO}/tree/{REVISION}?recursive=1"))
    files = []
    for e in tree:
        if e.get("type") != "file" or not keep(e["path"]):
            continue
        lfs = e.get("lfs")
        if lfs:
            sha, size = lfs["oid"], lfs["size"]
        else:
            data = get(f"https://huggingface.co/{REPO}/resolve/{REVISION}/{e['path']}")
            sha, size = hashlib.sha256(data).hexdigest(), len(data)
        files.append({"path": e["path"], "size": size, "sha256": sha})
    if code_dir:
        for f in files:
            base = os.path.basename(f["path"])
            p = os.path.join(code_dir, base)
            if f["path"].startswith("acestep-v15-turbo/") and base.endswith(".py") and os.path.isfile(p):
                f["alt"] = [{"size": os.path.getsize(p), "sha256": sha256_file(p),
                             "why": "ACE-Step's initialize_service overwrites this file with its own copy "
                                    "(acestep/models/turbo) from the pinned code"}]
    files.sort(key=lambda f: f["path"])
    manifest = {"repo": REPO, "revision": REVISION, "files": files}
    with open(out, "w", encoding="utf-8") as f:
        json.dump(manifest, f, indent=1)
        f.write("\n")
    total = sum(f["size"] for f in files)
    print(f"{len(files)} files, {total / 1e9:.2f} GB")
    if local:
        bad = 0
        for f in files:
            p = os.path.join(local, f["path"])
            if not os.path.isfile(p):
                print("MISSING", f["path"])
                bad += 1
            elif (os.path.getsize(p), sha256_file(p)) not in [(f["size"], f["sha256"])] + [
                    (a["size"], a["sha256"]) for a in f.get("alt", [])]:
                print("MISMATCH", f["path"])
                bad += 1
        print("local check:", "all match" if bad == 0 else f"{bad} problem(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
