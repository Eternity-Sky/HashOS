#!/usr/bin/env python3
"""Check third-party Rust crate licenses against the HashOS allowlist.

Runs `cargo metadata` in the rust workspace and verifies every dependency's
declared license expression contains only approved licenses (GPL-3.0-or-later
compatible). Prints a markdown table and fails on missing/unapproved licenses.

Usage: python3 scripts/check-licenses.py [--output LICENSE_REPORT.md]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ALLOWED = {
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "Apache-2.0 WITH LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "MPL-2.0",
    "LGPL-2.1-or-later",
    "LGPL-3.0-or-later",
    "CC0-1.0",
    "Unlicense",
    "BSL-1.0",
    "0BSD",
    "CDLA-Permissive-2.0",
}


def tokens(expr: str) -> list[str]:
    """Split an SPDX-like expression on OR/AND/WITH and parentheses."""
    out: list[str] = []
    for raw in expr.replace("(", " ").replace(")", " ").split():
        if raw in {"OR", "AND", "WITH", "/"}:
            continue
        out.append(raw)
    return out


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", help="write markdown report to this path")
    parser.add_argument("--manifest-path", default="rust/Cargo.toml")
    args = parser.parse_args()

    root = Path(__file__).resolve().parent.parent
    manifest = (root / args.manifest_path).resolve()
    meta_raw = subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--manifest-path", str(manifest)],
        cwd=root,
    )
    meta = json.loads(meta_raw)
    workspace_ids = set(meta["workspace_members"])

    problems: list[str] = []
    rows: list[tuple[str, str, str]] = []
    for pkg in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        if pkg["id"] in workspace_ids:
            continue
        lic = pkg.get("license") or ""
        name = f"{pkg['name']} {pkg['version']}"
        if not lic:
            problems.append(f"{name}: missing license field")
            rows.append((name, "(missing)", "FAIL"))
            continue
        bad = False
        # A WITH exception inherits the base token; check every token.
        for tok in tokens(lic):
            if tok not in ALLOWED and tok not in {"LLVM-exception"}:
                bad = True
                problems.append(f"{name}: license token '{tok}' not in allowlist ({lic})")
        status = "FAIL" if bad else "OK"
        rows.append((name, lic, status))

    lines = [
        "# HashOS Rust dependency license report",
        "",
        "| Crate | License | Status |",
        "|---|---|---|",
    ]
    lines += [f"| {n} | {l} | {s} |" for n, l, s in rows]
    lines += ["", f"Total third-party crates: {len(rows)}", ""]
    report = "\n".join(lines)
    print(report)
    if args.output:
        Path(args.output).write_text(report, encoding="utf-8")

    if problems:
        print("\nLicense check FAILED:", file=sys.stderr)
        for p in problems:
            print(" -", p, file=sys.stderr)
        return 1
    print("\nLicense check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
