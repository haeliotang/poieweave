# ICCR-III Round 52 — Report

Verdict against [PREREG.md](PREREG.md): **PASS** on E1–E4, first and only
scored run ([score](results/score.json)): 320 runs, 14,407,428 journal entries
re-executed by the reference without divergence. **H1 and H2 did not
replicate. H3 held. H4 is not supported.** World: the evolving process plant.

Mean heat sold over 600 cycles, with 95% intervals, and collapses of 32:

| Strategy | crowded | collapsed | roomy | collapsed |
|---|---|---|---|---|
| fixed | 15,020 (13,697–15,948) | 2 | 15,020 (13,697–15,948) | 2 |
| expansion | 15,020 (13,697–15,948) | 2 | 15,540 (14,424–16,281) | 2 |
| maintenance | 320 (318–322) | 32 | 12,614 (11,017–14,033) | 10 |
| random-design | 3,221 (2,725–3,704) | 26 | 12,061 (10,595–13,502) | 6 |
| evolution | 16,413 (14,500–18,092) | 5 | 18,015 (17,129–18,948) | 1 |

## The registered hypotheses

- **H1 not replicated.** Crowded, evolution beats expansion on 21 of 32 seeds
  (p = 0.055); in the shop it was 24 of 32 (p = 0.0035). The mean gain is
  +1,393 (interval 155–2,587) and evolution stays ahead from cycle 60 in the
  median winning pair, so the direction is the same, but the registered sign
  test was not met and the claim is not extended to the plant.
- **H2 not replicated.** Evolution beats `fixed` on 27 of 32 roomy seeds
  (p = 0.0001) but on 21 of 32 crowded ones (p = 0.055). H2 required both.
- **H3 held.** Roomy, evolution against expansion is 21:11 (p = 0.055): no
  significant advantage, as registered. Unlike in the shop, where expansion
  won most pairs, the mean difference here favours evolution (+2,475, interval
  1,325–3,888).
- **H4 not supported.** Evolution collapsed where `fixed` did not on 4 runs,
  the reverse on 2 (p = 0.34). The development runs had suggested that
  developing designs costs survival; the scored seeds do not show it.

## What else the data show

- **Adding machines does almost nothing in the plant.** Crowded, `expansion`
  has no room by construction and equals `fixed` run for run. Roomy, it adds
  3% in the mean. The plant is limited by the fuel it can make and keep, not
  by machine count. This is why the shop's contrast between a crowded and a
  roomy site does not appear: both plants behave alike.
- **More output, not better efficiency**, as in the shop: energy per unit
  sold is slightly higher under evolution (44.7 against 43.0 crowded, 44.6
  against 43.5 roomy). Machines are built faster (7.3 against 8.0 ticks).
- **Undirected development is ruinous when crowded**: `random-design`
  collapses in 26 of 32 runs and spends three times the development energy.
- **E4.** A lasting, fully costed gain over both `fixed` and `expansion` with
  improved machines of generation 3 or more occurred on 17 crowded and 19
  roomy seeds.

## Limits, and why Gate 6 stays PARTIAL

- The strategist was written for the shop; only its choice of what to add when
  energy is short was adapted. A strategist written for the plant might do
  better, and `expansion` is a weak baseline here.
- `hold_back` and the floor-space rule were added during development after
  every strategy had collapsed. Without them there is no tournament to score.
- `maintenance` with one more machine of every kind does not fit on the
  crowded floor and never gets going. That is a property of this setting.
- Two worlds, one author, one planner. Material-saving, recycling and
  precision designs are still not in the design space.
- The misses are narrow (p = 0.055 twice). They are reported as misses: the
  thresholds were registered and are not moved.
