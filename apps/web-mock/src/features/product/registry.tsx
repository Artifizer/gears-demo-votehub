// The admin-resource registry as Product Admin sees it (DESIGN §13): every gear
// registers its resource types with a schema; lists and detail forms are generated from
// it. Fields are read-only unless the gear marks them editable; secrets are never shown.

import { Building2, CreditCard, FolderKanban, Users, Vote, Webhook, type LucideIcon } from "lucide-react"

import { isLive } from "@/api/mode"
import { LIVE_RESOURCES } from "@/api/product"
import { RESOURCE_TYPE } from "@/mocks/gts"
import type { ResourceKey } from "@/mocks/product-api"

export type FieldType = "text" | "longtext" | "email" | "enum" | "number" | "datetime" | "tags" | "bool" | "secret" | "percent"

export interface FieldDef {
  key: string
  label: string
  type: FieldType
  /** Editable by `product_admin` through Edit metadata (VH-SA-005). */
  editable?: boolean
  help?: string
}

export interface FilterDef {
  key: string
  label: string
  options: string[]
}

export interface ResourceDef {
  key: ResourceKey
  label: string
  plural: string
  /** The plural inside a sentence, when it is another word. */
  noun?: string
  gear: string
  /** GTS type of the resource, when the gear registers one. */
  type?: string
  icon: LucideIcon
  description: string
  /** Field shown as the row title. */
  titleKey: string
  subtitleKey?: string
  columns: string[]
  search: string[]
  filters: FilterDef[]
  fields: FieldDef[]
  /** Whether the mock serves it. */
  mock: boolean
}

const STATUSES = ["draft", "scheduled", "open", "closed", "released"]

const RESOURCES: Omit<ResourceDef, "mock">[] = [
  {
    key: "tenants",
    label: "Tenant",
    plural: "Tenants",
    gear: "Account Management",
    icon: Building2,
    description: "Organizations (accounts) and their units",
    titleKey: "name",
    subtitleKey: "id",
    columns: ["kind", "parent", "plan", "status", "users", "elections"],
    search: ["name", "id", "contactEmail"],
    filters: [
      { key: "kind", label: "Kind", options: ["organization", "unit"] },
      { key: "plan", label: "Plan", options: ["Show of Hands", "Town Hall", "Referendum"] },
      { key: "status", label: "Status", options: ["active", "suspended"] },
    ],
    fields: [
      { key: "id", label: "Tenant id", type: "text" },
      { key: "name", label: "Name", type: "text", editable: true },
      { key: "kind", label: "Kind", type: "enum" },
      { key: "parent", label: "Parent", type: "text" },
      { key: "plan", label: "Plan", type: "enum" },
      { key: "status", label: "Status", type: "enum" },
      { key: "contactEmail", label: "Primary contact", type: "email", editable: true },
      { key: "notes", label: "Support notes", type: "longtext", editable: true, help: "Visible to product staff only" },
      { key: "users", label: "Users", type: "number" },
      { key: "elections", label: "Activities", type: "number" },
      { key: "createdAt", label: "Created", type: "datetime" },
    ],
  },
  {
    key: "users",
    label: "User",
    plural: "Users",
    gear: "Account Management",
    icon: Users,
    description: "Everyone who can sign in, in every tenant",
    titleKey: "name",
    subtitleKey: "email",
    columns: ["tenant", "roles", "status", "lastSignIn"],
    search: ["name", "email", "id", "tenant"],
    filters: [
      { key: "status", label: "Status", options: ["active", "invited", "disabled"] },
      { key: "roles", label: "Role", options: ["voter", "election_manager", "tenant_admin", "observer", "auditor", "product_admin", "product_support"] },
    ],
    fields: [
      { key: "id", label: "User id", type: "text" },
      { key: "name", label: "Full name", type: "text", editable: true },
      { key: "title", label: "Title", type: "text", editable: true },
      { key: "username", label: "Username", type: "text" },
      { key: "email", label: "Email", type: "email", help: "Changed by the user in their identity account" },
      { key: "tenant", label: "Tenant", type: "text" },
      { key: "status", label: "Status", type: "enum" },
      { key: "roles", label: "Roles", type: "tags" },
      { key: "groups", label: "Groups", type: "tags" },
      { key: "signInMethods", label: "Sign-in methods", type: "tags" },
      { key: "lastSignIn", label: "Last sign-in", type: "datetime" },
      { key: "password", label: "Password", type: "secret" },
    ],
  },
  {
    key: "elections",
    label: "Activity",
    plural: "Voting",
    noun: "activities",
    gear: "Election Manager",
    type: RESOURCE_TYPE.election,
    icon: Vote,
    description: "Elections, polls and surveys across tenants, metadata only — never ballot choices",
    titleKey: "title",
    subtitleKey: "tenant",
    columns: ["account", "kind", "status", "secrecy", "voted", "closesAt"],
    search: ["title", "id", "tenant", "account"],
    filters: [
      { key: "status", label: "Status", options: STATUSES },
      { key: "kind", label: "Type", options: ["election", "poll", "survey"] },
      { key: "secrecy", label: "Ballot", options: ["open", "secret"] },
    ],
    fields: [
      { key: "id", label: "Activity id", type: "text" },
      { key: "title", label: "Title", type: "text", editable: true },
      { key: "description", label: "Description", type: "longtext", editable: true },
      { key: "tenant", label: "Tenant", type: "text" },
      { key: "account", label: "Account", type: "text" },
      { key: "collection", label: "Collection", type: "text" },
      { key: "kind", label: "Type", type: "enum" },
      { key: "status", label: "Status", type: "enum" },
      { key: "secrecy", label: "Ballot", type: "enum" },
      { key: "questions", label: "Questions", type: "number" },
      { key: "opensAt", label: "Opens", type: "datetime" },
      { key: "closesAt", label: "Closes", type: "datetime" },
      { key: "eligible", label: "Eligible voters", type: "number" },
      { key: "voted", label: "Ballots cast", type: "number" },
      { key: "voterLimit", label: "Voter limit", type: "number" },
    ],
  },
  {
    key: "collections",
    label: "Collection",
    plural: "Collections",
    gear: "Election Manager",
    type: RESOURCE_TYPE.collection,
    icon: FolderKanban,
    description: "Activity collections in Resource Group",
    titleKey: "name",
    subtitleKey: "tenant",
    columns: ["tenant", "managers", "elections"],
    search: ["name", "tenant"],
    filters: [],
    fields: [
      { key: "id", label: "Collection id", type: "text" },
      { key: "name", label: "Name", type: "text", editable: true },
      { key: "description", label: "Description", type: "longtext", editable: true },
      { key: "tenant", label: "Tenant", type: "text" },
      { key: "managers", label: "Managers", type: "tags" },
      { key: "elections", label: "Activities", type: "number" },
    ],
  },
  {
    key: "licenses",
    label: "License",
    plural: "Licenses",
    gear: "Licensing",
    type: RESOURCE_TYPE.license,
    icon: CreditCard,
    description: "Plan and limits of every account",
    titleKey: "account",
    subtitleKey: "planName",
    columns: ["planName", "votersPerElection", "activeElections", "secretBallots", "overridden"],
    search: ["account", "id"],
    filters: [{ key: "planName", label: "Plan", options: ["Show of Hands", "Town Hall", "Referendum"] }],
    fields: [
      { key: "id", label: "Account id", type: "text" },
      { key: "account", label: "Account", type: "text" },
      { key: "planName", label: "Plan", type: "enum" },
      { key: "price", label: "Price per month ($)", type: "number" },
      { key: "votersPerElection", label: "Voters per activity", type: "number" },
      { key: "activeElections", label: "Active activities", type: "number" },
      { key: "secretBallots", label: "Secret ballots", type: "bool" },
      { key: "overridden", label: "Overridden limits", type: "tags" },
      { key: "changedAt", label: "Changed", type: "datetime" },
    ],
  },
  {
    key: "webhooks",
    label: "Webhook",
    plural: "Webhooks",
    gear: "Notification Manager",
    type: RESOURCE_TYPE.webhook,
    icon: Webhook,
    description: "Outbound endpoints of every tenant",
    titleKey: "name",
    subtitleKey: "url",
    columns: ["tenant", "enabled", "events", "lastDelivery"],
    search: ["name", "url", "tenant"],
    filters: [],
    fields: [
      { key: "id", label: "Webhook id", type: "text" },
      { key: "name", label: "Name", type: "text" },
      { key: "url", label: "Endpoint", type: "text" },
      { key: "tenant", label: "Tenant", type: "text" },
      { key: "events", label: "Events", type: "tags" },
      { key: "enabled", label: "Enabled", type: "bool", editable: true, help: "A disabled webhook is sent nothing" },
      { key: "lastDelivery", label: "Last delivery", type: "enum" },
      { key: "secret", label: "Signing secret", type: "secret" },
      { key: "createdAt", label: "Created", type: "datetime" },
    ],
  },
]

