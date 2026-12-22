// Seed data for the clickable mock, after PRD VH-DEMO-002: two universities
// (Northbridge, Southgate) with units (faculties), groups, users in every role and elections in
// every state. Times are relative to page load so the demo always looks current.

import type { Election, ElectionResult, Participation } from "@/api/types"

import * as directory from "@/api/directory"
import { replace } from "@/api/directory"

const HOUR = 3_600_000
const DAY = 24 * HOUR
const now = Date.now()
const at = (offsetMs: number) => new Date(now + offsetMs).toISOString()

replace(directory.tenants, [
  { id: "root", name: "VoteHub", kind: "root" },
  { id: "northbridge", name: "Northbridge University", kind: "organization", plan: "referendum" },
  { id: "nb-eng", name: "Faculty of Engineering", kind: "unit", parentId: "northbridge" },
  { id: "nb-arts", name: "Faculty of Arts & Humanities", kind: "unit", parentId: "northbridge" },
  { id: "nb-sci", name: "Faculty of Science", kind: "unit", parentId: "northbridge" },
  { id: "southgate", name: "Southgate University", kind: "organization", plan: "show_of_hands" },
  { id: "sg-law", name: "School of Law", kind: "unit", parentId: "southgate" },
  { id: "sg-med", name: "School of Medicine", kind: "unit", parentId: "southgate" },
  // Further accounts, so Product Admin has a realistic list to search.
  { id: "harbor", name: "Harbor Institute of Technology", kind: "organization", plan: "referendum" },
  { id: "harbor-cs", name: "School of Computing", kind: "unit", parentId: "harbor" },
  { id: "eastfield", name: "Eastfield College", kind: "organization", plan: "town_hall" },
  { id: "westmoor", name: "Westmoor University", kind: "organization", plan: "town_hall" },
  { id: "westmoor-bus", name: "Business School", kind: "unit", parentId: "westmoor" },
  { id: "lakeside", name: "Lakeside Academy", kind: "organization", plan: "show_of_hands" },
  { id: "pinecrest", name: "Pinecrest Community College", kind: "organization", plan: "show_of_hands" },
])

replace(directory.groups, [
  { id: "g-nb-students", name: "All students", tenantId: "northbridge", memberCount: 3820 },
  { id: "g-nb-staff", name: "Staff", tenantId: "northbridge", memberCount: 640 },
  { id: "g-nb-council", name: "Student council", tenantId: "northbridge", memberCount: 24 },
  { id: "g-eng-students", name: "Engineering students", tenantId: "nb-eng", parentId: "g-nb-students", memberCount: 412 },
  { id: "g-eng-staff", name: "Engineering staff", tenantId: "nb-eng", parentId: "g-nb-staff", memberCount: 58 },
  { id: "g-arts-students", name: "Arts students", tenantId: "nb-arts", parentId: "g-nb-students", memberCount: 690 },
  { id: "g-sg-students", name: "Students", tenantId: "southgate", memberCount: 22 },
  { id: "g-sg-law", name: "Law students", tenantId: "sg-law", parentId: "g-sg-students", memberCount: 14 },
])

