# ICCR-III Round 47 — Report

Verdict against [PREREG.md](PREREG.md): **PASS** on E1–E4, first and only scored
run ([score](results/score.json)): 320 runs, 13,473,983 journal entries
re-executed by the reference without divergence. H1, H2 and H3 all came out as
predicted; H3 predicted a negative result.

Mean goods over 600 cycles, with 95% intervals, and collapses of 32:

| Strategy | crowded | collapsed | roomy | collapsed |
|---|---|---|---|---|
| fixed | 20,636 (19,356–21,604) | 3 | 20,636 (19,356–21,604) | 3 |
| expansion | 35,571 (30,680–39,495) | 6 | 36,595 (31,317–41,426) | 8 |
| maintenance | 5,624 (4,259–7,454) | 30 | 15,699 (12,812–18,308) | 15 |
| random-design | 18,262 (15,075–21,264) | 11 | 28,253 (25,709–30,117) | 2 |
| evolution | 40,399 (35,258–44,833) | 6 | 37,263 (32,463–41,563) | 6 |

- **Technology pays where machines cannot be added.** Crowded, evolution beats
  expansion on 24 of 32 seeds (p = 0.0035), by 4,829 goods on average (interval
  474–9,109), staying ahead from cycle 60 in the median winning pair.
- **It does not pay where ore is the limit.** Roomy, expansion wins 23 of 32
  pairs. The mean difference of +668 has an interval of -3,140 to 4,519 and
  comes from a few expansion runs that collapsed.
- **More output, not better efficiency.** Energy per good is slightly *higher*
  than under expansion (50.5 against 49.6 crowded, 51.1 against 49.9 roomy) and
  so is ore per good. Machines are built faster (7.3 against 8.0 ticks).
- **Undirected development is costly.** Crowded, random design spends 7.5 times
  the development energy and does no better than standing still.
- A lasting, fully costed gain over both `fixed` and `expansion` with improved
  machines of generation 3 or more occurred on 21 crowded and 5 roomy seeds.

## Limits, and why Gate 6 stays PARTIAL

- One shop and one planner. Its defects were repaired during development and
  others may remain; 19% of evolution runs still collapse, as often as crowded
  expansion.
- `maintenance` is a weak baseline here: every repair costs lasting health, so
  repairing early wears machines out. That is a property of this world and says
  nothing about maintenance in general.
- Evolution also expands. The comparison with `expansion` isolates technology;
  the comparison with `fixed` does not.
- The proposal rule was written by hand. The design space has no designs that
  save material, recycle better or add precision, and no process design.
