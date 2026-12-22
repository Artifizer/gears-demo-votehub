"""Notification Manager checks of the server started with config/e2e.yaml (PLAN phase 7).

A webhook endpoint and a mail relay run here, where the configuration expects them. The
endpoint checks each signature the way a receiver does, also after the secret was
changed; failures are repeated under the same event id; a tenant's requests are limited;
voters get their mails, and nobody sees another organization's webhooks or a secret.
"""
from __future__ import annotations

import base64
import contextlib
import email
import email.policy
import hashlib
import hmac
import json
import socketserver
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from ballots import close, opened
from elections import ELECTIONS
from identity import ENGINEERING, NORTH, SOUTH, Api
from results import cast, eventually, stage

HOOKS = "/notifications/v1/webhooks"
DELIVERIES = "/notifications/v1/deliveries"
MESSAGES = "/notifications/v1/messages"
TYPE = "gts.cf.core.events.event.v1~vh.votehub.elections."
OPENED, CLOSED, RELEASED = (f"{TYPE}{name}.v1~" for name in ("opened", "closed", "released"))
SECRETS = ("the-first-secret-of-e2e", "the-second-secret-of-e2e")
PER_MINUTE = 12
# A demo user who is made an auditor here.
AUDITOR = "nb.voter3"


class Endpoint(ThreadingHTTPServer):
    """Remembers each request with the secret that signed it; `/fail` answers 500."""

    def __init__(self):
        self.received: list[dict] = []
        super().__init__(("127.0.0.1", 8192), Receiver)

    def of(self, path: str, election_id: str | None = None) -> list[dict]:
        return [r for r in self.received if r["path"] == path
                and (election_id is None or r["body"]["data"].get("election_id") == election_id)]


class Receiver(BaseHTTPRequestHandler):
    def do_POST(self):  # noqa: N802 (http.server naming)
        body = self.rfile.read(int(self.headers["content-length"]))
        event, sent = self.headers["webhook-id"], self.headers["webhook-timestamp"]
        signed = f"{event}.{sent}.".encode() + body
        signature = self.headers["webhook-signature"].removeprefix("v1,")
        by = [s for s in SECRETS
              if hmac.compare_digest(base64.b64encode(hmac.digest(s.encode(), signed, hashlib.sha256)).decode(), signature)]
        self.server.received.append({
            "path": self.path, "id": event, "secret": by[0] if by else None,
            "age": abs(time.time() - int(sent)), "body": json.loads(body),
        })
        self.send_response(500 if self.path == "/fail" else 204)
        self.send_header("content-length", "0")
        self.end_headers()

    def log_message(self, *args):
        pass


class Relay(socketserver.ThreadingTCPServer):
    """Takes every mail."""

    allow_reuse_address = daemon_threads = True

    def __init__(self):
        self.mails: list[tuple[str, str, str]] = []
        super().__init__(("127.0.0.1", 8193), Session)

    def to(self, address: str, title: str) -> list[tuple[str, str]]:
        return [(subject, text) for to, subject, text in self.mails if to == address and title in subject]


class Session(socketserver.StreamRequestHandler):
    def handle(self):
        self.wfile.write(b"220 e2e\r\n")
        to = ""
        for line in self.rfile:
            command = line.decode().strip()
            if command.startswith("RCPT TO:"):
                to = command[9:-1]
            if command == "DATA":
                self.wfile.write(b"354 go on\r\n")
                lines = []
                while (part := self.rfile.readline()) != b".\r\n":
                    lines.append(part)
                mail = email.message_from_bytes(b"".join(lines), policy=email.policy.default)
                self.server.mails.append((to, mail["subject"], mail.get_content()))
            self.wfile.write(b"250 ok\r\n")


@contextlib.contextmanager
def running(server):
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield server
    finally:
        server.shutdown()
        server.server_close()


def webhook(api: Api, path: str, *types: str, user: str = "nb.admin", want: int = 200, **changes) -> dict:
    return api.call(user, "POST", HOOKS, {
        "name": f"e2e {path}", "url": f"http://127.0.0.1:8192{path}", "event_types": list(types), "secret": SECRETS[0],
    } | changes, want=want)


def deliveries(api: Api, hook: dict, user: str = "nb.admin") -> list[dict]:
    path = f"{DELIVERIES}?$filter=webhook_id%20eq%20{hook.get('id')}&$orderby=created_at%20asc"
    return api.call(user, "GET", path).get("items", [])


def appoint_auditor(api: Api) -> None:
    users = api.call("nb.admin", "GET", f"/account-management/v1/tenants/{ENGINEERING}/users").get("items", [])
    ids = [user["id"] for user in users if user["username"] == AUDITOR]
    api.expect("the user to appoint", len(ids), 1)
    api.call("nb.admin", "POST", "/access/v1/role-assignments", {
        "tenant_id": NORTH, "role": "auditor", "principal_kind": "user", "principal_id": ids[0] if ids else "",
    })


def rules(api: Api) -> None:
    for changes in (
        {"url": "http://example.com/"}, {"url": "https://127.0.0.1/"}, {"url": "https://169.254.169.254/latest"},
        {"url": "http://127.0.0.1:8193/"}, {"secret": "short"}, {"event_types": []}, {"event_types": [f"{TYPE}invited.v1~"]},
    ):
        webhook(api, "/", OPENED, want=400, **changes)
    for user in ("nb.voter1", "nb.manager", AUDITOR, "platform.admin"):
        webhook(api, "/", OPENED, user=user, want=403)
    webhook(api, "/", OPENED, user="sg.admin", want=403, owner_tenant_id=NORTH)


