#!/usr/bin/env bash
# Registers the platform administrator, or gives them a new one-time password.
#   platform-admin.sh register|reset-password <VoteHub URL> <docker compose command...>
# Called by votehub.mk and deploy/digitalocean/votehub.sh. Whoever may run Docker on the
# machine may run it; it needs no VoteHub password.
set -euo pipefail

# Fixed by the realm file and by config/docker.yaml, which gives this user product_admin.
admin_id=00000000-7668-5b42-9538-61646d696e00

die() {
  echo "votehub: $*" >&2
  exit 1
}

[ $# -ge 3 ] || die "usage: platform-admin.sh register|reset-password <url> <docker compose command...>"
mode=$1 url=$2
shift 2
email='' first='' last=''
case $mode in
  register)
    read -rp "Email: " email
    read -rp "First name: " first
    read -rp "Last name: " last
    [[ $email == ?*@?*.?* ]] || die "'$email' is not an email address"
    if [ -z "$first" ] || [ -z "$last" ]; then die "the name is missing"; fi
    ;;
  reset-password) ;;
  *) die "unknown command '$mode'" ;;
esac
[ -n "$("$@" ps -q --status running keycloak)" ] || die "Keycloak is not running: start VoteHub first"
password=$(openssl rand -hex 12)

# The password must be changed at the first sign-in. Open sessions end, and a lock after
# too many failed attempts is lifted.
"$@" exec -T keycloak bash -s -- "$mode" "$admin_id" "$password" "$email" "$first" "$last" <<'KEYCLOAK'
set -euo pipefail
export KC_CLI_PASSWORD=$KC_BOOTSTRAP_ADMIN_PASSWORD
config=$(mktemp)
trap 'rm -f "$config"' EXIT
kcadm() { /opt/keycloak/bin/kcadm.sh "$@" --config "$config" </dev/null; }
kcadm config credentials --server http://localhost:8076 --realm master --user admin
if [ "$1" = register ]; then
  kcadm update "users/$2" -r votehub -s "email=$4" -s emailVerified=true \
    -s "firstName=$5" -s "lastName=$6"
elif ! kcadm get "users/$2" -r votehub --fields enabled | grep -q true; then
  echo "votehub: no platform administrator is registered yet" >&2
  exit 1
fi
kcadm set-password -r votehub --userid "$2" --new-password "$3" --temporary
kcadm update "users/$2" -r votehub -s enabled=true
kcadm create "users/$2/logout" -r votehub
kcadm delete "attack-detection/brute-force/users/$2" -r votehub
KEYCLOAK
cat <<TEXT

The platform administrator can sign in.
  Address      $url
  Username     platform.admin (or the email address)
  Password     $password   (asks for a new one at the first sign-in)
TEXT
