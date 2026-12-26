#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 50: round50.sh RESULTS_DIR [FIRST_SEED COUNT].
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
ref=audit/iccr3/reference
"$run" seed-problems "${2:-1}" "${3:-200}" > "$work/problems"
"$run" seed-search "$work/problems" 2000000 > "$work/answers"
"$run" seed-search "$work/problems" 200 > "$work/limited"
"$run" seed-trials "$work/problems" "$work/answers" 2000000 > "$work/trials"
python3 $ref/seed_oracle.py "$work/problems" > "$work/table"
python3 $ref/score50.py "$work/problems" "$work/answers" "$work/limited" "$work/table" "$work/trials" > "$out/score.json"
jq -c '{id, best: (.best | map_values([.verdict, .value, .seed])), tolerant: [.tolerant.verdict, .tolerant.value, .tolerant.seed],
        pareto, irreducible, times: (.rows | map(select(.time)) | map([.seed, .time]))}' "$work/answers" > "$out/seeds.jsonl"
(cd "$work" && shasum -a 256 problems answers limited table trials) > "$out/SHA256SUMS"
