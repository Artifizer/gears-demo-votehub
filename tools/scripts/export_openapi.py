#!/usr/bin/env python3
"""Export the merged OpenAPI document of votehub-server to docs/api/openapi.json.

Starts the server with config/e2e.yaml, waits for /cf/readyz, saves /cf/openapi.json
with sorted keys (stable diffs) and stops the server. The mock UI's typed client and
MSW handlers are generated from this file (PLAN phase 5 and 6.1). With --check, fails
when the committed file differs from what the server serves.

Usage: export_openapi.py [--binary target/debug/votehub-server] [--config config/e2e.yaml]
                         [--out docs/api/openapi.json] [--check]
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "testing" / "e2e"))
from smoke import DEFAULT_URL, get, wait_ready  # noqa: E402


def fetch(binary: str, config: str, timeout: float) -> str:
    log = tempfile.NamedTemporaryFile(prefix="votehub-openapi-", suffix=".log", delete=False)
    proc = subprocess.Popen([binary, "--config", config], stdout=log, stderr=subprocess.STDOUT)
    try:
        wait_ready(DEFAULT_URL, timeout, proc)
        status, _, body = get(f"{DEFAULT_URL}/cf/openapi.json")
        if status != 200:
            raise RuntimeError(f"/cf/openapi.json: HTTP {status} (server log: {log.name})")
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=15)
        except subprocess.TimeoutExpired:
            proc.kill()
    return json.dumps(json.loads(body), indent=2, sort_keys=True, ensure_ascii=False) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", default="target/debug/votehub-server")
    parser.add_argument("--config", default="config/e2e.yaml")
    parser.add_argument("--out", default="docs/api/openapi.json")
    parser.add_argument("--timeout", type=float, default=60)
    parser.add_argument("--check", action="store_true", help="compare instead of writing")
    args = parser.parse_args()

    try:
        document = fetch(args.binary, args.config, args.timeout)
    except RuntimeError as err:
        print(f"FAIL {err}", file=sys.stderr)
        return 1
    out = Path(args.out)
    if args.check:
        if not out.exists() or out.read_text() != document:
            print(f"FAIL {out} is out of date: run `make openapi`", file=sys.stderr)
            return 1
        print(f"{out} is up to date")
        return 0
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(document)
    print(f"wrote {out} ({len(json.loads(document)['paths'])} paths)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
