"""Product Admin checks of the server started with config/e2e.yaml (PLAN phase 7).

Every gear's resources are listed for the product roles and for nobody else; support reads
and the administrator edits, with a reason and an audit record; what must stay with the
organization is in no answer. Runs after the other checks and looks at what they left.
"""
from __future__ import annotations

import datetime
import json
import uuid

from ballots import opened
from elections import ELECTIONS, election
from identity import NORTH, SOUTH, Api
from results import cast, eventually

ADMIN = "/product-admin/v1"
TYPE = "gts.vh.votehub.admin."
REASON = "Asked for by the customer, ticket 4711"
TYPES = {"election", "ballot_counter", "result", "webhook_endpoint", "delivery", "account_plan", "audit_record"}
# Fields no answer may have (product-administration.md §3.5).
PRIVATE = {"questions", "options", "choices", "voter_id", "voters", "recipient_id", "credential_ref", "secret",
           "body", "tally", "history"}


def path(kind: str, resource_id: str = "") -> str:
    return f"{ADMIN}/resources/{TYPE}{kind}.v1~" + (f"/{resource_id}" if resource_id else "")


def edit(api: Api, kind: str, resource_id: str, patch: dict, user: str = "platform.admin", want: int = 200,
         key: str | None = None, version: int | None = None, reason: str = REASON) -> dict:
    if version is None:
        version = api.call("platform.admin", "GET", path(kind, resource_id)).get("version", 0)
    body = {"patch": patch, "reason": reason, "version": version, "idempotency_key": key or str(uuid.uuid4())}
    return api.call(user, "PATCH", path(kind, resource_id), body, want=want)


def audit_of(api: Api, resource_id: str) -> list[dict]:
    query = f"$filter=target_id%20eq%20{resource_id}"
    return api.call("support", "GET", f"{ADMIN}/audit?{query}").get("items", [])


def keys(value) -> set[str]:
    if isinstance(value, dict):
        return set(value).union(*map(keys, value.values()))
    return set().union(*map(keys, value)) if isinstance(value, list) else set()


def registry(api: Api) -> None:
    types = api.call("support", "GET", f"{ADMIN}/resources").get("types", [])
    api.expect("the types of all gears", {t["type_id"].removeprefix(TYPE).removesuffix(".v1~") for t in types}, TYPES)
    for user in ("nb.admin", "nb.voter1"):
        for of in ("/resources", "/overview", "/audit"):
            api.call(user, "GET", f"{ADMIN}{of}", want=403)
        api.call(user, "GET", path("election"), want=403)
    # The product roles have no way into the organizations' own API.
    api.call("platform.admin", "GET", ELECTIONS, want=403)


def nothing_private(api: Api) -> None:
    for kind in sorted(TYPES):
        items = api.call("support", "GET", f"{path(kind)}?limit=100").get("items", [])
        api.expect(f"some {kind}", bool(items), True)
        api.expect(f"private fields of {kind}", keys([i["data"] for i in items]) & PRIVATE, set())
        if items:
            one = api.call("support", "GET", path(kind, items[0]["id"]))
            api.expect(f"one {kind}", (one["id"], keys(one["data"]) & PRIVATE), (items[0]["id"], set()))


