# Poieweave P62 — 可控崩溃点 bundle 审计

基线 `973eb10f`。

- 新增 `bundle_audit`；
- 可区分 Empty / PendingStage / PendingIntent / BundleOnly / Consistent / CheckpointOnly / Mismatch；
- 4 个库测试覆盖 clean commit、stage 无 intent、bundle 无 checkpoint、checkpoint 不一致。

## BLOCKED

本环境无法做真实硬件掉电/文件系统断电实验；`power_loss_durability` 保持
BLOCKED，不虚构掉电结论。当前只完成可控文件状态故障注入。