replace(directory.users, [
  {
    id: "u-vera",
    name: "Vera Chen",
    email: "vera.chen@northbridge.edu",
    tenantId: "nb-eng",
    title: "MEng student, Mechanical Engineering",
    groupIds: ["g-eng-students", "g-nb-students"],
    roles: [
      { role: "voter", tenantId: "nb-eng", viaGroupId: "g-eng-students" },
      { role: "voter", tenantId: "northbridge", viaGroupId: "g-nb-students" },
    ],
    signInMethods: ["password", "github"],
    lastSignIn: at(-2 * HOUR),
  },
  {
    id: "u-marcus",
    name: "Marcus Okafor",
    email: "marcus.okafor@northbridge.edu",
    tenantId: "northbridge",
    title: "Elections officer, Student Affairs",
    groupIds: ["g-nb-staff"],
    roles: [
      { role: "election_manager", tenantId: "northbridge", collections: ["Faculty councils", "Student union"] },
      { role: "voter", tenantId: "northbridge", viaGroupId: "g-nb-staff" },
    ],
    signInMethods: ["password"],
    lastSignIn: at(-20 * 60_000),
  },
  {
    id: "u-tara",
    name: "Tara Allen",
    email: "tara.allen@northbridge.edu",
    tenantId: "northbridge",
    title: "IT administrator",
    groupIds: ["g-nb-staff"],
    roles: [
      { role: "tenant_admin", tenantId: "northbridge" },
      { role: "auditor", tenantId: "northbridge" },
    ],
    signInMethods: ["password", "google"],
    lastSignIn: at(-1 * DAY),
  },
  {
    id: "u-victor",
    name: "Victor Patel",
    email: "victor.patel@northbridge.edu",
    tenantId: "nb-eng",
    title: "Lab technician",
    groupIds: ["g-eng-staff", "g-nb-staff"],
    roles: [{ role: "voter", tenantId: "northbridge", viaGroupId: "g-nb-staff" }],
    signInMethods: ["password"],
    lastSignIn: at(-3 * DAY),
  },
  {
    id: "u-tom",
    name: "Tom Abbott",
    email: "tom.abbott@southgate.ac",
    tenantId: "southgate",
    title: "Registrar",
    groupIds: [],
    roles: [{ role: "tenant_admin", tenantId: "southgate" }],
    signInMethods: ["password"],
    lastSignIn: at(-6 * HOUR),
  },
  {
    id: "u-support",
    name: "Jordan Lee",
    email: "jordan.lee@votehub.local",
    tenantId: "root",
    title: "Customer support",
    groupIds: [],
    roles: [{ role: "product_support", tenantId: "root" }],
    signInMethods: ["password"],
    lastSignIn: at(-40 * 60_000),
  },
  {
    id: "u-admin",
    name: "Paul Adams",
    email: "admin@votehub.local",
    tenantId: "root",
    title: "VoteHub operations",
    groupIds: [],
    roles: [{ role: "product_admin", tenantId: "root" }],
    signInMethods: ["password"],
    lastSignIn: at(-5 * HOUR),
  },
])

