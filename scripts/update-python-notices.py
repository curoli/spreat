#!/usr/bin/env python3
"""Regenerate the exact Python wrapper dependency license notices."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "crates/spreat-python/THIRD_PARTY_NOTICES"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
data = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=ROOT, text=True
))
packages = {p["id"]: p for p in data["packages"]}
nodes = {n["id"]: n["dependencies"] for n in data["resolve"]["nodes"]}
root_id = next(p["id"] for p in packages.values() if p["name"] == "spreat-python" and not p["source"])
seen = set()
pending = [root_id]
while pending:
    package = pending.pop()
    if package in seen:
        continue
    seen.add(package)
    pending.extend(nodes[package])
registry = sorted((packages[i] for i in seen if packages[i]["source"]), key=lambda p: (p["name"], p["version"]))
texts = {}
lines = ["Third-party Rust dependency notices for spreat-python", "Generated from the locked dependency graph; includes build and target-specific dependencies.", ""]
for package in registry:
    directory = Path(package["manifest_path"]).parent
    files = sorted(f for f in directory.iterdir() if f.is_file() and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")))
    if not files:
        raise RuntimeError(f"No license files for {package['name']} {package['version']}")
    refs = []
    for path in files:
        content = path.read_text(encoding="utf-8").strip()
        digest = hashlib.sha256(content.encode()).hexdigest()[:16]
        texts.setdefault(digest, content)
        refs.append(f"{path.name} [{digest}]")
    lines += [f"{package['name']} {package['version']} ({package['license']}): " + ", ".join(refs)]
lines += ["", "License texts (identical copies deduplicated):", ""]
for digest, content in texts.items():
    lines += [f"----- [{digest}] -----", content, ""]
result = "\n".join(lines)
if args.check:
    if OUT.read_text(encoding="utf-8") != result:
        raise SystemExit("THIRD_PARTY_NOTICES is stale; run scripts/update-python-notices.py")
else:
    OUT.write_text(result, encoding="utf-8")
