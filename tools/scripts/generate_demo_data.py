#!/usr/bin/env python3
"""Generate config/demo-world.json: the data of `make demo-switch` and `make demo-accounts`.

It is config/demo-data.json (the demo users somebody can act as, and their elections) with
a population around it: invented colleagues and students inside the demo organizations,
further organizations of their own, elections in every state, and the ballots cast in them.
The invented users have no password, so nobody signs in as them.

Onboarding loads the file when the server starts (`onboarding.demo_data`). The tests and
`make run` keep the small config/demo-data.json.

The output depends on this script and config/demo-data.json only: edit them, then run
`make demo-data`. `--check` (part of `make ci`) fails when the file is out of date.

Usage: generate_demo_data.py [--check]
"""
from __future__ import annotations

import argparse
import json
import random
import sys
import unicodedata
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / "config" / "demo-data.json"
OUTPUT = ROOT / "config" / "demo-world.json"
WIDTH = 110

NORTHBRIDGE = "6e6f7274-6862-4000-8000-000000000001"
ENGINEERING = "6e6f7274-6862-4000-8000-000000000002"
SCIENCES = "6e6f7274-6862-4000-8000-000000000003"
SOUTHGATE = "736f7574-6867-4000-8000-000000000001"
LAW = "736f7574-6867-4000-8000-000000000002"

METHOD = "gts.cf.toolkit.plugins.plugin.v1~vh.votehub.methods.voting_method.v1~vh.votehub.methods."
SINGLE = METHOD + "single_choice.v1"
MULTIPLE = METHOD + "multiple_choice.v1"
RATING = METHOD + "rating.v1"

FIRST_NAMES = """
Abena Adrian Aisha Alma Amelia Anders Anika Anton Ayumi Beatriz Benedikt Bianca Bruno Camille
Carlos Chiara Clara Dalia Daniel Darya Diego Dina Edda Elena Elias Emeka Emil Esther Farah
Felix Fiona Freya Gael Greta Hamza Hannah Henrik Hugo Ida Imani Ingrid Isabel Ivo Jasmin Joel
Julia Kamal Karin Kenji Kofi Laila Lars Leila Leon Lina Lucia Luka Magnus Maja Malik Marta
Mateo Mei Mila Milan Mina Nadine Naomi Nils Nina Noor Oliver Omar Oskar Paula Petra Priya Rafael
Rania Rosa Ruben Samira Sanjay Selma Silas Simone Sofia Soren Stella Tariq Teresa Theo Thandi
Tomas Uma Valerie Viktor Wanda Wei Xenia Yara Yusuf Zara Zoe
""".split()

LAST_NAMES = """
Abrams Acheson Adeyemi Ahlberg Almeida Andrade Aoki Aziz Baker Banerjee Barros Bauer Bekele
Bergstrom Blanchet Bondar Brandt Calder Carvalho Castellan Chaudhry Cho Conti Costa Dahl Danso
Dlamini Dubois Eklund Engel Farouk Ferreira Fischer Fontaine Forsberg Fujita Gallo Ghosh Gomez
Grant Haddad Hansen Hartmann Hayashi Hoffmann Holloway Hussain Ibarra Iyer Jansen Jensen Kapoor
Kaya Keller Kim Kovac Kowalski Kruger Lambert Larsen Lindqvist Lopez Mahlangu Marin Marsh Mensah
Meyer Moreau Morita Mwangi Nakamura Navarro Nguyen Nilsson Novak Nwosu Ortega Osei Park Pereira
Petrov Quinn Rahman Ramos Reyes Ricci Romero Sato Schaefer Sharma Silva Sorensen Stein Sundaram
Takeda Thorne Torres Vargas Vogel Walsh Weiss Winter Yilmaz Zeman Zhou
""".split()


