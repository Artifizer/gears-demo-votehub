#!/usr/bin/env python3
"""End-to-end test of votehub-server.

Starts the server binary with config/e2e.yaml (or checks an already running server
with --url), then checks that

* `/cf/readyz` answers 200 (all gears started);
* `/cf/openapi.json` is an OpenAPI 3 document titled "VoteHub API";
* `/cf/docs` serves the OpenAPI UI (HTML);
* every platform gear with a REST API wired in phase 4 publishes its paths;
* every VoteHub gear publishes its paths, and Onboarding serves its sign-up
  configuration anonymously;
* sign-in, tenants, users, groups, roles, licences and sign-up work (identity.py);
* elections run from draft to closed, by hand and by the clock (elections.py);
* voters cast one ballot each (ballots.py);
* ballots are counted, compared, and shown to whom they may be (results.py);
* managers are limited to collections, and questions may be optional
  (election_collections.py);
* webhooks and mails are sent (notifications.py);
* product administrators search, edit with an audit, and see the platform's figures
  (product_admin.py).

The browser suite (apps/web-mock/e2e) covers the same through the web UI.

Usage: smoke.py [--binary target/debug/votehub-server] [--config config/e2e.yaml]
                [--url http://127.0.0.1:8187] [--timeout 60] [--only results]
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

import ballots
import election_collections
import elections
import identity
import notifications
import product_admin
import results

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
    "access",
    "ballot-box",
    "elections",
    "licensing",
    "notifications",
    "onboarding",
    "product-admin",
    "results",
)


def get(url: str, token: str = "") -> tuple[int, str, str]:
    request = urllib.request.Request(url, headers={"authorization": f"Bearer {token}"} if token else {})
    try:
        with urllib.request.urlopen(request, timeout=5) as resp:  # noqa: S310 (local URL)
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


def wait_demo_data(base: str, timeout: float) -> None:
    """The server answers before Onboarding has loaded the last demo organization."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if '"tenant_admin"' in get(f"{base}/cf/access/v1/me", "dev-sg.admin")[2]:
            return
        time.sleep(0.2)
    raise RuntimeError(f"demo data not loaded within {timeout:.0f}s")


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
    # Ready means that ballots and elections can be written.
    checked = {c["gear"] for c in json.loads(get(f"{base}/cf/health")[2]).get("components", [])}
    for gear in ("ballot-box", "elections"):
        if gear not in checked:
            failures.append(f"/cf/health: no check of {gear}")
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
    parser.add_argument("--public-only", action="store_true",
                        help="only what needs no sign-in: the launcher takes Keycloak's tokens alone")
    parser.add_argument("--only", metavar="PART", help="one part, for example product_admin; it may miss what earlier parts leave")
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
        if not args.public_only:
            wait_demo_data(base, args.timeout)
            for part in (identity, elections, ballots, results, election_collections, notifications, product_admin):
                if args.only not in (None, part.__name__):
                    continue
                failures += part.checks(base)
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
