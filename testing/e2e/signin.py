"""Signs the demo users in the way the web UI of a deployment does.

`/config.json` of the web UI says how: with the fixed tokens of the demo users, or through
Keycloak's sign-in page (authorization code with PKCE).
"""
from __future__ import annotations

import base64
import hashlib
import html
import http.cookiejar
import json
import re
import secrets
import time
import urllib.error
import urllib.parse
import urllib.request

from identity import Api

PASSWORD = "votehub-demo"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


class KeycloakApi(Api):
    """Calls the API as users who sign in with a password; signs in again before a token ends."""

    def __init__(self, base: str, authority: str, client: str):
        super().__init__(base)
        self.oidc, self.client = f"{authority}/protocol/openid-connect", client
        self.tokens: dict[str, tuple[str, float]] = {}

    def token(self, user: str) -> str:
        known, until = self.tokens.get(user, ("", 0.0))
        if time.monotonic() < until:
            return known
        answer = self.sign_in(user)
        self.tokens[user] = answer["access_token"], time.monotonic() + answer["expires_in"] - 30
        return answer["access_token"]

    def sign_in(self, user: str) -> dict:
        # Keycloak's cookies are "Secure"; browsers send those to http://localhost as well.
        cookies = http.cookiejar.CookieJar(http.cookiejar.DefaultCookiePolicy(secure_protocols=("http", "https")))
        browser = urllib.request.build_opener(NoRedirect, urllib.request.HTTPCookieProcessor(cookies))
        verifier = secrets.token_urlsafe(48)
        challenge = base64.urlsafe_b64encode(hashlib.sha256(verifier.encode()).digest()).rstrip(b"=").decode()
        callback = f"{self.base}/callback"
        query = urllib.parse.urlencode({
            "client_id": self.client, "response_type": "code", "scope": "openid", "redirect_uri": callback,
            "code_challenge": challenge, "code_challenge_method": "S256", "state": secrets.token_urlsafe(8),
        })
        with browser.open(f"{self.oidc}/auth?{query}", timeout=10) as page:
            form = re.search(r'<form[^>]*action="([^"]+)"', page.read().decode())
        if not form:
            raise RuntimeError("Keycloak shows no sign-in form")
        fields = urllib.parse.urlencode({"username": user, "password": PASSWORD}).encode()
        try:
            browser.open(html.unescape(form[1]), fields, timeout=10).close()
            raise RuntimeError(f"Keycloak does not sign {user} in")
        except urllib.error.HTTPError as answer:
            address = answer.headers.get("location", "")
        code = urllib.parse.parse_qs(urllib.parse.urlsplit(address).query).get("code")
        if not code:
            raise RuntimeError(f"Keycloak does not sign {user} in")
        body = urllib.parse.urlencode({
            "grant_type": "authorization_code", "client_id": self.client, "code": code[0],
            "redirect_uri": callback, "code_verifier": verifier,
        }).encode()
        with browser.open(f"{self.oidc}/token", body, timeout=10) as answer:
            return json.load(answer)


def api_of(web: str) -> Api:
    """The API behind a web UI, with its way to sign in."""
    web = web.rstrip("/")
    with urllib.request.urlopen(f"{web}/config.json", timeout=10) as answer:  # noqa: S310
        config = json.load(answer)
    if config["sign_in"] == "demo":
        return Api(web)
    return KeycloakApi(web, config["oidc_authority"], config["client_id"])
