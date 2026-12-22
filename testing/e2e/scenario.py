#!/usr/bin/env python3
"""The demo scenario of constructorfabric/gears-rust#6713 from end to end (DESIGN §1, VH-DEMO-001).

An election manager opens an election for a group, a student votes once, others may not
vote or do not even see it, the Results Engine is stopped while people vote and catches up,
the results are released and sent to a webhook, and a product administrator finds it all.

Without arguments it starts a server of its own on file databases. Against a deployment:

    scenario.py --web http://localhost:8068 \\
        --receiver http://localhost:8064 --receiver-inside http://receiver:8074 \\
        --engine "docker compose -f ... exec -T server"

`--engine` is what runs a command where the server is; the scenario creates and removes the
stop file of the Results Engine with it (`results.stop_file`).
"""
from __future__ import annotations

import argparse
import calendar
import contextlib
import json
import os
import shlex
import subprocess
import sys
import time
import urllib.parse
import urllib.request

from ballots import BOX, fill
from elections import ELECTIONS, election
from identity import NORTH, ROOT, SOUTH, Api, names
from live import SECONDS, STAFF, TALLY, TURNOUT, Listener
from notifications import CLOSED, HOOKS, OPENED, RELEASED
from product_admin import path as admin_path
from results import RESULTS, counts, eventually, results_of, stage, turnout
from signin import api_of
from smoke import wait_demo_data, wait_ready
from web_server import ROOT as REPOSITORY
from web_server import STOP_FILE, server

ADDRESS = "127.0.0.1:8194"
RECEIVER = "http://127.0.0.1:8189"
# Seconds until every consumer hears an organization.
NEW = 25
# Ballots of the scenario. The server it starts itself has no other students.
VOTES = 3


class Engine:
    """The switch of the Results Engine."""

    def __init__(self, prefix: str, stop_file: str):
        self.prefix, self.stop_file = shlex.split(prefix), stop_file

    def _run(self, *command: str) -> None:
        subprocess.run([*self.prefix, *command, self.stop_file], check=True, stdout=subprocess.DEVNULL)

    def stop(self) -> None:
        self._run("touch")
        # It looks at the file four times a second and finishes the event at hand.
        time.sleep(2)

    def start(self) -> None:
        self._run("rm", "-f")


def received(receiver: str, path: str) -> list[dict]:
    """What a webhook got, oldest first."""
    with urllib.request.urlopen(f"{receiver}/requests", timeout=10) as answer:  # noqa: S310
        return [r for r in reversed(json.load(answer)) if r["path"] == path]


def step(text: str) -> None:
    print(f"  {text}", flush=True)


def vote(api: Api, user: str, election_id: str, option: int, want: int = 200) -> dict:
    path = f"{BOX}/elections/{election_id}"
    form = api.call(user, "GET", f"{path}/ballot-form")
    api.call(user, "POST", f"{path}/ballots", fill(form, option), want=want)
    return form


def wait_until_heard(api: Api) -> None:
    """Event Broker takes up to 20 seconds to pass on the events of a new organization
    (`streaming.authz_scope_ttl_secs`), so right after the first start the charts stand still."""
    created = api.call("nb.admin", "GET", f"/account-management/v1/tenants/{NORTH}").get("created_at", "")
    age = time.time() - calendar.timegm(time.strptime(created[:19], "%Y-%m-%dT%H:%M:%S"))
    if age < NEW:
        step(f"0. waiting {NEW - age:.0f} seconds for the new organization to be heard")
        time.sleep(NEW - age)


def scenario(api: Api, engine: Engine, receiver: str, inside: str, members: int | None = None) -> None:
    title = f"Faculty council {int(time.time()):x}"
    hook_path = f"/{title.replace(' ', '-').lower()}"
    hooks = [
        (user, api.call(user, "POST", HOOKS, {
            "name": title, "url": f"{inside}{path}", "event_types": [OPENED, CLOSED, RELEASED],
            "secret": f"the-secret-of-{user}",
        }).get("id"))
        for user, path in (("nb.admin", hook_path), ("sg.admin", f"{hook_path}-south"))
    ]
    chart = Listener(api, "nb.manager", *STAFF)
    try:
        election_id = walk(api, engine, chart, title, members)
        step("8. the results reach the organization's webhook, signed, and no other's")
        # After a fresh start the events of the demo elections may arrive here as well.
        told = lambda: [r for r in received(receiver, hook_path) if election_id in json.dumps(r["body"])]  # noqa: E731
        eventually(api, "the webhook's requests", lambda: [r["body"]["type"] for r in told()],
                   [OPENED, CLOSED, RELEASED])
        requests = told()
        api.expect("they are signed", all(r["signed"] for r in requests), True)
        data = requests[-1]["body"]["data"] if requests else {}
        api.expect("the result in the webhook", (data.get("title"), data.get("accepted_total")), (title, 3))
        api.expect("no voter in the webhook", "voter_id" in json.dumps(requests), False)
        api.expect("the other organization's webhook", received(receiver, f"{hook_path}-south"), [])
        product_admin(api, title, election_id)
    finally:
        engine.start()
        chart.leave()
        for user, hook in hooks:
            api.call(user, "DELETE", f"{HOOKS}/{hook}")


