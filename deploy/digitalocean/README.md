# VoteHub on DigitalOcean

One Droplet runs everything: the web UI, the server, Keycloak and PostgreSQL, behind HTTPS.
It is [`make prod`](../compose/README.md) with a domain, HTTPS, backups and updates: no demo
users, and every password is generated.

You need a DigitalOcean account, a domain whose DNS you can edit, and an account with a
mail provider. DigitalOcean [blocks SMTP ports 25, 465 and 587](https://docs.digitalocean.com/support/why-is-smtp-blocked/)
on Droplets, so choose a provider that offers another port, usually 2525.

## Publish the images

The Droplet is too small to compile the server, so GitHub does it: the **Images** workflow
([images.yml](../../.github/workflows/images.yml)) builds every commit on `main` and publishes
the images in the GitHub Container Registry. Once, after its first run, open the packages
`server` and `web` of the repository on GitHub and set **Package settings → Change
visibility** to *Public*, so that the Droplet can download them. GitHub cannot make them
private again.

## Start it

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
   also holds the generated passwords and the settings for GitHub and Google sign-in
   ([how to set them up](../compose/README.md#settings); the callback URL here is
   `https://<your-domain>/realms/votehub/broker/github/endpoint`).
6. Start VoteHub:

   ```bash
   deploy/digitalocean/votehub.sh start
   ```

VoteHub is now at `https://<your-domain>`. Register the platform administrator next.

To change a setting later, edit `.env` and run `votehub.sh start` again. The domain and
the generated passwords are fixed at the first start.

## Register the platform administrator

On the Droplet, in `/opt/votehub`:

```bash
deploy/digitalocean/votehub.sh platform-admin
```

It asks for an email address and a name, then prints a one-time password. Sign in at
`https://<your-domain>` as `platform.admin` or with the email address; VoteHub asks for a new
password.

Until you do this, nobody can sign in as the administrator. There is one platform
administrator at a time: to hand the account to someone else, run the command again. The old
password stops working and its sessions end.

If the administrator loses the password or is locked out, this prints a new one-time password:

```bash
deploy/digitalocean/votehub.sh reset-password
```

Everybody else needs no command: an organization signs up with **Create an organization**,
and its administrator invites the users.

## Update after a code change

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
  first start; later changes to it do not reach a running deployment. The GitHub and Google
  settings do: `votehub.sh start` applies them.

To go back to the version before an update, check out its commit, then restore the backup
that the update made, because the database may have changed too:

```bash
git checkout <commit>
```

```bash
deploy/digitalocean/votehub.sh restore /var/backups/votehub/<file>.sql.gz
```

Run `git checkout main` before the next update.

## Look after it and troubleshoot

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

## Files

| File | Purpose |
|------|---------|
| `votehub.sh` | Every command of this guide; without arguments it lists them |
| `.env.example` | The settings; `votehub.sh setup` copies it to `.env` and fills in the passwords |
| `compose.yaml` | What differs from `make prod`'s [`compose.yaml`](../compose/compose.yaml), on top of which it runs |
| `Caddyfile` | The public entrance: HTTPS, and which paths reach the web UI and Keycloak |
