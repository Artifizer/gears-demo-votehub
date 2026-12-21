#!/usr/bin/env python3
"""Runs votehub-server for the browser tests (apps/web-mock, `npm run e2e`).

It is config/dev.yaml with its own port and a new, empty data directory that is deleted
at the end. The in-memory databases of config/e2e.yaml do not suit a browser: they live
in one connection, which is closed, and the data lost, when a page abandons a request.
"""

import pathlib
import signal
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
ADDRESS = "127.0.0.1:8188"


def replaced(text: str, old: str, new: str) -> str:
    if text.count(old) != 1:
        sys.exit(f"config/dev.yaml: expected {old!r} once")
    return text.replace(old, new)


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="votehub-web-e2e-") as home:
        config = (ROOT / "config/dev.yaml").read_text()
        config = replaced(config, '"~/.votehub/dev"', f'"{home}"')
        config = replaced(config, '"127.0.0.1:8077"', f'"{ADDRESS}"')
        config = replaced(config, "uds:///tmp/votehub-dev-grpc", f"uds://{home}/grpc")
        config = replaced(config, "${HOME}/.votehub/dev/", f"{home}/")
        path = pathlib.Path(home) / "config.yaml"
        path.write_text(config)
        with open(pathlib.Path(home) / "server.log", "wb") as log:
            server = subprocess.Popen(
                [ROOT / "target/debug/votehub-server", "--config", path], cwd=ROOT, stdout=log, stderr=log
            )
            for number in (signal.SIGTERM, signal.SIGINT):
                signal.signal(number, lambda *_: server.terminate())
            code = server.wait()
        if code not in (0, -signal.SIGTERM):
            print((pathlib.Path(home) / "server.log").read_text(errors="replace")[-4000:], file=sys.stderr)
        return code


if __name__ == "__main__":
    sys.exit(main())
