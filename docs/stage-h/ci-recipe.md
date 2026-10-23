# The harness gate in CI

_Stage H item 13. CI is the floor every surface relies on: an app that can't block (MCP, rules) still meets the gate here._

**What CI gates:** every run a workspace lists in `harness-runs.json` at its root, each with its evidence committed beside it. `sy harness ci` gates each one in ship mode, with a fresh run store, and exits 1 unless every run passes. It uses the harness the workspace keeps (`harnesses/<id>.json`, D139) or the library's, and refuses a workspace copy no review approved, as the gate always does.

```json
{
  "runs": [
    {"harness": "research.finding", "task": "summarize skeleton screen research", "evidence": "evidence/skeletons"}
  ]
}
```

The evidence folder holds one file per evidence name the harness's criteria list (`finding.md`, `sources.json`, `capture.json` …; the shapes are in `crates/sy-harness/src/checks.rs`). It must be inside the workspace.

## GitHub Actions

```yaml
name: Harness gate
on: [pull_request]
jobs:
  gate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install sy
        run: cargo install --git https://github.com/snds/synapse sy --locked
      - name: Gate every listed run
        run: sy harness ci . --json > harness-verdicts.json; status=$?; sy harness ci .; exit $status
      - uses: actions/upload-artifact@v4
        if: always()
        with:
          name: harness-verdicts
          path: harness-verdicts.json
```

**Reviewed copies in CI:** a fresh CI machine has no record of which workspace copies a review approved, so a workspace that keeps its own harness copies passes them with `--runs <folder>` holding the approvals file, or keeps to the library's harnesses in CI. Signed approvals that travel with the workspace come with the service's signature (STAGE-H, H3 results).

**Parity:** CI, the CLI, Claude Code's stop hook and the MCP server all end in the same gate, so the same evidence gives the same verdict (HE10, `crates/sy-harness/tests/surface.rs`).
