#!/usr/bin/env python3
"""10,000 voters in one election (VH-NFR-PERF-001, -002, VH-LIVE-001).

Starts a PostgreSQL container and votehub-server with config/demo.yaml and a fixed token
for each voter, puts the voters into a group, opens an election for it and lets everyone
vote at a steady rate. It fails when

* a ballot is refused or lost, or the totals do not match in the end;
* casting a ballot takes 300 ms or more at the 95th percentile;
* a ballot is on the manager's chart later than 2 seconds at the 95th percentile;
* the voting takes longer than ten minutes.

The voters start at their time whether or not the ones before them are done, so a slow
server is not spared. The full test takes eleven minutes; fewer voters show in a minute
whether it runs at all. Latency is measured here and includes this client's own.

    cargo build --release -p votehub-server && testing/e2e/load.py [--voters 10000] [--rate 18]
"""
from __future__ import annotations

import argparse
import contextlib
import http.client
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import threading
import time
import uuid
from bisect import bisect_left
from concurrent.futures import ThreadPoolExecutor

from ballots import BOX, close, fill
from elections import ELECTIONS, election
from identity import NORTH, USER, USER_GROUP, Api
from live import SECONDS, STAFF, TURNOUT, Listener
from notifications import Relay, running
from results import eventually, results_of, stage
from smoke import wait_demo_data, wait_ready
from web_server import ROOT, replaced

PORT = 8196
CAST_MS = 300
VOTING_SECONDS = 600
# The version the launcher runs.
IMAGE = re.search(r"image: (postgres:\S+)", (ROOT / "deploy/compose/compose.yaml").read_text())[1]


def docker(*args: str) -> str:
    return subprocess.run(["docker", *args], check=True, capture_output=True, text=True).stdout.strip()


@contextlib.contextmanager
def postgres():
    """A database of its own, deleted at the end; yields its port."""
    password = uuid.uuid4().hex
    name = docker("run", "--detach", "--rm", "--publish", "127.0.0.1::5432", "--env", "POSTGRES_USER=votehub",
                  "--env", "POSTGRES_DB=votehub", "--env", f"POSTGRES_PASSWORD={password}",
                  IMAGE, "postgres", "-c", "max_connections=300")
    try:
        for _ in range(120):
            # Over TCP: the server that prepares a new volume listens on a socket only.
            ready = subprocess.run(["docker", "exec", name, "pg_isready", "-h", "127.0.0.1", "-U", "votehub"],
                                   capture_output=True, check=False)
            if ready.returncode == 0:
                break
            time.sleep(0.5)
        yield docker("port", name, "5432").rsplit(":", 1)[1], password
    finally:
        docker("rm", "--force", "--volumes", name)


def configure(home: pathlib.Path, port: str, voters: list[str]) -> pathlib.Path:
    config = (ROOT / "config/demo.yaml").read_text()
    config = replaced(config, '"~/.votehub/demo"', f'"{home}"')
    config = replaced(config, 'host: "postgres"\n      port: 5432', f'host: "127.0.0.1"\n      port: {port}')
    config = replaced(config, '"0.0.0.0:8077"', f'"127.0.0.1:{PORT}"')
    config = replaced(config, '"127.0.0.1:50051"', f'"uds://{home}/grpc"')
    config = replaced(config, 'host: "mailpit"\n        port: 1025', 'host: "127.0.0.1"\n        port: 8193')
    config = replaced(config, '"/etc/votehub/demo-data.json"', f'"{ROOT}/config/demo-data.json"')
    tokens = "".join(
        f'        - token: "dev-{voter}"\n          identity: {{ subject_id: "{voter}", subject_tenant_id: "{NORTH}" }}\n'
        for voter in voters
    )
    config = replaced(config, "      tokens:\n", f"      tokens:\n{tokens}")
    path = home / "config.yaml"
    path.write_text(config)
    return path


class Client(threading.local):
    """One kept connection of each thread."""

    def __init__(self):
        self.connection = http.client.HTTPConnection("127.0.0.1", PORT, timeout=60)

    def call(self, user: str, method: str, path: str, body=None) -> tuple[int, dict]:
        headers = {"authorization": f"Bearer dev-{user}", "content-type": "application/json"}
        self.connection.request(method, f"/cf{path}", json.dumps(body) if body else None, headers)
        answer = self.connection.getresponse()
        text = answer.read()
        return answer.status, json.loads(text) if text else {}


def percentile(values: list[float], share: float) -> float:
    return sorted(values)[min(len(values) - 1, int(len(values) * share))]


def group_of(api: Api, client: Client, pool: ThreadPoolExecutor, voters: list[str]) -> str:
    group = api.call("nb.admin", "POST", "/resource-group/v1/groups",
                     {"type": USER_GROUP, "name": "Everyone"}, want=201).get("id")
    path = f"/resource-group/v1/memberships/{group}/{USER}"

    def join(voter: str) -> int:
        for _ in range(20):
            # Resource Group answers 500 to some of the memberships added at the same time.
            status, _ = client.call("nb.admin", "POST", f"{path}/{voter}")
            if status != 500:
                break
        return status

    joined = list(pool.map(join, voters))
    api.expect("members", joined.count(201), len(voters))
    api.call("nb.admin", "POST", "/access/v1/role-assignments",
             {"tenant_id": NORTH, "role": "voter", "principal_kind": "group", "principal_id": group})
    return group


