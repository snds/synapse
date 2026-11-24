# <!-- sy:fact n-v1jhd2e8.name -->Synapse<!-- /sy:fact -->

_Codename. The public name will change after a trademark check (decisions D37 and D43)._

A desktop app and tray service for Mac and Windows that makes an AI workspace visible and manageable.

- **Plain files.** It reads and writes the same files agents and Obsidian use.
- **No agent needed.** It runs its checks on its own. A connected agent adds judgment.
- **Create and import.** It builds new workspaces and brings in existing ones, with measured results.
- **Personas.** It keeps each persona's accounts and tools apart.

**Status:** Stage 2 (app and tray). Everything is built except the parts that need signing or other hardware. What's left, as a checklist: [`07-projects/26-synapse/stage-2-checklist.md`](https://github.com/snds/workspace/blob/main/07-projects/26-synapse/stage-2-checklist.md) in Sean's workspace. The plan: [docs/stage-2/STAGE-2.md](docs/stage-2/STAGE-2.md).

## Where things are

| Path | What |
|---|---|
| `docs/plan/` | The plan set. Start with [00-big-picture.md](docs/plan/00-big-picture.md). The decision log is [decisions.md](docs/plan/decisions.md). |
| `docs/plan/access/` | The Personas & access module: logins, devices, Vaultwarden |
| `docs/stage-0/`, `docs/stage-1/`, `docs/stage-2/` | Each stage's plan, tracker and outputs |
| `crates/` | The engine (index, checks, router, writer), the `sy` CLI and the tray service |
| `app/` | The desktop app: Tauri 2 and React on Unicron. See [app/README.md](app/README.md). |
| `scripts/build-plan-html.py` | Builds one readable HTML page from `docs/plan/`. Edit the markdown, never the HTML. |
| `corpus/` | Test workspaces for measurement. Sean's workspace snapshot is **never** stored here. See [corpus/README.md](corpus/README.md). |

## Build the CLI alone

The `sy` command builds without the desktop app or its system libraries:

```sh
cargo build -p sy --locked
```

The toolchain file pins Rust 1.99 for development and releases; `rustup` installs it on first use.
On a machine with an older Rust and no `rustup` (a cloud container, say), the engine and CLI build
on 1.97 or later: `cargo +1.97.0 build -p sy --locked`. CI checks that on every push.

## Conduct

- **Context profile:** `personal-solo`. Direct commits to `main` are fine.
- **Identity:** commits use the personal `snds` identity, applied by the remote URL.
- **No employer content:** no employer names, org names or tokens anywhere in this repo. Use placeholders.

## Project baton

The live handoff (current focus, next action, open decisions) lives in Sean's workspace at `07-projects/26-synapse/SESSION-STATE.md`.

## License

Not decided. The repo is private. See [docs/plan/08-commercial-path.md](docs/plan/08-commercial-path.md).
