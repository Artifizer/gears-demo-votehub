// Keeps demo data out of production (ADR-0020). Only src/api/mock.ts may import src/mocks.
// With `--bundle` also: no text that only the mocks have is in the built files.

import { readdirSync, readFileSync } from "node:fs"
import path from "node:path"

const root = path.resolve(import.meta.dirname, "..")
const files = (dir, pattern) =>
  readdirSync(path.join(root, dir), { recursive: true })
    .filter((name) => pattern.test(name))
    .map((name) => path.join(dir, name))
const read = (file) => readFileSync(path.join(root, file), "utf8")

const MOCKS = path.join("src", "mocks") + path.sep
const SWITCH = path.join("src", "api", "mock.ts")
const sources = files("src", /\.tsx?$/).filter((file) => !file.endsWith("schema.d.ts"))
const others = sources.filter((file) => !file.startsWith(MOCKS))

const problems = others
  .filter((file) => file !== SWITCH && /["'](@\/|(\.\.?\/)+)mocks(\/[^"']*)?["']/.test(read(file)))
  .map((file) => `${file} imports src/mocks: use src/api/mock.ts`)

if (process.argv.includes("--bundle")) {
  const strings = (text) => [...text.matchAll(/"([\x20\x21\x23-\x5b\x5d-\x7e]{12,})"/g)].map((m) => m[1])
  const outside = others.map(read).join("\n")
  const demo = [...new Set(sources.filter((file) => file.startsWith(MOCKS)).flatMap((file) => strings(read(file))))].filter(
    (text) => !outside.includes(text),
  )
  const bundle = files("dist", /\.(js|html|json)$/)
  // Without either of these the check would pass by finding nothing.
  if (demo.length < 100 || !bundle.some((file) => file.endsWith(".js"))) problems.push("nothing to compare: no demo texts or no build")
  for (const file of bundle) {
    const text = read(file)
    const found = demo.filter((d) => text.includes(d))
    if (found.length) problems.push(`${file} contains ${found.length} texts of the mocks, such as "${found[0]}"`)
  }
}

if (problems.length) {
  console.error(problems.join("\n"))
  process.exit(1)
}