def voting(client: Client, pool: ThreadPoolExecutor, voters: list[str], election_id: str, rate: float) -> list[tuple]:
    """Everyone votes at their time: (status, form ms, cast ms, start, end) of each."""
    path = f"{BOX}/elections/{election_id}"
    begin = time.monotonic() + 1

    def vote(number: int) -> tuple:
        due = begin + number / rate
        time.sleep(max(0.0, due - time.monotonic()))
        start = time.monotonic()
        status, form = client.call(voters[number], "GET", f"{path}/ballot-form")
        if status != 200:
            return status, 0.0, 0.0, due, time.monotonic()
        shown = time.monotonic()
        status, _ = client.call(voters[number], "POST", f"{path}/ballots", fill(form, number % 2, score=1 + number % 5))
        end = time.monotonic()
        return status, (shown - start) * 1000, (end - shown) * 1000, due, end

    return list(pool.map(vote, range(len(voters))))


def chart_delays(chart: Listener, election_id: str, votes: list[tuple]) -> list[float]:
    """For the n-th accepted ballot: how much later the chart showed n or more."""
    seen = [(at, data["accepted"]) for at, (name, of, data) in zip(chart.times, chart.heard)
            if (name, of) == (TURNOUT, election_id)]
    shown = [accepted for _, accepted in seen]
    delays = []
    for number, end in enumerate(sorted(v[4] for v in votes if v[0] == 200), 1):
        index = bisect_left(shown, number)
        delays.append(max(0.0, seen[index][0] - end) if index < len(seen) else float("inf"))
    return delays


def load(api: Api, voters: list[str], rate: float) -> None:
    client = Client()
    with ThreadPoolExecutor(64) as pool:
        began = time.monotonic()
        group = group_of(api, client, pool, voters)
        draft = election("Ten thousand voters", eligible_groups=[{"group_id": group, "include_subgroups": True}])
        election_id = api.call("nb.manager", "POST", ELECTIONS, draft).get("id")
        opening = time.monotonic()
        # The voters are frozen in the request, which takes longer than Api waits.
        status, opened = client.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:open")
        api.expect("the opening", (status, opened.get("eligible_count")), (200, len(voters)))
        print(f"  {len(voters)} voters in a group after {opening - began:.0f} s, "
              f"the election opened in {time.monotonic() - opening:.1f} s", flush=True)
        chart = Listener(api, "nb.manager", *STAFF)
        try:
            votes = voting(client, pool, voters, election_id, rate)
            eventually(api, "all on the chart", lambda: chart.turnout_at(election_id, len(voters)) is not None, True, 60)
        finally:
            chart.leave()
    statuses = [vote[0] for vote in votes]
    api.expect("accepted ballots", {s: statuses.count(s) for s in set(statuses)}, {200: len(voters)})
    casts, forms = [v[2] for v in votes if v[0] == 200] or [0.0], [v[1] for v in votes if v[0] == 200] or [0.0]
    took = max(v[4] for v in votes) - min(v[3] for v in votes)
    delays = chart_delays(chart, election_id, votes) or [0.0]
    print(f"  voting took {took:.0f} s, {len(voters) / took:.0f} ballots a second")
    for name, values, unit in (("ballot form", forms, "ms"), ("casting", casts, "ms"), ("chart", delays, "s")):
        print(f"  {name:12} p50 {percentile(values, .5):6.2f}  p95 {percentile(values, .95):6.2f}  "
              f"max {max(values):6.2f} {unit}")
    api.expect("the time for all", took <= VOTING_SECONDS, True)
    api.expect(f"p95 of casting under {CAST_MS} ms", percentile(casts, 0.95) < CAST_MS, True)
    api.expect(f"p95 of the chart within {SECONDS:.0f} s", percentile(delays, 0.95) <= SECONDS, True)

    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched", timeout=120)
    results = results_of(api, election_id)
    totals = results.get("reconciliation", {})
    api.expect("the totals", [totals.get(n) for n in ("participations", "ballots", "counted")], [len(voters)] * 3)
    tally = sorted(results["questions"][0]["outcome"]["counts"].values()) if results.get("questions") else []
    api.expect("the tally", tally, sorted([len(voters) // 2, len(voters) - len(voters) // 2]))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--voters", type=int, default=10_000)
    parser.add_argument("--rate", type=float, default=18, help="ballots a second; 18 is all in under ten minutes")
    parser.add_argument("--binary", default=str(ROOT / "target/release/votehub-server"))
    args = parser.parse_args()

    voters = [str(uuid.uuid4()) for _ in range(args.voters)]
    with tempfile.TemporaryDirectory(prefix="votehub-load-") as folder, postgres() as (port, password), running(Relay()):
        home = pathlib.Path(folder)
        config = configure(home, port, voters)
        environment = os.environ | {
            "APP__DATABASE__SERVERS__POSTGRES__PASSWORD": password,
            "VOTEHUB_EVENT_LOG_DB_URL": f"postgres://votehub:{password}@127.0.0.1:{port}/votehub",
            "VOTEHUB_WEB_URL": "http://localhost:8068/",
            "VOTEHUB_BALLOT_SEALING_KEY": "votehub-load-ballot-sealing-key-not-secret",
        }
        log_path = home / "server.log"
        with open(log_path, "wb") as log:
            process = subprocess.Popen([args.binary, "--config", config], cwd=ROOT, stdout=log, stderr=log, env=environment)
        api = Api(f"http://127.0.0.1:{PORT}")
        try:
            wait_ready(api.base, 120, process)
            wait_demo_data(api.base, 120)
            load(api, voters, args.rate)
        except RuntimeError as err:
            api.failures.append(str(err))
        finally:
            process.terminate()
            try:
                process.wait(timeout=30)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        if api.failures:
            print(log_path.read_text(errors="replace")[-3000:])
    for failure in api.failures:
        print(f"FAIL {failure[:600]}")
    if not api.failures:
        print(f"OK: {len(voters)} voters, every ballot counted once")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