def titles(api: Api) -> None:
    title = f"Counsil {uuid.uuid4().hex[:6]}"
    election_id = api.call("sg.admin", "POST", ELECTIONS, election(title, eligible_groups=[])).get("id")
    found = api.call("support", "GET", f"{path('election')}?q={title.lower().replace(' ', '%20')}").get("items", [])
    api.expect("the election of a self-managed organization",
               [(i["id"], i["owner_tenant_id"]) for i in found], [(election_id, SOUTH)])
    edit(api, "election", election_id, {"title": "Mine"}, user="support", want=403)
    edit(api, "election", election_id, {"title": "Mine"}, user="sg.admin", want=403)
    edit(api, "election", election_id, {"title": "Mine"}, reason="typo", want=400)
    edit(api, "election", election_id, {"status": "released"}, want=400)
    api.expect("no audit without a change", audit_of(api, election_id), [])

    key, version = str(uuid.uuid4()), found[0]["version"] if found else 0
    done = edit(api, "election", election_id, {"title": "Council"}, key=key, version=version)
    change = [{"field": "title", "before": title, "after": "Council"}]
    api.expect("the change", done.get("changes"), change)
    again = edit(api, "election", election_id, {"title": "Council"}, key=key, version=version)
    api.expect("the same change again", again, done)
    api.expect("the organization sees it", api.call("sg.admin", "GET", f"{ELECTIONS}/{election_id}").get("title"), "Council")
    edit(api, "election", election_id, {"title": "Late"}, version=version, want=409)
    records = audit_of(api, election_id)
    api.expect("the audit", [(r["outcome"], r["target_label"], r["reason"]) for r in records],
               [("rejected", "Council", REASON), ("applied", title, REASON)])
    api.expect("before and after", records[-1:] and records[-1]["changes"], change)
    api.expect("the key is the record", records[-1:] and records[-1]["id"], key)


def plans(api: Api) -> None:
    before = api.call("nb.admin", "GET", "/licensing/v1/license")
    edit(api, "account_plan", NORTH, {"plan_id": "gold"}, want=400)
    done = edit(api, "account_plan", NORTH, {"overrides": {"voters_per_election": 4321}})
    license_now = api.call("nb.admin", "GET", "/licensing/v1/license")
    api.expect("the organization's limit", license_now["limits"]["voters_per_election"], 4321)
    api.expect("the same plan", (done.get("item", {}).get("data", {}).get("plan_id"), license_now["plan"]), (before["plan"], before["plan"]))
    edit(api, "account_plan", NORTH, {"overrides": {"voters_per_election": None}})
    after = api.call("nb.admin", "GET", "/licensing/v1/license")
    api.expect("the limit of the plan again", after["limits"], before["limits"])


def webhooks(api: Api) -> None:
    hooks = "/notifications/v1/webhooks"
    hook = api.call("sg.admin", "POST", hooks, {
        "name": "Switched off by support", "url": "http://127.0.0.1:8192/off", "secret": "a-secret-of-southgate",
        "event_types": ["gts.cf.core.events.event.v1~vh.votehub.elections.opened.v1~"],
    }, want=200)
    edit(api, "webhook_endpoint", hook.get("id"), {"enabled": False})
    api.expect("the webhook is off", api.call("sg.admin", "GET", f"{hooks}/{hook.get('id')}").get("enabled"), False)
    edit(api, "webhook_endpoint", hook.get("id"), {"url": "http://127.0.0.1:8192/mine"}, want=400)


def overview(api: Api) -> None:
    def figures() -> dict:
        return api.call("support", "GET", f"{ADMIN}/overview")

    before = figures()
    days = [day["day"] for day in before.get("ballots_per_day", [])]
    today = datetime.datetime.now(datetime.timezone.utc).date().isoformat()
    api.expect("thirty days up to today", (len(days), days[-1:]), (30, [today]))
    api.expect("tenants, users and elections", [before.get(k, 0) > 0 for k in (
        "organizations", "departments", "users", "total_elections")], [True] * 4)
    api.expect("every organization has a plan", sum(before["accounts_per_plan"].values()), before["organizations"])
    cast(api, opened(api, "Counted on the overview"), {"nb.voter1": 0})
    eventually(api, "one more ballot today",
               lambda: figures()["ballots_per_day"][-1]["count"], before["ballots_per_day"][-1]["count"] + 1)
    now = figures()
    api.expect("one more election", (now["total_elections"], now["active_elections"]),
               (before["total_elections"] + 1, before["active_elections"] + 1))


def checks(base: str) -> list[str]:
    api = Api(base)
    registry(api)
    titles(api)
    plans(api)
    webhooks(api)
    overview(api)
    nothing_private(api)
    return [f"product admin: {failure}" for failure in api.failures]
