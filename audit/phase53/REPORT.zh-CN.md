# Poieweave P53 — 带 fencing 的单 writer checkpoint lease

基线 `dcfaf824`。

- 新增 `writer_lease` 模块；
- `try_acquire` 原子创建 lease；
- `commit` 必须持有 lease，且当前持久化 state hash 等于 expected；
- stale writer 使用旧 state hash 提交被拒绝；
- 第二个 writer 在 lease 释放前被拒绝；
- 新增 3 个库测试。

## 边界

lease 无 TTL/过期回收，进程崩溃后残留 lease 需要人工/外部清理；未实现分布式
lease 或 fencing token 的持久代际。
