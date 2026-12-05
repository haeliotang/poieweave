# Poieweave P49 — 原子 checkpoint 状态快照

基线 `36d0fab3`。

- 新增 `checkpoint_store` 模块；
- `CheckpointSnapshot` 记录 execution/group/at_s/horizon/inventory/completed/unfinished/state_hash/predecessor_hash；
- 原子 tmp + rename 写入，fsync 文件与目录尽力；
- load 校验 schema、state hash、可选 predecessor；
- malformed JSON fail-closed；
- 新增 3 个库测试。

## 边界

快照不是完整 `RepairCheckpoint`：不含 trace、plans、asset statuses、applied failures 等；
无法直接从快照恢复 canonical 执行。v29 证书链继续有效。
