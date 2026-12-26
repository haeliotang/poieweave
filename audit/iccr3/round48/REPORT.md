# ICCR-III Round 48 — Results on Federations of Industrial Sites

Verdict **PASS** (F1–F6). H1–H3 and H5–H7 supported, **H4 not supported**, H8
failed as predicted. Gate 7 is PARTIAL, not passed. Raw outcomes and
`score.json` are in `results/`; `reference/round48.sh` reproduces them.

848 runs, 56,683,212 journal entries, no divergence from the reference executor.
The scoring was run twice: the first run was stopped before its last group of
seeds and its verification records were lost. The registered commit was then
rerun from the start; the seven result files the first run had completed are
byte-identical.

## Together, but not alone

For all 64 specialist worlds of two and four sites `closure.py` proves that no
proper subset of the sites can serve forever under any plan; for the same worlds
without roads it excludes the whole as well (1,088 coalitions refuted). The proof follows
the removal of each of 37 recipes correctly. Executions agree: cut off, every
specialist stopped. Joined, 26 of 32 four-site federations served every site to
the end with every machine rebuilt for at least two generations. The other 6 did
not, 3 of them dead by the last tenth. Joint closure is thus necessary, not
sufficient.

## Trade and division of labour (goods, ratio of means)

| Sites, endowment | open / autarky | one-stage specialists / autarky |
| --- | --- | --- |
| 2 uneven | 1.12 | 0.96 (two stages each) |
| 4 uneven | 1.29 | 0.87 |
| 4 even | 1.03 | 0.38 |
| 8 uneven | 1.22 | 0.85 |
| 16 uneven (8 seeds) | 1.19 | 0.87 |
| 32 uneven (8 seeds) | 1.22 | 0.88 |

- **H1** 32:0. **H2** 31:1. Trade pays where endowments differ.
- **H3** 32:0, but small: sites with identical know-how diverge by 0.05 on a
  scale where imposed specialists reach 0.62.
- **H8** 4:28. Imposed one-stage specialization is *less* productive here: it
  leaves other sites' ore unused, hauls everything and spends 84 energy per good
  against 51. The efficiency claim of Gate 7 holds only for trade among sites
  that keep all their know-how, and that is an increase of output: `open` also
  uses more energy per good (60) than autarky.

## Shocks (8 sites, loss of goods at the sites not struck, median)

| | builder destroyed | another site destroyed | builder's roads cut |
| --- | --- | --- | --- |
| open | 0.5% | 0.5% | 0.8% |
| specialist, two builders | 0.7% | 1.1% | 2.1% |
| concentrated, one builder | **90%** | 1.0% | **90%** |

- **H5** 25:3 and **H6** 28:4. Losing the only builder stopped all 32
  concentrated federations; cutting its roads for a tenth of the run stopped 31.
  The second builder prevents nearly all of this.
- **H7** 26:6: while roads are cut specialists lose more than traders.
- **H4** 18:14, p = 0.30, not supported. With two builders, losing one costs the
  others usually nothing. Specialists do carry a tail risk (3 of 32 dead after
  the loss, 1 of 32 without any shock, 0 of 64 for `open`), too rare for this
  test. Dependency risk is shown for the concentrated layout, not for
  specialization as such.
- The destroyed builder's site consumed goods again by the end in 32 of 32 `open`
  and 27 of 32 `specialist` runs, on machines sent by neighbours, and never in
  autarky or the concentrated layout.

## A flaw in the registered loss

If the undisturbed twin had already died, the formula reports a loss of 100%.
This happened for seed 28 (specialist) and seeds 7, 9, 11, 31 (concentrated) and
inflates the *means* in `score.json`: "another site destroyed" reads 18.7% for
concentrated, with a median of 1.0%. The table therefore gives medians. After the
fact, keeping only seeds whose twins lived to the end: H4 17:14, H5 25:0,
H6 24:1, H7 25:6; no conclusion changes. The registered score is unaltered.

## Limits

- One family of worlds and one planner, both hand-written and tuned on
  development seeds. That trade or specialization pays depends on them.
- Members are cooperative and well informed: no prices, incentives, false quotes
  or message delays. One process, one journal; nothing here is evidence about
  hosts, networks or consensus.
- Designs are common knowledge and were not developed in this round.
- 32 sites, not more. At 16 and 32 sites runs were half as long.
- Goods are shared unequally: sites making them consume several times as much.
- "Not excluded" by the closure proof is not viability.
