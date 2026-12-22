#!/usr/bin/env python3
"""Checks that events reach the Event Broker and Results Engine, and that ballot choices
reach nothing else.

The API cannot show it: an event the broker refuses ends in the dead letters of the
gear's outbox while every request succeeds. This starts votehub-server on file databases
with debug logs, runs an open and a secret election, and reads the outboxes, the broker's
store, every other database and the logs (ADR-0006 "Confirmation"). Then it kills the
server after a ballot and delivers every event a second time: each ballot counts once
(VH-RES-015).
"""

import contextlib
import pathlib
import sqlite3
import sys
import time

from ballots import BOX, fill
from elections import ELECTIONS, election
from identity import Api
from results import eventually, stage, turnout
from smoke import wait_demo_data, wait_ready
from web_server import directory, start

ADDRESS = "127.0.0.1:8186"
VOTERS = 3
# For each of the two elections: scheduled, opened, closed, an invitation for each voter
# of the demo group and one ballot.
EXPECTED = 2 * (3 + VOTERS + 1)
# Results Engine adds at least one turnout and the outcome of each, and a tally of the open
# one; how often live figures are published depends on the time between ballots.
EXPECTED_RESULTS = 2 * 2 + 1


def query(database: pathlib.Path, sql: str) -> list[tuple]:
    with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as connection:
        return connection.execute(sql).fetchall()


def count(database: pathlib.Path, table: str) -> int:
    known = query(database, f"SELECT count(*) FROM sqlite_master WHERE name = '{table}'")[0][0]
    return query(database, f"SELECT count(*) FROM {table}")[0][0] if known else 0


def execute(database: pathlib.Path, sql: str) -> None:
    with contextlib.closing(sqlite3.connect(database)) as connection, connection:
        connection.execute(sql)


def tables_with(database: pathlib.Path, needle: str) -> set[str]:
    """Tables with a row that holds the UUID, as text or as bytes."""
    raw = bytes.fromhex(needle.replace("-", ""))
    found = set()
    for (table,) in query(database, "SELECT name FROM sqlite_master WHERE type = 'table'"):
        for row in query(database, f'SELECT * FROM "{table}"'):
            for value in row:
                data = value if isinstance(value, bytes) else str(value).encode()
                if needle.encode() in data or raw in data:
                    found.add(table)
    return found


def vote(api: Api, home: pathlib.Path, secrecy: str) -> tuple[str, str]:
    """Runs an election with one ballot; returns its id and the option voted for."""
    created = api.call("nb.manager", "POST", ELECTIONS, election(f"Events {secrecy}", secrecy=secrecy)).get("id")
    for action in ("schedule", "open"):
        api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:{action}")
    form = api.call("nb.voter1", "GET", f"{BOX}/elections/{created}/ballot-form")
    ballot = fill(form)
    api.call("nb.voter1", "POST", f"{BOX}/elections/{created}/ballots", ballot)
    api.call("nb.voter1", "POST", f"{BOX}/elections/{created}/ballots", ballot, want=409)
    choice = ballot["choices"][0]["value"]["option_id"]
    if secrecy == "secret":
        # The database can tell which rows were written together, so the choice is encrypted.
        found = tables_with(next(home.rglob("ballot-box.db")), choice)
        api.expect("tables with a secret choice while voting", found, set())
    api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:close")
    return created, choice


def stored_by(broker: pathlib.Path, source: str, elections: list[str]) -> int:
    """Events of the source about these elections; the demo elections have events too."""
    if not query(broker, "SELECT count(*) FROM sqlite_master WHERE name = 'evbk__event'")[0][0]:
        return 0
    about = " OR ".join(f"instr(body, '{election_id}')" for election_id in elections)
    needle = f'"source":"{source}"'
    return query(broker, f"SELECT count(*) FROM evbk__event WHERE instr(body, '{needle}') AND ({about})")[0][0]


