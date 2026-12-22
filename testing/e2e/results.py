"""Results Engine checks of the server started with config/e2e.yaml (PLAN phase 7).

Through the public REST API: turnout and tallies follow the ballots, the totals are
compared after the close, results are released once and only then shown to voters, and a
secret ballot shows no tally before its totals match, nor one of very few ballots.
"""
from __future__ import annotations

import csv
import io
import time

from ballots import BOX, close, fill, opened
from elections import ELECTIONS
from identity import Api

RESULTS = "/results/v1"
VOTERS = ("nb.voter1", "nb.voter2", "nb.voter3")


def cast(api: Api, election_id: str, votes: dict[str, int]) -> dict:
    """One ballot of each voter for the option; returns the form."""
    form: dict = {}
    for user, option in votes.items():
        form = api.call(user, "GET", f"{BOX}/elections/{election_id}/ballot-form")
        api.call(user, "POST", f"{BOX}/elections/{election_id}/ballots", fill(form, option, score=option + 3))
    return form


def eventually(api: Api, what: str, read, wanted, timeout: float = 20):
    """Reads until the value is the wanted one: figures follow the events."""
    deadline = time.monotonic() + timeout
    while (found := read()) != wanted and time.monotonic() < deadline:
        time.sleep(0.2)
    api.expect(what, found, wanted)


def results_of(api: Api, election_id: str, user: str = "nb.manager", want: int = 200) -> dict:
    return api.call(user, "GET", f"{RESULTS}/elections/{election_id}/results", want=want)


def turnout(api: Api, election_id: str) -> int | None:
    """The voters counted; none before the engine has heard of the election."""
    path = f"{RESULTS}/elections/{election_id}/turnout"
    return api.probe().call("nb.manager", "GET", path).get("participated")


def stage(api: Api, election_id: str) -> str:
    results = results_of(api.probe(), election_id)
    return f"{results.get('stage')} {results.get('reconciliation', {}).get('status')}"


def counts(results: dict, form: dict) -> list[list[int]]:
    """Votes per option, in the order of the form."""
    found = {q["question_id"]: q["outcome"]["counts"] for q in results.get("questions", [])}
    return [[found.get(q["id"], {}).get(o["id"]) for o in q["options"]] for q in form["questions"]]


def export(api: Api, election_id: str, user: str = "nb.manager", want: int = 200) -> dict:
    return api.call(user, "POST", f"{RESULTS}/elections/{election_id}/exports", {"format": "csv"}, want=want)


def exported(api: Api, election_id: str) -> list[dict[str, str]]:
    """The rows of the exported file."""
    return list(csv.DictReader(io.StringIO(export(api, election_id).get("content", ""), newline="")))


