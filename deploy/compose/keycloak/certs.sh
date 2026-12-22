#!/usr/bin/env bash
# Creates a CA and Keycloak's certificate in the `certs` volume, once.
set -euo pipefail
cd /certs
[ -f keycloak.crt ] && exit 0
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -subj "/CN=VoteHub launcher CA" \
  -keyout /tmp/ca.key -out ca.crt \
  -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign"
openssl req -newkey rsa:2048 -nodes -subj "/CN=keycloak" -keyout keycloak.key -out /tmp/keycloak.csr
openssl x509 -req -in /tmp/keycloak.csr -CA ca.crt -CAkey /tmp/ca.key -CAcreateserial \
  -CAserial /tmp/ca.srl -days 3650 -out /tmp/keycloak.crt \
  -extfile <(printf 'subjectAltName=DNS:keycloak\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n')
# Keycloak runs as another user. The CA's own key is dropped with this container.
chmod 644 keycloak.key ca.crt
mv /tmp/keycloak.crt keycloak.crt
