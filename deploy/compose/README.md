# Desktop launcher

`make demo` (from the repository root) builds `votehub-server` and starts, all bound
to `127.0.0.1`:

| Service | URL | Notes |
|---------|-----|-------|
| VoteHub API (OpenAPI UI) | <http://localhost:8087/cf/docs> | `votehub-server` with `config/docker.yaml` |
| Keycloak | <http://localhost:8180/realms/votehub/account> | realm `votehub`, imported from `keycloak/votehub-realm.json` |
| Keycloak admin console | <http://localhost:8180/admin> | `admin` / `KEYCLOAK_ADMIN_PASSWORD` |
| Mailpit | <http://localhost:8025> | every mail Keycloak sends |
| Webhook receiver | <http://localhost:8090> | `receiver/receiver.py`; paths ending in `/fail` answer 500 |
| OpenBao (dev mode) | <http://localhost:8200> | root token `OPENBAO_DEV_ROOT_TOKEN` |
| PostgreSQL | inside the compose network only | databases `votehub`, `keycloak` |

`make demo-down` stops it and keeps the data; `make demo-clean` deletes the data too;
`make demo-logs` follows the logs. Override passwords and host ports in
`deploy/compose/.env` (copy `.env.example`; never commit it).

## Demo users

Local demo accounts, all with the password `votehub-demo` (local launcher only; the
realm is never used outside it). Tenant ids match the static tenant tree in
`config/*.yaml` until Account Management takes over in phase 6.

| User | Email | Tenant | Demo role |
|------|-------|--------|-----------|
| `platform.admin` | platform.admin@votehub.example | VoteHub (root) | `product_admin` |
| `nb.admin` | admin@northbridge.example | Northbridge University | `tenant_admin` |
| `nb.manager` | manager@northbridge.example | Northbridge University | `election_manager` |
| `nb.voter1`–`nb.voter3` | voter1–voter3@northbridge.example | Faculty of Engineering (Northbridge) | `voter` |
| `sg.admin` | admin@southgate.example | Southgate University | `tenant_admin` |

## Phase-0 limits

* The server does not validate Keycloak tokens yet (`auth_disabled: true`); the OIDC
  AuthN plugin, Account Management and RBAC are wired in phase 6.
* Keycloak's own registration form is off by design (DESIGN §6.2); VoteHub sign-up
  pages arrive with `vh-onboarding`. GitHub/Google brokering and the VoteHub theme are
  phase 6 too.
* No web container yet: `apps/web-mock` arrives in phase 6.
