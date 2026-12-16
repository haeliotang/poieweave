# ICCR-II Phase 86 — Quorum Writer Fence Model

Baseline `dd5dcd9b`.

Pre-registered acceptance:

```text
majority quorum grants; minority partition rejected         REQUIRED
overlapping quorums fenced by shared site record            REQUIRED
expired lease takeover; old lease cannot commit             REQUIRED
real network consensus / message loss / clock skew          NOT YET
```

Out of scope: distributed consensus protocol, network transport.