class Dice:
    """Repeatable choices. `random()` is the only method whose sequence Python guarantees
    to stay the same between versions."""

    def __init__(self, seed: str) -> None:
        self._next = random.Random(seed).random

    def below(self, n: int) -> int:
        return int(self._next() * n)

    def chance(self, probability: float) -> bool:
        return self._next() < probability

    def shuffled(self, items: list) -> list:
        items = list(items)
        for n in range(len(items) - 1, 0, -1):
            other = self.below(n + 1)
            items[n], items[other] = items[other], items[n]
        return items

    def weighted(self, weights: list[float]) -> int:
        point = self._next() * sum(weights)
        for n, weight in enumerate(weights):
            point -= weight
            if point < 0:
                return n
        return len(weights) - 1


def stable_id(*names: str) -> str:
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "votehub-demo/" + "/".join(names)))


def ascii_name(text: str) -> str:
    return unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()


class People:
    """Invented names; no two people of the whole population share one."""

    def __init__(self, taken: set[str]) -> None:
        self.dice = Dice("people")
        self.taken = set(taken)

    def another(self) -> tuple[str, str]:
        while True:
            first = FIRST_NAMES[self.dice.below(len(FIRST_NAMES))]
            last = LAST_NAMES[self.dice.below(len(LAST_NAMES))]
            if f"{first} {last}" not in self.taken:
                self.taken.add(f"{first} {last}")
                return first, last


class Organization:
    """One organization of the file, new or from config/demo-data.json."""

    def __init__(self, people: People, domain: str, data: dict) -> None:
        self.people = people
        self.domain = domain
        self.data = data
        self.id = data["id"]
        for part in ("groups", "users", "collections", "elections"):
            data.setdefault(part, [])
        # They cast their own ballots.
        self.demo_users = {user["username"] for user in data["users"]}

    @classmethod
    def new(cls, people: People, name: str, domain: str, plan: str) -> "Organization":
        data = {"id": stable_id(name), "name": name, "plan": plan, "departments": []}
        return cls(people, domain, data)

    def department(self, name: str) -> str:
        found = {"id": stable_id(self.data["name"], "department", name), "name": name}
        self.data["departments"].append(found)
        return found["id"]

    def group(self, name: str, parent: str | None = None, roles: tuple[str, ...] = ()) -> str:
        found = {"id": stable_id(self.data["name"], "group", name), "name": name}
        if parent:
            found["parent_id"] = parent
        if roles:
            found["roles"] = [{"role": role, "tenant_id": self.id} for role in roles]
        self.data["groups"].append(found)
        return found["id"]

    def collection(self, name: str) -> str:
        found = {"id": stable_id(self.data["name"], "collection", name), "name": name}
        self.data["collections"].append(found)
        return found["id"]

    def users(self, count: int, groups: list[str], tenant: str | None = None, roles: tuple[str, ...] = ()) -> None:
        """People who are members of the groups; `roles` are their own."""
        tenant = tenant or self.id
        for _ in range(count):
            first, last = self.people.another()
            username = f"{ascii_name(first)}.{ascii_name(last)}"
            self.data["users"].append({
                "username": username,
                "email": f"{username}@{self.domain}",
                "first_name": first,
                "last_name": last,
                "tenant_id": tenant,
                "sign_in": False,
                "roles": [{"role": role, "tenant_id": tenant} for role in roles],
                "groups": groups,
            })

    def managed_by(self, username: str | None = None) -> None:
        """Who closes and releases the elections; the newest user unless named."""
        self.data["manager"] = username or self.data["users"][-1]["username"]

    def members(self, groups: list[str]) -> list[str]:
        """Usernames in the groups and their subgroups, without the demo users."""
        reached = set(groups)
        for group in self.data["groups"]:  # parents come first
            if group.get("parent_id") in reached:
                reached.add(group["id"])
        return [user["username"] for user in self.data["users"]
                if user["username"] not in self.demo_users and reached.intersection(user["groups"])]

    def election(self, collection: str, title: str, description: str, stage: str, groups: list[str],
                 questions: list[tuple[dict, list[float]]], turnout: float = 0, *, secret: bool = False,
                 live: bool = False, closes_in_days: int = 14, opens_in_days: int = 0,
                 quorum: int | None = None, kind: str = "election") -> None:
        election = {
            "tenant_id": self.id,
            "collection_id": collection,
            "title": title,
            "description": description,
            "stage": stage,
            "kind": kind,
            "secrecy": "secret" if secret else "open",
            "results_visibility": "live" if live else "after_release",
            "closes_in_hours": closes_in_days * 24,
            "groups": groups,
            "questions": [question for question, _ in questions],
        }
        if opens_in_days:
            election["opens_in_hours"] = opens_in_days * 24
        if quorum:
            election["quorum_percent"] = quorum
        self.data["elections"].append(election)
        if turnout:
            self.vote(title, turnout, [weights for _, weights in questions])

    def vote(self, title: str, turnout: float, weights: list[list[float]]) -> None:
        """Ballots of a share of the invented voters. The weights of a question say how
        popular its options are; for a rating, the usual score of each option."""
        election = next(e for e in self.data["elections"] if e["title"] == title)
        dice = Dice(f"{self.data['name']}/{title}")
        voters = dice.shuffled(self.members(election["groups"]))
        voters = voters[:round(len(voters) * turnout)]
        election["ballots"] = [
            {"voter": voter,
             "answers": [answer(dice, q, w) for q, w in zip(election["questions"], weights)]}
            for voter in voters
        ]


