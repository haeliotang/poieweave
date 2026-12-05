# Poieweave P73 — 过期/租约感知 exactly-once 门

基线 `9ac2e6b5`。

- 新增 `gate_recovery`；
- claim 记录 owner、attempt、expires_at_ms、generation；
- live claim 阻止第二个 owner；
- 过期后可被新 owner 接管，generation 递增；
- 旧 owner 无法 complete 被接管的 claim；
- 已 completed claim 永不重写；
- 3 个库测试。

## 边界

仍是单机文件门；未与 writer lease 的 token 强制联动，也未做跨主机 exactly-once。
