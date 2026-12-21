#!/usr/bin/env python3
"""Checks that events reach the Event Broker and that ballot choices reach nothing else.

The API cannot show either: an event the broker refuses ends in the dead letters of the
gear's outbox while every request succeeds. This starts votehub-server on file databases
with debug logs, runs an open and a secret election, and reads the outboxes, the broker's
store, every other database and the logs (ADR-0006 "Confirmation").
"""

import pathlib
import sqlite3
import sys
import time

from ballots import BOX, fill
from elections import ELECTIONS, election
from identity import Api
from smoke import wait_demo_data, wait_ready
from web_server import server

ADDRESS = "127.0.0.1:8189"
VOTERS = 3
# For each of the two elections: scheduled, opened, closed, an invitation for each voter
# of the demo group and one ballot.
EXPECTED = 2 * (3 + VOTERS + 1)


def query(database: pathlib.Path, sql: str) -> list[tuple]:
    with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as connection:
        return connection.execute(sql).fetchall()


def count(database: pathlib.Path, table: str) -> int:
    known = query(database, f"SELECT count(*) FROM sqlite_master WHERE name = '{table}'")[0][0]
    return query(database, f"SELECT count(*) FROM {table}")[0][0] if known else 0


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


def vote(api: Api, secrecy: str) -> tuple[str, str]:
    """Runs an election with one ballot; returns its id and the option voted for."""
    created = api.call("nb.manager", "POST", ELECTIONS, election(f"Events {secrecy}", secrecy=secrecy)).get("id")
    for action in ("schedule", "open"):
        api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:{action}")
    form = api.call("nb.voter1", "GET", f"{BOX}/elections/{created}/ballot-form")
    ballot = fill(form)
    api.call("nb.voter1", "POST", f"{BOX}/elections/{created}/ballots", ballot)
    api.call("nb.voter1", "POST", f"{BOX}/elections/{created}/ballots", ballot, want=409)
    api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:close")
    return created, ballot["choices"][0]["value"]["option_id"]


def deliveries(api: Api, home: pathlib.Path) -> None:
    outboxes = [next(home.rglob(name)) for name in ("elections.db", "ballot-box.db")]
    broker = next(home.rglob("events.db"))
    stored = refused = 0
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline and stored < EXPECTED and not refused:
        time.sleep(0.25)
        stored = count(broker, "evbk__event")
        refused = sum(count(outbox, "toolkit_outbox_dead_letters") for outbox in outboxes)
    api.expect("events refused by the broker", refused, 0)
    api.expect("events stored by the broker", stored, EXPECTED)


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
        wanted = {"vh_ballot_box_ballots_sealed"} if database.name == "ballot-box.db" else set()
        api.expect(f"tables of {database.name} with a secret choice", found, wanted)
    broker = next(home.rglob("events.db"))
    api.expect("the open ballot's event has its choice", bool(tables_with(broker, open_choice)), True)


def main() -> int:
    base = f"http://{ADDRESS}"
    with server(ADDRESS, log_level="debug") as (process, home):
        wait_ready(base, 60, process)
        wait_demo_data(base, 60)
        api = Api(base)
        _, open_choice = vote(api, "open")
        election_id, secret_choice = vote(api, "secret")
        deliveries(api, home)
        leaks(api, home, election_id, open_choice, secret_choice)
    for failure in api.failures:
        print(f"FAIL {failure}", file=sys.stderr)
    if not api.failures:
        print(f"events e2e passed: {EXPECTED} events delivered, no choice leaked")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