def answer(dice: Dice, question: dict, weights: list[float]) -> list[int]:
    """Positions of the chosen options, or the score of every option of a rating; an
    optional question may stay without an answer."""
    if len(weights) != len(question["options"]):
        raise ValueError(f"{question['title']}: one weight per option")
    if not question.get("required", True) and dice.chance(0.2):
        return []
    config = question.get("method_config", {})
    if question["method_type"] == RATING:
        low, high = config["scale_min"], config["scale_max"]
        noise = [-1, -1, 0, 0, 0, 1, 1]
        return [min(high, max(low, round(usual) + noise[dice.below(len(noise))])) for usual in weights]
    if question["method_type"] == SINGLE:
        return [dice.weighted(weights)]
    left = list(weights)
    chosen = []
    least, most = config["min_choices"], config["max_choices"]
    for _ in range(least + dice.below(most - least + 1)):
        option = dice.weighted(left)
        left[option] = 0
        chosen.append(option)
    return sorted(chosen)


def options(labels: dict[str, float]) -> tuple[list[dict], list[float]]:
    return [{"label": label} for label in labels], list(labels.values())


def one(title: str, labels: dict[str, float]) -> tuple[dict, list[float]]:
    found, weights = options(labels)
    return {"title": title, "method_type": SINGLE, "options": found}, weights


def several(title: str, most: int, labels: dict[str, float], required: bool = True) -> tuple[dict, list[float]]:
    found, weights = options(labels)
    question = {"title": title, "method_type": MULTIPLE,
                "method_config": {"min_choices": 1, "max_choices": most}, "options": found}
    if not required:
        question["required"] = False
    return question, weights


def rate(title: str, labels: dict[str, float]) -> tuple[dict, list[float]]:
    found, weights = options(labels)
    return {"title": title, "method_type": RATING,
            "method_config": {"scale_min": 1, "scale_max": 5}, "options": found}, weights


YES_NO = {"Yes": 5, "No": 3, "Abstain": 1}


def by_name(items: list[dict], name: str) -> str:
    return next(item["id"] for item in items if item["name"] == name)


