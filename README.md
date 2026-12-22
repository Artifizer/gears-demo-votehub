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
much longer than later ones. Then open <http://localhost:8078>.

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
commands (`make prod-logs`, `prod-down`, `prod-clean`) and its own data. Both use the same
ports, so starting one stops the other; the data of both stays.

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

## Run on DigitalOcean

One Droplet runs everything: the web UI, the server, Keycloak and PostgreSQL, behind HTTPS.
Unlike `make prod` it has no demo users and every password is generated.

You need a DigitalOcean account, a domain whose DNS you can edit, and an account with a
mail provider. DigitalOcean [blocks SMTP ports 25, 465 and 587](https://docs.digitalocean.com/support/why-is-smtp-blocked/)
on Droplets, so choose a provider that offers another port, usually 2525.

### Publish the images

The Droplet is too small to compile the server, so GitHub does it: the **Images** workflow
([images.yml](.github/workflows/images.yml)) builds every commit on `main` and publishes
the images in the GitHub Container Registry. Once, after its first run, open the packages
`server` and `web` of the repository on GitHub and set **Package settings → Change
visibility** to *Public*, so that the Droplet can download them. GitHub cannot make them
private again.

### Start it

1. In the DigitalOcean control panel, create a **Droplet** with Ubuntu 24.04, the Basic
   plan with 1 vCPU and 2 GB of memory (`s-1vcpu-2gb`), and your SSH key.
2. Under **Networking → Firewalls**, create a firewall for the Droplet that allows inbound
   TCP 22, 80 and 443 only.
3. At your DNS provider, add an **A record** for your domain, for example
   `vote.example.com`, with the Droplet's IP address. Continue once
   `dig +short vote.example.com` prints that address: the HTTPS certificate depends on it.
4. Connect with `ssh root@<droplet-ip>`, get the code and prepare the Droplet. The last
   command installs Docker and asks for your domain:

   ```bash
   git clone https://github.com/constructorfabric/gears-demo-votehub.git /opt/votehub
   ```

   ```bash
   cd /opt/votehub && deploy/digitalocean/votehub.sh setup
   ```

5. Add your mail provider to `deploy/digitalocean/.env` (the `SMTP_` settings). The file
   also holds the generated passwords and the settings for GitHub and Google sign-in, which
   must be there before the first start.
6. Start VoteHub:

   ```bash
   deploy/digitalocean/votehub.sh start
   ```

VoteHub is now at `https://<your-domain>`. Register the platform administrator next.

To change a setting later, edit `.env` and run `votehub.sh start` again. The domain, the
generated passwords and the GitHub and Google settings are fixed at the first start.

### Register the platform administrator

On the Droplet, in `/opt/votehub`:

```bash
deploy/digitalocean/votehub.sh platform-admin
```

It asks for an email address and a name, then prints a one-time password. Sign in at
`https://<your-domain>` as `platform.admin` or with the email address; VoteHub asks for a new
password.

There is one platform administrator. Run the command again to reset a lost password or to
hand the account to someone else: the old password stops working and its sessions end.
Everybody else needs no command: an organization signs up with **Create an organization**,
and its administrator invites the users.

### Update after a code change

Push the change to the `main` branch and wait until the **Images** workflow has finished on
GitHub. Then run on the Droplet, in `/opt/votehub`:

```bash
deploy/digitalocean/votehub.sh update
```

This downloads the new version while the old one keeps running, saves a backup, and restarts
what changed, with a short interruption. If the images are not there yet, it says so and the
old version stays up: run it again later. Two things need attention afterwards:

* Webhook secrets are kept in memory only, so rotate the secret of each webhook.
* Keycloak's realm file (`deploy/compose/keycloak/votehub-realm.json`) is read only at the
  first start; later changes to it do not reach a running deployment.

To go back to the version before an update, check out its commit, then restore the backup
that the update made, because the database may have changed too:

```bash
git checkout <commit>
```

```bash
deploy/digitalocean/votehub.sh restore /var/backups/votehub/<file>.sql.gz
```

Run `git checkout main` before the next update.

### Look after it

| Command | What it does |
|---------|--------------|
| `votehub.sh compose ps` | Shows the state of the services |
| `votehub.sh compose logs -f server` | Follows the server's log (also `keycloak`, `caddy`, `mailpit`) |
| `votehub.sh backup` | Saves the databases to `/var/backups/votehub` |
| `votehub.sh restore <file>` | Replaces all data with a backup |
| `votehub.sh compose down` | Stops VoteHub and keeps its data |

* **Backups** stay on the Droplet and are never deleted: copy them elsewhere, together with
  `deploy/digitalocean/.env`, which a restore on a new Droplet needs too.
* **Memory**: VoteHub uses about 1.1 GB when few people are signed in. If it runs short,
  resize the Droplet in the control panel; nothing else has to change.
* **A fork** publishes its own images: set `VOTEHUB_IMAGES` in `.env`.
* **Mail that does not arrive**: run `ssh -L 8075:localhost:8075 root@<droplet-ip>` on your
  computer and open <http://localhost:8075>. It shows the mail of the last seven days, also
  when no provider is set. Errors of the provider are in the `mailpit` log.
* **Open sign-up**: anybody can create an organization. Set `ALLOW_SELF_REGISTRATION=false`
  to stop that. VoteHub accepts 20 sign-ups per hour in total, because behind the proxy all
  visitors count as one address.

## More

* [Launcher guide](deploy/compose/README.md): all services, administrator logins, ports and
  passwords
* [Plan](docs/PLAN.md), [requirements](docs/PRD.md), [design](docs/DESIGN.md) and
  [decisions](docs/ADR/README.md)
* [Rules for contributors](AGENTS.md)
