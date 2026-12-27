# ICCR-III Round 51 — A Second World: the Process Plant

Registered before any scored run. World: `plant::process_plant`. Reproduce with
`audit/iccr3/reference/round51.sh DIR`; thresholds are encoded in `score51.py`.

## Question

Rounds 44–50 rest on one family of worlds, the machine shop. This round asks
which of the Round 44 findings (metabolism, Gate 3; generations, Gate 4) hold
in a world that is built differently, and reports those that do not.

The plant differs from the shop in structure, not only in numbers:

- no energy arrives from outside: it pumps crude, distils it and burns part of
  the fuel. An empty store with no fuel cannot be refilled;
- distilling yields fuel and pitch together, at a loss;
- a new machine is as precise as the plate it is made of (the mill sets the
  grade), not as the machine that builds it;
- commissioning is done by a boiler, the same unit that serves customers, so
  a plant without a working boiler cannot commission a new one.

## What was already seen

Development used seeds 9101–9112, which are not scored. On them the following
were chosen: every number of the world (energy content of fuel, yields, lives,
floor space, buffers), the shock sizes, the fourth strategy and the length of
the generation run. Three changes were made to shared code while developing:

1. the planner burns fuel when the store falls under half (`refuel`), and a
   fuel-driven site under a quarter of its store makes nothing but fuel;
2. `Policy::exact_commissioning`: the proof of irrecoverability counts a built
   machine only if it can be commissioned. It is on for the plant and off for
   every earlier world;
3. the metabolism and generation suites take the world as a parameter.

Rounds 44, 45, 46, 47, 49 and 50 were re-run on this code and compared byte
for byte with their committed results before this file was committed; CI
repeats that for every round including 48.

Seen on the development seeds, and therefore not blind: with 12 seeds the three
shop strategies each left 7 plants serving after 1000 cycles and `fuel-reserve`
left 10 (3 better, 0 worse than `lean`). **I therefore expect H1 not to
replicate.** The generation suite has no random seed and its outcome was seen:
G1–G8 are reproducible demonstrations, not blind tests. Seeds 1–32 have not
been run in this world.

## Metabolism (Gate 3)

Strategies `lean`, `kit`, `kit-and-spares` (two rigs, stills, furnaces and
mills) as in Round 44, and `fuel-reserve` (`lean` with a fuel buffer of 60
instead of 16), each on the same 32 seeds:

- background: 1000 cycles of 50 ticks with a random disturbance every 500–3500
  ticks; state is never reset between cycles;
- eight classes, partial and total, 150 cycles each: asset failure, asset
  destruction, stock loss, reserve loss, fuel cut, yield drop, wear surge,
  regeneration drop. `fuel_cut` replaces the shop's energy drought: it removes
  fuel and crude, and in the total case the field does not seep back;
- control: the shop's `energy_drought`, partial and total.

M1 all 32 seeds and all 608 runs per strategy reported. M2 survival counts at
10, 100 and 1000 cycles, with at least one run surviving 1000. M3 every one of
the eight classes has a run still serving at the end and one that is not. M4
every first failure has a time and a diagnosis. C1 no control run ever misses
a cycle: a drought of outside energy must not touch a plant that receives none.

Hypotheses, each a paired one-sided sign test on serving at the end of the
background run, p < 0.05, reported whichever way it falls:

- **H1 (replication):** `kit-and-spares` beats `lean`, as it did in the shop
  (23:0).
- **H2 (new):** `fuel-reserve` beats `lean`.

H1 and H2 do not enter the round's verdict. If H1 fails, the Round 44 claim
that a rebuild kit and spares outperform a lean fleet is restricted to the
machine shop in `CLAIMS.md`; it is not retried with other parameters.

`PROVEN_IRRECOVERABLE` rests on a relaxation ignoring quantity, time and
capacity. It cannot see an energy deadlock (too little energy to make the
first batch of fuel): such runs are `UNRESTORED_WITHIN_BOUND`, which proves
nothing.

## Generations (Gate 4)

4200 cycles without disturbance (in development a plant generation took about
three times as many cycles as a shop generation). G1 every commissioned machine is of generation >= 10.
G2 >= 3 complete replacements and no seed asset left. G3 no missed cycle. G4
functional equivalence. G5 degrading (precision -40 per copy), partial (the
mill cannot be rebuilt) and failing (finite crude and ore) worlds end in
proven collapse. G6 at +20 per copy the plant rolls foil, which needs
precision 900 while seed machines have 850; the +0 control provably cannot. G7
destroying all welders of generation <= n as the first n+1 build starts yields
no n+1. G8 destroying everything of generation <= n once a full n+1 fleet
works leaves a plant that serves for the rest of the run and reaches n+2.
G7/G8 for n = 0..9 and, in the improving world, n = 0..2.

## Verification (part of Gate 10)

V2 the Python reference re-executes all 2465 runs (4 x 608 and 33) with no
divergence in events, hash chain or final state. The reference was not
changed for this world.

## Not tested here

Technology evolution (Gate 6) and federations (Gate 7) in the plant. Whatever
this round shows, Gates 3 and 4 stay PARTIAL: their other open items are
untouched.