def northbridge(org: Organization) -> None:
    """The demo users' own university. Its plan allows ten active elections; four stay
    free for the elections made in the demo."""
    org.managed_by("nb.manager")
    groups, collections = org.data["groups"], org.data["collections"]
    students, staff = by_name(groups, "Students"), by_name(groups, "Staff")
    first_year = by_name(groups, "First-year students")
    council, campus, board = (by_name(collections, name)
                              for name in ("Student council", "Campus services", "Staff board"))
    graduates = org.group("Graduate students", students)
    teaching = org.group("Teaching staff", staff)
    library = org.group("Library staff", staff)
    academic = org.collection("Academic affairs")

    org.users(16, [first_year], ENGINEERING)
    org.users(10, [students], ENGINEERING)
    org.users(5, [graduates], ENGINEERING)
    org.users(9, [first_year], SCIENCES)
    org.users(10, [students], SCIENCES)
    org.users(6, [graduates], SCIENCES)
    org.users(1, [teaching], SCIENCES, ("tenant_admin",))
    org.users(6, [teaching], ENGINEERING)
    org.users(5, [teaching], SCIENCES)
    org.users(4, [library])
    org.users(6, [staff])

    org.vote("Student council presidency", 0.46, [[5, 4, 3], [5, 4, 3, 2]])
    org.vote("Library opening hours", 0.38, [[4, 3, 5]])
    org.election(campus, "Cafeteria menu survey",
                 "Tell the kitchen what to cook next term. Results are live.", "open", [students, staff],
                 [several("Which cuisines should we serve more often?", 3,
                          {"Mediterranean": 5, "Indian": 5, "East Asian": 4, "Mexican": 3, "Local classics": 2}),
                  rate("How satisfied are you with the cafeteria?", {"Taste": 3, "Price": 2, "Waiting time": 2})],
                 0.52, live=True, closes_in_days=10, kind="survey")
    org.election(academic, "Exam timetable",
                 "Two models for the summer exams. The examination board follows the result.", "open", [students],
                 [one("Which timetable do you prefer?",
                      {"Two weeks, one exam a day": 5, "Three weeks with free days": 6, "No preference": 1})],
                 0.33, closes_in_days=21, quorum=25, kind="poll")
    org.election(academic, "Teaching award",
                 "One lecturer receives the award at the summer ceremony.", "open", [students],
                 [one("Who deserves this year's teaching award?",
                      {"Dr. Ingrid Solberg": 4, "Prof. Tomas Havel": 3, "Dr. Chidi Amadi": 5, "Dr. Lucia Ferrante": 3})],
                 0.41, secret=True, closes_in_days=6)
    org.election(council, "Student budget allocation",
                 "The voting has ended; the results wait for their release.", "closed", [students],
                 [several("Which projects should the council fund?", 2,
                          {"Repair workshop": 4, "Open-air cinema": 5, "Textbook exchange": 3, "Community garden": 3})],
                 0.57, secret=True, quorum=30)
    org.election(campus, "Bicycle parking",
                 "Where the new covered stands are built.", "released", [students, staff],
                 [one("Where should the new stands go?",
                      {"Main library": 6, "Engineering building": 4, "Sports hall": 2, "Train station gate": 3})],
                 0.49, kind="poll")
    org.election(council, "Orientation week feedback",
                 "How the first week went, for the team that plans the next one.", "released", [first_year],
                 [rate("How did you like each part?",
                       {"Campus tour": 4, "Welcome party": 5, "Study skills workshop": 3, "City rally": 4}),
                  several("What was missing?", 2,
                          {"More time to meet people": 4, "Help with housing": 5, "Information in English": 2},
                          required=False)],
                 0.76, kind="survey")
    org.election(council, "Autumn council presidency",
                 "The election before this one.", "released", [students],
                 [one("Who should be president?", {"Ravi Menon": 5, "Clara Lindgren": 6, "Samuel Osborne": 2})],
                 0.61, secret=True, quorum=30)
    org.election(board, "Remote work policy",
                 "The staff board asks before it negotiates.", "released", [staff],
                 [one("How many days a week should staff be able to work from home?",
                      {"One": 1, "Two": 4, "Three": 5, "No fixed limit": 2})],
                 0.71, kind="poll")
    org.election(board, "Parking permit fees",
                 "Too few took part: the quorum was missed.", "released", [staff],
                 [one("Should the fee depend on income?", YES_NO)], 0.24, quorum=50)


def southgate(org: Organization) -> None:
    """The smallest plan: 25 voters, no secret ballots and one active election, which
    stays free for the demo user."""
    org.managed_by("sg.admin")
    members = by_name(org.data["groups"], "Members")
    general = org.collection("Student life")
    org.users(11, [members], LAW)
    org.users(7, [members])
    org.election(general, "Moot court topic",
                 "The topic of the spring competition.", "released", [members],
                 [one("Which case should we argue?",
                      {"Platform liability": 5, "Climate litigation": 6, "Art restitution": 2})], 0.78, kind="poll")
    org.election(general, "Reading room rules",
                 "The voting has ended; the results wait for their release.", "closed", [members],
                 [several("What should be allowed in the reading room?", 3,
                          {"Drinks in closed bottles": 6, "Quiet group work": 3, "Phone calls": 1, "Laptops": 6})],
                 0.61, kind="poll")
    org.election(general, "Summer trip", "Still being written.", "draft", [members],
                 [one("Where should we go?", {"The Hague": 1, "Strasbourg": 1, "Luxembourg": 1})], kind="poll")


