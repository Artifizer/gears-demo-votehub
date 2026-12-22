# Authentication

| | |
|---|---|
| Status | Draft (phase 3) |
| Design | [DESIGN §2.1](../DESIGN.md#21-system-context), [§4](../DESIGN.md#4-platform-gears-used), [§6.2](../DESIGN.md#62-authentication), [§6.5](../DESIGN.md#65-self-registration-email-confirmation-forgot-password-social-login), [§13](../DESIGN.md#13-frontend), [§14](../DESIGN.md#14-deployment); [ADR-0002](../ADR/0002-identity-and-tenancy-on-account-management.md), [ADR-0018](../ADR/0018-self-service-sign-up-on-keycloak-and-am.md) |
| Requirements | VH-AUTH-002, VH-AUTH-003, VH-AUTH-004, VH-AUTH-006, VH-AUTH-007, VH-AUTH-008, VH-AUTH-009 (Next), VH-ORG-009 |

## Purpose and scope

How a person signs in to VoteHub and how each API call becomes a `SecurityContext`: the
Keycloak realm, OIDC authorization code + PKCE in the SPA, the gateway's AuthN Resolver
with the OIDC AuthN plugin, acting in a sub-tenant, and the phase-0 state. Sign-up and
invitations (which create users) are in [users-and-groups.md](users-and-groups.md); the
tenant tree is in [multi-tenancy.md](multi-tenancy.md).

VoteHub writes no credential, session or password code: Keycloak owns sign-in, email
confirmation, password reset, brute-force protection and identity brokering; the platform
validates tokens.

## Model

| Piece | What it is in VoteHub |
|-------|-----------------------|
| Realm | one Keycloak realm, `votehub`, per deployment (DESIGN §17 item 3, decided for the demo) |
| Client | `votehub-web`: public OIDC client, standard flow only, PKCE `S256` |
| Token | Keycloak access token (JWT, RS256), 5-minute lifetime in the demo realm |
| `tenant_id` claim | from the user attribute of the same name, set by AM's Keycloak IdP plugin when it provisions the user |
| AuthN | `authn-resolver` gear + `oidc-authn-plugin` (gears-rust `gears/system/authn-resolver/plugins/oidc-authn-plugin`) |
| `SecurityContext` | `toolkit-security`: `subject_id` (JWT `sub`, a UUID), `subject_tenant_id` (`tenant_id` claim), `subject_type`, `token_scopes`, bearer token, expiry |

## How it works

### Sign-in

```mermaid
sequenceDiagram
    participant B as Browser (SPA, oidc-client-ts)
    participant KC as Keycloak realm votehub
    participant GW as api-gateway
    participant AN as authn-resolver + oidc-authn-plugin
    participant G as VoteHub gear
    B->>B: create code_verifier, code_challenge (S256)
    B->>KC: /protocol/openid-connect/auth?client_id=votehub-web&code_challenge=…
    KC->>KC: login page (VoteHub theme), brute-force check, required actions
    KC-->>B: redirect with code
    B->>KC: token request {code, code_verifier}
    KC-->>B: access token (sub, tenant_id), refresh token, id token
    B->>GW: /cf/... Authorization: Bearer <JWT>
    GW->>AN: authenticate bearer
    AN->>AN: issuer allowlist, JWKS signature, exp/nbf, claim mapping
    AN-->>GW: SecurityContext
    GW->>G: request + SecurityContext
```

* **SPA** (`oidc-client-ts`, DESIGN §13): a `UserManager` with `authority`
  `http://localhost:8076/realms/votehub`, `client_id` `votehub-web`, `response_type`
  `code`, scope `openid profile email`; the library creates the PKCE pair. The SPA keeps
  tokens in session storage, renews them before expiry with the refresh token, and calls
  the end-session endpoint on sign-out (VH-AUTH-008). `post_logout_redirect_uri` must
  match the client's `post.logout.redirect.uris`.
* **Required actions** run inside Keycloak before a token is issued: an unverified user
  (`VERIFY_EMAIL`) cannot obtain a token, so cannot call the API (VH-AUTH-002).
* **Forgot password** is Keycloak's own link on the sign-in page (`resetPasswordAllowed`),
  with mail through the realm's SMTP server (VH-AUTH-003). No VoteHub code.
* **Brute force**: after 5 failures the account is locked for 60 s, growing in 60 s steps up to 15 min;
  failure count reset after 12 h; no permanent lockout (realm settings below).
* **Social login**: GitHub and Google identity providers, each enabled only when its client
  id is configured, and a local demo provider (the realm `social-demo`) that needs no
  internet. First broker login links to an existing user only on a verified email. A new
  user gets a token without `tenant_id`, which the API refuses; the SPA sees that and opens
  `/sign-up/organization`, where `vh-onboarding` finishes the sign-up (DESIGN §6.5,
  ADR-0018). Where self-registration is off, that page asks them to get an invitation.
  Keycloak reads the client ids from its realm file only when it creates the realm, so
  `deploy/compose/social-sign-in.sh` applies them again after every start of the launcher
  and the DigitalOcean deployment.
* **Registration form off** (`registrationAllowed: false`): sign-up pages are VoteHub's,
  so every user is created through AM with a tenant (VH-AUTH-006).

### Token validation and the SecurityContext

The gateway calls the AuthN Resolver for every route that requires authentication; the
resolver picks the OIDC plugin by vendor and priority. The plugin
(`docs/config-example.yaml` in the plugin crate):

1. matches `iss` against `jwt.trusted_issuers` (first match wins; `none` is always
   rejected; algorithms `RS256`, `ES256`);
2. loads discovery and JWKS (cached, stale-while-revalidate when the IdP is unreachable,
   refresh on unknown `kid`), verifies signature, `exp`, `nbf` with `clock_skew_leeway`;
3. maps claims: `subject_id` ← `sub` (non-UUID rejected), `subject_tenant_id` ←
   `tenant_id` (**required**: a token without it is rejected), `token_scopes` ← `scope`.

The plugin does not check that the issuer owns the tenant in the claim; this is safe
because the `tenant_id` attribute is admin-only in the realm's user profile and is written
only by AM's IdP plugin. VoteHub gears then pass the `SecurityContext` to their PEPs; no
gear reads the JWT itself.

### Acting in a sub-tenant

`subject_tenant_id` is the user's home tenant and does not change. To work in a faculty,
the SPA's organization switcher (VH-ORG-009) sets a **context tenant** on the request; the
gear's PEP passes it to the PDP (`context_tenant_id` on the `authz-resolver-sdk` request
builder), which checks the caller's direct or inherited role there and returns the scope.
No new token and no Keycloak round trip are needed. The switcher lists tenants where the
caller holds a role. VoteHub sends no tenant header: a request names the tenant in its path,
query or body (`/tenants/{tenant_id}/users`, `tenant_id` of a group or a role assignment),
and the PDP checks the caller's role there. The gears-rust `SecurityContext` has no
context-tenant field ([PG-17](../PLATFORM-GAPS.md#pg-17)).

## Configuration

### Keycloak realm

`deploy/compose/keycloak/votehub-realm.json`, imported by the launcher
(`deploy/compose/compose.yaml`: `quay.io/keycloak/keycloak:26.8.4`,
`start --import-realm`, port 8076, SMTP to Mailpit):

```json
{
  "realm": "votehub",
  "registrationAllowed": false,
  "verifyEmail": true,
  "resetPasswordAllowed": true,
  "loginWithEmailAllowed": true,
  "duplicateEmailsAllowed": false,
  "bruteForceProtected": true,
  "failureFactor": 5,
  "waitIncrementSeconds": 60,
  "maxFailureWaitSeconds": 900,
  "accessTokenLifespan": 300,
  "passwordPolicy": "length(12) and notUsername and notEmail",
  "ssoSessionIdleTimeout": 1800,
  "ssoSessionMaxLifespan": 36000,
  "smtpServer": { "host": "mailpit", "port": "1025" }
}
```

Client `votehub-web`: `publicClient: true`, `standardFlowEnabled: true`,
`implicitFlowEnabled: false`, `directAccessGrantsEnabled: false`,
`pkce.code.challenge.method: S256`, redirect URIs and web origins for
`http://localhost:5173` (Vite) and `http://localhost:8078` (web container), and one
protocol mapper:

```json
{ "name": "tenant_id", "protocolMapper": "oidc-usermodel-attribute-mapper",
  "config": { "user.attribute": "tenant_id", "claim.name": "tenant_id",
              "access.token.claim": "true", "id.token.claim": "true" } }
```

A second mapper adds the audience `votehub-api`, which the server requires. The declarative
user profile adds `tenant_id` and `user_type`, both viewable and editable by admins only.
The login theme is `themes/votehub`. The realm file contains one person,
`platform.admin`; the other demo users are created through Account Management
([README](../../README.md#demo-users)). Two confidential clients
serve the server: `keycloak-idp-plugin-realm-admin` for Account Management's plugin and
`votehub-onboarding`, which may manage users only. Their secrets come from the environment.

### Gateway and AuthN

`auth_disabled` is `false` in every configuration. What answers differs:

| Configuration | AuthN plugin | Sign-in |
|---------------|--------------|---------|
| `config/docker.yaml` (`make prod`, `make demo-accounts`) | `oidc-authn-plugin` | Keycloak |
| `config/dev.yaml`, `config/e2e.yaml`, `config/demo.yaml` (`make demo-switch`) | `static-authn-plugin`, `mode: static_tokens` | one fixed token per demo user (`dev-<username>`); local addresses only |

Both plugins are linked; the lower `priority` wins. With `config/docker.yaml` the static plugin
has an empty token table, so it refuses everyone. Its OIDC configuration:

```yaml
oidc-authn-plugin:
  config:
    vendor: "constructorfabric"
    priority: 10
    jwt:
      supported_algorithms: ["RS256"]
      expected_audience: ["votehub-api"]
      require_audience: true
      trusted_issuers:
        - issuer_pattern: "http://localhost:[0-9]+/realms/votehub"
          discovery_url: "https://keycloak:8443/realms/votehub"
      claim_mapping:
        subject_id: "sub"
        subject_tenant_id: "tenant_id"
    http_client:
      custom_ca_certificate_paths: ["/certs/ca.crt"]
```

Browsers know Keycloak as `http://localhost:8076`, so that is the `iss` of every token. The
server fetches discovery and keys inside the compose network over HTTPS; `certs.sh`
generates the CA ([PG-12](../PLATFORM-GAPS.md#pg-12)).

## Testing

* Phase 0: `testing/e2e/smoke.py` checks that the server starts and serves
  `/cf/openapi.json` and `/cf/docs` (no tokens involved); `every_shipped_config_parses` covers the gateway config.
* API e2e (`testing/e2e/identity.py`, static tokens): no token and an unknown token are
  `401`; every demo user gets their own tenant, roles and groups.
* UI e2e against the launcher (`make demo-accounts-e2e`): sign-in and sign-out with PKCE, sign-up
  with the confirmation mail, an invitation, forgotten password, and a first social sign-in
  through the `social-demo` realm.
* Not tested automatically: the lockout after 5 failures, expired tokens, GitHub and Google.

## Open points

* DESIGN §17 (3): one realm decided for the demo; follow the Keycloak IdP plugin if it
  requires otherwise. Note that the plugin isolates tenants in a shared realm with
  per-tenant groups under `/tenants` and the `tenant_id` attribute (DESIGN §6.2).
* DESIGN §17 (5): social sign-up and brokered-identity linking outside AM's IdP contract.
* Realm gaps against the PRD: the common-password list of VH-AUTH-007 (Keycloak's
  `passwordBlacklist` needs a file in the image) and TOTP for product administrators
  (VH-AUTH-009, Next).
