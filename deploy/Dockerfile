# syntax=docker/dockerfile:1
# The Synapse home-server container (Stage L item L5.11; plan 18 §6.5; D258): one image, one port.
# It runs the relay (`sy-relay --home`), which also sends Web Push and keeps sealed git bundles.
# Nothing to configure: the defaults below are a home relay on port 18787 with its data in /data.
#
# Build it from the repository's root folder:
#   docker build -f deploy/Dockerfile -t synapse-relay .

# ---- Build: one static program (musl), with the relay's small release profile.
FROM rust:1.99-alpine AS build
# The C compiler's libc headers, for SQLite and ring. Alpine's package versions move with the
# image, so they aren't pinned here.
# hadolint ignore=DL3018
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY . .
# The desktop app isn't part of this build, and its updater comes from another repository, so it
# leaves the workspace here. Cargo.lock still pins every version the relay uses.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    sed -i 's#, "app/src-tauri"##' Cargo.toml \
    && ! grep -q 'app/src-tauri' Cargo.toml \
    && cargo build --profile relay -p sy-relay \
    && install -D -m 0755 target/relay/sy-relay /out/sy-relay \
    && install -d -m 0700 -o 65532 -g 65532 /out/data

# ---- Run: no shell, no package manager, not root.
FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /out/sy-relay /usr/local/bin/sy-relay
# A named volume starts with this folder's owner, so the relay can write to it.
COPY --from=build --chown=65532:65532 /out/data /data
# SQLite's own temporary files go beside its database, so the root file system can be read-only.
ENV SY_RELAY_HOME=1 \
    SY_RELAY_LISTEN=0.0.0.0:18787 \
    SY_RELAY_DATA=/data \
    SQLITE_TMPDIR=/data
USER 65532:65532
EXPOSE 18787
VOLUME ["/data"]
# The image has no shell or curl: the program checks itself.
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["/usr/local/bin/sy-relay", "--health"]
ENTRYPOINT ["/usr/local/bin/sy-relay"]
LABEL org.opencontainers.image.title="Synapse relay" \
      org.opencontainers.image.description="The Synapse home-server container: the relay, Web Push and sealed git bundles for your own devices. It never sees content." \
      org.opencontainers.image.source="https://github.com/snds/synapse" \
      org.opencontainers.image.documentation="https://github.com/snds/synapse/blob/main/deploy/README.md"
