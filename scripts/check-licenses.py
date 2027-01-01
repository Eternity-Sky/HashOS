#!/usr/bin/env python3
"""Check third-party crate licenses for HashOS Cargo workspaces.

Evaluates SPDX-like license expressions with OR / AND / WITH and legacy
'/' (treated as OR). A crate passes when its expression can be satisfied
using only allowed licenses.

Scopes:
- rust workspace (shipped HashOS code): strict allowlist.
- prototypes workspace (evaluation-only UI prototypes, not shipped in
  HashOS images): strict allowlist plus documented exceptions for
  Slint's GPL-3.0-only option and egui's bundled default font licenses.

Usage:
  python3 scripts/check-licenses.py [--output LICENSE_REPORT.md]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

# GPL-3.0-or-later compatible permissive / weak-copyleft licenses.
ALLOWED_BASE = {
    "MIT",
    "MIT-0",
    "Apache-2.0",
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

ALLOWED_EXCEPTIONS = {"LLVM-exception"}

# Extra licenses accepted only for the evaluation-only prototypes workspace.
# - GPL-3.0-only: Slint's GPL option (and other crates dual-licensed with GPLv3);
#   compatible with the project's GPL-3.0-or-later when the combined work is
#   distributed under GPL-3.0 terms; Slint crates are also offered under other
#   licensing options, prototypes are not shipped.
# - OFL-1.1 / LicenseRef-UFL-1.0: fonts bundled with epaint_default_fonts
#   (egui default fonts), prototype-only code path.
PROTOTYPE_EXTRA = {
    "GPL-3.0-only",
    "OFL-1.1",
    "LicenseRef-UFL-1.0",
}


def tokenize(expr: str) -> list[str]:
    out: list[str] = []
    for raw in expr.replace("(", " ( ").replace(")", " ) ").split():
        if raw == "/":
            out.append("OR")
        elif "/" in raw:
            # Legacy SPDX slash syntax, e.g. "MIT/Apache-2.0" means OR.
            out.append("(")
            parts = raw.split("/")
            for i, part in enumerate(parts):
                if i:
                    out.append("OR")
                out.append(part)
            out.append(")")
        else:
            out.append(raw)
    return out


class Parser:
    def __init__(self, tokens: list[str], is_allowed):
        self.toks = tokens
        self.i = 0
        self.is_allowed = is_allowed

    def peek(self) -> str | None:
        return self.toks[self.i] if self.i < len(self.toks) else None

    def next(self) -> str:
        tok = self.toks[self.i]
        self.i += 1
        return tok

    def parse(self) -> bool:
        if not self.toks:
            return False
        value = self.parse_or()
        if self.peek() is not None:
            raise ValueError(f"unexpected token {self.peek()!r}")
        return value

    def parse_or(self) -> bool:
        value = self.parse_and()
        while self.peek() == "OR":
            self.next()
            rhs = self.parse_and()
            value = value or rhs
        return value

    def parse_and(self) -> bool:
        value = self.parse_atom()
        while self.peek() == "AND":
            self.next()
            rhs = self.parse_atom()
            value = value and rhs
        return value

    def parse_atom(self) -> bool:
        tok = self.peek()
        if tok is None:
            raise ValueError("unexpected end of expression")
        if tok == "(":
            self.next()
            value = self.parse_or()
            if self.peek() != ")":
                raise ValueError("missing ')'")
            self.next()
            return value
        if tok in {"OR", "AND", "WITH", ")"}:
            raise ValueError(f"unexpected token {tok!r}")
        name = self.next()
        exception = None
        if self.peek() == "WITH":
            self.next()
            exception = self.next()
        return self.is_allowed(name, exception)


def license_allowed(expr: str, extra: set[str]) -> tuple[bool, str]:
    def allowed(name: str, exception: str | None) -> bool:
        if exception is not None:
            if exception not in ALLOWED_EXCEPTIONS:
                return False
            return name in ALLOWED_BASE or name in extra
        return name in ALLOWED_BASE or name in extra

    try:
        parser = Parser(tokenize(expr), allowed)
        ok = parser.parse()
    except (ValueError, IndexError) as exc:
        return False, f"cannot parse license expression: {exc}"
    return ok, ""


def check_manifest(manifest: Path, root: Path, extra: set[str]) -> tuple[list[tuple[str, str, str]], list[str]]:
    meta_raw = subprocess.check_output(
        [
            "cargo",
            "metadata",
            "--format-version",
            "1",
            "--locked",
            "--manifest-path",
            str(manifest),
        ],
        cwd=root,
    )
    meta = json.loads(meta_raw)
    workspace_ids = set(meta["workspace_members"])
    rows: list[tuple[str, str, str]] = []
    problems: list[str] = []
    for pkg in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
        # Skip workspace members and other local path crates.
        if pkg["id"] in workspace_ids or pkg.get("source") is None:
            continue
        name = f"{pkg['name']} {pkg['version']}"
        lic = (pkg.get("license") or "").strip()
        if not lic:
            problems.append(f"{name}: missing license field")
            rows.append((name, "(missing)", "FAIL"))
            continue
        ok, detail = license_allowed(lic, extra)
        if not ok:
            problems.append(f"{name}: {detail or 'no allowed license option'} ({lic})")
        rows.append((name, lic, "OK" if ok else "FAIL"))
    return rows, problems


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", help="write markdown report to this path")
    parser.add_argument(
        "--manifest-path",
        action="append",
        help="workspace manifest to check (repeatable); defaults to rust and prototypes",
    )
    args = parser.parse_args()

    root = Path(__file__).resolve().parent.parent
    if args.manifest_path:
        targets = [(Path(p), set()) for p in args.manifest_path]
    else:
        targets = [(Path("rust/Cargo.toml"), set())]
        proto = Path("prototypes/Cargo.toml")
        if proto.exists():
            targets.append((proto, PROTOTYPE_EXTRA))

    all_problems: list[str] = []
    lines = ["# HashOS Rust dependency license report", ""]
    total = 0
    for rel, extra in targets:
        manifest = (root / rel).resolve()
        scope = rel.parent.as_posix()
        rows, problems = check_manifest(manifest, root, extra)
        total += len(rows)
        lines += [f"## {scope} workspace", "", "| Crate | License | Status |", "|---|---|---|"]
        lines += [f"| {n} | {l} | {s} |" for n, l, s in rows]
        lines += ["", f"Third-party crates in `{scope}`: {len(rows)}", ""]
        all_problems += [f"[{scope}] {p}" for p in problems]

    lines += [f"Total third-party crate entries checked: {total}", ""]
    report = "\n".join(lines)
    print(report)
    if args.output:
        Path(args.output).write_text(report, encoding="utf-8")

    if all_problems:
        print("\nLicense check FAILED:", file=sys.stderr)
        for p in sorted(set(all_problems)):
            print(" -", p, file=sys.stderr)
        return 1
    print("\nLicense check passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
