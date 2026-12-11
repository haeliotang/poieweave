# ICCR-II Phase 7 Report — Wear-Driven Failure/Degradation

Baseline `51fecfd8`.

- Step wear now updates asset lifecycle status: health <= 0 -> Failed;
  health < min_health while Available -> Degraded.
- Capability enforcement already rejects non-Available providers, so wear-driven
  failure immediately removes usable capability.
- Repair by kind now accepts both Failed and Degraded assets.
- Test `wear_can_drive_asset_failure_and_block_capability`.

Legacy models (`native_semantics=false`) unchanged; v45 frozen, v46 issued.
