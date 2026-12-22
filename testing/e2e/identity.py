"""Identity and access checks of the server started with config/e2e.yaml (PLAN phase 6).

They sign in with the fixed tokens of the demo users (`dev-<username>`) and go through the
public REST API only: tenant isolation, inherited and group roles, user, group and
sub-tenant administration, sign-up, invitation and plan changes. Sign-in through Keycloak
is covered by the browser suite against the launcher.
"""
from __future__ import annotations

import contextlib
import copy
import http.server
import json
import threading
import urllib.error
import urllib.request
import uuid

ROOT = "00000000-df51-5b42-9538-d2b56b7ee953"
NORTH = "6e6f7274-6862-4000-8000-000000000001"
ENGINEERING = "6e6f7274-6862-4000-8000-000000000002"
SCIENCES = "6e6f7274-6862-4000-8000-000000000003"
SOUTH = "736f7574-6867-4000-8000-000000000001"
DEPARTMENT = "gts.cf.core.am.tenant_type.v1~vh.votehub.admin.department.v1~"
USER_GROUP = "gts.cf.core.rg.group.v1~cf.core.am.user_group.v1~"
USER = "gts.cf.core.am.user.v1~"
# config/e2e.yaml asks this address for the members of GitHub organizations.
GITHUB = ("127.0.0.1", 8191)
GITHUB_TOKEN = "token-of-the-api-test"


class Api:
    """Calls the API as one demo user and records what is not as expected."""

    def __init__(self, base: str):
        self.base = base
        self.failures: list[str] = []

    def probe(self) -> Api:
        """The same sign-ins, with failures of its own: for what may fail at first."""
        probe = copy.copy(self)
        probe.failures = []
        return probe

    def token(self, user: str) -> str:
        """The bearer token of a demo user; signin.KeycloakApi signs in for it."""
        return f"dev-{user}"

    def call(self, user: str | None, method: str, path: str, body=None, want: int = 200):
        request = urllib.request.Request(f"{self.base}/cf{path}", method=method)  # noqa: S310
        if user:
            request.add_header("authorization", f"Bearer {self.token(user)}")
        data = None
        if body is not None:
            data = json.dumps(body).encode()
            request.add_header("content-type", "application/json")
        try:
            with urllib.request.urlopen(request, data, timeout=10) as response:  # noqa: S310
                status, text = response.status, response.read().decode()
        except urllib.error.HTTPError as err:
            status, text = err.code, err.read().decode()
        if status != want:
            self.failures.append(f"{user or 'anonymous'} {method} {path}: HTTP {status}, want {want}: {text[:300]}")
        try:
            return json.loads(text) if text else {}
        except json.JSONDecodeError:
            return {}

    def expect(self, what: str, actual, wanted) -> None:
        if actual != wanted:
            self.failures.append(f"{what}: got {actual!r}, want {wanted!r}")


def names(page: dict, key: str = "name") -> set[str]:
    return {item[key] for item in page.get("items", [])}


def roles_at(access: dict, tenant: str) -> list[str]:
    return next((t["roles"] for t in access.get("tenants", []) if t["tenant_id"] == tenant), [])


def sign_in(api: Api) -> None:
    api.call(None, "GET", "/access/v1/me", want=401)
    api.call("nobody", "GET", "/access/v1/me", want=401)
    api.call(None, "GET", f"/account-management/v1/tenants/{NORTH}", want=401)


def roles(api: Api) -> None:
    admin = api.call("nb.admin", "GET", "/access/v1/me")
    api.expect("roles reach the faculties", "tenant_admin" in roles_at(admin, SCIENCES), True)
    api.expect("roles stay in the organization", roles_at(admin, SOUTH), [])
    voter = api.call("nb.voter1", "GET", "/access/v1/me")
    api.expect("a parent group's role reaches the member", roles_at(voter, NORTH), ["voter"])
    api.expect("own groups and their parents", {g["name"] for g in voter.get("groups", [])},
               {"Students", "First-year students"})
    manager = api.call("nb.manager", "GET", "/access/v1/me")
    api.expect("group roles add up", roles_at(manager, NORTH), ["election_manager", "voter"])
    product = api.call("platform.admin", "GET", "/access/v1/me")
    api.expect("the product admin", roles_at(product, ROOT), ["product_admin"])


