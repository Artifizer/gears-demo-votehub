# VoteHub on Kubernetes

A Helm chart for the same services as [`make prod`](../../compose/README.md): the server
with all gears, the web UI, PostgreSQL, Keycloak and Mailpit, with the same images and the
same configuration files.

## Try it on your computer

You need Docker, [kind](https://kind.sigs.k8s.io), Helm and kubectl.

1. Run `make kind-up`. It builds the images, creates a cluster named `votehub` and installs
   the chart with the demo users. The first run compiles the server and takes long.
2. Run `make kind-scenario`. It plays the [demo scenario](../../../docs/DEMO.md) against
   the cluster.
3. Run `make kind-down` to delete the cluster.

`SIGN_IN=demo make kind-up` installs it without Keycloak, like `make demo-switch`. The
cluster has a kubeconfig of its own, `target/kind/kubeconfig`; your current context does
not change. `make kind-logs` shows what the pods say.

## Install it on a cluster

The images are published for every commit of `main`. The names of the services are fixed,
so give each release a namespace of its own.

1. Write a `values.yaml` for the installation:

   ```yaml
   images:
     tag: <commit of main>
   webUrl: https://vote.example.org
   keycloakUrl: https://vote.example.org
   ingress:
     enabled: true
     className: nginx
     tlsSecret: vote-example-org-tls
   existingSecret: votehub-secrets
   ```

2. Create the secret `votehub-secrets` with the keys listed under `secrets` in
   [`values.yaml`](values.yaml). None has a default: the installation stops when one is
   missing.
3. Install it:

   ```bash
   helm upgrade --install votehub deploy/helm/votehub --namespace votehub --create-namespace -f values.yaml
   ```

4. Sign in as `platform.admin` with the password you chose. Nobody is asked to change it, so
   choose a strong one.

[`values.yaml`](values.yaml) describes every setting.

## Limits

* **The server is one pod.** It holds all gears, and an update restarts it. The platform
  gears VoteHub calls cannot be used from another process yet
  ([PG-11](../../../docs/PLATFORM-GAPS.md#pg-11)), so there is no pod for each gear and no
  second replica to take over.
* PostgreSQL is one pod with one volume. Back it up yourself.
* Webhook secrets live in memory ([PG-09](../../../docs/PLATFORM-GAPS.md#pg-09)): after a
  restart of the server, rotate the secret of each webhook.
