import { createContext, useCallback, useContext, useLayoutEffect, useMemo, useState, type ReactNode } from "react"
import { toast } from "sonner"

import {
  AUDIENCE_SKINS,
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

/** Loads the skin of the first screen, so it paints once and in the right look. */
export async function preloadSkins() {
  const first = audienceOfPath(window.location.pathname)
  await SKINS[savedSkin(first)].load().catch(() => undefined)
  document.documentElement.dataset.skin = savedSkin(first)
  // The other audience's skin follows in the background, ready for a panel switch.
  void SKINS[savedSkin(first === "voter" ? "admin" : "voter")].load().catch(() => undefined)
}

export function SkinProvider({ children }: { children: ReactNode }) {
  const [audience, setAudience] = useState<SkinAudience>(() => audienceOfPath(window.location.pathname))
  // Voter and admin panels keep separate choices: someone with both roles sees each panel in its own skin.
  const [chosen, setChosen] = useState<Record<SkinAudience, SkinId>>(() => ({
    voter: savedSkin("voter"),
    admin: savedSkin("admin"),
  }))
  const id = chosen[audience]

  useLayoutEffect(() => {
    document.documentElement.dataset.skin = id
  }, [id])

  const setSkin = useCallback(
    (next: SkinId) => {
      if (!AUDIENCE_SKINS[audience].includes(next)) return
      // Switch once the styles are there, so the page never shows unstyled.
      SKINS[next].load().then(
        () => {
          localStorage.setItem(skinStorageKey(audience), next)
          setChosen((c) => ({ ...c, [audience]: next }))
        },
        () => toast.error(`The ${SKINS[next].name} skin could not be loaded. Try again.`),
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
