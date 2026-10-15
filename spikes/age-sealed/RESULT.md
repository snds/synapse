# Spike: sealed-note format (`age`)

**Question:** Is `age`, through the Rust `age` crate, workable for sealed notes, with a passkey's PRF output as one of the keys? (D73)

**Answer: yes. 12 of 12 checks pass.** One note is sealed to three keys at once, and each key opens it alone:

- the persona's device key
- the printed recovery key
- a key derived from a passkey's PRF output

The standard Go `age` tool opens what Rust sealed, and Rust opens what Go sealed. The one-line recovery command printed in the note works as written. A changed character is rejected.

**Run:** 2026-10-15, Rust `age` crate 0.12.1 (armor feature), Go `age` 1.3.2 from Homebrew, on the Work MBP. Code: [`src/main.rs`](src/main.rs). Test keys only. Output goes to `out/`, which git ignores.

```bash
cd /Users/sean.sands/Projects/synapse/spikes && cargo run --release -p age-sealed -- age-sealed/out
```

## Checks

| # | Check | Result |
|---|---|---|
| 1–3 | Rust opens the note with each of the three keys alone | ok |
| 4 | A key it wasn't sealed to is refused | ok |
| 5 | The passkey-derived key is the same every time | ok |
| 6 | Each persona gets a different key from the same passkey | ok |
| 7–9 | Go `age` opens the Rust-sealed note with each key file | ok |
| 10 | Rust opens a note sealed by Go `age` | ok |
| 11 | The recovery command printed in the note works as written | ok |
| 12 | A flipped character in the sealed body is rejected | ok |

**Size:** a 107-byte body becomes about 0.5–0.9 KB armored. The size varies from run to run because the crate adds a random-length decoy entry to each header. Called "grease", it keeps every reader tolerant of entry types it doesn't know. A third key adds about 180 bytes.

## How a passkey becomes an `age` key

1. **The passkey's PRF returns 32 bytes.** The inputs are hashed with the WebAuthn prefix, per D70.
2. **HKDF-SHA256 turns them into one key per persona,** with salt `sy/age-identity/v1` and info `persona:<id>`. One passkey can then recover several personas without their keys being linked.
3. **The result is written as a standard `AGE-SECRET-KEY-1…` string.** Any `age` tool accepts it, so recovery never depends on Synapse.

No custom `age` plugin or new entry type is needed.

## What the spike changed

**The recovery command first matched itself.** The note's header tells the reader how to open it, and that instruction mentions the `BEGIN AGE` and `END AGE` markers. A plain `sed '/BEGIN AGE/,/END AGE/p'` therefore started copying from the instruction line, and `age` rejected the result. Anchoring the patterns to the start of a line fixes it:

```bash
sed -n '/^-----BEGIN AGE/,/^-----END AGE/p' health-notes.md | age -d -i recovery-key.txt
```

**The armored block goes inside a fenced code block** (`` ```age ``). Markdown formatters, including Obsidian Linter and Prettier, then leave its lines alone, and it renders as code on GitHub and in Obsidian. The `sed` command extracts it the same way.

**Both are in D77,** approved 2026-10-15 and written into model v1 §9.2.

## Still open

- **Post-quantum keys** wait for the crate's 0.13 release (D73). The hybrid recipient can be added later by re-sealing.
- **Where the device key lives:** the Touch ID keychain spike (D72).
- **Real PRF bytes from a real passkey:** the passkey spike (D70), once the Apple Developer membership is active.
