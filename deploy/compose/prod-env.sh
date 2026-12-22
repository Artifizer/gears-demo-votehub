#!/usr/bin/env bash
# Creates the settings of `make prod` (.env.prod) with generated passwords, once.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

if [ -f .env.prod ]; then
  # Files made before VoteHub encrypted secret ballots lack the key.
  if ! grep -q '^BALLOT_SEALING_KEY=' .env.prod; then
    printf '\nBALLOT_SEALING_KEY=%s\n' "$(openssl rand -hex 24)" >>.env.prod
    echo "Added BALLOT_SEALING_KEY to deploy/compose/.env.prod: update your copy of the file."
  fi
  exit 0
fi

# The databases keep the passwords they were created with, so new ones would lock VoteHub out.
if docker volume inspect votehub-prod_postgres-data >/dev/null 2>&1; then
  cat >&2 <<'TEXT'
votehub: deploy/compose/.env.prod is missing, but the data of an earlier `make prod` exists
and needs the passwords from that file. Restore the file from a backup. If you do not need
the data, delete it first: docker volume rm votehub-prod_postgres-data
TEXT
  exit 1
fi

draft=$(mktemp .env.prod.XXXXXX)
trap 'rm -f "$draft"' EXIT
while IFS= read -r line; do
  case $line in
    POSTGRES_PASSWORD= | KEYCLOAK_*= | PLATFORM_ADMIN_*= | BALLOT_SEALING_KEY=) line+=$(openssl rand -hex 24) ;;
  esac
  printf '%s\n' "$line"
done <prod.env.example >"$draft"
mv "$draft" .env.prod
echo "Created deploy/compose/.env.prod with generated passwords. Keep a copy: the data needs them."
