# ICCR-III Round 45 — Report

Verdict against [PREREG.md](PREREG.md): **PASS**, all 13 checks, first and only
scored run ([score](results/score.json)).

| Check | Result |
|---|---|
| A1 mutants | 418 of 425 caught on 1000 networks; the 7 survivors are exactly those argued equivalent in advance |
| A2 forgeries | 3,853 forged certificates refused, 200 honest ones accepted, by both verifiers |
| A3 crashes | 200 of 200 recovered exactly; 200 of 200 damaged journals refused |
| A4 causes | 144 removals in 12 shops; no successor without a lathe or an assembler, none beyond the already paid one without material |
| A5 reduction | 418 counterexamples reduced to a median of 1 command, all reproduced by the kernel |

## What this found

- **A hole.** 158 certificates with rewritten premises replay without any
  contradiction. Verification now needs the verifier's own digest of the world.
- Round 44's generator could not have noticed 36 mutants, among them wrong tool
  combination rules and unchecked loads. The new `deep-fuzz` networks do; round
  44's own networks and results are unchanged.

## What it does not show

The mutants live in the reference, so this measures how sensitive the comparison
is, not that every possible kernel bug would be caught. An error made
identically in both implementations stays invisible. A certificate does not
authenticate who ran a history. The causal removals hold for one shop design
with varied parameters.
