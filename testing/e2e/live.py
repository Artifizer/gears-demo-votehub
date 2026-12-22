#!/usr/bin/env python3
"""Checks what a browser hears live from the Event Broker (DESIGN §8.5, PLAN phase 7).

Each listener does what the web UI does: an anonymous consumer group, one subscription to
the whole organization with the event types its roles allow, a seek to the end and a
stream over server-sent events. Staff hear turnout and tallies, voters public tallies, a
user the events addressed to them, and nobody anything of another organization. A ballot is
on the chart within two seconds, and of a secret election only its turnout is. This runs
on file databases: the in-memory ones of config/e2e.yaml do not survive a closed stream.
"""
from __future__ import annotations

import contextlib
import http.client
import json
import socket
import sys
import threading
import time
import urllib.request

from ballots import close, opened
from elections import ELECTIONS, election
from identity import NORTH, SOUTH, Api
from results import cast, eventually, stage
from smoke import wait_demo_data, wait_ready
from web_server import server

ADDRESS = "127.0.0.1:8190"
BROKER = "/event-broker/v1"
LIVE = "gts.cf.core.events.topic.v1~vh.votehub.results.live.v1"
INVITATIONS = "gts.cf.core.events.topic.v1~vh.votehub.elections.invitations.v1"
OUTCOMES = "gts.cf.core.events.topic.v1~vh.votehub.results.outcomes.v1"
BALLOTS = "gts.cf.core.events.topic.v1~vh.votehub.ballot_box.ballots.v1"
LIFECYCLE = "gts.cf.core.events.topic.v1~vh.votehub.elections.lifecycle.v1"
TURNOUT = "gts.cf.core.events.event.v1~vh.votehub.results.turnout_updated.v1~"
TALLY = "gts.cf.core.events.event.v1~vh.votehub.results.tally_updated.v1~"
PUBLIC_TALLY = "gts.cf.core.events.event.v1~vh.votehub.results.public_tally_updated.v1~"
INVITED = "gts.cf.core.events.event.v1~vh.votehub.elections.invited.v1~"
RELEASED = "gts.cf.core.events.event.v1~vh.votehub.results.released_to_voter.v1~"
RECONCILED = "gts.cf.core.events.event.v1~vh.votehub.results.reconciled.v1~"
ACCEPTED = "gts.cf.core.events.event.v1~vh.votehub.ballot_box.accepted.v1~"
# A chart follows a vote within two seconds (VH-LIVE-001).
SECONDS = 2.0
OPENED = "gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~"


def interest(topic: str, *types: str, tenant: str = NORTH) -> dict:
    return {
        "topic": topic, "types": list(types), "subject_tenant": tenant,
        "ownership_filter": "tenant_subtree_included", "barrier_mode": "respect",
    }


OWN = (interest(INVITATIONS, INVITED), interest(OUTCOMES, RELEASED))
STAFF = (interest(LIVE, TURNOUT, TALLY), *OWN)
VOTER = (interest(LIVE, PUBLIC_TALLY), *OWN)


def join(api: Api, user: str, *interests: dict, want: int = 201) -> dict:
    group = api.call(user, "POST", f"{BROKER}/consumer-groups", {"client_agent": "votehub-e2e"}, want=201)
    return api.call(user, "POST", f"{BROKER}/subscriptions", {
        "consumer_group": group.get("id", ""), "client_agent": "votehub-e2e", "interests": list(interests),
    }, want=want)


class Listener(threading.Thread):
    """The events a user's browser gets, as (type, election)."""

    def __init__(self, api: Api, user: str, *interests: dict):
        super().__init__(daemon=True)
        self.user, self.heard, self.times = user, [], []
        joined = join(api, user, *interests)
        positions: dict[str, list] = {}
        for part in joined.get("assigned", []):
            positions.setdefault(part["topic"], []).append({"partition": part["partition"], "value": "latest"})
        api.call(user, "POST", f"{BROKER}/subscriptions/{joined.get('id')}:seek",
                 {"topology_version": joined.get("topology_version", 0), "positions": positions})
        self.request = urllib.request.Request(  # noqa: S310
            f"{api.base}/cf{BROKER}/events:sse?subscription={joined.get('id')}",
            headers={"authorization": f"Bearer {api.token(user)}", "accept": "text/event-stream"},
        )
        self.stream = urllib.request.urlopen(self.request)  # noqa: S310
        self.start()

    def leave(self):
        """Closes the stream: a server that stops waits for the open ones."""
        with contextlib.suppress(OSError):
            self.stream.fp.raw._sock.shutdown(socket.SHUT_RDWR)
        self.join()

    def run(self):
        with contextlib.suppress(OSError, http.client.HTTPException):
            for line in self.stream:
                if line.startswith(b"data:"):
                    frame = json.loads(line[5:])
                    if frame.get("kind") == "event":
                        event = frame["payload"]
                        self.times.append(time.monotonic())
                        self.heard.append((event["type"], event["data"]["election_id"], event["data"]))

    def turnout_at(self, election_id: str, accepted: int) -> float | None:
        """When the turnout first showed so many ballots."""
        return next((at for at, (name, election, data) in zip(self.times, self.heard)
                     if (name, election) == (TURNOUT, election_id) and data["accepted"] >= accepted), None)

    def types(self, election_id: str) -> set[str]:
        return {name for name, election, _ in self.heard if election == election_id}


