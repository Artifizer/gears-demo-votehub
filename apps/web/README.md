# VoteHub web UI

One React application with four panels: voting (`/vote/:id`), user (`/me`), Vote Admin
(`/admin`) and Product Admin (`/product`). All of it works on the real server. For
development without one, `src/mocks` plays the gears, and the screens carry a `MOCK` badge.

| Command | What it does |
|---------|--------------|
| `npm run dev` | <http://localhost:5173> against `make run`; sign-in is a list of demo users |
| `npm run dev:mock` | the same without any server: everything is mocked |
| `npm run api:types` | regenerates `src/api/schema.d.ts` from `docs/api/openapi.json` |
| `npm run check` | types, lint, that only `src/api/mock.ts` imports the mocks, and that the generated types are current |
| `npm run build` | the production build; fails when it contains demo data |
| `npm run e2e` | Playwright against its own server and data (needs `make build`), and against the mock mode |
| `npm run e2e:launcher` | Playwright against a running `make demo-accounts` |

`PW_CHANNEL=chrome` makes Playwright use the installed Chrome instead of its own Chromium.

## Live and mock

`src/api/mode.ts` decides per gear. `VITE_API_<GEAR>=mock|live` changes one gear,
`VITE_API_MODE=mock` all of them. The mocks are in-memory functions behind the same
interface as the live calls, not MSW request handlers.

`src/api/mock.ts` is the only way to the mocks. It loads them only when a gear is mocked, so a
production build contains neither their code nor their data. The tenant's *Audit* page and
*Recent activity* have no gear behind them yet and appear only in such a build.

## Sign-in

`/config.json` says how to sign in. `"demo"` is a list of demo users, with *Switch user* in
the user menu; `"keycloak"` is the OIDC code flow with PKCE. `public/config.json` selects
the first; the nginx image writes its own from `SIGN_IN`.
