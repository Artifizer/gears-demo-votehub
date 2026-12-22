#!/usr/bin/env bash
# Gives a running Keycloak the GitHub and Google settings of the env file.
#   social-sign-in.sh <docker compose command...>
# Called by votehub.mk and deploy/digitalocean/votehub.sh after each start: Keycloak reads
# its realm file, and the settings in it, only when it first creates the realm. A provider
# without a client id in the env file is left as it is.
set -euo pipefail

[ $# -ge 1 ] || {
  echo "usage: social-sign-in.sh <docker compose command...>" >&2
  exit 1
}

"$@" exec -T keycloak bash -s <<'KEYCLOAK'
set -euo pipefail
export KC_CLI_PASSWORD=$KC_BOOTSTRAP_ADMIN_PASSWORD
config=$(mktemp)
trap 'rm -f "$config"' EXIT
kcadm() { /opt/keycloak/bin/kcadm.sh "$@" --config "$config" </dev/null; }
signed_in=
# Quoted: kcadm reads a bare value of digits as a number.
apply() { # alias, enabled, client id, client secret
  case $3 in '' | unset) return ;; esac
  case $3$4 in *[\"\\]*) echo "votehub: the $1 client id or secret has a quote or backslash" >&2; exit 1 ;; esac
  if [ -z "$signed_in" ]; then
    kcadm config credentials --server http://localhost:8076 --realm master --user admin 2>/dev/null
    signed_in=yes
  fi
  kcadm update "identity-provider/instances/$1" -r votehub -s "enabled=$2" \
    -s "config.clientId=\"$3\"" -s "config.clientSecret=\"$4\""
  echo "votehub: sign-in with $1: enabled=$2"
}
apply github "$GITHUB_ENABLED" "$GITHUB_CLIENT_ID" "$GITHUB_CLIENT_SECRET"
apply google "$GOOGLE_ENABLED" "$GOOGLE_CLIENT_ID" "$GOOGLE_CLIENT_SECRET"
KEYCLOAK
