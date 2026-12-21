"""Election Manager checks of the server started with config/e2e.yaml (PLAN phase 7).

Through the public REST API: drafts, validation, the licence, the lifecycle by hand and by
the clock, the eligibility snapshot, tenant isolation and what voters see. Opening an
election also proves that the event outbox reaches the broker's topics: without it no
transition is accepted.
"""
from __future__ import annotations

import time
import uuid
from datetime import datetime, timedelta, timezone

from identity import ENGINEERING, NORTH, SOUTH, Api

STUDENTS = "67726f75-7000-4000-8000-000000000001"
STAFF = "67726f75-7000-4000-8000-000000000003"
SOUTH_MEMBERS = "67726f75-7000-4000-8000-000000000011"
METHOD = "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods."
ELECTIONS = "/elections/v1/elections"


def at(**delta) -> str:
    return (datetime.now(timezone.utc) + timedelta(**delta)).isoformat()


def election(title: str, **changes) -> dict:
    return {
        "title": title, "secrecy": "open", "opens_at": at(hours=1), "closes_at": at(days=2),
        "quorum": {"kind": "percent", "value": 20}, "results_visibility": "after_release",
        "eligible_groups": [{"group_id": STUDENTS, "include_subgroups": True}],
        "questions": [
            {"title": "Who?", "method_type": f"{METHOD}single_choice.v1", "method_config": {},
             "options": [{"label": "Ada"}, {"label": "Grace"}]},
            {"title": "How?", "method_type": f"{METHOD}rating.v1",
             "method_config": {"scale_min": 1, "scale_max": 5}, "options": [{"label": "Food"}]},
        ],
    } | changes


def wait_for(api: Api, user: str, path: str, status: str) -> dict:
    found: dict = {}
    for _ in range(40):
        found = api.call(user, "GET", path)
        if found.get("status") == status:
            return found
        time.sleep(0.25)
    api.failures.append(f"{path}: {found.get('status')!r} after 10 s, want {status!r}")
    return found


def drafts(api: Api) -> None:
    created = api.call("nb.manager", "POST", ELECTIONS, election("Student council"))
    path = f"{ELECTIONS}/{created.get('id')}"
    api.expect("a draft of the manager's tenant", (created.get("status"), created.get("owner_tenant_id")),
               ("draft", NORTH))
    changed = api.call("nb.manager", "PATCH", path, {"title": "Council", "questions": []})
    api.expect("the change", (changed.get("title"), changed.get("questions")), ("Council", []))
    refused = api.call("nb.manager", "POST", f"{path}:schedule", want=400)
    api.expect("what is missing", "questions" in str(refused), True)
    api.call("nb.manager", "PATCH", path, {"eligible_groups": [{"group_id": SOUTH_MEMBERS}]}, want=400)
    api.call("nb.manager", "POST", ELECTIONS, election("Backwards", closes_at=at(minutes=1)), want=400)
    api.call("nb.voter1", "POST", ELECTIONS, election("Mine"), want=403)
    api.call("nb.voter1", "GET", path, want=403)
    api.call("sg.admin", "GET", path, want=404)
    api.call("nb.manager", "POST", ELECTIONS, election("Theirs", owner_tenant_id=SOUTH), want=403)
    api.call("nb.manager", "DELETE", path)
    api.call("nb.manager", "GET", path, want=404)
    faculty = api.call("nb.admin", "POST", ELECTIONS, election("Faculty", owner_tenant_id=ENGINEERING,
                                                                eligible_groups=[]))
    api.expect("an election of a faculty", faculty.get("owner_tenant_id"), ENGINEERING)
    upwards = {"eligible_groups": [{"group_id": STUDENTS}]}
    api.call("nb.admin", "PATCH", f"{ELECTIONS}/{faculty.get('id')}", upwards, want=400)
    api.call("nb.admin", "DELETE", f"{ELECTIONS}/{faculty.get('id')}")


