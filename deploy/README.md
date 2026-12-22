# Deploying VoteHub

| Folder | Where it runs | Sign-in | Data | Start |
|--------|---------------|---------|------|-------|
| [compose](compose/README.md) | Your computer, ports 8063–8068 | none: switch between the demo users | demo organizations | `make demo` |
| [compose](compose/README.md) | Your computer, ports 8073–8078 | Keycloak | demo organizations | `make prod` |
| [digitalocean](digitalocean/README.md) | One Droplet, at your domain | Keycloak | empty | `votehub.sh start` |

Only the DigitalOcean deployment is made to be reached from the internet. `make demo` lets
anybody act as anybody, and `make prod` uses passwords that are public in this repository;
both listen on `127.0.0.1` only.

All three are Docker Compose projects built on [compose/compose.yaml](compose/compose.yaml);
`make demo` and DigitalOcean each add a file with what differs.

## Images

[docker](docker/) holds the two images they run. `make demo` and `make prod` build them on your
computer; the [Images workflow](../.github/workflows/images.yml) builds and publishes them for
DigitalOcean.

| Dockerfile | Contents | Settings |
|------------|----------|----------|
| `votehub-server.Dockerfile` | `votehub-server` with all gears and the files of `config/` | `VOTEHUB_CONFIG` selects the configuration file |
| `web.Dockerfile` | The web UI on nginx (`web-nginx.conf.template`), which passes `/cf/` to the server | `VOTEHUB_API_URL`, `SIGN_IN`, `OIDC_AUTHORITY`, `MAIL_URL` |

A Helm chart for Kubernetes is planned:
[ADR-0015](../docs/ADR/0015-deployment-profiles.md).
