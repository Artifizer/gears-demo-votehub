#!/usr/bin/env python3
"""Strict check of every GTS identifier in the repository.

Complements gears-rust's `gts-validator` (run by `make gts-docs`), which only picks up
strings with enough dot-separated parts and therefore misses short, invalid ids such as
`gts.vh.election.v1~`. This script treats every `gts.` token as an identifier and
validates it against the GTS format (see AGENTS.md, "GTS identifiers").

Fenced code blocks whose info string contains `gts-ignore` (```text gts-ignore) are
skipped, for grammar descriptions with placeholders.

Usage: check_gts_ids.py [--vendor cf,vh] PATH...
"""
from __future__ import annotations

import argparse
import os
import re
import sys

EXTENSIONS = {".md", ".json", ".yaml", ".yml", ".rs", ".ts", ".tsx", ".toml"}
SKIP_DIRS = {".git", "target", "node_modules", "dist", ".gears", ".des", ".gears-rust"}
# Example vendors are tolerated, as in gts-validator.
EXAMPLE_VENDORS = {"acme", "globex", "example", "demo", "test", "sample", "tutorial"}

CANDIDATE = re.compile(r"(?<![A-Za-z0-9_])gts\.[A-Za-z0-9_.~*\-{}<>]*")
TOKEN = re.compile(r"^[a-z_][a-z0-9_]*$")
MAJOR = re.compile(r"^v\d+$")
MINOR = re.compile(r"^\d+$")


def check_segment(seg: str, partial: bool = False) -> str | None:
    parts = seg.split(".")
    if partial:  # prefix of a wildcard pattern: every complete token must be valid
        for p in parts:
            if p and not (TOKEN.match(p) or MAJOR.match(p) or MINOR.match(p)):
                return f"invalid token {p!r}"
        return None
    if len(parts) not in (5, 6):
        return f"segment {seg!r} has {len(parts)} parts, expected vendor.package.namespace.type.vMAJOR[.MINOR]"
    for p in parts[:4]:
        if not TOKEN.match(p):
            return f"invalid token {p!r} in {seg!r} (lowercase letters, digits, underscores)"
    if not MAJOR.match(parts[4]):
        return f"invalid version {parts[4]!r} in {seg!r} (expected vN)"
    if len(parts) == 6 and not MINOR.match(parts[5]):
        return f"invalid minor version {parts[5]!r} in {seg!r}"
    return None


def check_id(raw: str, vendors: set[str]) -> str | None:
    ident = raw.rstrip(".,;:)")
    if ident.endswith(".schema.json"):
        ident = ident[: -len(".schema.json")]
    elif ident.endswith(".json"):
        # an instance file is named `<id>.json`
        ident = ident[: -len(".json")]
    if any(c in ident for c in "-{}<>"):
        return "contains '-', '{', '}', '<' or '>' (no placeholders or hyphens in GTS ids)"
    body = ident[len("gts."):]
    if not body:
        return "empty identifier"
    pattern = "*" in body
    if pattern:
        if body.count("*") != 1 or not body.endswith("*"):
            return "wildcard '*' allowed once, at the end"
        body = body[:-1]
    segments = body.split("~")
    is_type = body.endswith("~")
    if is_type:
        segments = segments[:-1]
    for i, seg in enumerate(segments):
        last = i == len(segments) - 1
        if pattern and last and not is_type:
            err = check_segment(seg, partial=True)
        else:
            if not seg:
                return "empty segment ('~~' or leading '~')"
            err = check_segment(seg)
        if err:
            return err
    vendor = segments[0].split(".")[0] if segments and segments[0] else ""
    if vendor and vendor not in vendors | EXAMPLE_VENDORS:
        return f"vendor {vendor!r} not allowed (allowed: {', '.join(sorted(vendors))})"
    if not pattern and not is_type and len(segments) < 2:
        return "not a type (no trailing '~') and not an instance (needs '<type>~<instance>')"
    return None


def scan(paths: list[str], exclude: list[str]):
    excluded = [os.path.normpath(e) for e in exclude]

    def skipped(path: str) -> bool:
        path = os.path.normpath(path)
        return any(path == e or path.startswith(e + os.sep) for e in excluded)

    for root in paths:
        if os.path.isfile(root):
            if not skipped(root):
                yield root
            continue
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [
                d for d in dirnames
                if d not in SKIP_DIRS and not skipped(os.path.join(dirpath, d))
            ]
            for name in filenames:
                path = os.path.join(dirpath, name)
                if os.path.splitext(name)[1] in EXTENSIONS and not skipped(path):
                    yield path


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--vendor", default="cf,vh")
    ap.add_argument("--exclude", action="append", default=[],
                    help="file or directory to skip, e.g. generated documents")
    ap.add_argument("paths", nargs="*", default=["."])
    a = ap.parse_args()
    vendors = set(a.vendor.split(","))
    errors = files = ids = 0
    for path in scan(a.paths, a.exclude):
        files += 1
        with open(path, encoding="utf-8", errors="replace") as f:
            ignoring = False
            for lineno, line in enumerate(f, 1):
                stripped = line.strip()
                if stripped.startswith("```"):
                    ignoring = (not ignoring) and "gts-ignore" in stripped
                    continue
                if ignoring:
                    continue
                for m in CANDIDATE.finditer(line):
                    ids += 1
                    err = check_id(m.group(0), vendors)
                    if err:
                        errors += 1
                        print(f"{path}:{lineno}:{m.start() + 1}: {m.group(0)}: {err}")
    print(f"check_gts_ids: {ids} identifier(s) in {files} file(s), {errors} error(s)",
          file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