def lifecycle(api: Api) -> None:
    used = api.call("nb.admin", "GET", "/licensing/v1/license").get("usage", {}).get("active_elections")
    path = f"{ELECTIONS}/{api.call('nb.manager', 'POST', ELECTIONS, election('Lifecycle')).get('id')}"
    before = api.call("nb.manager", "GET", f"{path}/eligibility?members=true")
    api.expect("students are counted before the opening", (before.get("frozen"), before.get("eligible_count", 0) > 0),
               (False, True))
    scheduled = api.call("nb.manager", "POST", f"{path}:schedule")
    api.expect("the plan's voter limit", (scheduled.get("status"), scheduled.get("voter_limit")), ("scheduled", 10000))
    usage = api.call("nb.admin", "GET", "/licensing/v1/license").get("usage", {}).get("active_elections")
    api.expect("a scheduled election is active", usage, used + 1)
    api.call("nb.manager", "POST", f"{path}:unschedule")
    api.call("nb.manager", "POST", f"{path}:open")
    after = api.call("nb.manager", "GET", f"{path}/eligibility?members=true")
    api.expect("the snapshot", (after.get("frozen"), after.get("voters")), (True, before.get("voters")))
    api.call("nb.manager", "PATCH", path, {"questions": []}, want=400)
    api.call("nb.manager", "PATCH", path, {"closes_at": at(days=9)})
    mine = api.call("nb.voter1", "GET", "/elections/v1/me/elections")
    api.expect("the voter finds it", "Lifecycle" in [e["title"] for e in mine.get("items", [])], True)
    other = api.call("sg.admin", "GET", "/elections/v1/elections")
    api.expect("another organization does not", [e for e in other.get("items", []) if e["title"] == "Lifecycle"], [])
    api.call("nb.manager", "POST", f"{path}:release", want=400)
    closed = api.call("nb.manager", "POST", f"{path}:close")
    api.expect("closed", closed.get("status"), "closed")
    usage = api.call("nb.admin", "GET", "/licensing/v1/license").get("usage", {}).get("active_elections")
    api.expect("a closed election is not active", usage, used)
    api.call("nb.manager", "POST", f"{path}:release", want=400)


def clock(api: Api) -> None:
    timed = election("Lightning poll", opens_at=at(seconds=2), closes_at=at(seconds=5))
    path = f"{ELECTIONS}/{api.call('nb.manager', 'POST', ELECTIONS, timed).get('id')}"
    api.call("nb.manager", "POST", f"{path}:schedule")
    opened = wait_for(api, "nb.manager", path, "open")
    api.expect("the clock freezes the voters", opened.get("eligible_count", 0) > 0, True)
    wait_for(api, "nb.manager", path, "closed")


def limits(api: Api) -> None:
    """A new organization is on the free plan: one active election, open ballots."""
    before = api.call("sg.admin", "GET", "/licensing/v1/license").get("plan")
    api.call("sg.admin", "PUT", "/licensing/v1/license", {"plan": "show_of_hands"})
    own = {"eligible_groups": [{"group_id": SOUTH_MEMBERS, "include_subgroups": True}]}
    secret = api.call("sg.admin", "POST", ELECTIONS, election("Secret", secrecy="secret", **own))
    api.call("sg.admin", "POST", f"{ELECTIONS}/{secret.get('id')}:schedule", want=400)
    first = api.call("sg.admin", "POST", ELECTIONS, election("First", **own)).get("id")
    second = api.call("sg.admin", "POST", ELECTIONS, election("Second", **own)).get("id")
    api.call("sg.admin", "POST", f"{ELECTIONS}/{first}:schedule")
    refused = api.call("sg.admin", "POST", f"{ELECTIONS}/{second}:schedule", want=429)
    api.expect("the refusal names the limit", "active_elections" in str(refused), True)
    for election_id in (first,):
        api.call("sg.admin", "POST", f"{ELECTIONS}/{election_id}:unschedule")
    for election_id in (first, second, secret.get("id")):
        api.call("sg.admin", "DELETE", f"{ELECTIONS}/{election_id}")
    api.call("sg.admin", "PUT", "/licensing/v1/license", {"plan": before})


def lists(api: Api) -> None:
    tag = uuid.uuid4().hex[:8]
    ids = [api.call("nb.manager", "POST", ELECTIONS, election(f"{tag} {n}")).get("id") for n in range(3)]
    query = f"%24filter=startswith(title%2C%27{tag}%27)"
    first = api.call("nb.manager", "GET", f"{ELECTIONS}?{query}&%24orderby=title%20asc&limit=2")
    titles = [e["title"] for e in first.get("items", [])]
    rest = api.call("nb.manager", "GET", f"{ELECTIONS}?{query}&limit=2&cursor={first.get('next_cursor')}")
    api.expect("two pages in order", titles + [e["title"] for e in rest.get("items", [])],
               [f"{tag} {n}" for n in range(3)])
    api.call("nb.manager", "GET", f"{ELECTIONS}?%24filter=nonsense%20eq%201", want=400)
    for election_id in ids:
        api.call("nb.manager", "DELETE", f"{ELECTIONS}/{election_id}")


def checks(base: str) -> list[str]:
    api = Api(base)
    for part in (drafts, lifecycle, clock, limits, lists):
        before = len(api.failures)
        part(api)
        api.failures[before:] = [f"{part.__name__}: {text}" for text in api.failures[before:]]
    return api.failures
