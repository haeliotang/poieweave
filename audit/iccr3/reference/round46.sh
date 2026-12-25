#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 46: round46.sh RESULTS_DIR [FIRST_SEED COUNT]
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
"$run" goals "${2:-1}" "${3:-360}" > "$work/problems.jsonl"
python3 $ref/oracle.py "$work/problems.jsonl" > "$work/oracle.jsonl"
python3 $ref/score46.py labels "$work/oracle.jsonl" > "$out/labels.jsonl"
"$run" discover "$work/problems.jsonl" > "$out/found.jsonl"
python3 $ref/judge.py library "$work/problems.jsonl" > "$work/library.jsonl"
"$run" discover "$work/library.jsonl" > "$out/library.jsonl"
python3 $ref/judge.py "$work/problems.jsonl" "$out/found.jsonl" "$run" > "$out/judgement.json"
python3 $ref/score46.py "$out" > "$out/score.json"
