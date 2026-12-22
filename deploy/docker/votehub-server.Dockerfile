# votehub-server image (desktop launcher; the Helm charts reuse it from phase 8).
# Build context: the repository root (`docker build -f deploy/docker/votehub-server.Dockerfile .`).

# Keep in step with rust-toolchain.toml.
FROM rust:1.98.1-trixie AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake protobuf-compiler libprotobuf-dev \
 && rm -rf /var/lib/apt/lists/*
WORKDIR /src
# Install the toolchain and components from rust-toolchain.toml in a layer of their
# own, so they are downloaded again only when that file changes.
COPY rust-toolchain.toml ./
RUN rustup toolchain install && rustup show active-toolchain
COPY Cargo.toml Cargo.lock ./
COPY apps ./apps
COPY libs ./libs
COPY gears ./gears
# Every branch and worktree on this machine shares the target cache. Cargo compares file
# times, not contents, so sources older than another branch's build would look fresh:
# touch them to rebuild the workspace crates (dependencies stay cached). The lock keeps a
# parallel build from replacing the binary before it is copied.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,sharing=locked \
    find apps libs gears -type f -exec touch {} + \
 && cargo build --locked --release -p votehub-server \
 && cp target/release/votehub-server /votehub-server

FROM debian:trixie-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --create-home --home-dir /home/votehub votehub
COPY --from=build /votehub-server /usr/local/bin/votehub-server
COPY config /etc/votehub
USER votehub
ENV VOTEHUB_CONFIG=/etc/votehub/docker.yaml
EXPOSE 8077
HEALTHCHECK --interval=5s --timeout=3s --start-period=20s --retries=12 \
  CMD curl -fsS http://127.0.0.1:8077/cf/readyz || exit 1
ENTRYPOINT ["/usr/local/bin/votehub-server"]
CMD ["run"]