/** Fields the gears return; what Product Admin may change is only theirs. */
const LIVE_FIELDS: Record<ResourceKey, string[]> = {
  tenants: ["id", "name", "kind", "parent", "status", "createdAt", ...(isLive("product-admin") ? ["plan", "elections"] : [])],
  users: ["id", "name", "username", "email", "tenant"],
  elections: ["id", "title", "description", "tenant", "account", "collection", "kind", "status", "secrecy", "opensAt", "closesAt", "eligible", "voted", "voterLimit"],
  collections: ["id", "name", "tenant", "elections"],
  licenses: ["id", "account", "planName", "price", "votersPerElection", "activeElections", "secretBallots", "overridden", "changedAt"],
  webhooks: ["id", "name", "url", "tenant", "events", "enabled", "secret", "lastDelivery", "createdAt"],
}
const READ_ONLY: ResourceKey[] = ["tenants", "users", "collections"]

export const REGISTRY: ResourceDef[] = RESOURCES.map((def) => {
  const known = LIVE_RESOURCES.includes(def.key) ? LIVE_FIELDS[def.key] : undefined
  if (!known) return { ...def, mock: true }
  return {
    ...def,
    mock: false,
    columns: def.columns.filter((c) => known.includes(c)),
    search: def.search.filter((k) => known.includes(k)),
    filters: def.filters.filter((f) => known.includes(f.key)),
    fields: def.fields.filter((f) => known.includes(f.key)).map((f) => (READ_ONLY.includes(def.key) ? { ...f, editable: false } : f)),
  }
})

export function resourceDef(key: string | undefined): ResourceDef | undefined {
  return REGISTRY.find((r) => r.key === key)
}

export function fieldDef(def: ResourceDef, key: string): FieldDef {
  return def.fields.find((f) => f.key === key) ?? { key, label: key, type: "text" }
}
