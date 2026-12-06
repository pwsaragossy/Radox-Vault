#!/usr/bin/env bash
# One CI recipe, the same here and in .github/workflows/ci.yml:
#   1. unit tests of the four contracts (default `testing` feature)
#   2. the integration test (the four contracts as WASM, both paths)
#   3. `ctg ci run`: doctor, then the smoke reads against the testnet deploy
#      recorded in caatinga.artifacts.json.
# CTG_SOURCE is any Stellar CLI identity: smoke only simulates reads, so it
# needs no rights on the contracts (CI generates and funds a throwaway one).
set -euo pipefail
cd "$(dirname "$0")/.."
source="${CTG_SOURCE:-rcl-admin}"

for c in token_sale yield_distributor maturity_settlement repayment_vault; do
  printf '%-20s ' "$c"
  (cd "contracts/$c" && cargo test --quiet 2>&1 | grep '^test result')
done

bash scripts/build-test-wasms.sh >/dev/null
printf '%-20s ' integration
(cd integration && cargo test --quiet 2>&1 | grep '^test result: ok. [1-9]')

npx ctg ci run --network testnet --source "$source"
