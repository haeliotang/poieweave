# Poieweave P55 — Two-Site Lease Partition Safety

Baseline `5f4c52a0`.

```text
both sites required for commit                 VERIFIED
unavailable secondary rolls back primary       VERIFIED
old token fenced after takeover                VERIFIED
distributed consensus / linearizability        NOT ESTABLISHED
```

Local file sites only; no network or clock synchronization.
