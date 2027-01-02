#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 57 (networks of 16 to 16,384 sites): round57.sh RESULTS_DIR.
# What was measured on the clock goes to RESULTS_DIR.measured.
#
# The same work can be split over machines, giving the same bytes:
#   round57.sh PARTS_DIR PART         PART: controls small 1024 4096 16384
#   round57.sh RESULTS_DIR merge PARTS_DIR   score all of them
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
part=${2:-all}
ref=audit/iccr3/reference
mkdir -p "$out"
if [[ $part == merge ]]; then
  cp "$3"/*.json "$out"
else
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  target=${CARGO_TARGET_DIR:-target/evolution}
  CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
  mkdir -p "$out.measured"
  parts=$part
  if [[ $part == all ]]; then parts="controls small 1024 4096 16384"; fi
  for p in $parts; do
    python3 $ref/score57.py run "$p" "$out" "$out.measured" "$work" "$target/release/poie-evolution"
    # Added after scoring, scores nothing: what was behind the unresolved.
    if [[ $p == small ]]; then
      python3 $ref/after57.py "$out" "$work" "$target/release/poie-evolution" > "$out/after.json"
    fi
    echo "$(date +%T) $p done" >> "$out.measured/progress"
  done
  [[ $part == all ]] || exit 0
fi
python3 $ref/score57.py score "$out" > "$out/score.json"
