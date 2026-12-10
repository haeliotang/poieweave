# ICCR Phase 4 — Recursive Production Runtime (semantic core)

Baseline `5bed9f9e`.

Pre-registered acceptance:

```text
multi-level ore -> steel -> press chain                    REQUIRED
manufactured equipment starts unverified                   REQUIRED
commissioning recipe can create verified equipment         REQUIRED
unverified equipment grants no capability                  REQUIRED
wear can remove a capability                               REQUIRED
finite inventory cannot reproduce indefinitely              REQUIRED
fair recipe scheduling (no starvation by first recipe)     REQUIRED
```

Out of scope this phase: canonical `poie-viability` engine bridge, time and
exclusive capacity, dynamic failure replanning, repair recipes, exhaust/
inventory conservation proof.
