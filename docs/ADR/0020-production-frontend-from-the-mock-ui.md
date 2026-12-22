---
status: proposed
date: 2026-12-22
---

# ADR-0020: The production frontend grows out of the mock UI

**ID**: `vh-adr-production-frontend-from-the-mock-ui`

## Context and Problem Statement

`apps/web-mock` began as a clickable mock (ADR-0010). Gear by gear its screens were connected
to the real API, and it is now the web UI of every deployment. Only the tenant's *Audit* page
and *Recent activity* still show mock data; they wait for the platform's audit gear. PLAN
phase 9 foresees a production frontend in `apps/web` that reuses the client and the design
tokens. Is that a new application, or this one without its mocks?

## Decision Drivers

* The screens, the typed client, sign-in, live updates and the browser tests exist and work.
* Two frontends for the same screens would have to be changed together.
* Production code must not contain demo data, and its types should come from the API:
  36 source files use types from `src/mocks/types.ts`.
* The offline mode (`npm run dev:mock`) shows the screens without a server.

## Considered Options

1. **Promote**: move `apps/web-mock` to `apps/web` and take the mocks out of it.
2. **New application** in `apps/web` that takes over the client and the design tokens; the
   mock stays as a prototype.
3. **Keep** `apps/web-mock` as it is, under its present name.

## Decision Outcome

Proposed: option 1, in steps that each leave the UI working:

1. Move the types the screens use out of `src/mocks` into the modules of `src/api`, so that
   nothing outside the mocks imports them.
2. Load the mock functions only in mock mode, and check that a production build contains none
   of their data.
3. Rename `apps/web-mock` to `apps/web`, with the paths in Docker, Make, CI and the docs.
4. Replace the last two mocked screens when the audit gear is available. Until then a
   production build leaves them out instead of showing invented entries.

Whether Product Admin becomes an application of its own (ADR-0009) stays open; it does not
depend on this decision.

### Consequences

* Good: one frontend, with its tests; no second implementation of the ballot or of sign-in.
* Good: demo data can no longer reach production by mistake.
* Bad: the rename touches many files and conflicts with open branches, so it followed the
  merge of those. Steps 1 to 3 are done; step 4 waits for the audit gear.
* Bad: choices made for a mock stay until somebody revises them.

### Confirmation

`npm run check` fails when a file other than the switch `src/api/mock.ts` imports from
`src/mocks`. `npm run build` fails when the built files contain a text that only the mocks
have (`scripts/check-mocks.mjs`). `e2e/local/no-mocks.spec.ts` checks the production build in
the browser and `e2e/mock` the offline mode.

## Traceability

PLAN phase 9; ADR-0009, ADR-0010; DESIGN §13.
