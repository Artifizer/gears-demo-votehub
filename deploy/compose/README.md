# Desktop launcher

`make demo` (from the repository root) builds `votehub-server` and the web UI and
starts, all bound to `127.0.0.1`:

| Service | URL | Notes |
|---------|-----|-------|
| **VoteHub web UI** | <http://localhost:8078> | `apps/web-mock`, served by nginx, which passes `/cf/` to the server; screens on mock data carry a `MOCK` badge |
| VoteHub API (OpenAPI UI) | <http://localhost:8077/cf/docs> | `votehub-server` with `config/docker.yaml` |
| Keycloak | <http://localhost:8076/realms/votehub/account> | realm `votehub`, imported from `keycloak/votehub-realm.json` |
| Keycloak admin console | <http://localhost:8076/admin> | `admin` / `KEYCLOAK_ADMIN_PASSWORD` |
| Mailpit | <http://localhost:8075> | every mail Keycloak sends |
| Webhook receiver | <http://localhost:8074> | `receiver/receiver.py`; paths ending in `/fail` answer 500 |
| OpenBao (dev mode) | <http://localhost:8073> | root token `OPENBAO_DEV_ROOT_TOKEN` |
| PostgreSQL | inside the compose network only | databases `votehub`, `keycloak` |

`make demo-down` stops it and keeps the data; `make demo-clean` deletes the data too;
`make demo-logs` follows the logs. Override passwords and host ports in
`deploy/compose/.env` (copy `.env.example`; never commit it).

## Demo users

Local demo accounts, all with the password `votehub-demo` (local launcher only; the
realm is never used outside it). The realm file contains only `platform.admin`. Onboarding
creates the rest at the first start from [`config/demo-data.json`](../../config/demo-data.json),
through Account Management, Resource Group, Access and Licensing.

| User | Name | Tenant | Role |
|------|------|--------|------|
| `platform.admin` | Platform Administrator | VoteHub Platform (root) | `product_admin` |
| `nb.admin` | Priya Raman | Northbridge University | `tenant_admin`, `voter` |
| `nb.manager` | Daniel Okafor | Northbridge University | `election_manager`, `voter` |
| `nb.eng.admin` | Elena Novak | Faculty of Engineering (Northbridge) | `tenant_admin`, `voter` |
| `nb.voter1`, `nb.voter2`, `nb.voter3` | Maya Chen, Sam Patel, Leo Garcia | Faculty of Engineering (Northbridge) | `voter` |
| `sg.admin` | Tom Becker | Southgate University | `tenant_admin`, `election_manager` |

## Things to try

* **Sign up**: *Create an organization* on the sign-in page, open the confirmation mail in
  Mailpit, then sign in as the administrator of the new organization.
* **Invite**: Vote Admin → Users → *Invite user*; the mail in Mailpit sets the password.
* **Forgotten password**: the link on Keycloak's sign-in page.
* **Social login**: *Continue with Demo social account* (`olive.octo` / `votehub-demo`), a
  second local realm that plays the social provider. For GitHub and Google set the client
  ids in `.env` and add `"github"` / `"google"` to `SOCIAL_PROVIDERS`.

`make demo-e2e` runs these flows in a browser.

## Upgrading from a launcher older than phase 6

Run `make demo-clean` once. Keycloak imports a realm only when it does not exist, so an
old volume keeps the old realm, and sign-in fails. This deletes the launcher's data.

## Limits

* Keycloak's own registration form is off by design (DESIGN §6.2): sign-up is VoteHub's.
* Browsers use Keycloak over plain HTTP on `localhost`; the server reads its signing keys
  over TLS inside the compose network, with a CA the launcher generates
  ([PG-12](../../docs/PLATFORM-GAPS.md#pg-12)).
* The per-address sign-up limit counts the nginx container as one address.
* The *Audit* page and *Recent activity* in Vote Admin are mock data.
* Webhook secrets live in memory ([PG-09](../../docs/PLATFORM-GAPS.md#pg-09)): after a
  restart of the server, rotate the secret of each webhook.
