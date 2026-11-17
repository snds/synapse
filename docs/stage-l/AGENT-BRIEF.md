# Stage L — brief for agents building an item

Every agent building a Stage L item reads this first, then its item's row in [STAGE-L.md](STAGE-L.md).

## Where to work
- Work only in the worktree you were given (`/Users/snds/Projects/synapse/.claude/worktrees/<item>`), on its branch. Never touch the main checkout, the Workspace repo, or another agent's worktree.
- Other agents are building other items at the same time. Touch shared files (`lib.rs`, `Cargo.toml` members, `main.rs` command lists, docs indexes) only by adding lines, so merges stay clean.
- Before opening the PR, `git fetch -q && git rebase origin/main` and fix any conflicts.

## Read first
- Your item's row and the items that depend on it in `STAGE-L.md`.
- Its sections of `docs/plan/18-workspace-layers.md` (and 18a/18b for onboarding), and `docs/plan/decisions.md` for the D-numbers it names.
- `docs/stage-l/security-review.md`: the LS rows that name your item. Build their answer and their test; mark the row's State when it's built.
- The crates you'll change, in full, before designing. Reuse what earlier stages built (STAGE-L "What earlier stages already give"); never build a second copy of something that exists.
- The data formats in `schemas/v1` and `docs/model/` (the Stage L kinds are in model-v1 §17, plus `dialects.md`, `session-start.md`, `sources-lock.md`).

## Rules
- Every workspace write is a proposal through `sy-write` (compare-and-swap, exact undo). Nothing writes the workspace directly.
- Secrets live only in the access process (`sy-access`). Nothing new holds a token.
- Screen items: build the screens in `app/` to match their Figma designs in "Synapse — Stage L designs" (file `jXXqmUoZj53qcoYZEqMdrz`; the SY-xx frame named in your row, its note underneath, and DESIGN-L.md §3). Use the app's existing Unicron components and tokens; a missing part goes in your report, never a hand-built copy. The UI shows state and actions, not reasons (D271).
- Plain language in docs and UI text: answer first, one idea per sentence, ordinary words.
- Keep scope to your item. If you find something another item owns, say so in the report.

## Done means
1. The item works, with tests for its behaviour and for every LS row and exit test it owns.
2. `cargo test` for each touched crate passes; `cargo clippy --all-targets -- -D warnings` and `cargo fmt --all -- --check` are clean. App items: the app's own checks pass too (see `.github/workflows/ci.yml` for what CI runs, including generated TypeScript bindings).
3. `python3 scripts/name-ledger.py` is OK (run with `--write` for new files and include the update). If you touch schemas or examples, `scripts/check-schemas.py` passes (needs `jsonschema`; use a throwaway venv in `$TMPDIR`).
4. A short plain-language doc for anything a later item or a person needs to know.
5. Commit (message ends `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`), push, and open a PR with `gh pr create` (body ends `🤖 Generated with [Claude Code](https://claude.com/claude-code)`). Do NOT merge.

## Known environment quirks
- `gh` fails TLS inside the sandbox; run gh with the sandbox off.
- Inside the sandbox, sy-service, sy-access and sy-app tests that use unix sockets or file watchers fail. Run those outside the sandbox before calling them broken.
- Two `sy-access` `install_tests` fail on main because they read the machine's global git email. Ignore them.

## Report back
The PR URL; the design in a few sentences; files changed; the exact test commands and their results; anything that needs Sean (a device, an account, a decision); and decisions the plan doesn't settle.
