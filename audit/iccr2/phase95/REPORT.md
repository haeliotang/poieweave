# ICCR-II Phase 95 Report — Mid-Run Event Timeline Audit

Baseline `f0069d8b`.

- Added `midrun_events`: audits a chronological event timeline (health below
  min, asset failure, quality change) against task windows.
- Checks: tasks cannot start while a used asset has previously dropped below
  min or failed; tasks cannot start when a used resource has a quality differing
  from its required quality; a task whose window spans failure of a used asset
  must be marked `aborted`; bad event order and invalid windows are errors.
- Tests: clean timeline; start after degradation rejected; spanning failure
  rejected unless aborted; quality change blocks later start while earlier task
  passes; out-of-order event list rejected.
- Automatic execution of these mid-run quality/health change events inside the
  canonical engine remains NOT ESTABLISHED (this is a model-level audit of an
  observed event timeline).
- No canonical engine change; v56 remains chain head.
