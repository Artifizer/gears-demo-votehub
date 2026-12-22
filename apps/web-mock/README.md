# VoteHub web UI

One React application with four panels: voting (`/vote/:id`), user (`/me`), Vote Admin
(`/admin`) and Product Admin (`/product`). Sign-in, tenants, users, groups, roles, plans,
elections, voting and results are real; gears that are not built yet are played by
`src/mocks`, and their screens carry a `MOCK` badge.

| Command | What it does |
|---------|--------------|
| `npm run dev` | <http://localhost:5173> against `make run`; sign-in is a list of demo users |
| `npm run dev:mock` | the same without any server: everything is mocked |
| `npm run api:types` | regenerates `src/api/schema.d.ts` from `docs/api/openapi.json` |
| `npm run check` | types, lint, and that the generated types are current |
| `npm run e2e` | Playwright against its own server and data (needs `make build`) |
| `npm run e2e:launcher` | Playwright against a running `make prod` |

`PW_CHANNEL=chrome` makes Playwright use the installed Chrome instead of its own Chromium.

## Live and mock

`src/api/mode.ts` decides per gear. `VITE_API_<GEAR>=mock|live` changes one gear,
`VITE_API_MODE=mock` all of them. The mocks are in-memory functions behind the same
interface as the live calls, not MSW request handlers.

## Sign-in

`/config.json` says how to sign in. `"demo"` is a list of demo users, with *Switch user* in
the user menu; `"keycloak"` is the OIDC code flow with PKCE. `public/config.json` selects
the first; the nginx image writes its own from `SIGN_IN` (`make demo` or `make prod`).
