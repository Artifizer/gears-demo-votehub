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
  `http://localhost:8180/realms/votehub`, `client_id` `votehub-web`, `response_type`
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
* **Social login** (phase 6): GitHub and Google identity providers, each enabled only when
  its client id is configured. First broker login links to an existing user only on a
  verified email; a new user is sent to `/signup/social` and finished by `vh-onboarding`
  (DESIGN §6.5, ADR-0018). Social login is the one feature that needs the internet.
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
caller holds a role. The wire format (path parameter on tenant-scoped routes or a header
set by the SPA) is **to confirm** in phase 5; DESIGN §6.2 calls it "the platform's tenant
context selection", and the gears-rust `SecurityContext` has no context-tenant field.

## Configuration

### Keycloak realm (shipped in phase 0)

`deploy/compose/keycloak/votehub-realm.json`, imported by the launcher
(`deploy/compose/compose.yaml`: `quay.io/keycloak/keycloak:26.8.4`,
`start-dev --import-realm`, port 8180, SMTP to Mailpit):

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
`http://localhost:5173` (Vite) and `http://localhost:8080` (web container), and one
protocol mapper:

```json
{ "name": "tenant_id", "protocolMapper": "oidc-usermodel-attribute-mapper",
  "config": { "user.attribute": "tenant_id", "claim.name": "tenant_id",
              "access.token.claim": "true", "id.token.claim": "true" } }
```

The declarative user profile adds `tenant_id` and `demo_role`, both viewable and editable
by admins only. Demo users (password `votehub-demo`, local launcher only):
`platform.admin` (root, `product_admin`), `nb.admin` and `sg.admin` (`tenant_admin` of
their university), `nb.manager` (`election_manager`), `nb.voter1`–`nb.voter3` (`voter`,
Faculty of Engineering). Tenant ids match the static tree in `config/*.yaml`.

### Gateway and AuthN (phase 0)

```yaml
api-gateway:
  config:
    auth_disabled: true        # phase 6: false
static-authn-plugin:
  config:
    vendor: "constructorfabric"
    priority: 100
    mode: accept_all
```

### Gateway and AuthN (phase 6 target)

Keys from the OIDC plugin's `OidcAuthNGearConfig`; values to confirm when wired:

```yaml
api-gateway:
  config:
    auth_disabled: false
oidc-authn-plugin:
  config:
    vendor: "constructorfabric"
    priority: 50
    jwt:
      supported_algorithms: ["RS256"]
      trusted_issuers:
        - issuer: "http://localhost:8180/realms/votehub"
          discovery_url: "http://keycloak:8180/realms/votehub"   # see Open points
      claim_mapping:
        subject_id: "sub"
        subject_tenant_id: "tenant_id"
        token_scopes: "scope"
      require_audience: false   # true once the realm adds an audience mapper
```

`static-authn-plugin` and its crate are dropped from `registered_gears.rs` and
`Cargo.toml` at the same time.

## Phase-0 state vs. target

| Aspect | Phase 0 (now) | Phase 6+ |
|--------|---------------|----------|
| Gateway | `auth_disabled: true`: the gateway injects a default `SecurityContext` (root tenant, toolkit-security `DEFAULT_TENANT_ID`) with no tenant filtering and does not call the AuthN Resolver | `auth_disabled: false`; every protected route needs a valid Keycloak JWT |
| AuthN plugin | `static-authn-plugin` (`accept_all`) linked as a stand-in | `oidc-authn-plugin` |
| Keycloak | realm imported, demo users, verify email, reset password, brute force, password policy (length 12, not username/email), SSO idle 30 min / max 10 h, SMTP to Mailpit | plus VoteHub login theme, GitHub/Google brokers, common-password list, `user_type` mapper |
| SPA | none | `apps/web-mock` with `oidc-client-ts` |
| Users | imported with the realm | provisioned through AM (see [users-and-groups.md](users-and-groups.md)) |
| Sub-tenant context | not used | organization switcher → context tenant |

## Testing

* Phase 0: `testing/e2e/smoke.py` checks that the server starts and serves
  `/cf/openapi.json` and `/cf/docs` (no tokens involved); `every_shipped_config_parses` covers the gateway config.
* Phase 6, API e2e: no token → `401`; token from another issuer, expired token, token
  without `tenant_id` → `401`; demo user token → `SecurityContext` with the right tenant
  (observable through a tenant-scoped read); unverified user cannot obtain a token.
* Phase 6, UI e2e (Playwright against the launcher): sign-in and sign-out with PKCE;
  forgot password via Mailpit; brute-force lockout after 5 failures; organization switcher
  changes the data shown without a new sign-in.
* CI: a mocked OIDC provider stands in for GitHub/Google (ADR-0018).

## Open points

* DESIGN §17 (3): one realm decided for the demo; follow the Keycloak IdP plugin if it
  requires otherwise. Note that the plugin isolates tenants in a shared realm with
  per-tenant groups under `/tenants` and the `tenant_id` attribute (DESIGN §6.2).
* DESIGN §17 (5): social sign-up and brokered-identity linking outside AM's IdP contract.
* Realm gaps against the PRD, to add in phase 6: the common-password list of
  VH-AUTH-007 (Keycloak's `passwordBlacklist` needs a file in the image), VoteHub theme, GitHub and
  Google brokers (VH-AUTH-004, VH-AUTH-006), the `user_type` mapper the Keycloak IdP
  plugin expects, an audience mapper so `require_audience` can be turned on (gears-rust
  epic #6433), TOTP for product administrators (VH-AUTH-009, Next).
* Issuer vs. back-channel URL: tokens carry `iss` `http://localhost:8180/realms/votehub`
  (`KC_HOSTNAME`), while `votehub-server` in the compose network reaches Keycloak as
  `keycloak:8180`. Whether discovery and JWKS fetched through `discovery_url` work with
  that split (or Keycloak needs a back-channel hostname setting) is to confirm.
* Interim roles: ADR-0004 maps roles from IdP group claims; the phase-0 realm stores
  `demo_role` as an attribute without a mapper, so it is not in tokens yet.
* DESIGN §17 (10): wire format of the context tenant.