def audiences(api: Api) -> None:
    manager = Listener(api, "nb.manager", *STAFF)
    voter = Listener(api, "nb.voter1", *VOTER)
    south = Listener(api, "sg.admin", *(interest(i["topic"], *i["types"], tenant=SOUTH) for i in STAFF))
    time.sleep(1)
    after = opened(api, "Heard after the release")
    live = opened(api, "Heard while voting", results_visibility="live")
    for election_id in (after, live):
        cast(api, election_id, {"nb.voter1": 0, "nb.voter2": 1})
    eventually(api, "a voter of a live election", lambda: voter.types(live), {INVITED, PUBLIC_TALLY})
    eventually(api, "a voter of another election", lambda: voter.types(after), {INVITED})
    for election_id in (after, live):
        # The demo manager is a voter of another group and is not invited.
        eventually(api, "a manager", lambda i=election_id: manager.types(i), {TURNOUT, TALLY})
    last = [data for name, election, data in manager.heard if (name, election) == (TURNOUT, live)][-1:]
    eventually(api, "the absolute turnout", lambda: [d["accepted"] for n, e, d in manager.heard
                                                     if (n, e) == (TURNOUT, live)][-1:], [2])
    api.expect("no voter in an update", [set(data) for data in last], [{"election_id", "seq", "accepted", "eligible"}])

    close(api, after)
    eventually(api, "the comparison", lambda: stage(api, after), "reconciled matched")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{after}:release")
    eventually(api, "the release", lambda: voter.types(after), {INVITED, RELEASED})
    invitations = [entry for entry in voter.heard if entry[0] == INVITED and entry[1] == live]
    api.expect("only the own invitation", len(invitations), 1)
    api.expect("another organization", south.heard, [])
    for listener in (manager, voter, south):
        listener.leave()


def in_time(api: Api) -> None:
    """Each accepted ballot is on the manager's chart within two seconds."""
    manager = Listener(api, "nb.manager", *STAFF)
    election_id = opened(api, "Followed by the clock")
    for number, user in enumerate(("nb.voter1", "nb.voter2", "nb.voter3"), 1):
        cast(api, election_id, {user: 0})
        voted = time.monotonic()
        eventually(api, f"ballot {number}", lambda n=number: manager.turnout_at(election_id, n) is not None, True)
        took = (manager.turnout_at(election_id, number) or voted + 60) - voted
        api.expect(f"ballot {number} after {took:.2f} s, in time", took <= SECONDS, True)
    manager.leave()


def secret(api: Api) -> None:
    """Of a secret election only the turnout is heard, also after its tally is known."""
    # Its results cannot even be asked to be live.
    api.call("nb.manager", "POST", ELECTIONS, election("Both", secrecy="secret", results_visibility="live"), want=400)
    listeners = [Listener(api, "nb.manager", *STAFF), Listener(api, "nb.voter1", *VOTER)]
    election_id = opened(api, "Heard in secret", secrecy="secret")
    form = cast(api, election_id, {"nb.voter1": 0, "nb.voter2": 0, "nb.voter3": 0})
    eventually(api, "three ballots", lambda: listeners[0].turnout_at(election_id, 3) is not None, True)
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    time.sleep(1)
    api.expect("what staff and voters hear", [listener.types(election_id) for listener in listeners], [{TURNOUT}, {INVITED}])
    heard = json.dumps([data for listener in listeners for _, of, data in listener.heard if of == election_id])
    options = [option["id"] for question in form["questions"] for option in question["options"]]
    api.expect("options in the events", [option for option in options if option in heard], [])
    for listener in listeners:
        listener.leave()


def refusals(api: Api) -> None:
    for user, refused in (
        ("nb.voter1", interest(LIVE, TURNOUT)),
        ("nb.voter1", interest(LIVE, TALLY, PUBLIC_TALLY)),
        ("nb.manager", interest(OUTCOMES, RECONCILED)),
        ("nb.admin", interest(BALLOTS, ACCEPTED)),
        ("nb.admin", interest(LIFECYCLE, OPENED)),
        ("sg.admin", interest(LIVE, TURNOUT, TALLY)),
        ("platform.admin", interest(LIVE, TURNOUT)),
    ):
        join(api, user, refused, want=403)


def main() -> int:
    with server(ADDRESS) as (process, _):
        base = f"http://{ADDRESS}"
        wait_ready(base, 60, process)
        wait_demo_data(base, 60)
        api = Api(base)
        refusals(api)
        audiences(api)
        in_time(api)
        secret(api)
        for failure in api.failures:
            print(f"FAIL {failure}", flush=True)
    if not api.failures:
        print("OK: browsers hear what their roles allow and what is addressed to them")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
