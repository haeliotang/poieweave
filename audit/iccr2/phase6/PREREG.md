# ICCR-II Phase 6 — Native Repair and Scrap Lifecycle

Baseline `3824c32d`.

Pre-registered acceptance:

```text
process_repair by equipment kind restores Failed -> Available   REQUIRED
repair restores configured health and providers                  REQUIRED
process_scrap removes Failed/Unknown assets and providers        REQUIRED
capability is lost immediately after scrap                       REQUIRED
all lifecycle changes occur at canonical step completion         REQUIRED
```

Out of scope: wear-driven automatic failure, degraded policy transitions,
capacity/quality/authorization checks.
