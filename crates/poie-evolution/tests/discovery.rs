// SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Gate 5: what the pathway planner may and may not do.

use poie_evolution::discover::{check, solve};
use poie_evolution::goals::problem;
use poie_evolution::kernel::{Command, Event, World};

#[test]
fn plans_cannot_see_true_design_gains_before_measuring_them() {
    let mut compared = 0;
    for seed in [980_049, 980_061, 980_085] {
        let honest = problem(seed);
        let mut lying = honest.clone();
        lying.spec.hidden.truth_pct.values_mut().for_each(|t| *t = 0);
        let (a, b) = (solve(&honest).unwrap().commands, solve(&lying).unwrap().commands);
        // Identical up to the first command whose events reveal a measurement.
        let mut world = World::new(honest.spec.clone()).unwrap();
        for (i, c) in a.iter().enumerate() {
            assert_eq!(b.get(i), Some(c), "seed {seed}: plans differ before any experiment");
            let events = world.apply(c.clone()).unwrap().events;
            if events.iter().any(|e| matches!(e, Event::DesignValidated { .. })) {
                compared += 1;
                break;
            }
        }
    }
    assert!(compared == 3, "every one of these goals needs an experiment");
}

#[test]
fn illegal_and_late_plans_are_refused() {
    let (p, commands) = (990_100..)
        .map(problem)
        .find_map(|p| solve(&p).ok().filter(|d| d.status == "solved").map(|d| (p, d.commands)))
        .unwrap();
    check(&p, &commands).unwrap();
    assert!(check(&p, &commands[..commands.len() - 1]).is_err(), "unfinished");
    let mut hurried = p.clone();
    hurried.goal.deadline = 1;
    assert!(check(&hurried, &commands).is_err(), "late");
    let mut banned = p.clone();
    banned.spec.sites.values_mut().for_each(|s| s.authorized.clear());
    assert!(check(&banned, &commands).is_err(), "unauthorized");
    let mut ghost = commands.clone();
    if let Some(Command::Start { tools, .. }) = ghost.iter_mut().find(|c| matches!(c, Command::Start { .. })) {
        tools[0] = 999;
    }
    assert!(check(&p, &ghost).is_err(), "nonexistent tool");
}
