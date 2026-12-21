#!/usr/bin/env python3
"""Check commit messages against the rules in AGENTS.md ("Commits").

Usage:
  check_commit_msg.py --file <path>        check one message (commit-msg hook)
  check_commit_msg.py --range <a>..<b>     check every commit in a git range (CI)
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys

AI_TOOLS = r"(claude|anthropic|codex|openai|chatgpt|gpt-?\d|copilot|cursor|devin|cognition|gemini|windsurf|codeium|aider)"
FORBIDDEN = [
    (re.compile(r"^co-authored-by:.*" + AI_TOOLS, re.I | re.M), "AI-tool Co-Authored-By trailer"),
    (re.compile(r"^[a-z-]+-by:.*" + AI_TOOLS, re.I | re.M), "AI-tool attribution trailer"),
    (re.compile(r"generated (with|by) .*" + AI_TOOLS, re.I), "'Generated with <AI tool>' line"),
    (re.compile(r"noreply@anthropic\.com|@openai\.com|@cursor\.(sh|com)|@cognition", re.I), "AI-tool e-mail address"),
    (re.compile(r"🤖"), "AI-tool marker"),
]
PLACEHOLDER = re.compile(r"^(wip|update|updates|fix|fixes|changes|misc|stuff|tmp|test)\.?$", re.I)


def strip_comments(msg: str) -> str:
    return "\n".join(l for l in msg.splitlines() if not l.startswith("#")).strip() + "\n"


def check(msg: str, author: str | None = None) -> list[str]:
    errors: list[str] = []
    msg = strip_comments(msg)
    lines = msg.splitlines()
    if not lines or not lines[0].strip():
        return ["empty commit message"]
    subject = lines[0]
    if len(subject) > 72:
        errors.append(f"subject longer than 72 characters ({len(subject)})")
    if subject.endswith("."):
        errors.append("subject ends with a period")
    if PLACEHOLDER.match(subject.split(":", 1)[-1].strip()):
        errors.append(f"placeholder subject: {subject!r}")
    if len(lines) > 1 and lines[1].strip():
        errors.append("second line must be blank (subject, blank line, body)")
    body = [l for l in lines[2:] if l.strip() and not re.match(r"^[A-Za-z-]+: ", l)]
    if not body:
        errors.append("missing body: explain what changed and why")
    signoffs = re.findall(r"^Signed-off-by: (.+ <[^>]+>)\s*$", msg, re.M)
    if not signoffs:
        errors.append("missing 'Signed-off-by:' trailer (use git commit -s)")
    elif author and author not in signoffs:
        errors.append(f"no Signed-off-by for the author {author}")
    for pattern, what in FORBIDDEN:
        if pattern.search(msg):
            errors.append(f"forbidden {what}")
    return errors


def main() -> int:
    ap = argparse.ArgumentParser()
    g = ap.add_mutually_exclusive_group(required=True)
    g.add_argument("--file")
    g.add_argument("--range")
    a = ap.parse_args()
    failed = False
    if a.file:
        with open(a.file, encoding="utf-8") as f:
            errs = check(f.read())
        for e in errs:
            print(f"commit-msg: {e}", file=sys.stderr)
        failed = bool(errs)
    else:
        shas = subprocess.run(["git", "rev-list", "--no-merges", a.range], check=True,
                              capture_output=True, text=True).stdout.split()
        for sha in shas:
            msg = subprocess.run(["git", "log", "-1", "--format=%B", sha], check=True,
                                 capture_output=True, text=True).stdout
            author = subprocess.run(["git", "log", "-1", "--format=%an <%ae>", sha], check=True,
                                    capture_output=True, text=True).stdout.strip()
            for e in check(msg, author):
                print(f"{sha[:10]}: {e}", file=sys.stderr)
                failed = True
        if not failed:
            print(f"{len(shas)} commit(s) follow the commit rules")
    if failed:
        print("See AGENTS.md, section 'Commits'.", file=sys.stderr)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
