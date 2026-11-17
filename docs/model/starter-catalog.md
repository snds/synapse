# The starter-persona catalog

The catalog is the data behind the nine starter personas.
It says which public items each persona's workspace holds, and pins each one.
This is Stage L item L6.4 ([plan 18 §7.5](../plan/18-workspace-layers.md#75-starter-personas-d253), [plan 18a](../plan/18a-starter-personas.md); D252, D253, D261; security review LS20).
The code is `sy_source::catalog`.

## The files

All of it lives in `catalog/starter/`, in this repository, not in anyone's workspace.

| File | Holds | Who writes it |
|---|---|---|
| `sources.json` | Every public source the personas use: `owner/repo` and the branch to read | People |
| `personas/0-base.json` | The common base every persona gets | People |
| `personas/<n>-<id>.json` | One manifest per persona, 1 to 9 | People |
| `catalog.lock` | The pins: each item's commit, content hash and the licence read from its files | `sy catalog pin` |

Both JSON kinds have a schema: `starter-sources.schema.json` and `starter-persona.schema.json`.
`catalog.lock` uses the `sources.lock` format ([sources-lock.md](sources-lock.md)), so its entries can move into a new workspace's own lock unchanged.

## What a manifest says

Each item names its source, its path in that source, its kind, and an SPDX licence.
It also says which part of the workspace it fills (contract, method, skill, filing, connector or check), and how it is offered:

- **bundle:** on in the new workspace;
- **add-on:** offered, off until the person picks it;
- **link:** shown in discovery only, never copied.

A manifest also lists the **Synapse defaults** that fill its gaps (18a §4), by id.
They are written in `templates/defaults/` ([starter-defaults.md](starter-defaults.md), L6.5).
Two ids are not in 18a §4's table: `adr-folder` (developer) and `analysis-log` (data).
Plan 18a's persona rows name them, but §4 has no row for them; L6.5 writes them anyway.

## The rules

`sy catalog check` tests these without the network:

- **Public sources only.** A source is `owner/repo` on GitHub or an `https://` address. A local folder is refused, and so is any repository of Sean's (D252).
- **Licences fit the offer** (18a §1). A bundle item needs MIT, Apache-2.0, BSD, ISC or CC0. Share-alike or copyleft licences are add-ons only. Non-commercial, no-derivatives, source-available or no licence at all: a link only.
- **One whole method** is on per persona (18a §1.6). superpowers, spec-kit and OpenSpec are marked `whole_method`.
- **At most three connectors** are on beyond the base (18a §1.5).
- **One licence per item**, whichever manifests name it.
- **The pins agree** with the manifests.

## Index time

`sy catalog index` checks every copied item against the real sources, at the pinned commits.
Each source is checked out read-only through the connectors' git layer (no hooks, no submodules).
For each item it reads the licence from the item's own files: its own folder first, then each folder above it.
Fingerprints of the licence text decide; a file name alone never does.
A licence file that matches nothing known reads as `NOASSERTION`; no file at all reads as `NONE`.

Each item gets one verdict: ok, unpinned, missing, wrong kind, licence differs, licence not allowed, drift, unreadable, or source failed.
One failing source never stops the others.

## Pinning

`sy catalog pin` reads each source's branch head and rewrites `catalog.lock`.
It needs the network, or `--mirror <dir>` with `owner/repo` folders inside.

- An item that passes is pinned: its commit, content hash and licence.
- An item that fails loses its pin. It drops out of every bundle and becomes a discovery link. This is how a source that loses its licence leaves the next build (18a §3).
- An item whose source can't be reached keeps its old pin, so a network failure never empties the catalog.

The committed lock was pinned on 2026-11-16: 107 items from 31 sources.

```
cd /Users/snds/Projects/synapse && cargo run -p sy -- catalog pin --today 2026-11-16
```

## Bundles

`sy catalog show [<persona>]` prints a persona's bundle: the base plus its own items.
An item is bundled only when it is pinned and its pinned licence fits its offer.
Every bundled item carries its **provenance**: origin `catalog`, source, location, commit, path, hash and licence.
Every default carries origin `starter-default`.
These are the two origins `seed.provenance` allows (18a §5).

## What later items build on

- **SY-85, the persona cards (L6.6):** `bundle::bundles` gives each card its number, name, one-line summary, method, filing, done gate and counts (skills and connectors on, add-ons, defaults, links). `default` marks the everyday persona. The screen needs nothing else from the engine. Built in L6.6: `sy_plan::start::cards`, from `Catalog::builtin()` ([starter-pick.md](starter-pick.md)).
- **SY-87, the preview:** each bundled item's provenance has the licence to show beside every file.
- **L6.5, the defaults and the write:** `Provenance::lock_entry` makes the new workspace's `sources.lock` entry for each item. Sources start muted, with only the persona's bundle items switched on (D242).
- **L6.8, `seed.provenance`:** built ([seed-provenance.md](seed-provenance.md)). Create takes a bundle's items as `adopted`, each with its `Provenance::lock_entry`, and the check finds every copy's pin in the workspace's `sources.lock`. The licence policy moved to `sy_model::licence` so the check shares it; `catalog::licence` re-exports it.
- **L2.4, the adopt gate:** superpowers runs hooks; the gate shows them for consent. Apache-2.0 items with a `NOTICE` file (impeccable) carry it with the copy.
- **L6.2, the interview:** recommends from the same bundles.

## Open questions

- **CC-BY-4.0.** `modelcontextprotocol/servers` adds CC-BY-4.0 for its documentation. It allows commercial use and changes, but 18a §1.1's list doesn't name it. Until that is decided, it counts as an add-on licence, so the base offers the `filesystem` server as an add-on. The `fetch` server has its own MIT licence file and is on.
- **Connectors with no public source.** Linear, Jira, Slack, Exa, Figma's Dev Mode MCP and an accounting connector are links only. Each needs a source with a licence, or stays a link.
