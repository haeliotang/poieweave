# ICCR-II Phase 3 — Creation Persistence and Commissioning

Baseline `4dfcaf14`.

Pre-registered acceptance:

```text
creation events recorded in canonical execution trace         REQUIRED
trace rehydration is idempotent                               REQUIRED
checkpoint trace carries creation records                     REQUIRED
commissioning process transitions Unknown -> Available        REQUIRED
commissioned asset enters provider index                      REQUIRED
created asset does not gain capability before commissioning   REQUIRED
full crash-resume execution equivalence                       NOT YET
```

Out of scope: scheduler visibility of new assets, capability enforcement.
