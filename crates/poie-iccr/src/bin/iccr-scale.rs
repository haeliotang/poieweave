// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::bench::sweep;

fn main() {
    let sizes = [16usize, 64, 256, 1024];
    let points = sweep(&sizes);
    println!("{}", serde_json::to_string_pretty(&points).unwrap());
}
