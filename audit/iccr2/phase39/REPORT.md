# ICCR-II Phase 39 Report — Lot Quality Gate

Baseline `1f2d42a0`.

- `ProcessDoc.accepted_qualities` normalized into
  `Model.process_accepted_qualities`; the canonical step rejects a resource whose
  declared quality is outside the process acceptance set.
- Canonical inventory initialization only admits `Accepted` lots, so
  quarantined/rejected material never becomes usable production input.
- Test: a rejected scrap lot blocks the step even when the process declares it
  acceptable; an accepted scrap lot executes and completes.
- Continuous/graded quality levels and quality certificates remain NOT
  ESTABLISHED.
- v52 frozen; v53 issued.
