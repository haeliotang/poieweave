# ICCR-III Round 53 — Report

Verdict against [PREREG.md](PREREG.md): **PASS** on F1–F6, first and only
scored run ([score](results/score.json)): 576 runs, 49,239,608 journal entries
re-executed by the reference without divergence. Of the eight Round 48
hypotheses, **H2, H3, H5 and H6 replicated; H1 and H7 did not; H4 and H8 were
unsupported in both worlds.** World: federations of process plants.

| | machine shops (Round 48) | process plants |
|---|---|---|
| H1 trade among generalists raises output, 8 sites | 32:0 | **7:9, p = 0.77** |
| H2 trade gains more when endowments are uneven | 31:1 | 29:3 |
| H3 identical sites divide labour when uneven | 32:0 | 32:0 |
| H4 specialists lose more than traders to the loss of a builder | 18:14, n.s. | 6:10, n.s. |
| H5 losing the only builder hurts more than losing another site | 25:3 | 15:0 |
| H6 a second builder protects | 28:4 | 16:0 |
| H7 cut roads cost specialists more than traders | 26:6 | **5:11, p = 0.96** |
| H8 specialists out-produce autarky (predicted to fail) | 4:28 | 11:5, p = 0.11 |

## What holds in both worlds

- **Closure (F3, F4).** For all 64 specialist worlds of 2 and 4 plants no
  proper subset of sites can serve forever, whatever the plan, and the whole
  is not excluded. The proof reacts to the removal of each of 23 essential
  recipes and to none of the 15 inessential ones.
- **Execution (F5, F6).** Cut off, every specialist has stopped by the last
  tenth. Joined, all four sites were served to the end, every machine renewed,
  in 26 of 32 federations. Heat, machines and fuel change hands.
- **Cascade (H5, H6).** With one machine builder, its loss costs the others
  92% of their output and the federation is dead in 16 of 16; the loss of
  another site costs 11%. With a second builder the loss is 8%.
- **Uneven ground makes trade worth more and makes equals divide labour**
  (H2, H3).

## What does not

- **H1.** With eight sites, `open` did not out-produce `autarky`. With two and
  four sites it did, by 21% and 76% per site. The difference at eight is
  collapse: 6 of 16 open federations had stopped everywhere by the end without
  any regional shock, and only 6 kept every site served. Under autarky sites
  on poor ground die, but alone. Trade among plants that live on each other's
  fuel couples their fates; in the shops, where every site has its own sun,
  it did not. The Round 48 claim is restricted to the shops.
- **H7.** While the builder's roads are cut, traders lose more than
  specialists here (5:11); in the shops it was the reverse.
- **New, not registered as a test:** cutting the only builder's roads for a
  tenth of the run killed the `concentrated` federation in 16 of 16. In the
  shops this was survivable. A plant cut off from fuel for that long does not
  start again.
- **H4 and H8** are unsupported in both worlds, with opposite signs: here
  eight specialists produced more than autarky on 11 of 16 seeds and lost
  less than traders on 10 of 16. Neither is significant and neither is
  claimed.

Specialists move energy: on average 60,882 units of fuel per eight-site run
against 1,592 among traders, and haulage takes 15% of their energy.

## Limits, and why Gate 7 stays PARTIAL

- 16 seeds with eight sites, none with 16 or 32. The round was run once; the
  byte-for-byte repetition is left to CI, in four parts.
- F5 asked for one renewal of every machine, not two as in Round 48; this was
  registered. No 4-site federation reached a second renewal in 200 cycles.
- Correction after the merge: `results/score.json` first labelled F5 and its
  count with the Round 48 wording, "twice" and `federations_renewed_twice: 26`.
  The count was always of one renewal: 26 of 32 federations reached one and
  none reached two. Label and key now say "once"; no number, verdict or run
  changed, and the Round 48 score is byte-identical.
- Two planner deadlocks specific to burning fuel were removed during
  development, for federation members only. Others may remain, and the
  collapses of open federations may partly be the planner's and not the
  world's: the causes were not analysed.
- Both families of worlds have one author and share the federation code.
  Members are still cooperative, informed at once and never wrong.
