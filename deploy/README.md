# Deploying VoteHub

| Start | Where it runs | Sign-in | Data at the first start |
|-------|---------------|---------|-------------------------|
| [`make demo-switch`](compose/README.md) | Your computer, ports 8053–8058 | none: switch between the demo users | demo organizations |
| [`make demo-accounts`](compose/README.md) | Your computer, ports 8063–8068 | Keycloak, one public password | demo organizations |
| [`make prod`](compose/README.md) | Your computer, ports 8073–8078 | Keycloak | none |
| [`make kind-up`](helm/votehub/README.md) | Your computer, a Kubernetes cluster in Docker | Keycloak, one public password | demo organizations |
| [`helm install`](helm/votehub/README.md) | Your Kubernetes cluster | Keycloak | none |
| [`votehub.sh start`](digitalocean/README.md) | One DigitalOcean Droplet, at your domain | Keycloak | none |

Only the DigitalOcean deployment and the Helm chart with an ingress are made to be reached
from the internet; the others listen on `127.0.0.1`.

Those outside Kubernetes are Docker Compose projects built on [compose/compose.yaml](compose/compose.yaml), which
is `make prod` as it stands: no users, and no default for any secret. The others each add a
file with what differs, so a demo password cannot slip into a real deployment.

## Images

[docker](docker/) holds the two images they run. The `make` commands build them on
your computer; the [Images workflow](../.github/workflows/images.yml) builds and publishes them for
DigitalOcean.

| Dockerfile | Contents | Settings |
|------------|----------|----------|
| `votehub-server.Dockerfile` | `votehub-server` with all gears and the files of `config/` | `VOTEHUB_CONFIG` selects the configuration file |
| `web.Dockerfile` | The web UI on nginx (`web-nginx.conf.template`), which passes `/cf/` to the server | `VOTEHUB_API_URL`, `SIGN_IN`, `OIDC_AUTHORITY`, `MAIL_URL` |

The [Helm chart](helm/votehub/README.md) runs the same images. Why it is one server pod and not
one for each gear: [ADR-0015](../docs/ADR/0015-deployment-profiles.md).