def webhooks(api: Api, endpoint: Endpoint) -> None:
    hook = webhook(api, "/votes", OPENED, CLOSED, RELEASED)
    path = f"{HOOKS}/{hook.get('id')}"
    api.expect("the owner", hook.get("owner_tenant_id"), NORTH)
    api.expect("no secret comes back", "secret-of-e2e" in json.dumps(api.call("nb.admin", "GET", path)), False)
    api.call("sg.admin", "GET", path, want=404)
    api.call("sg.admin", "DELETE", path, want=404)
    # Below the election's organization, but not above the election.
    beside = webhook(api, "/beside", OPENED, owner_tenant_id=ENGINEERING)
    south = webhook(api, "/south", OPENED, user="sg.admin")
    api.expect("of the other organization", south.get("owner_tenant_id"), SOUTH)

    election_id = opened(api, "Told to a webhook")
    heard = lambda: [r["body"]["type"] for r in endpoint.of("/votes", election_id)]  # noqa: E731
    eventually(api, "the opening", heard, [OPENED])
    cast(api, election_id, {"nb.voter1": 0, "nb.voter2": 0, "nb.voter3": 1})
    api.call("nb.admin", "PATCH", path, {"secret": SECRETS[1]})
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
    eventually(api, "the release", heard, [OPENED, CLOSED, RELEASED])
    received = endpoint.of("/votes", election_id)
    api.expect("the secret of each", [r["secret"] for r in received], [SECRETS[0], SECRETS[1], SECRETS[1]])
    api.expect("signed just now", all(r["age"] < 30 for r in received), True)
    data = received[-1]["body"]["data"]
    questions = data.get("results", {}).get("questions", [])
    api.expect("the results", (data.get("title"), data.get("kind"), data.get("accepted_total"),
                               [(o["label"], o["count"]) for o in questions[0]["options"]] if questions else None),
               ("Told to a webhook", "election", 3, [("Ada", 2), ("Grace", 1)]))
    api.expect("nobody is named", "nb.voter" in json.dumps(received) or "voter_id" in json.dumps(received), False)
    api.expect("webhooks elsewhere", endpoint.of("/beside") + endpoint.of("/south"), [])

    eventually(api, "the history of an auditor", lambda: [
        (d["event_type"], d["status"], d["attempts"], d["response_status"]) for d in deliveries(api, hook, AUDITOR)
    ], [(t, "delivered", 1, 204) for t in (OPENED, CLOSED, RELEASED)])
    api.expect("the history elsewhere", deliveries(api, hook, "sg.admin"), [])
    for made in (hook, beside):
        api.call("nb.admin", "DELETE", f"{HOOKS}/{made.get('id')}")
    api.call("sg.admin", "DELETE", f"{HOOKS}/{south.get('id')}")
    api.call("nb.admin", "GET", path, want=404)
    api.expect("the history stays", len(deliveries(api, hook)), 3)


def failures(api: Api, endpoint: Endpoint) -> None:
    hook = webhook(api, "/fail", OPENED, user="sg.admin")
    path = f"{HOOKS}/{hook.get('id')}"
    tried = api.call("sg.admin", "POST", f"{path}:test")
    api.expect("a failed test", (tried.get("test"), tried.get("status"), tried.get("response_status"), tried.get("attempts")),
               (True, "failed", 500, 1))
    api.expect("a test says so", [r["body"]["test"] for r in endpoint.of("/fail")][-1:], [True])
    for _ in range(PER_MINUTE - 1):
        api.call("sg.admin", "POST", f"{path}:test")
    api.call("sg.admin", "POST", f"{path}:test", want=429)
    api.call("sg.admin", "DELETE", path)


def repeats(api: Api, endpoint: Endpoint) -> None:
    hook = webhook(api, "/fail", OPENED)
    election_id = opened(api, "Told in vain")
    eventually(api, "the attempts", lambda: [
        (d["status"], [a["response_status"] for a in d["history"]]) for d in deliveries(api, hook)
    ], [("failed", [500, 500, 500])])
    received = endpoint.of("/fail", election_id)
    api.expect("one id for three attempts", (len(received), len({r["id"] for r in received})), (3, 1))
    api.call("nb.admin", "DELETE", f"{HOOKS}/{hook.get('id')}")


def mails(api: Api, relay: Relay) -> None:
    title = "Told by mail"
    election_id = opened(api, title)
    vera = "vera.chen@northbridge.example"
    subjects = lambda: [subject for subject, _ in relay.to(vera, title)]  # noqa: E731
    eventually(api, "the invitation", subjects, [f"Open now: {title}"], timeout=40)
    of_election = f"{MESSAGES}?$filter=election_id%20eq%20{election_id}"
    planned = api.call("nb.admin", "GET", f"{of_election}%20and%20template%20eq%20'reminder'").get("items", [])
    api.expect("reminders wait", ({m["status"] for m in planned}, len(planned) >= 2), ({"pending"}, True))
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
    eventually(api, "the results mail", subjects, [f"Open now: {title}", f"Results: {title}"], timeout=40)
    text = "".join(text for _, text in relay.to(vera, title))
    api.expect("the links", [f"/vote/{election_id}" in text, f"/me/results#{election_id}" in text], [True, True])
    sent = api.call(AUDITOR, "GET", of_election).get("items", [])
    api.expect("no reminder is left", {m["template"] for m in sent}, {"invitation", "results_released"})
    api.expect("messages elsewhere", api.call("sg.admin", "GET", of_election).get("items"), [])
    api.call("nb.voter1", "GET", MESSAGES, want=403)


def checks(base: str) -> list[str]:
    api = Api(base)
    with running(Endpoint()) as endpoint, running(Relay()) as relay:
        appoint_auditor(api)
        rules(api)
        webhooks(api, endpoint)
        repeats(api, endpoint)
        failures(api, endpoint)
        mails(api, relay)
    return [f"notifications: {failure}" for failure in api.failures]
