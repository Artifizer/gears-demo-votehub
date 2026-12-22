// Live events in the browser: one Event Broker subscription per tab, read as server-sent
// events (DESIGN §8.5). The broker sends what the user's roles allow and what is addressed
// to the user; everything sent is absolute, so a lost event is made up for by reading again.

import { accessToken } from "@/auth/auth"

import { call, client, type Schemas } from "./client"

export interface LiveEvent {
  type: string
  data: { election_id: string; seq?: number; [field: string]: unknown }
}

export type Interests = { topic: string; types: string[] }[]

interface Listener {
  /** The stream delivers from now on: whatever was read before may be out of date. */
  onConnected: () => void
  onEvent: (event: LiveEvent) => void
  onLost: () => void
}

const AGENT = "votehub-web"
/** The broker sends a heartbeat every 5 seconds. */
const SILENCE = 20_000
const RETRY_MIN = 1_000
const RETRY_MAX = 60_000

type Frame = { kind: "event"; payload: LiveEvent } | { kind: "control"; code: string } | { kind: string }

const isEvent = (frame: Frame): frame is Extract<Frame, { payload: unknown }> => frame.kind === "event"
const isEnd = (frame: Frame) => frame.kind === "control" && "code" in frame && frame.code === "terminal"

/** The JSON body of each server-sent event of the response. */
async function* frames(body: ReadableStream<Uint8Array>, onBytes: () => void): AsyncGenerator<Frame> {
  const reader = body.pipeThrough(new TextDecoderStream() as ReadableWritablePair<string, Uint8Array>).getReader()
  let text = ""
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return
      onBytes()
      text += value
      const blocks = text.split(/\r?\n\r?\n/)
      text = blocks.pop() ?? ""
      for (const block of blocks) {
        const data = block.split(/\r?\n/).flatMap((line) => (line.startsWith("data:") ? [line.slice(5)] : []))
        if (data.length) yield JSON.parse(data.join("\n")) as Frame
      }
    }
  } finally {
    await reader.cancel().catch(() => {})
  }
}

async function join(tenantId: string, interests: Interests, signal: AbortSignal) {
  const group = await call(client.POST("/event-broker/v1/consumer-groups", { body: { client_agent: AGENT }, signal }))
  const subscription = await call(
    client.POST("/event-broker/v1/subscriptions", {
      body: {
        consumer_group: group.id,
        client_agent: AGENT,
        interests: interests.map((of) => ({
          ...of,
          subject_tenant: tenantId,
          ownership_filter: "tenant_subtree_included" as const,
          barrier_mode: "respect" as const,
        })),
      },
      signal,
    }),
  )
  // Only what happens from now on: the screens read the figures so far themselves.
  const positions: Record<string, Schemas["PositionEntryDto"][]> = {}
  for (const { topic, partition } of subscription.assigned) (positions[topic] ??= []).push({ partition, value: "latest" })
  await call(
    client.POST("/event-broker/v1/subscriptions/{id}", {
      params: { path: { id: `${subscription.id}:seek` } },
      body: { topology_version: subscription.topology_version, positions },
      signal,
    }),
  )
  return { group: group.id, subscription: subscription.id }
}

/** Best effort, also while the page goes away: the broker ends a silent subscription itself. */
async function leave({ group, subscription }: { group: string; subscription: string }) {
  await client.DELETE("/event-broker/v1/subscriptions/{id}", { params: { path: { id: subscription } }, keepalive: true }).catch(() => {})
  await client.DELETE("/event-broker/v1/consumer-groups/{id}", { params: { path: { id: group } }, keepalive: true }).catch(() => {})
}

/** One connection, from joining to its end. */
async function connect(tenantId: string, interests: Interests, listener: Listener, stop: AbortSignal) {
  const joined = await join(tenantId, interests, stop)
  const silent = new AbortController()
  let timer: number | undefined
  const alive = () => {
    window.clearTimeout(timer)
    timer = window.setTimeout(() => silent.abort(), SILENCE)
  }
  const onHide = () => void leave(joined)
  window.addEventListener("pagehide", onHide)
  try {
    alive()
    const query = new URLSearchParams({ subscription: joined.subscription })
    const response = await fetch(`/cf/event-broker/v1/events:sse?${query.toString()}`, {
      headers: { accept: "text/event-stream", authorization: `Bearer ${(await accessToken()) ?? ""}` },
      signal: AbortSignal.any([stop, silent.signal]),
    })
    if (!response.ok || !response.body) throw new Error(`The event stream answered HTTP ${response.status}`)
    listener.onConnected()
    for await (const frame of frames(response.body, alive)) {
      if (isEvent(frame)) listener.onEvent(frame.payload)
      if (isEnd(frame)) return
    }
  } finally {
    window.clearTimeout(timer)
    window.removeEventListener("pagehide", onHide)
    void leave(joined)
  }
}

/** Listens until the returned function is called, joining again whenever the stream ends. */
export function listen(tenantId: string, interests: Interests, listener: Listener): () => void {
  const stop = new AbortController()
  const run = async () => {
    let wait = RETRY_MIN
    while (!stop.signal.aborted) {
      let connected = false
      const onConnected = () => {
        connected = true
        listener.onConnected()
      }
      await connect(tenantId, interests, { ...listener, onConnected }, stop.signal).catch(() => {})
      if (stop.signal.aborted) break
      listener.onLost()
      wait = connected ? RETRY_MIN : Math.min(wait * 2, RETRY_MAX)
      // Not every tab at the same moment after a restart of the server.
      await new Promise((resolve) => setTimeout(resolve, wait * (0.5 + Math.random())))
    }
    listener.onLost()
  }
  void run()
  return () => stop.abort()
}
