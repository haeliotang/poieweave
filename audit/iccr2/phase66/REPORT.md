# ICCR-II Phase 66 Report — Concurrent Writer Exclusion

Baseline `8a6d1770`.

- Added a thread-race test for the two-site writer lease: two writers acquire
  simultaneously through a barrier; exactly one wins and the loser is `Held`.
- The test exposed a real race: `prepare_site` updated lease records without an
  atomic guard, so a winner could lose ownership between sites (`commit` ->
  `NotOwner`). Fixed with an atomic `create_new` per-site acquisition lock
  (`site.acquire.lock`) removed after the critical section; a leftover guard
  fails closed as `Held`.
- After the fix: exactly one winner, loser commit rejected, winner commit
  succeeds.
- Distributed consensus and stale-guard recovery remain NOT ESTABLISHED.
- `site_lease` is outside the engine runtime hash scope of v54; canonical
  engine semantics are unchanged.
