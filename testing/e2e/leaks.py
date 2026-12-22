#!/usr/bin/env python3
"""Looks for the choices of a secret election in everything the API answers (VH-NFR-SEC-003).

Every GET operation of VoteHub's gears is called as every kind of user, Product Admin's
resources included, while people vote, after the close and after the release. The voters
all choose the first option of two. An answer may name the options, because the definition
of the election does, but then both the same number of times: one that names the chosen
option more often than the other tells the choice. Only the results tell them apart, in
sums, once the election is closed. No answer has a voter together with an option.

events.py searches the databases, the events and the logs, live.py the browser's stream.
The operations come from the server's own OpenAPI document, so new ones are included.
"""
from __future__ import annotations

import json
import re
import sys
import urllib.parse
from collections.abc import Iterator

from ballots import close, opened
from elections import ELECTIONS
from identity import NORTH, Api
from notifications import CLOSED, HOOKS, OPENED
from product_admin import ADMIN
from results import VOTERS, cast, eventually, export, stage
from smoke import VOTEHUB_APIS, wait_demo_data, wait_ready
from web_server import server

ADDRESS = "127.0.0.1:8195"
USERS = ("nb.admin", "nb.manager", *VOTERS[:2], "nb.eng.admin", "sg.admin", "platform.admin")
# The stored ballots are for the Results Engine's identity only.
INTERNAL = {f"/ballot-box/v1/elections/{{election_id}}/{name}" for name in ("counts", "sealed-ballots")}
RESULTS = {"/results/v1/elections/{election_id}/results", "/results/v1/elections/{election_id}/live-state"}


class Reader(Api):
    """Keeps the text of the last answer; a refusal is no failure here."""

    def read(self, user: str, path: str) -> tuple[bool, str]:
        self.failures.clear()
        answer = self.call(user, "GET", path)
        return not self.failures, json.dumps(answer)


def operations(api: Api) -> list[str]:
    paths = api.call(None, "GET", "/openapi.json").get("paths", {})
    return sorted(p.removeprefix("/cf") for p, of in paths.items()
                  if "get" in of and p.removeprefix("/cf").split("/")[1] in VOTEHUB_APIS)


def addresses(api: Api, operation: str, election_id: str, hook: str, voter: str) -> Iterator[str]:
    """The operation about this election, or its whole list."""
    if "{type_id}" in operation:
        for resource in api.call("platform.admin", "GET", f"{ADMIN}/resources").get("types", []):
            path = operation.replace("{type_id}", urllib.parse.quote(resource["type_id"]))
            if "{id}" not in path:
                yield f"{path}?limit=100"
                continue
            listed = api.call("platform.admin", "GET", f"{path.removesuffix('/{id}')}?limit=100").get("items", [])
            for item in listed[:20]:
                yield path.replace("{id}", urllib.parse.quote(str(item["id"])))
        return
    path = operation.replace("{election_id}", election_id).replace("{tenant_id}", NORTH).replace("{user_id}", voter)
    path = path.replace("{id}", hook if "/webhooks/" in path else election_id)
    if operation.endswith("/eligibility"):
        path += "?members=true"
    elif operation == "/access/v1/role-holders":
        path += f"?tenant_id={NORTH}&role=voter"
    yield path


def search(api: Api, when: str, form: dict, election_id: str, hook: str, voters: list[str]) -> set[str]:
    """Reads everything; returns the operations that answered somebody."""
    reader, answered = Reader(api.base), set()
    pairs = [[option["id"] for option in question["options"]][:2] for question in form["questions"]
             if len(question["options"]) > 1]
    options = [option["id"] for question in form["questions"] for option in question["options"]]
    for operation in operations(api):
        for path in addresses(api, operation, election_id, hook, voters[0]):
            for user in USERS:
                allowed, text = reader.read(user, path)
                if not allowed:
                    continue
                answered.add(operation)
                what = f"{when}, {user} reads {path}"
                if when == "while voting" or operation not in RESULTS:
                    told = [chosen for chosen, other in pairs if text.count(chosen) != text.count(other)]
                    api.expect(f"{what}: options told apart", told, [])
                if any(option in text for option in options):
                    api.expect(f"{what}: a voter with an option", [v for v in voters if v in text], [])
                if user != VOTERS[0]:
                    api.expect(f"{what}: receipts of others", re.findall(r'"receipt": "(VH-[^"]+)"', text)
                               if operation not in {"/ballot-box/v1/me/participations",
                                                    "/ballot-box/v1/elections/{election_id}/ballot-form"} else [], [])
    return answered


def main() -> int:
    with server(ADDRESS) as (process, _):
        base = f"http://{ADDRESS}"
        wait_ready(base, 60, process)
        wait_demo_data(base, 60)
        api = Api(base)
        voters = [api.call(user, "GET", "/access/v1/me").get("user_id", "?") for user in VOTERS]
        hook = api.call("nb.admin", "POST", HOOKS, {
            "name": "Leaks", "url": "http://127.0.0.1:8189/", "event_types": [OPENED, CLOSED],
            "secret": "the-secret-of-the-leak-test",
        }).get("id", "?")
        election_id = opened(api, "Nobody may tell", secrecy="secret")
        form = cast(api, election_id, dict.fromkeys(VOTERS, 0))

        answered = search(api, "while voting", form, election_id, hook, voters)
        close(api, election_id)
        eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
        answered |= search(api, "after the close", form, election_id, hook, voters)
        api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
        answered |= search(api, "after the release", form, election_id, hook, voters)
        # The only operation that reads results without being a GET.
        file = export(api, election_id).get("content", "")
        api.expect("rows of the export", file.count("\r\n") > 1, True)
        api.expect("voters in the export", [v for v in (*voters, *VOTERS) if v in file], [])
        # Without this a test that is refused everywhere would find nothing either.
        api.expect("operations nobody could read", set(operations(api)) - answered, INTERNAL)
    for failure in api.failures:
        print(f"FAIL {failure}")
    if not api.failures:
        print(f"OK: {len(answered)} operations as {len(USERS)} users tell no choice of a secret election")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