def walk(api: Api, engine: Engine, chart: Listener, title: str, members: int | None) -> str:
    """`members` is the size of the group where it is known; otherwise the server tells."""
    step("1. a manager opens an election for a group")
    draft = election(title, quorum={"kind": "percent", "value": 50})
    election_id = api.call("nb.manager", "POST", ELECTIONS, draft).get("id")
    if members is None:
        path = f"{ELECTIONS}/{election_id}"
        members = api.call("nb.manager", "GET", f"{path}/eligibility").get("eligible_count", 0)
        api.expect("enough voters in the group", members >= VOTES, True)
        # The highest quorum that the votes of the scenario reach.
        value = max(1, min(50, 100 * VOTES // max(members, 1)))
        api.call("nb.manager", "PATCH", path, {"quorum": {"kind": "percent", "value": value}})
    opened = api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:open")
    api.expect("the voters of the group", (opened.get("status"), opened.get("eligible_count")), ("open", members))

    step("2. a student votes, and the manager's chart follows")
    form = vote(api, "nb.voter1", election_id, 0)
    voted = time.monotonic()
    # The opening shows a turnout as well, of nobody.
    eventually(api, "the ballot on the chart", lambda: chart.turnout_at(election_id, 1) is not None, True)
    drawn = chart.turnout_at(election_id, 1) or voted
    api.expect("the ballot on the chart in time", drawn - voted <= SECONDS, True)
    eventually(api, "turnout and tally on the chart", lambda: chart.types(election_id), {TURNOUT, TALLY})

    step("3. a second ballot is refused")
    vote(api, "nb.voter1", election_id, 1, want=409)

    step("4. a staff member outside the group cannot vote")
    vote_path = f"{BOX}/elections/{election_id}/ballots"
    api.call("nb.manager", "POST", vote_path, fill(form), want=403)

    step("5. another university does not see the election")
    api.call("sg.admin", "GET", f"{ELECTIONS}/{election_id}", want=404)
    api.call("sg.admin", "POST", vote_path, fill(form), want=404)
    listed = api.call("sg.admin", "GET", f"{ELECTIONS}?limit=100").get("items", [])
    api.expect("in the other university's list", [e for e in listed if e["id"] == election_id], [])

    step("7. the Results Engine stops, students vote, it catches up")
    engine.stop()
    try:
        vote(api, "nb.voter2", election_id, 0)
        vote(api, "nb.voter3", election_id, 1)
        time.sleep(3)
        api.expect("counted while it is stopped", turnout(api, election_id), 1)
    finally:
        engine.start()
    eventually(api, "counted after it is back", lambda: turnout(api, election_id), 3, timeout=60)
    live = api.call("nb.manager", "GET", f"{RESULTS}/elections/{election_id}/live-state")
    api.expect("nothing twice", counts({"questions": live.get("tallies", [])}, form), [[2, 1], [3]])

    step("6. the manager closes, compares and releases")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:close")
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched", timeout=60)
    api.expect("the quorum", results_of(api, election_id).get("quorum_met"), True)
    results_of(api, election_id, "nb.voter1", want=403)
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
    seen = results_of(api, election_id, "nb.voter1")
    api.expect("what a voter sees", (seen.get("stage"), counts(seen, form)), ("released", [[2, 1], [3]]))
    return election_id


def product_admin(api: Api, title: str, election_id: str) -> None:
    step("9. a product administrator finds universities, users, elections and plans")
    tenants = api.call("platform.admin", "GET", f"/account-management/v1/tenants/{ROOT}/children")
    api.expect("both universities", {"Northbridge University", "Southgate University"} <= names(tenants), True)
    for tenant in (NORTH, SOUTH):
        users = api.call("platform.admin", "GET", f"/account-management/v1/tenants/{tenant}/users")
        api.expect("their users", bool(users.get("items")), True)
        plan = api.call("platform.admin", "GET", admin_path("account_plan", tenant))
        api.expect("their plans", bool(plan.get("data", {}).get("plan_id")), True)
    query = urllib.parse.quote(title.lower())
    found = api.call("platform.admin", "GET", f"{admin_path('election')}?q={query}").get("items", [])
    api.expect("the election", [(i["id"], i["owner_tenant_id"]) for i in found], [(election_id, NORTH)])


@contextlib.contextmanager
def own_server():
    """A server and a webhook receiver here, for a run without Docker."""
    receiver = subprocess.Popen(
        [sys.executable, REPOSITORY / "deploy/compose/receiver/receiver.py"],
        env=os.environ | {"PORT": RECEIVER.rsplit(":", 1)[1]}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    try:
        with server(ADDRESS) as (process, home):
            base = f"http://{ADDRESS}"
            wait_ready(base, 60, process)
            wait_demo_data(base, 60)
            yield Api(base), Engine("", str(home / STOP_FILE))
    finally:
        receiver.terminate()
        receiver.wait(timeout=10)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--web", help="address of the web UI of a running deployment")
    parser.add_argument("--receiver", default=RECEIVER, help="address of the webhook receiver from here")
    parser.add_argument("--receiver-inside", default=RECEIVER, help="its address for the server")
    parser.add_argument("--engine", default="", help="what runs a command in the server's container")
    parser.add_argument("--stop-file", default=f"/tmp/{STOP_FILE}", help="results.stop_file there")  # noqa: S108
    args = parser.parse_args()
    if args.web and not args.engine:
        parser.error("--web needs --engine")

    receiver, inside = args.receiver.rstrip("/"), args.receiver_inside.rstrip("/")
    if args.web:
        api = api_of(args.web)
        wait_until_heard(api)
        scenario(api, Engine(args.engine, args.stop_file), receiver, inside)
    else:
        with own_server() as (api, engine):
            wait_until_heard(api)
            scenario(api, engine, receiver, inside, members=VOTES)
    for failure in api.failures:
        print(f"FAIL {failure}")
    if not api.failures:
        print("OK: the demo scenario, steps 1 to 9")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
