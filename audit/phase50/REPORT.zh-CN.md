# Poieweave P50 — 完整 checkpoint 序列化与恢复

基线 `28ad844c`。

- 新增 `checkpoint_full` 模块；
- `FullCheckpointSnapshot` 覆盖 `RepairCheckpoint` 全部字段（asset statuses、applied failures、
  trace、completed plans、selected resources、hashes 等）；
- `to_checkpoint` 重建后重新计算 state hash，不一致 fail-closed；
- 原子 tmp+rename 写入，校验 predecessor；
- 新增 3 个库测试：roundtrip、inventory 篡改、predecessor 不匹配。

## 边界

这是进程内序列化/反序列化验证，不等于真实崩溃恢复；未验证 fsync 后掉电、
并发写与跨进程 resume。v29 证书链继续有效。
