# VoteHub on your computer

`make demo-switch`, `make demo-accounts` and `make prod` are Docker Compose projects in this
folder. The [main README](../../README.md) explains how to use each one and what to do when
something fails; this page is the reference.

| | `make demo-switch` | `make demo-accounts` | `make prod` |
|---|---|---|---|
| Sign-in | none: switch in the menu with the user's name | Keycloak, one public password | Keycloak |
| Users at the first start | [demo users](../../README.md#demo-users) | demo users | none; `make prod-admin` registers the administrator |
| Compose files | `compose.yaml` + `demo-switch.yaml` | `compose.yaml` + `demo-accounts.yaml` | `compose.yaml` |
| Settings | `demo-switch.env` | `demo-accounts.env` | `.env.prod`, generated |
| Server configuration | `config/demo.yaml` | `config/docker.yaml` | `config/docker.yaml` |
| Compose project (data) | `votehub-demo-switch` | `votehub-demo-accounts` | `votehub-prod` |

## Services

All bind to `127.0.0.1`. Never make a demo reachable from outside: in `demo-switch` anybody
can act as anybody, and the passwords of `demo-accounts` are public.

| Service | demo-switch | demo-accounts | prod |
|---------|-------------|---------------|------|
| **Web UI** (nginx, passes `/cf/` to the server) | <http://localhost:8058> | <http://localhost:8068> | <http://localhost:8078> |
| Server, [API docs](http://localhost:8057/cf/docs) at `/cf/docs` | 8057 | 8067 | 8077 |
| Keycloak, admin console at `/admin` (user `admin`, `KEYCLOAK_ADMIN_PASSWORD`) | none | <http://localhost:8066> | <http://localhost:8076> |
| Mailpit: mail of Keycloak and VoteHub | <http://localhost:8055> | <http://localhost:8065> | <http://localhost:8075> |
| Webhook receiver; paths ending in `/fail` answer 500 | <http://localhost:8054> | <http://localhost:8064> | none |
| OpenBao, dev mode (`OPENBAO_DEV_ROOT_TOKEN`) | <http://localhost:8053> | <http://localhost:8063> | none |
| PostgreSQL, databases `votehub` and `keycloak` | internal | internal | internal |

VoteHub reaches the webhook receiver as `http://receiver:8074` in both demos.

## Settings

* **prod**: edit `.env.prod` and run `make prod`. [`prod.env.example`](prod.env.example)
  describes every setting. The generated passwords and the GitHub and Google settings are
  fixed at the first start.
* **demos**: a variable of your shell wins over the `.env` file, for example
  `VOTEHUB_WEB_PORT=9058 make demo-switch`. The addresses that `make` prints stay the
  default ones.

## The platform administrator

VoteHub gives the role *product admin* to one fixed account, `platform.admin`. In prod its
account is disabled until [`platform-admin.sh`](platform-admin.sh) registers its owner. The
script works through Keycloak's own command line inside the container, so it needs access to
Docker and nothing else; the one-time password it prints must be changed at the first
sign-in. `make prod-admin`, `make prod-reset-password` and `make demo-accounts-reset-password`
call it, and so does the DigitalOcean deployment.

It signs in to Keycloak as `admin` with `KEYCLOAK_ADMIN_PASSWORD`, so do not change that
user's password in the Keycloak admin console.

## Things to try with `make demo-accounts`

* **Sign up**: *Create an organization* on the sign-in page, open the confirmation mail in
  Mailpit, then sign in as the administrator of the new organization.
* **Invite**: Vote Admin → Users → *Invite user*; the mail in Mailpit sets the password.
* **Forgotten password**: the link on Keycloak's sign-in page.
* **Social login**: *Continue with Demo social account* (`olive.octo` / `votehub-demo`), a
  second local realm that plays the social provider.

`make demo-accounts-e2e` runs these flows in a browser.

## The demo scenario

[docs/DEMO.md](../../docs/DEMO.md) tells how to present it. With either demo running:

* `make demo-switch-scenario` or `make demo-accounts-scenario` plays it as a test;
* `make demo-switch-engine-stop` and `-start`, or the same with `demo-accounts`, stop and
  start the Results Engine alone. A file in the server's container is the switch, so the
  engine also runs again after the container is recreated.

## Limits

* Keycloak's own registration form is off by design (DESIGN §6.2): sign-up is VoteHub's.
* Browsers use Keycloak over plain HTTP on `localhost`; the server reads its signing keys
  over TLS inside the compose network, with a CA the launcher generates
  ([PG-12](../../docs/PLATFORM-GAPS.md#pg-12)).
* The per-address sign-up limit counts the nginx container as one address.
* The *Audit* page and *Recent activity* in Vote Admin are mock data.
* Webhook secrets live in memory ([PG-09](../../docs/PLATFORM-GAPS.md#pg-09)): after a
  restart of the server, rotate the secret of each webhook.
