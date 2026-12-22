// Webhooks and their deliveries from the Notification Manager, in the shapes the screens
// use. A secret is only ever sent, never read.

import type { AdminApi } from "@/mocks/admin-api"
import type { Delivery, Webhook, WebhookEvent } from "@/mocks/admin-data"
import { ApiError } from "@/mocks/api"

import { call, client, type Schemas } from "./client"
import { WEBHOOK_EVENT } from "./gts"

/** Rows of the delivery history. */
const HISTORY = 50

const eventName = (type: string) =>
  (Object.keys(WEBHOOK_EVENT) as WebhookEvent[]).find((name) => WEBHOOK_EVENT[name] === type) ?? "results.released"

const toWebhook = (w: Schemas["Webhook"]): Webhook => ({
  id: w.id,
  tenantId: w.owner_tenant_id,
  name: w.name,
  url: w.url,
  events: w.event_types.map(eventName),
  enabled: w.enabled,
  credentialRef: w.credential_ref ?? "",
  createdAt: w.created_at,
})

function toDelivery(d: Schemas["Delivery"]): Delivery {
  const last = d.history.at(-1)
  return {
    id: d.id,
    webhookId: d.webhook_id,
    webhook: d.webhook_name,
    event: eventName(d.event_type),
    electionId: d.test ? "test" : (d.election_id ?? ""),
    status: d.response_status ?? last?.error ?? (d.status === "pending" ? "waiting" : "not sent"),
    outcome: d.status,
    attempts: d.attempts,
    durationMs: last?.duration_ms,
    at: d.last_attempt_at ?? d.created_at,
  }
}

const one = (id: string) => ({ params: { path: { id } } })

export const webhooks: Partial<AdminApi> = {
  webhooks: async () => {
    try {
      const page = await call(client.GET("/notifications/v1/webhooks", { params: { query: { limit: 100 } } }))
      return page.items.map(toWebhook)
    } catch (e) {
      // Auditors see what was sent, not where to.
      if (e instanceof ApiError && e.status === 403) return []
      throw e
    }
  },
  deliveries: async () => {
    const page = await call(client.GET("/notifications/v1/deliveries", { params: { query: { limit: HISTORY } } }))
    return page.items.map(toDelivery)
  },
  createWebhook: async (_actorId, { name, url, events, tenantId, secret }) => {
    const event_types = events.map((e) => WEBHOOK_EVENT[e])
    await call(client.POST("/notifications/v1/webhooks", { body: { name, url, event_types, owner_tenant_id: tenantId, secret } }))
  },
  setWebhookEnabled: async (id, enabled) => {
    await call(client.PATCH("/notifications/v1/webhooks/{id}", { ...one(id), body: { enabled } }))
  },
  rotateWebhook: async (id, secret) => {
    await call(client.PATCH("/notifications/v1/webhooks/{id}", { ...one(id), body: { secret } }))
  },
  removeWebhook: async (id) => {
    await call(client.DELETE("/notifications/v1/webhooks/{id}", one(id)))
  },
  testWebhook: async (id) => toDelivery(await call(client.POST("/notifications/v1/webhooks/{id}", one(`${id}:test`)))),
}
