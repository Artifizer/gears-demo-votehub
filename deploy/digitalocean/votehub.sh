#!/usr/bin/env bash
# Runs VoteHub on a DigitalOcean Droplet; the README explains how to use it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

here=deploy/digitalocean
env_file=$here/.env
backups=${VOTEHUB_BACKUPS:-/var/backups/votehub}
# Fixed by the realm file and by config/docker.yaml, which gives this user product_admin.
admin_id=00000000-7668-5b42-9538-61646d696e00

usage() {
  cat <<TEXT
Usage: $here/votehub.sh <command>

  setup             Install Docker, add swap and create $env_file
  start             Start VoteHub, or apply changed settings
  platform-admin    Register the platform administrator, or replace them
  update            Get the new version, back up and restart
  backup            Save the databases to $backups
  restore <file>    Replace the databases with a backup
  compose <args>    Run docker compose, for example: compose logs -f server
TEXT
}

die() {
  echo "votehub: $*" >&2
  exit 1
}

need_env() {
  [ -f "$env_file" ] || die "$env_file is missing: run '$here/votehub.sh setup' first"
}

compose() {
  # The images are tagged with the commit they were built from.
  VOTEHUB_VERSION=$(git rev-parse HEAD) docker compose --env-file "$env_file" \
    -f deploy/compose/compose.yaml -f "$here/compose.yaml" "$@"
}

domain() {
  sed -n 's/^VOTEHUB_DOMAIN=//p' "$env_file"
}

setup() {
  [ "$(id -u)" = 0 ] || die "run setup as root"
  if ! docker compose version >/dev/null 2>&1; then
    curl -fsSL https://get.docker.com -o /tmp/get-docker.sh
    sh /tmp/get-docker.sh
    rm /tmp/get-docker.sh
  fi
  # Room for peaks: starts and updates need more than the 2 GB of a small Droplet.
  if [ -z "$(swapon --show --noheadings)" ]; then
    fallocate -l 2G /swapfile
    chmod 600 /swapfile
    mkswap /swapfile >/dev/null
    swapon /swapfile
    echo '/swapfile none swap sw 0 0' >>/etc/fstab
  fi
  create_env
}

create_env() {
  if [ -f "$env_file" ]; then
    echo "$env_file exists: kept as it is"
    return
  fi
  local name draft
  read -rp "Domain of VoteHub (for example vote.example.com): " name
  [[ $name =~ ^[a-z0-9.-]+$ ]] || die "'$name' is not a domain name"
  draft=$(mktemp "$here/.env.XXXXXX")
  while IFS= read -r line; do
    case $line in
      VOTEHUB_DOMAIN=) line+=$name ;;
      POSTGRES_PASSWORD= | KEYCLOAK_*= | PLATFORM_ADMIN_*=) line+=$(openssl rand -hex 24) ;;
    esac
    printf '%s\n' "$line"
  done <"$here/.env.example" >"$draft"
  mv "$draft" "$env_file"
  echo "Created $env_file. Add your mail provider to it, then run '$here/votehub.sh start'."
}

pull() {
  compose pull --quiet ||
    die "cannot get the images of commit $(git rev-parse --short HEAD). Has the 'Images' workflow finished on GitHub, and are its packages public?"
}

start() {
  compose up -d --wait
  # These files are mounted: an update changes them without recreating the container.
  compose restart caddy
  # Images of other versions (images.yml sets the label).
  docker image prune -af --filter label=org.opencontainers.image.title=votehub >/dev/null
  echo "VoteHub runs at https://$(domain)"
}

platform_admin() {
  local email first last password
  read -rp "Email: " email
  read -rp "First name: " first
  read -rp "Last name: " last
  [[ $email == ?*@?*.?* ]] || die "'$email' is not an email address"
  if [ -z "$first" ] || [ -z "$last" ]; then die "the name is missing"; fi
  password=$(openssl rand -hex 12)
  # The password must be changed at the first sign-in; open sessions of a predecessor end.
  compose exec -T keycloak bash -s -- "$admin_id" "$email" "$first" "$last" "$password" <<'KEYCLOAK'
set -euo pipefail
export KC_CLI_PASSWORD=$KC_BOOTSTRAP_ADMIN_PASSWORD
config=$(mktemp)
trap 'rm -f "$config"' EXIT
kcadm() { /opt/keycloak/bin/kcadm.sh "$@" --config "$config" </dev/null; }
kcadm config credentials --server http://localhost:8076 --realm master --user admin
kcadm update "users/$1" -r votehub -s "email=$2" -s emailVerified=true \
  -s "firstName=$3" -s "lastName=$4" -s enabled=true
kcadm set-password -r votehub --userid "$1" --new-password "$5" --temporary
kcadm create "users/$1/logout" -r votehub
KEYCLOAK
  cat <<TEXT

Platform administrator registered.
  Sign in at   https://$(domain)
  Username     platform.admin (or $email)
  Password     $password   (asks for a new one at the first sign-in)
TEXT
}

backup() {
  local file
  file=$backups/votehub-$(date -u +%Y%m%dT%H%M%SZ).sql.gz
  mkdir -p "$backups"
  chmod 700 "$backups"
  compose exec -T postgres pg_dumpall -U votehub --clean --if-exists | gzip >"$file.part"
  mv "$file.part" "$file"
  echo "Backup: $file"
}

restore() {
  local file=${1:-}
  [ -f "$file" ] || die "no such backup: '$file'"
  gzip -t "$file"
  read -rp "Replace all current data with $file? Type yes: " answer
  [ "$answer" = yes ] || die "nothing changed"
  compose stop caddy server keycloak
  compose up -d --wait postgres
  # The dump also drops and creates the role it is loaded with, which PostgreSQL refuses:
  # leave those lines out and stop at any other error.
  gunzip -c "$file" |
    sed -E '/^(DROP ROLE IF EXISTS|CREATE ROLE) votehub;$/d' |
    compose exec -T postgres psql -q -v ON_ERROR_STOP=1 -U votehub -d postgres >/dev/null
  pull
  start
}

update() {
  git pull --ff-only
  # Continue with the script that was just pulled.
  exec "$here/votehub.sh" apply-update
}

main() {
  local command=${1:-}
  [ $# -eq 0 ] || shift
  case $command in
    setup) setup ;;
    start) need_env && pull && start ;;
    platform-admin) need_env && platform_admin ;;
    update) need_env && update ;;
    apply-update) need_env && pull && backup && start ;;
    backup) need_env && backup ;;
    restore) need_env && restore "$@" ;;
    compose) need_env && compose "$@" ;;
    *) usage; [ -z "$command" ] || exit 2 ;;
  esac
}

main "$@"
exit
