# Poieweave P47 — 内存多轮动态 lineage

基线 `fc1a202f`。

- 新增 `dynamic_lineage` 模块；
- `next_checkpoint` 把上一轮 state hash 写入新 checkpoint 的 `predecessor_hash`；
- `LineageRound` 记录 round、from/to hash、group hash、survived_s；
- 两轮测试：round1 执行新任务 C，round2 从新 checkpoint 执行新任务 D；
- 旧 round 授权在新 checkpoint 上被拒绝；
- predecessor 链验证通过。

## 边界

lineage 只存在于内存，没有序列化到磁盘，也没有跨进程/崩溃后的 lineage 恢复；
canonical 执行语义未改变，v29 继续有效。
