# VoteHub

VoteHub is the demo application for
[Gears Platform 1.0](https://github.com/constructorfabric/gears-rust/issues/6713): online
voting for organizations, built from gears.

## Run the demo

You need Docker with Compose, running, and `make`. From the repository root:

```bash
make demo
```

`make demo` is the quick way to look around: one UI in which you act as any demo user,
without passwords. `make prod` runs the same VoteHub with real sign-in instead (see below).

This builds the server and the web UI, starts them with everything they depend on, and
returns when all services are healthy. The first build compiles the server, so it takes
much longer than later ones. Then open <http://localhost:8068>.

| Command | What it does |
|---------|--------------|
| `make demo` | Starts the demo; run it again to rebuild after a change |
| `make demo-logs` | Follows the logs |
| `make demo-down` | Stops the demo and keeps its data |
| `make demo-clean` | Stops the demo and **deletes its data** |

To act as someone else, open the menu with your name and select **Switch user**. The server
applies the roles and the organization of that user, as if they had signed in. Users you
invite and organizations you create are saved, but only the demo users can be switched to.

Screens with a `MOCK` badge show sample data; the rest use the real server.

## Run with real sign-in

```bash
make prod
```

Users sign in through Keycloak and see only their own organization. It has the same
commands (`make prod-logs`, `prod-down`, `prod-clean`), its own data and its own ports:
8073–8078, where the demo has 8063–8068. Both can run at the same time.

1. Open <http://localhost:8078> and select **Sign in**.
2. On the Keycloak page, enter a username from the table and the password `votehub-demo`.

| Username | Name | Organization | Roles |
|----------|------|--------------|-------|
| `platform.admin` | Paul Adams | VoteHub Platform | product admin |
| `nb.admin` | Tara Allen | Northbridge University | tenant admin, voter |
| `nb.manager` | Marcus Okafor | Northbridge University | election manager, voter |
| `nb.eng.admin` | Tina Archer | Faculty of Engineering (Northbridge) | tenant admin, voter |
| `nb.voter1` | Vera Chen | Faculty of Engineering (Northbridge) | voter |
| `nb.voter2` | Victor Patel | Faculty of Engineering (Northbridge) | voter |
| `nb.voter3` | Vincent Garcia | Faculty of Engineering (Northbridge) | voter |
| `sg.admin` | Tom Abbott | Southgate University | tenant admin, election manager |

What each role is for:

* **voter**: takes part in elections.
* **election manager**: creates and manages elections.
* **tenant admin**: manages an organization's users, groups, faculties, roles and license.
* **product admin**: administers the platform across organizations.

**To switch users**, open the menu with your name, select **Sign out**, and sign in again.
**To use two users at once**, open the second one in a private window or another browser
profile.

You can also use an account of your own:

* **New organization**: select **Create an organization** on the sign-in page, then open
  the confirmation mail in Mailpit (<http://localhost:8075>), which catches the demo's
  mail locally.
* **Social account**: select **Continue with Demo social account** and sign in as
  `olive.octo` / `votehub-demo`.

These accounts and passwords are for the local demo only.

### If sign-in fails

If VoteHub was first started before phase 6, its saved Keycloak data is out of date. Reset
it with `make prod-clean`, which **deletes all its local data**, then run `make prod`.

## Deploy it

| Where | What you get | Guide |
|-------|--------------|-------|
| Your computer | `make demo` and `make prod`, as above | [deploy/compose](deploy/compose/README.md) |
| DigitalOcean | One Droplet with your domain, HTTPS and no demo users | [deploy/digitalocean](deploy/digitalocean/README.md) |

[deploy/README.md](deploy/README.md) compares them and explains what they share.

## More

* [Launcher guide](deploy/compose/README.md): all services of `make demo` and `make prod`,
  administrator logins, ports and passwords
* [Plan](docs/PLAN.md), [requirements](docs/PRD.md), [design](docs/DESIGN.md) and
  [decisions](docs/ADR/README.md)
* [Rules for contributors](AGENTS.md)
