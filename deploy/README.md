# The home-server container

One image, one port (18787), one folder of data. The port isn't 8787 because Readarr, a common home-server app, uses that one. It runs Synapse's relay on your own server: it passes sealed messages between your devices, sends notifications to your phone, and keeps sealed git bundles. It never sees content.

This is Stage L item L5.11 ([plan 18 §6.5](../docs/plan/18-workspace-layers.md#65-sync-across-devices-the-phone-and-sign-in-d254); D258, D270). The relay itself is L5.10: [docs/model/relay.md](../docs/model/relay.md).

## Install it

Pick the one for your server. None asks you to edit a file.

| Server | How |
|---|---|
| Unraid | Community Apps: search "Synapse relay", Install, Apply, once it is listed there. Until then, save the template to the server first (below). The template is [unraid/synapse-relay.xml](unraid/synapse-relay.xml) |
| TrueNAS SCALE 24.10 or later | Apps, Discover Apps, the menu, Install via YAML. Paste [truenas/install-via-yaml.yaml](truenas/install-via-yaml.yaml) and save. The catalog version is in [truenas/](truenas/) |
| Plain Docker or Synology | `docker compose up -d` with [compose.yaml](compose.yaml) |

## Link it

Open Synapse on a computer on the same network. It finds the relay and links it by itself, with nothing to click.

That works for 30 minutes after the container first starts. After that, or from another network, Synapse asks for the link code. The container's log shows it:

```
sy-relay: not linked yet. ... link code: ABCD-EFGH-JKMN-PQRS-TVWX
```

Paste the code, or the server's address with the code (`http://192.168.1.20:18787#code=ABCD-EFGH-…`), into Synapse.

Every other device joins by pairing with a device you already trust. After that, each device signs in by itself in the background.

## Reach it away from home

Give the relay an HTTPS address with a tunnel (Cloudflare Tunnel or Tailscale Funnel). Put that address in the template's "Public address" (`SY_RELAY_PUBLIC_URL`) and set "Behind a tunnel" (`SY_RELAY_TRUST_FORWARDED=1`). Synapse learns the address when it links, and uses it when you're away.

A tunnel is optional. Everything the relay holds is sealed on your devices first.

## Start over

Stop the container, delete its data folder (or volume), and start it again. It makes a new link code.

## Settings

| Setting | Default | What it does |
|---|---|---|
| `SY_RELAY_PUBLIC_URL` | empty | The relay's `https://` address through a tunnel |
| `SY_RELAY_TRUST_FORWARDED` | `0` | `1` behind a tunnel or proxy, so rate limits count each caller |
| `SY_RELAY_INVITE` | empty | Your own link code (at least 8 letters or digits). Empty: the relay makes one |
| `SY_RELAY_LAN_LINK_MINUTES` | `30` | How long a new relay links from your own network with no code. `0`: always ask for the code |

Every other setting is in `sy-relay --help`.

## Keep your server apps up to date (optional)

The container can also update your other server apps, Warpcore first. It checks each app's signed releases, offers "Restart to update", keeps the last version, and rolls back by itself if the new one isn't healthy.

It is off by default, because it needs the Docker API, and that is as powerful as root on the server. To turn it on with plain Docker:

```
docker compose -f compose.yaml -f compose.updates.yaml up -d
```

[compose.updates.yaml](compose.updates.yaml) adds a small socket proxy that allows only the container, image and network calls, and points the relay at it. The relay itself still gets no socket.
On Unraid, install a Docker socket proxy container on a custom Docker network shared only with this one (never publish its port), then set "Update helper" to 1 and "Docker API" to the proxy's `tcp://` address in this template's advanced settings.

The helper only touches containers labelled `org.snds.update.app=<app>`. How it works, and the risk: [docs/model/server-updates.md](../docs/model/server-updates.md).

## How it's built

- [Dockerfile](Dockerfile): a static program (musl) built with the `relay` profile (`strip`, `lto`, `opt-level = "s"`, one codegen unit; about 3 MB), on `distroless/static` as a non-root user. No shell. Its health check is `sy-relay --health`.
- The image's root file system can be read-only. SQLite's temporary files go in `/data`.
- Unraid makes a missing appdata folder owned by root, and the image can't change owners. So the Unraid template runs the program as root inside the container, with every capability dropped except `DAC_OVERRIDE`, a read-only file system and no new privileges. The compose files use a Docker volume instead, which starts owned by the image's own user.
- [The workflow](../.github/workflows/relay-image.yml) lints the Dockerfile and templates, builds the image, and starts it as the compose file and the Unraid template do, on every pull request that touches the relay. "Run workflow" with "Publish" puts it on `ghcr.io/snds/synapse-relay`.

## X15d: the check on a real server

X15d passes when a novice installs from the Unraid or TrueNAS template and links it from the desktop without editing a config file. It needs a real server and the published image:

1. Publish the image: Actions, "Relay image", Run workflow, tick Publish, tag `0.2` (`0.1` used port 8787). Make the `synapse-relay` package public on GitHub, so servers can pull it without signing in.
2. **Unraid:** Add Container's Template field lists only templates saved on the server; it takes no web address, and this repository is private, so the server can't fetch the file. Until the template is in Community Apps, save it from Unraid's terminal (the `>_` icon): `cat > /boot/config/plugins/dockerMan/templates-user/my-synapse-relay.xml`, paste the file's text, then Ctrl-D. Then Docker, Add Container, pick `synapse-relay` under the user templates, and Apply with nothing changed.
3. **TrueNAS:** Apps, Discover Apps, the menu, Install via YAML. Paste `truenas/install-via-yaml.yaml`, name it `synapse-relay`, Save.
4. Wait for the container to show healthy.
5. On a Mac on the same network, within 30 minutes, open Synapse and choose the self-hosted relay. It should link with no further step.
6. Check the log shows the link code, and that a second link attempt is refused.
7. Restart the container. Synapse should sign in again with nothing shown.

Until the desktop's Settings screen is built, step 5 runs the same engine (`sy_relay::link::connect_home`) from the repository:

```
cargo run -p sy-relay --example link-home
```

It should print `"state": "linked"`. Run it again after step 7: still `linked`, and nothing new is made.
