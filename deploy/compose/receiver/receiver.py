#!/usr/bin/env python3
"""Webhook receiver of the desktop launcher (no dependencies, works offline).

* `POST` / `PUT` to any path: stores the request (method, path, headers, body) and
  answers `204`. Answers `500` instead when the path ends in `/fail`, to demonstrate
  delivery retries.
* `GET /`: an HTML page listing the received requests, newest first (refreshes itself).
* `GET /requests`: the same list as JSON. `DELETE /requests`: clears it.

Keeps the last MAX_REQUESTS requests in memory. Listens on 0.0.0.0:$PORT (default 8090).
"""
from __future__ import annotations

import collections
import datetime
import html
import json
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

MAX_REQUESTS = 200
MAX_BODY = 1 << 20
_lock = threading.Lock()
_requests: collections.deque[dict] = collections.deque(maxlen=MAX_REQUESTS)


class Handler(BaseHTTPRequestHandler):
    server_version = "votehub-receiver/1"

    def _send(self, status: int, body: bytes = b"", ctype: str = "text/plain") -> None:
        self.send_response(status)
        if body:
            self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _store(self) -> None:
        length = min(int(self.headers.get("Content-Length") or 0), MAX_BODY)
        raw = self.rfile.read(length).decode("utf-8", "replace")
        try:
            body = json.loads(raw) if raw else None
        except json.JSONDecodeError:
            body = raw
        entry = {
            "received_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "method": self.command,
            "path": self.path,
            "headers": {k: v for k, v in self.headers.items() if k.lower() != "authorization"},
            "authorized": "authorization" in {k.lower() for k in self.headers},
            "body": body,
        }
        with _lock:
            _requests.appendleft(entry)
        self._send(500 if self.path.rstrip("/").endswith("/fail") else 204)

    do_POST = _store
    do_PUT = _store

    def do_DELETE(self) -> None:  # noqa: N802 (http.server naming)
        if self.path == "/requests":
            with _lock:
                _requests.clear()
            self._send(204)
        else:
            self._send(404)

    def do_GET(self) -> None:  # noqa: N802
        with _lock:
            items = list(_requests)
        if self.path == "/requests":
            self._send(200, json.dumps(items, indent=2).encode(), "application/json")
        elif self.path in ("/", "/index.html"):
            self._send(200, page(items).encode(), "text/html; charset=utf-8")
        elif self.path == "/health":
            self._send(200, b"ok")
        else:
            self._send(404)

    def log_message(self, fmt: str, *args: object) -> None:
        print(f"{self.address_string()} {fmt % args}", flush=True)


def page(items: list[dict]) -> str:
    rows = "".join(
        "<article><header><b>{m}</b> <code>{p}</code> <small>{t}{a}</small></header>"
        "<pre>{b}</pre></article>".format(
            m=html.escape(i["method"]),
            p=html.escape(i["path"]),
            t=html.escape(i["received_at"]),
            a=" · signed" if i["authorized"] else "",
            b=html.escape(json.dumps(i["body"], indent=2, ensure_ascii=False)),
        )
        for i in items
    )
    return (
        "<!doctype html><meta charset=utf-8><meta http-equiv=refresh content=3>"
        "<title>VoteHub webhook receiver</title>"
        "<style>body{font:14px system-ui;margin:2rem;max-width:60rem}"
        "article{border:1px solid #ccc;border-radius:6px;margin:.75rem 0;padding:.5rem 1rem}"
        "pre{white-space:pre-wrap;margin:.5rem 0}</style>"
        f"<h1>Webhook receiver</h1><p>{len(items)} request(s); newest first. "
        "POST to any path; paths ending in <code>/fail</code> answer 500.</p>"
        f"{rows or '<p><i>Nothing received yet.</i></p>'}"
    )


if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8090"))
    print(f"webhook receiver on :{port}", flush=True)
    ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()  # noqa: S104
