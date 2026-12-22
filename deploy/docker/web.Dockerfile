# VoteHub web UI image (desktop launcher): builds apps/web-mock and serves it with nginx.
# Build context: the repository root (`docker build -f deploy/docker/web.Dockerfile .`).
# nginx passes /cf to votehub-server.

FROM node:26-trixie-slim AS build
WORKDIR /web
COPY apps/web-mock/package.json apps/web-mock/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY apps/web-mock ./
RUN npm run build

FROM nginx:1.30.9-alpine
ENV NGINX_ENTRYPOINT_LOCAL_RESOLVERS=1 \
    NGINX_ENVSUBST_FILTER="^(NGINX_LOCAL_RESOLVERS|VOTEHUB_API_URL|SIGN_IN|OIDC_AUTHORITY|MAIL_URL)$" \
    VOTEHUB_API_URL=http://server:8077 \
    SIGN_IN=keycloak \
    OIDC_AUTHORITY=http://localhost:8076/realms/votehub \
    MAIL_URL=
COPY deploy/docker/web-nginx.conf.template /etc/nginx/templates/default.conf.template
COPY --from=build /web/dist /usr/share/nginx/html
EXPOSE 8078
HEALTHCHECK --interval=5s --timeout=3s --start-period=5s --retries=12 \
  CMD wget -q -O /dev/null http://127.0.0.1:8078/ || exit 1
