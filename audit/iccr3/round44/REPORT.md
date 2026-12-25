# ICCR-III Round 44 Report

Registered in `PREREG.md` (commit `b995cc84`) before the scored run. Every
number below is in `results/`; `score.json` holds all checks. Verdict: PASS.

## Metabolism, 32 seeds, 1000 cycles, state never reset

| | lean | kit | kit-and-spares |
| --- | --- | --- | --- |
| no missed cycle in 10 | 32 | 32 | 32 |
| no missed cycle in 100 | 29 | 25 | 27 |
| no missed cycle in 1000 | 6 | 4 | 8 |
| serving at cycle 1000 | 6 | 15 | 29 |

**H1 holds:** 23 seeds improve, none worsen (one-sided p = 1.2e-7).

Why lean shops die: a furnace is made of steel and steel needs a furnace, and
ordinary service had already used the steel. Reserving one rebuild kit fixes
part of this and spare machines most of it. The price is visible in the middle
rows: protecting the kit makes a shop miss a cycle *sooner*. Three seeds are
still not serving at the end under the best strategy.

Every class has recoverable and unrecovered cases. A total drought, regeneration
loss or reserve loss is often only `UNRESTORED_WITHIN_BOUND`, not proven.

## Generations, 1400 cycles

- All six machine kinds end at generation 12–14 with no seed asset left and no
  missed cycle.
- Destroying the makers of generation n as the first n+1 build starts: no n+1
  ever appears, 10 of 10. Destroying everything up to generation n once a full
  successor fleet works: it serves to the end and reaches n+2 or later, 10 of
  10. The same holds in the improving world, 3 of 3 each.
- Losing 40 points of precision per copy: service first fails at cycle 643 and is
  proven irrecoverable at 736, because lathes can no longer make modules.
- Without the ability to rebuild gauges: 198 and 298. With finite ore: 21 and 158.
- Gaining 20 points per copy, the shop performs 200 cycles of a service no seed
  lathe is precise enough for; the control provably cannot.

## Verification

The Python reference re-executed 1665 runs (3,344,509 entries) and 1000 random
networks (150,000 commands, refusals included): no divergence.

## Limits

- One hand-built world. Nothing here generalises to other industrial networks.
- The generation suite is a demonstration whose outcome was seen beforehand.
- The gain or loss of precision per copy is an assumption of the world, not an
  invention of the shop: this is not endogenous technical improvement (Gate 6).
- Random networks completed only 5 design validations, so that path is thinly
  covered. The strength of the comparison has not been measured with mutants.
- Kernel and reference share an author and a specification.
- No predictive maintenance, energy-shortage policy or infrastructure decay.
- Survival is bounded; no perpetual claim is made.
