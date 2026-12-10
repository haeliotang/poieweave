#!/bin/sh
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
CASE=${1:-"$ROOT/experiments/iccr/gate3-case.json"}
cargo run --quiet -p poie-iccr --bin iccr-certificate -- "$CASE"