export const elections: Election[] = [
  {
    id: "eng-council-2027",
    title: "Engineering Faculty Council 2027",
    kind: "election",
    description:
      "Elect three student representatives to the Faculty Council and choose the council's focus for the coming year.",
    tenantId: "nb-eng",
    collection: "Faculty councils",
    status: "open",
    opensAt: at(-3 * DAY),
    closesAt: at(2 * DAY + 5 * HOUR),
    secrecy: "secret",
    resultsVisibility: "after_release",
    groupIds: ["g-eng-students"],
    eligibleCount: 412,
    votedCount: 268,
    quorumPercent: 50,
    questions: [
      {
        id: "q-chair",
        title: "Who should chair the student delegation?",
        method: "single",
        options: [
          { id: "o-amara", label: "Amara Nwosu", description: "4th year, Civil Engineering" },
          { id: "o-jonas", label: "Jonas Lindqvist", description: "3rd year, Electrical Engineering" },
          { id: "o-keiko", label: "Keiko Tanaka", description: "MEng, Chemical Engineering" },
        ],
      },
      {
        id: "q-focus",
        title: "Which priorities should the council focus on? (up to 2)",
        method: "multiple",
        maxChoices: 2,
        options: [
          { id: "o-labs", label: "Longer lab opening hours" },
          { id: "o-intern", label: "Industry internship programme" },
          { id: "o-mental", label: "Mental health support" },
          { id: "o-study", label: "More study spaces" },
        ],
      },
    ],
  },
  {
    id: "library-hours",
    title: "Library opening hours",
    kind: "poll",
    description: "Rate the proposed library schedules for the spring semester.",
    tenantId: "northbridge",
    collection: "Campus services",
    status: "open",
    opensAt: at(-1 * DAY),
    closesAt: at(5 * DAY),
    secrecy: "open",
    resultsVisibility: "live",
    groupIds: ["g-nb-students"],
    eligibleCount: 3820,
    votedCount: 1144,
    quorumPercent: 20,
    questions: [
      {
        id: "q-sched",
        title: "How well does each schedule work for you?",
        method: "rating",
        scale: 5,
        options: [
          { id: "o-24h", label: "24/7 during exam weeks" },
          { id: "o-late", label: "Open until 1 am every weekday" },
          { id: "o-weekend", label: "Extended weekend hours" },
        ],
      },
    ],
  },
  {
    id: "sustainability",
    title: "Campus sustainability priorities",
    kind: "survey",
    description: "Help the Green Office decide where next year's sustainability budget goes.",
    tenantId: "northbridge",
    collection: "Campus services",
    status: "open",
    opensAt: at(-4 * DAY),
    closesAt: at(9 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-nb-students", "g-nb-staff"],
    eligibleCount: 4460,
    votedCount: 1971,
    quorumPercent: 25,
    questions: [
      {
        id: "q-budget",
        title: "Pick up to three projects",
        method: "multiple",
        maxChoices: 3,
        options: [
          { id: "o-solar", label: "Solar panels on the sports hall" },
          { id: "o-bikes", label: "Covered bike parking" },
          { id: "o-food", label: "Plant-forward cafeteria menu" },
          { id: "o-water", label: "Refill stations in every building" },
          { id: "o-trees", label: "Tree planting on the east lawn" },
        ],
      },
    ],
  },
  {
    id: "su-president-2026",
    title: "Student Union President 2026",
    kind: "election",
    description: "Annual election of the Student Union President.",
    tenantId: "northbridge",
    collection: "Student union",
    status: "released",
    opensAt: at(-40 * DAY),
    closesAt: at(-33 * DAY),
    secrecy: "secret",
    resultsVisibility: "after_release",
    groupIds: ["g-nb-students"],
    eligibleCount: 3790,
    votedCount: 2244,
    quorumPercent: 40,
    questions: [
      {
        id: "q-pres",
        title: "Student Union President",
        method: "single",
        options: [
          { id: "o-rivera", label: "Lucía Rivera" },
          { id: "o-osei", label: "Kwame Osei" },
          { id: "o-meyer", label: "Hannah Meyer" },
        ],
      },
    ],
  },
  {
    id: "cafeteria-menu",
    title: "Cafeteria menu refresh",
    kind: "survey",
    description: "Rate the new dishes trialled in the main cafeteria.",
    tenantId: "northbridge",
    collection: "Campus services",
    status: "released",
    opensAt: at(-21 * DAY),
    closesAt: at(-14 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-nb-students", "g-nb-staff"],
    eligibleCount: 4420,
    votedCount: 1630,
    quorumPercent: 20,
    questions: [
      {
        id: "q-dish",
        title: "Rate each dish",
        method: "rating",
        scale: 5,
        options: [
          { id: "o-bowl", label: "Miso noodle bowl" },
          { id: "o-curry", label: "Chickpea curry" },
          { id: "o-wrap", label: "Falafel wrap" },
          { id: "o-pizza", label: "Sourdough pizza" },
        ],
      },
    ],
  },
  {
    id: "night-shuttle",
    title: "Night shuttle routes",
    kind: "poll",
    description: "Choose the route for the new night shuttle.",
    tenantId: "northbridge",
    collection: "Campus services",
    status: "closed",
    opensAt: at(-9 * DAY),
    closesAt: at(-1 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-nb-students"],
    eligibleCount: 3820,
    votedCount: 1502,
    quorumPercent: 25,
    questions: [
      {
        id: "q-route",
        title: "Preferred route",
        method: "single",
        options: [
          { id: "o-north", label: "North loop via the station" },
          { id: "o-river", label: "Riverside residences" },
        ],
      },
    ],
  },
  {
    id: "sports-hall",
    title: "Sports hall upgrade",
    kind: "poll",
    description: "Choose the equipment for the renovated sports hall.",
    tenantId: "nb-eng",
    collection: "Faculty councils",
    status: "scheduled",
    opensAt: at(3 * DAY),
    closesAt: at(10 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-eng-students"],
    eligibleCount: 412,
    votedCount: 0,
    quorumPercent: 30,
    questions: [
      {
        id: "q-equip",
        title: "Which equipment matters most?",
        method: "single",
        options: [
          { id: "o-climb", label: "Climbing wall" },
          { id: "o-gym", label: "Weights room" },
        ],
      },
    ],
  },
  {
    id: "staff-pension",
    title: "Staff pension scheme consultation",
    kind: "survey",
    description: "Consultation for staff on the proposed pension changes.",
    tenantId: "northbridge",
    collection: "Staff",
    status: "open",
    opensAt: at(-2 * DAY),
    closesAt: at(12 * DAY),
    secrecy: "secret",
    resultsVisibility: "after_release",
    groupIds: ["g-nb-staff"],
    eligibleCount: 640,
    votedCount: 201,
    quorumPercent: 50,
    questions: [
      {
        id: "q-pension",
        title: "Do you support the proposal?",
        method: "single",
        options: [
          { id: "o-yes", label: "Yes" },
          { id: "o-no", label: "No" },
        ],
      },
    ],
  },
  {
    id: "robotics-captain",
    title: "Robotics team captain",
    kind: "election",
    description: "Choose the captain of the Northbridge robotics team for the 2027 season.",
    tenantId: "nb-eng",
    collection: "Faculty councils",
    status: "open",
    opensAt: at(-2 * DAY),
    closesAt: at(4 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-eng-students"],
    eligibleCount: 412,
    votedCount: 200,
    quorumPercent: 20,
    voterLimit: 200,
    questions: [
      {
        id: "q-captain",
        title: "Team captain",
        method: "single",
        options: [
          { id: "o-ravi", label: "Ravi Iyer" },
          { id: "o-elin", label: "Elin Berg" },
        ],
      },
    ],
  },
  {
    id: "sg-moot-board",
    title: "Moot Court Society board",
    kind: "election",
    description: "Elect the board of the Southgate Moot Court Society.",
    tenantId: "sg-law",
    collection: "Societies",
    status: "open",
    opensAt: at(-1 * DAY),
    closesAt: at(6 * DAY),
    secrecy: "open",
    resultsVisibility: "after_release",
    groupIds: ["g-sg-students"],
    eligibleCount: 25,
    votedCount: 11,
    quorumPercent: 50,
    questions: [
      {
        id: "q-board",
        title: "Board president",
        method: "single",
        options: [
          { id: "o-a", label: "Tomás Herrera" },
          { id: "o-b", label: "Grace Mensah" },
        ],
      },
    ],
  },
]

export const drafts: Election[] = [
  {
    id: "grad-rep-2027",
    title: "Graduate school representative",
    kind: "election",
    description: "Elect the graduate students' representative to the Senate.",
    tenantId: "northbridge",
    collection: "Student union",
    status: "draft",
    opensAt: at(6 * DAY),
    closesAt: at(13 * DAY),
    secrecy: "secret",
    resultsVisibility: "after_release",
    groupIds: [],
    eligibleCount: 0,
    votedCount: 0,
    quorumPercent: 30,
    questions: [
      { id: "q-rep", title: "Graduate representative", method: "single", options: [{ id: "o-1", label: "Candidate A" }, { id: "o-2", label: "Candidate B" }] },
    ],
  },
]
elections.push(...drafts)

export const participations: Record<string, Participation[]> = {
  "u-vera": [
    {
      electionId: "sustainability",
      votedAt: at(-2 * DAY - 3 * HOUR),
      receipt: "VH-7Q4M-2KX9-PL3D",
      answers: { "q-budget": ["o-bikes", "o-water", "o-solar"] },
    },
    { electionId: "night-shuttle", votedAt: at(-4 * DAY), receipt: "VH-9DTR-1WQ7-ZB6C", answers: { "q-route": ["o-river"] } },
    { electionId: "cafeteria-menu", votedAt: at(-18 * DAY), receipt: "VH-3HNE-8YVA-QM2K", answers: { "q-dish": { "o-bowl": 5, "o-curry": 4, "o-wrap": 3, "o-pizza": 5 } } },
    { electionId: "su-president-2026", votedAt: at(-36 * DAY), receipt: "VH-K2PX-6RJD-W8TN" },
  ],
}

export const results: ElectionResult[] = [
  {
    electionId: "su-president-2026",
    releasedAt: at(-32 * DAY),
    turnout: 2244,
    quorumReached: true,
    questions: [
      {
        questionId: "q-pres",
        tallies: [
          { optionId: "o-rivera", count: 1021 },
          { optionId: "o-osei", count: 806 },
          { optionId: "o-meyer", count: 417 },
        ],
      },
    ],
  },
  {
    electionId: "cafeteria-menu",
    releasedAt: at(-13 * DAY),
    turnout: 1630,
    quorumReached: true,
    questions: [
      {
        questionId: "q-dish",
        tallies: [],
        averages: [
          { optionId: "o-bowl", average: 4.3 },
          { optionId: "o-curry", average: 3.9 },
          { optionId: "o-wrap", average: 3.6 },
          { optionId: "o-pizza", average: 4.6 },
        ],
      },
    ],
  },
]

/** Hourly turnout for the user panel's sparkline on open elections. */
export function turnoutSeries(election: Election, points = 24) {
  const out: { t: string; voted: number }[] = []
  for (let i = 0; i < points; i++) {
    const share = Math.pow((i + 1) / points, 0.7)
    out.push({ t: at(-(points - i) * HOUR), voted: Math.round(election.votedCount * share) })
  }
  return out
}
