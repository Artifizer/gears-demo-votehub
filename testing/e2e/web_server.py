#!/usr/bin/env python3
"""Runs votehub-server for the browser tests (apps/web-mock, `npm run e2e`).

It is config/dev.yaml with its own port and a new, empty data directory that is deleted
at the end. The in-memory databases of config/e2e.yaml do not suit a browser: they live
in one connection, which is closed, and the data lost, when a page abandons a request.
"""

import contextlib
import os
import pathlib
import signal
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
ADDRESS = "127.0.0.1:8188"
# While it exists in the data directory, the Results Engine is stopped.
STOP_FILE = "results-engine.stop"


def replaced(text: str, old: str, new: str) -> str:
    if text.count(old) != 1:
        sys.exit(f"config/dev.yaml: expected {old!r} once")
    return text.replace(old, new)


def configure(home: str, address: str, log_level: str) -> pathlib.Path:
    config = (ROOT / "config/dev.yaml").read_text()
    config = replaced(config, '"~/.votehub/dev"', f'"{home}"')
    config = replaced(config, '"127.0.0.1:8077"', f'"{address}"')
    config = replaced(config, "uds:///tmp/votehub-dev-grpc", f"uds://{home}/grpc")
    config = replaced(config, "${HOME}/.votehub/dev/", f"{home}/")
    config = replaced(config, "console_level: info", f"console_level: {log_level}")
    config = replaced(config, "file_level: info", f"file_level: {log_level}")
    # The webhook receiver of apps/web-mock/e2e/local/webhooks.spec.ts.
    config = replaced(config, "http://localhost:8074", "http://127.0.0.1:8189")
    # The stand-in for GitHub of apps/web-mock/e2e/local/github-import.spec.ts.
    demo_data = '      demo_data: "config/demo-data.json"\n'
    config = replaced(config, demo_data, f'{demo_data}      github_api_url: "http://127.0.0.1:8194/graphql"\n')
    path = pathlib.Path(home) / "config.yaml"
    path.write_text(config)
    return path


def start(home: pathlib.Path) -> subprocess.Popen:
    """A server on the configuration, and the data, of `home`."""
    with open(home / "server.log", "ab") as log:
        return subprocess.Popen(
            [ROOT / "target/debug/votehub-server", "--config", home / "config.yaml"], cwd=ROOT, stdout=log, stderr=log,
            env=os.environ | {"APP__GEARS__RESULTS__CONFIG__STOP_FILE": str(home / STOP_FILE)},
        )


@contextlib.contextmanager
def directory(address: str = ADDRESS, log_level: str = "info"):
    """A new directory with a configuration on file databases in it."""
    with tempfile.TemporaryDirectory(prefix="votehub-web-e2e-") as home:
        configure(home, address, log_level)
        yield pathlib.Path(home)


@contextlib.contextmanager
def server(address: str = ADDRESS, log_level: str = "info"):
    """A votehub-server on file databases in a new directory; yields the process and the directory."""
    with directory(address, log_level) as home:
        process = start(home)
        try:
            yield process, home
        finally:
            process.terminate()
            try:
                process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                # An open event stream holds the shutdown up; do not hide why it was left open.
                process.kill()
                process.wait()


def main() -> int:
    with server() as (process, home):
        for number in (signal.SIGTERM, signal.SIGINT):
            signal.signal(number, lambda *_: process.terminate())
        code = process.wait()
        if code not in (0, -signal.SIGTERM):
            print((home / "server.log").read_text(errors="replace")[-4000:], file=sys.stderr)
        return code


if __name__ == "__main__":
    sys.exit(main())
