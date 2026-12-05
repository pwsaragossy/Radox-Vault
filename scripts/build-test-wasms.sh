#!/usr/bin/env bash
# Builds the four contracts with their default `testing` feature into
# contracts/<name>/target-testing/. The integration test imports these.
# `testing` skips the canonical-USDC check so tests can use generated SACs.
# Never deploy them: deploys use `ctg build` (testnet features, target/).
set -euo pipefail
cd "$(dirname "$0")/.."
for c in token_sale yield_distributor maturity_settlement repayment_vault; do
  (cd "contracts/$c" && CARGO_TARGET_DIR=target-testing cargo build --quiet --target wasm32v1-none --release)
  echo "built contracts/$c/target-testing/wasm32v1-none/release/$c.wasm"
done