def deliveries(api: Api, home: pathlib.Path, elections: list[str]) -> None:
    outboxes = [next(home.rglob(name)) for name in ("elections.db", "ballot-box.db", "results.db")]
    broker = next(home.rglob("events.db"))
    stored = counted = refused = 0
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline and (stored < EXPECTED or counted < EXPECTED_RESULTS) and not refused:
        time.sleep(0.25)
        stored = stored_by(broker, "vh-elections", elections) + stored_by(broker, "vh-ballot-box", elections)
        counted = stored_by(broker, "vh-results", elections)
        refused = sum(count(outbox, "toolkit_outbox_dead_letters") for outbox in outboxes)
    api.expect("events refused by the broker", refused, 0)
    api.expect("events stored by the broker", stored, EXPECTED)
    api.expect("events of the results", counted >= EXPECTED_RESULTS, True)


def leaks(api: Api, home: pathlib.Path, election_id: str, open_choice: str, secret_choice: str) -> None:
    """Where the chosen options can be found, besides the definition of the election."""
    logs = [path for path in home.rglob("*.log") if path.stat().st_size]
    # Requests are logged: the choices would be found if they were.
    api.expect("the election in the logs", any(election_id in path.read_text(errors="replace") for path in logs), True)
    for path in logs:
        text = path.read_text(errors="replace")
        for choice in (open_choice, secret_choice):
            api.expect(f"a choice in {path.name}", choice in text, False)
    for database in home.rglob("*.db"):
        if database.name == "elections.db":
            continue
        found = tables_with(database, secret_choice)
        # A tally names every option of the election, chosen or not.
        tables = {"ballot-box.db": {"vh_ballot_box_ballots_sealed"}, "results.db": {"vh_results_tallies"}}
        wanted = tables.get(database.name, set())
        api.expect(f"tables of {database.name} with a secret choice", found, wanted)
    broker = next(home.rglob("events.db"))
    api.expect("the open ballot's event has its choice", bool(tables_with(broker, open_choice)), True)


class Server:
    """A server that can be stopped, killed and started again on the same data."""

    def __init__(self, home: pathlib.Path):
        self.home = home
        self.base = f"http://{ADDRESS}"
        self.start()

    def start(self) -> None:
        self.process = start(self.home)
        wait_ready(self.base, 60, self.process)

    def stop(self) -> None:
        self.process.terminate()
        self.process.wait(timeout=30)

    def kill(self) -> None:
        self.process.kill()
        self.process.wait(timeout=30)


def offsets(results: pathlib.Path) -> list[tuple]:
    return query(results, "SELECT topic, partition, offset FROM evbk_consumer_offsets ORDER BY topic, partition")


def interruptions(api: Api, server: Server) -> None:
    created = api.call("nb.manager", "POST", ELECTIONS, election("Interrupted")).get("id")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:open")
    path = f"{BOX}/elections/{created}"
    ballot = fill(api.call("nb.voter1", "GET", f"{path}/ballot-form"))
    api.call("nb.voter1", "POST", f"{path}/ballots", ballot)
    server.kill()
    server.start()
    api.call("nb.voter2", "POST", f"{path}/ballots", ballot)
    eventually(api, "both ballots after a crash", lambda: turnout(api, created), 2)

    server.stop()
    results = next(server.home.rglob("results.db"))
    before = offsets(results)
    applied = count(results, "vh_results_processed_events")
    execute(results, "DELETE FROM evbk_consumer_offsets")
    server.start()
    eventually(api, "every event delivered again", lambda: offsets(results), before)
    api.expect("events applied again", count(results, "vh_results_processed_events") - applied, 0)
    api.expect("ballots counted again", turnout(api, created), 2)
    api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:close")
    eventually(api, "the comparison", lambda: stage(api, created), "reconciled matched")


def main() -> int:
    with directory(ADDRESS, log_level="debug") as home:
        server = Server(home)
        try:
            wait_demo_data(server.base, 60)
            api = Api(server.base)
            open_id, open_choice = vote(api, home, "open")
            election_id, secret_choice = vote(api, home, "secret")
            deliveries(api, home, [open_id, election_id])
            # Counting a secret election is what decrypts and mixes its ballots.
            eventually(api, "the count of the secret election", lambda: stage(api, election_id), "reconciled matched")
            leaks(api, home, election_id, open_choice, secret_choice)
            interruptions(api, server)
        finally:
            server.stop()
    for failure in api.failures:
        print(f"FAIL {failure}", file=sys.stderr)
    if not api.failures:
        print(f"events e2e passed: {EXPECTED} events delivered, no choice leaked, no ballot counted twice")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
