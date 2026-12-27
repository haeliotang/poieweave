# ICCR-III Round 51 Report

**PASS** (M1–M4, C1, G1–G8, V2). **H1 did not replicate; H2 is not supported.**
Results are in `results/`; `reference/round51.sh` reproduces them byte for byte
in about a minute. World: `plant::process_plant`, registered in `PREREG.md`
before any scored run.

## Metabolism, 32 seeds, 1000 cycles, state never reset

| strategy | no missed cycle at 10 / 100 / 1000 | serving at the end |
|---|---|---|
| lean | 32 / 27 / 5 | 20 |
| kit | 32 / 27 / 7 | 20 |
| kit-and-spares | 32 / 27 / 6 | 19 |
| fuel-reserve | 32 / 27 / 9 | 25 |

- **M3.** In each of the eight classes a partial shock left plants serving and
  a total one did not: all 128 total runs per class stopped for good. The loss
  was proven for every run after asset failure, asset destruction, fuel cut
  and wear surge, for 125 after stock loss, 120 after reserve loss, 106 after
  yield drop and none after regeneration drop, where a small reserve is still
  in the ground when the run ends.
- **C1.** A drought of outside energy, partial or total, interrupted none of
  256 runs.
- **M4.** All 1,377 first failures carry a time and a diagnosis.

### H1 not replicated

`kit-and-spares` against `lean`: better on 5 seeds, worse on 6, p = 0.73. In
the machine shop the same comparison was 23:0 (Round 44). The finding that a
rebuild kit and spare machines outperform a lean fleet is therefore **specific
to the shop** and is restricted accordingly in `CLAIMS.md`.

What the data show about why: of the 50 background runs not serving at the
end, 49 first missed a cycle while a yield drop was active, and one had lost a
capability. A drop in yield lowers what distilling returns for the energy
spent on it; the store drains, and once there is neither fuel nor enough
energy for a first batch, nothing can start again. Spare machines do not
help against that, and they have to be maintained from the same plate.

### H2 not supported

`fuel-reserve` against `lean`: better on 7 seeds, worse on 2, p = 0.09. The
direction is as expected and 25 plants served at the end against 20, but the
registered threshold was not met. No claim is made.

## Generations, 4200 cycles

- **G1–G3.** Every commissioned machine is of generation 15 or later (boiler
  15, furnace 15, welder 15, still 16, mill 17, rig 17); 15 complete
  replacements, no seed asset left, no missed cycle.
- **G5.** Losing 40 points of precision per copy, the plant fails at cycle
  2362; without a way to rebuild the mill at 342; on finite crude and ore at
  22. Each loss is proven.
- **G6.** Gaining 20 points per copy, the plant rolls foil for 200 cycles, a
  service no seed mill is precise enough for. Without the gain it provably
  cannot.
- **G7.** With all welders of generation <= n destroyed as the first n+1 build
  starts, no machine of generation n+1 appears (n = 0..9, and 0..2 in the
  improving world).
- **G8.** With everything of generation <= n destroyed once a full n+1 fleet
  works, the plant serves to the end and reaches at least n+2.

As in Round 44 these are reproducible demonstrations whose outcome was seen
during development, not blind tests.

## Verification

**V2.** The Python reference re-executed all 2,465 runs, 7,265,636 journal
entries, and agrees on every event, hash chain and final state. It was not
changed for this world: burning fuel for energy was already in its rules.

## What this does and does not show

- The Round 44 *procedures* carry over: bounded metabolism with recoverable
  and unrecoverable cases in every class, and causal multi-generation
  reproduction, hold in a second, differently built world.
- The Round 44 *strategy ranking* does not carry over.
- Both worlds have the same author and the same planner. The plant's numbers
  were tuned on development seeds until it ran; a harsher plant would fail
  more often. Nothing here is a statement about worlds in general.
- The relaxation behind `PROVEN_IRRECOVERABLE` does not see energy deadlock;
  those runs are counted as unrestored, not as proven.
- Technology evolution (Gate 6) and federations (Gate 7) were not run in the
  plant. Gates 3 and 4 stay PARTIAL.
