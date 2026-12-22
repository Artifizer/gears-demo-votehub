import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { toast } from "sonner"

import {
  AUDIENCE_SKINS,
  DEFAULT_SKIN,
  SKINS,
  audienceOfPath,
  savedSkin,
  skinStorageKey,
  type Skin,
  type SkinAudience,
  type SkinId,
} from "./registry"

interface SkinValue {
  /** The active skin of the panel on screen. */
  skin: Skin
  /** The skins this panel's audience may choose. */
  options: Skin[]
  setSkin: (id: SkinId) => void
  setAudience: (audience: SkinAudience) => void
}

const SkinContext = createContext<SkinValue | null>(null)

/** Skins whose styles are on the page. The default needs none beyond index.css. */
const loaded = new Set<SkinId>([DEFAULT_SKIN])

async function loadSkin(id: SkinId) {
  await SKINS[id].load()
  loaded.add(id)
}

/** Loads the skin of the first screen, so it paints once and in the right look. */
export async function preloadSkins() {
  const first = savedSkin(audienceOfPath(window.location.pathname))
  await loadSkin(first).catch(() => undefined)
  document.documentElement.dataset.skin = loaded.has(first) ? first : DEFAULT_SKIN
}

export function SkinProvider({ children }: { children: ReactNode }) {
  const [audience, setAudience] = useState<SkinAudience>(() => audienceOfPath(window.location.pathname))
  // Voter and admin panels keep separate choices: someone with both roles sees each panel in its own skin.
  const [chosen, setChosen] = useState<Record<SkinAudience, SkinId>>(() => ({
    voter: savedSkin("voter"),
    admin: savedSkin("admin"),
  }))
  const [ready, setReady] = useState<ReadonlySet<SkinId>>(() => new Set(loaded))
  // Until its styles are there, or if they cannot be loaded, a saved skin gives way to the default one.
  // The saved choice stays, so the next visit tries it again.
  const id = ready.has(chosen[audience]) ? chosen[audience] : DEFAULT_SKIN
  const latestRequest = useRef<Record<SkinAudience, number>>({ voter: 0, admin: 0 })

  // The other audience's saved skin follows in the background, ready for a panel switch.
  useEffect(() => {
    for (const saved of [savedSkin("voter"), savedSkin("admin")]) {
      if (!loaded.has(saved)) loadSkin(saved).then(() => setReady(new Set(loaded)), () => undefined)
    }
  }, [])

  useLayoutEffect(() => {
    document.documentElement.dataset.skin = id
  }, [id])

  const setSkin = useCallback(
    (next: SkinId) => {
      if (!AUDIENCE_SKINS[audience].includes(next)) return
      const request = ++latestRequest.current[audience]
      const isLatest = () => latestRequest.current[audience] === request
      // Switch once the styles are there, so the page never shows unstyled.
      loadSkin(next).then(
        () => {
          setReady(new Set(loaded))
          // A slow skin must not replace one the user picked after it.
          if (!isLatest()) return
          setChosen((c) => ({ ...c, [audience]: next }))
          try {
            localStorage.setItem(skinStorageKey(audience), next)
          } catch {
            toast.warning("This browser could not save the skin. It applies until you reload the page.")
          }
        },
        () => {
          if (isLatest()) toast.error(`The ${SKINS[next].name} skin could not be loaded. Try again.`)
        },
      )
    },
    [audience],
  )

  const value = useMemo<SkinValue>(
    () => ({ skin: SKINS[id], options: AUDIENCE_SKINS[audience].map((s) => SKINS[s]), setSkin, setAudience }),
    [id, audience, setSkin],
  )
  return <SkinContext.Provider value={value}>{children}</SkinContext.Provider>
}

export function useSkin(): SkinValue {
  const ctx = useContext(SkinContext)
  if (!ctx) throw new Error("useSkin must be used inside SkinProvider")
  return ctx
}

/** Called by each panel's layout to say whose skin applies. */
export function useSkinAudience(audience: SkinAudience) {
  const { setAudience } = useSkin()
  useLayoutEffect(() => setAudience(audience), [audience, setAudience])
}
