#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# SPDX-FileCopyrightText: 2026 FantasmaGlad
"""Write the notices of the third-party crates the package holds, and fail when one has no license text."""
import html
import json
import platform
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TARGET = f"{platform.machine()}-unknown-linux-gnu"
PACKAGES = ("bonk-discord", "bot-runner")
NAMES = re.compile(r"(licen[cs]e|copying|notice|copyright)", re.I)
FALLBACK = ROOT / ".github/notices"
TOOLS = ROOT / "target/tools"


def shipped() -> set[str]:
    command = ["cargo", "tree", "--locked", "--target", TARGET, "-e", "normal", "--prefix", "none", "-f", "{p}"]
    for package in PACKAGES:
        command += ["-p", package]
    lines = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout.splitlines()
    return {" ".join(line.split()[:2]) for line in lines if line and "(/" not in line}


def texts(crate: dict) -> list[str]:
    folder = Path(crate["manifest_path"]).parent
    found = sorted(p for p in folder.iterdir() if p.is_file() and NAMES.search(p.name))
    if not found:
        listed = (f.parent for f in FALLBACK.glob("*/crates") if crate["name"] in f.read_text(encoding="utf-8").split())
        found = [p for folder in listed for p in sorted(folder.glob("LICENSE*"))]
    return [p.read_text(encoding="utf-8", errors="replace").strip() for p in found]


def library() -> str:
    root = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()
    page = Path(root, "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    text = html.unescape(re.sub(r"<[^>]+>", "", page.split("<body>", 1)[-1]))
    return re.sub(r"\n\s*\n+", "\n\n", text).strip()


def main() -> int:
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET]
    metadata = json.loads(subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    wanted = shipped()
    crates = [p for p in metadata["packages"] if f"{p['name']} v{p['version']}" in wanted]
    crates.sort(key=lambda p: (p["name"], p["version"]))
    missing = [f"{p['name']} {p['version']} ({p['license']})" for p in crates if not texts(p)]
    if missing or len(crates) != len(wanted):
        print("no license text:", *missing, sep="\n  ", file=sys.stderr)
        return 1
    parts = ["Third-party software in bonk-discord\n", *(f"{p['name']} {p['version']}: {p['license']}" for p in crates)]
    parts += [f"\n{'=' * 72}\nbonk\n\n{f.read_text(encoding='utf-8').strip()}" for f in sorted(TOOLS.glob("bonk-*.txt"))]
    parts += [f"\n{'=' * 72}\n{p['name']} {p['version']}: {p['license']}\n\n" + "\n\n".join(texts(p)) for p in crates]
    parts.append(f"\n{'=' * 72}\nRust standard library\n\n{library()}")
    Path(sys.argv[1]).write_text("\n".join(parts) + "\n", encoding="utf-8")
    print(f"{len(crates)} crates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
