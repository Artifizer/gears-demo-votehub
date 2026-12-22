# Desktop launcher

Two flavours, started from the repository root. Each is a set of Compose files with its own
server configuration and its own data:

| | `make demo` | `make prod` |
|---|---|---|
| Sign-in | none: choose a demo user, switch in the menu with the user's name | Keycloak: password, sign-up, invitations, social login |
| Tenants | one UI acts as users of every tenant | each user sees only their own |
| Compose files | `compose.yaml` + `demo.yaml` | `compose.yaml` |
| Server configuration | `config/demo.yaml` | `config/docker.yaml` |
| Compose project (data) | `votehub-demo` | `votehub` |
| Host ports | 8063–8068 (8066 is unused) | 8073–8078 |

They can run at the same time. In `demo` anybody who reaches the server can act as anybody:
never make it reachable from outside.

Both build `votehub-server` and the web UI and start these services, all bound to
`127.0.0.1`:

| Service | `make demo` | `make prod` | Notes |
|---------|-------------|-------------|-------|
| **VoteHub web UI** | <http://localhost:8068> | <http://localhost:8078> | `apps/web-mock`, served by nginx, which passes `/cf/` to the server; screens on mock data carry a `MOCK` badge |
| VoteHub API (OpenAPI UI) | <http://localhost:8067/cf/docs> | <http://localhost:8077/cf/docs> | `votehub-server` |
| Keycloak | none | <http://localhost:8076/realms/votehub/account> | realm `votehub`, imported from `keycloak/votehub-realm.json` |
| Keycloak admin console | none | <http://localhost:8076/admin> | `admin` / `KEYCLOAK_ADMIN_PASSWORD` |
| Mailpit | <http://localhost:8065> | <http://localhost:8075> | every mail Keycloak and VoteHub send |
| Webhook receiver | <http://localhost:8064> | <http://localhost:8074> | `receiver/receiver.py`; paths ending in `/fail` answer 500 |
| OpenBao (dev mode) | <http://localhost:8063> | <http://localhost:8073> | root token `OPENBAO_DEV_ROOT_TOKEN` |
| PostgreSQL | internal | internal | inside the compose network only; databases `votehub`, `keycloak` |

Inside the compose network the ports are the same in both: a webhook to the receiver goes to
`http://receiver:8074` in either flavour.

`make demo-down` and `make prod-down` stop a flavour and keep its data; `demo-clean` and
`prod-clean` delete the data too; `demo-logs` and `prod-logs` follow the logs. Override
passwords and host ports in `deploy/compose/.env` (copy `.env.example`; never commit it);
the ports of `make demo` are the `DEMO_` settings.

## Demo users

The same accounts in both flavours. In `prod` all have the password `votehub-demo` (local launcher only; the
realm is never used outside it). The realm file contains only `platform.admin`. Onboarding
creates the rest at the first start from [`config/demo-data.json`](../../config/demo-data.json),
through Account Management, Resource Group, Access and Licensing.

| User | Name | Tenant | Role |
|------|------|--------|------|
| `platform.admin` | Paul Adams | VoteHub Platform (root) | `product_admin` |
| `nb.admin` | Tara Allen | Northbridge University | `tenant_admin`, `voter` |
| `nb.manager` | Marcus Okafor | Northbridge University | `election_manager`, `voter` |
| `nb.eng.admin` | Tina Archer | Faculty of Engineering (Northbridge) | `tenant_admin`, `voter` |
| `nb.voter1`, `nb.voter2`, `nb.voter3` | Vera Chen, Victor Patel, Vincent Garcia | Faculty of Engineering (Northbridge) | `voter` |
| `sg.admin` | Tom Abbott | Southgate University | `tenant_admin`, `election_manager` |

## Things to try with `make prod`

* **Sign up**: *Create an organization* on the sign-in page, open the confirmation mail in
  Mailpit, then sign in as the administrator of the new organization.
* **Invite**: Vote Admin → Users → *Invite user*; the mail in Mailpit sets the password.
* **Forgotten password**: the link on Keycloak's sign-in page.
* **Social login**: *Continue with Demo social account* (`olive.octo` / `votehub-demo`), a
  second local realm that plays the social provider. For GitHub and Google set the client
  ids in `.env` and add `"github"` / `"google"` to `SOCIAL_PROVIDERS`.

`make prod-e2e` runs these flows in a browser.

## Upgrading from a launcher older than phase 6

Run `make prod-clean` once. Keycloak imports a realm only when it does not exist, so an
old volume keeps the old realm, and sign-in fails. This deletes the launcher's data.

## If the server does not start after an update

When its log (`make demo-logs` or `make prod-logs`) says `incompatible_with_baseline`, the
saved data has an older form of a type that has changed since. `make demo-clean` or
`make prod-clean` **deletes that flavour's data**; then start it again.

## Limits

* Keycloak's own registration form is off by design (DESIGN §6.2): sign-up is VoteHub's.
* Browsers use Keycloak over plain HTTP on `localhost`; the server reads its signing keys
  over TLS inside the compose network, with a CA the launcher generates
  ([PG-12](../../docs/PLATFORM-GAPS.md#pg-12)).
* The per-address sign-up limit counts the nginx container as one address.
* The *Audit* page and *Recent activity* in Vote Admin are mock data.
* Webhook secrets live in memory ([PG-09](../../docs/PLATFORM-GAPS.md#pg-09)): after a
  restart of the server, rotate the secret of each webhook.
