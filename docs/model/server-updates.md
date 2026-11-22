# The update helper for server apps

> **Changed 2026-11-20 (Sean's rule).** Every self-hosted product ships one service app of its own, which runs that product's updates and nothing else ([snds/app-updates `docs/self-hosting-service-apps.md`](https://github.com/snds/app-updates/blob/main/docs/self-hosting-service-apps.md)). Warpcore's is `warpcore-server`. So:
>
> - **The relay no longer updates Warpcore.** Its built-in catalog is empty. The helper below is kept for Synapse's own server parts once the relay updates itself.
> - **The engine moved.** The engine this page describes (signed channel, digest-only pulls, swap, health check, rollback, #233's registry sign-in) is now snds/app-updates `server-engine`, shared by every service app. Its offline X15e and LS18 tests moved with it.
> - **Devices → Home server is a window onto each service app** (see [Other products' service apps](#other-products-service-apps)). It shows their status, read-only, with a link to the product's own Settings → Updates. Accepting, choosing automatic and rolling back happen there.

The home-server container keeps your server apps up to date.
It offers **Check for updates**, **Restart to update** and **Roll back**, the same actions the desktop apps have.
It is off until you turn it on.

This is Stage L item L5.12 ([plan 18 §6.5](../plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D258; the U5 "servers" step of the unified updates plan; security review LS18; exit test X15e).
The code is `relay/src/updates/` in the `sy-relay` crate. It runs inside the relay ([relay.md](relay.md)) on a home relay only.

## What it does

1. **Check for updates.** It reads the app's `latest.json` from its channel on the shared release index (`snds/releases`), the same place the desktop apps publish to. It checks every signature with the app's own key. A newer, signed release is offered.
2. **Restart to update.** It checks the release again, then pulls every image by its digest. Only then does it swap each container for a new one made from the new image. The old container stays, stopped, as `<name>-previous`.
3. **It watches the new containers.** Each must pass its health check (or keep running for 10 seconds if it has none) within 2 minutes. If one fails, every service goes back to the kept version by itself, and the status says `rolled_back`.
4. **Roll back.** On request, it goes back to the kept version. Nothing is pulled.

It keeps exactly one earlier version. The next update replaces it.

## What it never does (LS18)

| Rule | How |
|---|---|
| Installs only releases signed by the app's key | Every service's signature must verify with the key built into the image (`updates::catalog`). One bad signature refuses the whole release |
| A signature can't be reused | It covers the app, the version, the service and the image together ([the statement](#the-release-format)). Moving it to another version, image or app fails |
| Never pulls `latest` or any tag | An image must be `name@sha256:<digest>` with no tag. The engine refuses anything else before it calls Docker |
| Never goes backwards on its own | Only a strictly newer version is offered or installed. Going back is the explicit Roll back |
| Never changes a container's settings | The new container is the old one's own settings with only the image and the version label changed. It can't add a mount, a port, a device or a privilege |
| Touches only containers that opt in | Only containers labelled `org.snds.update.app=<app>`. Never the relay's own container |
| Changes nothing until every image is here | All images are pulled before the first swap. A failed pull leaves everything as it was |
| Fetches only from the feed's hosts | `https` on GitHub's release hosts, on the usual port. Every redirect is checked too |

Tests: `relay/tests/x15e.rs`.

## The release format

A server app's channel is a Tauri-style `latest.json`, so the same publish job and the same kind of key work for every app.
Each service (container) has its own entry, named `server-<service>`:

```json
{
  "version": "1.1.0",
  "notes": "",
  "pub_date": "2026-11-16T00:00:00Z",
  "platforms": {
    "server-web": { "url": "ghcr.io/snds/warpcore-web@sha256:…", "signature": "…" },
    "server-api": { "url": "ghcr.io/snds/warpcore-api@sha256:…", "signature": "…" }
  }
}
```

`signature` is what `tauri signer sign` writes to its `.sig` file: base64 of a minisign signature.
It is made with the app's key over this statement, byte for byte:

```
sy-server-release/1
app=warpcore
version=1.1.0
service=web
image=ghcr.io/snds/warpcore-web@sha256:…
```

`sy-relay --release-statement APP VERSION SERVICE IMAGE` prints it, so CI signs exactly these bytes:

```bash
sy-relay --release-statement warpcore 1.1.0 web "$IMAGE" > statement.txt
tauri signer sign -k "$TAURI_SIGNING_PRIVATE_KEY" statement.txt   # writes statement.txt.sig
```

The key is the app's own release key (U3), the same kind as the desktop app's `updater.pub`: base64 of the two-line minisign public key.

A release must cover every service the server runs, and add none. A new service needs settings only a person can choose.

## How it drives the containers

The helper uses the Docker Engine API (version 1.41, Docker 20.10 or later). It needs: list, inspect, create, start, stop, rename and remove containers; pull and inspect images; connect networks.

**This access is powerful.** Anything that can create containers through the Docker API can start one with the host's disk mounted, which is the same as root on the server. The helper's own code never does that: it copies a container's existing settings and changes only the image. But a flaw in the relay, or a stolen release key, would be a path to the host. So:

- **It is off by default.** Nothing in the standard install gives the relay the Docker API.
- **You turn it on** with `SY_RELAY_UPDATES=1` and an address for the API in `SY_RELAY_DOCKER`.
- **Best: a socket proxy.** `deploy/compose.updates.yaml` adds a small proxy that has the Docker socket and allows only the container, image and network calls. The relay itself gets no socket and stays non-root with every capability dropped. The proxy can't tell a safe `create` from a dangerous one, so it narrows the surface rather than closing it.
- **Simplest: the socket itself** (`unix:///var/run/docker.sock`). The relay then needs the socket's group. This gives the relay the whole Docker API.
- **A registry token, if any, is read-only.** It lets the relay pull private images and nothing else; it can't sign a release, so a stolen token can't put anything on the server. It goes only with pulls from its own registry, never into the log or a status.
- **Release keys stay off the server.** The key that signs releases is in the app's CI secrets and Sean's password manager. The server holds only public keys, built into the image.

Who may ask: any device that is a member of the relay's workspace, signed in with its device key over a fresh challenge, as every other relay call. The hosted relay never has the helper.

## The calls

| Call | What it does |
|---|---|
| `GET /v1/updates` | Every app it updates, and where each stands. An app not checked for six hours is checked first |
| `POST /v1/updates/<app>/check` | Check for updates |
| `POST /v1/updates/<app>/update` | Restart to update. Answers 202 at once with `updating`; `GET /v1/updates` shows how it ended |
| `POST /v1/updates/<app>/rollback` | Roll back. Answers 202 with `rolling_back` |

The desktop's side is `Client::updates`, `check_updates`, `update_app` and `roll_back_app`.
Each app's status has `state` (`idle`, `not_installed`, `off`, `up_to_date`, `available`, `updating`, `updated`, `rolling_back`, `rolled_back`, `failed`), the running `version`, the `offered` one, the `previous` one kept, its `services`, and `error` or `off` in plain words.

## Settings

| Setting | Default | What it does |
|---|---|---|
| `SY_RELAY_UPDATES` | `0` | `1` turns the helper on (a home relay only) |
| `SY_RELAY_DOCKER` | `unix:///var/run/docker.sock` | The Docker API: `tcp://host:port` (a socket proxy) or `unix:///path` |
| `SY_RELAY_UPDATE_HEALTH_SECS` | `120` | How long an updated app has to become healthy before it's rolled back |
| `SY_RELAY_REGISTRY_USER`, `SY_RELAY_REGISTRY_TOKEN` | none | A sign-in for private images: a user and a read-only token (on ghcr.io, a classic token with `read:packages` only). Both or neither; environment only |
| `SY_RELAY_REGISTRY` | `ghcr.io` | The one registry that sign-in is sent to. A pull from any other registry goes without it |

## For the screen (SY-72)

The home-server screen shows, per app: its name, the running version, and the state.
It offers **Check for updates** always, **Restart to update** when `state` is `available` (with `offered`), and **Roll back** when `previous` is set.
`off` and `error` are one line each. `not_installed` means no container on the server is labelled for the app.
Built in L5.19 as the Devices place's Home server view (`/devices?view=server`), through `server_check`, `server_update` and `server_rollback` ([coordination-and-devices.md](../stage-l/coordination-and-devices.md)).

## Other products' service apps

`SY_RELAY_SERVICE_APPS` lists them as `id|http://host:port|https://settings-link`, with `;` between apps. For example:

```
warpcore|http://warpcore-server:7490|https://warpcore.snds-server.com/?settings=updates
```

- **What the relay does:** on `GET /v1/updates` it reads each service app's `GET /v1/status` and adds it to the list, marked `managed: "service-app"`, with `link` and `downloaded`. That status endpoint is status-only, and the relay sends it no token.
- **The network:** the relay reaches the service app over a Docker network that carries nothing else. Create it once with `docker network create --internal snds-status`, then connect both: `docker network connect snds-status synapse-relay` and `docker network connect snds-status warpcore-server`. Never use the service app's socket-proxy network.
- **What it refuses:** `POST /v1/updates/<id>/check|update|rollback` answers 409, saying the product's own service app runs its updates.
- **On the screen:** Devices → Home server shows the app's state, the version that is running, the one that is ready (and whether it is downloaded) and the one kept. Instead of the action buttons it has **Open {name}'s Settings**.
- **What it never sees:** a service app that doesn't answer, or answers as another product, shows as failed. The relay holds no Docker access for any of this.

Tests: `relay/tests/x15e_views.rs`.

## Turning it on for Warpcore (retired 2026-11-20)

Kept for the record. Warpcore's service app replaces it: Warpcore `deploy/updates.md`.

Each step needs Sean.

1. **Make Warpcore's release key:** `tauri signer generate -w ~/.tauri/warpcore-server.key`. Keep the private half in the password manager and in Warpcore's CI secrets.
2. **Build it in** (done 2026-11-20, key E8D58B0DB532CF3D): copy the public half, `~/.tauri/warpcore-server.key.pub`, as it is to `relay/keys/warpcore-server.pub` (`catalog.rs` reads it when the relay is built; while it is empty, Warpcore's updates are off). Merge, then publish the relay image as `0.3` (the templates already name it): `gh workflow run relay-image.yml --ref main -f publish=true -f tag=0.3`.
3. **Publish Warpcore's images from CI**, pinned by digest, to a registry the server can pull from: public, or private with the registry sign-in in Settings. The helper sends no registry sign-in, so a private package can't be pulled.
4. **Publish its channel:** a release `warpcore-server` on `snds/releases` with the `latest.json` above, each service signed over its statement.
5. **Label Warpcore's containers** in its compose file: `org.snds.update.app=warpcore` and `org.snds.update.service=<web, api, …>` matching the `server-<service>` names.

## The check on a real server (X15e)

X15e passes offline against a fake channel and a fake Docker API (`relay/tests/x15e.rs`). On Sean's Unraid server, after the steps above:

1. Start the relay with the helper: `docker compose -f compose.yaml -f compose.updates.yaml up -d` (Unraid: add the socket proxy container, then set "Update helper" to 1 and "Docker API" to its address).
2. Run Warpcore at the older version, labelled as above. Publish a newer signed release.
3. From the desktop, call Check for updates: it offers the new version. Until the screen is built, a linked device's `Client::check_updates` does the same.
4. Restart to update. Warpcore's containers come back on the new version, healthy; `warpcore-*-previous` containers are kept, stopped.
5. Roll back. Warpcore is on the older version again, and the kept containers are gone.
6. Publish a release whose health check fails (or whose signature is from another key). The first rolls back by itself; the second is refused before any pull.
7. Check Docker's events (`docker events --since 1h`) show pulls only by digest.