def housing(people: People) -> Organization:
    org = Organization.new(people, "Lakeside Housing Cooperative", "lakeside-housing.example", "town_hall")
    residents = org.group("Residents", roles=("voter",))
    towers = [org.group(name, residents) for name in ("North building", "South building")]
    office = org.group("Office", roles=("election_manager",))
    org.users(1, [office], roles=("tenant_admin",))
    org.users(1, [office])
    org.managed_by()
    org.users(13, [towers[0]])
    org.users(12, [towers[1]])
    house = org.collection("House meetings")
    org.election(house, "Annual renovation plan", "What the reserve fund pays for next year.", "open", [residents],
                 [several("Which works come first?", 2,
                          {"Roof insulation": 5, "Lift modernization": 4, "Solar panels": 5, "New bicycle cellar": 2})],
                 0.6, closes_in_days=20, quorum=50)
    org.election(house, "Board of directors", "Three-year term.", "released", [residents],
                 [one("Who should chair the board?", {"Edith Marlowe": 6, "Pavel Dvorak": 4})],
                 0.84, secret=True, quorum=50)
    org.election(house, "Quiet hours", "Applies to both buildings.", "released", [residents],
                 [one("When should quiet hours start?", {"21:00": 2, "22:00": 7, "23:00": 3})], 0.68, kind="poll")
    org.election(house, "Garden redesign", "Only the south building has a garden.", "scheduled", [towers[1]],
                 [rate("How do you like each design?", {"Wildflower meadow": 4, "Playground": 3, "Vegetable beds": 4})],
                 opens_in_days=5, closes_in_days=19, kind="poll")
    return org


def medical(people: People) -> Organization:
    org = Organization.new(people, "Harborview Medical Association", "harborview-medical.example", "referendum")
    chapters = {name: org.department(name) for name in ("Surgery Chapter", "Family Medicine Chapter")}
    members = org.group("Members", roles=("voter",))
    office = org.group("Secretariat", roles=("election_manager", "voter"))
    org.users(1, [office], roles=("tenant_admin",))
    org.users(2, [office])
    org.managed_by()
    org.users(12, [members], chapters["Surgery Chapter"])
    org.users(16, [members], chapters["Family Medicine Chapter"])
    governance, congress = org.collection("Governance"), org.collection("Annual congress")
    org.election(governance, "President of the association", "Two-year term; the vote is secret.", "open", [members],
                 [one("Who should lead the association?",
                      {"Dr. Miriam Castellanos": 5, "Dr. Johan Ekstrom": 5, "Dr. Neha Raghavan": 6})],
                 0.54, secret=True, closes_in_days=12, quorum=40)
    org.election(congress, "Congress programme", "Rate the proposed tracks.", "open", [members, office],
                 [rate("How interesting is each track?",
                       {"Telemedicine": 4, "Rural care": 3, "Medical ethics": 4, "Practice management": 2})],
                 0.45, live=True, closes_in_days=25, kind="survey")
    org.election(governance, "Membership fee", "Adjustment for the next two years.", "released", [members],
                 [one("Do you accept a fee increase of 3 percent?", YES_NO)], 0.72, quorum=40)
    org.election(congress, "Congress city", "The voting has ended.", "closed", [members],
                 [one("Where should we meet next year?", {"Lisbon": 6, "Tallinn": 4, "Ljubljana": 4})], 0.64, kind="poll")
    return org


