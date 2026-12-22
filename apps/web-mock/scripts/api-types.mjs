// Generates src/api/schema.d.ts from the server's OpenAPI document, for the APIs the UI
// calls. `--check` fails when the checked-in file is out of date.
//
// openapi-typescript needs the TypeScript 5 compiler API, which TypeScript 7 does not
// have, so it runs from its own npm exec cache.

import { execFileSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import path from "node:path"

const SOURCE = path.resolve(import.meta.dirname, "../../../docs/api/openapi.json")
const TARGET = path.resolve(import.meta.dirname, "../src/api/schema.d.ts")
const APIS = [
  "/access/", "/account-management/", "/ballot-box/", "/elections/", "/event-broker/", "/licensing/", "/notifications/",
  "/onboarding/", "/product-admin/", "/resource-group/", "/results/",
]

const spec = JSON.parse(readFileSync(SOURCE, "utf8"))
spec.paths = Object.fromEntries(Object.entries(spec.paths).filter(([p]) => APIS.some((api) => p.startsWith(api))))

// Keep only the components those paths reach.
const kept = {}
const visit = (value) => {
  if (Array.isArray(value)) return value.forEach(visit)
  if (!value || typeof value !== "object") return
  for (const [key, child] of Object.entries(value)) {
    if (key === "$ref" && typeof child === "string") {
      const [, , kind, name] = child.split("/")
      if (kept[kind]?.[name]) continue
      kept[kind] = { ...kept[kind], [name]: spec.components[kind][name] }
      visit(kept[kind][name])
    } else visit(child)
  }
}
visit(spec.paths)
spec.components = { ...kept, securitySchemes: spec.components.securitySchemes }

const dir = mkdtempSync(path.join(tmpdir(), "votehub-api-"))
try {
  const input = path.join(dir, "openapi.json")
  const output = path.join(dir, "schema.d.ts")
  writeFileSync(input, JSON.stringify(spec))
  execFileSync(
    "npm",
    ["exec", "--yes", "--package=openapi-typescript@7.13.0", "--package=typescript@5.9.3", "--", "openapi-typescript", input, "-o", output],
    { stdio: ["ignore", "ignore", "inherit"] },
  )
  const generated = readFileSync(output, "utf8")
  if (process.argv.includes("--check")) {
    if (generated !== readFileSync(TARGET, "utf8")) {
      console.error("src/api/schema.d.ts is out of date: npm run api:types")
      process.exitCode = 1
    }
  } else writeFileSync(TARGET, generated)
} finally {
  rmSync(dir, { recursive: true })
}
