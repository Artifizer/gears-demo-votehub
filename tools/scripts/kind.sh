#!/usr/bin/env bash
# VoteHub on a local Kubernetes cluster (kind): `make kind-up`, `make kind-scenario`, ...
#
#   kind.sh up        builds the images, creates the cluster and installs the chart
#   kind.sh scenario  runs the demo scenario against it
#   kind.sh logs      what the pods say, after a failure
#   kind.sh down      deletes the cluster with everything in it
#
# Its own kubeconfig, so your current context stays what it is. SIGN_IN=demo installs it
# without Keycloak.
set -euo pipefail
cd "$(dirname "$0")/../.."

CLUSTER=votehub
CHART=deploy/helm/votehub
export KUBECONFIG="$PWD/target/kind/kubeconfig"
mkdir -p "$(dirname "$KUBECONFIG")"

# The web UI, Keycloak and the receiver on the ports of ci/kind-values.yaml.
forward() {
  trap 'kill $(jobs -p) 2>/dev/null || true' EXIT
  kubectl port-forward service/web 8048:8078 >/dev/null &
  kubectl port-forward service/receiver 8044:8074 >/dev/null &
  if kubectl get service keycloak >/dev/null 2>&1; then
    kubectl port-forward service/keycloak 8046:8076 >/dev/null &
  fi
  for port in 8048 8044; do
    curl -fsS -o /dev/null --retry 30 --retry-delay 1 --retry-all-errors "http://localhost:$port/"
  done
  "$@"
}

case "${1:-}" in
  up)
    docker build -t votehub-server:kind -f deploy/docker/votehub-server.Dockerfile .
    docker build -t votehub-web:kind -f deploy/docker/web.Dockerfile .
    kind get clusters 2>/dev/null | grep -qx "$CLUSTER" || kind create cluster --name "$CLUSTER" --wait 120s
    kind export kubeconfig --name "$CLUSTER"
    kind load docker-image --name "$CLUSTER" votehub-server:kind votehub-web:kind
    helm upgrade --install votehub "$CHART" -f "$CHART/ci/kind-values.yaml" \
      --set "signIn=${SIGN_IN:-keycloak}" --wait --timeout 10m
    ;;
  scenario)
    forward python3 testing/e2e/scenario.py --web http://localhost:8048 \
      --receiver http://localhost:8044 --receiver-inside http://receiver:8074 \
      --engine "kubectl exec deploy/server -c server --"
    ;;
  logs)
    kubectl get pods -o wide
    kubectl get events --sort-by=.lastTimestamp | tail -n 40
    for of in server keycloak web postgres; do
      echo "== $of"
      kubectl logs "$(kubectl get "deploy/$of" -o name 2>/dev/null || echo "statefulset/$of")" --tail=200 || true
    done
    ;;
  down)
    kind delete cluster --name "$CLUSTER"
    ;;
  *)
    sed -n '2,12p' "$0" >&2
    exit 2
    ;;
esac
