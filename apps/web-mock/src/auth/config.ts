// How this deployment signs users in. `/config.json` is written by the web server
// (deploy/docker/web-nginx.conf); the file in `public/` serves local development, where
// the server knows its demo users by fixed tokens and Keycloak is not needed.

export interface WebConfig {
  sign_in: "keycloak" | "demo"
  /** Issuer URL of the Keycloak realm, as the browser reaches it. */
  oidc_authority?: string
  client_id?: string
  /** Inbox that catches the demo's emails. */
  mail_url?: string
}

let config: WebConfig = { sign_in: "demo" }

export async function loadConfig(): Promise<void> {
  const response = await fetch("/config.json", { cache: "no-store" })
  if (!response.ok) throw new Error(`/config.json: HTTP ${response.status}`)
  config = (await response.json()) as WebConfig
}

export const webConfig = (): WebConfig => config

export interface DemoAccount {
  username: string
  name: string
  email: string
  about: string
}

/** Users of config/demo-data.json that the development server accepts as `dev-<username>`. */
export const DEMO_ACCOUNTS: DemoAccount[] = [
  { username: "nb.admin", name: "Priya Raman", email: "priya.raman@northbridge.example", about: "Tenant admin · Northbridge University" },
  { username: "nb.manager", name: "Daniel Okafor", email: "daniel.okafor@northbridge.example", about: "Election manager · Northbridge University" },
  { username: "nb.eng.admin", name: "Elena Novak", email: "elena.novak@northbridge.example", about: "Tenant admin · Faculty of Engineering" },
  { username: "nb.voter1", name: "Maya Chen", email: "maya.chen@northbridge.example", about: "Voter · Faculty of Engineering" },
  { username: "nb.voter2", name: "Sam Patel", email: "sam.patel@northbridge.example", about: "Voter · Faculty of Engineering" },
  { username: "nb.voter3", name: "Leo Garcia", email: "leo.garcia@northbridge.example", about: "Voter · Faculty of Engineering" },
  { username: "sg.admin", name: "Tom Becker", email: "tom.becker@southgate.example", about: "Tenant admin · Southgate University" },
  { username: "platform.admin", name: "Platform Administrator", email: "platform.admin@votehub.example", about: "Product admin · VoteHub" },
]
