# ICCR-II Phase 71 Report — Stale Writer-Lease Guard Recovery

Baseline `5a31b138`.

- `site.acquire.lock` now records the acquisition timestamp. When an acquisition
  finds an existing guard older than the lease TTL (`now - created > ttl`), it
  removes the stale guard and retries once; a fresh guard still fails closed as
  `Held`. This gives crash-left guards a bounded recovery policy.
- Tests: stale guard (created 0, now 1000, ttl 100) reclaimed and commit
  succeeds; fresh guard (created 950) still returns Held and remains; concurrent
  writer race and prior lease tests still pass.
- Multi-host consensus and clock-skew fault tolerance remain NOT ESTABLISHED.
- `site_lease` is outside the v55 engine runtime hash scope; engine semantics
  unchanged.
