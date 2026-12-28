#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
# Reproduce Round 55 (the negative control of Round 54, corrected), on the
# certificates committed in round54/results: round55.sh RESULTS_DIR.
set -euo pipefail
cd "$(dirname "$0")/../../.."
out=$1
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
target=${CARGO_TARGET_DIR:-target/evolution}
CARGO_TARGET_DIR=$target cargo build --release --locked --offline -q --manifest-path crates/poie-evolution/Cargo.toml
run=$target/release/poie-evolution
"$run" sustain worlds grid "$work/grid" > /dev/null
"$run" sustain worlds cases "$work/cases" > /dev/null
python3 audit/iccr3/reference/score55.py audit/iccr3/round54/results "$work" "$run" > "$out/score.json"
