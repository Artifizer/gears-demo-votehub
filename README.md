# VoteHub

VoteHub is the demo application for
[Gears Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/6713): online
voting for organizations, built from gears.

## Choose a setup

| Setup | Users | Sign-in | Web UI |
|-------|-------|---------|--------|
| [`make demo-switch`](#demo-switch-one-window-any-user) | demo users | none: switch between users in the menu | <http://localhost:8058> |
| [`make demo-accounts`](#demo-accounts-every-user-signs-in) | demo users | each user has an account and a password | <http://localhost:8068> |
| [`make prod`](#prod-an-empty-votehub) | only the ones you create | accounts, with passwords nobody knows in advance | <http://localhost:8078> |
| [DigitalOcean](deploy/digitalocean/README.md) | as `make prod` | as `make prod`, on the internet at your domain | `https://<your-domain>` |

The first three run on your computer, need Docker with Compose and `make`, and can be
reached from this computer only. Each has its own data and its own ports, so they can run at
the same time. The first start compiles the server, so it takes much longer than later ones.

Every setup has the same commands:

| Command | What it does |
|---------|--------------|
| `make <setup>` | Starts it and waits until it is healthy; run it again after a code change |
| `make <setup>-logs` | Follows the logs |
| `make <setup>-down` | Stops it and keeps its data |
| `make <setup>-clean` | Stops it and **deletes its data** |

Every screen uses the real server. The audit of an organization is not there yet: it waits
for the platform's audit gear.

## Demo-switch: one window, any user

For looking around: act as any demo user, without passwords.

### Set up

1. Run `make demo-switch`.
2. Open <http://localhost:8058> and choose a user from the [list](#demo-users).
3. To act as someone else, open the menu with your name and select **Switch user**.

The server applies the roles and the organization of that user, as if they had signed in.
Users you invite and organizations you create are saved, but only the demo users can be
switched to.

### Troubleshoot

* **Reset a password**: there are none, also not for the administrator, `platform.admin`.
* **Start over with fresh demo data**: `make demo-switch-clean`, then `make demo-switch`.
* Anything else: see [every setup](#every-setup).

## Demo-accounts: every user signs in

For trying sign-in, invitations and separate organizations: the same demo users, but each
signs in through Keycloak and sees only their own organization.

### Set up

1. Run `make demo-accounts`.
2. Open <http://localhost:8068> and select **Sign in**.
3. Enter a username from the [list](#demo-users) and the password `votehub-demo`.

To change users, open the menu with your name, select **Sign out**, and sign in again. To use
two users at once, open the second one in a private window or another browser profile.

You can also use an account of your own:

* **New organization**: select **Create an organization** on the sign-in page, then open
  the confirmation mail in Mailpit (<http://localhost:8065>), which catches all mail.
* **Social account**: select **Continue with Demo social account** and sign in as
  `olive.octo` / `votehub-demo`.

### Troubleshoot

* **`platform.admin` cannot sign in**: `make demo-accounts-reset-password` prints a new
  one-time password. It also lifts the lock after too many wrong passwords.
* **Another user forgot the password**: select **Forgot password?** on the sign-in page; the
  mail is in Mailpit.
* **Start over with fresh demo data**: `make demo-accounts-clean`, then `make demo-accounts`.
* Anything else: see [every setup](#every-setup).

## Prod: an empty VoteHub

VoteHub as you would run it for real: no demo users or organizations, and no password that
is written down in this repository. It listens on `localhost`; to put it on the internet,
follow the [DigitalOcean guide](deploy/digitalocean/README.md), which adds HTTPS, backups
and updates to the same setup.

### Set up

1. Run `make prod`. The first start creates `deploy/compose/.env.prod` with generated
   passwords for the databases and Keycloak. **Keep a copy of this file**: the data cannot be
   opened without it.
2. Register the platform administrator:

   ```bash
   make prod-admin
   ```

   It asks for an email address and a name, and prints a one-time password. Until you do
   this, nobody can sign in as the administrator.
3. Open <http://localhost:8078>, sign in as `platform.admin` or with the email address, and
   choose your own password.
4. Create the first organization: sign out and select **Create an organization** on the
   sign-in page. Its administrator then invites the users.

Mail (confirmations, invitations) waits in Mailpit, <http://localhost:8075>, until you set a
mail provider: fill in the `SMTP_` settings in `.env.prod` and run `make prod` again. The
file also holds the settings for sign-in with GitHub and Google;
[Settings](deploy/compose/README.md#settings) explains how to get a client id.

### Troubleshoot

* **The administrator forgot the password or is locked out**: run

  ```bash
  make prod-reset-password
  ```

  It prints a new one-time password and ends the open sessions. It needs no old password,
  only access to Docker on this computer.
* **The administrator changes**: run `make prod-admin` again and enter the new person. The
  old password and sessions stop working. There is one platform administrator at a time.
* **Another user forgot the password**: select **Forgot password?** on the sign-in page.
  Without a mail provider, the mail is in Mailpit.
* **`.env.prod` is missing**: restore your copy. Without one the data is lost to VoteHub, and
  `make prod` explains how to delete it and start over.
* **`password authentication failed` in the log**: a generated password in `.env.prod` was
  changed after the first start. Set it back.
* Anything else: see [every setup](#every-setup).

## Every setup

* **`port is already allocated`**: another program uses the port. Stop it, or choose another
  port as the [launcher guide](deploy/compose/README.md#settings) describes.
* **The start fails or a service is `unhealthy`**: `make <setup>-logs` shows why.
* **`incompatible_with_baseline` in the server's log**: the saved data was written by an
  older version that this one cannot read. If you do not need it, run `make <setup>-clean`,
  which **deletes it**, and start again.
* **Webhooks fail after a restart**: their secrets are kept in memory only. Rotate the
  secret of each webhook.

## Demo users

| Username | Name | Organization | Roles |
|----------|------|--------------|-------|
| `platform.admin` | Paul Adams | VoteHub Platform | product admin |
| `nb.admin` | Tara Allen | Northbridge University | tenant admin, voter |
| `nb.manager` | Marcus Okafor | Northbridge University | voting manager, voter |
| `nb.eng.admin` | Tina Archer | Faculty of Engineering (Northbridge) | tenant admin, voter |
| `nb.voter1` | Vera Chen | Faculty of Engineering (Northbridge) | voter |
| `nb.voter2` | Victor Patel | Faculty of Engineering (Northbridge) | voter |
| `nb.voter3` | Vincent Garcia | Faculty of Engineering (Northbridge) | voter |
| `sg.admin` | Tom Abbott | Southgate University | tenant admin, voting manager |

The demos also hold people nobody can sign in as, so that VoteHub looks used from the first
minute: colleagues and students in the two universities, and four organizations of their own,
such as Lakeside Housing Cooperative. They have voted in elections in every state: open, waiting
for their release, and released.

* As `nb.manager`, open a running election to see its turnout, or release the results of
  *Student budget allocation*.
* As `nb.voter1`, vote where others already have, and read released results.
* As `platform.admin`, look at all organizations.

All of them voted when the demo first started, so every date is from that day. The data appears
within about a minute of the first start. To change it, see the
[launcher guide](deploy/compose/README.md#demo-data).

What each role is for:

* **voter**: takes part in elections.
* **voting manager** (`election_manager` in the API): creates and manages elections, polls and surveys.
* **tenant admin**: manages an organization's users, groups, units, roles and license.
* **product admin**: administers the platform across organizations.

## More

* [Presenter guide](docs/DEMO.md): the demo scenario, step by step
* [Kubernetes](deploy/helm/votehub/README.md): the Helm chart, also on your computer
* [Deployments](deploy/README.md): how the setups are built, and the images they share
* [Launcher guide](deploy/compose/README.md): the services, ports and settings of the setups
  on your computer
* [DigitalOcean guide](deploy/digitalocean/README.md)
* [Plan](docs/PLAN.md), [requirements](docs/PRD.md), [design](docs/DESIGN.md) and
  [decisions](docs/ADR/README.md)
* [Rules for contributors](AGENTS.md)
