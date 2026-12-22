"""Election collections, optional questions and the demo elections of the server started
with config/e2e.yaml (PLAN phase 7).

A manager may be limited to some collections: what is outside them does not exist for this
manager, in any gear that keeps election data. An optional question may be left out of a
ballot, and the totals still match.
"""
from __future__ import annotations

import uuid

from ballots import BOX, close, fill, opened
from elections import ELECTIONS, election
from identity import NORTH, Api, names, roles_at
from results import RESULTS, cast, eventually, stage, turnout

COUNCIL = "636f6c6c-6563-4000-8000-000000000001"
CAMPUS = "636f6c6c-6563-4000-8000-000000000002"
COLLECTION = "gts.cf.core.rg.group.v1~vh.votehub.elections.collection.v1~"
GROUPS = "/resource-group/v1/groups"
ROLES = "/access/v1/role-assignments"
# A voter who is made the manager of one collection here.
LIMITED = "nb.voter3"


def demo(api: Api) -> None:
    listed = api.call("nb.manager", "GET", f"{ELECTIONS}?limit=100").get("items", [])
    stages = {e["title"]: e["status"] for e in listed}
    api.expect("the demo elections", {t: stages.get(t) for t in (
        "Student council presidency", "Library opening hours", "Staff board representative", "Engineering lab equipment")}, {
        "Student council presidency": "open", "Library opening hours": "open",
        "Staff board representative": "scheduled", "Engineering lab equipment": "draft"})
    groups = api.call("nb.admin", "GET", f"{GROUPS}?limit=100").get("items", [])
    api.expect("the demo collections", {"Student council", "Campus services", "Staff board"}
               <= {g["name"] for g in groups if g["type"] == COLLECTION}, True)


def limited_manager(api: Api) -> None:
    user = api.call(LIMITED, "GET", "/access/v1/me").get("user_id")
    role = {"tenant_id": NORTH, "role": "election_manager", "principal_kind": "user", "principal_id": user}
    api.call("nb.admin", "POST", ROLES, role | {"collection_id": str(uuid.uuid4())}, want=400)
    api.call("nb.admin", "POST", ROLES, role | {"role": "observer", "collection_id": COUNCIL}, want=400)
    inside = opened(api, "Inside", collection_group_id=COUNCIL)
    outside = opened(api, "Outside", collection_group_id=CAMPUS)
    api.call(LIMITED, "GET", f"{ELECTIONS}/{inside}", want=403)
    assigned = api.call("nb.admin", "POST", ROLES, role | {"collection_id": COUNCIL}).get("id")

    me = api.call(LIMITED, "GET", "/access/v1/me")
    api.expect("the role is reported", "election_manager" in roles_at(me, NORTH), True)
    api.expect("with its collection", [t.get("collections") for t in me["tenants"] if t["tenant_id"] == NORTH], [[COUNCIL]])
    listed = api.call(LIMITED, "GET", f"{ELECTIONS}?limit=100").get("items", [])
    api.expect("elections of the collection only", {inside} <= names({"items": listed}, "id")
               and "Library opening hours" not in names({"items": listed}, "title")
               and outside not in names({"items": listed}, "id"), True)
    api.call(LIMITED, "GET", f"{ELECTIONS}/{inside}")
    api.call(LIMITED, "PATCH", f"{ELECTIONS}/{inside}", {"description": "Changed"})
    for method, path in (("GET", ""), ("GET", "/eligibility"), ("POST", ":close"), ("DELETE", "")):
        api.call(LIMITED, method, f"{ELECTIONS}/{outside}{path}", want=404)
    api.call(LIMITED, "POST", ELECTIONS, election("Elsewhere", owner_tenant_id=NORTH, collection_group_id=CAMPUS), want=403)
    api.call(LIMITED, "POST", ELECTIONS, election("In none", owner_tenant_id=NORTH), want=403)
    own = api.call(LIMITED, "POST", ELECTIONS, election("Own", owner_tenant_id=NORTH,
                                                              collection_group_id=COUNCIL)).get("id")

    cast(api, inside, {"nb.voter1": 0})
    cast(api, outside, {"nb.voter1": 0})
    for election_id in (inside, outside):
        eventually(api, "the turnout", lambda of=election_id: turnout(api, of), 1)
    api.call(LIMITED, "GET", f"{RESULTS}/elections/{inside}/live-state")
    api.call(LIMITED, "GET", f"{RESULTS}/elections/{outside}/live-state", want=404)
    figures = api.call(LIMITED, "GET", f"{RESULTS}/turnout?limit=1000").get("items", [])
    api.expect("turnout of the collection only", (inside in names({"items": figures}, "election_id"),
                                                  outside in names({"items": figures}, "election_id")), (True, False))

    days = [sum(d["ballots"] for d in api.call(user, "GET", f"{RESULTS}/overview").get("ballots_per_day", []))
            for user in (LIMITED, "nb.manager")]
    api.expect("ballots per day of the collection only", (days[0], days[1] > 1), (1, True))

    # A collection is deleted only when it is empty.
    api.call("nb.admin", "DELETE", f"{GROUPS}/{COUNCIL}", want=400)
    api.call(LIMITED, "DELETE", f"{ELECTIONS}/{own}")
    for election_id in (inside, outside):
        close(api, election_id)
    api.call("nb.admin", "DELETE", f"{ROLES}/{assigned}")
    api.call(LIMITED, "GET", f"{ELECTIONS}/{inside}", want=403)


def default_collection(api: Api) -> None:
    created = [api.call("nb.manager", "POST", ELECTIONS, election(f"In none {n}")) for n in range(2)]
    api.expect("both in one collection", len({e.get("collection_group_id") for e in created}), 1)
    general = api.call("nb.admin", "GET", f"{GROUPS}/{created[0].get('collection_group_id')}")
    api.expect("the default collection", (general.get("name"), general.get("type")), ("General", COLLECTION))
    for one in created:
        api.call("nb.manager", "DELETE", f"{ELECTIONS}/{one.get('id')}")


def optional_question(api: Api) -> None:
    draft = election("Optional")
    draft["questions"][1]["required"] = False
    election_id = opened(api, "Optional", questions=draft["questions"])
    path = f"{BOX}/elections/{election_id}"
    form = api.call("nb.voter1", "GET", f"{path}/ballot-form")
    api.expect("the form says so", [q["required"] for q in form["questions"]], [True, False])
    ballot = fill(form)
    api.call("nb.voter1", "POST", f"{path}/ballots", {"choices": ballot["choices"][1:]}, want=400)
    api.call("nb.voter1", "POST", f"{path}/ballots", {"choices": ballot["choices"][:1]})
    api.call("nb.voter2", "POST", f"{path}/ballots", ballot)
    eventually(api, "the turnout", lambda: turnout(api, election_id), 2)
    close(api, election_id)
    eventually(api, "the totals match", lambda: stage(api, election_id), "reconciled matched")
    results = api.call("nb.manager", "GET", f"{RESULTS}/elections/{election_id}/results")
    api.expect("answers per question", [q["outcome"]["total"] for q in results["questions"]], [2, 1])


def checks(base: str) -> list[str]:
    api = Api(base)
    for part in (demo, limited_manager, default_collection, optional_question):
        before = len(api.failures)
        part(api)
        api.failures[before:] = [f"{part.__name__}: {text}" for text in api.failures[before:]]
    return api.failures
