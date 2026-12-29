#!/bin/sh
# Runs one group of this repo's checks in the workspace's sealed Linux box (.ws/checks.json).
# The groups follow the steps of the Checks job in .github/workflows/ci.yml, in the same order.
set -eu
export CARGO_PROFILE_DEV_DEBUG=line-tables-only
# gemm-f16 (through candle) needs this to compile on ARM Linux. For checks only, never a release build.
case "$(uname -m)" in aarch64|arm64) export RUSTFLAGS="-C target-feature=+fp16" ;; esac
PATH=$HOME/venv/bin:$PATH; export PATH
sy=target/debug/sy
case "$1" in
  setup) rustup show active-toolchain  # installs the version rust-toolchain.toml pins
         python3 -m venv "$HOME/venv"
         python -m pip install --quiet jsonschema cryptography==50.0.2 ;;
  format) cargo fmt --all --check ;;
  lint) cargo clippy --workspace --all-targets -- -D warnings ;;
  types) cargo test --workspace export_bindings
         git status --porcelain -- app/src/generated
         test -z "$(git status --porcelain -- app/src/generated)" ;;
  app-crate) cargo test -p sy-app ;;
  msrv) rustup toolchain install 1.97.0 --profile minimal
        cargo +1.97.0 check -p sy -p sy-sources --locked --target-dir target/msrv ;;
  data) python scripts/check-schemas.py
        python scripts/name-ledger.py --self-test
        python scripts/name-ledger.py
        cargo run -q -p sy -- names . ;;
  planted) cargo build -q -p sy
           python scripts/t3-check.py $sy
           python scripts/t3-changes.py $sy ;;
  engine) cargo test -q -p sy-overlap --test x5 -- --nocapture
          cargo test -q -p sy-models
          cargo test -q -p sy-service --test x3 -- --nocapture
          $sy score --corpus T4
          python scripts/t2-check.py $sy
          python scripts/t3-on-t2.py $sy ;;
  routing) cargo test -q -p sy-direct --test routing -- --nocapture
           python scripts/routing-directions.py $sy ;;
  scripts) python scripts/bundle-access.py --self-test
           python scripts/renew-access.py --self-test
           python scripts/sign-mac.py --self-test
           python scripts/template-check.py --self-test
           python scripts/template-check.py ;;
  editor) cd spikes/editor-roundtrip
          npm ci --no-audit --no-fund
          node roundtrip.mjs fixtures ;;
  app) cd app
       npm ci --no-audit --no-fund
       npm run build
       npm run contrast
       npm test
       npm run ds:ratchet ;;
  phone) cd pwa
         npm ci --no-audit --no-fund
         npm run build
         npm test ;;
  release-dry-run)
         ref=$(sed -n 's/^ *kit-ref: *//p' .github/workflows/ci.yml)
         git init --quiet .app-updates-kit
         git -C .app-updates-kit fetch --quiet --depth 1 https://github.com/snds/app-updates "$ref"
         git -C .app-updates-kit checkout --quiet FETCH_HEAD
         python scripts/release-dry-run.py .app-updates-kit --tauri node_modules/.bin/tauri ;;
  *) echo "unknown group: $1" >&2; exit 2 ;;
esac
