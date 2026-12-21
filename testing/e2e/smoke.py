#!/usr/bin/env python3
"""Phase-0 end-to-end smoke test of votehub-server.

Starts the server binary with config/e2e.yaml (or checks an already running server
with --url), then checks that

* `/cf/readyz` answers 200 (all gears started);
* `/cf/openapi.json` is an OpenAPI 3 document titled "VoteHub API";
* `/cf/docs` serves the OpenAPI UI (HTML);
* every platform gear with a REST API wired in phase 4 publishes its paths;
* every VoteHub gear (phase 5) publishes its paths, a stub answers `501` with a
  problem document, and Onboarding serves its sign-up configuration anonymously.

Playwright suites replace this from phase 6 (PLAN.md); this script stays as the
fastest "does the server boot" check.

Usage: smoke.py [--binary target/debug/votehub-server] [--config config/e2e.yaml]
                [--url http://127.0.0.1:8187] [--timeout 60]
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

DEFAULT_URL = "http://127.0.0.1:8187"  # api-gateway.bind_addr in config/e2e.yaml

# First path segment of the REST API of every platform gear that serves one
# (PLAN phase 4, docs/arch/gears.md §1). A gear that fails to start keeps the server
# from becoming ready; this catches one that starts without its routes.
PLATFORM_APIS = (
    "account-management",
    "authz-resolver",
    "credstore",
    "event-broker",
    "license-enforcement",
    "license-resolver",
    "quota-enforcement",
    "quota-resolver",
    "resource-group",
    "types-registry",
)

# First path segment of every VoteHub gear's REST API (phase 5, docs/arch/gears.md §2).
VOTEHUB_APIS = (
    "ballot-box",
    "elections",
    "licensing",
    "notifications",
    "onboarding",
    "product-admin",
    "results",
)


def get(url: str) -> tuple[int, str, str]:
    try:
        with urllib.request.urlopen(url, timeout=5) as resp:  # noqa: S310 (local URL)
            return resp.status, resp.headers.get("content-type", ""), resp.read().decode()
    except urllib.error.HTTPError as err:
        return err.code, err.headers.get("content-type", ""), ""


def wait_ready(base: str, timeout: float, proc: subprocess.Popen | None) -> None:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if proc is not None and proc.poll() is not None:
            raise RuntimeError(f"server exited with code {proc.returncode} before it was ready")
        try:
            if get(f"{base}/cf/readyz")[0] == 200:
                return
        except (urllib.error.URLError, ConnectionError, TimeoutError):
            pass
        time.sleep(0.5)
    raise RuntimeError(f"{base}/cf/readyz not 200 within {timeout:.0f}s")


def checks(base: str) -> list[str]:
    failures = []
    status, ctype, body = get(f"{base}/cf/openapi.json")
    if status != 200:
        failures.append(f"/cf/openapi.json: HTTP {status}")
    else:
        doc = json.loads(body)
        if not str(doc.get("openapi", "")).startswith("3."):
            failures.append(f"/cf/openapi.json: not OpenAPI 3 (openapi={doc.get('openapi')!r})")
        if doc.get("info", {}).get("title") != "VoteHub API":
            failures.append(f"/cf/openapi.json: title is {doc.get('info', {}).get('title')!r}")
        served = {path.split("/")[1] for path in doc.get("paths", {}) if path.count("/") > 1}
        for api in PLATFORM_APIS + VOTEHUB_APIS:
            if api not in served:
                failures.append(f"/cf/openapi.json: no paths under /{api}")
    status, ctype, body = get(f"{base}/cf/elections/v1/elections")
    if status != 501 or "problem+json" not in ctype:
        failures.append(f"/cf/elections/v1/elections: HTTP {status}, {ctype!r} (want a 501 problem)")
    status, _, body = get(f"{base}/cf/onboarding/v1/config")
    if status != 200 or "self_registration" not in body:
        failures.append(f"/cf/onboarding/v1/config: HTTP {status}")
    status, ctype, body = get(f"{base}/cf/docs")
    if status != 200 or "text/html" not in ctype:
        failures.append(f"/cf/docs: HTTP {status}, content-type {ctype!r}")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", default="target/debug/votehub-server")
    parser.add_argument("--config", default="config/e2e.yaml")
    parser.add_argument("--url", help="check a running server instead of starting one")
    parser.add_argument("--timeout", type=float, default=60)
    args = parser.parse_args()

    base = (args.url or DEFAULT_URL).rstrip("/")
    proc = None
    log = tempfile.NamedTemporaryFile(prefix="votehub-e2e-", suffix=".log", delete=False)
    if not args.url:
        proc = subprocess.Popen(
            [args.binary, "--config", args.config], stdout=log, stderr=subprocess.STDOUT
        )
    try:
        wait_ready(base, args.timeout, proc)
        failures = checks(base)
    except RuntimeError as err:
        failures = [str(err)]
    finally:
        if proc is not None:
            proc.terminate()
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()

    for failure in failures:
        print(f"FAIL {failure}", file=sys.stderr)
    if failures and proc is not None:
        print(f"server log: {log.name}", file=sys.stderr)
    if not failures:
        print(f"smoke e2e passed against {base}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