def software(people: People) -> Organization:
    org = Organization.new(people, "Lantern Software Foundation", "lantern-foundation.example", "town_hall")
    contributors = org.group("Contributors", roles=("voter",))
    maintainers = org.group("Maintainers", contributors, ("election_manager",))
    org.users(1, [maintainers], roles=("tenant_admin",))
    org.users(5, [maintainers])
    org.managed_by()
    org.users(14, [contributors])
    council, technical = org.collection("Council"), org.collection("Technical decisions")
    org.election(technical, "Release cadence", "Maintainers follow the result.", "open", [contributors],
                 [one("How often should we release?", {"Every 6 weeks": 6, "Quarterly": 5, "Twice a year": 2})],
                 0.7, live=True, closes_in_days=15, kind="poll")
    org.election(council, "Technical council seats", "Two seats.", "released", [contributors],
                 [several("Who should join the council?", 2,
                          {"Astrid Holm": 5, "Dewi Pranata": 4, "Goran Ilic": 3, "Noemi Barta": 4})], 0.8, secret=True)
    org.election(technical, "Conference hoodie colour", "The important questions.", "released", [contributors],
                 [one("Which colour?", {"Midnight blue": 5, "Lantern yellow": 6, "Forest green": 3})], 0.9, kind="poll")
    return org


def architects(people: People) -> Organization:
    org = Organization.new(people, "Cedar & Stone Architects", "cedar-stone.example", "show_of_hands")
    team = org.group("Everyone", roles=("voter",))
    org.users(1, [team], roles=("tenant_admin", "election_manager"))
    org.managed_by()
    org.users(9, [team])
    office = org.collection("Office")
    org.election(office, "Team retreat", "Three days in June.", "open", [team],
                 [one("Where should we go?", {"Mountain cabin": 4, "Seaside town": 5, "City trip": 2})],
                 0.6, live=True, closes_in_days=9, kind="poll")
    org.election(office, "Coffee supplier", "We tried all three for a week.", "released", [team],
                 [rate("How was the coffee?", {"Red Kettle": 4, "Harbour Roast": 3, "Bean Union": 2})], 0.9, kind="survey")
    return org


def generate() -> str:
    data = json.loads(BASE.read_text(encoding="utf-8"))
    known = [f"{user['first_name']} {user['last_name']}" for org in data["organizations"] for user in org["users"]]
    people = People(set(known))
    existing = {org["id"]: org for org in data["organizations"]}
    northbridge(Organization(people, "northbridge.example", existing[NORTHBRIDGE]))
    southgate(Organization(people, "southgate.example", existing[SOUTHGATE]))
    for make in (housing, medical, software, architects):
        data["organizations"].append(make(people).data)
    for org in data["organizations"]:
        # What is over comes first: an election that runs or waits holds one of the active
        # elections the plan allows.
        org["elections"].sort(key=lambda election: election["stage"] not in ("released", "closed"))
    return render(data) + "\n"


def render(value: object, indent: str = "") -> str:
    """JSON with everything that fits on a line on one line, for readable diffs."""
    flat = json.dumps(value, ensure_ascii=False)
    if not isinstance(value, (dict, list)) or len(indent) + len(flat) <= WIDTH:
        return flat
    inner = indent + "  "
    if isinstance(value, dict):
        parts = [f"{inner}{json.dumps(key)}: {render(item, inner)}" for key, item in value.items()]
        opening, closing = "{", "}"
    else:
        parts = [inner + render(item, inner) for item in value]
        opening, closing = "[", "]"
    return f"{opening}\n" + ",\n".join(parts) + f"\n{indent}{closing}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail when the file is out of date")
    args = parser.parse_args()
    text = generate()
    name = OUTPUT.relative_to(ROOT)
    if args.check:
        if not OUTPUT.exists() or OUTPUT.read_text(encoding="utf-8") != text:
            print(f"{name} is out of date: run `make demo-data`", file=sys.stderr)
            return 1
        print(f"{name} OK")
        return 0
    OUTPUT.write_text(text, encoding="utf-8")
    organizations = json.loads(text)["organizations"]
    users = sum(len(org["users"]) for org in organizations)
    elections = [election for org in organizations for election in org.get("elections", [])]
    ballots = sum(len(election.get("ballots", [])) for election in elections)
    print(f"{name}: {len(organizations)} organizations, {users} users, {len(elections)} elections, {ballots} ballots")
    return 0


if __name__ == "__main__":
    sys.exit(main())
