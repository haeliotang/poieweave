# ICCR-III Round 45 — Would the evidence notice a lie?

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round45.sh DIR`; thresholds are encoded in `score45.py`.

Development used seeds 950001–953000 and 960001–960004. They shaped the
generator, the forgeries and the list of equivalent mutants, and are not scored.
Scored seeds: networks 1–1000, certificates and crashes 2001–2200, shops 1–12.

## A1 Semantic mutants

`MUTANTS.txt` lists all 425 single-point changes `mutate.py` can make to the
reference executor (sha256 `c6f96c8984fc6058…`): comparisons, arithmetic,
connectives, min/max/any/all, constants, deleted statements. A mutant is caught
when it disagrees with the kernel on one of 1000 recorded `deep-fuzz` networks
of 150 commands. Mutating the reference measures the sensitivity of the
comparison; it is not evidence that the kernel was mutated.

Pass: no divergence and no false alarm without mutation, and every survivor is
one of these seven, argued equivalent in advance:

| mutant | why no input can expose it |
|---|---|
| `trunc:497:25:compare0`, `trunc:497:29:const` | differ only at a = 0, where both branches give 0 |
| `trunc:497:13:arith` | reached only for a < 0; both callers clamp the non-positive result |
| `__init__:54:35:const` | `initial_g` is overwritten before the constructor returns |
| `research:164:8:drop` | any other effect is refused later: no such design, no target, or no design allowed |
| `begin:210:16:drop` | an asset in transit has no site and has already failed "wrong target" |
| `strike:464:39:const` | default of `ppm` for disturbances that never read it |

## A2 Forged certificates

21 forgeries of 200 honest certificates; the forger recomputes every hash. Pass:
both verifiers accept all 200 honest ones and refuse every forged one, >= 50
forged. Development exposed a real hole: with rewritten *premises* (energy
inflow, disturbances) a certificate can stay self-consistent. Verification now
requires the verifier's own world digest; the score reports how many would pass
without it. Known limit: a certificate proves that *a* legal history leads from
the world to the state, not which of two interchangeable idle tools was used.

## A3 Crashes

200 journals cut at a random byte, recovered, and sent every command again.
Pass: all equal the uninterrupted run, no command executed twice, and all 200
journals with one altered digit are refused.

## A4 Causes of the next generation

12 shops with random ore, regeneration and copying error. When the first member
of generation n+1 (n = 0..3) is being built, remove (a) every lathe or (b) every
assembler of generation <= n, or (c) all stock and all present and future ore.
Pass: >= 100 removals; every control reaches generation 4; (a) and (b) never
exceed n; (c) never exceeds n+1, the member whose material was already committed;
and no removal leaves the service attainable. The reference re-executes all.

## A5 Reduction

Each caught mutant's counterexample is reduced by delta debugging. Pass: the
kernel, executing the reduced commands from scratch, agrees with the reference
and still contradicts the mutant, for every one.
