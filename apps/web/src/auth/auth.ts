// Who is signed in: Keycloak through OIDC with PKCE (oidc-client-ts), or one of the
// demo users (`make demo-switch`, development). Tokens stay in this tab (session storage).

import { ErrorResponse, User, UserManager, WebStorageStateStore } from "oidc-client-ts"
import { useSyncExternalStore } from "react"

import { DEMO_ACCOUNTS, webConfig } from "./config"

export interface Account {
  username: string
  name: string
  email: string
  emailVerified: boolean
  /** Absent after a first social sign-in, until the user creates an organization. */
  tenantId?: string
  signedInAt?: string
}

type State = { status: "loading" } | { status: "signed-out" } | { status: "signed-in"; account: Account; token: string }

const DEMO_KEY = "votehub.demo.user"

let state: State = { status: "loading" }
let manager: UserManager | undefined
const listeners = new Set<() => void>()

function set(next: State) {
  state = next
  listeners.forEach((listener) => listener())
}

/** Claims of the access token, for display and routing; only the server verifies it. */
function claims(token: string): Record<string, unknown> {
  const payload = token.split(".")[1] ?? ""
  const bytes = Uint8Array.from(atob(payload.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0))
  return JSON.parse(new TextDecoder().decode(bytes)) as Record<string, unknown>
}

function fromOidc(user: User): State {
  const { profile } = user
  const tenant = claims(user.access_token).tenant_id
  return {
    status: "signed-in",
    token: user.access_token,
    account: {
      username: profile.preferred_username ?? profile.sub,
      name: profile.name ?? profile.preferred_username ?? "",
      email: profile.email ?? "",
      emailVerified: profile.email_verified ?? false,
      tenantId: typeof tenant === "string" ? tenant : undefined,
      signedInAt: profile.auth_time ? new Date(profile.auth_time * 1000).toISOString() : undefined,
    },
  }
}

function demoState(username: string | null): State {
  const found = DEMO_ACCOUNTS.find((a) => a.username === username)
  if (!found) return { status: "signed-out" }
  return {
    status: "signed-in",
    token: `dev-${found.username}`,
    account: { username: found.username, name: found.name, email: found.email, emailVerified: true, tenantId: "demo" },
  }
}

let renewal: Promise<void> | undefined

/**
 * Gets a new access token; callers at the same time share one request. The session ends
 * only when Keycloak refuses or there is nothing to renew with: while it cannot be
 * reached the page stays, with what the user typed, and the next call tries again.
 */
function renew(): Promise<void> {
  renewal ??= (async () => {
    try {
      const user = await manager?.getUser()
      if (user?.refresh_token) await manager?.signinSilent()
      else await manager?.removeUser()
    } catch (error) {
      if (error instanceof ErrorResponse) await manager?.removeUser()
    } finally {
      renewal = undefined
    }
  })()
  return renewal
}

const expired = async () => (await manager?.getUser())?.expired ?? false

/** Restores the session of this tab. Call once, after the configuration is loaded. */
export async function startAuth(): Promise<void> {
  const config = webConfig()
  if (config.sign_in === "demo") return set(demoState(sessionStorage.getItem(DEMO_KEY)))
  manager = new UserManager({
    authority: config.oidc_authority ?? "",
    client_id: config.client_id ?? "votehub-web",
    redirect_uri: `${location.origin}/auth/callback`,
    post_logout_redirect_uri: `${location.origin}/sign-in`,
    scope: "openid profile email",
    userStore: new WebStorageStateStore({ store: sessionStorage }),
    automaticSilentRenew: false,
  })
  manager.events.addUserLoaded((user) => set(fromOidc(user)))
  manager.events.addUserUnloaded(() => set({ status: "signed-out" }))
  manager.events.addAccessTokenExpiring(() => void renew())
  // After the computer slept, or when the renewal before the expiry failed.
  manager.events.addAccessTokenExpired(() => void renew())
  let user = await manager.getUser()
  if (user?.expired) {
    user = user.refresh_token ? await manager.signinSilent().catch(() => null) : null
    if (!user) await manager.removeUser()
  }
  set(user ? fromOidc(user) : { status: "signed-out" })
}

export async function accessToken(): Promise<string | undefined> {
  if (await expired()) await renew()
  return state.status === "signed-in" ? state.token : undefined
}

/** The server refused a token: the session is over in this tab, unless the token is only out of date. */
export async function sessionRejected(token: string): Promise<void> {
  if (state.status !== "signed-in" || state.token !== token) return
  if (!manager) signOutDemo()
  else if (await expired()) await renew()
  else await manager.removeUser()
}

/** Goes to Keycloak; `provider` skips its page and opens the social provider. */
export async function signIn(returnTo: string, provider?: string): Promise<void> {
  await manager?.signinRedirect({
    state: { returnTo },
    extraQueryParams: provider ? { kc_idp_hint: provider } : undefined,
  })
}

let callback: Promise<string> | undefined

/** Finishes the redirect from Keycloak; returns where the user wanted to go. */
export function finishSignIn(): Promise<string> {
  // One use per code: React may run the effect that calls this twice.
  callback ??= (async () => {
    const user = await manager?.signinRedirectCallback()
    const wanted = (user?.state as { returnTo?: unknown } | undefined)?.returnTo
    return typeof wanted === "string" && wanted.startsWith("/") && !wanted.startsWith("//") ? wanted : "/"
  })()
  return callback
}

export function signInDemo(username: string): void {
  sessionStorage.setItem(DEMO_KEY, username)
  set(demoState(username))
}

function signOutDemo() {
  sessionStorage.removeItem(DEMO_KEY)
  set({ status: "signed-out" })
}

export async function signOut(): Promise<void> {
  if (manager) await manager.signoutRedirect()
  else signOutDemo()
}

/** Gets a token with the user's new claims (after the organization was created). */
export async function renewToken(): Promise<void> {
  await manager?.signinSilent()
}

export function useAuth(): State {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => state,
  )
}
