// What the admin guides say (VH-TA-014, VH-SA-012). Plain English and short: a topic is one
// task, its steps name the buttons as the screens do. Keep them in step with the screens;
// they describe the live gears, not the mocks.

import { HAS_AUDIT } from "@/api/mode"
import type { Role } from "@/api/types"

export interface GuideTopic {
  title: string
  summary: string
  /** The page where it is done. */
  to?: string
  /** Roles that see this topic; any role of the panel when omitted. */
  roles?: Role[]
  steps?: string[]
  /** Facts, when there is nothing to do in order. */
  points?: string[]
  note?: string
}

export interface GuideCategory {
  title: string
  topics: GuideTopic[]
}

const ADMIN: Role[] = ["tenant_admin"]
const MANAGERS: Role[] = ["tenant_admin", "election_manager"]
const AUDITORS: Role[] = ["tenant_admin", "auditor"]

export const GUIDES: Record<"admin" | "product", GuideCategory[]> = {
  admin: [
    {
      title: "Getting started",
      topics: [
        {
          roles: ADMIN,
          title: "Your first vote",
          summary: "The short path from an empty organization to results.",
          steps: [
            "Invite people in Users.",
            "Put them into a group in Groups.",
            "Create an activity and send it to that group.",
            "Open voting, or let it open at the chosen time.",
            "After voting closes, release the results.",
          ],
        },
        {
          title: "Who can do what",
          summary: "Your roles decide which pages you see. This guide shows only the tasks you can do.",
          points: [
            "Tenant admin: everything in this panel.",
            "Voting manager: creates and runs activities, in all collections or only in some.",
            "Observer: follows activities, changes nothing.",
            `Auditor: reads the list of activities${HAS_AUDIT ? ", the audit" : ""} and the webhook history.`,
            "Voter: votes. An admin role alone does not give a vote.",
          ],
        },
      ],
    },
    {
      title: "Voting",
      topics: [
        {
          roles: MANAGERS,
          title: "Create an election, poll or survey",
          summary: "Write the questions and choose who can vote.",
          to: "/admin/elections/new",
          steps: [
            "Choose a type: election, poll or survey. It sets the wording and suggests the rules.",
            "Add a title and one or more questions: single choice, multiple choice or rating.",
            "Under Details for voters, explain a question with bold text, lists, tables and links. Preview shows the result.",
            "Choose the groups that can vote.",
            "Set the start, the end and the quorum (the lowest turnout you need).",
            "Choose an open or a secret ballot, and when voters see the results.",
            "Click Save draft to continue later, or Save and schedule when it is ready.",
          ],
          note: "Only a draft can be edited. To change a scheduled one, use Back to draft in its menu in the list.",
        },
        {
          roles: MANAGERS,
          title: "Open and close voting",
          summary: "A scheduled activity opens and closes on its own. You can also do it by hand.",
          to: "/admin/elections",
          steps: ["Open the activity.", "Click Open voting to start now.", "Click Close voting to stop before the end time."],
          note: "The list of voters is fixed when voting opens. Later changes to groups do not affect it.",
        },
        {
          roles: [...MANAGERS, "observer"],
          title: "Follow an activity",
          summary: "See turnout and quorum while people vote.",
          to: "/admin/elections",
          steps: ["Open an activity.", "Look at the Live dashboard tab. It updates by itself."],
          note: "In a secret ballot you see only the turnout until voting closes. Nobody can see who chose what.",
        },
        {
          roles: MANAGERS,
          title: "Release results",
          summary: "Show the results to voters.",
          to: "/admin/elections",
          steps: [
            "Open a closed activity and go to Close & release.",
            "Wait until VoteHub has checked that the totals match.",
            "Click Release results.",
          ],
          note: "A release cannot be undone. You can release without a quorum; the results are then marked as inquorate.",
        },
        {
          roles: ADMIN,
          title: "Organize with collections",
          summary: "A collection is a folder of activities with its own managers.",
          to: "/admin/collections",
          steps: [
            "Click New collection and give it a name.",
            "Click Assign manager to choose who runs its activities.",
            "Choose the collection when you create an activity.",
          ],
          note: "An activity stays in its collection. Only an empty collection can be deleted.",
        },
      ],
    },
    {
      title: "People and access",
      topics: [
        {
          roles: ADMIN,
          title: "Invite and remove users",
          summary: "Manage who belongs to your organization.",
          to: "/admin/users",
          steps: [
            "Click Invite user and enter a name, an email and a role.",
            "The person gets an email with a link to set a password.",
            "To invite many people at once, click Import from GitHub and choose from an organization or a team.",
            "To remove someone, click the icon at the end of their row.",
          ],
          note: "Removing a user deletes the account and cannot be undone.",
        },
        {
          roles: ADMIN,
          title: "Create groups",
          summary: "Activities are sent to groups, not to single people.",
          to: "/admin/groups",
          steps: ["Click New group and give it a name.", "Select the group and use Add a member."],
          note: "A group can be inside another group. Its members then also belong to the outer group.",
        },
        {
          roles: ADMIN,
          title: "Give roles",
          summary: "Decide what a person or a whole group can do.",
          to: "/admin/roles",
          steps: ["Click Assign role.", "Choose a group or a user, a role, and where it applies.", "To take a role away, click the bin in its row."],
          note: "A role given at an organization or unit also works in all units below it.",
        },
        {
          roles: ADMIN,
          title: "Add org units",
          summary: "Org units are the parts of your organization, such as faculties, departments or branches. Each has its own users and activities.",
          to: "/admin/units",
          steps: ["Click New org unit, give it a name and choose what it belongs to.", "Click Act here to work inside it.", "Use the organization menu at the top left to go back."],
        },
      ],
    },
    {
      title: "Settings and history",
      topics: [
        {
          roles: ADMIN,
          title: "Check or change your plan",
          summary: "The plan limits voters per activity and active activities. Secret ballots need a higher plan.",
          to: "/admin/license",
          steps: ["Compare your usage with the limits.", "Click Upgrade or Downgrade on another plan."],
          note: "The demo takes no payment. After a downgrade, open activities keep running.",
        },
        {
          roles: ADMIN,
          title: "Connect other systems",
          summary: "A webhook tells your system when an activity opens, closes or has results.",
          to: "/admin/webhooks",
          steps: [
            "Click Add webhook and enter a name, an address and a secret.",
            "Choose the events to send.",
            "Click Send test delivery and check the delivery history.",
          ],
          note: "Save the secret in your own system too: VoteHub never shows it again.",
        },
        {
          roles: ["auditor"],
          title: "Check webhook deliveries",
          summary: "See which events were sent to other systems, and if they arrived.",
          to: "/admin/webhooks",
        },
        ...(HAS_AUDIT
          ? [
              {
                roles: AUDITORS,
                title: "See who changed what",
                summary: "The audit lists admin changes and voting events. It never contains votes.",
                to: "/admin/audit",
                steps: ["Choose Lifecycle events or Admin changes.", "Search by person, action or target."],
                note: "This page is not finished: it shows sample data for now.",
              },
            ]
          : []),
      ],
    },
  ],
  product: [
    {
      title: "Getting started",
      topics: [
        {
          title: "What this panel is for",
          summary: "Here you support every organization that uses VoteHub.",
          points: [
            "You can look at tenants, users, activities, collections, licenses and webhooks.",
            "Every change needs a reason and is saved in the audit.",
            "You never see votes, passwords or webhook secrets.",
          ],
        },
        {
          roles: ["product_support"],
          title: "Your access",
          summary: "As product support you can view everything. Ask a product admin to make a change.",
        },
        {
          title: "Words to know",
          summary: "A few terms used on these pages.",
          points: [
            "Tenant: an organization, either a top-level one or one of its units.",
            "Account: a top-level organization together with its units. It has one plan.",
            "Override: a limit for one account that differs from its plan.",
          ],
        },
      ],
    },
    {
      title: "Find and check",
      topics: [
        {
          title: "See how VoteHub is doing",
          summary: "Accounts, users, activities, ballots per day and plans, on one page.",
          to: "/product",
        },
        {
          title: "Look into an organization",
          summary: "Start here when a customer asks for help.",
          to: "/product/tenants",
          steps: ["Search by name or id, or use the filters.", "Open the tenant to see its units and activities.", "For a top-level organization, click Open licence to see its plan and limits."],
        },
        {
          title: "Find a user",
          summary: "Search across all organizations.",
          to: "/product/users",
          steps: ["Search by name, email or organization.", "Open the user to see the details."],
          note: "Users, groups and roles are managed by the organization's own admin in Vote Admin.",
        },
        {
          title: "Check an activity",
          summary: "See its status, dates, turnout and voter limit.",
          to: "/product/elections",
          steps: ["Search by title or organization.", "Open the activity."],
        },
      ],
    },
    {
      title: "Make changes",
      topics: [
        {
          roles: ["product_admin"],
          title: "Change a plan or a limit",
          summary: "Give an account another plan, or a higher limit without a new plan.",
          to: "/product/licenses",
          steps: ["Open the account's license and click Change plan.", "Choose a plan, or type your own limits.", "Write the reason and click Save and audit."],
          note: "The change applies to the organization and all its units. Open activities keep their limits after a downgrade.",
        },
        {
          roles: ["product_admin"],
          title: "Fix an activity's title or description",
          summary: "For example, a typo that a customer reported.",
          to: "/product/elections",
          steps: ["Open the activity and click Edit metadata.", "Change the text, write the reason and click Save and audit."],
          note: "Only fields marked “editable” can be changed.",
        },
        {
          roles: ["product_admin"],
          title: "Turn a webhook off or on",
          summary: "Useful when a customer's system has problems.",
          to: "/product/webhooks",
          steps: ["Open the webhook and click Edit metadata.", "Switch Enabled, write the reason and click Save and audit."],
        },
      ],
    },
    {
      title: "History",
      topics: [
        {
          title: "See who changed what",
          summary: "Every change made in this panel, with its reason.",
          to: "/product/audit",
          steps: ["Search by person, name or reason.", "Filter by the kind of resource."],
        },
      ],
    },
  ],
}
