# Protected Resume Contract

A protected proposal (`protected_resume = true`, included in proposal hash and
therefore covered by authorization) requires:

```text
certificate.protected_full_schedule = true
payloads[selected].task_schedule = complete B/C start/end map
```

Missing schedule, legacy payload, partial task set, wrong times or a protected
flag downgrade are rejected before any event/state change and before the clock
advances. Legacy proposals (`protected_resume = false`) retain explicit
compatibility behavior only.