def open_ballot(api: Api) -> None:
    election_id = opened(api, "Counted openly")
    form = cast(api, election_id, {"nb.voter1": 0, "nb.voter2": 0, "nb.voter3": 1})
    eventually(api, "the turnout", lambda: turnout(api, election_id), 3)
    live = api.call("nb.manager", "GET", f"{RESULTS}/elections/{election_id}/live-state")
    api.expect("the running tally", counts({"questions": live.get("tallies", [])}, form), [[2, 1], [3]])
    api.expect("the history", sum(hour["accepted"] for hour in live.get("history", [])), 3)
    api.expect("while voting", stage(api, election_id), "provisional None")
    listed = api.call("nb.manager", "GET", f"{RESULTS}/turnout?limit=1000").get("items", [])
    api.expect("in the list", [t["participated"] for t in listed if t["election_id"] == election_id], [3])
    results_of(api, election_id, "nb.voter1", want=403)
    api.call("nb.voter1", "GET", f"{RESULTS}/elections/{election_id}/live-state", want=403)
    results_of(api, election_id, "sg.admin", want=404)

    close(api, election_id)
    early = api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release", want=400)
    api.expect("not before the ballots are compared", "NOT_RECONCILED" in str(early), True)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    # Every closed election, also the ones other checks left and the engine still hears of.
    page = api.call("nb.manager", "GET", f"{ELECTIONS}?$filter=status%20eq%20'closed'&limit=100")
    closed = [e["id"] for e in page.get("items", [])]
    api.expect("this one is closed", election_id in closed, True)
    eventually(api, "all of them to release", lambda: api.call(
        "nb.manager", "GET", f"{RESULTS}/overview").get("awaiting_release"), len(closed))
    results = results_of(api, election_id)
    totals = results.get("reconciliation", {})
    api.expect("the totals", [totals.get(name) for name in ("participations", "ballots", "counted")], [3, 3, 3])
    refused = results_of(api, election_id, "nb.voter1", want=403)
    api.expect("why a voter has to wait", "NOT_RELEASED" in str(refused), True)

    early = export(api, election_id, want=400)
    api.expect("no export before the release", "NOT_RELEASED" in str(early), True)

    released = api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
    api.expect("released", (released.get("status"), bool(released.get("released_at"))), ("released", True))
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release", want=400)
    seen = results_of(api, election_id, "nb.voter1")
    api.expect("what a voter sees", (seen.get("stage"), seen.get("quorum_met"), counts(seen, form)),
               ("released", True, [[2, 1], [3]]))
    average = list(seen["questions"][1]["outcome"]["averages"].values())[0]
    api.expect("the average", round(average, 3), 3.333)
    api.expect("the totals are not for voters", seen.get("reconciliation"), None)
    results_of(api, election_id, "sg.admin", want=404)

    rows = exported(api, election_id)
    api.expect("the export", [(row["votes"], row["answers"], row["percent"], row["average"]) for row in rows],
               [("2", "3", "66.67", ""), ("1", "3", "33.33", ""), ("3", "3", "", "3.33")])
    export(api, election_id, "nb.voter1", want=403)
    export(api, election_id, "sg.admin", want=404)


def live(api: Api) -> None:
    election_id = opened(api, "Followed by its voters", results_visibility="live")
    form = cast(api, election_id, {"nb.voter1": 1})
    eventually(api, "a voter follows the tally",
               lambda: counts(results_of(api.probe(), election_id, "nb.voter2"), form), [[0, 1], [1]])
    close(api, election_id)
    results_of(api, election_id, "nb.voter2", want=403)


def secret_ballot(api: Api) -> None:
    election_id = opened(api, "Counted secretly", secrecy="secret")
    form = cast(api, election_id, dict.fromkeys(VOTERS, 1))
    eventually(api, "the turnout", lambda: turnout(api, election_id), 3)
    live_state = api.call("nb.manager", "GET", f"{RESULTS}/elections/{election_id}/live-state")
    api.expect("no tally while voting", live_state.get("tallies", []), [])
    api.expect("no results while voting", results_of(api, election_id).get("questions", []), [])
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    api.expect("the tally", counts(results_of(api, election_id), form), [[0, 3], [3]])


def few_secret_ballots(api: Api) -> None:
    election_id = opened(api, "Too few to be secret", secrecy="secret")
    cast(api, election_id, {"nb.voter1": 1})
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:release")
    for user in ("nb.manager", "nb.voter1"):
        found = results_of(api, election_id, user)
        api.expect(f"held back from {user}", (found.get("suppressed"), found.get("questions", [])), (True, []))
    held_back = {(row["suppressed"], row["votes"], row["answers"], row["average"]) for row in exported(api, election_id)}
    api.expect("held back from the export", held_back, {("true", "", "", "")})


def nobody_votes(api: Api) -> None:
    election_id = opened(api, "Nobody votes")
    close(api, election_id)
    eventually(api, "the comparison", lambda: stage(api, election_id), "reconciled matched")
    api.expect("the quorum is missed", results_of(api, election_id).get("quorum_met"), False)


def checks(base: str) -> list[str]:
    api = Api(base)
    for part in (open_ballot, live, secret_ballot, few_secret_ballots, nobody_votes):
        before = len(api.failures)
        part(api)
        api.failures[before:] = [f"{part.__name__}: {text}" for text in api.failures[before:]]
    return api.failures
