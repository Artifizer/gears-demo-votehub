// Skins: complete looks for VoteHub (type, shape, navigation and layout), each with a
// light and a dark variant. A skin has three layers:
//   1. tokens     - the CSS variables of index.css, overridden in styles/<id>.css;
//   2. components - rules in the same file that target `data-slot` attributes;
//   3. structure  - the `shell` and `elections` choices below.
// Screens never ask which skin is active; they render slots and let the skin style them.
// To add a skin: write styles/<id>.css, add an entry here, list it for an audience.

export type SkinId = "classic" | "civic" | "paper" | "grid" | "soft" | "console" | "campaign"

/** Who a panel is for. Voters choose from every skin; administrators from two. */
export type SkinAudience = "voter" | "admin"

export interface Skin {
  id: SkinId
  name: string
  description: string
  /** Navigation of My VoteHub: the collapsible sidebar, or a header the skin lays out itself. */
  shell: "sidebar" | "header"
  /** Open elections: classic cards, or a flat item whose parts the skin arranges. */
  elections: "card" | "flat"
  /** Loads the styles and fonts, only when the skin is used. */
  load: () => Promise<unknown>
}

export const SKINS: Record<SkinId, Skin> = {
  classic: {
    id: "classic",
    name: "Classic",
    description: "Clean cards and a sidebar",
    shell: "sidebar",
    elections: "card",
    load: () => Promise.resolve(),
  },
  civic: {
    id: "civic",
    name: "Civic",
    description: "Plain pages, clear rules",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/civic.css"),
  },
  paper: {
    id: "paper",
    name: "Ballot paper",
    description: "The printed form and a pen cross",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/paper.css"),
  },
  grid: {
    id: "grid",
    name: "Grid",
    description: "Swiss poster with giant numbers",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/grid.css"),
  },
  soft: {
    id: "soft",
    name: "Soft",
    description: "Round cards and friendly type",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/soft.css"),
  },
  console: {
    id: "console",
    name: "Console",
    description: "Dense and monospaced",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/console.css"),
  },
  campaign: {
    id: "campaign",
    name: "Campaign",
    description: "Bold posters in flat colour",
    shell: "header",
    elections: "flat",
    load: () => import("./styles/campaign.css"),
  },
}

export const DEFAULT_SKIN: SkinId = "classic"

/** The skins each audience may choose, in display order. */
export const AUDIENCE_SKINS: Record<SkinAudience, SkinId[]> = {
  voter: ["classic", "civic", "paper", "grid", "soft", "console", "campaign"],
  admin: ["classic", "soft"],
}

/** My VoteHub and Voting are for voters; Vote Admin and Product Admin for administrators. */
export function audienceOfPath(pathname: string): SkinAudience {
  return /^\/(admin|product)(\/|$)/.test(pathname) ? "admin" : "voter"
}

export const skinStorageKey = (audience: SkinAudience) => `votehub.skin.${audience}`

/** The saved choice, or the default when it is missing or not offered to this audience. */
export function savedSkin(audience: SkinAudience): SkinId {
  const saved = localStorage.getItem(skinStorageKey(audience))
  return AUDIENCE_SKINS[audience].find((id) => id === saved) ?? DEFAULT_SKIN
}
