"""Ballot Box checks of the server started with config/e2e.yaml (PLAN phase 7).

Through the public REST API: the ballot form, one ballot per voter even when it is sent
many times at once, who may vote and when, what an open and a secret ballot leave behind
for their voter, and that stored ballots cannot be read by anybody.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor

from elections import ELECTIONS, election
from identity import Api

BOX = "/ballot-box/v1"


def opened(api: Api, title: str, **changes) -> str:
    """The id of a new open election of the students."""
    created = api.call("nb.manager", "POST", ELECTIONS, election(title, **changes)).get("id")
    api.call("nb.manager", "POST", f"{ELECTIONS}/{created}:open")
    return created


def fill(form: dict, option: int = 0, score: int = 4) -> dict:
    """A ballot for the two questions of `elections.election`."""
    who, how = form["questions"]
    return {"choices": [
        {"question_id": who["id"], "value": {"option_id": who["options"][option]["id"]}},
        {"question_id": how["id"], "value": {"ratings": {how["options"][0]["id"]: score}}},
    ]}


def close(api: Api, election_id: str) -> None:
    api.call("nb.manager", "POST", f"{ELECTIONS}/{election_id}:close")


def voting(api: Api) -> None:
    election_id = opened(api, "Open ballot")
    path = f"{BOX}/elections/{election_id}"
    form = api.call("nb.voter1", "GET", f"{path}/ballot-form")
    api.expect("the form", (form.get("title"), form.get("secret"), form.get("participation"), len(form["questions"])),
               ("Open ballot", False, None, 2))
    ballot = fill(form)
    incomplete = api.call("nb.voter1", "POST", f"{path}/ballots", {"choices": ballot["choices"][:1]}, want=400)
    api.expect("what is missing", "MISSING_ANSWER" in str(incomplete), True)
    api.call("nb.voter1", "POST", f"{path}/ballots", fill(form, score=9), want=400)
    receipt = api.call("nb.voter1", "POST", f"{path}/ballots", ballot)
    api.call("nb.voter1", "POST", f"{path}/ballots", fill(form, option=1), want=409)
    after = api.call("nb.voter1", "GET", f"{path}/ballot-form")
    api.expect("the receipt stays", after.get("participation", {}).get("receipt"), receipt.get("receipt"))
    api.expect("the voter's own answers", after.get("own_choices"), ballot["choices"])
    other = api.call("nb.voter2", "GET", f"{path}/ballot-form")
    api.expect("nobody else's answers", (other.get("own_choices"), other.get("participation")), (None, None))
    mine = api.call("nb.voter1", "GET", f"{BOX}/me/participations").get("items", [])
    api.expect("my votes", [p["receipt"] for p in mine if p["election_id"] == election_id], [receipt.get("receipt")])
    close(api, election_id)
    api.call("nb.voter2", "POST", f"{path}/ballots", ballot, want=400)
    api.expect("the form of a closed election", api.call("nb.voter2", "GET", f"{path}/ballot-form").get("status"), "closed")


def eligibility(api: Api) -> None:
    draft = api.call("nb.manager", "POST", ELECTIONS, election("Draft")).get("id")
    api.call("nb.voter1", "GET", f"{BOX}/elections/{draft}/ballot-form", want=404)
    api.call("nb.manager", "DELETE", f"{ELECTIONS}/{draft}")
    election_id = opened(api, "Students only")
    path = f"{BOX}/elections/{election_id}"
    ballot = fill(api.call("nb.voter1", "GET", f"{path}/ballot-form"))
    api.call(None, "POST", f"{path}/ballots", ballot, want=401)
    # A voter outside the groups and an administrator without the voter role.
    api.call("nb.manager", "POST", f"{path}/ballots", ballot, want=403)
    api.call("nb.admin", "POST", f"{path}/ballots", ballot, want=403)
    # To another organization the election does not exist.
    api.call("sg.admin", "POST", f"{path}/ballots", ballot, want=404)
    close(api, election_id)


def race(api: Api) -> None:
    """Many identical requests and several voters at once."""
    election_id = opened(api, "Race")
    path = f"{BOX}/elections/{election_id}/ballots"
    ballot = fill(api.call("nb.voter1", "GET", f"{BOX}/elections/{election_id}/ballot-form"))
    voters = ["nb.voter1", "nb.voter2", "nb.voter3"]

    def cast(user: str) -> tuple[str, bool]:
        attempt = Api(api.base)
        answer = attempt.call(user, "POST", path, ballot)
        refused = [text for text in attempt.failures if "HTTP 409" not in text]
        api.failures.extend(refused)
        return user, "receipt" in answer

    with ThreadPoolExecutor(12) as pool:
        results = list(pool.map(cast, voters * 8))
    api.expect("one ballot of each voter", sorted(user for user, accepted in results if accepted), voters)
    close(api, election_id)


def secret(api: Api) -> None:
    election_id = opened(api, "Secret ballot", secrecy="secret")
    path = f"{BOX}/elections/{election_id}"
    form = api.call("nb.voter1", "GET", f"{path}/ballot-form")
    api.expect("the voter is told", form.get("secret"), True)
    receipt = api.call("nb.voter1", "POST", f"{path}/ballots", fill(form))
    after = api.call("nb.voter1", "GET", f"{path}/ballot-form")
    api.expect("only the day is kept", sorted(after.get("participation", {})), ["cast_on", "election_id", "receipt"])
    api.expect("the receipt", after["participation"]["receipt"], receipt.get("receipt"))
    api.expect("no answers, not even for the voter", after.get("own_choices"), None)
    close(api, election_id)
    for user in ("nb.voter1", "nb.manager", "nb.admin", "platform.admin"):
        for internal in ("sealed-ballots", "counts"):
            answer = Api(api.base)
            answer.call(user, "GET", f"{path}/{internal}")
            refused = any(f"HTTP {status}" in text for text in answer.failures for status in (403, 404))
            api.expect(f"{user} cannot read {internal}", refused, True)


def checks(base: str) -> list[str]:
    api = Api(base)
    for part in (voting, eligibility, race, secret):
        before = len(api.failures)
        part(api)
        api.failures[before:] = [f"{part.__name__}: {text}" for text in api.failures[before:]]
    return api.failures
