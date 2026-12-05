# Poieweave P54 — lease 过期与崩溃接管

基线 `b75e6b66`。

- 新增 `writer_lease_expiry`；
- lease 记录 token + expires_at_ms + generation；
- 过期后新 writer 可接管，generation 递增；
- 旧 writer 的 token 被 fencing，commit 返回 NotOwner；
- live lease 阻止第二个 writer；
- `writer.generation` 持久递增，即使 lease 被 release；
- 新增 3 个库测试。

## 边界

这是本地文件 lease；未实现跨站点时钟同步或分布式 fencing。