def isolation(api: Api) -> None:
    for user, tenant in (("nb.admin", SOUTH), ("sg.admin", NORTH), ("nb.eng.admin", SCIENCES)):
        api.call(user, "GET", f"/account-management/v1/tenants/{tenant}/users", want=403)
        api.call(user, "POST", "/access/v1/role-assignments", {
            "tenant_id": tenant, "role": "voter", "principal_kind": "user",
            "principal_id": str(uuid.uuid4()),
        }, want=403)
    api.call("nb.voter1", "GET", f"/account-management/v1/tenants/{NORTH}/users", want=403)
    api.call("nb.voter1", "GET", "/access/v1/role-assignments", want=403)
    south = api.call("sg.admin", "GET", "/resource-group/v1/groups")
    api.expect("groups of the own organization only", names(south), {"Members"})
    # The product administrator sees every organization and the users, and changes nothing.
    page = api.call("platform.admin", "GET", f"/account-management/v1/tenants/{ROOT}/children")
    api.expect("product admin sees both", {"Northbridge University", "Southgate University"} <= names(page), True)
    api.call("platform.admin", "GET", f"/account-management/v1/tenants/{ENGINEERING}/users")
    api.call("platform.admin", "GET", "/access/v1/role-assignments")
    api.call("platform.admin", "POST", "/access/v1/role-assignments", {
        "tenant_id": NORTH, "role": "voter", "principal_kind": "user", "principal_id": str(uuid.uuid4()),
    }, want=403)
    api.call("platform.admin", "GET", "/elections/v1/elections", want=403)


def administration(api: Api) -> None:
    created = api.call("nb.admin", "POST", "/account-management/v1/tenants", {
        "name": "Faculty of Law", "parent_id": NORTH, "tenant_type": DEPARTMENT, "self_managed": False,
    }, want=201)
    faculty = created.get("id", "")
    page = api.call("nb.admin", "GET", f"/account-management/v1/tenants/{NORTH}/children")
    api.expect("the new faculty is listed", "Faculty of Law" in names(page), True)

    invited = api.call("nb.admin", "POST", "/onboarding/v1/invitations", {
        "tenant_id": faculty, "email": "Lena.Law@northbridge.example", "first_name": "Lena",
        "last_name": "Law", "roles": ["election_manager"],
    })
    user = invited.get("user_id", "")
    api.expect("the address is normalized", invited.get("email"), "lena.law@northbridge.example")
    page = api.call("nb.admin", "GET", f"/account-management/v1/tenants/{faculty}/users")
    api.expect("the invited user is listed", names(page, "id"), {user})
    api.call("nb.voter1", "POST", "/onboarding/v1/invitations", {
        "tenant_id": NORTH, "email": "x@northbridge.example", "first_name": "X", "last_name": "Y",
    }, want=403)
    api.call("nb.admin", "POST", "/onboarding/v1/invitations", {
        "tenant_id": faculty, "email": "x@northbridge.example", "first_name": "X", "last_name": "Y",
        "roles": ["product_admin"],
    }, want=400)

    group = api.call("nb.admin", "POST", "/resource-group/v1/groups",
                     {"type": USER_GROUP, "name": "Law students"}, want=201).get("id", "")
    nested = api.call("nb.admin", "POST", "/resource-group/v1/groups",
                      {"type": USER_GROUP, "name": "Moot court", "parent_id": group}, want=201).get("id", "")
    api.call("nb.admin", "POST", f"/resource-group/v1/memberships/{nested}/{USER}/{user}", want=201)
    assignment = api.call("nb.admin", "POST", "/access/v1/role-assignments", {
        "tenant_id": faculty, "role": "voter", "principal_kind": "group", "principal_id": group,
    }, want=200)
    listed = api.call("nb.admin", "GET", f"/access/v1/role-assignments?tenant_id={faculty}")
    api.expect("assignments of the faculty", {(a["role"], a["principal_kind"]) for a in listed.get("items", [])},
               {("election_manager", "user"), ("voter", "group")})
    api.call("nb.admin", "DELETE", f"/access/v1/role-assignments/{assignment.get('id')}")
    api.call("nb.admin", "POST", "/access/v1/role-assignments", {
        "tenant_id": NORTH, "role": "product_admin", "principal_kind": "user", "principal_id": user,
    }, want=400)


class GithubStandIn(http.server.BaseHTTPRequestHandler):
    """Answers the GraphQL query of vh-onboarding with two members, on two pages."""

    def do_POST(self) -> None:  # noqa: N802
        query = json.loads(self.rfile.read(int(self.headers["content-length"])))
        known = self.headers["authorization"] == f"Bearer {GITHUB_TOKEN}"
        second = query["variables"]["after"] == "next"
        node = {"databaseId": 7, "login": "hidden-hal", "name": None, "email": ""} if second else {
            "databaseId": 6, "login": "Amy-Admin", "name": "Amy Adams", "email": "Amy.Adams@northbridge.example"}
        members = {"pageInfo": {"hasNextPage": not second, "endCursor": "next"},
                   "nodes": [node | {"organizationVerifiedDomainEmails": []}]}
        body = json.dumps({"data": {"organization": {"membersWithRole": members}}} if known else {}).encode()
        self.send_response(200 if known else 401)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_args) -> None:
        pass


