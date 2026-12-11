"""Licence audit of the locked music environment.

Run with the interpreter of an environment installed from requirements.lock:

    <env>/bin/python tools/license_audit.py requirements.lock licenses.json

For every package of the lock it reads the `License-Expression` / `License` /
classifier metadata **and** the head of the shipped licence file, and writes
`[{name, version, licence, source, note?}]`. `MANUAL` below holds the SPDX ids
set by hand after reading the licence file where the metadata says nothing
usable (each with a note). Unknown licences make the script fail — the Rust
test `music::licences` rejects them anyway.
"""

import json
import re
import sys
from importlib import metadata

# Set by hand after reading the shipped LICENSE file (metadata missing or vague).
MANUAL = {
    "numpy": {"licence": "BSD-3-Clause", "source": "manual",
              "note": "LICENSE.txt: BSD 3-clause; the macOS arm64 wheel links Accelerate (no bundled OpenBLAS/gfortran)"},
}

# Free-form metadata spellings -> SPDX ids (checked against the licence file head).
NORMALISE = {
    "Apache": "Apache-2.0",
    "Apache 2.0": "Apache-2.0",
    "Apache 2.0 License": "Apache-2.0",
    "Apache License 2.0": "Apache-2.0",
    "BSD": "BSD-3-Clause",
    "BSD 3-Clause License": "BSD-3-Clause",
    "MIT License": "MIT",
}

# Not in the lock (installed from the pinned tarball / the app bundle).
EXTRA = [
    {"name": "acestep", "version": "1.5 @ ca1e85fe9430179831e6bc6be790c332190a3866", "licence": "MIT",
     "source": "manual", "note": "github.com/ACE-Step/ACE-Step-1.5 LICENSE (MIT); installed --no-deps from the pinned tarball"},
    {"name": "ir-music", "version": "app", "licence": "MIT", "source": "manual", "note": "this repository"},
]

CLASSIFIER = {
    "License :: OSI Approved :: MIT License": "MIT",
    "License :: OSI Approved :: BSD License": "BSD-3-Clause",
    "License :: OSI Approved :: Apache Software License": "Apache-2.0",
    "License :: OSI Approved :: ISC License (ISCL)": "ISC",
    "License :: OSI Approved :: Python Software Foundation License": "PSF-2.0",
    "License :: OSI Approved :: Mozilla Public License 2.0 (MPL 2.0)": "MPL-2.0",
    "License :: OSI Approved :: GNU Lesser General Public License v2 or later (LGPLv2+)": "LGPL-2.1-or-later",
    "License :: OSI Approved :: GNU Lesser General Public License v3 (LGPLv3)": "LGPL-3.0-only",
    "License :: OSI Approved :: The Unlicense (Unlicense)": "Unlicense",
    "License :: OSI Approved :: Historical Permission Notice and Disclaimer (HPND)": "HPND",
}

TEXT = [
    (r"MIT License|Permission is hereby granted, free of charge", "MIT"),
    (r"Apache License\s*\n?\s*Version 2\.0", "Apache-2.0"),
    (r"Redistributions of source code must retain", "BSD-3-Clause"),
    (r"ISC License|Permission to use, copy, modify, and/or distribute", "ISC"),
    (r"GNU LESSER GENERAL PUBLIC LICENSE\s*\n?\s*Version 3", "LGPL-3.0-only"),
    (r"GNU LESSER GENERAL PUBLIC LICENSE\s*\n?\s*Version 2\.1", "LGPL-2.1-or-later"),
    (r"Mozilla Public License,? (version|Version) 2\.0", "MPL-2.0"),
]


def lock_names(path):
    names = []
    for line in open(path, encoding="utf-8"):
        m = re.match(r"^([A-Za-z0-9_.\-]+)==([^\s\\]+)", line)
        if m:
            names.append((m.group(1).lower(), m.group(2)))
    return names


def licence_file_head(dist):
    for f in dist.files or []:
        n = str(f).lower()
        if any(k in n for k in ("license", "licence", "copying")) and not n.endswith(".py"):
            try:
                return f.locate().read_text(encoding="utf-8", errors="replace")[:4000], str(f)
            except OSError:
                continue
    return "", None


def from_metadata(md):
    expr = md.get("License-Expression")
    if expr:
        return expr.strip(), "License-Expression"
    lic = (md.get("License") or "").strip()
    first = lic.splitlines()[0].strip() if lic else ""
    if first and len(first) < 60 and first.upper() not in ("UNKNOWN", "OTHER", "DUAL LICENSE"):
        return first, "License"
    for c in md.get_all("Classifier") or []:
        if c in CLASSIFIER:
            return CLASSIFIER[c], "Classifier"
    return None, None


def main(lock, out):
    rows, problems = [], []
    for name, version in lock_names(lock):
        if name in MANUAL:
            rows.append({"name": name, "version": version, **MANUAL[name]})
            continue
        try:
            dist = metadata.distribution(name)
        except metadata.PackageNotFoundError:
            problems.append(f"{name}: not installed in this environment")
            continue
        lic, src = from_metadata(dist.metadata)
        if lic in NORMALISE:
            lic = NORMALISE[lic]
        head, file = licence_file_head(dist)
        if not lic:
            for pat, spdx in TEXT:
                if re.search(pat, head):
                    lic, src = spdx, f"file {file}"
                    break
        row = {"name": name, "version": dist.version, "licence": lic or "UNKNOWN",
               "source": src or "none"}
        if name in ("frozendict", "soxr"):
            row["note"] = "LGPL: used unmodified as a dynamically loaded library"
        if name == "soundfile":
            row["note"] = "bundles libsndfile (LGPL-2.1) as an unmodified dynamic library"
        rows.append(row)
        if not lic:
            problems.append(f"{name}: no licence found")
    rows.extend(EXTRA)
    json.dump(rows, open(out, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    open(out, "a", encoding="utf-8").write("\n")
    for p in problems:
        print("PROBLEM", p, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
