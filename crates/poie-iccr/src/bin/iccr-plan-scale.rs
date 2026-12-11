// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
use poie_iccr::bench::measure_plan_scale;

fn main() {
    let points: Vec<_> = [16usize, 64, 256, 1024].iter().map(|nodes| measure_plan_scale(*nodes)).collect();
    println!("{}", serde_json::to_string_pretty(&points).unwrap());
}
