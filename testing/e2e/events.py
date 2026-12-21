#!/usr/bin/env python3
"""Checks that the events of an election reach the Event Broker.

The API cannot show it: an event the broker refuses ends in the dead letters of the
gear's outbox while every request succeeds. This starts votehub-server on file databases,
runs one election and reads the outbox and the broker's store.
"""

import sqlite3
import sys
import time

from elections import ELECTIONS, election
from identity import Api
from smoke import wait_demo_data, wait_ready
from web_server import server

ADDRESS = "127.0.0.1:8189"
# scheduled, opened, closed and one invitation for each voter of the demo group.
VOTERS = 3
EXPECTED = 3 + VOTERS


def count(database, table: str) -> int:
    with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as connection:
        known = connection.execute("SELECT count(*) FROM sqlite_master WHERE name = ?", (table,)).fetchone()[0]
        return connection.execute(f"SELECT count(*) FROM {table}").fetchone()[0] if known else 0


def main() -> int:
    base = f"http://{ADDRESS}"
    with server(ADDRESS) as (process, home):
        wait_ready(base, 60, process)
        wait_demo_data(base, 60)
        api = Api(base)
        created = api.call("nb.manager", "POST", ELECTIONS, election("Events"))
        for action in ("schedule", "open", "close"):
            api.call("nb.manager", "POST", f"{ELECTIONS}/{created.get('id')}:{action}")
        outbox = next(home.rglob("elections.db"))
        broker = next(home.rglob("events.db"))
        stored = refused = 0
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline and stored < EXPECTED and not refused:
            time.sleep(0.25)
            stored = count(broker, "evbk__event")
            refused = count(outbox, "toolkit_outbox_dead_letters")
        api.expect("events refused by the broker", refused, 0)
        api.expect("events stored by the broker", stored, EXPECTED)
    for failure in api.failures:
        print(f"FAIL {failure}", file=sys.stderr)
    if not api.failures:
        print(f"events e2e passed: {stored} events delivered")
    return 1 if api.failures else 0


if __name__ == "__main__":
    sys.exit(main())