@contextlib.contextmanager
def github_stand_in():
    with http.server.ThreadingHTTPServer(GITHUB, GithubStandIn) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            yield
        finally:
            server.shutdown()


def github_import(api: Api) -> None:
    imports = "/onboarding/v1/github-imports"
    source = {"tenant_id": NORTH, "organization": "octo-org", "token": GITHUB_TOKEN}
    with github_stand_in():
        api.call("nb.voter1", "POST", imports, source, want=403)
        api.call("nb.admin", "POST", imports, source | {"tenant_id": SOUTH}, want=403)
        # Never 401: the user is signed in, GitHub's token is what is wrong.
        refused = api.call("nb.admin", "POST", imports, source | {"token": "ghp-mistyped"}, want=400)
        api.expect("the token is not repeated", "ghp-mistyped" in json.dumps(refused), False)
        found = api.call("nb.admin", "POST", imports, source)
        api.expect("the members", [(m["login"], m["status"], m.get("email")) for m in found.get("members", [])],
                   [("Amy-Admin", "uninvited", "amy.adams@northbridge.example"), ("hidden-hal", "uninvited", None)])
        amy = {"login": "Amy-Admin", "email": "amy.adams@northbridge.example", "first_name": "Amy", "last_name": "Adams"}
        path = f"{imports}/{found.get('id')}/invitations"
        api.call("sg.admin", "POST", path, {"people": [amy]}, want=404)
        api.call("nb.admin", "POST", path, {"people": []}, want=400)
        sent = api.call("nb.admin", "POST", path, {"people": [amy, amy | {"login": "stranger"}], "roles": ["voter"]})
        api.expect("the outcomes", [r["status"] for r in sent.get("results", [])], ["invited", "failed"])
        found = api.call("nb.admin", "POST", imports, source)
        api.expect("the invited member is known", [m["status"] for m in found.get("members", [])], ["member", "uninvited"])


def licences(api: Api) -> None:
    catalog = api.call("nb.voter1", "GET", "/licensing/v1/catalog")
    api.expect("plans", [p["id"] for p in catalog.get("plans", [])], ["show_of_hands", "town_hall", "referendum"])
    api.call("nb.voter1", "GET", "/licensing/v1/license", want=403)
    faculty = api.call("nb.eng.admin", "GET", "/licensing/v1/license")
    api.expect("a faculty reads its organization's licence", faculty.get("account_id"), NORTH)
    api.call("nb.eng.admin", "PUT", "/licensing/v1/license", {"plan": "town_hall"}, want=403)
    changed = api.call("sg.admin", "PUT", "/licensing/v1/license", {"plan": "town_hall"})
    api.expect("the new plan", (changed.get("plan"), changed.get("limits", {}).get("voters_per_election")), ("town_hall", 200))


def sign_up(api: Api) -> None:
    signup = {"email": "founder@chess.example", "name": "Fay Founder", "organization": "Chess Club",
              "password": "a long enough one"}
    api.call(None, "POST", "/onboarding/v1/signups", signup | {"password": "short"}, want=400)
    accepted = api.call(None, "POST", "/onboarding/v1/signups", signup)
    api.expect("sign-up", accepted.get("status"), "pending_verification")
    page = api.call("platform.admin", "GET", f"/account-management/v1/tenants/{ROOT}/children")
    club = next((t for t in page.get("items", []) if t["name"] == "Chess Club"), {})
    api.expect("the organization is self-managed", club.get("self_managed"), True)
    users = api.call("platform.admin", "GET", f"/account-management/v1/tenants/{club.get('id')}/users")
    api.expect("the founder", names(users, "email"), {"founder@chess.example"})
    api.call(None, "POST", "/onboarding/v1/signups/social", {"token": "x", "organization": "Y"}, want=400)
    codes = set()
    for _ in range(6):
        probe = api.probe()
        probe.call(None, "POST", "/onboarding/v1/signups", signup | {"organization": "Again"}, want=0)
        codes.add(probe.failures[0].split("HTTP ")[1][:3])
    api.expect("an address is limited", "429" in codes, True)


def checks(base: str) -> list[str]:
    api = Api(base)
    for part in (sign_in, roles, isolation, administration, github_import, licences, sign_up):
        before = len(api.failures)
        part(api)
        api.failures[before:] = [f"{part.__name__}: {text}" for text in api.failures[before:]]
    return api.failures
