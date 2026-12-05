# Poieweave P72 — 本地 exactly-once 执行门

基线 `d08cd684`。

- 新增 `exactly_once_gate`；
- 以 authorization id 为键，create_new 抢占；
- 已完成记录不可重写；
- 不同 authorization 独立；
- 3 个库测试。

## 边界

单机文件门，不是分布式 exactly-once；崩溃后 claim 残留会使重试被拒绝（fail-closed），
需要外部恢复流程。
