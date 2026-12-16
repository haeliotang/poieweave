# ICCR-II Phase 94 Report — Canonical Scrap Material Recovery

Baseline `710100a2`.

- Extended ontology `ProcessScrapDoc` with optional `recovered: Vec<FlowDoc>`;
  normalization validates resources/units and stores parsed flows by
  `(process, kind)` in `Model.process_scrap_recoveries`.
- Engine `scrap_assets_for_step` now removes the failed asset, revokes its
  providers and adds the recovered flows to canonical inventory within the same
  step transaction. Engine source changed -> v55 frozen, v56 issued (41 certs).
- Integration test: failed press is scrapped with 2 steel recovered; a
  downstream `make-part` consumes 1 steel and produces 1 part (steel 1 left);
  the scrapped press no longer provides `stamp`, so a capability-requiring
  stamp task is Blocked.
- Continuous recovery efficiency and recovered-material quality grading remain
  NOT ESTABLISHED.
